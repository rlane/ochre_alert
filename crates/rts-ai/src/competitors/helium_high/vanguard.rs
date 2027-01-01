//! `vanguard` game plan: Infantry Screen into Early Helipad Gunships & Follow-up Tanks.
//!
//! Opening: Barracks #1 (`t=1s`) -> 3 Engineers (2 in 2v2) + 8-10 Infantry first (holds
//! rushes and secures Oil Derricks) -> Helipad #1 (`~t=115-145s`) -> 2-4 Gunships raiding
//! undefended Oil Derricks, Engineers, and Tank rear armor (evading AA Bazooka blobs).
//! Transitions straight into Factory #1 (`~t=3:30-4:15`) so combined-arms Tanks and
//! Gunships close out the match decisively.
//! Distinct from `iron_line` (Factory-first `2:10`, lean Infantry, no early Helipad) and
//! `spearhead` (dual-Barracks pure Infantry blitz onto production, no Helipad).

use rts_sim::types::{BuildingKind, PlayerCommand, UnitKind};

use crate::apm::CommandPriority;
use crate::observe::{BotObservation, ObservedUnit};

use super::cmd::{CmdEffect, CmdQueue};
use super::defense::{
    assess_defense, pick_production_target, threatened_building_enemy, DefensePosture,
};
use super::field::{dir_norm, InfluenceField};
use super::genes::Params;
use super::intel::{nearest_enemy_combat, pick_focus_target};
use super::memory::{StrategicMode, TacticalMemory};
use super::plans::{
    count_b, count_u, plan_basic_rallies, plan_basic_support, queue_units, try_place_building_dir,
};

const COST_BARRACKS: f32 = 1200.0;
const COST_HELIPAD: f32 = 1400.0;
const COST_FACTORY: f32 = 2000.0;
const COST_ENG: f32 = 100.0;
const COST_INF: f32 = 80.0;
const COST_HELI: f32 = 550.0;
const COST_TANK: f32 = 400.0;

/// Runs one full decision tick for the air-first `vanguard` plan.
pub fn run_vanguard(
    obs: &BotObservation<'_>,
    mem: &mut TacticalMemory,
    field: &InfluenceField,
    params: &Params,
    is_2v2: bool,
    queue: &mut CmdQueue,
) {
    let posture = assess_defense(obs, mem, is_2v2);
    update_mode(obs, mem, field, posture, is_2v2);
    let saving_for = plan_economy(obs, mem, posture, is_2v2, queue);
    let has_pad = obs.my_buildings.iter().any(|b| b.kind == BuildingKind::Helipad);
    super::engineers::micro_engineers(obs, mem, field, has_pad, queue);
    super::infantry::micro_infantry(obs, mem, field, queue);
    micro_vanguard_helis(obs, mem, queue);
    super::armor::micro_tanks(obs, mem, field, params, queue);
    let fac_done = obs.my_buildings.iter().any(|b| b.kind == BuildingKind::Factory && b.is_complete());
    let live_tanks = count_u(obs, UnitKind::Tank);
    if fac_done && (live_tanks >= 2 || posture.rush_alert) {
        plan_basic_support(obs, mem, saving_for, live_tanks >= 2, 700.0, Some(UnitKind::Helicopter), queue);
    }
}

