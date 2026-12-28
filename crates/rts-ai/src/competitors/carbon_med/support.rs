//! Off-map tactical support (`ArtilleryCall`, `SmokeCall`) and 2v2 `MapPing` team coordination.

use rts_sim::types::{BuildingKind, FowState, MapPingKind, UnitKind};
use rts_sim::vars::defaults;
use crate::observe::{BotObservation, ObservedUnit};

use super::memory::TacticalMemory;
use super::orders::PrioritizedCmd;
use super::placement::team_role_info;
use super::plans::Playbook;
use super::recon::{clamp_map, dist_sq, has_complete_t2, has_teammate, pick_ground_combat_target, step_clamped, unit_group_centroid};

/// Scores and calls off-map Artillery strikes on enemy production buildings or static unit clusters.
#[allow(clippy::too_many_arguments)]
fn try_call_artillery(obs: &BotObservation<'_>, mem: &TacticalMemory, home_x: f32, home_z: f32, has_t2: bool, my_active_tanks: usize, banking_major_tech: bool, distinct_allies: usize, team_slot: usize, avail_credits: &mut f32, out_cmds: &mut Vec<PrioritizedCmd>) -> Option<(f32, f32)> {
    let arty_cost = defaults().artillery.cost;
    let enemy_trench_mass = obs.enemy_units.iter().filter(|e| e.kind == UnitKind::Infantry && e.is_fortified()).count() >= 5;
    let block_for_tech = banking_major_tech && !enemy_trench_mass && !(mem.saving_second_factory && my_active_tanks >= 7 && *avail_credits >= arty_cost) && *avail_credits < 2250.0;
    let _ = (distinct_allies, team_slot);
    if !has_t2 || (my_active_tanks < 2 && !enemy_trench_mass && *avail_credits < 2000.0) || block_for_tech
        || mem.pending_build.is_some() || obs.economy.artillery_cooldown_sec > 0.0
        || *avail_credits < arty_cost || !mem.last_artillery_strike.is_none_or(|(_, _, t)| obs.tick.saturating_sub(t) > 100)
    { return None; }

    let friendly_safe = |tx: f32, tz: f32, fow: FowState| -> bool {
        let (min_b, min_u) = if fow == FowState::Visible { (17.5, 16.0) } else { (34.0, 32.0) };
        !obs.my_buildings.iter().chain(obs.ally_buildings.iter()).any(|b| dist_sq(b.x, b.z, tx, tz) < min_b * min_b)
            && !obs.my_units.iter().chain(obs.ally_units.iter()).any(|u| !u.is_docked() && dist_sq(u.x, u.z, tx, tz) < min_u * min_u)
    };
    let ally_pinged = |tx: f32, tz: f32| obs.team_pings.iter().any(|p| p.player_id != obs.player_id && p.kind == MapPingKind::Attack && p.age_ticks <= 280 && dist_sq(p.x, p.z, tx, tz) < 24.0 * 24.0);

    let mut best_arty: Option<(f32, f32, f32)> = None;
    for eb in &obs.enemy_buildings {
        if !eb.kind.is_production() { continue; }
        let fow = obs.fow_at(eb.x, eb.z);
        if fow == FowState::Unexplored || (fow != FowState::Visible && *avail_credits < 1800.0 && obs.effective_supply_used() < 106) { continue; }
        let nb = obs.enemy_buildings.iter().find(|ob| ob.id != eb.id && ob.kind.is_production() && dist_sq(ob.x, ob.z, eb.x, eb.z) <= 20.0 * 20.0);
        let (aim_x, aim_z) = if let Some(n) = nb { clamp_map(obs, eb.x * 0.65 + n.x * 0.35, eb.z * 0.65 + n.z * 0.35, 6.0) }
            else { step_clamped(obs, eb.x, eb.z, eb.x - home_x, eb.z - home_z, 1.0, 4.2, 6.0) };
        let aim_fow = obs.fow_at(aim_x, aim_z);
        let (fx, fz, ffow) = if aim_fow == FowState::Visible && friendly_safe(aim_x, aim_z, aim_fow) { (aim_x, aim_z, aim_fow) }
            else if friendly_safe(eb.x, eb.z, fow) { (eb.x, eb.z, fow) } else { continue; };
        if ally_pinged(fx, fz) { continue; }
        let defenders = obs.enemy_units.iter().filter(|e| dist_sq(e.x, e.z, fx, fz) < 13.0 * 13.0).count() as f32;
        let k_score = match eb.kind { BuildingKind::Factory => 115.0, BuildingKind::Helipad => 100.0, BuildingKind::Barracks => 92.0, _ => 40.0 };
        let score = k_score + if ffow == FowState::Visible { 55.0 } else { 0.0 } + if nb.is_some() { 24.0 } else { 0.0 } + defenders * 14.0;
        if best_arty.is_none_or(|b| score > b.0) { best_arty = Some((score, fx, fz)); }
    }

    for e in &obs.enemy_units {
        if e.kind.is_air() || e.is_moving() || obs.fow_at(e.x, e.z) != FowState::Visible { continue; }
        let (mut val, mut cx, mut cz, mut cnt) = (0.0_f32, 0.0_f32, 0.0_f32, 0usize);
        for o in &obs.enemy_units {
            if !o.kind.is_air() && !o.is_moving() && dist_sq(e.x, e.z, o.x, o.z) <= 10.5 * 10.5 {
                let w = match o.kind { UnitKind::Tank => 32.0, UnitKind::Infantry if o.is_fortified() => 26.0, UnitKind::Engineer if o.is_working() => 20.0, _ => 0.0 };
                if w > 0.0 { val += w; cx += o.x; cz += o.z; cnt += 1; }
            }
        }
        if cnt >= 3 && val >= 92.0 {
            (cx, cz) = (cx / cnt as f32, cz / cnt as f32);
            if obs.fow_at(cx, cz) == FowState::Visible && !ally_pinged(cx, cz) && friendly_safe(cx, cz, FowState::Visible) && best_arty.is_none_or(|b| val > b.0) {
                best_arty = Some((val, cx, cz));
            }
        }
    }

    let shroud_min_cnt = 3;
    let live_shooters: Vec<(f32, f32)> = mem.recent_shell_shooters.iter()
        .filter(|&&(_, _, ht)| obs.tick.saturating_sub(ht) <= 84)
        .map(|&(sx, sz, _)| (sx, sz)).collect();
    let allow_shroud_arty = my_active_tanks >= if distinct_allies != 0 { 7 } else { 8 } || *avail_credits >= 1350.0;
    if best_arty.is_none() && *avail_credits >= arty_cost && allow_shroud_arty && live_shooters.len() >= shroud_min_cnt {
        for &(sx, sz) in &live_shooters {
            let (mut cx, mut cz, mut cnt) = (0.0_f32, 0.0_f32, 0usize);
            for &(ox, oz) in &live_shooters {
                if dist_sq(sx, sz, ox, oz) <= 12.5 * 12.5 { cx += ox; cz += oz; cnt += 1; }
            }
            if cnt >= shroud_min_cnt {
                (cx, cz) = (cx / cnt as f32, cz / cnt as f32);
                let fow = obs.fow_at(cx, cz);
                if fow != FowState::Unexplored && !ally_pinged(cx, cz) && friendly_safe(cx, cz, fow) {
                    let sc = 76.0 + (cnt as f32) * 10.0;
                    if best_arty.is_none_or(|b| sc > b.0) { best_arty = Some((sc, cx, cz)); }
                }
            }
        }
    }
    if best_arty.is_none() && (*avail_credits >= 1800.0 || obs.effective_supply_used() >= 106) {
        for rb in &mem.remembered_enemy_buildings {
            let fow = obs.fow_at(rb.x, rb.z);
            if fow != FowState::Unexplored && !ally_pinged(rb.x, rb.z) && friendly_safe(rb.x, rb.z, fow) {
                let score = match rb.kind { BuildingKind::Factory => 75.0, BuildingKind::Helipad => 68.0, _ => 60.0 };
                if best_arty.is_none_or(|b| score > b.0) { best_arty = Some((score, rb.x, rb.z)); }
            }
        }
    }
    let (_, ax, az) = best_arty?;
    let (ax, az) = clamp_map(obs, ax, az, 6.0);
    out_cmds.push(PrioritizedCmd::artillery(obs.player_id, ax, az));
    *avail_credits -= arty_cost;
    Some((ax, az))
}

