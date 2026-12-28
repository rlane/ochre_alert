//! Lanchester-aware wave release, reinforcement batching, and tactical regroup controller.

use std::collections::BTreeSet;
use rts_sim::types::{BuildingKind, FowState, MapPingKind, UnitKind};
use crate::narrator::WaveCall;
use crate::observe::{BotObservation, ObservedUnit};

use super::genes::Params;
use super::memory::TacticalMemory;
use super::plans::Playbook;
use super::recon::{cannon_range_at, dist_sq, has_teammate};

/// Evaluates local forward-vs-enemy power balance and triggers tactical regroup pullbacks.
#[allow(clippy::too_many_arguments)]
fn check_wave_regroup(mem: &mut TacticalMemory, obs: &BotObservation<'_>, params: &Params, hx: f32, hz: f32, ox: f32, oz: f32, vis_tanks: usize) {
    if mem.committed_attackers.is_empty() { (mem.wave_peak_tanks, mem.wave_peak_healthy) = (0, 0.0); return; }
    let fwd_cands: Vec<&ObservedUnit> = obs.my_units.iter().filter(|u| !u.is_docked() && u.kind != UnitKind::Engineer && mem.committed_attackers.contains(&u.id) && dist_sq(u.x, u.z, hx, hz) > 54.0 * 54.0).collect();
    let lead = fwd_cands.iter().copied().max_by(|a, b| {
        let sc = |c: &ObservedUnit| fwd_cands.iter().filter(|o| dist_sq(o.x, o.z, c.x, c.z) <= 36.0 * 36.0).map(|o| if o.kind == UnitKind::Tank { 4.0 } else { 1.0 }).sum::<f32>() * 100.0 + dist_sq(c.x, c.z, hx, hz).sqrt() * 0.1;
        sc(a).total_cmp(&sc(b))
    });
    let (mut fwd_pwr, mut fcx, mut fcz, mut fcnt, mut fwd_tanks, mut fwd_healthy, mut fwd_tank_pts) = (0.0_f32, 0.0_f32, 0.0_f32, 0usize, 0usize, 0.0_f32, Vec::new());
    let gather_r = 58.0;
    if let Some(l) = lead {
        for u in obs.my_units.iter().filter(|u| !u.is_docked() && mem.committed_attackers.contains(&u.id) && dist_sq(u.x, u.z, l.x, l.z) <= gather_r * gather_r) {
            let hp_r = (u.hp / u.max_hp.max(1.0)).clamp(0.0, 1.0);
            let hp_w = hp_r.max(0.22);
            let w = match u.kind {
                UnitKind::Tank => { fwd_tanks += 1; fwd_healthy += hp_r; fwd_tank_pts.push((u.x, u.z)); 4.2 * hp_w }
                UnitKind::Helicopter => (if u.rocket_count > 0 { 4.0 } else { 1.8 }) * hp_w,
                UnitKind::Infantry => 1.0 * hp_w,
                UnitKind::Engineer => 0.0,
            };
            if w > 0.0 { fwd_pwr += w; fcx += u.x; fcz += u.z; fcnt += 1; }
        }
    }
    if fcnt == 0 { return; }
    (fcx, fcz) = (fcx / fcnt as f32, fcz / fcnt as f32);
    let mut ally_fwd_tanks = 0usize;
    for a in obs.ally_units.iter().filter(|a| !a.is_docked() && dist_sq(a.x, a.z, fcx, fcz) < 54.0 * 54.0) {
        let hp_r = (a.hp / a.max_hp.max(1.0)).clamp(0.0, 1.0);
        let hp_w = hp_r.max(0.22);
        fwd_pwr += match a.kind { UnitKind::Tank => { fwd_tanks += 1; ally_fwd_tanks += 1; fwd_healthy += hp_r; fwd_tank_pts.push((a.x, a.z)); 4.2 * hp_w } UnitKind::Helicopter if a.rocket_count > 0 => 3.8 * hp_w, UnitKind::Infantry => 1.0 * hp_w, _ => 0.0 };
    }
    mem.wave_peak_tanks = mem.wave_peak_tanks.max(fwd_tanks);
    let wave_healthy: f32 = obs.my_units.iter().filter(|u| u.kind == UnitKind::Tank && !u.is_docked() && mem.committed_attackers.contains(&u.id))
        .chain(obs.ally_units.iter().filter(|a| a.kind == UnitKind::Tank && !a.is_docked() && dist_sq(a.x, a.z, hx, hz) > 36.0 * 36.0))
        .map(|u| (u.hp / u.max_hp.max(1.0)).clamp(0.0, 1.0)).sum();
    mem.wave_peak_healthy = mem.wave_peak_healthy.max(wave_healthy);

    let (mut enemy_pwr, mut vis_et_cnt, mut vis_et_healthy, mut shroud_et_cnt) = (0.0_f32, 0usize, 0.0_f32, 0usize);
    for e in &obs.enemy_units {
        let d2 = dist_sq(e.x, e.z, fcx, fcz);
        let hp_r = (e.hp / e.max_hp.max(1.0)).clamp(0.0, 1.0);
        let hp_w = hp_r.max(0.25);
        match e.kind {
            UnitKind::Tank => {
                let cr2 = (cannon_range_at(obs, e.x, e.z) + 4.5).powi(2);
                if d2 < 66.0 * 66.0 || fwd_tank_pts.iter().any(|&(tx, tz)| dist_sq(e.x, e.z, tx, tz) <= cr2) { vis_et_cnt += 1; vis_et_healthy += hp_w; }
            }
            UnitKind::Helicopter if d2 < 34.0 * 34.0 => enemy_pwr += (if e.rocket_count > 0 { 3.8 } else { 1.8 }) * hp_w,
            UnitKind::Infantry if d2 < 36.0 * 36.0 => {
                let in_baz = fwd_tank_pts.iter().any(|&(tx, tz)| dist_sq(tx, tz, e.x, e.z) <= 31.5 * 31.5);
                enemy_pwr += (if in_baz { if e.is_fortified() { 1.35 } else { 1.05 } } else { 0.35 }) * hp_w;
            }
            _ => {}
        }
    }
    for &(sx, sz, _) in &mem.recent_shell_shooters {
        let cr2 = (cannon_range_at(obs, sx, sz) + 4.5).powi(2);
        if dist_sq(sx, sz, fcx, fcz) < 62.0 * 62.0 || fwd_tank_pts.iter().any(|&(tx, tz)| dist_sq(sx, sz, tx, tz) <= cr2) {
            shroud_et_cnt += 1;
        }
    }
    let enemy_healthy = vis_et_healthy + shroud_et_cnt as f32 * 0.95;
    let enemy_tanks = vis_et_cnt + shroud_et_cnt;
    enemy_pwr += enemy_healthy * 4.2;

    let tm = has_teammate(obs);
    let tm_n = if tm { 2 } else { 1 };
    let eb_r = if tm { 44.0 } else { 54.0 };
    let in_eb = obs.enemy_buildings.iter().any(|b| b.kind.is_production() && b.hp > b.max_hp * 0.35 && dist_sq(b.x, b.z, fcx, fcz) < eb_r * eb_r);
    let deep_enemy = dist_sq(fcx, fcz, ox, oz) * 1.18 < dist_sq(fcx, fcz, hx, hz);
    let ally_total_tanks = obs.ally_units.iter().filter(|u| u.kind == UnitKind::Tank && !u.is_docked()).count();
    let team_tanks = obs.my_units.iter().filter(|u| u.kind == UnitKind::Tank && !u.is_docked()).count() + ally_total_tanks;
    let heavy_attrition = mem.wave_peak_healthy >= 6.0 && wave_healthy < mem.wave_peak_healthy * 0.70;
    let sieging_eb = obs.enemy_buildings.iter().any(|b| b.kind.is_production() && obs.my_units.iter().any(|t| t.kind == UnitKind::Tank && mem.committed_attackers.contains(&t.id) && dist_sq(t.x, t.z, b.x, b.z) <= 49.5 * 49.5));
    let finishing_eb = obs.enemy_buildings.iter().any(|b| b.kind.is_production() && b.hp < b.max_hp * 0.55 && fwd_tank_pts.iter().any(|&(tx, tz)| dist_sq(tx, tz, b.x, b.z) <= 49.5 * 49.5));
    let closeout = !heavy_attrition && shroud_et_cnt < 3 * tm_n && team_tanks >= 7 * tm_n && team_tanks >= (vis_tanks + shroud_et_cnt) * 2 + 3 * tm_n && team_tanks >= mem.recent_enemy_tanks + 3 * tm_n;
    if in_eb && enemy_pwr >= 4.2 && !closeout && !finishing_eb { enemy_pwr += if !tm && fwd_tanks <= 5 { 3.5 } else { 2.8 }; }

    let safe_siege = (fwd_healthy >= 3.5 && fwd_tanks >= enemy_tanks + 2 && sieging_eb) || (finishing_eb && fwd_tanks >= enemy_tanks + 1);
    let near_cap = obs.effective_supply_used() >= 114 && fwd_healthy >= enemy_healthy + 3.5;
    let base_ratio = if tm { params.retreat_power_ratio.min(1.08) } else { params.retreat_power_ratio };
    let pull_mult = if closeout || (finishing_eb && fwd_tanks >= enemy_tanks + 1) { base_ratio.max(1.25) }
        else if in_eb { if tm { (base_ratio * 0.94).max(0.78) } else { (base_ratio * 0.88).max(0.76) } }
        else { base_ratio };
    let whittled = !near_cap && fwd_tanks > 0 && fwd_tanks <= 2 * tm_n && (enemy_tanks >= 3 * tm_n || (deep_enemy && mem.recent_enemy_tanks >= 4 * tm_n));
    let hit_tanks = obs.my_units.iter().filter(|u| u.kind == UnitKind::Tank && mem.committed_attackers.contains(&u.id) && mem.last_hit_tick.get(&u.id).is_some_and(|&t| obs.tick.saturating_sub(t) <= 52)).count();
    let killzone_wipe = tm && !sieging_eb && mem.wave_peak_healthy >= 18.0 && hit_tanks >= 5 && enemy_pwr >= fwd_pwr * 0.82;
    let unseen_ambush = !sieging_eb && hit_tanks >= 2 && ((vis_et_cnt == 0 && shroud_et_cnt >= 2) || enemy_pwr >= fwd_pwr * 0.88)
        && wave_healthy <= mem.wave_peak_healthy * params.wave_keep_frac;
    let bloodied_turn = !near_cap && !closeout && !safe_siege && mem.wave_peak_healthy >= (if tm { 6.5 } else { 3.8 })
        && wave_healthy <= mem.wave_peak_healthy * params.wave_keep_frac
        && ((enemy_healthy >= fwd_healthy * 0.92 && enemy_pwr >= fwd_pwr * if tm { 0.96 } else { 1.04 }) || killzone_wipe || unseen_ambush);
    let ally_pulled = tm && mem.wave_peak_tanks >= 12 && ally_fwd_tanks == 0 && ally_total_tanks >= 5 && enemy_pwr >= fwd_pwr * 1.04 && enemy_pwr >= 10.0;
    let ally_ping_pull = tm && obs.team_pings.iter().any(|p| p.player_id != obs.player_id && p.kind == MapPingKind::Repair && p.age_ticks <= 84)
        && enemy_pwr >= 8.5 && enemy_pwr >= fwd_pwr * 0.86;
    let ally_retreat = tm && !near_cap && !closeout && !safe_siege && (ally_pulled || ally_ping_pull);
    if (!near_cap && !safe_siege && enemy_pwr > fwd_pwr * pull_mult && enemy_pwr >= 6.5) || whittled || bloodied_turn || ally_retreat {
        (mem.retreat_enemy_tanks, mem.retreat_enemy_tick) = (mem.retreat_enemy_tanks.max(enemy_tanks), obs.tick);
        mem.committed_attackers.clear();
        mem.closeout_push = false;
        (mem.wave_peak_tanks, mem.wave_peak_healthy) = (0, 0.0);
        let hold_t = if mem.playbook == Playbook::Foreclose {
            mem.foreclose_flank = -mem.foreclose_flank;
            150
        } else if tm { params.regroup_ticks.max(360) } else if bloodied_turn { params.regroup_ticks.max(260) } else { params.regroup_ticks };
        (mem.regroup_until_tick, mem.wave_state_tick) = (obs.tick + hold_t, obs.tick);
        let reason = if ally_retreat { "ally called pullback" } else if bloodied_turn { "heavy tank losses" } else if whittled { "too few tanks left" } else { "outgunned at the front" };
        mem.wave_call = WaveCall { reason, ours: fwd_pwr, against: Some(enemy_pwr) };
    }
}

