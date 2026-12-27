//! `air_cav` game plan: Helipad-first Air Cavalry.
//!
//! Opening: Helipad #1 immediately (`1400 cr`, `24s`) -> Helicopter #1 (~`t=70s`) ->
//! Barracks #1 -> Helipad #2 -> late Factory #1 for ground anchor & closing mass.
//! Win condition: snipe enemy Engineers early, steal Derricks via airborne drops,
//! evade `>= 2` Bazookas, then mass 4+ Helicopters to focus down enemy armor & production.

use rts_sim::types::{BuildingKind, FowState, MapPingKind, PlayerCommand, UnitKind};

use crate::apm::CommandPriority;
use crate::observe::{BotObservation, ObservedUnit};

use super::cmd::{CmdEffect, CmdQueue};
use super::field::{assign_no_overkill_targets, dir_norm, InfluenceField};
use super::genes::Params;
use super::intel::{
    army_centroid, assess_forces, best_artillery_target, nearest_enemy_combat,
    pick_focus_target, safe_staging_point,
};
use super::memory::{StrategicMode, TacticalMemory, TankRole};
use super::plans::{count_b, count_u, micro_plan_engineers, plan_basic_rallies, queue_units, try_place_building, try_reverse_tank};

const COST_BARRACKS: f32 = 1200.0;
const COST_FACTORY: f32 = 2200.0;
const COST_HELIPAD: f32 = 1400.0;
const COST_ENG: f32 = 100.0;
const COST_INF: f32 = 80.0;
const COST_TANK: f32 = 400.0;
const COST_HELI: f32 = 550.0;
const COST_ARTY: f32 = 850.0;
const COST_SMOKE: f32 = 250.0;

/// Runs one full decision tick for the `air_cav` plan.
pub fn run_air_cav(
    obs: &BotObservation<'_>,
    mem: &mut TacticalMemory,
    field: &InfluenceField,
    params: &Params,
    is_2v2: bool,
    queue: &mut CmdQueue,
) {
    update_mode(obs, mem, field, is_2v2);
    let saving_for = plan_economy(obs, mem, is_2v2, queue);
    micro_plan_engineers(obs, mem, field, true, false, queue);
    micro_infantry(obs, mem, field, queue);
    micro_helicopters(obs, mem, field, is_2v2, queue);
    micro_tanks(obs, mem, field, params, queue);
    plan_support(obs, mem, params, saving_for, queue);
}

/// Strategic posture tailored for Helicopter-led raids, wolfpack strikes, and late closing.
fn update_mode(
    obs: &BotObservation<'_>,
    mem: &mut TacticalMemory,
    field: &InfluenceField,
    is_2v2: bool,
) {
    let tick = obs.tick;
    let (my_pow, team_pow, _, my_tanks, my_helis, _) = assess_forces(obs);
    let (hx, hz) = mem.home(obs);
    let intruders = obs
        .enemy_units
        .iter()
        .filter(|e| e.kind != UnitKind::Engineer && (e.x - hx).hypot(e.z - hz) < 46.0)
        .count();
    let armored_home = obs
        .enemy_units
        .iter()
        .any(|e| matches!(e.kind, UnitKind::Tank | UnitKind::Helicopter) && (e.x - hx).hypot(e.z - hz) < 48.0);
    let eval_pow = if is_2v2 { team_pow } else { my_pow };
    let air_or_armor = my_helis + my_tanks;
    let has_pad = obs
        .my_buildings
        .iter()
        .any(|b| b.kind == BuildingKind::Helipad && b.is_complete());

    let desired = if armored_home || intruders >= 2 {
        StrategicMode::Defend
    } else if !has_pad || (my_helis == 0 && tick < 130 * 20) {
        StrategicMode::Opening
    } else if my_helis >= 4 && eval_pow >= field.bayesian_enemy_power * 1.15
        || air_or_armor >= 8 && eval_pow >= field.bayesian_enemy_power * 1.2
        || tick >= 14 * 60 * 20 && air_or_armor >= 5
    {
        StrategicMode::AllIn
    } else if (my_helis >= 3 && my_tanks >= 2) || air_or_armor >= 6 {
        StrategicMode::Push
    } else if my_helis >= 1 || my_tanks >= 1 {
        StrategicMode::Stage
    } else {
        StrategicMode::Expand
    };

    if desired != mem.mode {
        let held = tick.saturating_sub(mem.mode_since_tick);
        let sticky = matches!(mem.mode, StrategicMode::Push | StrategicMode::AllIn)
            && desired == StrategicMode::Stage
            && held < 300
            && my_helis >= 2;
        if !sticky {
            mem.mode = desired;
            mem.mode_since_tick = tick;
        }
    }
}