/// Deploys tactical Smoke to blind enemy flank/back ranks in Tank battles, screen retreating Tanks, or protect sieged buildings.
fn try_call_smoke(obs: &BotObservation<'_>, mem: &TacticalMemory, home_x: f32, home_z: f32, has_t2: bool, banking_major_tech: bool, avail_credits: f32, out_cmds: &mut Vec<PrioritizedCmd>) {
    let smoke_cost = defaults().smoke.cost;
    let cannon_near = |tx: f32, tz: f32| obs.enemy_units.iter().any(|e| e.kind == UnitKind::Tank && dist_sq(e.x, e.z, tx, tz) < 49.5 * 49.5)
        || mem.recent_shell_shooters.iter().any(|&(sx, sz, _)| dist_sq(sx, sz, tx, tz) < 51.5 * 51.5);
    let my_tanks: Vec<ObservedUnit> = obs.my_units.iter().copied().filter(|u| u.kind == UnitKind::Tank && !u.is_docked()).collect();
    let retreating_under_fire: Vec<ObservedUnit> = if obs.tick < mem.regroup_until_tick {
        my_tanks.iter().copied().filter(|u| cannon_near(u.x, u.z)).collect()
    } else { Vec::new() };
    let fac_fed = obs.my_buildings.iter().any(|b| b.kind == BuildingKind::Factory && b.is_complete() && b.queue_len >= 1) || avail_credits >= 650.0;
    let need_retreat_smoke = (fac_fed && retreating_under_fire.len() >= 2)
        || retreating_under_fire.iter().filter(|t| t.hp < t.max_hp * 0.62).count() >= 2;
    let crit_bldg = obs.my_buildings.iter().any(|b| b.kind.is_production() && b.is_complete() && b.hp < b.max_hp * 0.58);
    let vis_et: Vec<&ObservedUnit> = obs.enemy_units.iter().filter(|e| e.kind == UnitKind::Tank && obs.fow_at(e.x, e.z) == FowState::Visible).collect();
    let shroud_ambush = !mem.committed_attackers.is_empty() && fac_fed && my_tanks.len() >= 6 && mem.recent_shell_shooters.len() >= 2 && my_tanks.iter().any(|t| mem.last_hit_tick.get(&t.id).is_some_and(|&ht| obs.tick.saturating_sub(ht) <= 56));
    let foreclose_smoke = mem.playbook == Playbook::Foreclose && !mem.committed_attackers.is_empty() && fac_fed && my_tanks.len() >= 2 && (vis_et.len() >= 2 || !mem.recent_shell_shooters.is_empty());
    let off_split = (!mem.committed_attackers.is_empty() && fac_fed && my_tanks.len() >= if has_teammate(obs) { 6 } else { 7 } && vis_et.len() >= if has_teammate(obs) { 4 } else { 3 }) || shroud_ambush || foreclose_smoke;
    if !has_t2 || mem.pending_build.is_some() || obs.economy.smoke_cooldown_sec > 0.0 || avail_credits < smoke_cost
        || (!need_retreat_smoke && !crit_bldg && !off_split) || (banking_major_tech && !crit_bldg && avail_credits < 2250.0)
        || !mem.last_smoke_strike.is_none_or(|(_, _, t)| obs.tick.saturating_sub(t) > 100)
    { return; }

    let already_smoked = |x: f32, z: f32| obs.smoke_clouds.iter().any(|s| s.remaining_sec > 4.0 && dist_sq(s.x, s.z, x, z) < 11.0 * 11.0);
    let mut smoke_pt: Option<(f32, f32)> = None;
    if need_retreat_smoke {
        let w_ids: Vec<u32> = retreating_under_fire.iter().map(|t| t.id).collect();
        let (wx, wz) = unit_group_centroid(&retreating_under_fire, &w_ids, home_x, home_z);
        if let Some((ex, ez)) = obs.enemy_units.iter().filter(|e| e.kind == UnitKind::Tank).map(|e| (e.x, e.z)).chain(mem.recent_shell_shooters.iter().map(|&(sx, sz, _)| (sx, sz))).min_by(|a, b| dist_sq(wx, wz, a.0, a.1).total_cmp(&dist_sq(wx, wz, b.0, b.1))).filter(|&(ex, ez)| dist_sq(ex, ez, wx, wz) > 15.0 * 15.0) {
            let (sx, sz) = step_clamped(obs, wx, wz, ex - wx, ez - wz, 1.0, 12.5, 6.0);
            if obs.fow_at(sx, sz) != FowState::Unexplored && !already_smoked(sx, sz) { smoke_pt = Some((sx, sz)); }
        }
    }
    if smoke_pt.is_none() && crit_bldg {
        if let Some(ub) = obs.my_buildings.iter().find(|b| b.kind.is_production() && b.is_complete() && b.hp < b.max_hp * 0.68) {
            if let Some(sh) = obs.enemy_units.iter().filter(|e| matches!(e.kind, UnitKind::Tank | UnitKind::Infantry) && (20.0 * 20.0..=50.0 * 50.0).contains(&dist_sq(e.x, e.z, ub.x, ub.z))).min_by(|a, b| dist_sq(ub.x, ub.z, a.x, a.z).total_cmp(&dist_sq(ub.x, ub.z, b.x, b.z))) {
                let (sx, sz) = step_clamped(obs, ub.x, ub.z, sh.x - ub.x, sh.z - ub.z, 1.0, 10.0, 6.0);
                if obs.fow_at(sx, sz) != FowState::Unexplored && !already_smoked(sx, sz) { smoke_pt = Some((sx, sz)); }
            }
        }
    }
    if smoke_pt.is_none() && off_split {
        let t_ids: Vec<u32> = my_tanks.iter().map(|t| t.id).collect();
        let (tcx, tcz) = unit_group_centroid(&my_tanks, &t_ids, home_x, home_z);
        let mut engaged_et: Vec<&ObservedUnit> = vis_et.into_iter().filter(|e| dist_sq(e.x, e.z, tcx, tcz) <= 56.0 * 56.0 && !already_smoked(e.x, e.z)).collect();
        if engaged_et.len() >= 3 {
            engaged_et.sort_by(|a, b| dist_sq(a.x, a.z, tcx, tcz).total_cmp(&dist_sq(b.x, b.z, tcx, tcz)));
            let front_e = engaged_et[0];
            let f_ang = (front_e.z - tcz).atan2(front_e.x - tcx);
            let clear_of_allies = |e: &ObservedUnit| !obs.my_units.iter().chain(obs.ally_units.iter()).any(|u| u.kind == UnitKind::Tank && dist_sq(u.x, u.z, e.x, e.z) < 11.0 * 11.0);
            let pincer_wing = engaged_et.iter().skip(1).copied()
                .filter(|e| {
                    let da = ((e.z - tcz).atan2(e.x - tcx) - f_ang).sin().abs();
                    dist_sq(e.x, e.z, front_e.x, front_e.z) >= 16.0 * 16.0 && da >= 0.36 && clear_of_allies(e)
                })
                .max_by_key(|e| engaged_et.iter().filter(|o| dist_sq(o.x, o.z, e.x, e.z) <= 10.5 * 10.5).count());
            if let Some(wing_e) = pincer_wing.or_else(|| {
                engaged_et.iter().skip(engaged_et.len() / 2).copied()
                    .filter(|e| dist_sq(e.x, e.z, front_e.x, front_e.z) >= 11.5 * 11.5 && clear_of_allies(e))
                    .max_by_key(|e| engaged_et.iter().filter(|o| dist_sq(o.x, o.z, e.x, e.z) <= 8.5 * 8.5).count())
            }) {
                smoke_pt = Some((wing_e.x, wing_e.z));
            }
        } else if shroud_ambush {
            if let Some(&(sx, sz, _)) = mem.recent_shell_shooters.iter()
                .filter(|&&(sx, sz, _)| obs.fow_at(sx, sz) != FowState::Unexplored && dist_sq(sx, sz, tcx, tcz) <= 54.0 * 54.0 && !already_smoked(sx, sz))
                .max_by_key(|&&(sx, sz, _)| mem.recent_shell_shooters.iter().filter(|&&(ox, oz, _)| dist_sq(sx, sz, ox, oz) <= 12.0 * 12.0).count())
            {
                let (bx, bz) = step_clamped(obs, sx, sz, tcx - sx, tcz - sz, 1.0, 4.5, 6.0);
                if obs.fow_at(bx, bz) != FowState::Unexplored && !already_smoked(bx, bz) { smoke_pt = Some((bx, bz)); }
            }
        }
    }
    if let Some((sx, sz)) = smoke_pt { out_cmds.push(PrioritizedCmd::smoke(obs.player_id, sx, sz)); }
}