/// Uses power-gated staging against the Bayesian enemy prior so `vanguard` stops throwing small waves into fog.
fn update_mode(
    obs: &BotObservation<'_>,
    mem: &mut TacticalMemory,
    field: &InfluenceField,
    posture: DefensePosture,
    is_2v2: bool,
) {
    let tick = obs.tick;
    let (my_pow, team_pow, _, my_tanks, my_helis, enemy_tanks) = super::intel::assess_forces(obs);
    let my_inf = count_u(obs, UnitKind::Infantry);
    let (hx, hz) = mem.home(obs);
    let has_pad = obs.my_buildings.iter().any(|b| b.kind == BuildingKind::Helipad && b.is_complete());
    let has_fac = obs.my_buildings.iter().any(|b| b.kind == BuildingKind::Factory && b.is_complete());
    let base_hit = obs.my_buildings.iter().any(|b| b.is_damaged());
    let finishing = super::defense::pick_finish_target(obs, mem).is_some();
    let threat_home = !finishing && (threatened_building_enemy(obs).is_some()
        || (tick < 210 * 20 && posture.enemy_inf_near >= 3 && my_inf < posture.desired_inf.min(16) && my_tanks == 0)
        || (base_hit && (posture.enemy_inf_near >= 2 || posture.enemy_tanks_near >= 1 || posture.enemy_heli_near >= 1))
        || obs.enemy_units.iter().any(|e| {
            matches!(e.kind, UnitKind::Tank | UnitKind::Helicopter)
                && (e.x - hx).hypot(e.z - hz) < 46.0
        }));
    let held = tick.saturating_sub(mem.mode_since_tick);
    let eval_pow = if is_2v2 { team_pow } else { my_pow };
    let air_armor = my_helis + my_tanks;
    let eff_enemy = field.bayesian_enemy_power;

    let desired = if finishing {
        StrategicMode::AllIn
    } else if threat_home {
        StrategicMode::Defend
    } else if !has_pad && tick < 210 * 20 {
        StrategicMode::Opening
    } else if has_fac && ((my_tanks >= 6 && eval_pow >= eff_enemy * 1.10) || (air_armor >= 7 && eval_pow >= eff_enemy * 1.20 && enemy_tanks + 2 <= air_armor) || (tick >= 10 * 60 * 20 && my_tanks >= 4)) {
        StrategicMode::AllIn
    } else if (has_fac && air_armor >= 5 && eval_pow >= eff_enemy * 1.05) || (has_pad && my_helis >= 2 && my_inf >= 12 && enemy_tanks == 0) {
        StrategicMode::Push
    } else {
        StrategicMode::Stage
    };

    if desired != mem.mode {
        let sticky_defend = mem.mode == StrategicMode::Defend && held < 120;
        let sticky_push = matches!(mem.mode, StrategicMode::Push | StrategicMode::AllIn)
            && desired == StrategicMode::Stage
            && held < 360
            && air_armor >= 4;
        if !sticky_defend && !sticky_push {
            mem.mode = desired;
            mem.mode_since_tick = tick;
        }
    }
}