/// Economy: Helipad #1 -> Heli #1 -> Barracks #1 -> Helipad #2 -> late Factory #1.
fn plan_economy(
    obs: &BotObservation<'_>,
    mem: &mut TacticalMemory,
    is_2v2: bool,
    queue: &mut CmdQueue,
) -> f32 {
    let mut budget = obs.economy.credits;
    let mut rem_sup = obs.remaining_supply();
    let eff_pad = count_b(obs, BuildingKind::Helipad)
        + usize::from(mem.pending_build.is_some_and(|p| p.kind == BuildingKind::Helipad));
    let eff_bar = count_b(obs, BuildingKind::Barracks)
        + usize::from(mem.pending_build.is_some_and(|p| p.kind == BuildingKind::Barracks));
    let eff_fac = count_b(obs, BuildingKind::Factory)
        + usize::from(mem.pending_build.is_some_and(|p| p.kind == BuildingKind::Factory));

    let pending_cost = mem.pending_build.map_or(0.0, |pb| match pb.kind {
        BuildingKind::Helipad => COST_HELIPAD,
        BuildingKind::Barracks => COST_BARRACKS,
        BuildingKind::Factory => COST_FACTORY,
        _ => 0.0,
    });
    let saving_for = if pending_cost > 0.0 {
        pending_cost
    } else {
        plan_buildings(obs, mem, is_2v2, eff_pad, eff_bar, eff_fac, &mut budget, queue)
    };

    let live_eng = count_u(obs, UnitKind::Engineer);
    let live_inf = count_u(obs, UnitKind::Infantry);
    let live_helis = count_u(obs, UnitKind::Helicopter);
    let live_tanks = count_u(obs, UnitKind::Tank);
    let q_helis: usize = obs.my_buildings.iter().filter(|b| b.kind == BuildingKind::Helipad).map(|b| b.queue_len).sum();
    let q_bar: usize = obs.my_buildings.iter().filter(|b| b.kind == BuildingKind::Barracks).map(|b| b.queue_len).sum();
    let pad_done = obs.my_buildings.iter().any(|b| b.kind == BuildingKind::Helipad && b.is_complete());
    let repair_buf = if obs.my_buildings.iter().any(|b| b.is_damaged()) { 45.0 } else { 10.0 };

    // Always reserve pending build cash; allow Heli #1 even while saving for Barracks.
    let must_heli1 = pad_done && live_helis == 0 && q_helis == 0;
    let reserve = if pending_cost > 0.0 || (!must_heli1 && !matches!(mem.mode, StrategicMode::Defend)) {
        saving_for.max(pending_cost)
    } else {
        pending_cost
    };
    let mut prod_budget = (budget - reserve - repair_buf).max(0.0);

    // 1. Helicopters first (primary air arm); cap at 2 until Factory #1 completes so Tanks start on time!
    let fac_done = obs.my_buildings.iter().any(|b| b.kind == BuildingKind::Factory && b.is_complete());
    let target_helis: usize = if !fac_done { 2 } else if is_2v2 { 6 } else { 5 };
    let need_helis = target_helis.saturating_sub(live_helis + q_helis);
    let fac_saving = eff_fac == 0 && saving_for >= COST_FACTORY && (live_helis >= 1 || obs.tick >= 165 * 20);
    if need_helis > 0 && (pad_done || eff_pad > 0) && !fac_saving {
        queue_units(
            obs, BuildingKind::Helipad, UnitKind::Helicopter, need_helis,
            COST_HELI, 4, 8, &mut prod_budget, &mut budget, &mut rem_sup, queue,
        );
    }

    // 2. Barracks: keep 3 Engineers (2 in 2v2) for Derricks/build assist + Infantry for drops/AA.
    let target_eng: usize = if is_2v2 { 2 } else { 3 };
    let target_inf = if eff_fac == 0 {
        3
    } else if mem.seen_enemy_heli {
        (live_tanks / 2 + 6).clamp(6, 10)
    } else {
        (live_tanks / 2 + 5).clamp(5, 9)
    };
    let need_eng = target_eng.saturating_sub(live_eng + q_bar.min(target_eng.saturating_sub(live_eng)));
    let need_inf = target_inf.saturating_sub(live_inf + q_bar.saturating_sub(target_eng.saturating_sub(live_eng)));

    // Guard Heli #1 cash always; guard Factory #1 cash once Barracks & Heli #1 exist.
    let reserve_heli = if pad_done && live_helis + q_helis == 0 { COST_HELI } else { 0.0 };
    let bar_floor_ok = live_eng < 2 || (matches!(mem.mode, StrategicMode::Defend) && live_inf < 4);
    let mut bar_budget = if bar_floor_ok {
        (budget - pending_cost - repair_buf - reserve_heli).max(0.0)
    } else {
        (prod_budget - reserve_heli).max(0.0)
    };
    let mut eng_rem = need_eng;
    let mut inf_rem = need_inf;
    for b in &obs.my_buildings {
        if b.kind != BuildingKind::Barracks || b.queue_len >= 2 {
            continue;
        }
        if eng_rem > 0 && bar_budget >= COST_ENG && rem_sup >= 1 {
            queue.push_sub(
                CommandPriority::MacroProduction,
                16,
                CmdEffect::None,
                PlayerCommand::QueueUnit { player_id: obs.player_id, building_id: b.id, kind: UnitKind::Engineer },
            );
            bar_budget -= COST_ENG;
            prod_budget = (prod_budget - COST_ENG).max(0.0);
            budget -= COST_ENG;
            rem_sup = rem_sup.saturating_sub(1);
            eng_rem -= 1;
        } else if inf_rem > 0 && bar_budget >= COST_INF && rem_sup >= 1 && (live_helis >= 1 || bar_floor_ok) {
            queue.push_sub(
                CommandPriority::MacroProduction,
                22,
                CmdEffect::None,
                PlayerCommand::QueueUnit { player_id: obs.player_id, building_id: b.id, kind: UnitKind::Infantry },
            );
            bar_budget -= COST_INF;
            prod_budget = (prod_budget - COST_INF).max(0.0);
            budget -= COST_INF;
            rem_sup = rem_sup.saturating_sub(1);
            inf_rem -= 1;
        }
    }

    // 3. Late Factory: spend surplus oil credits on ground Tanks so we push territory and finish games.
    if eff_fac > 0 {
        queue_units(obs, BuildingKind::Factory, UnitKind::Tank, 6, COST_TANK, 3, 15, &mut prod_budget, &mut budget, &mut rem_sup, queue);
    }

    plan_basic_rallies(obs, mem, 0.22, queue);
    saving_for
}