/// Estimates unseen enemy team Tank rebuilds from elapsed T2 production time and confirmed kills.
fn estimate_unseen_enemy_tanks(mem: &TacticalMemory, obs: &BotObservation<'_>, tm_n: usize, owned_d: usize, enemy_d: usize, enemy_air: bool, enemy_has_fac: bool) -> (usize, usize) {
    let post_ret = if mem.retreat_enemy_tanks > 0 && obs.tick.saturating_sub(mem.retreat_enemy_tick) < if tm_n == 1 { 1800 } else { 1100 } {
        let dt = obs.tick.saturating_sub(mem.retreat_enemy_tick);
        if tm_n == 1 {
            if dt <= 1400 { (mem.retreat_enemy_tanks.saturating_sub(1) + (dt / 440) as usize).min(20) }
            else { (mem.retreat_enemy_tanks + 2).saturating_sub(((dt - 1400) / 80) as usize) }
        } else {
            mem.retreat_enemy_tanks.saturating_sub((dt / 140) as usize)
        }
    } else { 0 };
    let (t2_t0, t_rate) = if enemy_d >= 4 || enemy_d > owned_d { (3150, 410) } else if owned_d >= 4 { (3350, 500) } else { (3400, 470) };
    let eff_rate = if obs.tick >= 10_400 { (t_rate * 4) / 5 } else { t_rate };
    let eff_t2_t0 = if enemy_air && !enemy_has_fac { t2_t0 + 1500 } else { t2_t0 };
    let unseen_lull = obs.tick.saturating_sub(mem.last_armor_clash_tick);
    let recent_kills = mem.enemy_tank_kill_ticks.len();
    let seeing_enemy_prod = if tm_n == 2 || (enemy_has_fac && !enemy_air) {
        obs.enemy_buildings.iter().any(|b| b.kind.is_production() && obs.fow_at(b.x, b.z) == FowState::Visible)
    } else {
        !obs.enemy_buildings.is_empty()
    };
    let air_tank_discount = if tm_n == 2 { (mem.peak_enemy_air_seen.max(mem.recent_enemy_helis) * 4) / 3 } else { mem.peak_enemy_air_seen.max(mem.recent_enemy_helis) };
    let max_unseen_cap = if tm_n == 2 { if mem.peak_enemy_air_seen >= 3 { 10 } else if enemy_air { 14 } else { 17 } } else if mem.peak_enemy_air_seen >= 3 { 8 } else if enemy_air { 10 } else { 13 };
    let est_rebuilt = if !mem.blunted_enemy_rush && obs.tick >= eff_t2_t0 && !seeing_enemy_prod {
        let (tf_add, tf_cap, lu_add, lu_cap1, lu_min, lu_add2, lu_cap2) = if tm_n == 2 {
            (90, 9, 40, 10, 3 * tm_n, 60, 11 * tm_n)
        } else {
            (70, 13, 0, 14, 4, 0, 15)
        };
        let time_floor = if mem.retreat_enemy_tanks == 0 {
            ((obs.tick.saturating_sub(eff_t2_t0) / (t_rate + tf_add)) as usize).min(tf_cap).saturating_mul(tm_n).saturating_sub(recent_kills + air_tank_discount)
        } else { 0 };
        let lull_est = if mem.last_armor_clash_tick == 0 {
            ((obs.tick.saturating_sub(eff_t2_t0) / (eff_rate + lu_add)) as usize).min(lu_cap1).saturating_mul(tm_n).saturating_sub(recent_kills + air_tank_discount)
        } else if unseen_lull >= 180 {
            (mem.retreat_enemy_tanks.max(lu_min) + (unseen_lull / (eff_rate + lu_add2)) as usize * tm_n).min(lu_cap2).saturating_sub(recent_kills / 2 + air_tank_discount)
        } else { 0 };
        lull_est.max(time_floor).min(max_unseen_cap)
    } else { 0 };
    (post_ret, est_rebuilt)
}

