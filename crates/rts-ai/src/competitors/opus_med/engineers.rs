//! Engineer micro: construction, escapes, repair, Derrick capture and salvage.

use std::collections::BTreeSet;

use rts_sim::types::{BuildingKind, PlayerCommand, UnitKind};
use rts_sim::vars::DefaultStats;

use super::derricks::pick_derrick;
use super::geom::*;
use super::memory::{PendingBuild, TacticalMemory};
use super::orders::{assist, move_to};
use super::planner::{desired_next_building, find_build_site};
use super::scout::scout_with_engineer;
use crate::observe::{BotObservation, ObservedBuilding, ObservedScrap, ObservedUnit};

const REPAIR_SEARCH_R: f32 = 76.0;
const SCRAP_SEARCH_R: f32 = 155.0;

/// Gives every Engineer one job: build, flee, repair, capture, salvage, or wait at home.
pub fn micro_engineers(
    obs: &BotObservation<'_>,
    mem: &mut TacticalMemory,
    credits: f32,
    full_tech: bool,
    out: &mut Vec<PlayerCommand>,
) {
    let engineers: Vec<ObservedUnit> = of_kind(&obs.my_units, UnitKind::Engineer).copied().collect();
    if engineers.is_empty() {
        return;
    }
    let home = mem.home(obs);
    // Builders (even one whose order just failed) and fleeing Engineers get no other job.
    let mut assigned: BTreeSet<u32> = mem.pending_build.iter().map(|pb| pb.engineer_id).collect();
    construct(obs, mem, credits, full_tech, &engineers, &mut assigned, out);
    for eng in &engineers {
        if flee(obs, mem, eng, out) || flee_air(obs, mem, eng, out) {
            assigned.insert(eng.id);
        }
    }

    let repairs = repair_queue(obs);
    let mut claimed_scrap: BTreeSet<u32> = BTreeSet::new();
    for eng in &engineers {
        if assigned.contains(&eng.id) || eng.is_working() {
            continue;
        }
        let since = mem.since(obs, eng.id);
        let go_home = || move_to(obs, vec![eng.id], passable(obs, UnitKind::Engineer, home, 8));
        if d2(eng, home) > 20.0 * 20.0 && enemy_fighters(obs).any(|e| within(e, eng, 17.5)) {
            if since >= 15 {
                mem.issue(obs, out, go_home());
            }
            continue;
        }
        if let Some(target) = repairs.iter().find(|b| d2(eng, **b) <= REPAIR_SEARCH_R * REPAIR_SEARCH_R) {
            if (!eng.is_busy && since >= 35) || since >= 70 {
                mem.issue(obs, out, assist(obs, eng.id, target.id));
            }
            continue;
        }
        // Wait beside an in-flight BuildOrder: two Engineers build 1.7x as fast.
        if let Some(pb) = mem.pending_build {
            if d2(eng, (pb.x, pb.z)) > 7.5 * 7.5 && (!eng.is_busy || since >= 40) {
                let p = passable(obs, UnitKind::Engineer, (pb.x, pb.z), 6);
                mem.issue(obs, out, move_to(obs, vec![eng.id], p));
                continue;
            }
        }
        // The last free Engineer stays home once the Factory is nearly affordable.
        let stays = credits >= 1700.0
            && !obs.my_buildings.iter().any(|b| b.kind == BuildingKind::Factory)
            && engineers.iter().all(|o| o.id == eng.id || mem.derrick_jobs.contains_key(&o.id));
        if capture_derrick(obs, mem, eng, stays, out)
            || salvage(obs, mem, eng, &mut claimed_scrap, out)
            || (!stays && scout_with_engineer(obs, mem, eng, out))
        {
            continue;
        }
        // Nothing to do: automatic repair and salvage near our own base, and wait at home.
        if !eng.auto_mode_enabled {
            mem.issue(obs, out, auto_mode(obs, eng.id, home));
        } else if !eng.is_busy && since >= 90 && d2(eng, home) > 24.0 * 24.0 {
            mem.issue(obs, out, go_home());
        }
    }
}

/// Buildings that need work: own sites first, then damaged own buildings, then the teammate's.
fn repair_queue<'a>(obs: &'a BotObservation<'_>) -> Vec<&'a ObservedBuilding> {
    let all = obs.my_buildings.iter().chain(obs.ally_buildings.iter());
    let mut queue: Vec<_> = all.filter(|b| !b.is_complete() || b.is_damaged()).collect();
    let urgency = |b: &ObservedBuilding| {
        let own = if b.owner == obs.player_id { 0.0 } else { 18.0 };
        own + if !b.is_complete() { 0.0 } else { 10.0 } + hp_frac(b) * 20.0
    };
    queue.sort_by(|a, b| urgency(a).total_cmp(&urgency(b)));
    queue
}

