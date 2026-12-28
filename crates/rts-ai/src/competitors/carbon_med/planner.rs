//! Macro economy scheduler: unit production queues, anti-rush scaling, and tech/ability reserves.

use rts_sim::types::{BuildingKind, FowState, UnitKind, NEUTRAL_ID};
use rts_sim::vars::{defaults, DefaultStats};
use crate::observe::BotObservation;

use super::genes::Params;
use super::memory::TacticalMemory;
use super::orders::PrioritizedCmd;
use super::placement::{desired_next_building, team_role_info, BuildingCounts, TechFocus};
use super::plans::Playbook;
use super::recon::{opp_base, step_clamped};

struct PlanState<'a> {
    obs: &'a BotObservation<'a>, params: &'a Params, bc: BuildingCounts, focus: TechFocus, allow_heavy: bool,
    unit_cap: usize, remaining_cap: usize, pending_eng: usize, effective_eng: usize, inf_count: usize, tank_count: usize, heli_count: usize,
    barracks_queued: usize, factory_queued: usize, helipad_queued: usize, is_2v2: bool, team_slot: usize, small_map: bool,
    has_factory: bool, has_helipad: bool, has_t2: bool, enemy_air: bool, attackers_near_base: usize, base_bldg_critical: bool, serious_emergency: bool,
    home_x: f32, home_z: f32, pre_t2_inf_goal: usize, budget: f32, avail: f32, saving_for_tech: f32, support_reserve: f32,
    want_arty_charge: bool, want_smoke_charge: bool, dominant_stalemate_arty: bool, enemy_tanks_vis: usize,
}

/// True while `Skybaron` has a completed Helipad, is not in a base emergency, and still needs its first Gunship.
fn is_skybaron_first_heli_wait(mem: &TacticalMemory, st: &PlanState<'_>) -> bool {
    mem.playbook == Playbook::Skybaron && st.has_helipad && !st.serious_emergency
        && mem.skybaron_helis_minted.is_empty() && st.helipad_queued == 0
}