#[allow(clippy::too_many_arguments)]
fn plan_buildings(
    obs: &BotObservation<'_>,
    mem: &TacticalMemory,
    is_2v2: bool,
    eff_pad: usize,
    eff_bar: usize,
    eff_fac: usize,
    budget: &mut f32,
    queue: &mut CmdQueue,
) -> f32 {
    let live_helis = count_u(obs, UnitKind::Helicopter);
    let q_helis: usize = obs.my_buildings.iter().filter(|b| b.kind == BuildingKind::Helipad).map(|b| b.queue_len).sum();
    let pad1_done = obs.my_buildings.iter().any(|b| b.kind == BuildingKind::Helipad && b.is_complete());
    let income = obs.economy.passive_income_per_sec;

    let fac1_done = obs.my_buildings.iter().any(|b| b.kind == BuildingKind::Factory && b.is_complete());
    let want = if eff_pad == 0 {
        // Signature opening: Helipad FIRST!
        Some((BuildingKind::Helipad, COST_HELIPAD, true))
    } else if pad1_done && live_helis == 0 && q_helis == 0 {
        return COST_HELI;
    } else if eff_bar == 0 {
        Some((BuildingKind::Barracks, COST_BARRACKS, true))
    } else if eff_fac == 0 {
        // Immediately save for Factory #1 right after Helipad #1 + Heli #1 + Barracks #1!
        Some((BuildingKind::Factory, COST_FACTORY, true))
    } else if eff_pad == 1 && fac1_done && (income >= if is_2v2 { 14.5 } else { 18.0 } || *budget >= 1400.0) {
        Some((BuildingKind::Helipad, COST_HELIPAD, *budget >= 1100.0))
    } else if eff_fac == 1 && fac1_done && *budget >= 2000.0 {
        Some((BuildingKind::Factory, COST_FACTORY, *budget >= 1700.0))
    } else if eff_pad == 2 && *budget >= 2200.0 {
        Some((BuildingKind::Helipad, COST_HELIPAD, false))
    } else {
        None
    };

    let Some((kind, cost, must_save)) = want else {
        return 0.0;
    };
    if let Some(reserved) = try_place_building(obs, mem, kind, cost, budget, queue) {
        return reserved;
    }
    if must_save { cost } else { 0.0 }
}

