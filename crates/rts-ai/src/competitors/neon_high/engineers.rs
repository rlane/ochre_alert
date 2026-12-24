//! Engineer micro: evasion, T2 build/pre-staging, batched repair, scrap, Derricks, and field medic.

use std::collections::{BTreeMap, BTreeSet};

use rts_sim::types::{BuildingKind, FowState, PlayerCommand, UnitKind};

use crate::apm::CommandPriority;
use crate::observe::{BotObservation, ObservedBuilding, ObservedUnit};
use super::build_site::{desired_next_building, find_build_site_with_fallback, TechFocus};
use super::genes::Params;
use super::geo::vanguard_tank_centroid;
use super::helpers::{
    civ_rad, clamp_pos, dist, dist_sq, enemy_in_threat_r, has_complete, hp_frac, in_r, in_r_le,
    min_score, push_build, push_move, push_repair_bldg, push_repair_unit, push_scrap, step_along,
    team_bldgs, team_units, CmdVec,
};
use super::state::TacticalMemory;

/// Retreat exposed Engineers home and kite home Engineers away from close threats.
fn micro_engineer_evasion(obs: &BotObservation<'_>, mem: &TacticalMemory, engineers: &[ObservedUnit], hx: f32, hz: f32, assigned: &mut BTreeSet<u32>, out_cmds: &mut CmdVec) {
    let (mut retreat_ids, mut evade_cmds): (Vec<u32>, Vec<(u32, f32, f32)>) = (Vec::new(), Vec::new());
    for eng in engineers {
        if assigned.contains(&eng.id) { continue; }
        let far = !in_r_le(eng.x, eng.z, hx, hz, 18.0);
        let hostiles: Vec<&ObservedUnit> = obs.enemy_units.iter().filter(|e| {
            let tr = if far {
                let d_et = dist(e.x, e.z, eng.x, eng.z);
                let shielded = e.kind == UnitKind::Tank && team_units(obs).any(|a| a.kind == UnitKind::Tank && !a.is_docked() && dist(a.x, a.z, e.x, e.z) + 5.0 < d_et);
                if shielded { 34.0 } else { 43.0 }
            } else { 26.0 };
            enemy_in_threat_r(e, eng.x, eng.z, tr, 25.5, 21.0)
        }).collect();
        if far && !hostiles.is_empty() {
            let retreating = eng.is_moving() && mem.moved_near_recently(eng.id, hx, hz, 10.0);
            let since = mem.ticks_since_order(obs.tick, eng.id);
            if (!retreating && since >= 14) || since >= 54 { retreat_ids.push(eng.id); }
            assigned.insert(eng.id);
        } else if !far && !hostiles.is_empty() {
            let any_dmg = obs.my_buildings.iter().any(|b| b.is_complete() && b.hp < b.max_hp * 0.85);
            let very_close = hostiles.iter().filter(|e| in_r(e.x, e.z, eng.x, eng.z, 15.5)).count();
            let near_unbuilt = obs.my_buildings.iter().any(|b| {
                !b.is_complete() && in_r(eng.x, eng.z, b.x, b.z, 10.0) && (very_close >= 1 || mem.bldg_under_fire_until.get(&b.id).is_some_and(|&u| obs.tick < u))
            });
            if eng.hp < eng.max_hp * 0.78 || near_unbuilt || (!any_dmg && hostiles.len() >= 3 && very_close >= 2) {
                if mem.ticks_since_order(obs.tick, eng.id) >= 18 {
                    let ex = hostiles.iter().map(|e| e.x).sum::<f32>() / hostiles.len() as f32;
                    let ez = hostiles.iter().map(|e| e.z).sum::<f32>() / hostiles.len() as f32;
                    let (sx, sz) = step_along(obs, ex, ez, eng.x - ex, eng.z - ez, 0.5, 21.0, 5.0);
                    let (px, pz) = obs.find_nearest_fair_passable(UnitKind::Engineer, sx, sz, 6);
                    evade_cmds.push((eng.id, px, pz));
                }
                assigned.insert(eng.id);
            }
        }
    }
    if !retreat_ids.is_empty() {
        let (rx, rz) = obs.find_nearest_fair_passable(UnitKind::Engineer, hx, hz, 8);
        push_move(out_cmds, CommandPriority::CriticalSurvival, obs.player_id, retreat_ids, rx, rz);
    }
    for (eid, px, pz) in evade_cmds { push_move(out_cmds, CommandPriority::CriticalSurvival, obs.player_id, vec![eid], px, pz); }
}

