//! Lanchester-aware wave release, reinforcement batching, and tactical regroup controller.

use std::collections::BTreeSet;
use rts_sim::types::{MapPingKind, ProjectileKind, UnitKind};
use crate::narrator::WaveCall;
use crate::observe::{BotObservation, ObservedUnit};

use super::genes::Params;
use super::memory::TacticalMemory;
use super::recon::{cannon_range_at, dist_sq, has_teammate};

/// Evaluates local forward-vs-enemy power balance and triggers tactical regroup pullbacks.
#[allow(clippy::too_many_arguments)]
fn check_wave_regroup(mem: &mut TacticalMemory, obs: &BotObservation<'_>, params: &Params, hx: f32, hz: f32, ox: f32, oz: f32, vis_tanks: usize) {
    if mem.committed_attackers.is_empty() { mem.wave_peak_tanks = 0; return; }
    let fwd_cands: Vec<&ObservedUnit> = obs.my_units.iter().filter(|u| !u.is_docked() && u.kind != UnitKind::Engineer && mem.committed_attackers.contains(&u.id) && dist_sq(u.x, u.z, hx, hz) > 62.0 * 62.0).collect();
    let lead = fwd_cands.iter().copied().max_by(|a, b| {
        let sc = |c: &ObservedUnit| fwd_cands.iter().filter(|o| dist_sq(o.x, o.z, c.x, c.z) <= 36.0 * 36.0).map(|o| if o.kind == UnitKind::Tank { 4.0 } else { 1.0 }).sum::<f32>() * 100.0 + dist_sq(c.x, c.z, hx, hz).sqrt() * 0.1;
        sc(a).total_cmp(&sc(b))
    });
    let (mut fwd_pwr, mut fcx, mut fcz, mut fcnt, mut fwd_tanks, mut fwd_tank_pts) = (0.0_f32, 0.0_f32, 0.0_f32, 0usize, 0usize, Vec::new());
    if let Some(l) = lead {
        for u in obs.my_units.iter().filter(|u| !u.is_docked() && mem.committed_attackers.contains(&u.id) && dist_sq(u.x, u.z, l.x, l.z) <= 44.0 * 44.0) {
            let hp_w = (u.hp / u.max_hp.max(1.0)).clamp(0.25, 1.0);
            let w = match u.kind {
                UnitKind::Tank => { fwd_tanks += 1; fwd_tank_pts.push((u.x, u.z)); 4.2 * hp_w }
                UnitKind::Helicopter => (if u.rocket_count > 0 { 4.0 } else { 1.8 }) * hp_w,
                UnitKind::Infantry => 1.0 * hp_w,
                UnitKind::Engineer => 0.0,
            };
            if w > 0.0 { fwd_pwr += w; fcx += u.x; fcz += u.z; fcnt += 1; }
        }
    }
    if fcnt == 0 { return; }
    (fcx, fcz) = (fcx / fcnt as f32, fcz / fcnt as f32);
    for a in obs.ally_units.iter().filter(|a| !a.is_docked() && dist_sq(a.x, a.z, fcx, fcz) < 52.0 * 52.0) {
        let hp_w = (a.hp / a.max_hp.max(1.0)).clamp(0.25, 1.0);
        fwd_pwr += match a.kind { UnitKind::Tank => { fwd_tanks += 1; fwd_tank_pts.push((a.x, a.z)); 4.2 * hp_w } UnitKind::Helicopter if a.rocket_count > 0 => 3.8 * hp_w, UnitKind::Infantry => 1.0 * hp_w, _ => 0.0 };
    }
    mem.wave_peak_tanks = mem.wave_peak_tanks.max(fwd_tanks);

    let (mut enemy_pwr, mut enemy_tanks) = (0.0_f32, 0usize);
    for e in &obs.enemy_units {
        let d2 = dist_sq(e.x, e.z, fcx, fcz);
        let hp_w = (e.hp / e.max_hp.max(1.0)).clamp(0.3, 1.0);
        match e.kind {
            UnitKind::Tank => {
                let cr2 = (cannon_range_at(obs, e.x, e.z) + 4.5).powi(2);
                if d2 < 65.0 * 65.0 || fwd_tank_pts.iter().any(|&(tx, tz)| dist_sq(e.x, e.z, tx, tz) <= cr2) { enemy_tanks += 1; enemy_pwr += 4.2 * hp_w; }
            }
            UnitKind::Helicopter if d2 < 34.0 * 34.0 => enemy_pwr += (if e.rocket_count > 0 { 3.8 } else { 1.8 }) * hp_w,
            UnitKind::Infantry if d2 < 35.0 * 35.0 => {
                let in_baz = fwd_tank_pts.iter().any(|&(tx, tz)| dist_sq(tx, tz, e.x, e.z) <= 29.0 * 29.0);
                enemy_pwr += (if in_baz { if e.is_fortified() { 1.25 } else { 0.90 } } else { 0.32 }) * hp_w;
            }
            _ => {}
        }
    }
    for (idx, n) in mem.pending_noises.iter().enumerate() {
        if n.kind == ProjectileKind::TankShell && dist_sq(n.x, n.z, fcx, fcz) < 67.0 * 67.0
            && !mem.pending_noises[..idx].iter().any(|p| p.kind == ProjectileKind::TankShell && dist_sq(p.x, p.z, n.x, n.z) < 7.0 * 7.0)
        { enemy_tanks += 1; enemy_pwr += 4.2; }
    }

    let tm = has_teammate(obs);
    let eb_r = if tm { 44.0 } else { 54.0 };
    let in_eb = obs.enemy_buildings.iter().any(|b| b.kind.is_production() && b.hp > b.max_hp * 0.35 && dist_sq(b.x, b.z, fcx, fcz) < eb_r * eb_r);
    let deep_enemy = dist_sq(fcx, fcz, ox, oz) * 1.18 < dist_sq(fcx, fcz, hx, hz);
    let team_tanks = obs.my_units.iter().chain(obs.ally_units.iter()).filter(|u| u.kind == UnitKind::Tank && !u.is_docked()).count();
    let closeout = team_tanks >= 7 && team_tanks >= vis_tanks * 2 + 3 && team_tanks >= mem.recent_enemy_tanks + 3;
    if in_eb && enemy_pwr >= 4.2 && !closeout { enemy_pwr += if !tm && fwd_tanks <= 5 { 3.5 } else { 2.8 }; }

    let safe_siege = fwd_tanks >= if tm { 3 } else { 4 } && fwd_tanks >= enemy_tanks + if tm { 1 } else { 2 }
        && obs.enemy_buildings.iter().any(|b| b.kind.is_production() && obs.my_units.iter().any(|t| t.kind == UnitKind::Tank && mem.committed_attackers.contains(&t.id) && dist_sq(t.x, t.z, b.x, b.z) <= 53.5 * 53.5));
    let near_cap = obs.effective_supply_used() * 5 >= (obs.economy.unit_cap as usize) * 4;
    let pull_mult = if closeout { params.retreat_power_ratio.max(1.22) }
        else if in_eb { if tm { (params.retreat_power_ratio * 0.94).max(0.74) } else { (params.retreat_power_ratio * 0.88).max(0.72) } }
        else { params.retreat_power_ratio };
    let whittled = !near_cap && fwd_tanks > 0 && fwd_tanks <= 2 && (enemy_tanks >= 3 || (deep_enemy && mem.recent_enemy_tanks >= 4));
    let bloodied_turn = tm && !near_cap && !closeout && !safe_siege && mem.wave_peak_tanks >= 8 && fwd_tanks * 3 <= mem.wave_peak_tanks * 2 && enemy_pwr >= fwd_pwr * 0.98 && enemy_tanks > fwd_tanks;
    let ally_retreat = tm && !near_cap && !closeout && !safe_siege && enemy_pwr >= fwd_pwr * 0.75 && obs.team_pings.iter().any(|p| p.player_id != obs.player_id && p.kind == MapPingKind::Repair && p.age_ticks <= 36);
    if (!near_cap && !safe_siege && enemy_pwr > fwd_pwr * pull_mult && enemy_pwr >= 6.5) || whittled || bloodied_turn || ally_retreat {
        mem.committed_attackers.clear();
        mem.wave_peak_tanks = 0;
        (mem.regroup_until_tick, mem.wave_state_tick) = (obs.tick + params.regroup_ticks, obs.tick);
        let reason = if ally_retreat { "ally called pullback" } else if bloodied_turn { "heavy tank losses" } else if whittled { "too few tanks left" } else { "outgunned at the front" };
        mem.wave_call = WaveCall { reason, ours: fwd_pwr, against: Some(enemy_pwr) };
    }
}

