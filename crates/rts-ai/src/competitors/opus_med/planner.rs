//! Macro: which building comes next, where it stands, and what production queues.

use rts_sim::types::{BuildingKind, PlayerCommand, UnitKind};
use rts_sim::vars::DefaultStats;

use super::derricks::open_derricks;
use super::geom::*;
use super::memory::TacticalMemory;
use super::targets::pick_exploration_target;
use crate::observe::{BotObservation, ObservedBuilding, ObservedUnit};
use crate::planner::is_valid_build_site;

/// Share of the unit cap (in supply) that each kind may fill.
const TANK_CAP_RATIO: f32 = 0.52;
const HELI_CAP_RATIO: f32 = 0.20;
const INF_CAP_RATIO: f32 = 0.42;
/// Enemies this close to one of our buildings count as attackers.
const UNDER_ATTACK_R: f32 = 38.0;

/// The next production building we want, if any.
pub fn desired_next_building(
    obs: &BotObservation<'_>,
    credits: f32,
    full_tech: bool,
    enemy_helis: usize,
) -> Option<BuildingKind> {
    use BuildingKind::{Barracks, Factory, Helipad};
    let count = |kind| obs.my_buildings.iter().filter(|b| b.kind == kind).count();
    let (barracks, factories, helipads) = (count(Barracks), count(Factory), count(Helipad));

    if barracks == 0 {
        return Some(Barracks);
    }
    if !has_complete(obs, Barracks) {
        return None;
    }
    if !full_tech {
        return (factories == 0).then_some(Factory);
    }

    let tanks = of_kind(&obs.my_units, UnitKind::Tank).count();
    let duel = !has_team(obs);
    // Duel follow-up to the first Factory: a Helipad only against a real air switch, otherwise a
    // second Factory as soon as one line cannot spend the income.
    if duel && factories >= 1 && tanks >= 3 {
        if helipads == 0 && enemy_helis >= 2 && credits >= 1200.0 {
            return Some(Helipad);
        }
        if factories < 2 && tanks >= 4 && credits >= 1600.0 {
            return Some(Factory);
        }
    }
    // Banking for a second tech building freezes Tank production for minutes, so in a duel it may
    // only come out of genuine surplus.
    let second_t2 =
        if duel { credits >= 2300.0 } else { tanks >= 4 || enemy_helis > 0 || credits >= 1800.0 };
    // With more than two teams, some players of a larger team open on air instead of armor.
    let air_first = obs.team_count != 2
        && obs.player_id % 3 == 1
        && obs.ally_units.len() + obs.ally_buildings.len() >= 3;
    if air_first && helipads == 0 {
        return Some(Helipad);
    }
    if factories == 0 && (!air_first || second_t2) {
        return Some(Factory);
    }
    if helipads == 0 && second_t2 {
        return Some(Helipad);
    }

    // Extra production when swimming in credits.
    if credits >= 3600.0 && factories < 2 {
        Some(Factory)
    } else if credits >= 3400.0 && barracks < 2 {
        Some(Barracks)
    } else if credits >= 3800.0 && helipads < 2 {
        Some(Helipad)
    } else {
        None
    }
}

/// Deterministic spiral search for a valid build site around `anchor`. `attempt` turns the
/// starting angle when retrying after a blocked arrival.
pub fn find_build_site(
    obs: &BotObservation<'_>,
    kind: BuildingKind,
    anchor: (f32, f32),
    attempt: u32,
) -> Option<(f32, f32)> {
    // Factory and Helipad go to the rear, away from the map center.
    let base_angle = if matches!(kind, BuildingKind::Factory | BuildingKind::Helipad) {
        let away =
            (anchor.1 - obs.map_height as f32 * 0.5).atan2(anchor.0 - obs.map_width as f32 * 0.5);
        away + ((attempt as f32) * 0.75)
    } else {
        ((obs.player_id as f32) * 1.618 + (attempt as f32) * 0.93) % std::f32::consts::TAU
    };
    // A footprint covers its exact size only when an odd one is centred on a half tile and an even
    // one on a whole tile; otherwise it needs an extra row and column of free ground.
    let half = if kind.footprint().0 % 2 == 1 { 0.5 } else { 0.0 };
    for ring in 1..=30 {
        let radius = (ring as f32) * 3.3;
        let samples = (8 + ring * 2).min(32);
        for s in 0..samples {
            let ang = base_angle + (s as f32) * (std::f32::consts::TAU / (samples as f32));
            let cx = (anchor.0 + ang.cos() * radius).floor() + half;
            let cz = (anchor.1 + ang.sin() * radius).floor() + half;
            if is_valid_build_site(obs, kind, cx, cz) {
                return Some((cx, cz));
            }
        }
    }
    None
}