/// Helicopter micro: early Engineer snipes, AA evasion, airborne drops, and wolfpack focus fire.
fn micro_helicopters(
    obs: &BotObservation<'_>,
    mem: &mut TacticalMemory,
    field: &InfluenceField,
    is_2v2: bool,
    queue: &mut CmdQueue,
) {
    let has_pad = obs
        .my_buildings
        .iter()
        .any(|b| b.kind == BuildingKind::Helipad && b.is_complete());
    let home = mem.home(obs);
    let enemy = mem.enemy_anchor(obs);
    let helis: Vec<_> = obs
        .my_units
        .iter()
        .filter(|u| u.kind == UnitKind::Helicopter && !u.is_docked())
        .copied()
        .collect();
    let ready_count = helis
        .iter()
        .filter(|h| !mem.reloading_helis.contains(&h.id) && h.rocket_count >= 4 && h.hp > h.max_hp * 0.48)
        .count();
    let my_flank = if is_2v2 { mem.flank_sign } else { 1.0 };

    // Drop stale transport bookings after 25s if loading never completed.
    let stale_drops: Vec<u32> = mem
        .transport_drop
        .keys()
        .filter(|id| {
            let boarded = helis.iter().any(|h| h.id == **id && h.passengers > 0);
            !boarded && obs.tick.saturating_sub(mem.last_transport_tick) > 500
        })
        .copied()
        .collect();
    for id in stale_drops {
        mem.transport_drop.remove(&id);
    }

    for (idx, heli) in helis.iter().copied().enumerate() {
        if heli.passengers > 0 {
            handle_drop_flight(obs, mem, heli, queue);
            continue;
        }
        if has_pad && mem.reloading_helis.contains(&heli.id) {
            continue;
        }
        if try_reload(obs, mem, heli, has_pad, queue)
            || try_evade_aa(obs, mem, heli, ready_count, queue)
            || try_start_drop(obs, mem, field, heli, home, enemy, my_flank, queue)
            || !mem.ready(heli.id, obs.tick, 32)
        {
            continue;
        }
        if let Some(tid) = pick_air_target(obs, mem, heli, ready_count) {
            queue.push_sub(
                CommandPriority::TacticalMicro,
                48,
                CmdEffect::UnitOrders(vec![heli.id]),
                PlayerCommand::AttackEntity {
                    player_id: obs.player_id,
                    unit_ids: vec![heli.id],
                    target_id: tid,
                    shift_queue: false,
                },
            );
            continue;
        }
        route_heli_hunter(obs, mem, field, heli, idx, ready_count, home, enemy, my_flank, queue);
    }
}

/// Picks the best air target: Engineers first in early raid, Tanks & production in wolfpack.
fn pick_air_target(
    obs: &BotObservation<'_>,
    mem: &TacticalMemory,
    heli: ObservedUnit,
    ready_count: usize,
) -> Option<u32> {
    let early = obs.tick < 220 * 20;
    let max_range = if heli.rocket_count > 0 { 42.0 } else { 30.0 };
    let mut best: Option<(f32, u32)> = None;

    for e in &obs.enemy_units {
        let d = (e.x - heli.x).hypot(e.z - heli.z);
        if d > max_range {
            continue;
        }
        let aa_near = obs
            .enemy_units
            .iter()
            .filter(|o| o.kind == UnitKind::Infantry && (o.x - e.x).hypot(o.z - e.z) < 32.0)
            .count();
        let max_aa = if ready_count >= 4 { 4 } else if ready_count >= 2 { 2 } else { 1 };
        if aa_near > max_aa {
            continue;
        }
        let prio = match e.kind {
            UnitKind::Engineer => if early { 5.2 } else { 3.2 },
            UnitKind::Tank => if heli.rocket_count >= 2 { 4.5 } else { 0.8 },
            UnitKind::Helicopter => if heli.rocket_count >= 2 { 3.8 } else { 0.4 },
            UnitKind::Infantry => {
                if aa_near <= 1 { 2.2 } else { 0.8 }
            }
        };
        let hp_bonus = (1.0 - e.hp / e.max_hp.max(1.0)) * 1.4;
        let score = prio + hp_bonus - d * 0.05;
        if best.is_none_or(|(s, _)| score > s) {
            best = Some((score, e.id));
        }
    }

    if let Some((_, id)) = best {
        return Some(id);
    }
    if heli.rocket_count >= 3 || matches!(mem.mode, StrategicMode::Push | StrategicMode::AllIn) {
        return pick_focus_target(obs, heli.x, heli.z, 40.0, true).or_else(|| {
            obs.enemy_buildings
                .iter()
                .filter(|b| b.kind.is_production() && (b.x - heli.x).hypot(b.z - heli.z) <= 42.0)
                .min_by(|a, b| (a.x - heli.x).hypot(a.z - heli.z).total_cmp(&(b.x - heli.x).hypot(b.z - heli.z)))
                .map(|b| b.id)
        });
    }
    None
}