/// Evaluates reserve army thresholds and commits attackers to launch or reinforce waves.
#[allow(clippy::too_many_arguments)]
pub fn refresh_wave_controller(mem: &mut TacticalMemory, obs: &BotObservation<'_>, params: &Params, alive_ids: &BTreeSet<u32>, hx: f32, hz: f32, ox: f32, oz: f32, vis_tanks: usize, has_t2: bool) {
    mem.committed_attackers.retain(|id| alive_ids.contains(id));
    check_wave_regroup(mem, obs, params, hx, hz, ox, oz, vis_tanks);

    if obs.tick < mem.regroup_until_tick { return; }

    let (mut reserve_ids, mut inf_reserve_ids) = (Vec::new(), Vec::new());
    let (mut total_inf, mut total_tanks, mut reserve_tanks, mut total_helis, mut total_pwr, mut reserve_pwr) = (0usize, 0usize, 0usize, 0usize, 0usize, 0usize);
    for u in &obs.my_units {
        if u.is_garrisoned() || u.is_docked() || mem.docking_vehicles.contains_key(&u.id) || Some(u.id) == mem.spotter_id || Some(u.id) == mem.sweeper_2_id || Some(u.id) == mem.observer_id { continue; }
        let p = match u.kind {
            UnitKind::Infantry => { total_inf += 1; 1 }
            UnitKind::Tank => { total_tanks += 1; 4 }
            UnitKind::Helicopter if u.rocket_count > 0 => { total_helis += 1; 4 }
            _ => 0,
        };
        if p == 0 { continue; }
        total_pwr += p;
        if !mem.committed_attackers.contains(&u.id) {
            if u.kind == UnitKind::Infantry { inf_reserve_ids.push(u.id); } else { reserve_ids.push(u.id); }
            reserve_pwr += p;
            if u.kind == UnitKind::Tank { reserve_tanks += 1; }
        }
    }
    if reserve_ids.is_empty() && inf_reserve_ids.is_empty() { return; }

    let near_cap = obs.effective_supply_used() * 4 >= (obs.economy.unit_cap as usize) * 3;
    let small_map = obs.map_width.min(obs.map_height) <= 210;
    let enemy_air = mem.enemy_has_active_air(obs.tick);
    let committed_heavy = obs.my_units.iter().filter(|u| mem.committed_attackers.contains(&u.id) && matches!(u.kind, UnitKind::Tank | UnitKind::Helicopter)).count();
    let ally_regrouping = obs.team_pings.iter().any(|p| p.player_id != obs.player_id && p.kind == MapPingKind::Repair && p.age_ticks <= 210);
    let ally_pushing = if ally_regrouping { 0 } else { obs.ally_units.iter().filter(|a| matches!(a.kind, UnitKind::Tank | UnitKind::Helicopter) && dist_sq(a.x, a.z, hx, hz) > 78.0 * 78.0).count() };
    let ally_tanks = obs.ally_units.iter().filter(|a| a.kind == UnitKind::Tank && !a.is_docked()).count();
    let tm_n = if has_teammate(obs) { 2 } else { 1 };
    let armor_lead = (total_tanks + ally_tanks) >= 8 * tm_n && (total_tanks + ally_tanks) >= vis_tanks * 2 + 2 * tm_n && (total_tanks + ally_tanks) >= mem.recent_enemy_tanks + 3 * tm_n;
    let est_single_tanks = ((obs.tick.saturating_sub(3900) / 360) as usize).min(if tm_n > 1 { 22 } else { 18 });
    let unseen_t2_boom = !mem.blunted_enemy_rush && !enemy_air && obs.tick >= 3900 && if tm_n > 1 { !mem.seen_enemy_t2_bldg || mem.recent_enemy_tanks < 6 && obs.tick < 7600 } else { mem.recent_enemy_tanks == 0 };
    let est_team_tanks = if unseen_t2_boom { mem.recent_enemy_tanks.max(est_single_tanks * tm_n) } else { mem.recent_enemy_tanks };
    let est_enemy_tanks = est_team_tanks.div_ceil(tm_n);
    let est_enemy_inf = if mem.recent_enemy_tanks == 0 && !mem.blunted_enemy_rush && !enemy_air && obs.tick >= 3900 {
        mem.recent_enemy_inf.div_ceil(tm_n).max(7)
    } else { mem.recent_enemy_inf.div_ceil(tm_n) };
    let known_enemy_pwr = est_enemy_tanks * 4 + mem.recent_enemy_helis.div_ceil(tm_n) * 4 + est_enemy_inf;
    let turtle = small_map || est_enemy_tanks >= 2 || est_enemy_inf >= 6 || (obs.tick >= 6200 && mem.committed_attackers.is_empty());

    let launch_wave = if !has_t2 { near_cap && reserve_pwr >= 8 }
        else if enemy_air && mem.recent_enemy_tanks == 0 {
            (total_tanks >= 2 && total_inf >= 7) || (total_tanks >= 1 && total_inf >= 9) || (total_helis >= 1 && total_inf >= 7)
                || (total_helis >= 2 && total_pwr >= 11) || (ally_pushing >= 2 && total_pwr >= 6) || (committed_heavy >= 1 && inf_reserve_ids.len() >= 3) || near_cap
        } else if enemy_air && total_helis == 0 {
            (total_tanks >= 3 && total_inf >= 7) || (ally_pushing >= 2 && total_tanks >= 2 && total_inf >= 5)
                || (committed_heavy >= 2 && (reserve_tanks >= 1 || inf_reserve_ids.len() >= 3)) || near_cap
        } else if committed_heavy >= 3 && committed_heavy + reserve_tanks + ally_tanks >= mem.recent_enemy_tanks {
            reserve_tanks >= 2 || ((committed_heavy >= 6 || armor_lead) && (reserve_tanks >= 1 || reserve_pwr >= 3)) || reserve_pwr >= 8 || near_cap
        } else if mem.blunted_enemy_rush && mem.recent_enemy_tanks == 0 && mem.recent_enemy_inf < 10 && obs.tick < 7600 {
            (total_tanks >= 2 && total_inf >= 6) || total_tanks >= 3 || near_cap
        } else if turtle {
            let min_wt = if small_map && tm_n == 1 && committed_heavy == 0 && obs.tick < 8000 { (params.wave_min_tanks + 1).min(9) } else { params.wave_min_tanks };
            let parity_break = if tm_n == 1 { total_tanks >= 18 && total_tanks >= est_team_tanks + 1 } else { mem.seen_enemy_t2_bldg && total_tanks >= 10 && total_tanks + ally_tanks >= mem.recent_enemy_tanks * 2 + 4 };
            ((total_tanks >= min_wt || (total_tanks >= min_wt.saturating_sub(1) && total_helis >= 1))
                && total_pwr >= known_enemy_pwr.saturating_add(params.wave_power_lead).max(min_wt * 4 + 3))
                || parity_break || (ally_pushing >= 4 && total_tanks >= 5 && total_pwr * 4 >= known_enemy_pwr * 3 && total_tanks + ally_tanks >= est_team_tanks) || near_cap
        } else {
            let base_pwr = params.wave_min_tanks * 4 + 3;
            let parity_break = tm_n == 1 && total_tanks >= 18 && total_tanks >= est_team_tanks + 1;
            (total_tanks >= params.wave_min_tanks && total_pwr >= known_enemy_pwr.saturating_add(params.wave_power_lead).max(base_pwr))
                || parity_break || (total_tanks >= params.wave_min_tanks.saturating_sub(1) && total_helis >= 1 && total_pwr >= base_pwr)
                || (ally_pushing >= 4 && total_tanks >= 5 && total_pwr * 4 >= known_enemy_pwr * 3) || near_cap
        };

    if launch_wave {
        let reason = if near_cap { "near supply cap" } else { "wave ready" };
        mem.wave_call = WaveCall { reason, ours: total_pwr as f32, against: Some(known_enemy_pwr as f32) };
        for id in reserve_ids { mem.committed_attackers.insert(id); }
        let keep_home_aa = if enemy_air && !near_cap {
            2usize.saturating_sub(obs.my_units.iter().filter(|u| u.kind == UnitKind::Infantry && !mem.committed_attackers.contains(&u.id) && !inf_reserve_ids.contains(&u.id)).count())
        } else { 0 };
        let take_inf = inf_reserve_ids.len().saturating_sub(keep_home_aa);
        for id in inf_reserve_ids.into_iter().take(take_inf) { mem.committed_attackers.insert(id); }
        mem.wave_state_tick = obs.tick;
    }
}