/// Our army, free supply and threat level; the counts include units queued this decision.
struct Census {
    engs: usize,
    infs: usize,
    tanks: usize,
    helis: usize,
    supply_left: usize,
    enemy_helis: usize,
    has_factory: bool,
    has_helipad: bool,
    small_map: bool,
    under_attack: bool,
    /// Only a serious attack breaks into the tech savings.
    serious_attack: bool,
    /// The remembered enemy army clearly outguns ours.
    behind: bool,
}

/// Credits left in total, and what remains of them after savings.
struct Purse {
    budget: f32,
    avail: f32,
}

impl Census {
    /// Counts our units and weighs raiders and remembered enemies against them.
    fn take(obs: &BotObservation<'_>, mem: &TacticalMemory, supply_left: usize) -> Self {
        let count = |kind| of_kind(&obs.my_units, kind).count();
        let (infs, tanks) = (count(UnitKind::Infantry), count(UnitKind::Tank));
        let helis = count(UnitKind::Helicopter);
        let army = infs as f32 + tanks as f32 * 4.2 + helis as f32 * 4.0;
        let raiders: Vec<&ObservedUnit> = obs
            .enemy_units
            .iter()
            .filter(|e| obs.my_buildings.iter().any(|b| within(e, b, UNDER_ATTACK_R)))
            .collect();
        // A couple of observers near the base is not an attack: weigh raiders against our army.
        let raid_power = power_sum(raiders.iter().copied());
        let under_attack = raid_power > 0.0 && raid_power > army * 0.3;
        Self {
            engs: count(UnitKind::Engineer),
            infs,
            tanks,
            helis,
            supply_left,
            enemy_helis: mem.enemy_count_est(obs.tick, UnitKind::Helicopter),
            has_factory: has_complete(obs, BuildingKind::Factory),
            has_helipad: has_complete(obs, BuildingKind::Helipad),
            small_map: obs.map_width.min(obs.map_height) <= 210,
            under_attack,
            serious_attack: (raiders.len() >= 3 && under_attack)
                || (!raiders.is_empty() && infs < 3)
                || of_kind(&obs.enemy_units, UnitKind::Helicopter).next().is_some(),
            behind: mem.enemy_power_est(obs.tick) > army * 1.4 + 3.0,
        }
    }
}

/// Queues units at every completed production building and sets each one's rally point once.
pub fn plan_production(
    obs: &BotObservation<'_>,
    mem: &mut TacticalMemory,
    credits: f32,
    full_tech: bool,
    out: &mut Vec<PlayerCommand>,
) {
    set_rally_points(obs, mem, out);
    let used = obs.effective_supply_used();
    let unit_cap = obs.economy.unit_cap as usize;
    if used >= unit_cap {
        return;
    }
    let mut c = Census::take(obs, mem, unit_cap - used);
    let saving = tech_savings(obs, &c, credits, full_tech);
    let avail = if c.serious_attack { credits } else { (credits - saving).max(0.0) };
    let mut purse = Purse { budget: credits, avail };
    let reserve = queue_heavy(obs, &mut c, &mut purse, saving, full_tech, out);

    // Behind a basic screen, Infantry leave the money for an idle heavy line.
    let screen = match c.tanks {
        _ if c.enemy_helis > 0 => (6 + c.enemy_helis).min(11),
        0 => 3,
        1..=2 => 4,
        _ => 5,
    };
    if full_tech && c.infs >= screen {
        purse.avail = (purse.avail - reserve).max(0.0);
    }
    let desired_engs = desired_engineers(obs, mem, &c, full_tech);
    let max_inf = max_infantry(obs, mem, &c, credits, full_tech);
    queue_barracks(obs, mem, &mut c, &mut purse, (desired_engs, max_inf, full_tech), out);
}