/// Coordinates off-map Artillery, tactical Smoke, and 2v2 MapPing team signals.
pub fn micro_support_abilities(obs: &BotObservation<'_>, mem: &mut TacticalMemory, mut avail_credits: f32, out_cmds: &mut Vec<PrioritizedCmd>) {
    let (home_x, home_z) = mem.home(obs);
    let (has_t2, my_active_tanks) = (has_complete_t2(obs), obs.my_units.iter().filter(|u| u.kind == UnitKind::Tank && !u.is_docked()).count());
    let (distinct_allies_sup, team_slot_sup) = team_role_info(obs);
    let banking_major_tech = mem.saving_second_factory || (mem.recent_enemy_helis >= 3 && mem.recent_enemy_tanks == 0 && !obs.my_buildings.iter().chain(obs.ally_buildings.iter()).any(|b| b.kind == BuildingKind::Helipad));
    let enemy_trench_mass = obs.enemy_units.iter().filter(|e| e.kind == UnitKind::Infantry && e.is_fortified()).count() >= 5;
    if (enemy_trench_mass && obs.economy.credits >= 850.0) || obs.economy.credits >= 1550.0 {
        avail_credits = avail_credits.max(obs.economy.credits - if mem.pending_build.is_some() { 1400.0 } else { 0.0 });
    }

    let just_fired_arty = try_call_artillery(obs, mem, home_x, home_z, has_t2, my_active_tanks, banking_major_tech, distinct_allies_sup, team_slot_sup, &mut avail_credits, out_cmds);
    try_call_smoke(obs, mem, home_x, home_z, has_t2, banking_major_tech, avail_credits, out_cmds);

    let ping_pending_for_wave = mem.wave_state_tick > 0 && !mem.last_ping_tick.is_some_and(|t| t >= mem.wave_state_tick);
    let real_retreat = obs.tick < mem.regroup_until_tick && mem.wave_call.against.unwrap_or(0.0) > mem.wave_call.ours * 1.05 && mem.wave_call.against.unwrap_or(0.0) >= 10.0;
    let just_retreated = real_retreat && obs.tick.saturating_sub(mem.wave_state_tick) <= 68 && ping_pending_for_wave;
    let just_launched = !mem.committed_attackers.is_empty() && obs.tick.saturating_sub(mem.wave_state_tick) <= 68 && ping_pending_for_wave;
    let ping_cd = if just_fired_arty.is_some() || just_retreated || just_launched { 40 } else { 420 };
    if has_teammate(obs) && mem.last_ping_tick.is_none_or(|t| obs.tick.saturating_sub(t) >= ping_cd) {
        let base_att = obs.enemy_units.iter().find(|e| e.kind != UnitKind::Engineer && obs.my_buildings.iter().any(|b| b.kind.is_production() && dist_sq(e.x, e.z, b.x, b.z) < 34.0 * 34.0));
        let ping_choice = if just_retreated { Some((MapPingKind::Repair, home_x, home_z)) }
            else if let Some((ax, az)) = just_fired_arty { Some((MapPingKind::Attack, ax, az)) }
            else if let Some(att) = base_att { Some((MapPingKind::Defend, att.x, att.z)) }
            else if let Some((ax, az, t)) = mem.last_artillery_strike { (obs.tick.saturating_sub(t) <= 30).then_some((MapPingKind::Attack, ax, az)) }
            else if just_launched {
                let (px, pz) = pick_ground_combat_target(obs, mem, true, true);
                Some((MapPingKind::Attack, px, pz))
            } else { None };
        if let Some((kind, px, pz)) = ping_choice { out_cmds.push(PrioritizedCmd::ping(obs.player_id, kind, px, pz)); }
    }
}
