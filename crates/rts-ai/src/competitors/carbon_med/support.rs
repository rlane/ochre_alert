//! Off-map tactical support (`ArtilleryCall`, `SmokeCall`) and 2v2 `MapPing` team coordination.

use rts_sim::types::{BuildingKind, FowState, MapPingKind, UnitKind};
use crate::observe::{BotObservation, ObservedUnit};

use super::memory::TacticalMemory;
use super::orders::PrioritizedCmd;
use super::placement::team_role_info;
use super::recon::{clamp_map, dist_sq, has_complete_t2, has_teammate, opp_base, point_to_segment_dist_sq, step_clamped, unit_group_centroid, vanguard_tank_centroid};

/// Scores and calls off-map Artillery strikes on enemy production buildings or static unit clusters.
#[allow(clippy::too_many_arguments)]
fn try_call_artillery(obs: &BotObservation<'_>, mem: &TacticalMemory, home_x: f32, home_z: f32, has_t2: bool, my_active_tanks: usize, banking_major_tech: bool, distinct_allies: usize, team_slot: usize, avail_credits: &mut f32, out_cmds: &mut Vec<PrioritizedCmd>) -> Option<(f32, f32)> {
    if !has_t2 || (my_active_tanks < 3 && *avail_credits < 2400.0) || (banking_major_tech && *avail_credits < 3200.0)
        || (distinct_allies != 0 && !(((obs.tick / 24) as usize) + team_slot).is_multiple_of(2))
        || mem.pending_build.is_some() || obs.economy.artillery_cooldown_sec > 0.0
        || *avail_credits < 1000.0 || !mem.last_artillery_strike.is_none_or(|(_, _, t)| obs.tick.saturating_sub(t) > 100)
    { return None; }

    let friendly_safe = |tx: f32, tz: f32, fow: FowState| -> bool {
        let (min_b, min_u) = if fow == FowState::Visible { (19.0, 17.5) } else { (31.0, 29.0) };
        !obs.my_buildings.iter().chain(obs.ally_buildings.iter()).any(|b| dist_sq(b.x, b.z, tx, tz) < min_b * min_b)
            && !obs.my_units.iter().chain(obs.ally_units.iter()).any(|u| !u.is_docked() && dist_sq(u.x, u.z, tx, tz) < min_u * min_u)
    };
    let ally_pinged = |tx: f32, tz: f32| obs.team_pings.iter().any(|p| p.player_id != obs.player_id && p.kind == MapPingKind::Attack && p.age_ticks <= 280 && dist_sq(p.x, p.z, tx, tz) < 24.0 * 24.0);

    let mut best_arty: Option<(f32, f32, f32)> = None;
    for eb in &obs.enemy_buildings {
        if !eb.kind.is_production() { continue; }
        let fow = obs.fow_at(eb.x, eb.z);
        if fow == FowState::Unexplored || (fow != FowState::Visible && *avail_credits < 1800.0 && obs.tick < 9600) { continue; }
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
            if !o.kind.is_air() && !o.is_moving() && dist_sq(e.x, e.z, o.x, o.z) <= 10.0 * 10.0 {
                let w = match o.kind { UnitKind::Infantry if o.is_fortified() => 26.0, UnitKind::Tank => 24.0, UnitKind::Engineer if o.is_working() => 20.0, _ => 0.0 };
                if w > 0.0 { val += w; cx += o.x; cz += o.z; cnt += 1; }
            }
        }
        if cnt >= 4 && val >= 92.0 {
            (cx, cz) = (cx / cnt as f32, cz / cnt as f32);
            if obs.fow_at(cx, cz) == FowState::Visible && !ally_pinged(cx, cz) && friendly_safe(cx, cz, FowState::Visible) && best_arty.is_none_or(|b| val > b.0) {
                best_arty = Some((val, cx, cz));
            }
        }
    }

    if best_arty.is_none() && (my_active_tanks >= 4 || *avail_credits >= 1650.0 || obs.tick >= 9600) {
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
    *avail_credits -= 1000.0;
    Some((ax, az))
}