/// Economy: Barracks #1 -> fast Helipad #1 (`~1:30-1:45`) -> Factory #1 (`~3:15-4:00`) -> Tanks + Gunships.
fn plan_economy(
    obs: &BotObservation<'_>,
    mem: &mut TacticalMemory,
    posture: DefensePosture,
    is_2v2: bool,
    queue: &mut CmdQueue,
) -> f32 {
    let mut budget = obs.economy.credits;
    let mut rem_sup = obs.remaining_supply();
    let eff_bar = count_b(obs, BuildingKind::Barracks)
        + usize::from(mem.pending_build.is_some_and(|p| p.kind == BuildingKind::Barracks));
    let eff_pad = count_b(obs, BuildingKind::Helipad)
        + usize::from(mem.pending_build.is_some_and(|p| p.kind == BuildingKind::Helipad));
    let eff_fac = count_b(obs, BuildingKind::Factory)
        + usize::from(mem.pending_build.is_some_and(|p| p.kind == BuildingKind::Factory));
    let pending_cost = mem.pending_build.map_or(0.0, |pb| match pb.kind {
        BuildingKind::Barracks => COST_BARRACKS,
        BuildingKind::Helipad => COST_HELIPAD,
        BuildingKind::Factory => COST_FACTORY,
        _ => 0.0,
    });

    let live_eng = count_u(obs, UnitKind::Engineer);
    let eng_in_flight = mem.eng_in_flight();
    let zero_eng_rescue = live_eng == 0 && eng_in_flight == 0;
    let live_inf = count_u(obs, UnitKind::Infantry);
    let live_helis = count_u(obs, UnitKind::Helicopter);
    let q_helis: usize = obs.my_buildings.iter().filter(|b| b.kind == BuildingKind::Helipad).map(|b| b.queue_len).sum();
    let pad_done = obs.my_buildings.iter().any(|b| b.kind == BuildingKind::Helipad && b.is_complete());
    let fac_done = obs.my_buildings.iter().any(|b| b.kind == BuildingKind::Factory && b.is_complete());
    let live_tanks = count_u(obs, UnitKind::Tank);
    let income = obs.economy.passive_income_per_sec;
    // Never treat 1 Helicopter as rush immunity — 20 soldiers vaporize a lone Heli in 1 volley!
    // Scale enemy Infantry totals for 2v2 (two opposing players combined).
    let en_inf_cnt = obs.enemy_units.iter().filter(|e| e.kind == UnitKind::Infantry).count();
    let rush_en_thresh = if is_2v2 { 12 } else { 6 };
    let rush_peak_thresh = if is_2v2 { 16 } else { 8 };
    let under_rush = obs.tick < 240 * 20
        && live_tanks < 2
        && (posture.enemy_inf_near >= 2
            || (posture.rush_alert && (en_inf_cnt >= rush_en_thresh || mem.enemy_inf_peak >= rush_peak_thresh)))
        && live_inf < posture.desired_inf.max(14).min(20);
    let screen_min: usize = if is_2v2 { 10 } else { 12 };
    let safe_for_pad = mem.mode != StrategicMode::Defend
        && !obs.my_buildings.iter().any(|b| b.is_damaged())
        && posture.enemy_inf_near < 3
        && !under_rush;

    let saving_for = if pending_cost > 0.0 {
        pending_cost
    } else {
        let siege_at_home = obs.my_buildings.iter().any(|b| b.is_damaged()) || posture.enemy_inf_near >= 3 || mem.mode == StrategicMode::Defend;
        let need_fac_first = eff_fac == 0 && (mem.seen_enemy_tank || obs.tick >= 225 * 20);
        let want = if eff_bar == 0 {
            Some((BuildingKind::Barracks, COST_BARRACKS, true, false))
        } else if eff_pad == 0 && !need_fac_first {
            // Train an Infantry screen nonstop first; never bypass into Helipad with a rush active!
            if siege_at_home && eff_bar == 1 && obs.tick >= 120 * 20 && live_tanks == 0 && budget >= COST_BARRACKS {
                Some((BuildingKind::Barracks, COST_BARRACKS, false, true))
            } else if !safe_for_pad || live_inf < screen_min {
                None
            } else {
                Some((BuildingKind::Helipad, COST_HELIPAD, live_inf >= screen_min, true))
            }
        } else if eff_fac == 0 && (pad_done || live_helis + q_helis >= 1 || obs.tick >= 175 * 20 || mem.seen_enemy_tank || budget >= 2000.0) {
            if siege_at_home && live_inf < 12 && !mem.seen_enemy_tank && budget < 2600.0 {
                None
            } else {
                Some((BuildingKind::Factory, COST_FACTORY, !under_rush && live_inf >= 10, true))
            }
        } else if eff_pad == 0 {
            if !safe_for_pad || live_inf < screen_min {
                None
            } else {
                Some((BuildingKind::Helipad, COST_HELIPAD, false, true))
            }
        } else if eff_fac == 1 && fac_done && ((income >= 17.5 && budget >= 1900.0) || budget >= 2300.0) {
            Some((BuildingKind::Factory, COST_FACTORY, false, false))
        } else if eff_pad == 1 && pad_done && fac_done && live_tanks >= 4 && budget >= 2100.0 {
            Some((BuildingKind::Helipad, COST_HELIPAD, false, true))
        } else {
            None
        };
        if let Some((kind, cost, must_save, backline)) = want {
            try_place_building_dir(obs, mem, kind, cost, backline, &mut budget, queue)
                .unwrap_or(if must_save { cost } else { 0.0 })
        } else {
            0.0
        }
    };

    let repair_buf = if obs.my_buildings.iter().any(|b| b.is_damaged()) { 40.0 } else { 10.0 };
    let reserve = if zero_eng_rescue { 0.0 } else { saving_for.max(pending_cost) };
    let mut prod_budget = (budget - reserve - repair_buf).max(0.0);

    // Launch 1 Gunship immediately, save for Factory #1 so armor lands ~40s earlier, then scale to 2-4.
    let target_helis: usize = if eff_pad == 0 {
        0
    } else if fac_done && live_tanks >= 6 && budget >= 1100.0 {
        4
    } else if fac_done && live_tanks >= 3 {
        3
    } else if eff_fac >= 1 {
        2
    } else {
        1
    };
    let need_helis = target_helis.saturating_sub(live_helis + q_helis);
    if need_helis > 0 && eff_pad > 0 {
        let heli_early = (!fac_done && live_helis + q_helis < 1) || (pad_done && live_tanks >= 2 && live_helis + q_helis < 2);
        let mut hb = if heli_early && !zero_eng_rescue && !under_rush {
            (budget - pending_cost - repair_buf).max(0.0)
        } else {
            prod_budget
        };
        queue_units(obs, BuildingKind::Helipad, UnitKind::Helicopter, need_helis.min(2), COST_HELI, 4, 9, &mut hb, &mut budget, &mut rem_sup, queue);
        prod_budget = (budget - reserve - repair_buf).max(0.0);
    }

    if eff_fac > 0 {
        let mut tb = if fac_done && saving_for != COST_FACTORY && !zero_eng_rescue {
            (budget - pending_cost - repair_buf).max(0.0)
        } else {
            prod_budget
        };
        queue_units(obs, BuildingKind::Factory, UnitKind::Tank, 10, COST_TANK, 3, 10, &mut tb, &mut budget, &mut rem_sup, queue);
        prod_budget = (budget - reserve - repair_buf).max(0.0);
    }

    let target_eng: usize = if is_2v2 { 2 } else { 3 };
    let q_bar: usize = obs.my_buildings.iter().filter(|b| b.kind == BuildingKind::Barracks).map(|b| b.queue_len).sum();
    let need_eng = target_eng.saturating_sub(live_eng + eng_in_flight);
    let base_inf: usize = if posture.heavy_air && live_tanks >= 3 {
        14
    } else if !pad_done {
        screen_min + 2
    } else if fac_done {
        12
    } else {
        screen_min
    };
    let target_inf = if under_rush { base_inf.max(posture.desired_inf.max(16).min(22)) } else { base_inf };
    let est_inf_q = q_bar.saturating_sub(eng_in_flight);
    let keep_bar_busy = under_rush || live_inf < screen_min || (!pad_done && live_inf < screen_min + 2) || live_eng < target_eng.min(2);
    let mut bar_budget = if zero_eng_rescue {
        (budget - repair_buf).max(0.0)
    } else if keep_bar_busy {
        (budget - pending_cost - repair_buf).max(0.0)
    } else {
        prod_budget
    };
    let mut eng_rem = need_eng;
    let mut inf_rem = if zero_eng_rescue && bar_budget < COST_ENG + COST_INF { 0 } else { target_inf.saturating_sub(live_inf + est_inf_q) };
    for b in &obs.my_buildings {
        if b.kind != BuildingKind::Barracks || b.queue_len >= 2 {
            continue;
        }
        if eng_rem > 0 && bar_budget >= COST_ENG && rem_sup >= 1 && (b.queue_len == 0 || live_eng < 2) {
            queue.push_sub(CommandPriority::MacroProduction, 14, CmdEffect::None, PlayerCommand::QueueUnit { player_id: obs.player_id, building_id: b.id, kind: UnitKind::Engineer });
            bar_budget -= COST_ENG;
            rem_sup = rem_sup.saturating_sub(1);
            eng_rem -= 1;
        } else if inf_rem > 0 && bar_budget >= COST_INF && rem_sup >= 1 {
            queue.push_sub(CommandPriority::MacroProduction, 18, CmdEffect::None, PlayerCommand::QueueUnit { player_id: obs.player_id, building_id: b.id, kind: UnitKind::Infantry });
            bar_budget -= COST_INF;
            rem_sup = rem_sup.saturating_sub(1);
            inf_rem -= 1;
        }
    }

    plan_basic_rallies(obs, mem, 0.30, queue);
    saving_for
}