/// Computes credit reserves for the next tech building and off-map Artillery or Smoke charges.
fn compute_tech_and_support_reserves(st: &mut PlanState<'_>, mem: &TacticalMemory) {
    let obs = st.obs;
    st.saving_for_tech = if let Some((next_bldg, _)) = desired_next_building(obs, mem, st.focus, st.allow_heavy, true) {
        let ncost = next_bldg.credit_cost() as f32;
        if next_bldg == BuildingKind::Barracks { if st.bc.barracks == 0 && !st.has_t2 { 0.0 } else { ncost } }
        else if !st.has_t2 {
            let eff_inf = st.inf_count + st.barracks_queued.saturating_sub(st.pending_eng);
            let rush_hold = mem.enemy_rush_detected || mem.enemy_rush_advancing || st.attackers_near_base >= 2;
            let min_lock_inf = if mem.playbook == Playbook::Skybaron {
                if rush_hold { 10 } else { 9 }
            } else if rush_hold {
                st.pre_t2_inf_goal.min(10)
            } else {
                10
            };
            let have_screen = st.effective_eng >= 2 && eff_inf >= st.pre_t2_inf_goal && (!mem.enemy_rush_advancing || st.attackers_near_base <= 2);
            let bank_overflow = st.effective_eng >= 2 && st.budget >= ncost && eff_inf >= min_lock_inf.saturating_sub(2) && st.attackers_near_base <= 1;
            let close_lock = st.budget >= (ncost - 360.0).max(1060.0) && st.effective_eng >= 1
                && (eff_inf >= min_lock_inf || bank_overflow)
                && (!mem.enemy_rush_advancing || eff_inf >= 10 || st.budget >= ncost - 220.0)
                && (st.attackers_near_base <= 2 || (eff_inf >= 10 && st.budget >= ncost - 300.0));
            let locked_in = st.budget >= 600.0 && st.effective_eng >= 2 && st.inf_count >= st.pre_t2_inf_goal && (!mem.enemy_rush_advancing || st.attackers_near_base <= 2);
            let enemies_68 = obs.enemy_units.iter().filter(|e| e.kind != UnitKind::Engineer && (e.x - st.home_x).powi(2) + (e.z - st.home_z).powi(2) < 68.0 * 68.0).count();
            let rush_stab = st.effective_eng >= 1 && mem.enemy_rush_detected && !mem.enemy_rush_advancing && enemies_68 <= 2 && st.attackers_near_base == 0 && st.inf_count >= 9 && !st.serious_emergency;
            if (have_screen || close_lock || locked_in || rush_stab) && (!st.serious_emergency || st.budget >= ncost - 120.0) { ncost } else { 0.0 }
        } else if next_bldg == BuildingKind::Helipad && st.bc.helipads == 0 && !st.serious_emergency {
            let sky_pad = mem.playbook == Playbook::Skybaron && st.bc.complete_factories >= 1
                && (st.tank_count >= 5 || st.budget >= 1150.0);
            let pure_air = st.enemy_air && mem.peak_enemy_air_seen >= 3 && st.tank_count >= 5 && (!st.is_2v2 || st.bc.ally_helipads == 0) && (mem.recent_enemy_tanks == 0 || st.bc.factories >= 2);
            if sky_pad || pure_air || (st.bc.factories >= 2 && st.tank_count >= 7 && st.factory_queued >= 1 && st.budget >= 1350.0) || st.budget >= 2050.0 { ncost } else { 0.0 }
        } else if next_bldg == BuildingKind::Helipad && st.bc.helipads == 1 && mem.playbook == Playbook::Skybaron && !st.serious_emergency && st.bc.factories >= 2 && (st.budget >= 1350.0 || st.factory_queued >= 1) {
            ncost
        } else if next_bldg == BuildingKind::Factory && st.bc.factories == 1 && !st.serious_emergency && st.tank_count >= 6 && (mem.saving_second_factory || st.budget >= 2150.0) {
            ncost
        } else if next_bldg == BuildingKind::Factory && st.bc.factories == 0 && st.has_helipad && (!st.serious_emergency || st.budget >= 1860.0)
            && ((mem.playbook == Playbook::Skybaron && ((mem.skybaron_helis_minted.len() + st.helipad_queued >= 1 && st.inf_count + st.barracks_queued.saturating_sub(st.pending_eng) >= 7) || (mem.enemy_rush_detected && st.inf_count + st.barracks_queued.saturating_sub(st.pending_eng) >= 11 && st.budget >= 950.0) || mem.skybaron_helis_minted.len() + st.helipad_queued >= 2 || obs.tick >= 2900 || st.budget >= 1500.0))
                || (mem.playbook != Playbook::Skybaron && (st.heli_count + st.helipad_queued >= 2 || st.budget >= 1150.0))) {
            ncost
        } else { 0.0 }
    } else { 0.0 };

    st.avail = if st.serious_emergency { st.budget } else { (st.budget - st.saving_for_tech).max(0.0) };
    st.enemy_tanks_vis = obs.enemy_units.iter().filter(|e| e.kind == UnitKind::Tank).count();
    let enemy_static = obs.enemy_units.iter().filter(|e| !e.is_moving() && (e.kind == UnitKind::Tank || (e.kind == UnitKind::Infantry && e.is_fortified()))).count();
    let team_tanks = st.tank_count + obs.ally_units.iter().filter(|u| u.kind == UnitKind::Tank && !u.is_docked()).count();
    let my_arty_slot = !st.is_2v2 || ((obs.tick / 1200) as usize + st.team_slot).is_multiple_of(2);
    let vis_enemy_prod = obs.enemy_buildings.iter().any(|b| b.kind.is_production() && obs.fow_at(b.x, b.z) == FowState::Visible);
    let rich_shroud_arty = (!obs.enemy_buildings.is_empty() || !mem.remembered_enemy_buildings.is_empty())
        && (st.bc.complete_factories >= 2 && st.budget >= 1450.0 || obs.effective_supply_used() >= 106);
    st.dominant_stalemate_arty = (vis_enemy_prod || rich_shroud_arty) && my_arty_slot
        && ((st.bc.complete_factories >= 2 && st.tank_count >= 6 && st.tank_count >= st.enemy_tanks_vis + 1)
            || (vis_enemy_prod && st.tank_count >= 7 && st.tank_count >= st.enemy_tanks_vis + 3 && obs.tick >= 8400)
            || (vis_enemy_prod && st.is_2v2 && st.tank_count >= 4 && team_tanks >= 8 && team_tanks >= st.enemy_tanks_vis * 2 + 2 && obs.tick >= 7200)
            || (st.tank_count >= 10 && st.tank_count >= st.enemy_tanks_vis * 2 + 3));
    let shroud_static = mem.recent_shell_shooters.iter().filter(|&&(_, _, ht)| obs.tick.saturating_sub(ht) <= 84).count();
    let shroud_arty_ok = shroud_static >= 3 && st.tank_count >= if st.is_2v2 { 7 } else { 8 };
    let live_arty_target = vis_enemy_prod || rich_shroud_arty || enemy_static >= 3 || shroud_arty_ok || (st.is_2v2 && !mem.contested_civ_buildings.is_empty() && st.tank_count >= 8) || st.dominant_stalemate_arty;
    let retreat_under_fire = obs.tick < mem.regroup_until_tick && st.factory_queued >= 1 && (st.enemy_tanks_vis >= 1 || !mem.recent_shell_shooters.is_empty());
    let crit_bldg_smoke = obs.my_buildings.iter().any(|b| b.kind.is_production() && b.is_complete() && b.hp < b.max_hp * 0.62);
    let min_smoke_tanks = if mem.playbook == Playbook::Foreclose { 2 } else if st.is_2v2 { 6 } else { 7 };
    let min_smoke_et = if mem.playbook == Playbook::Foreclose { 2 } else if st.is_2v2 { 4 } else { 3 };
    let off_battle_smoke = !mem.committed_attackers.is_empty() && st.tank_count >= min_smoke_tanks
        && (st.factory_queued >= 1 || st.budget >= 650.0)
        && (st.enemy_tanks_vis >= min_smoke_et || mem.recent_shell_shooters.len() >= 2) && obs.smoke_clouds.is_empty();
    st.want_smoke_charge = st.has_t2 && !st.serious_emergency && st.saving_for_tech <= 0.0
        && st.budget < 1650.0 && obs.economy.smoke_cooldown_sec <= 0.0 && st.tank_count >= min_smoke_tanks.min(3) && (retreat_under_fire || crit_bldg_smoke || off_battle_smoke);
    let enemy_trench_mass = obs.enemy_units.iter().filter(|e| e.kind == UnitKind::Infantry && e.is_fortified() && obs.fow_at(e.x, e.z) == FowState::Visible).count() >= 5;
    let min_arty_tanks = if st.is_2v2 { 6 } else { 7 };
    st.want_arty_charge = st.has_t2 && !st.serious_emergency && !st.want_smoke_charge && my_arty_slot && (st.saving_for_tech <= 0.0 || enemy_trench_mass) && st.budget < 1850.0 && obs.economy.artillery_cooldown_sec <= 0.0
        && (st.tank_count >= min_arty_tanks || st.dominant_stalemate_arty || (enemy_trench_mass && st.tank_count >= 2))
        && (enemy_trench_mass || enemy_static >= 3 || shroud_arty_ok || st.dominant_stalemate_arty || st.tank_count >= mem.recent_enemy_tanks || (st.is_2v2 && team_tanks + 1 >= mem.recent_enemy_tanks) || st.tank_count >= if st.is_2v2 { 8 } else { 10 }) && (live_arty_target || enemy_trench_mass);
    st.support_reserve = if st.want_smoke_charge { defaults().smoke.cost } else if st.want_arty_charge { defaults().artillery.cost } else { 0.0 };
}