/// Place the next desired production building or return its pre-staging site.
#[allow(clippy::too_many_arguments)]
fn micro_engineer_build_or_prestage(obs: &BotObservation<'_>, mem: &mut TacticalMemory, engineers: &[ObservedUnit], desired_bldg: Option<(BuildingKind, f32)>, hx: f32, hz: f32, assigned: &mut BTreeSet<u32>, out_cmds: &mut CmdVec) -> Option<(f32, f32)> {
    if let Some(pb) = mem.pending_build { return Some((pb.x, pb.z)); }
    let (bkind, cost) = desired_bldg?;
    let first_fac = bkind == BuildingKind::Factory && !obs.my_buildings.iter().any(|b| b.kind == BuildingKind::Factory);
    if bkind != BuildingKind::Barracks && obs.economy.credits < (cost - if first_fac { 650.0 } else { 240.0 }).max(0.0) {
        return None;
    }
    let fb_pos = engineers.iter().find(|e| !assigned.contains(&e.id)).map(|e| (e.x, e.z));
    let site = match mem.prestaged_site {
        Some((sk, sx, sz)) if sk == bkind && crate::planner::is_valid_build_site_with_spacing(obs, bkind, sx, sz, 0.0) => Some((sx, sz)),
        _ => {
            let s = find_build_site_with_fallback(obs, mem, bkind, hx, hz, fb_pos, obs.player_id, mem.build_retry_count);
            if let Some((sx, sz)) = s { mem.prestaged_site = Some((bkind, sx, sz)); }
            s
        }
    };
    let (bx, bz) = site?;
    let builder = engineers.iter().filter(|e| !assigned.contains(&e.id)).min_by(|a, b| {
        (a.is_working() as u8).cmp(&(b.is_working() as u8)).then_with(|| dist_sq(a.x, a.z, bx, bz).total_cmp(&dist_sq(b.x, b.z, bx, bz)))
    })?;
    let safe_disc = (((dist(builder.x, builder.z, bx, bz) - 4.8).max(0.0) / 3.6) * 8.5).min(110.0);
    if obs.economy.credits + safe_disc >= cost {
        push_build(out_cmds, obs.player_id, builder.id, bkind, bx, bz);
        assigned.insert(builder.id);
        Some((bx, bz))
    } else if bkind != BuildingKind::Barracks {
        Some((bx, bz))
    } else {
        None
    }
}