/// Points each new production building's rally toward the enemy, once.
fn set_rally_points(obs: &BotObservation<'_>, mem: &mut TacticalMemory, out: &mut Vec<PlayerCommand>) {
    let rally = pick_exploration_target(obs, mem, mem.scout_phase, false);
    for b in production(&obs.my_buildings).filter(|b| b.is_complete()) {
        if !mem.rallied_buildings.contains(&b.id) {
            mem.rallied_buildings.push(b.id);
            let dir = (rally.0 - b.x, rally.1 - b.z);
            let p = along(b.pos(), dir, dist(rally, b).max(1.0), 9.0);
            let (x, z) = clamp_map(obs, p, 5.0);
            out.push(PlayerCommand::SetRally { player_id: obs.player_id, building_id: b.id, x, z });
        }
    }
}

/// Credits to bank for the next building behind a minimal screen. Once 650 are banked, losing a
/// scout no longer makes the Barracks spend them.
fn tech_savings(obs: &BotObservation<'_>, c: &Census, credits: f32, full_tech: bool) -> f32 {
    match desired_next_building(obs, credits, full_tech, c.enemy_helis) {
        Some(next) if next != BuildingKind::Barracks && !c.under_attack && !c.behind => {
            let screened = c.infs >= 3 + c.small_map as usize && c.engs >= 2;
            let locked_in = credits >= 650.0 && c.engs >= 1 && c.infs >= 2;
            if screened || locked_in { next.credit_cost() as f32 } else { 0.0 }
        }
        _ => 0.0,
    }
}

/// Queues Tanks and Helicopters. Returns the credits an idle heavy line is still waiting for.
fn queue_heavy(
    obs: &BotObservation<'_>,
    c: &mut Census,
    purse: &mut Purse,
    saving: f32,
    full_tech: bool,
    out: &mut Vec<PlayerCommand>,
) -> f32 {
    let cap_share = |kind: UnitKind, ratio: f32| {
        (obs.economy.unit_cap as f32 * ratio / kind.supply_cost() as f32).round() as usize
    };
    let (target_tanks, target_helis) = if full_tech {
        (
            cap_share(UnitKind::Tank, TANK_CAP_RATIO).clamp(4, 24),
            cap_share(UnitKind::Helicopter, HELI_CAP_RATIO).clamp(2, 18),
        )
    } else {
        (2, 1)
    };
    let enemy_heavy =
        obs.enemy_units.iter().any(|e| matches!(e.kind, UnitKind::Tank | UnitKind::Helicopter));
    let max_queue = 1 + full_tech as usize;
    let (mut wait_tank, mut wait_heli) = (false, false);
    for b in obs.my_buildings.iter().filter(|b| b.is_complete() && b.queue_len < max_queue) {
        let (kind, have, target) = match b.kind {
            BuildingKind::Helipad => (UnitKind::Helicopter, &mut c.helis, target_helis),
            BuildingKind::Factory => (UnitKind::Tank, &mut c.tanks, target_tanks),
            _ => continue,
        };
        let (cost, supply) = (kind.credit_cost() as f32, kind.supply_cost() as usize);
        if *have >= target || c.supply_left < supply {
            continue;
        }
        let armor = kind == UnitKind::Tank;
        // Saving for another building never idles a running Factory.
        if purse.avail >= cost || (armor && b.queue_len == 0 && purse.budget >= cost) {
            out.push(PlayerCommand::QueueUnit { player_id: obs.player_id, building_id: b.id, kind });
            purse.avail = (purse.avail - cost).max(0.0);
            purse.budget -= cost;
            *have += 1;
            c.supply_left -= supply;
        } else if b.queue_len == 0 && saving <= 0.0 {
            if armor {
                wait_tank |= c.tanks < (c.infs / 2).max(6).min(target_tanks);
            } else {
                let desired = c.tanks.div_ceil(2).max(1).min(target_helis);
                wait_heli |= c.helis < desired || enemy_heavy || !c.has_factory;
            }
        }
    }
    if wait_tank {
        UnitKind::Tank.credit_cost() as f32
    } else if wait_heli {
        UnitKind::Helicopter.credit_cost() as f32
    } else {
        0.0
    }
}