fn try_reload(obs: &BotObservation<'_>, mem: &TacticalMemory, heli: ObservedUnit, has_pad: bool, queue: &mut CmdQueue) -> bool {
    let needs = heli.rocket_count <= 2
        || (heli.hp < heli.max_hp * 0.56 && heli.rocket_count < 8)
        || heli.hp < heli.max_hp * 0.42;
    if has_pad && needs && mem.ready(heli.id, obs.tick, 28) {
        queue.push_sub(
            CommandPriority::CriticalSurvival,
            10,
            CmdEffect::HeliReload(vec![heli.id]),
            PlayerCommand::HelipadReload {
                player_id: obs.player_id,
                heli_ids: vec![heli.id],
                helipad_id: 0,
                shift_queue: false,
            },
        );
        return true;
    }
    false
}

fn try_evade_aa(
    obs: &BotObservation<'_>,
    mem: &TacticalMemory,
    heli: ObservedUnit,
    ready_count: usize,
    queue: &mut CmdQueue,
) -> bool {
    let aa: Vec<&ObservedUnit> = obs
        .enemy_units
        .iter()
        .filter(|e| e.kind == UnitKind::Infantry && (e.x - heli.x).hypot(e.z - heli.z) < 33.0)
        .collect();
    let flee_thresh = if ready_count >= 4 { 4 } else if ready_count >= 3 { 3 } else { 2 };
    if aa.len() < flee_thresh || !mem.ready(heli.id, obs.tick, 24) {
        return false;
    }
    let ax = aa.iter().map(|e| e.x).sum::<f32>() / aa.len() as f32;
    let az = aa.iter().map(|e| e.z).sum::<f32>() / aa.len() as f32;
    let d = dir_norm(ax, az, heli.x, heli.z);
    let (rx, rz) = crate::geo::clamp_map(obs, heli.x + d.0 * 26.0, heli.z + d.1 * 26.0, 6.0);
    queue.push_sub(
        CommandPriority::TacticalMicro,
        36,
        CmdEffect::UnitOrders(vec![heli.id]),
        PlayerCommand::Move {
            player_id: obs.player_id,
            unit_ids: vec![heli.id],
            x: rx,
            z: rz,
            shift_queue: false,
        },
    );
    true
}

/// Launches airborne Engineer Derrick steals OR behind-the-lines Infantry drops!
#[allow(clippy::too_many_arguments)]
fn try_start_drop(
    obs: &BotObservation<'_>,
    mem: &TacticalMemory,
    field: &InfluenceField,
    heli: ObservedUnit,
    home: (f32, f32),
    enemy: (f32, f32),
    flank_sign: f32,
    queue: &mut CmdQueue,
) -> bool {
    if heli.hp < heli.max_hp * 0.78
        || heli.rocket_count < 6
        || mem.transport_drop.contains_key(&heli.id)
        || obs.tick.saturating_sub(mem.last_transport_tick) < 40 * 20
        || !mem.ready(heli.id, obs.tick, 40)
    {
        return false;
    }
    // Prefer a distant undefended Oil Derrick for Engineer + Infantry air drop!
    let drop_target = obs
        .oil_derricks
        .iter()
        .filter(|d| {
            d.team != obs.team_id
                && (d.x - home.0).hypot(d.z - home.1) > 64.0
                && field.threat_at(d.x, d.z) < 2.2
        })
        .min_by(|a, b| (a.x - enemy.0).hypot(a.z - enemy.1).total_cmp(&(b.x - enemy.0).hypot(b.z - enemy.1)))
        .map(|d| (d.x, d.z));

    let eng_near = obs
        .my_units
        .iter()
        .filter(|u| u.kind == UnitKind::Engineer && !u.is_docked() && !u.is_garrisoned())
        .filter(|u| !mem.pending_build.is_some_and(|pb| pb.eng_id == u.id) && !queue.has_build_order_for(u.id))
        .find(|u| (u.x - heli.x).hypot(u.z - heli.z) < 34.0);
    let inf_near: Vec<u32> = obs
        .my_units
        .iter()
        .filter(|u| u.kind == UnitKind::Infantry && !u.is_docked() && !u.is_garrisoned())
        .filter(|u| (u.x - heli.x).hypot(u.z - heli.z) < 34.0)
        .take(4)
        .map(|u| u.id)
        .collect();

    let (passengers, raw_drop) = if let (Some(dt), Some(eng)) = (drop_target, eng_near) {
        let mut ids = vec![eng.id];
        ids.extend(inf_near.into_iter().take(2));
        (ids, dt)
    } else if inf_near.len() >= 3 && obs.tick >= 180 * 20 {
        // Rear strike drop behind the enemy's base along the opposite flank!
        let rear = crate::geo::flank_waypoint(obs, home.0, home.1, enemy.0, enemy.1, -flank_sign, 0.92, 42.0);
        (inf_near, rear)
    } else {
        return false;
    };

    let (dx, dz) = obs.find_nearest_fair_passable(UnitKind::Tank, raw_drop.0, raw_drop.1, 10);
    queue.push_sub(
        CommandPriority::TacticalMicro, 58,
        CmdEffect::TransportLaunch { heli_id: heli.id, drop_pos: (dx, dz) },
        PlayerCommand::LoadTransport { player_id: obs.player_id, unit_ids: passengers, target_id: heli.id, shift_queue: false },
    );
    true
}