/// Collect prioritized repairable buildings and safe unowned Oil Derricks with slot limits.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn collect_repair_and_derrick_targets<'a>(obs: &'a BotObservation<'_>, mem: &TacticalMemory, engineers_len: usize, has_fac: bool, approaching_t2: bool, hx: f32, hz: f32, ox: f32, oz: f32) -> (Vec<&'a ObservedBuilding>, Option<&'a ObservedBuilding>, Vec<&'a ObservedBuilding>, BTreeMap<u32, usize>) {
    let mut repair_targets: Vec<&ObservedBuilding> = team_bldgs(obs)
        .filter(|b| {
            let threatened = b.owner == obs.player_id && obs.enemy_units.iter().any(|e| e.kind != UnitKind::Engineer && in_r(e.x, e.z, b.x, b.z, 54.0));
            if b.is_complete() && b.hp >= b.max_hp * if threatened { 0.94 } else { 0.86 } { return false; }
            if b.is_complete() && b.hp > b.max_hp * 0.82 && obs.enemy_units.iter().filter(|e| e.kind != UnitKind::Engineer && in_r(e.x, e.z, b.x, b.z, 10.5)).count() >= 4 {
                return false;
            }
            if !b.is_complete() {
                let camped = obs.enemy_units.iter().any(|e| e.kind != UnitKind::Engineer && in_r(e.x, e.z, b.x, b.z, 17.5))
                    || obs.civilian_buildings.iter().any(|c| c.team != obs.team_id && mem.contested_civ_buildings.contains_key(&c.id) && in_r(c.x, c.z, b.x, b.z, civ_rad(c) + 18.0))
                    || mem.bldg_under_fire_until.get(&b.id).is_some_and(|&u| obs.tick < u);
                if camped { return false; }
            }
            true
        })
        .collect();
    repair_targets.sort_by(|a, b| {
        let sc = |x: &ObservedBuilding| {
            let hp_r = hp_frac(x.hp, x.max_hp);
            (if x.owner == obs.player_id { 0.0 } else { 28.0 })
                + if x.owner == obs.player_id && x.is_complete() && hp_r < 0.88 { -30.0 + hp_r * 20.0 } else if !x.is_complete() { -10.0 + x.build_progress * 8.0 } else { hp_r * 22.0 }
        };
        sc(a).total_cmp(&sc(b))
    });
    let own_crit_bldg = repair_targets.iter().copied().find(|b| {
        b.owner == obs.player_id && b.is_complete() && {
            let thr = obs.enemy_units.iter().any(|e| e.kind != UnitKind::Engineer && in_r(e.x, e.z, b.x, b.z, 54.0));
            b.hp < b.max_hp * if thr { 0.85 } else { 0.70 }
        }
    });

    let mut safe_derricks: Vec<&ObservedBuilding> = obs.oil_derricks.iter().filter(|d| {
        if d.team == obs.team_id { return false; }
        let our_half = dist(hx, hz, d.x, d.z) <= dist(ox, oz, d.x, d.z) + 12.0;
        if !has_fac {
            if approaching_t2 || mem.intel.own_under_attack || mem.intel.enemy_rush_advancing || !our_half { return false; }
        } else if !our_half && team_units(obs).filter(|a| a.kind != UnitKind::Engineer && !a.is_docked() && in_r(a.x, a.z, d.x, d.z, 42.0)).count() < 2 {
            return false;
        }
        !obs.enemy_units.iter().any(|e| enemy_in_threat_r(e, d.x, d.z, 34.0, 26.0, 22.0))
            && !obs.enemy_buildings.iter().any(|b| b.kind.is_production() && in_r(b.x, b.z, d.x, d.z, 22.0))
    }).collect();
    safe_derricks.sort_by(|a, b| {
        let wing_ally_on = |d: &ObservedBuilding| mem.is_2v2() && !mem.is_lead_2v2_slot(obs) && obs.ally_units.iter().any(|u| u.kind == UnitKind::Engineer && in_r(u.x, u.z, d.x, d.z, 28.0));
        let sc = |d: &ObservedBuilding| {
            let bonus = if d.is_capturing() && d.garrison_count == obs.team_id { if wing_ally_on(d) { 5.0 } else { -35.0 } } else if wing_ally_on(d) { 42.0 } else { 0.0 };
            dist(hx, hz, d.x, d.z) + bonus
        };
        sc(a).total_cmp(&sc(b))
    });
    let mut derrick_slots: BTreeMap<u32, usize> = BTreeMap::new();
    let total_safe = safe_derricks.len();
    for d in &safe_derricks {
        let cap_th = if mem.is_2v2() { 1500.0 } else { 1250.0 };
        let wing_yields = mem.is_2v2() && !mem.is_lead_2v2_slot(obs) && obs.ally_units.iter().any(|u| u.kind == UnitKind::Engineer && in_r(u.x, u.z, d.x, d.z, 42.0));
        let slots = if wing_yields && total_safe >= 2 { 0 }
            else if (wing_yields && !has_fac) || (!has_fac && obs.economy.credits >= cap_th && engineers_len <= 2) || (total_safe >= 2 && engineers_len <= 3) { 1 }
            else { 2 };
        derrick_slots.insert(d.id, slots);
    }
    (repair_targets, own_crit_bldg, safe_derricks, derrick_slots)
}