/// Oil Derricks: a bounty and permanent income. Jobs persist until captured. Returns whether the
/// Engineer has one.
fn capture_derrick(
    obs: &BotObservation<'_>,
    mem: &mut TacticalMemory,
    eng: &ObservedUnit,
    stays: bool,
    out: &mut Vec<PlayerCommand>,
) -> bool {
    if let Some(&did) = mem.derrick_jobs.get(&eng.id) {
        let open = obs.oil_derricks.iter().any(|d| d.id == did && d.team != obs.team_id);
        if open && (eng.is_busy || mem.since(obs, eng.id) < 30) {
            return true;
        }
        mem.derrick_jobs.remove(&eng.id);
    }
    let big_scrap_near =
        obs.visible_scrap.iter().any(|s| s.credit_value >= 150 && within(s, eng, 40.0));
    if big_scrap_near || mem.pending_build.is_some() || stays {
        return false;
    }
    let Some(d) = pick_derrick(obs, mem, eng) else { return false };
    mem.derrick_jobs.insert(eng.id, d);
    mem.scout_goals.remove(&eng.id);
    mem.issue(obs, out, assist(obs, eng.id, d));
    true
}

/// Collects the best safe scrap pile that no other Engineer claimed. Returns whether there is one.
fn salvage(
    obs: &BotObservation<'_>,
    mem: &mut TacticalMemory,
    eng: &ObservedUnit,
    claimed: &mut BTreeSet<u32>,
    out: &mut Vec<PlayerCommand>,
) -> bool {
    let piles = obs
        .visible_scrap
        .iter()
        .filter(|s| !claimed.contains(&s.id))
        .filter(|s| d2(eng, s) <= SCRAP_SEARCH_R * SCRAP_SEARCH_R && scrap_is_safe(obs, mem, s));
    let Some(scrap) = best(piles, |s| d2(eng, s) / (s.credit_value.max(20) as f32)) else {
        return false;
    };
    claimed.insert(scrap.id);
    let since = mem.since(obs, eng.id);
    if (!eng.is_busy && since >= 35) || since >= 65 {
        let (player_id, engineer_ids, scrap_id) = (obs.player_id, vec![eng.id], scrap.id);
        let (x, z, radius, shift_queue) = (scrap.x, scrap.z, 44.0, false);
        let order = PlayerCommand::CollectScrap { player_id, engineer_ids, scrap_id, x, z, radius, shift_queue };
        mem.issue(obs, out, order);
    }
    true
}

/// Automatic repair and salvage on the inner side of our base.
fn auto_mode(obs: &BotObservation<'_>, engineer_id: u32, home: (f32, f32)) -> PlayerCommand {
    let center = (
        home.0 * 0.80 + (obs.map_width as f32 * 0.5) * 0.20,
        home.1 * 0.80 + (obs.map_height as f32 * 0.5) * 0.20,
    );
    let (reclaim_center_x, reclaim_center_z) = clamp_map(obs, center, 8.0);
    let (player_id, engineer_ids, reclaim_radius) = (obs.player_id, vec![engineer_id], 42.0);
    PlayerCommand::EngineerAutoMode {
        player_id, engineer_ids, auto_repair: true, auto_reclaim: true,
        reclaim_center_x, reclaim_center_z, reclaim_radius,
    }
}

/// Sends an Engineer to build the next production building, timed to arrive with the money.
fn construct(
    obs: &BotObservation<'_>,
    mem: &mut TacticalMemory,
    credits: f32,
    full_tech: bool,
    engineers: &[ObservedUnit],
    assigned: &mut BTreeSet<u32>,
    out: &mut Vec<PlayerCommand>,
) {
    // The sim silently drops a BuildOrder whose Engineer arrives before we can afford it (or on a
    // blocked site). An idle builder means the order is gone.
    if let Some(pb) = mem.pending_build {
        let idle = engineers.iter().any(|e| e.id == pb.engineer_id && !e.is_busy && !e.is_moving());
        if idle && obs.tick.saturating_sub(pb.issued_tick) > 24 {
            mem.pending_build = None;
            if credits >= pb.kind.credit_cost() as f32 {
                mem.build_retry_count = mem.build_retry_count.wrapping_add(1);
            }
        }
    }
    if mem.pending_build.is_some() {
        return;
    }
    let Some(kind) = desired_next_building(obs, mem, credits, full_tech) else { return };
    let cost = kind.credit_cost() as f32;
    if credits < cost - 320.0 {
        return;
    }
    let home = mem.home(obs);
    let free = engineers.iter().filter(|e| !assigned.contains(&e.id));
    let Some(builder) = free.min_by(|a, b| {
        a.is_working().cmp(&b.is_working()).then_with(|| d2(a, home).total_cmp(&d2(b, home)))
    }) else {
        return;
    };
    let Some((x, z)) = find_build_site(obs, kind, home, mem.build_retry_count) else {
        // In big teams the others may take all the ground in sight. Look for some further inland.
        if obs.my_buildings.is_empty() {
            let center = (obs.map_width as f32 * 0.5, obs.map_height as f32 * 0.5);
            assigned.insert(builder.id);
            if !builder.is_moving() {
                mem.issue(obs, out, move_to(obs, vec![builder.id], passable(obs, UnitKind::Engineer, center, 8)));
            }
        }
        return;
    };
    let travel_s = dist(builder, (x, z)) / 3.6;
    let travel_credits = (travel_s - 1.5).max(0.0) * 10.0 * 0.85;
    if credits + travel_credits < cost {
        return;
    }
    let engineer_id = builder.id;
    mem.pending_build = Some(PendingBuild { engineer_id, kind, x, z, issued_tick: obs.tick });
    assigned.insert(engineer_id);
    let player_id = obs.player_id;
    let order = PlayerCommand::BuildOrder { player_id, engineer_id, kind, x, z, shift_queue: false };
    mem.issue(obs, out, order);
}