fn handle_drop_flight(obs: &BotObservation<'_>, mem: &TacticalMemory, heli: ObservedUnit, queue: &mut CmdQueue) {
    let Some(&(dx, dz)) = mem.transport_drop.get(&heli.id) else { return };
    let threat_at_drop = nearest_enemy_combat(obs, dx, dz, 22.0).is_some_and(|(e, _)| e.kind == UnitKind::Tank);
    if ((heli.x - dx).hypot(heli.z - dz) < 11.0 || threat_at_drop && (heli.x - dx).hypot(heli.z - dz) < 28.0) && mem.ready(heli.id, obs.tick, 24) {
        queue.push_sub(CommandPriority::TacticalMicro, 34, CmdEffect::TransportDone(heli.id), PlayerCommand::UnloadTransport { player_id: obs.player_id, unit_ids: vec![heli.id], here: true, x: heli.x, z: heli.z, shift_queue: false });
    } else if mem.ready(heli.id, obs.tick, 45) {
        queue.push_sub(CommandPriority::ArmyMovement, 84, CmdEffect::UnitOrders(vec![heli.id]), PlayerCommand::Move { player_id: obs.player_id, unit_ids: vec![heli.id], x: dx, z: dz, shift_queue: false });
    }
}

#[allow(clippy::too_many_arguments)]
fn route_heli_hunter(
    obs: &BotObservation<'_>, mem: &TacticalMemory, field: &InfluenceField, heli: ObservedUnit,
    idx: usize, ready_count: usize, home: (f32, f32), enemy: (f32, f32), flank_sign: f32, queue: &mut CmdQueue,
) {
    let side = if idx % 2 == 0 { flank_sign } else { -flank_sign };
    let dest = if matches!(mem.mode, StrategicMode::Defend) {
        nearest_enemy_combat(obs, home.0, home.1, 64.0).map_or(home, |(e, _)| (e.x, e.z))
    } else if obs.tick < 190 * 20 && ready_count <= 2 {
        // Opening Heli #1 flies straight along outer flank to snipe enemy Engineers building Derricks/Factory!
        if let Some(eng) = obs.enemy_units.iter().find(|e| e.kind == UnitKind::Engineer) {
            (eng.x, eng.z)
        } else {
            obs.oil_derricks
                .iter()
                .filter(|d| d.team != obs.team_id && (d.x - home.0).hypot(d.z - home.1) > 70.0 && field.threat_at(d.x, d.z) < 4.5)
                .min_by(|a, b| (a.x - enemy.0).hypot(a.z - enemy.1).total_cmp(&(b.x - enemy.0).hypot(b.z - enemy.1)))
                .map(|d| (d.x, d.z))
                .unwrap_or_else(|| crate::geo::flank_waypoint(obs, home.0, home.1, enemy.0, enemy.1, side, 0.72, 46.0))
        }
    } else if matches!(mem.mode, StrategicMode::Push | StrategicMode::AllIn) && ready_count >= 3 {
        mem.remembered_enemy_buildings.first().map_or(enemy, |b| (b.x, b.z))
    } else if let Some((tcx, tcz)) = army_centroid(obs, Some(UnitKind::Tank)) {
        (tcx, tcz)
    } else {
        crate::geo::flank_waypoint(obs, home.0, home.1, enemy.0, enemy.1, side, 0.65, 50.0)
    };
    let (dx, dz) = crate::geo::clamp_map(obs, dest.0, dest.1, 6.0);
    queue.push_sub(CommandPriority::ArmyMovement, 108, CmdEffect::UnitOrders(vec![heli.id]), PlayerCommand::AttackMove { player_id: obs.player_id, unit_ids: vec![heli.id], x: dx, z: dz, shift_queue: false });
}