/// Queues priority Helicopters and Tanks across completed Helipads and Factories.
fn queue_heavy_vehicles(st: &mut PlanState<'_>, mem: &TacticalMemory, out_cmds: &mut Vec<PrioritizedCmd>) -> (bool, bool) {
    let obs = st.obs;
    let heavy_enemy_air = st.enemy_air && (mem.peak_enemy_air_seen >= 3 || mem.recent_enemy_helis >= 2);
    let pure_air_crisis = heavy_enemy_air && mem.recent_enemy_tanks == 0;
    let need_urgent_aa_rifles = st.enemy_air && st.heli_count == 0
        && (st.inf_count + st.barracks_queued.saturating_sub(st.pending_eng)) < if heavy_enemy_air { 8 } else { 4 } && st.tank_count >= 2;
    let max_heavy_q = if st.allow_heavy { 2 } else { 1 };
    let is_skybaron = mem.playbook == Playbook::Skybaron;
    let eff_inf_pre = st.inf_count + st.barracks_queued.saturating_sub(st.pending_eng);
    let sky_core_need = if mem.enemy_rush_detected || mem.recent_enemy_inf >= 8 { 11 }
        else if st.enemy_air { 10 } else { 9 };
    let target_helis = if !st.allow_heavy { 1 }
        else if is_skybaron {
            if !st.has_factory {
                if eff_inf_pre < sky_core_need || mem.enemy_rush_detected || st.saving_for_tech >= 1400.0 { 1 } else { 2 }
            } else if st.bc.factories == 1 && mem.saving_second_factory && !heavy_enemy_air {
                2
            } else if st.bc.factories == 1 && !heavy_enemy_air {
                2
            } else if st.bc.helipads >= 2 { 5 } else if st.is_2v2 { 3 } else { 4 }
        } else if !st.has_factory { ((st.unit_cap as f32 * 0.28 / UnitKind::Helicopter.supply_cost() as f32).round() as usize).clamp(3, 14) }
        else if heavy_enemy_air { 3 }
        else if st.bc.factories >= 2 && (st.tank_count >= 7 || st.enemy_air) { 2 } else { 1 };
    let target_tanks = if st.allow_heavy { ((st.unit_cap as f32 * 0.72 / UnitKind::Tank.supply_cost() as f32).round() as usize).clamp(6, 32) } else { 2 };
    let (mut need_reserve_heli, mut need_reserve_tank) = (false, false);

    for b in &obs.my_buildings {
        if st.remaining_cap < UnitKind::Helicopter.supply_cost() as usize || !b.is_complete() || b.kind != BuildingKind::Helipad || b.queue_len >= max_heavy_q { continue; }
        let eff_helis = st.heli_count + st.helipad_queued;
        if eff_helis < target_helis {
            let cost = UnitKind::Helicopter.credit_cost() as f32;
            let want_prio = !st.has_factory || pure_air_crisis
                || (is_skybaron && (eff_helis < 2 || st.factory_queued >= 1 || st.avail >= cost + 200.0))
                || (eff_helis == 0 && st.tank_count >= 6 && st.factory_queued >= 1) || (st.factory_queued >= 1 && st.avail >= cost + 380.0);
            if (if b.queue_len >= 1 { (st.avail - st.support_reserve).max(0.0) } else { st.avail }) >= cost && want_prio {
                out_cmds.push(PrioritizedCmd::queue_unit(obs.player_id, b.id, UnitKind::Helicopter));
                (st.avail, st.budget) = ((st.avail - cost).max(0.0), st.budget - cost);
                st.helipad_queued += 1;
                st.remaining_cap -= UnitKind::Helicopter.supply_cost() as usize;
            } else if want_prio && (pure_air_crisis || (is_skybaron && (eff_helis < 1 || (eff_helis < 2 && st.saving_for_tech <= 0.0)))) && b.queue_len == 0 {
                need_reserve_heli = true;
            }
        }
    }

    let free_respawn_soon = st.effective_eng == 0 && obs.economy.engineer_respawn_timer > 0.0 && obs.economy.engineer_respawn_timer <= 6.0;
    let urgent_eng_reserve = if st.has_t2 && st.bc.complete_barracks >= 1 && !free_respawn_soon && (st.effective_eng == 0 || (st.effective_eng == 1 && st.tank_count >= 2)) {
        UnitKind::Engineer.credit_cost() as f32
    } else { 0.0 };
    let eff_inf_for_screen = st.inf_count + st.barracks_queued.saturating_sub(st.pending_eng);
    let min_live_screen = if st.tank_count >= 3 { 4 } else { 2 };
    let urgent_inf_reserve = if st.has_factory && st.bc.complete_barracks >= 1 && st.barracks_queued < 2 && (st.tank_count + st.factory_queued >= 1) && eff_inf_for_screen < min_live_screen {
        UnitKind::Infantry.credit_cost() as f32
    } else { 0.0 };
    let urgent_bar_reserve = urgent_eng_reserve + urgent_inf_reserve;

    if !need_urgent_aa_rifles {
        for b in &obs.my_buildings {
            let ready_fac = b.kind == BuildingKind::Factory && (b.is_complete() || (b.build_progress >= 0.78 && b.queue_len == 0));
            if st.remaining_cap < UnitKind::Tank.supply_cost() as usize || !ready_fac || b.queue_len >= max_heavy_q { continue; }
            let eff_tanks = st.tank_count + st.factory_queued;
            if eff_tanks < target_tanks {
                let cost = UnitKind::Tank.credit_cost() as f32;
                let yield_to_heli = need_reserve_heli && ((pure_air_crisis && st.heli_count + st.helipad_queued == 0 && eff_tanks >= 5)
                    || (is_skybaron && st.heli_count + st.helipad_queued < 1 && eff_tanks >= 5));
                let bank_sky_pad = is_skybaron && st.bc.helipads == 0 && st.saving_for_tech >= 1350.0
                    && st.tank_count >= 5 && st.budget >= 650.0 && !st.serious_emergency;
                let rebuild_barracks = st.bc.barracks == 0 && st.has_t2 && st.effective_eng >= 1 && (st.tank_count >= 2 || st.budget >= 650.0) && !st.serious_emergency;
                let yield_to_eng = urgent_bar_reserve > 0.0 && st.budget < cost + urgent_bar_reserve && (st.tank_count + st.factory_queued >= 1);
                let bank_pad = bank_sky_pad || (pure_air_crisis && st.bc.helipads == 0 && st.saving_for_tech >= 1350.0 && st.tank_count >= 5 && !st.serious_emergency);
                let prime_arty = obs.enemy_buildings.iter().any(|eb| eb.kind.is_production() && obs.fow_at(eb.x, eb.z) == FowState::Visible)
                    || mem.recent_shell_shooters.len() >= 2
                    || obs.enemy_units.iter().filter(|e| !e.is_moving() && (e.kind == UnitKind::Tank || (e.kind == UnitKind::Infantry && e.is_fortified()))).count() >= 3;
                let ability_hold = st.want_arty_charge && ((prime_arty && st.tank_count >= if st.is_2v2 { 6 } else { 8 }) || (st.dominant_stalemate_arty && st.budget >= 180.0));
                let hold_slot2_for_ability = b.queue_len >= 1 && (st.want_smoke_charge || st.want_arty_charge);
                let finish_fac2_save = mem.saving_second_factory && st.bc.factories == 1 && st.tank_count >= 6 && st.budget >= 1420.0;
                let idle_exempt = b.queue_len == 0 && st.budget >= cost && !rebuild_barracks && !yield_to_eng && !bank_pad && !ability_hold && !finish_fac2_save
                    && (st.saving_for_tech <= 0.0 || st.bc.factories == 1 || st.budget >= st.saving_for_tech + cost || st.budget + 380.0 < st.saving_for_tech);
                if !hold_slot2_for_ability && (((st.avail - st.support_reserve - urgent_bar_reserve).max(0.0) >= cost) || idle_exempt) && !yield_to_heli {
                    out_cmds.push(PrioritizedCmd::queue_unit(obs.player_id, b.id, UnitKind::Tank));
                    (st.avail, st.budget) = ((st.avail - cost).max(0.0), st.budget - cost);
                    st.factory_queued += 1;
                    st.remaining_cap -= UnitKind::Tank.supply_cost() as usize;
                } else if b.queue_len <= 1 && (st.saving_for_tech <= 0.0 || b.queue_len == 0) && !yield_to_heli {
                    need_reserve_tank = true;
                }
            }
        }
    }
    (need_reserve_heli, need_reserve_tank)
}