/// Find the best safe unclaimed scrap pile for an Engineer to reclaim.
#[allow(clippy::too_many_arguments)]
fn find_safe_scrap_target(obs: &BotObservation<'_>, mem: &TacticalMemory, params: &Params, eng: &ObservedUnit, claimed_scrap: &BTreeSet<u32>, hx: f32, hz: f32, ox: f32, oz: f32, max_scrap_home: f32) -> Option<(u32, f32, f32)> {
    min_score(
        mem.remembered_scrap.iter().filter_map(|(&sid, &(sx, sz, sval, _))| {
            if claimed_scrap.contains(&sid) { return None; }
            let (d_home_sq, d_eng_sq) = (dist_sq(hx, hz, sx, sz), dist_sq(eng.x, eng.z, sx, sz));
            if d_eng_sq > 240.0 * 240.0 || d_home_sq > max_scrap_home * max_scrap_home { return None; }
            let (d_home, d_opp) = (d_home_sq.sqrt(), dist(ox, oz, sx, sz));
            let vis = obs.fow_at(sx, sz) == FowState::Visible;
            if !vis && d_home > d_opp + 6.0 { return None; }
            let ctrl = team_units(obs).filter(|a| a.kind != UnitKind::Engineer && !a.is_docked() && in_r(a.x, a.z, sx, sz, 42.0)).count();
            if d_home > d_opp + 28.0 && ctrl < 2 { return None; }
            if !vis && ctrl < 2 && mem.recent_enemy_combat.values().any(|&(rx, rz, seen)| obs.tick.saturating_sub(seen) <= 340 && in_r(rx, rz, sx, sz, 44.0)) {
                return None;
            }
            let (danger_r, mid_x, mid_z) = (if ctrl >= 3 { 18.0 } else { 21.5 }, (eng.x + sx) * 0.5, (eng.z + sz) * 0.5);
            let danger = obs.enemy_units.iter().any(|e| {
                let (r, mr) = match e.kind {
                    UnitKind::Tank => {
                        let d_es = dist(e.x, e.z, sx, sz);
                        let sh = ctrl >= 1 && team_units(obs).any(|a| a.kind == UnitKind::Tank && !a.is_docked() && dist(a.x, a.z, e.x, e.z) + 4.0 < d_es);
                        if sh { (params.scrap_tank_clearance, 24.0) } else { (params.scrap_tank_clearance + 8.0, 30.0) }
                    }
                    UnitKind::Helicopter => (26.5, 19.0),
                    UnitKind::Infantry => (danger_r, 17.5),
                    UnitKind::Engineer => return false,
                };
                in_r(e.x, e.z, sx, sz, r) || in_r(e.x, e.z, mid_x, mid_z, mr)
            });
            let near_eb = obs.enemy_buildings.iter().any(|b| b.kind.is_production() && in_r(b.x, b.z, sx, sz, 18.5));
            (!danger && !near_eb).then_some((sid, sx, sz, sval, d_eng_sq))
        }),
        |a| a.4 / (a.3.max(50) as f32),
    ).map(|(sid, sx, sz, _, _)| (sid, sx, sz))
}