/// Infantry screen home, fortify at captured Derricks, and stay ready near Helipads for drops.
fn micro_infantry(obs: &BotObservation<'_>, mem: &mut TacticalMemory, _field: &InfluenceField, queue: &mut CmdQueue) {
    let home = mem.home(obs);
    let enemy = mem.enemy_anchor(obs);
    let infs: Vec<_> = obs
        .my_units
        .iter()
        .filter(|u| u.kind == UnitKind::Infantry && !u.is_docked() && !u.is_garrisoned())
        .copied()
        .collect();
    if infs.is_empty() || obs.tick.saturating_sub(mem.last_inf_group_tick) < 75 {
        return;
    }
    let mut advance = Vec::new();
    let mut fortify = Vec::new();
    for inf in infs {
        if let Some((e, d)) = nearest_enemy_combat(obs, inf.x, inf.z, 32.0) {
            if !inf.is_fortified() && !inf.is_fortifying() && d > 16.0 {
                fortify.push(inf.id);
            } else if mem.ready(inf.id, obs.tick, 45) {
                queue.push_sub(
                    CommandPriority::TacticalMicro, 66, CmdEffect::UnitOrders(vec![inf.id]),
                    PlayerCommand::AttackEntity { player_id: obs.player_id, unit_ids: vec![inf.id], target_id: e.id, shift_queue: false },
                );
            }
        } else if !inf.is_fortified() {
            advance.push(inf.id);
        }
    }
    if !fortify.is_empty() {
        queue.push_sub(
            CommandPriority::TacticalMicro,
            72,
            CmdEffect::InfGroupMove(fortify.clone()),
            PlayerCommand::Fortify { player_id: obs.player_id, unit_ids: fortify, enable: Some(true), shift_queue: false },
        );
    }
    if !advance.is_empty() {
        let dest = if matches!(mem.mode, StrategicMode::Defend) {
            nearest_enemy_combat(obs, home.0, home.1, 56.0).map_or(home, |(e, _)| (e.x, e.z))
        } else if matches!(mem.mode, StrategicMode::Push | StrategicMode::AllIn) {
            army_centroid(obs, Some(UnitKind::Tank)).unwrap_or_else(|| safe_staging_point(obs, home, enemy, 0.48))
        } else {
            army_centroid(obs, Some(UnitKind::Tank)).unwrap_or_else(|| safe_staging_point(obs, home, enemy, 0.25))
        };
        let (dx, dz) = obs.find_nearest_fair_passable(UnitKind::Infantry, dest.0, dest.1, 10);
        queue.push_sub(
            CommandPriority::ArmyMovement,
            124,
            CmdEffect::InfGroupMove(advance.clone()),
            PlayerCommand::AttackMove { player_id: obs.player_id, unit_ids: advance, x: dx, z: dz, shift_queue: false },
        );
    }
}