/// Deploys tactical Smoke to screen retreating wounded Tanks, blind enemy flanks, or protect sieged buildings.
#[allow(clippy::too_many_arguments)]
fn try_call_smoke(obs: &BotObservation<'_>, mem: &TacticalMemory, home_x: f32, home_z: f32, has_t2: bool, my_active_tanks: usize, banking_major_tech: bool, distinct_allies: usize, team_slot: usize, avail_credits: f32, out_cmds: &mut Vec<PrioritizedCmd>) {
    let my_window = distinct_allies == 0 || (((obs.tick / 160) as usize) + team_slot).is_multiple_of(2) || obs.tick < mem.regroup_until_tick;
    let crit_bldg = obs.my_buildings.iter().any(|b| b.kind.is_production() && b.is_complete() && b.hp < b.max_hp * 0.58);
    let fac_busy = obs.my_buildings.iter().any(|b| b.kind == BuildingKind::Factory && b.is_complete() && b.queue_len >= 1);
    let min_smoke_cr = if crit_bldg || obs.tick < mem.regroup_until_tick || (my_active_tanks >= 4 && fac_busy) || my_active_tanks >= 6 { 500.0 } else { 780.0 };
    if !has_t2 || mem.pending_build.is_some() || obs.economy.smoke_cooldown_sec > 0.0
        || avail_credits < min_smoke_cr || (banking_major_tech && !crit_bldg && avail_credits < 2500.0)
        || (!my_window && !crit_bldg) || !mem.last_smoke_strike.is_none_or(|(_, _, t)| obs.tick.saturating_sub(t) > 100)
    { return; }

    let already_smoked = |x: f32, z: f32| obs.smoke_clouds.iter().any(|s| s.remaining_sec > 4.0 && dist_sq(s.x, s.z, x, z) < 9.5 * 9.5);
    let mut smoke_pt: Option<(f32, f32)> = None;
    let active_tanks: Vec<ObservedUnit> = obs.my_units.iter().copied().filter(|u| u.kind == UnitKind::Tank && !u.is_docked()).collect();

    let wounded: Vec<ObservedUnit> = active_tanks.iter().copied().filter(|t| (t.hp < t.max_hp * 0.50 || obs.tick < mem.regroup_until_tick) && obs.enemy_units.iter().any(|e| e.kind == UnitKind::Tank && dist_sq(e.x, e.z, t.x, t.z) < 53.5 * 53.5)).collect();
    let multi_shooters = wounded.first().is_some_and(|w| obs.enemy_units.iter().filter(|e| e.kind == UnitKind::Tank && dist_sq(e.x, e.z, w.x, w.z) < 54.0 * 54.0).count() >= 2);
    if wounded.len() >= 2 || (wounded.len() == 1 && (obs.tick < mem.regroup_until_tick || multi_shooters)) {
        let w_ids: Vec<u32> = wounded.iter().map(|t| t.id).collect();
        let (wx, wz) = unit_group_centroid(&wounded, &w_ids, home_x, home_z);
        if let Some(et) = obs.enemy_units.iter().filter(|e| e.kind == UnitKind::Tank).min_by(|a, b| dist_sq(wx, wz, a.x, a.z).total_cmp(&dist_sq(wx, wz, b.x, b.z))).filter(|et| dist_sq(et.x, et.z, wx, wz).sqrt().max(1.0) > 16.0) {
            let (sx, sz) = step_clamped(obs, wx, wz, et.x - wx, et.z - wz, 1.0, 10.5, 6.0);
            if obs.fow_at(sx, sz) != FowState::Unexplored && !already_smoked(sx, sz) { smoke_pt = Some((sx, sz)); }
        }
    }

    if smoke_pt.is_none() && active_tanks.len() >= 2 {
        let ((opp_x, opp_z), t_ids) = (opp_base(obs, home_x, home_z), active_tanks.iter().map(|t| t.id).collect::<Vec<_>>());
        let (tcx, tcz) = vanguard_tank_centroid(&active_tanks, &t_ids, opp_x, opp_z, home_x, home_z);
        let front_focus = obs.enemy_units.iter().filter(|e| e.kind == UnitKind::Tank && dist_sq(tcx, tcz, e.x, e.z) < 54.5 * 54.5)
            .min_by(|a, b| ((a.hp / a.max_hp.max(1.0)) * 38.0 + dist_sq(tcx, tcz, a.x, a.z).sqrt() * 0.42).total_cmp(&((b.hp / b.max_hp.max(1.0)) * 38.0 + dist_sq(tcx, tcz, b.x, b.z).sqrt() * 0.42)));
        let avoid_bldg = obs.enemy_buildings.iter().filter(|b| b.kind.is_production() && dist_sq(tcx, tcz, b.x, b.z) < 58.0 * 58.0).min_by(|a, b| dist_sq(tcx, tcz, a.x, a.z).total_cmp(&dist_sq(tcx, tcz, b.x, b.z)));
        let blocks_los = |sx: f32, sz: f32, tx: f32, tz: f32| dist_sq(tcx, tcz, sx, sz).sqrt() < dist_sq(tcx, tcz, tx, tz).sqrt() + 7.2 && point_to_segment_dist_sq(sx, sz, tcx, tcz, tx, tz) < 7.6 * 7.6;

        let mut best_blind: Option<(f32, f32, f32)> = None;
        for cand in &obs.enemy_units {
            if cand.kind.is_air() || obs.fow_at(cand.x, cand.z) == FowState::Unexplored || !(18.0 * 18.0..=60.0 * 60.0).contains(&dist_sq(cand.x, cand.z, tcx, tcz)) || already_smoked(cand.x, cand.z)
                || front_focus.is_some_and(|f| dist_sq(cand.x, cand.z, f.x, f.z) < 8.2 * 8.2) || avoid_bldg.is_some_and(|b| dist_sq(cand.x, cand.z, b.x, b.z) < 9.5 * 9.5)
                || active_tanks.iter().any(|t| dist_sq(t.x, t.z, cand.x, cand.z) < 12.0 * 12.0)
            { continue; }
            let blind_val: f32 = obs.enemy_units.iter().filter(|o| dist_sq(cand.x, cand.z, o.x, o.z) <= 7.2 * 7.2)
                .map(|o| match o.kind { UnitKind::Tank => 28.0, UnitKind::Infantry if o.is_fortified() || !o.is_moving() => 15.0, _ => 0.0 }).sum();
            if blind_val >= 28.0 && best_blind.is_none_or(|b| blind_val > b.0) {
                let (sx, sz) = step_clamped(obs, cand.x, cand.z, tcx - cand.x, tcz - cand.z, 1.0, 2.5, 6.0);
                if !front_focus.is_some_and(|f| blocks_los(sx, sz, f.x, f.z)) && !avoid_bldg.is_some_and(|b| blocks_los(sx, sz, b.x, b.z)) && obs.fow_at(sx, sz) != FowState::Unexplored && !already_smoked(sx, sz) {
                    best_blind = Some((blind_val, sx, sz));
                }
            }
        }
        if let Some((_, sx, sz)) = best_blind { smoke_pt = Some((sx, sz)); }
    }

    if smoke_pt.is_none() {
        if let Some(ub) = obs.my_buildings.iter().find(|b| b.kind.is_production() && b.is_complete() && b.hp < b.max_hp * 0.68) {
            if let Some(sh) = obs.enemy_units.iter().filter(|e| matches!(e.kind, UnitKind::Tank | UnitKind::Infantry) && (20.0 * 20.0..=55.0 * 55.0).contains(&dist_sq(e.x, e.z, ub.x, ub.z))).min_by(|a, b| dist_sq(ub.x, ub.z, a.x, a.z).total_cmp(&dist_sq(ub.x, ub.z, b.x, b.z))) {
                let (sx, sz) = step_clamped(obs, ub.x, ub.z, sh.x - ub.x, sh.z - ub.z, 1.0, 10.0, 6.0);
                if obs.fow_at(sx, sz) != FowState::Unexplored && !already_smoked(sx, sz) { smoke_pt = Some((sx, sz)); }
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
    let banking_major_tech = mem.saving_second_factory || (mem.enemy_has_active_air(obs.tick) && !obs.my_buildings.iter().chain(obs.ally_buildings.iter()).any(|b| b.kind == BuildingKind::Helipad));

    let just_fired_arty = try_call_artillery(obs, mem, home_x, home_z, has_t2, my_active_tanks, banking_major_tech, distinct_allies_sup, team_slot_sup, &mut avail_credits, out_cmds);
    try_call_smoke(obs, mem, home_x, home_z, has_t2, my_active_tanks, banking_major_tech, distinct_allies_sup, team_slot_sup, avail_credits, out_cmds);

    let just_retreated = obs.tick < mem.regroup_until_tick && obs.tick.saturating_sub(mem.wave_state_tick) <= 24;
    let ping_cd = if just_fired_arty.is_some() || just_retreated { 42 } else { 420 };
    if has_teammate(obs) && mem.last_ping_tick.is_none_or(|t| obs.tick.saturating_sub(t) >= ping_cd) {
        let base_att = obs.enemy_units.iter().find(|e| e.kind != UnitKind::Engineer && obs.my_buildings.iter().any(|b| b.kind.is_production() && dist_sq(e.x, e.z, b.x, b.z) < 34.0 * 34.0));
        let ping_choice = if just_retreated { Some((MapPingKind::Repair, home_x, home_z)) }
            else if let Some((ax, az)) = just_fired_arty { Some((MapPingKind::Attack, ax, az)) }
            else if let Some(att) = base_att { Some((MapPingKind::Defend, att.x, att.z)) }
            else if let Some((ax, az, t)) = mem.last_artillery_strike { (obs.tick.saturating_sub(t) <= 30).then_some((MapPingKind::Attack, ax, az)) }
            else if !mem.committed_attackers.is_empty() && obs.tick.saturating_sub(mem.wave_state_tick) <= 24 {
                obs.enemy_buildings.iter().find(|b| b.kind.is_production()).map(|b| (MapPingKind::Attack, b.x, b.z)).or_else(|| mem.remembered_enemy_buildings.first().map(|rb| (MapPingKind::Attack, rb.x, rb.z)))
            } else { None };
        if let Some((kind, px, pz)) = ping_choice { out_cmds.push(PrioritizedCmd::ping(obs.player_id, kind, px, pz)); }
    }
}
