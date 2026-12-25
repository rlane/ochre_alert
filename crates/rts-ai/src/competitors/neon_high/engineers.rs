//! Engineer micro: evasion, T2 build/pre-staging, batched repair, scrap, Derricks, and field medic.

use std::collections::{BTreeMap, BTreeSet};

use rts_sim::types::{BuildingKind, FowState, PlayerCommand, UnitKind};

use crate::apm::CommandPriority;
use crate::observe::{BotObservation, ObservedBuilding, ObservedUnit};
use super::build_site::{desired_next_building, find_build_site_with_fallback, TechFocus};
use super::genes::Params;
use super::helpers::{
    civ_rad, dist, dist_sq, enemy_in_threat_r, has_complete, hp_frac, in_r, in_r_le,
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
                if shielded { 42.0 } else { 54.5 }
            } else { 26.0 };
            enemy_in_threat_r(e, eng.x, eng.z, tr, 27.5, 22.0)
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
    if bkind != BuildingKind::Barracks && obs.economy.credits < (cost - if first_fac { 1150.0 } else { 240.0 }).max(0.0) {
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
    let can_afford_now = obs.economy.credits >= cost;
    let builder = engineers.iter().filter(|e| !assigned.contains(&e.id)).min_by(|a, b| {
        // When we can already pay for the first Factory, always take the closest Engineer immediately.
        let a_cap = !(first_fac && can_afford_now) && a.is_working() && !in_r_le(a.x, a.z, bx, bz, 20.0);
        let b_cap = !(first_fac && can_afford_now) && b.is_working() && !in_r_le(b.x, b.z, bx, bz, 20.0);
        (a_cap as u8).cmp(&(b_cap as u8)).then_with(|| dist_sq(a.x, a.z, bx, bz).total_cmp(&dist_sq(b.x, b.z, bx, bz)))
    })?;
    let d_site = dist(builder.x, builder.z, bx, bz);
    let income = obs.economy.passive_income_per_sec.max(10.0);
    let safe_disc = if d_site > 8.0 { (((d_site - 7.0) / 3.6) * income * 0.72).min(90.0) } else { 0.0 };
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
fn collect_repair_and_derrick_targets<'a>(obs: &'a BotObservation<'_>, mem: &TacticalMemory, engineers_len: usize, has_fac: bool, hx: f32, hz: f32, ox: f32, oz: f32) -> (Vec<&'a ObservedBuilding>, Option<&'a ObservedBuilding>, Vec<&'a ObservedBuilding>, BTreeMap<u32, usize>) {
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
            if mem.intel.own_under_attack || mem.intel.enemy_rush_advancing || !our_half { return false; }
        } else if !our_half && team_units(obs).filter(|a| a.kind != UnitKind::Engineer && !a.is_docked() && in_r(a.x, a.z, d.x, d.z, 42.0)).count() < 2 {
            return false;
        }
        let recent_danger = !our_half && obs.fow_at(d.x, d.z) != FowState::Visible
            && mem.recent_enemy_combat.values().any(|&(rx, rz, seen)| obs.tick.saturating_sub(seen) <= 360 && in_r(rx, rz, d.x, d.z, 52.0));
        !recent_danger
            && !obs.enemy_units.iter().any(|e| enemy_in_threat_r(e, d.x, d.z, 54.0, 28.0, 24.0))
            && !obs.enemy_buildings.iter().any(|b| b.kind.is_production() && in_r(b.x, b.z, d.x, d.z, 26.0))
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
    let mut my_safe = 0usize;
    let wing_flags: Vec<bool> = safe_derricks.iter().map(|d| {
        let wy = mem.is_2v2() && !mem.is_lead_2v2_slot(obs) && obs.ally_units.iter().any(|u| u.kind == UnitKind::Engineer && in_r(u.x, u.z, d.x, d.z, 42.0));
        if !(wy && total_safe >= 2) { my_safe += 1; }
        wy
    }).collect();
    for (idx, d) in safe_derricks.iter().enumerate() {
        let cap_th = if mem.is_2v2() { 1500.0 } else { 1300.0 };
        let wing_yields = wing_flags[idx];
        let rush_first_derrick = idx == 0 && !has_fac && mem.intel.owned_derricks == 0 && obs.economy.credits < cap_th;
        let slots = if wing_yields && total_safe >= 2 { 0 }
            else if rush_first_derrick { 2 }
            else if (wing_yields && !has_fac) || (!has_fac && obs.economy.credits >= cap_th && engineers_len <= 2) || (my_safe >= 2 && engineers_len <= 3) { 1 }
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
            if d_home > d_opp + 10.0 && ctrl < 3 { return None; }
            if !vis && ctrl < 2 && mem.recent_enemy_combat.values().any(|&(rx, rz, seen)| obs.tick.saturating_sub(seen) <= 280 && in_r(rx, rz, sx, sz, 50.0)) {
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
        out_cmds.push((CommandPriority::Housekeeping, PlayerCommand::EngineerAutoMode {
            player_id: obs.player_id, engineer_ids: auto_mode_ids, auto_repair: true, auto_reclaim: false,
            reclaim_center_x: hx, reclaim_center_z: hz, reclaim_radius: 16.0,
        }));
    }
    if !return_home_ids.is_empty() {
        let (sx, sz) = obs.find_nearest_fair_passable(UnitKind::Engineer, hx, hz, 8);
        push_move(out_cmds, CommandPriority::Housekeeping, obs.player_id, return_home_ids, sx, sz);
    }
}