/// Late Tanks act as a forward anchor protecting territory and closing under air cover.
fn micro_tanks(
    obs: &BotObservation<'_>,
    mem: &mut TacticalMemory,
    field: &InfluenceField,
    params: &Params,
    queue: &mut CmdQueue,
) {
    let tanks: Vec<_> = obs
        .my_units
        .iter()
        .filter(|u| u.kind == UnitKind::Tank && !u.is_docked())
        .copied()
        .collect();
    if tanks.is_empty() {
        return;
    }
    let home = mem.home(obs);
    let enemy = mem.enemy_anchor(obs);
    let has_fac = obs.my_buildings.iter().any(|b| b.kind == BuildingKind::Factory && b.is_complete());
    let mut group = Vec::new();
    let mut engaged = Vec::new();
    for t in tanks {
        if mem.docking_tanks.contains_key(&t.id) {
            continue;
        }
        let hp = t.hp / t.max_hp.max(1.0);
        if has_fac && hp < params.tank_dock_hp && mem.ready(t.id, obs.tick, 40) {
            queue.push_sub(CommandPriority::CriticalSurvival, 18, CmdEffect::TankDock(t.id), PlayerCommand::RepairAtBuilding { player_id: obs.player_id, unit_ids: vec![t.id], building_id: 0, shift_queue: false });
            continue;
        }
        if hp < params.tank_reverse_hp && mem.ready(t.id, obs.tick, 44) && try_reverse_tank(obs, mem, field, &t, queue) {
            continue;
        }
        if nearest_enemy_combat(obs, t.x, t.z, 48.0).is_some() {
            engaged.push(t);
        } else {
            group.push(t.id);
        }
    }
    if !engaged.is_empty() && obs.tick.saturating_sub(mem.last_focus_tick) >= 36 {
        let targets = assign_no_overkill_targets(obs, &engaged, true, 50.0);
        for (tid, vids) in targets {
            queue.push_sub(
                CommandPriority::TacticalMicro,
                52,
                CmdEffect::TankFocus(vids.clone()),
                PlayerCommand::AttackEntity { player_id: obs.player_id, unit_ids: vids, target_id: tid, shift_queue: false },
            );
        }
    }
    // Also keep Tanks pushing slightly ahead of / alongside Helis in Push/AllIn so Bazookas split fire!
    if !group.is_empty() && obs.tick.saturating_sub(mem.last_tank_group_tick) >= 68 {
        let dest = if matches!(mem.mode, StrategicMode::Push | StrategicMode::AllIn) {
            mem.remembered_enemy_buildings
                .first()
                .map(|b| (b.x, b.z))
                .or_else(|| army_centroid(obs, Some(UnitKind::Helicopter)))
                .unwrap_or(enemy)
        } else if field.threat_at(home.0, home.1) > 2.0 {
            home
        } else {
            safe_staging_point(obs, home, enemy, 0.26)
        };
        let (dx, dz) = obs.find_nearest_fair_passable(UnitKind::Tank, dest.0, dest.1, 10);
        queue.push_sub(
            CommandPriority::ArmyMovement,
            116,
            CmdEffect::TankGroupMove(group.clone(), Some(TankRole::MainLine)),
            PlayerCommand::AttackMove { player_id: obs.player_id, unit_ids: group, x: dx, z: dz, shift_queue: false },
        );
    }
}

fn plan_support(
    obs: &BotObservation<'_>,
    mem: &TacticalMemory,
    params: &Params,
    saving_for: f32,
    queue: &mut CmdQueue,
) {
    let free_cr = (obs.economy.credits - saving_for).max(0.0);
    let can_arty = obs.my_buildings.iter().any(|b| b.kind == BuildingKind::Factory)
        || free_cr >= COST_ARTY + 1200.0;
    if can_arty && obs.economy.artillery_cooldown_sec <= 0.01 && free_cr >= COST_ARTY {
        // Artillery clears massed AA Bazookas & clusters that block Helicopters!
        if let Some((ax, az, _)) = best_artillery_target(obs, params.artillery_min_value.min(620.0), 11.5) {
            queue.push_sub(
                CommandPriority::TacticalMicro,
                40,
                CmdEffect::ArtillerySent,
                PlayerCommand::ArtilleryCall { player_id: obs.player_id, x: ax, z: az },
            );
        }
    }
    if obs.economy.smoke_cooldown_sec <= 0.01 && free_cr >= COST_SMOKE + 350.0 {
        if let Some(heli) = obs.my_units.iter().find(|u| u.kind == UnitKind::Helicopter && u.hp < u.max_hp * 0.55) {
            if let Some((e, _)) = nearest_enemy_combat(obs, heli.x, heli.z, 34.0) {
                let (sx, sz) = (heli.x + (e.x - heli.x) * 0.4, heli.z + (e.z - heli.z) * 0.4);
                if obs.fow_at(sx, sz) != FowState::Unexplored {
                    queue.push_sub(
                        CommandPriority::TacticalMicro,
                        42,
                        CmdEffect::None,
                        PlayerCommand::SmokeCall { player_id: obs.player_id, x: sx, z: sz },
                    );
                }
            }
        }
    }
    if !obs.ally_units.is_empty() && obs.tick.saturating_sub(mem.last_ping_tick) >= 260 {
        if let Some((cx, cz)) = army_centroid(obs, Some(UnitKind::Helicopter)) {
            queue.push_sub(
                CommandPriority::Housekeeping,
                225,
                CmdEffect::PingSent(0),
                PlayerCommand::MapPing { player_id: obs.player_id, kind: MapPingKind::Attack, x: cx, z: cz },
            );
        }
    }
}