/// Queues replacement/field Engineers and combined-arms/anti-rush Infantry at completed Barracks.
fn queue_barracks_units(st: &mut PlanState<'_>, mem: &TacticalMemory, need_reserve_heli: bool, need_reserve_tank: bool, out_cmds: &mut Vec<PrioritizedCmd>) {
    let obs = st.obs;
    let opening_armor = !mem.seen_own_tank_ids.is_empty() || (st.tank_count + st.factory_queued >= 1) || st.heli_count >= 2;
    let armor_war_tempo = !st.enemy_air && mem.recent_enemy_inf < 12 && st.bc.complete_factories < 2 && st.budget < 720.0
        && (st.is_2v2 || mem.recent_enemy_tanks >= 1 || !mem.recent_shell_shooters.is_empty());
    let foreclose_bonus = if mem.playbook == Playbook::Foreclose { 6 } else { 0 };
    let base_inf_cap = (if armor_war_tempo {
        if st.tank_count >= 5 { 7 } else { 6 }
    } else if st.is_2v2 {
        if st.tank_count >= 10 { st.params.infantry_screen_cap.min(11).max(8) } else { st.params.infantry_screen_cap.min(9).max(7) }
    } else if st.tank_count >= 12 { (st.params.infantry_screen_cap + 2).min(14).max(11) } else { st.params.infantry_screen_cap.max(9) }) + foreclose_bonus;
    let aa_extra = if mem.peak_enemy_air_seen >= 3 { (mem.peak_enemy_air_seen * 2 + 2).clamp(8, 12) } else if mem.peak_enemy_air_seen >= 2 { 6 } else if st.enemy_air { 3 } else { 0 };
    let air_cap_bonus = if mem.peak_enemy_air_seen >= 3 { 9 } else if mem.peak_enemy_air_seen >= 2 { 5 } else { 0 };
    let max_mode_cap = (if st.is_2v2 { 11 + foreclose_bonus + air_cap_bonus } else { 15 + foreclose_bonus / 2 + air_cap_bonus }).max(base_inf_cap);
    let mode_inf_cap = if mem.recent_enemy_inf >= 14 { (mem.recent_enemy_inf * 3 / 5).clamp(base_inf_cap, max_mode_cap) } else { base_inf_cap };
    let heavy_air = st.enemy_air && (mem.peak_enemy_air_seen >= 3 || mem.recent_enemy_helis >= 2);
    let emergency_inf_floor = if heavy_air { (mem.peak_enemy_air_seen * 2 + 6).clamp(11, 18) }
        else if st.has_factory && opening_armor { (if armor_war_tempo { 4 } else if st.is_2v2 { 6 } else { 7 }) + aa_extra.min(6) }
        else if st.enemy_air { 9 } else { 4 };
    let skybaron_pre_fac = mem.playbook == Playbook::Skybaron && !st.has_factory;
    let desired_inf_screen = if skybaron_pre_fac {
            if mem.enemy_rush_detected || mem.recent_enemy_inf >= 6 {
                (mem.recent_enemy_inf.max(mem.peak_pre_t2_enemy_inf).div_ceil(if st.is_2v2 { 2 } else { 1 }) + 3).clamp(11, 18)
            } else if st.enemy_air {
                (mem.peak_enemy_air_seen * 2 + 6).clamp(10, 16)
            } else { 9 }
        } else if heavy_air { (mem.peak_enemy_air_seen * 2 + 7).clamp(12, 20) }
        else if st.has_factory && opening_armor {
            let cap = (mode_inf_cap + aa_extra).min(max_mode_cap);
            let (smin, base_add) = if st.is_2v2 { (6.min(cap), 5 + aa_extra + foreclose_bonus) } else { (7.min(cap), 6 + aa_extra + foreclose_bonus) };
            let rush_floor = if mem.enemy_rush_detected && st.tank_count < 3 { 11.min(cap) } else if mem.recent_enemy_inf >= 9 { 9.min(cap) } else { smin };
            (st.tank_count / 2 + base_add).clamp(smin, cap).max(rush_floor)
        } else if mem.enemy_rush_detected || mem.recent_enemy_inf >= 8 {
            (mem.recent_enemy_inf.max(mem.peak_pre_t2_enemy_inf).div_ceil(if st.is_2v2 { 2 } else { 1 }) + 3).clamp(10, 18)
        } else if st.enemy_air { 9 } else { 4 };

    let eff_inf_now = st.inf_count + st.barracks_queued.saturating_sub(st.pending_eng);
    let empty_fac_prio = st.has_factory && st.factory_queued == 0 && need_reserve_tank;
    let screen_exempt_cap = desired_inf_screen;
    let min_inf_heavy = if is_skybaron_first_heli_wait(mem, st) {
        if st.attackers_near_base >= 2 || mem.enemy_rush_advancing { 8 } else { 5 }
    } else if mem.playbook == Playbook::Foreclose {
        (st.tank_count + 7).min(13)
    } else if empty_fac_prio {
        if (st.serious_emergency && st.tank_count == 0) || st.enemy_air || armor_war_tempo { 3 }
        else if st.is_2v2 { if st.tank_count >= 8 { 7 } else if st.tank_count >= 3 { 6 } else if st.tank_count >= 1 { 5 } else { 3 } }
        else if st.tank_count >= 8 { 6 } else if st.tank_count >= 2 { 5 } else { 2 }
    } else if !st.is_2v2 && st.has_factory && opening_armor && !st.enemy_air && !mem.enemy_rush_detected && st.tank_count <= 1 {
        2
    } else { emergency_inf_floor };
    let pipe_inf_goal = (if mem.playbook == Playbook::Foreclose { 12 } else if armor_war_tempo { if st.tank_count >= 4 { 6 } else { 4 } } else { 5 }).min(screen_exempt_cap.min(desired_inf_screen));
    let low_pipe_income = armor_war_tempo && obs.economy.passive_income_per_sec < 24.5;
    let heavy_reserve = if st.allow_heavy && eff_inf_now >= min_inf_heavy {
        if need_reserve_heli && (st.heli_count == 0 || st.factory_queued > 0) { UnitKind::Helicopter.credit_cost() as f32 }
        else if need_reserve_tank { if st.factory_queued == 0 || low_pipe_income { UnitKind::Tank.credit_cost() as f32 } else if opening_armor && eff_inf_now < pipe_inf_goal { 0.0 } else { 350.0 } }
        else if need_reserve_heli { UnitKind::Helicopter.credit_cost() as f32 } else { 0.0 }
    } else { 0.0 };

    let inf_cost = UnitKind::Infantry.credit_cost() as f32;
    let first_heli_wait = is_skybaron_first_heli_wait(mem, st);
    let active_mass_siege = mem.enemy_rush_advancing || st.attackers_near_base >= 2 || mem.recent_enemy_inf >= 12;
    let sky_fac_lock = skybaron_pre_fac && st.has_helipad && st.saving_for_tech >= 2000.0
        && !active_mass_siege && eff_inf_now >= 9;
    let lock_fac_now = st.saving_for_tech >= 1400.0 && st.effective_eng >= 1
        && (sky_fac_lock
            || (st.budget >= st.saving_for_tech - 320.0 && eff_inf_now >= if active_mass_siege { 13 } else { 9 }));
    let sky_pad_inf_hold = mem.playbook == Playbook::Skybaron && st.has_factory && st.bc.helipads == 0
        && st.saving_for_tech >= 1350.0 && !st.serious_emergency && eff_inf_now >= 7;
    let urgent_inf_stream = !first_heli_wait && !lock_fac_now && !sky_pad_inf_hold
        && ((!st.has_factory && (mem.enemy_rush_detected || mem.enemy_rush_advancing || st.attackers_near_base >= 2 || (skybaron_pre_fac && eff_inf_now < desired_inf_screen) || (st.enemy_air && eff_inf_now < 10)))
            || (st.has_factory && st.tank_count < 2 && (mem.enemy_rush_detected || st.attackers_near_base >= 2) && (st.factory_queued >= 1 || st.budget >= 480.0) && eff_inf_now < 13));
    let mut inf_avail = if urgent_inf_stream && st.budget >= inf_cost {
        (st.avail - heavy_reserve).max((inf_cost * 2.0).min(st.budget)).min(st.budget)
    } else if st.has_factory && opening_armor && st.saving_for_tech > 0.0 && st.budget < 1850.0 && !empty_fac_prio && eff_inf_now < 6 && st.budget >= inf_cost {
        (st.avail - heavy_reserve).max(inf_cost).min(st.budget)
    } else {
        (st.avail - heavy_reserve - if eff_inf_now >= 6 { st.support_reserve } else { 0.0 }).max(0.0)
    };

    let (opp_x, opp_z) = opp_base(obs, st.home_x, st.home_z);
    let is_own_half_d = |dx: f32, dz: f32, mult: f32| (dx - st.home_x).powi(2) + (dz - st.home_z).powi(2) <= ((dx - opp_x).powi(2) + (dz - opp_z).powi(2)) * mult;
    let capturable_derricks = obs.oil_derricks.iter().filter(|d| d.team != obs.team_id && is_own_half_d(d.x, d.z, if st.has_t2 && d.team == NEUTRAL_ID { 1.38 } else { 1.12 })).count();
    let owned_derricks = obs.oil_derricks.iter().filter(|d| d.team == obs.team_id).count();
    let own_half_derricks = obs.oil_derricks.iter().filter(|d| is_own_half_d(d.x, d.z, 1.12)).count();

    let _ = st.small_map;
    let _ = own_half_derricks;
    let want_pre_t2_third_eng = (!st.is_2v2 || mem.playbook != Playbook::Ledger) && !st.has_t2 && !st.serious_emergency && (!mem.enemy_rush_detected || st.inf_count >= 8)
        && st.inf_count >= (if mem.playbook == Playbook::Foreclose { 3 } else { 1 }) && owned_derricks < 3 && st.budget < (if mem.playbook == Playbook::Skybaron { 1220.0 } else { 1640.0 });
    let eng_cap = if st.is_2v2 {
        st.params.field_engineer_cap.min(if capturable_derricks >= 1 || !obs.visible_scrap.is_empty() || st.tank_count >= 5 { 4 } else { 3 })
    } else { st.params.field_engineer_cap };
    let desired_engs = if !st.allow_heavy || (st.attackers_near_base >= 3 && st.inf_count + st.tank_count * 2 < 4) { 1 }
        else if st.has_t2 && opening_armor && (capturable_derricks >= 2 || obs.visible_scrap.len() >= if st.is_2v2 { 3 } else { 2 } || st.bc.factories >= 2 || (!st.is_2v2 && st.tank_count >= 7)) { eng_cap }
        else if want_pre_t2_third_eng || (st.has_t2 && (capturable_derricks >= 1 || !obs.visible_scrap.is_empty() || st.tank_count >= if st.is_2v2 { 2 } else { 3 } || st.bc.factories >= 2 || st.base_bldg_critical)) { 3.min(eng_cap.max(2)) } else { 2 };

    let max_inf = if !st.allow_heavy { 4 }
        else if st.has_t2 {
            let air_cap = (mode_inf_cap + aa_extra).min(max_mode_cap);
            if skybaron_pre_fac { desired_inf_screen.max(if st.serious_emergency { st.attackers_near_base + 4 } else { 6 }).min(20) }
            else if st.enemy_air && mem.recent_enemy_tanks == 0 && st.tank_count < 6 { 16 }
            else if (st.bc.factories >= 2 && st.budget >= 850.0) || mem.recent_enemy_inf >= 14 { air_cap + 1 }
            else { desired_inf_screen.clamp(5.min(air_cap), air_cap) }
        } else if st.serious_emergency {
            st.pre_t2_inf_goal.max(st.attackers_near_base + 4).min(20)
        } else { st.pre_t2_inf_goal };

    let pre_t2_core_open = !st.has_t2 && (st.inf_count + st.barracks_queued.saturating_sub(st.pending_eng)) < st.pre_t2_inf_goal && st.saving_for_tech <= 0.0;
    let max_barracks_q = if pre_t2_core_open || mem.playbook == Playbook::Foreclose { 2 }
        else if !st.is_2v2 && st.has_t2 && !st.enemy_air && !st.serious_emergency && st.budget < 520.0 { 1 }
        else if st.has_t2 || st.serious_emergency || mem.enemy_rush_detected || st.enemy_air { 2 } else { 1 };
    let hold_for_aa_batch = obs.enemy_units.iter().filter(|e| {
        e.kind == UnitKind::Helicopter && obs.my_buildings.iter().any(|b| b.kind == BuildingKind::Barracks && (e.x - b.x).powi(2) + (e.z - b.z).powi(2) < 23.0 * 23.0)
    }).count() >= 2 && st.inf_count == 0 && inf_avail < 160.0;

    for b in &obs.my_buildings {
        if st.remaining_cap == 0 || !b.is_complete() || b.kind != BuildingKind::Barracks || b.queue_len >= max_barracks_q { continue; }
        let eff_inf = st.inf_count + st.barracks_queued.saturating_sub(st.pending_eng);
        let want_scout_first = !st.has_t2 && !mem.enemy_rush_advancing && !st.serious_emergency
            && ((st.effective_eng == 2 && eff_inf < if st.is_2v2 { 2 } else { 1 }) || (st.effective_eng >= 3 && eff_inf < 2));
        let free_respawn = st.effective_eng == 0 && obs.economy.engineer_respawn_timer > 0.0 && obs.economy.engineer_respawn_timer <= 6.0;
        let eng_cost = UnitKind::Engineer.credit_cost() as f32;
        let can_afford_eng = if free_respawn { false }
            else if st.effective_eng == 0 || (st.has_t2 && st.effective_eng < 2) { st.budget >= eng_cost }
            else if st.has_t2 && st.effective_eng < desired_engs && st.support_reserve <= 0.0 && (capturable_derricks >= 1 || !obs.visible_scrap.is_empty() || st.tank_count >= 5 || st.bc.factories >= 2) {
                st.budget >= eng_cost && ((st.factory_queued >= 1 && (!low_pipe_income || st.factory_queued >= 2 || st.budget >= 360.0) && (st.effective_eng < 3 || st.budget >= eng_cost + 40.0)) || st.budget >= UnitKind::Tank.credit_cost() as f32 + eng_cost)
            } else if empty_fac_prio { (st.avail - heavy_reserve - st.support_reserve).max(0.0) >= eng_cost }
            else if !st.has_t2 && st.effective_eng < desired_engs { st.budget >= eng_cost && (st.saving_for_tech <= 0.0 || st.budget < 1800.0) }
            else { (st.avail - heavy_reserve - st.support_reserve).max(0.0) >= eng_cost };

        if !want_scout_first && st.effective_eng < desired_engs && st.remaining_cap >= UnitKind::Engineer.supply_cost() as usize && can_afford_eng && b.queue_len == 0 {
            out_cmds.push(PrioritizedCmd::queue_unit(obs.player_id, b.id, UnitKind::Engineer));
            (st.budget, st.avail, inf_avail) = (st.budget - eng_cost, (st.avail - eng_cost).max(0.0), (inf_avail - eng_cost).max(0.0));
            (st.effective_eng, st.barracks_queued) = (st.effective_eng + 1, st.barracks_queued + 1);
            st.remaining_cap -= UnitKind::Engineer.supply_cost() as usize;
            continue;
        }
        if (st.inf_count + st.barracks_queued.saturating_sub(st.pending_eng)) < max_inf && st.remaining_cap >= UnitKind::Infantry.supply_cost() as usize && inf_avail >= inf_cost && !hold_for_aa_batch {
            out_cmds.push(PrioritizedCmd::queue_unit(obs.player_id, b.id, UnitKind::Infantry));
            (st.budget, st.avail, inf_avail) = (st.budget - inf_cost, (st.avail - inf_cost).max(0.0), inf_avail - inf_cost);
            st.barracks_queued += 1;
            st.remaining_cap -= UnitKind::Infantry.supply_cost() as usize;
        }
    }
}