/// Stage an idle 3rd Engineer behind the Tank vanguard or near a wounded home Tank.
#[allow(clippy::too_many_arguments)]
fn stage_forward_engineer(obs: &BotObservation<'_>, mem: &TacticalMemory, eng: &ObservedUnit, since: u32, hx: f32, hz: f32, ox: f32, oz: f32, out_cmds: &mut CmdVec) -> bool {
    let atk_tanks: Vec<ObservedUnit> = obs.my_units.iter().copied().filter(|u| u.kind == UnitKind::Tank && !u.is_docked() && mem.is_attacker(u.id)).collect();
    let tn = atk_tanks.len();
    let vanguard = vanguard_tank_centroid(&atk_tanks, ox, oz);
    let wounded_st = obs.my_units.iter().find(|u| u.kind == UnitKind::Tank && !mem.is_attacker(u.id) && u.hp < u.max_hp * 0.55);
    let (raw_fx, raw_fz) = if let Some(wt) = wounded_st {
        (wt.x, wt.z)
    } else if let Some((tcx, tcz)) = vanguard.filter(|_| tn >= 3) {
        step_along(obs, tcx, tcz, hx - tcx, hz - tcz, 1.0, 38.0, 8.0)
    } else {
        clamp_pos(obs, hx * 0.72 + obs.map_width as f32 * 0.5 * 0.28, hz * 0.72 + obs.map_height as f32 * 0.5 * 0.28, 8.0)
    };
    if dist(hx, hz, raw_fx, raw_fz) + 6.0 <= dist(ox, oz, raw_fx, raw_fz) || tn >= 3 || wounded_st.is_some() {
        let (sx, sz) = obs.find_nearest_fair_passable(UnitKind::Engineer, raw_fx, raw_fz, 6);
        let safe = !obs.enemy_units.iter().any(|e| e.kind != UnitKind::Engineer && in_r(e.x, e.z, sx, sz, if e.kind == UnitKind::Tank { 44.0 } else { 24.0 }));
        if safe && !in_r_le(eng.x, eng.z, sx, sz, 12.0) && ((!eng.is_busy && since >= 28) || (since >= 75 && !mem.moved_near_recently(eng.id, sx, sz, 10.0))) {
            push_move(out_cmds, CommandPriority::Housekeeping, obs.player_id, vec![eng.id], sx, sz);
        }
        return true;
    }
    false
}

/// Flush batched Engineer repair, pre-staging, auto-mode, and return-home commands.
#[allow(clippy::too_many_arguments)]
fn flush_engineer_batches(obs: &BotObservation<'_>, repair_batches: BTreeMap<u32, (CommandPriority, Vec<u32>)>, tank_repair_batches: BTreeMap<u32, Vec<u32>>, prestage_move_ids: Vec<u32>, prestage_pos: Option<(f32, f32)>, auto_mode_ids: Vec<u32>, return_home_ids: Vec<u32>, hx: f32, hz: f32, out_cmds: &mut CmdVec) {
    for (bid, (prio, eids)) in repair_batches { push_repair_bldg(out_cmds, prio, obs.player_id, eids, bid); }
    for (tid, eids) in tank_repair_batches { push_repair_unit(out_cmds, obs.player_id, eids, tid); }
    if !prestage_move_ids.is_empty() {
        if let Some((px, pz)) = prestage_pos {
            let (sx, sz) = obs.find_nearest_fair_passable(UnitKind::Engineer, px, pz, 6);
            push_move(out_cmds, CommandPriority::TacticalMicro, obs.player_id, prestage_move_ids, sx, sz);
        }
    }
    if !auto_mode_ids.is_empty() {
        let (rx, rz) = clamp_pos(obs, hx * 0.85 + obs.map_width as f32 * 0.5 * 0.15, hz * 0.85 + obs.map_height as f32 * 0.5 * 0.15, 8.0);
        out_cmds.push((CommandPriority::Housekeeping, PlayerCommand::EngineerAutoMode {
            player_id: obs.player_id, engineer_ids: auto_mode_ids, auto_repair: true, auto_reclaim: true,
            reclaim_center_x: rx, reclaim_center_z: rz, reclaim_radius: 58.0,
        }));
    }
    if !return_home_ids.is_empty() {
        let (sx, sz) = obs.find_nearest_fair_passable(UnitKind::Engineer, hx, hz, 8);
        push_move(out_cmds, CommandPriority::Housekeeping, obs.player_id, return_home_ids, sx, sz);
    }
}