/// How many Engineers we want: salvage and Derrick crews pay for themselves once armor can cover
/// them.
fn desired_engineers(
    obs: &BotObservation<'_>,
    mem: &TacticalMemory,
    c: &Census,
    full_tech: bool,
) -> usize {
    let open = open_derricks(obs, mem);
    if !full_tech || c.under_attack || c.behind {
        1
    } else if c.tanks >= 1 && c.has_factory {
        let piles = obs.visible_scrap.iter().filter(|s| s.credit_value >= 100).count();
        2 + has_team(obs) as usize + ((c.tanks >= 2 && piles >= 2) || open >= 1) as usize
    } else {
        2 + (open >= 2 && obs.tick > 1200) as usize
    }
}

/// How many Infantry we want at most.
fn max_infantry(
    obs: &BotObservation<'_>,
    mem: &TacticalMemory,
    c: &Census,
    credits: f32,
    full_tech: bool,
) -> usize {
    let share = |ratio: f32| (obs.economy.unit_cap as f32 * ratio).round() as usize;
    let max_inf = if !full_tech {
        4
    } else if c.has_factory && c.has_helipad {
        share(INF_CAP_RATIO).max(8)
    } else if c.has_factory || c.has_helipad {
        share(INF_CAP_RATIO + 0.10).max(10)
    } else if c.behind {
        let enemy_infs = mem.enemy_count_est(obs.tick, UnitKind::Infantry);
        (enemy_infs + 2 + c.enemy_helis * 3).clamp(4, 16)
    } else if c.under_attack {
        12
    } else if c.small_map {
        6
    } else {
        4
    };
    // With a Factory up, Infantry past the screen only soak up Tank money (Bazooka crews against
    // air excepted); a real float may still be spent on them.
    if c.has_factory && !c.serious_attack && credits < 900.0 {
        max_inf.min(mem.params.infantry_cap + c.enemy_helis * 2)
    } else {
        max_inf
    }
}

/// Queues Engineers and Infantry up to the wanted numbers `(engineers, infantry, full_tech)`.
fn queue_barracks(
    obs: &BotObservation<'_>,
    mem: &mut TacticalMemory,
    c: &mut Census,
    purse: &mut Purse,
    (desired_engs, max_inf, full_tech): (usize, usize, bool),
    out: &mut Vec<PlayerCommand>,
) {
    let max_queue = 1 + full_tech as usize;
    let ready = |b: &&ObservedBuilding| {
        b.kind == BuildingKind::Barracks && b.is_complete() && b.queue_len < max_queue
    };
    for b in obs.my_buildings.iter().filter(ready) {
        // Queued Engineers are invisible in `my_units`: don't double-queue. Replacements are
        // rationed, since a stream of them into a lost field buys nothing.
        let eng_gap = if c.engs == 0 { 200 } else { 700 };
        let last = mem.last_eng_queue_tick;
        let eng_in_flight = last > 0 && obs.tick.saturating_sub(last) < eng_gap;
        let affords = |kind: UnitKind, credits: f32| {
            c.supply_left >= kind.supply_cost() as usize && credits >= kind.credit_cost() as f32
        };
        let kind = if c.engs < desired_engs && !eng_in_flight && affords(UnitKind::Engineer, purse.budget)
        {
            mem.last_eng_queue_tick = obs.tick;
            c.engs += 1;
            UnitKind::Engineer
        } else if (c.engs > 0 || eng_in_flight || c.infs == 0)
            && c.infs + b.queue_len < max_inf
            && affords(UnitKind::Infantry, purse.avail)
        {
            c.infs += 1;
            UnitKind::Infantry
        } else {
            continue;
        };
        out.push(PlayerCommand::QueueUnit { player_id: obs.player_id, building_id: b.id, kind });
        let cost = kind.credit_cost() as f32;
        purse.budget -= cost;
        purse.avail = (purse.avail - cost).max(0.0);
        c.supply_left -= kind.supply_cost() as usize;
    }
}