/// Runs from hostile units bearing down, unless our local force clearly dominates. Returns whether
/// the Engineer is in danger.
fn flee(
    obs: &BotObservation<'_>, mem: &mut TacticalMemory, eng: &ObservedUnit, out: &mut Vec<PlayerCommand>,
) -> bool {
    let home = mem.home(obs);
    let hostile: Vec<&ObservedUnit> = enemy_fighters(obs)
        .filter(|e| within(e, eng, if e.kind == UnitKind::Tank { 22.0 } else { 15.0 }))
        .collect();
    let Some(from) = centroid(hostile.iter().copied()) else { return false };
    let mine = power_sum(friends(obs).filter(|u| within(u, eng, 16.0)));
    if mine >= power_sum(hostile.into_iter()) * 2.0 + 1.0 {
        return false;
    }
    if mem.since(obs, eng.id) >= 16 {
        let ad = dist(eng, from).max(0.5);
        let (mut dx, mut dz) = ((eng.x - from.0) / ad, (eng.z - from.1) / ad);
        // Blend "away from the threat" with "toward home" (if the threat is not there).
        let (hx, hz) = (home.0 - eng.x, home.1 - eng.z);
        let hd = dist(home, eng);
        if hd > 12.0 && (hx * dx + hz * dz) / hd > -0.2 {
            dx = dx * 0.6 + (hx / hd) * 0.4;
            dz = dz * 0.6 + (hz / hd) * 0.4;
        }
        let p = clamp_map(obs, (eng.x + dx * 16.0, eng.z + dz * 16.0), 6.0);
        let p = passable(obs, UnitKind::Engineer, p, 8);
        mem.issue(obs, out, move_to(obs, vec![eng.id], p));
    }
    true
}

/// Runs to our Bazookas from Helicopters, whose guns reach 21 tiles. Returns whether there are any.
fn flee_air(
    obs: &BotObservation<'_>, mem: &mut TacticalMemory, eng: &ObservedUnit, out: &mut Vec<PlayerCommand>,
) -> bool {
    let near = of_kind(&obs.enemy_units, UnitKind::Helicopter).filter(|e| within(*e, eng, 32.0)).count();
    let guards = |p: (f32, f32)| of_kind(&obs.my_units, UnitKind::Infantry).filter(|u| within(*u, p, 14.0)).count();
    if near == 0 || guards(eng.pos()) >= 3 {
        return false;
    }
    if mem.since(obs, eng.id) >= 30 {
        let foot = of_kind(&obs.my_units, UnitKind::Infantry).filter(|u| guards(u.pos()) >= 3);
        let to = nearest(foot, eng).map_or(mem.home(obs), |u| u.pos());
        mem.issue(obs, out, move_to(obs, vec![eng.id], passable(obs, UnitKind::Engineer, to, 8)));
    }
    true
}

/// Contested piles are fair game only while our own troops clearly hold the ground there. Tank
/// shells reach 48 tiles, so a wreck field stays deadly long after the fight.
fn scrap_is_safe(obs: &BotObservation<'_>, mem: &TacticalMemory, s: &ObservedScrap) -> bool {
    if production(&obs.enemy_buildings).any(|b| within(b, s, 18.0)) {
        return false;
    }
    // Heard cannons shell the wrecks too: Engineers used to die there by the handful.
    if mem.guns.iter().filter(|g| within(g.at, s, 50.0)).count() >= 2 {
        return false;
    }
    let held = power_sum(obs.my_units.iter().filter(|u| within(u, s, 15.0)));
    let contested = mem.enemy_power_near(obs.tick, s, 40.0);
    (held >= 4.0 && held > contested * 1.5)
        || (contested < 4.0 && !enemy_fighters(obs).any(|e| within(e, s, 22.0)))
}