/// Returns true if the Engineer is currently finishing a Derrick capture at or above `prog`.
#[inline]
fn near_finishing_derrick(obs: &BotObservation<'_>, eng: &ObservedUnit, prog: f32) -> bool {
    obs.oil_derricks.iter().any(|d| d.team != obs.team_id && d.is_capturing() && d.garrison_count == obs.team_id && d.build_progress >= prog && in_r(eng.x, eng.z, d.x, d.z, 8.5))
}

/// Compute ETA-based primary + assist builder recalls for the first Factory site.
fn compute_first_fac_recalls(obs: &BotObservation<'_>, engineers: &[ObservedUnit], assigned: &BTreeSet<u32>, site: Option<(f32, f32)>, income: f32, cap_bounty: f32) -> (BTreeSet<u32>, bool) {
    let mut recall = BTreeSet::new();
    let mut prestage_ready = false;
    if let Some((px, pz)) = site {
        let mut by_dist: Vec<&ObservedUnit> = engineers.iter().filter(|e| !assigned.contains(&e.id)).collect();
        by_dist.sort_by(|a, b| dist_sq(a.x, a.z, px, pz).total_cmp(&dist_sq(b.x, b.z, px, pz)));
        for (rank, eng) in by_dist.into_iter().take(2).enumerate() {
            let eta = (dist(eng.x, eng.z, px, pz) - 4.0).max(0.0) / 3.6;
            let (buf, min_cr, fin_prog) = if rank == 0 { (5.5, 1100.0, 0.86) } else { (3.0, 1450.0, 0.72) };
            if obs.economy.credits >= min_cr
                && obs.economy.credits + cap_bounty + income * (eta + buf) >= 2200.0
                && !near_finishing_derrick(obs, eng, fin_prog)
            {
                recall.insert(eng.id);
                if in_r_le(eng.x, eng.z, px, pz, 12.0) { prestage_ready = true; }
            }
        }
    }
    (recall, prestage_ready)
}