/// Aggressive Gunship wing: snipe Engineers/Tanks from flanks, reload safely, spot for Tanks.
fn micro_vanguard_helis(obs: &BotObservation<'_>, mem: &mut TacticalMemory, queue: &mut CmdQueue) {
    let has_pad = obs.my_buildings.iter().any(|b| b.kind == BuildingKind::Helipad && b.is_complete());
    let home = mem.home(obs);
    let enemy = mem.enemy_anchor(obs);
    let helis: Vec<_> = obs.my_units.iter().filter(|u| u.kind == UnitKind::Helicopter && !u.is_docked()).copied().collect();
    let ready = helis.iter().filter(|h| !mem.reloading_helis.contains(&h.id) && h.rocket_count >= 4 && h.hp > h.max_hp * 0.48).count();
    for h in helis {
        micro_one_heli(obs, mem, h, has_pad, ready, home, enemy, queue);
    }
}

/// Single-Helicopter raid, AA evasion, reload, and flank sweep decision.
#[allow(clippy::too_many_arguments)]
fn micro_one_heli(
    obs: &BotObservation<'_>,
    mem: &TacticalMemory,
    heli: ObservedUnit,
    has_pad: bool,
    ready: usize,
    home: (f32, f32),
    enemy: (f32, f32),
    queue: &mut CmdQueue,
) {
    if has_pad && mem.reloading_helis.contains(&heli.id) {
        return;
    }
    let needs_reload = heli.rocket_count <= 2 || heli.hp < heli.max_hp * 0.45 || (heli.hp < heli.max_hp * 0.58 && heli.rocket_count < 8);
    if has_pad && needs_reload && mem.ready(heli.id, obs.tick, 28) {
        queue.push_sub(CommandPriority::CriticalSurvival, 10, CmdEffect::HeliReload(vec![heli.id]), PlayerCommand::HelipadReload { player_id: obs.player_id, heli_ids: vec![heli.id], helipad_id: 0, shift_queue: false });
        return;
    }
    let aa: Vec<_> = obs.enemy_units.iter().filter(|e| e.kind == UnitKind::Infantry && (e.x - heli.x).hypot(e.z - heli.z) < 34.0).collect();
    if (aa.len() >= 2 || (aa.len() == 1 && heli.hp < heli.max_hp * 0.72)) && mem.ready(heli.id, obs.tick, 24) {
        let ax = aa.iter().map(|e| e.x).sum::<f32>() / aa.len() as f32;
        let az = aa.iter().map(|e| e.z).sum::<f32>() / aa.len() as f32;
        let d = dir_norm(ax, az, heli.x, heli.z);
        let (rx, rz) = crate::geo::clamp_map(obs, heli.x + d.0 * 26.0, heli.z + d.1 * 26.0, 6.0);
        queue.push_sub(CommandPriority::TacticalMicro, 34, CmdEffect::UnitOrders(vec![heli.id]), PlayerCommand::Move { player_id: obs.player_id, unit_ids: vec![heli.id], x: rx, z: rz, shift_queue: false });
        return;
    }
    if !mem.ready(heli.id, obs.tick, 34) {
        return;
    }
    if let Some((bid, bx, bz)) = super::defense::pick_finish_target(obs, mem) {
        if bid != 0 && (heli.x - bx).hypot(heli.z - bz) <= 32.0 {
            queue.push_sub(CommandPriority::TacticalMicro, 50, CmdEffect::UnitOrders(vec![heli.id]), PlayerCommand::AttackEntity { player_id: obs.player_id, unit_ids: vec![heli.id], target_id: bid, shift_queue: false });
        } else {
            queue.push_sub(CommandPriority::ArmyMovement, 96, CmdEffect::UnitOrders(vec![heli.id]), PlayerCommand::AttackMove { player_id: obs.player_id, unit_ids: vec![heli.id], x: bx, z: bz, shift_queue: false });
        }
        return;
    }
    // Prefer exposed Engineers, Helicopters, and Tanks within 30t rocket reach.
    let eng_target = obs.enemy_units.iter()
        .filter(|e| e.kind == UnitKind::Engineer && (e.x - heli.x).hypot(e.z - heli.z) <= 26.0)
        .filter(|e| obs.enemy_units.iter().filter(|o| o.kind == UnitKind::Infantry && (o.x - e.x).hypot(o.z - e.z) < 30.0).count() < 2)
        .min_by(|a, b| (a.x - heli.x).hypot(a.z - heli.z).total_cmp(&(b.x - heli.x).hypot(b.z - heli.z)))
        .map(|e| e.id);
    if let Some(tid) = eng_target.or_else(|| pick_focus_target(obs, heli.x, heli.z, 30.0, true)) {
        let (tx, tz) = obs.enemy_units.iter().find(|e| e.id == tid).map(|e| (e.x, e.z))
            .or_else(|| obs.enemy_buildings.iter().find(|b| b.id == tid).map(|b| (b.x, b.z)))
            .unwrap_or((heli.x, heli.z));
        let aa_near = obs.enemy_units.iter().filter(|o| o.kind == UnitKind::Infantry && (o.x - tx).hypot(o.z - tz) < 32.0).count();
        if aa_near < 2 || ready >= 3 {
            queue.push_sub(CommandPriority::TacticalMicro, 52, CmdEffect::UnitOrders(vec![heli.id]), PlayerCommand::AttackEntity { player_id: obs.player_id, unit_ids: vec![heli.id], target_id: tid, shift_queue: false });
            return;
        }
    }
    // Defend home yard if raided; otherwise raid undefended Derricks / flank enemy production.
    if mem.mode == StrategicMode::Defend {
        if let Some((e, _)) = nearest_enemy_combat(obs, home.0, home.1, 64.0) {
            queue.push_sub(CommandPriority::ArmyMovement, 88, CmdEffect::UnitOrders(vec![heli.id]), PlayerCommand::AttackMove { player_id: obs.player_id, unit_ids: vec![heli.id], x: e.x, z: e.z, shift_queue: false });
            return;
        }
    }
    let sign = if heli.id % 2 == 0 { mem.flank_sign } else { -mem.flank_sign };
    let dest = if ready >= 2 && matches!(mem.mode, StrategicMode::Push | StrategicMode::AllIn) {
        pick_production_target(obs, mem, home, true)
            .map(|(_, bx, bz)| crate::geo::flank_waypoint(obs, home.0, home.1, bx, bz, sign, 0.55, 48.0))
            .unwrap_or_else(|| crate::geo::flank_waypoint(obs, home.0, home.1, enemy.0, enemy.1, sign, 0.62, 52.0))
    } else if ready < 2 {
        super::intel::army_centroid(obs, Some(UnitKind::Tank))
            .or_else(|| super::intel::army_centroid(obs, Some(UnitKind::Infantry)))
            .unwrap_or(home)
    } else {
        obs.oil_derricks.iter()
            .filter(|d| d.team != obs.team_id && obs.enemy_units.iter().filter(|e| e.kind == UnitKind::Infantry && (e.x - d.x).hypot(e.z - d.z) < 32.0).count() < 2)
            .min_by(|a, b| (a.x - heli.x).hypot(a.z - heli.z).total_cmp(&(b.x - heli.x).hypot(b.z - heli.z)))
            .map(|d| (d.x, d.z))
            .unwrap_or_else(|| crate::geo::flank_waypoint(obs, home.0, home.1, enemy.0, enemy.1, sign, 0.65, 56.0))
    };
    queue.push_sub(CommandPriority::ArmyMovement, 112, CmdEffect::UnitOrders(vec![heli.id]), PlayerCommand::AttackMove { player_id: obs.player_id, unit_ids: vec![heli.id], x: dest.0, z: dest.1, shift_queue: false });
}