pub fn micro_engineers(obs: &BotObservation<'_>, mem: &mut TacticalMemory, params: &Params, focus: TechFocus, allow_full_tech: bool, out_cmds: &mut CmdVec) {
    let engineers: Vec<ObservedUnit> = obs.my_units.iter().copied().filter(|u| u.kind == UnitKind::Engineer).collect();
    if engineers.is_empty() { return; }

    let ((hx, hz), (ox, oz)) = (mem.home(obs), mem.mirrored_enemy_corner(obs));
    let (mut assigned, mut claimed_scrap) = (BTreeSet::new(), BTreeSet::new());
    let mut repair_batches: BTreeMap<u32, (CommandPriority, Vec<u32>)> = BTreeMap::new();
    let mut tank_repair_batches: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
    let (mut auto_mode_ids, mut prestage_move_ids, mut return_home_ids) = (Vec::new(), Vec::new(), Vec::new());
    if let Some(pb) = mem.pending_build { assigned.insert(pb.engineer_id); }

    micro_engineer_evasion(obs, mem, &engineers, hx, hz, &mut assigned, out_cmds);
    let desired_bldg = desired_next_building(obs, mem, focus, allow_full_tech);
    let prestage_pos = micro_engineer_build_or_prestage(obs, mem, &engineers, desired_bldg, hx, hz, &mut assigned, out_cmds);

    let has_fac = has_complete(obs, BuildingKind::Factory);
    let approaching_t2 = desired_bldg.is_some_and(|(bk, cost)| bk != BuildingKind::Barracks && obs.economy.credits >= (cost - 280.0).max(0.0));
    let early_fac_recall = !has_fac && desired_bldg.is_some_and(|(bk, cost)| bk == BuildingKind::Factory && obs.economy.credits >= (cost - 650.0).max(0.0));
    let (repair_targets, own_crit_bldg, safe_derricks, mut derrick_slots) =
        collect_repair_and_derrick_targets(obs, mem, engineers.len(), has_fac, approaching_t2, hx, hz, ox, oz);

    let near_finishing_derrick = |eng: &ObservedUnit, prog: f32| {
        obs.oil_derricks.iter().any(|d| d.team != obs.team_id && d.is_capturing() && d.garrison_count == obs.team_id && d.build_progress >= prog && in_r(eng.x, eng.z, d.x, d.z, 8.5))
    };
    let map_diag = ((obs.map_width * obs.map_width + obs.map_height * obs.map_height) as f32).sqrt();

    for (eng_idx, eng) in engineers.iter().enumerate() {
        if assigned.contains(&eng.id) { continue; }
        let since = mem.ticks_since_order(obs.tick, eng.id);

        if let Some(cb) = own_crit_bldg {
            if !in_r_le(eng.x, eng.z, cb.x, cb.z, 6.5) && (!eng.is_working() || !in_r_le(eng.x, eng.z, cb.x, cb.z, 8.0)) {
                if (!eng.is_busy && since >= 16) || since >= 40 {
                    repair_batches.entry(cb.id).or_insert_with(|| (CommandPriority::MacroProduction, Vec::new())).1.push(eng.id);
                }
                assigned.insert(eng.id);
                continue;
            }
        }
        for (cond, prog) in [(early_fac_recall && eng_idx == 0, 0.45_f32), (approaching_t2, 0.30)] {
            if cond {
                if let Some((px, pz)) = prestage_pos {
                    if !near_finishing_derrick(eng, prog) && !in_r_le(eng.x, eng.z, px, pz, 6.5) {
                        if !eng.is_busy || (since >= 30 && !mem.moved_near_recently(eng.id, px, pz, 5.5)) { prestage_move_ids.push(eng.id); }
                        assigned.insert(eng.id);
                        break;
                    }
                }
            }
        }
        if assigned.contains(&eng.id) || eng.is_working() { assigned.insert(eng.id); continue; }

        if let Some(t) = repair_targets.iter().copied().find(|b| in_r_le(eng.x, eng.z, b.x, b.z, if b.owner == obs.player_id { 76.0 } else { 54.0 })) {
            if (!eng.is_busy && since >= 22) || since >= 140 {
                let prio = if t.owner == obs.player_id { CommandPriority::MacroProduction } else { CommandPriority::TacticalMicro };
                repair_batches.entry(t.id).or_insert_with(|| (prio, Vec::new())).1.push(eng.id);
            }
            assigned.insert(eng.id);
            continue;
        }
        if let Some((px, pz)) = prestage_pos {
            if !in_r_le(eng.x, eng.z, px, pz, 6.0) {
                if (!eng.is_busy && since >= 24) || (since >= 50 && !mem.moved_near_recently(eng.id, px, pz, 5.0)) { prestage_move_ids.push(eng.id); }
                assigned.insert(eng.id);
                continue;
            }
        }

        let max_scrap_home = if approaching_t2 && eng_idx == 0 { 48.0 } else { (map_diag * 0.96).max(260.0) };
        if let Some((sid, sx, sz)) = find_safe_scrap_target(obs, mem, params, eng, &claimed_scrap, hx, hz, ox, oz, max_scrap_home) {
            claimed_scrap.insert(sid);
            if (!eng.is_busy && since >= 10) || (!mem.moved_near_recently(eng.id, sx, sz, 8.0) && since >= 20) || since >= 140 {
                push_scrap(out_cmds, obs.player_id, eng.id, sid, sx, sz);
            }
            assigned.insert(eng.id);
            continue;
        }
        if (!approaching_t2 || eng_idx >= 1) && (!mem.intel.own_under_attack || (engineers.len() >= 3 && eng_idx >= 1)) {
            if let Some(d) = safe_derricks.iter().copied().find(|d| derrick_slots.get(&d.id).copied().unwrap_or(0) > 0 && in_r_le(eng.x, eng.z, d.x, d.z, 210.0)) {
                if let Some(rem) = derrick_slots.get_mut(&d.id) { *rem = rem.saturating_sub(1); }
                if (!eng.is_busy && since >= 24) || since >= 165 {
                    repair_batches.entry(d.id).or_insert_with(|| (CommandPriority::TacticalMicro, Vec::new())).1.push(eng.id);
                }
                assigned.insert(eng.id);
                continue;
            }
        }
        if !eng.auto_mode_enabled { auto_mode_ids.push(eng.id); assigned.insert(eng.id); continue; }
        if !approaching_t2 && (engineers.len() >= 2 || has_fac) {
            let max_r = if eng_idx + 1 == engineers.len() && engineers.len() >= 3 { 42.0 } else { 24.0 };
            if let Some(wt) = min_score(
                team_units(obs).filter(|t| {
                    t.kind == UnitKind::Tank && !t.is_docked() && t.hp < t.max_hp * 0.495 && !mem.docking_units.contains(&t.id)
                        && in_r_le(eng.x, eng.z, t.x, t.z, max_r)
                        && !obs.enemy_units.iter().any(|e| enemy_in_threat_r(e, t.x, t.z, 38.0, 25.0, 20.5))
                }),
                |t| hp_frac(t.hp, t.max_hp) * 20.0 + dist(eng.x, eng.z, t.x, t.z),
            ) {
                if (!eng.is_busy && since >= 18) || since >= 48 { tank_repair_batches.entry(wt.id).or_default().push(eng.id); }
                assigned.insert(eng.id);
                continue;
            }
        }
        if has_fac && !approaching_t2 && !mem.intel.own_under_attack && engineers.len() >= 3 && eng_idx + 1 == engineers.len()
            && stage_forward_engineer(obs, mem, eng, since, hx, hz, ox, oz, out_cmds)
        {
            assigned.insert(eng.id);
            continue;
        }
        if !eng.is_busy && since >= 80 && !in_r_le(eng.x, eng.z, hx, hz, 22.0) { return_home_ids.push(eng.id); }
    }

    flush_engineer_batches(obs, repair_batches, tank_repair_batches, prestage_move_ids, prestage_pos, auto_mode_ids, return_home_ids, hx, hz, out_cmds);
}