/// Evaluates reserve army thresholds and commits attackers to launch or reinforce waves.
#[allow(clippy::too_many_arguments)]
pub fn refresh_wave_controller(mem: &mut TacticalMemory, obs: &BotObservation<'_>, params: &Params, alive_ids: &BTreeSet<u32>, hx: f32, hz: f32, ox: f32, oz: f32, vis_tanks: usize, has_t2: bool) {
    mem.committed_attackers.retain(|id| alive_ids.contains(id));
    check_wave_regroup(mem, obs, params, hx, hz, ox, oz, vis_tanks);

    if obs.tick < mem.regroup_until_tick || (obs.tick < mem.base_attack_until && !mem.recalling_tank_ids.is_empty()) { return; }

    let (mut reserve_ids, mut inf_reserve_ids) = (Vec::new(), Vec::new());
    let (mut total_inf, mut scout_inf, mut total_tanks, mut reserve_tanks, mut total_helis, mut total_pwr, mut reserve_pwr) = (0usize, 0usize, 0usize, 0usize, 0usize, 0usize, 0usize);
    for u in &obs.my_units {
        if u.kind == UnitKind::Infantry && (Some(u.id) == mem.spotter_id || Some(u.id) == mem.sweeper_2_id || Some(u.id) == mem.picket_3_id) { scout_inf += 1; continue; }
        if u.is_garrisoned() || u.is_docked() || mem.docking_vehicles.contains_key(&u.id) || mem.raid_tank_ids.contains(&u.id) || Some(u.id) == mem.observer_id { continue; }
        let p = match u.kind {
            UnitKind::Infantry => { total_inf += 1; 1 } UnitKind::Tank => { total_tanks += 1; 4 }
            UnitKind::Helicopter if u.rocket_count > 0 => { total_helis += 1; 4 } _ => 0,
        };
        if p == 0 { continue; }
        total_pwr += p;
        if !mem.committed_attackers.contains(&u.id) {
            if u.kind == UnitKind::Infantry { inf_reserve_ids.push(u.id); } else { reserve_ids.push(u.id); }
            reserve_pwr += p; if u.kind == UnitKind::Tank { reserve_tanks += 1; }
        }
    }
    if reserve_ids.is_empty() && inf_reserve_ids.is_empty() { return; }

    let near_cap = obs.effective_supply_used() * 40 >= (obs.economy.unit_cap as usize) * 37;
    let complete_facs = obs.my_buildings.iter().filter(|b| b.kind == BuildingKind::Factory && b.is_complete()).count();
    let building_fac2 = complete_facs == 1 && (obs.my_buildings.iter().any(|b| b.kind == BuildingKind::Factory && !b.is_complete()) || mem.pending_build.is_some_and(|pb| pb.kind == BuildingKind::Factory) || mem.saving_second_factory);
    let small_map = obs.map_width.min(obs.map_height) <= 210;
    let enemy_air = mem.enemy_has_active_air(obs.tick);
    let committed_heavy = obs.my_units.iter().filter(|u| mem.committed_attackers.contains(&u.id) && matches!(u.kind, UnitKind::Tank | UnitKind::Helicopter)).count();
    let ally_regrouping = obs.team_pings.iter().any(|p| p.player_id != obs.player_id && p.kind == MapPingKind::Repair && p.age_ticks <= 420);
    let post_regroup_hold = obs.tick < mem.regroup_until_tick.saturating_add(if has_teammate(obs) { 300 } else { 100 });
    let ally_pushing = if ally_regrouping || post_regroup_hold { 0 } else {
        obs.ally_units.iter().filter(|a| matches!(a.kind, UnitKind::Tank | UnitKind::Helicopter) && dist_sq(a.x, a.z, hx, hz) > 74.0 * 74.0 && dist_sq(a.x, a.z, ox, oz) < dist_sq(a.x, a.z, hx, hz)).count()
    };
    let (mut ally_tanks, mut ally_inf, mut ally_helis) = (0usize, 0usize, 0usize);
    for a in obs.ally_units.iter().filter(|a| !a.is_docked() && !a.is_garrisoned()) {
        match a.kind { UnitKind::Tank => ally_tanks += 1, UnitKind::Infantry => ally_inf += 1, UnitKind::Helicopter if a.rocket_count > 0 => ally_helis += 1, _ => {} }
    }
    let ally_has_t2 = obs.ally_buildings.iter().any(|b| matches!(b.kind, BuildingKind::Factory | BuildingKind::Helipad));
    let tm_n = if has_teammate(obs) && (ally_has_t2 || ally_tanks >= 2) { 2 } else { 1 };
    let (team_tanks, team_pwr) = (total_tanks + ally_tanks, total_pwr + ally_tanks * 4 + ally_inf + ally_helis * 4);
    let owned_d = obs.oil_derricks.iter().filter(|d| d.team == obs.team_id).count();
    let enemy_d = obs.oil_derricks.iter().filter(|d| d.team != obs.team_id && d.team != rts_sim::types::NEUTRAL_ID).count();
    let enemy_has_fac = mem.recent_enemy_tanks > 0 || !mem.recent_shell_shooters.is_empty()
        || obs.enemy_buildings.iter().any(|b| b.kind == BuildingKind::Factory)
        || mem.remembered_enemy_buildings.iter().any(|b| b.kind == BuildingKind::Factory);
    let (post_ret, est_rebuilt) = estimate_unseen_enemy_tanks(mem, obs, tm_n, owned_d, enemy_d, enemy_air, enemy_has_fac);
    let seeing_enemy_prod = if tm_n == 2 || (enemy_has_fac && !enemy_air) {
        obs.enemy_buildings.iter().any(|b| b.kind.is_production() && obs.fow_at(b.x, b.z) == FowState::Visible)
    } else {
        !obs.enemy_buildings.is_empty()
    };
    let armor_lead = team_tanks >= (if tm_n == 1 && !seeing_enemy_prod && obs.tick >= 8400 { 12 } else { 8 * tm_n })
        && team_tanks >= vis_tanks * 2 + 2 * tm_n && team_tanks >= mem.recent_enemy_tanks.max(post_ret) + 3 * tm_n;
    let est_team_tanks = mem.recent_enemy_tanks.max(post_ret).max(est_rebuilt);
    let est_enemy_tanks = est_team_tanks.div_ceil(tm_n);
    let est_team_inf = if est_rebuilt > 0 { mem.recent_enemy_inf.max(6 * tm_n) } else { mem.recent_enemy_inf };
    let team_enemy_pwr = est_team_tanks * 4 + mem.recent_enemy_helis * 4 + est_team_inf;
    let known_enemy_pwr = team_enemy_pwr.div_ceil(tm_n);
    let turtle = small_map || est_enemy_tanks >= 2 || est_team_inf >= 6 * tm_n || (obs.tick >= 6200 && mem.committed_attackers.is_empty());

    let parity_cap_ready = near_cap && (team_tanks >= est_team_tanks + if tm_n == 2 { 4 } else { 4 }
        || (!building_fac2 && complete_facs >= 2 && obs.economy.credits >= if tm_n == 2 { 1650.0 } else { 3200.0 })
        || (enemy_d > owned_d && obs.economy.credits >= if tm_n == 2 { 1050.0 } else { 1450.0 }));
    let live_shroud = mem.recent_shell_shooters.iter().filter(|&&(_, _, ht)| obs.tick.saturating_sub(ht) <= 64).count();
    let momentum_press = mem.last_armor_clash_tick > 0 && obs.tick.saturating_sub(mem.last_armor_clash_tick) <= 560
        && team_tanks >= 8 * tm_n && team_tanks >= (vis_tanks + live_shroud) * 2 + 3 * tm_n
        && team_tanks >= est_team_tanks + 3 * tm_n;
    let screen_ready_2v2 = total_inf + scout_inf + ally_inf >= (if enemy_air { 10 } else { 8 }) || near_cap || obs.tick >= 7200;
    if mem.committed_attackers.is_empty() { mem.closeout_push = false; }
    let base_clear = !obs.enemy_units.iter().any(|e| e.kind != UnitKind::Engineer && dist_sq(e.x, e.z, hx, hz) < 66.0 * 66.0);
    let post_siege_counter = has_t2 && mem.blunted_enemy_rush && base_clear && est_team_tanks <= tm_n
        && obs.tick < 6400 && ((total_tanks >= 3 && total_inf + scout_inf >= 5) || total_tanks >= 5) && team_tanks >= 3 * tm_n;
    let broken_wave_counter = has_t2 && base_clear && !ally_regrouping && mem.enemy_tank_kill_ticks.len() >= 3 * tm_n
        && team_tanks >= 7 * tm_n && team_tanks >= vis_tanks * 2 + 3 * tm_n && team_tanks >= est_team_tanks + 3 * tm_n;
    let late_clock_break = has_t2 && base_clear && !ally_regrouping
        && ((obs.tick >= 19_200 && team_tanks >= 12 * tm_n && team_tanks >= est_team_tanks + 3 * tm_n && team_pwr >= team_enemy_pwr + 8)
            || (obs.tick >= 24_000 && team_tanks >= 10 * tm_n && team_tanks >= est_team_tanks + 2 * tm_n && team_pwr >= team_enemy_pwr + 4));
    let decisive_finish = has_t2 && base_clear && !ally_regrouping
        && (broken_wave_counter
            || late_clock_break
            || (tm_n == 2 && team_tanks >= 16 && team_tanks >= vis_tanks * 2 + 4 && (team_tanks >= est_team_tanks + 4 || team_pwr >= team_enemy_pwr + 12))
            || (tm_n == 1 && team_tanks >= 13 && team_tanks >= vis_tanks * 2 + 4 && team_tanks >= est_team_tanks + 3)
            || (seeing_enemy_prod && team_tanks >= 5 * tm_n && vis_tanks == 0 && mem.recent_shell_shooters.is_empty() && est_team_tanks <= 2 * tm_n && team_pwr >= team_enemy_pwr));
    let foreclose_reason = (mem.playbook == Playbook::Foreclose).then(|| {
        super::foreclose::should_launch_wolfpack(
            obs, mem, tm_n, total_tanks, team_tanks, team_pwr, team_enemy_pwr, reserve_tanks,
            committed_heavy, total_inf, scout_inf, est_team_tanks, vis_tanks, near_cap, has_t2,
        )
    }).flatten();
    let skybaron_reason = (mem.playbook == Playbook::Skybaron && has_t2).then(|| {
        super::skybaron::should_launch_wave(
            obs, mem, tm_n, total_tanks, team_tanks, total_helis, ally_helis,
            team_pwr, team_enemy_pwr, reserve_tanks, committed_heavy, est_team_tanks, vis_tanks, near_cap,
        )
    }).flatten();
    let launch_wave = if mem.playbook == Playbook::Foreclose {
        foreclose_reason.is_some() || decisive_finish
    } else if mem.playbook == Playbook::Skybaron {
        skybaron_reason.is_some() || decisive_finish || post_siege_counter || (momentum_press && !ally_regrouping) || parity_cap_ready
    } else if !has_t2 { near_cap && reserve_pwr >= 8 }
        else if decisive_finish || post_siege_counter { true }
        else if tm_n == 1 && small_map && enemy_air && !enemy_has_fac && mem.last_armor_clash_tick == 0 && est_team_tanks <= 3 && total_pwr >= known_enemy_pwr + 8 {
            (total_tanks >= 7 && total_inf + scout_inf >= 7) || near_cap
        } else if committed_heavy >= 3 && committed_heavy + reserve_tanks + ally_tanks >= est_team_tanks {
            reserve_tanks >= 2 || ((committed_heavy >= 6 || armor_lead) && (reserve_tanks >= 1 || reserve_pwr >= 3)) || reserve_pwr >= 8 || near_cap
        } else if tm_n == 2 {
            let min_team_t = ((params.wave_min_tanks * 7) / 5).max(14);
            let team_lead = (params.wave_power_lead * 3) / 2;
            let both_have_armor = total_tanks >= 4 && (ally_tanks >= 4 || total_tanks >= 10);
            let lead_press_2v2 = !ally_regrouping && enemy_has_fac && mem.recent_enemy_inf <= 20 && mem.last_armor_clash_tick > 0
                && screen_ready_2v2 && both_have_armor && team_tanks >= 11 && team_tanks >= est_team_tanks + 3 && team_pwr >= team_enemy_pwr + 12;
            let team_ready = !ally_regrouping && screen_ready_2v2 && both_have_armor
                && ((team_tanks >= min_team_t && team_pwr >= team_enemy_pwr.saturating_add(team_lead).max(min_team_t * 4 + 8))
                    || (team_tanks >= 26 && team_tanks >= est_team_tanks + 4 && team_pwr >= team_enemy_pwr + 6)
                    || (parity_cap_ready && (ally_tanks >= 7 || team_tanks >= 22)));
            let ally_attack_ping = !post_regroup_hold && obs.team_pings.iter().any(|p| p.player_id != obs.player_id && p.kind == MapPingKind::Attack && p.age_ticks <= 200);
            let join_ally = !ally_regrouping && !post_regroup_hold && total_tanks >= 3 && team_pwr >= team_enemy_pwr
                && (ally_pushing >= 4 || (ally_attack_ping && (ally_pushing >= 2 || obs.team_pings.iter().any(|p| p.player_id != obs.player_id && p.kind == MapPingKind::Attack && p.age_ticks <= 68))));
            team_ready || lead_press_2v2 || join_ally || (momentum_press && !ally_regrouping && screen_ready_2v2) || (parity_cap_ready && obs.effective_supply_used() + 4 >= obs.economy.unit_cap as usize)
        } else {
            let min_wave_inf = if enemy_air { 6 } else { 5 };
            let screen_ready_1v1 = total_inf + scout_inf >= min_wave_inf || near_cap || obs.tick >= 7200;
            let post_clash_min = if mem.last_armor_clash_tick > 0 && committed_heavy == 0 && !armor_lead { params.wave_min_tanks.max(12) } else { params.wave_min_tanks };
            let min_wt = if turtle && small_map && committed_heavy == 0 && obs.tick < 8000 { (post_clash_min + 1).min(13) } else { post_clash_min };
            let lead_press_1v1 = !enemy_air && enemy_has_fac && mem.recent_enemy_inf <= 10 && mem.last_armor_clash_tick > 0
                && screen_ready_1v1 && total_tanks >= 8 && total_tanks >= est_team_tanks + 3 && total_pwr >= known_enemy_pwr + 12;
            let parity_break = total_tanks >= 18 && total_tanks >= est_team_tanks + 3 && total_pwr >= known_enemy_pwr + 4;
            (screen_ready_1v1 && (total_tanks >= min_wt || (total_tanks >= min_wt.saturating_sub(1) && total_helis >= 1))
                && total_pwr >= known_enemy_pwr.saturating_add(params.wave_power_lead).max(min_wt * 4 + 4))
                || lead_press_1v1 || (momentum_press && screen_ready_1v1) || parity_break || parity_cap_ready
        };

    if launch_wave {
        let is_closeout = decisive_finish || post_siege_counter || armor_lead;
        if is_closeout { mem.closeout_push = true; }
        let reason = foreclose_reason.or(skybaron_reason).unwrap_or(
            if post_siege_counter { "post-siege counter-push" } else if decisive_finish { "liquidating production" } else if near_cap { "near supply cap" } else { "wave ready" }
        );
        let (rep_ours, rep_against) = if tm_n == 2 { (team_pwr as f32, team_enemy_pwr as f32) } else { (total_pwr as f32, known_enemy_pwr as f32) };
        mem.wave_call = WaveCall { reason, ours: rep_ours, against: Some(rep_against) };
        let mut reserve_ids = reserve_ids;
        if post_siege_counter && committed_heavy == 0 && total_inf < 4 && mem.recent_enemy_inf >= 10 && reserve_tanks >= 4 {
            if let Some(pos) = reserve_ids.iter().rposition(|&id| obs.my_units.iter().any(|u| u.id == id && u.kind == UnitKind::Tank)) {
                reserve_ids.remove(pos);
            }
        }
        for id in reserve_ids { mem.committed_attackers.insert(id); }
        let already_home_inf = obs.my_units.iter().filter(|u| u.kind == UnitKind::Infantry && !mem.committed_attackers.contains(&u.id) && !inf_reserve_ids.contains(&u.id) && Some(u.id) != mem.spotter_id && Some(u.id) != mem.sweeper_2_id && Some(u.id) != mem.picket_3_id).count();
        let already_wave_inf = obs.my_units.iter().filter(|u| u.kind == UnitKind::Infantry && mem.committed_attackers.contains(&u.id)).count();
        let min_escort = (if enemy_air { 6usize } else if tm_n == 2 { 4 } else { 5 }).saturating_sub(already_wave_inf);
        let spare_for_home = inf_reserve_ids.len().saturating_sub(min_escort);
        let keep_home_aa = if !has_t2 && mem.playbook == Playbook::Foreclose && !near_cap {
            1usize.saturating_sub(already_home_inf)
        } else if enemy_air && !near_cap {
            (if mem.peak_enemy_air_seen >= 2 { 2usize } else { 1 }).saturating_sub(already_home_inf).min(spare_for_home)
        } else { 0 };
        let take_inf = inf_reserve_ids.len().saturating_sub(keep_home_aa);
        for id in inf_reserve_ids.into_iter().take(take_inf) { mem.committed_attackers.insert(id); }
        if committed_heavy == 0 { mem.wave_state_tick = obs.tick; }
    }
}