/// Try assigning an idle Engineer to field-repair a nearby damaged friendly Tank; returns true if handled.
fn try_field_repair_tank(obs: &BotObservation<'_>, eng: &ObservedUnit, since: u32, tank_repair_batches: &mut BTreeMap<u32, Vec<u32>>) -> bool {
    if let Some(wt) = min_score(
        team_units(obs).filter(|t| {
            t.kind == UnitKind::Tank && !t.is_docked() && t.hp < t.max_hp * 0.495
                && in_r_le(eng.x, eng.z, t.x, t.z, 36.0)
                && !obs.enemy_units.iter().any(|e| enemy_in_threat_r(e, t.x, t.z, 52.0, 27.0, 22.0))
        }),
        |t| hp_frac(t.hp, t.max_hp) * 20.0 + dist(eng.x, eng.z, t.x, t.z),
    ) {
        if (!eng.is_busy && since >= 16) || since >= 44 { tank_repair_batches.entry(wt.id).or_default().push(eng.id); }
        return true;
    }
    false
}

/// Try assigning an idle Engineer to capture a safe unowned Derrick without delaying the first Factory.
#[allow(clippy::too_many_arguments)]
fn try_assign_derrick(obs: &BotObservation<'_>, eng: &ObservedUnit, since: u32, safe_derricks: &[&ObservedBuilding], derrick_slots: &mut BTreeMap<u32, usize>, first_fac_site: Option<(f32, f32)>, fac_prestage_ready: bool, cap_bounty: f32, income: f32, repair_batches: &mut BTreeMap<u32, (CommandPriority, Vec<u32>)>) -> bool {
    let Some(d) = safe_derricks.iter().copied().find(|d| {
        if derrick_slots.get(&d.id).copied().unwrap_or(0) == 0 || !in_r_le(eng.x, eng.z, d.x, d.z, 210.0) { return false; }
        if let Some((px, pz)) = first_fac_site {
            if !fac_prestage_ready && obs.economy.credits >= 1250.0 {
                let trip = (dist(eng.x, eng.z, d.x, d.z) + dist(d.x, d.z, px, pz)) / 3.6 + 22.0;
                if obs.economy.credits + cap_bounty + income * trip >= 2200.0 { return false; }
            }
        }
        true
    }) else { return false; };
    if let Some(rem) = derrick_slots.get_mut(&d.id) { *rem = rem.saturating_sub(1); }
    if (!eng.is_busy && since >= 24) || since >= 165 {
        repair_batches.entry(d.id).or_insert_with(|| (CommandPriority::TacticalMicro, Vec::new())).1.push(eng.id);
    }
    true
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
    let unfinished_fac = obs.my_buildings.iter().find(|b| b.kind == BuildingKind::Factory && !b.is_complete());
    let first_fac_site = (!has_fac && unfinished_fac.is_none() && desired_bldg.is_some_and(|(bk, _)| bk == BuildingKind::Factory))
        .then_some(prestage_pos).flatten();
    let approaching_t2 = desired_bldg.is_some_and(|(bk, cost)| bk != BuildingKind::Barracks && obs.economy.credits >= (cost - 260.0).max(0.0));
    let (repair_targets, own_crit_bldg, safe_derricks, mut derrick_slots) =
        collect_repair_and_derrick_targets(obs, mem, engineers.len(), has_fac, hx, hz, ox, oz);

    let income = obs.economy.passive_income_per_sec.max(10.0);
    let cap_bounty = if obs.oil_derricks.iter().any(|d| d.team != obs.team_id && d.is_capturing() && d.garrison_count == obs.team_id && d.build_progress >= 0.65) { 250.0 } else { 0.0 };
    let (fac_recall_ids, fac_prestage_ready) = compute_first_fac_recalls(obs, &engineers, &assigned, first_fac_site, income, cap_bounty);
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
        if let Some(uf) = unfinished_fac {
            if !in_r_le(eng.x, eng.z, uf.x, uf.z, 7.5) && in_r_le(eng.x, eng.z, uf.x, uf.z, 95.0) && !near_finishing_derrick(obs, eng, 0.72) {
                if (!eng.is_busy && since >= 16) || since >= 44 {
                    repair_batches.entry(uf.id).or_insert_with(|| (CommandPriority::MacroProduction, Vec::new())).1.push(eng.id);
                }
                assigned.insert(eng.id);
                continue;
            }
        }
        if fac_recall_ids.contains(&eng.id) || (approaching_t2 && !near_finishing_derrick(obs, eng, 0.55)) {
            if let Some((px, pz)) = prestage_pos {
                if !in_r_le(eng.x, eng.z, px, pz, 6.5) {
                    if !eng.is_busy || (since >= 24 && !mem.moved_near_recently(eng.id, px, pz, 5.5)) { prestage_move_ids.push(eng.id); }
                    assigned.insert(eng.id);
                    continue;
                }
                assigned.insert(eng.id);
                continue;
            }
        }
        if eng.is_working() { assigned.insert(eng.id); continue; }

        if let Some(t) = repair_targets.iter().copied().find(|b| {
            let max_r = if b.owner == obs.player_id { if !b.is_complete() { 180.0 } else { 76.0 } } else { 54.0 };
            in_r_le(eng.x, eng.z, b.x, b.z, max_r)
        }) {
            if (!eng.is_busy && since >= 22) || since >= 140 {
                let prio = if t.owner == obs.player_id { CommandPriority::MacroProduction } else { CommandPriority::TacticalMicro };
                repair_batches.entry(t.id).or_insert_with(|| (prio, Vec::new())).1.push(eng.id);
            }
            assigned.insert(eng.id);
            continue;
        }
        if approaching_t2 {
            if let Some((px, pz)) = prestage_pos {
                if !in_r_le(eng.x, eng.z, px, pz, 6.0) {
                    if (!eng.is_busy && since >= 24) || (since >= 50 && !mem.moved_near_recently(eng.id, px, pz, 5.0)) { prestage_move_ids.push(eng.id); }
                    assigned.insert(eng.id);
                    continue;
                }
            }
        }

        if !approaching_t2 && has_fac && try_field_repair_tank(obs, eng, since, &mut tank_repair_batches) {
            assigned.insert(eng.id);
            continue;
        }
        let max_scrap_home = if approaching_t2 && eng_idx == 0 { 48.0 } else { (map_diag * 0.92).max(240.0) };
        if let Some((sid, sx, sz)) = find_safe_scrap_target(obs, mem, params, eng, &claimed_scrap, hx, hz, ox, oz, max_scrap_home) {
            claimed_scrap.insert(sid);
            // Avoid 20-tick scrap ping-pong: let a busy Engineer finish its current scrap sweep unless stale.
            let heading_to_scrap = eng.is_busy && mem.last_move_target.get(&eng.id).is_some_and(|&(lx, lz)| {
                mem.remembered_scrap.values().any(|&(rx, rz, _, _)| in_r_le(lx, lz, rx, rz, 18.0))
            });
            if (!eng.is_busy && since >= 10) || (!heading_to_scrap && !mem.moved_near_recently(eng.id, sx, sz, 10.0) && since >= 24) || since >= 120 {
                push_scrap(out_cmds, obs.player_id, eng.id, sid, sx, sz);
            }
            assigned.insert(eng.id);
            continue;
        }
        if (!approaching_t2 || eng_idx >= 1) && (!mem.intel.own_under_attack || (engineers.len() >= 3 && eng_idx >= 1))
            && try_assign_derrick(obs, eng, since, &safe_derricks, &mut derrick_slots, first_fac_site, fac_prestage_ready, cap_bounty, income, &mut repair_batches)
        {
            assigned.insert(eng.id);
            continue;
        }
        if !eng.auto_mode_enabled { auto_mode_ids.push(eng.id); assigned.insert(eng.id); continue; }
        if !eng.is_busy && since >= 60 {
            let (sx, sz) = if has_fac { mem.staging_point(obs, 12.0) } else { (hx, hz) };
            if !in_r_le(eng.x, eng.z, sx, sz, 16.0) { return_home_ids.push(eng.id); }
        }
    }

    flush_engineer_batches(obs, repair_batches, tank_repair_batches, prestage_move_ids, prestage_pos, auto_mode_ids, return_home_ids, hx, hz, out_cmds);
}