/// Schedules unit production, rally points, anti-rush scaling, and tech/support credit reserves; returns unspent credits.
#[allow(clippy::too_many_arguments)]
pub fn plan_production(obs: &BotObservation<'_>, mem: &mut TacticalMemory, focus: TechFocus, allow_heavy_production: bool, params: &Params, rally_target: (f32, f32), out_cmds: &mut Vec<PrioritizedCmd>) -> f32 {
    let (mut eng_count, mut inf_count, mut tank_count, mut heli_count) = (0usize, 0usize, 0usize, 0usize);
    for u in &obs.my_units {
        match u.kind { UnitKind::Engineer => eng_count += 1, UnitKind::Infantry => inf_count += 1, UnitKind::Tank => tank_count += 1, UnitKind::Helicopter => heli_count += 1 }
    }
    let pending_eng = usize::from(mem.has_pending_engineer(obs.tick));
    let (mut barracks_queued, mut factory_queued, mut helipad_queued) = (0usize, 0usize, 0usize);
    for b in &obs.my_buildings {
        match b.kind { BuildingKind::Barracks => barracks_queued += b.queue_len, BuildingKind::Factory => factory_queued += b.queue_len, BuildingKind::Helipad => helipad_queued += b.queue_len, _ => {} }
    }

    let (effective_units, unit_cap) = (obs.effective_supply_used(), obs.economy.unit_cap as usize);
    for b in &obs.my_buildings {
        if (b.is_complete() || b.build_progress >= 0.50) && b.kind.is_production() && !mem.rallied_buildings.contains(&b.id) {
            let (rx, rz) = step_clamped(obs, b.x, b.z, rally_target.0 - b.x, rally_target.1 - b.z, 1.0, 8.5, 5.0);
            out_cmds.push(PrioritizedCmd::set_rally(obs.player_id, b.id, rx, rz));
        }
    }
    if effective_units >= unit_cap { return obs.economy.credits; }

    let bc = BuildingCounts::from_obs(obs, mem);
    let (distinct_allies, team_slot) = team_role_info(obs);
    let is_2v2 = distinct_allies >= 1;
    let (has_factory, has_helipad) = (bc.complete_factories > 0, bc.complete_helipads > 0);
    let (has_t2, enemy_air) = (has_factory || has_helipad, mem.enemy_has_active_air(obs.tick));
    let attackers_near_base = obs.enemy_units.iter().filter(|e| e.kind != UnitKind::Engineer && obs.my_buildings.iter().any(|b| b.kind.is_production() && (e.x - b.x).powi(2) + (e.z - b.z).powi(2) < 42.0 * 42.0)).count();
    let base_bldg_critical = obs.my_buildings.iter().any(|b| b.kind.is_production() && b.is_complete() && b.hp < b.max_hp * 0.72);
    let serious_emergency = base_bldg_critical || attackers_near_base >= inf_count + tank_count * 2 + 1
        || (attackers_near_base >= 2 && inf_count + tank_count == 0) || (enemy_air && inf_count + heli_count * 2 < 5 && attackers_near_base >= 1);

    let (home_x, home_z) = mem.home(obs);
    let small_map = obs.map_width.min(obs.map_height) <= 210;
    let rush_est = mem.distinct_enemy_inf_recent().max(mem.peak_pre_t2_enemy_inf).max(mem.recent_enemy_inf).div_ceil((distinct_allies + 1).max(1)).max(attackers_near_base);
    let pre_t2_inf_goal = if mem.playbook == Playbook::Foreclose {
        super::foreclose::pre_t2_inf_goal(mem, enemy_air, rush_est, attackers_near_base)
    } else if mem.playbook == Playbook::Ledger {
        if enemy_air { 10 }
        else if mem.enemy_rush_advancing { (rush_est + 3).clamp(12, if attackers_near_base >= 4 { 18 } else { 16 }) }
        else if mem.enemy_rush_detected { (rush_est + 2).clamp(11, 15) }
        else { 10 }
    } else if enemy_air { 10 }
        else if mem.enemy_rush_advancing { (rush_est + 3).clamp(12, if attackers_near_base >= 4 { 18 } else { 16 }) }
        else if mem.enemy_rush_detected { (rush_est + 2).clamp(11, 16) }
        else { 10 };

    let mut st = PlanState {
        obs, params, bc, focus, allow_heavy: allow_heavy_production, unit_cap, remaining_cap: unit_cap.saturating_sub(effective_units),
        pending_eng, effective_eng: eng_count + pending_eng, inf_count, tank_count, heli_count, barracks_queued, factory_queued, helipad_queued,
        is_2v2, team_slot, small_map, has_factory, has_helipad, has_t2, enemy_air, attackers_near_base, base_bldg_critical, serious_emergency,
        home_x, home_z, pre_t2_inf_goal, budget: obs.economy.credits, avail: 0.0, saving_for_tech: 0.0, support_reserve: 0.0,
        want_arty_charge: false, want_smoke_charge: false, dominant_stalemate_arty: false, enemy_tanks_vis: 0,
    };
    compute_tech_and_support_reserves(&mut st, mem);
    let (need_heli, need_tank) = queue_heavy_vehicles(&mut st, mem, out_cmds);
    queue_barracks_units(&mut st, mem, need_heli, need_tank, out_cmds);
    let heavy_hold = if !st.serious_emergency && need_tank {
        if st.factory_queued == 0 { UnitKind::Tank.credit_cost() as f32 } else if st.want_arty_charge { 0.0 } else { 280.0 }
    } else if !st.serious_emergency && need_heli && st.helipad_queued == 0 {
        UnitKind::Helicopter.credit_cost() as f32
    } else { 0.0 };
    if st.base_bldg_critical { st.budget.max(0.0) } else { (st.budget - st.saving_for_tech.max(heavy_hold)).max(0.0) }
}
