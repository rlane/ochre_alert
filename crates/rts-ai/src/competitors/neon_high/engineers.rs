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

/// Tactically kite exposed Engineers back behind friendly Tanks instead of fleeing all the way home.
fn micro_engineer_evasion(obs: &BotObservation<'_>, mem: &TacticalMemory, engineers: &[ObservedUnit], hx: f32, hz: f32, assigned: &mut BTreeSet<u32>, out_cmds: &mut CmdVec) {
    let mut evade_cmds: Vec<(u32, f32, f32)> = Vec::new();
    for eng in engineers {
        if assigned.contains(&eng.id) { continue; }
        let far = !in_r_le(eng.x, eng.z, hx, hz, 18.0);
        let hostiles: Vec<&ObservedUnit> = obs.enemy_units.iter().filter(|e| {
            let shield_cnt = if e.kind != UnitKind::Engineer {
                team_units(obs).filter(|a| {
                    a.kind == UnitKind::Tank && !a.is_docked() && dist(a.x, a.z, e.x, e.z) + 5.0 < dist(eng.x, eng.z, e.x, e.z)
                }).count()
            } else { 0 };
            let (tr, ir) = if far {
                if shield_cnt >= 2 { (28.0, 14.5) } else if shield_cnt == 1 { (34.0, 15.5) } else { (48.0, 19.0) }
            } else {
                (26.0, 20.0)
            };
            enemy_in_threat_r(e, eng.x, eng.z, tr, 25.0, ir)
        }).collect();
        if far && !hostiles.is_empty() {
            let since = mem.ticks_since_order(obs.tick, eng.id);
            let ex = hostiles.iter().map(|e| e.x).sum::<f32>() / hostiles.len() as f32;
            let ez = hostiles.iter().map(|e| e.z).sum::<f32>() / hostiles.len() as f32;
            // Step 24t away from the threat biased toward home so we stay close for instant post-battle scrap!
            let (mut dx, mut dz) = (eng.x - ex, eng.z - ez);
            let d = (dx * dx + dz * dz).sqrt().max(0.5);
            let (hdx, hdz) = (hx - eng.x, hz - eng.z);
            let hd = (hdx * hdx + hdz * hdz).sqrt().max(0.5);
            dx = dx / d * 0.65 + hdx / hd * 0.35;
            dz = dz / d * 0.65 + hdz / hd * 0.35;
            let (sx, sz) = step_along(obs, eng.x, eng.z, dx, dz, 0.5, 24.0, 6.0);
            let (px, pz) = obs.find_nearest_fair_passable(UnitKind::Engineer, sx, sz, 6);
            let retreating = eng.is_moving() && mem.moved_near_recently(eng.id, px, pz, 10.0);
            if (!retreating && since >= 14) || since >= 48 { evade_cmds.push((eng.id, px, pz)); }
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
    let safe_disc = if d_site > 7.0 { (((d_site - 6.0) / 3.6) * income * 0.78).min(140.0) } else { 0.0 };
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
        let d_home = dist(hx, hz, d.x, d.z);
        let d_opp = dist(ox, oz, d.x, d.z);
        let our_half = d_home <= d_opp + 12.0;
        let raid_secured = mem.raid_derrick_id == Some(d.id)
            && obs.my_units.iter().any(|u| mem.raid_tank_ids.contains(&u.id) && in_r(u.x, u.z, d.x, d.z, 36.0));
        let quiet_flank_raid = has_fac && !mem.intel.own_under_attack && engineers_len >= 2 && d_home <= d_opp + 44.0
            && !mem.recent_enemy_combat.values().any(|&(rx, rz, seen)| obs.tick.saturating_sub(seen) <= 240 && in_r(rx, rz, d.x, d.z, 46.0));
        if !has_fac {
            if mem.intel.enemy_total_near_base >= 3 * mem.team_size().max(1) || mem.intel.enemy_rush_advancing || !our_half { return false; }
        } else if !our_half && !raid_secured && !quiet_flank_raid && team_units(obs).filter(|a| a.kind != UnitKind::Engineer && !a.is_docked() && in_r(a.x, a.z, d.x, d.z, 42.0)).count() < 2 {
            return false;
        }
        let recent_danger = !our_half && !raid_secured && obs.fow_at(d.x, d.z) != FowState::Visible
            && mem.recent_enemy_combat.values().any(|&(rx, rz, seen)| obs.tick.saturating_sub(seen) <= 300 && in_r(rx, rz, d.x, d.z, 48.0));
        let tank_threat_r = if raid_secured { 28.0 } else { 48.0 };
        !recent_danger
            && !obs.enemy_units.iter().any(|e| enemy_in_threat_r(e, d.x, d.z, tank_threat_r, 26.0, 22.0))
            && !obs.enemy_buildings.iter().any(|b| b.kind.is_production() && in_r(b.x, b.z, d.x, d.z, 28.0))
    }).collect();
    safe_derricks.sort_by(|a, b| {
        let own_working = |d: &ObservedBuilding| obs.my_units.iter().any(|u| u.kind == UnitKind::Engineer && u.is_working() && in_r(u.x, u.z, d.x, d.z, 8.5));
        let yield_ally = |d: &ObservedBuilding| mem.is_2v2() && obs.ally_units.iter().any(|u| {
            u.kind == UnitKind::Engineer && ((u.is_working() && in_r(u.x, u.z, d.x, d.z, 8.5))
                || (!mem.is_lead_2v2_slot(obs) && in_r(u.x, u.z, d.x, d.z, 26.0)))
        });
        let sc = |d: &ObservedBuilding| {
            let bonus = if d.is_capturing() && d.garrison_count == obs.team_id && !own_working(d) {
                if yield_ally(d) { 12.0 } else { -35.0 }
            } else if mem.raid_derrick_id == Some(d.id) {
                -25.0
            } else if yield_ally(d) {
                48.0
            } else {
                0.0
            };
            dist(hx, hz, d.x, d.z) + bonus
        };
        sc(a).total_cmp(&sc(b))
    });
    let mut derrick_slots: BTreeMap<u32, usize> = BTreeMap::new();
    let total_safe = safe_derricks.len();
    let unstaffed_exists = safe_derricks.iter().any(|d| !obs.ally_units.iter().any(|u| u.kind == UnitKind::Engineer && in_r(u.x, u.z, d.x, d.z, 26.0)));
    for d in &safe_derricks {
        let yield_ally = mem.is_2v2() && obs.ally_units.iter().any(|u| {
            u.kind == UnitKind::Engineer && ((u.is_working() && in_r(u.x, u.z, d.x, d.z, 8.5))
                || (!mem.is_lead_2v2_slot(obs) && in_r(u.x, u.z, d.x, d.z, 26.0)))
        });
        let own_working_cnt = obs.my_units.iter().filter(|u| u.kind == UnitKind::Engineer && u.is_working() && in_r(u.x, u.z, d.x, d.z, 8.5)).count();
        // Split 1 Engineer per Derrick when >=2 exist; if only 1 Derrick is revealed pre-Factory in 1v1, send 2 Engineers (20s fast cap) and peel 1 off once a 2nd appears.
        let base_slots: usize = if yield_ally && total_safe >= 2 && unstaffed_exists { 0 }
            else if total_safe == 1 && !has_fac && !mem.is_2v2() && engineers_len >= 2 { 2 }
            else if total_safe == 1 && !has_fac && mem.is_2v2() { 1 }
            else if total_safe >= 2 || !has_fac || yield_ally || engineers_len <= 3 { 1 }
            else { 2 };
        derrick_slots.insert(d.id, base_slots.saturating_sub(own_working_cnt));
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
            if !vis && d_home > d_opp + 28.0 { return None; }
            let ctrl = team_units(obs).filter(|a| a.kind != UnitKind::Engineer && !a.is_docked() && in_r(a.x, a.z, sx, sz, 48.0)).count();
            if d_home > d_opp + 22.0 && ctrl < 1 { return None; }
            if !vis && ctrl < 1 && mem.recent_enemy_combat.values().any(|&(rx, rz, seen)| obs.tick.saturating_sub(seen) <= 130 && in_r(rx, rz, sx, sz, 38.0)) {
                return None;
            }
            let danger_r = if ctrl >= 2 { 17.5 } else { 21.0 };
            let pts = [(0.25_f32, 0.75_f32), (0.50, 0.50), (0.75, 0.25)];
            let path_hot = !vis && ctrl == 0 && pts.iter().any(|&(a, b)| {
                let (px, pz) = (eng.x * a + sx * b, eng.z * a + sz * b);
                mem.recent_enemy_combat.values().any(|&(rx, rz, seen)| {
                    obs.tick.saturating_sub(seen) <= 90 && in_r(rx, rz, px, pz, 24.0)
                        && !team_units(obs).any(|u| u.kind == UnitKind::Tank && !u.is_docked() && in_r(u.x, u.z, rx, rz, 34.0))
                })
            });
            if path_hot { return None; }
            let danger = obs.enemy_units.iter().any(|e| {
                let (r, mr) = match e.kind {
                    UnitKind::Tank => {
                        let d_es = dist(e.x, e.z, sx, sz);
                        let sh_cnt = if ctrl >= 1 {
                            team_units(obs).filter(|a| a.kind == UnitKind::Tank && !a.is_docked() && dist(a.x, a.z, e.x, e.z) + 5.0 < d_es).count()
                        } else { 0 };
                        if sh_cnt >= 2 { ((params.scrap_tank_clearance - 7.0).max(25.0), 21.0) }
                        else if sh_cnt == 1 { (params.scrap_tank_clearance.max(31.0), 23.0) }
                        else { ((params.scrap_tank_clearance + 10.0).max(44.0), 29.0) }
                    }
                    UnitKind::Helicopter => (26.0, 20.0),
                    UnitKind::Infantry => (danger_r, 17.5),
                    UnitKind::Engineer => return false,
                };
                in_r(e.x, e.z, sx, sz, r) || pts.iter().any(|&(a, b)| in_r(e.x, e.z, eng.x * a + sx * b, eng.z * a + sz * b, mr))
            });
            let near_eb = obs.enemy_buildings.iter().any(|b| b.kind.is_production() && in_r(b.x, b.z, sx, sz, 18.5));
            (!danger && !near_eb).then_some((sid, sx, sz, sval, d_eng_sq))
        }),
        |a| a.4 / (a.3.max(50) as f32),
    ).map(|(sid, sx, sz, _, _)| (sid, sx, sz))
}

/// Flush batched Engineer repair, pre-staging, auto-mode, and forward/home rally commands.
#[allow(clippy::too_many_arguments)]
fn flush_engineer_batches(obs: &BotObservation<'_>, repair_batches: BTreeMap<u32, (CommandPriority, Vec<u32>)>, tank_repair_batches: BTreeMap<u32, Vec<u32>>, prestage_move_ids: Vec<u32>, prestage_pos: Option<(f32, f32)>, auto_mode_ids: Vec<u32>, return_home_ids: Vec<u32>, fwd_rally_ids: Vec<u32>, fwd_rally_pos: (f32, f32), hx: f32, hz: f32, out_cmds: &mut CmdVec) {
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
    if !fwd_rally_ids.is_empty() {
        let (sx, sz) = obs.find_nearest_fair_passable(UnitKind::Engineer, fwd_rally_pos.0, fwd_rally_pos.1, 8);
        push_move(out_cmds, CommandPriority::Housekeeping, obs.player_id, fwd_rally_ids, sx, sz);
    }
}

/// Returns true if the Engineer is currently finishing a Derrick capture at or above `prog`.
#[inline]
fn near_finishing_derrick(obs: &BotObservation<'_>, eng: &ObservedUnit, prog: f32) -> bool {
    obs.oil_derricks.iter().any(|d| d.team != obs.team_id && d.is_capturing() && d.garrison_count == obs.team_id && d.build_progress >= prog && in_r(eng.x, eng.z, d.x, d.z, 8.5))
}

/// Compute ETA-based primary + assist builder recalls for the first Factory site.
fn compute_first_fac_recalls(obs: &BotObservation<'_>, mem: &TacticalMemory, engineers: &[ObservedUnit], assigned: &BTreeSet<u32>, site: Option<(f32, f32)>, income: f32, cap_bounty: f32) -> (BTreeSet<u32>, bool) {
    let mut recall = BTreeSet::new();
    let mut prestage_ready = false;
    if let Some((px, pz)) = site {
        let mut by_dist: Vec<&ObservedUnit> = engineers.iter().filter(|e| !assigned.contains(&e.id)).collect();
        by_dist.sort_by(|a, b| dist_sq(a.x, a.z, px, pz).total_cmp(&dist_sq(b.x, b.z, px, pz)));
        let r0_cr = if mem.intel.owned_derricks >= 2 { if mem.is_2v2() { 1320.0 } else { 1400.0 } } else if mem.is_2v2() { 1640.0 } else { 1820.0 };
        let r1_cr = if mem.intel.owned_derricks >= 2 { if mem.is_2v2() { 1720.0 } else { 1850.0 } } else { 1980.0 };
        for (rank, eng) in by_dist.into_iter().take(2).enumerate() {
            let eta = (dist(eng.x, eng.z, px, pz) - 4.0).max(0.0) / 3.6;
            let fin_base: f32 = if mem.intel.owned_derricks < 2 { 0.35 } else { 0.55 };
            let (buf, min_cr, fin_prog) = if rank == 0 { (4.5, r0_cr, fin_base) } else { (3.0, r1_cr, fin_base.min(0.45)) };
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
                && in_r_le(eng.x, eng.z, t.x, t.z, 42.0)
                && !obs.enemy_units.iter().any(|e| enemy_in_threat_r(e, t.x, t.z, 52.0, 27.0, 22.0))
        }),
        |t| hp_frac(t.hp, t.max_hp) * 20.0 + dist(eng.x, eng.z, t.x, t.z),
    ) {
        if (!eng.is_busy && since >= 20) || since >= 55 { tank_repair_batches.entry(wt.id).or_default().push(eng.id); }
        return true;
    }
    false
}

/// Try assigning an idle Engineer to capture a safe unowned Derrick without delaying the first Factory.
#[allow(clippy::too_many_arguments)]
fn try_assign_derrick(obs: &BotObservation<'_>, mem: &TacticalMemory, eng: &ObservedUnit, since: u32, safe_derricks: &[&ObservedBuilding], derrick_slots: &mut BTreeMap<u32, usize>, first_fac_site: Option<(f32, f32)>, fac_prestage_ready: bool, cap_bounty: f32, income: f32, repair_batches: &mut BTreeMap<u32, (CommandPriority, Vec<u32>)>) -> bool {
    let valid_d = |d: &&ObservedBuilding| {
        if derrick_slots.get(&d.id).copied().unwrap_or(0) == 0 || !in_r_le(eng.x, eng.z, d.x, d.z, 215.0) { return false; }
        if let Some((px, pz)) = first_fac_site {
            let block_cr = if mem.intel.owned_derricks >= 2 { if mem.is_2v2() { 1350.0 } else { 1750.0 } } else if mem.is_2v2() { 1850.0 } else { 2050.0 };
            if !fac_prestage_ready && obs.economy.credits >= block_cr {
                let trip = (dist(eng.x, eng.z, d.x, d.z) + dist(d.x, d.z, px, pz)) / 3.6 + 20.0;
                if obs.economy.credits + cap_bounty + income * trip >= 2200.0 { return false; }
            }
        }
        true
    };
    // Preserve sticky Derrick target if this Engineer is already walking to a valid slotted Derrick.
    let sticky_id = mem.last_repair_target.get(&eng.id).copied();
    let d = sticky_id
        .and_then(|sid| safe_derricks.iter().copied().find(|d| d.id == sid && valid_d(d)))
        .or_else(|| min_score(safe_derricks.iter().copied().filter(valid_d), |d| {
            let raid_b = if mem.raid_derrick_id == Some(d.id) { -60.0 } else { 0.0 };
            dist(eng.x, eng.z, d.x, d.z) + raid_b
        }));
    let Some(d) = d else { return false; };
    if let Some(rem) = derrick_slots.get_mut(&d.id) { *rem = rem.saturating_sub(1); }
    let already_targeting = sticky_id == Some(d.id);
    if (!eng.is_busy && since >= 16) || (!already_targeting && since >= 18) || since >= 165 {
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
    let has_fac = has_complete(obs, BuildingKind::Factory);
    let (mut auto_mode_ids, mut prestage_move_ids, mut return_home_ids, mut fwd_rally_ids) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    // Keep field-medic/scrap Engineers 24t behind our active Tank vanguard (attacking OR staging) for instant post-battle scrap!
    let stg_pt = mem.staging_point(obs, params, 12.0);
    let field_tanks: Vec<ObservedUnit> = obs.my_units.iter().copied().filter(|u| u.kind == UnitKind::Tank && !u.is_docked()).collect();
    let anchor_pt = super::geo::vanguard_tank_centroid(&field_tanks, ox, oz)
        .filter(|&(vx, vz)| field_tanks.len() >= 5 && !in_r(hx, hz, vx, vz, 30.0))
        .unwrap_or(stg_pt);
    let fwd_rally_pos = if has_fac && !in_r(hx, hz, anchor_pt.0, anchor_pt.1, 28.0) {
        let (rx, rz) = step_along(obs, anchor_pt.0, anchor_pt.1, hx - anchor_pt.0, hz - anchor_pt.1, 1.0, 30.0, 8.0);
        let max_frac = if !mem.committed_attackers.is_empty() && field_tanks.len() >= 6 { 0.68 } else { 0.52 };
        let (mx, mz) = (hx + (ox - hx) * max_frac, hz + (oz - hz) * max_frac);
        if dist_sq(hx, hz, rx, rz) <= dist_sq(hx, hz, mx, mz) { (rx, rz) } else { (mx, mz) }
    } else {
        (hx, hz)
    };
    if let Some(pb) = mem.pending_build { assigned.insert(pb.engineer_id); }

    micro_engineer_evasion(obs, mem, &engineers, hx, hz, &mut assigned, out_cmds);
    let desired_bldg = desired_next_building(obs, mem, focus, allow_full_tech);
    let prestage_pos = micro_engineer_build_or_prestage(obs, mem, &engineers, desired_bldg, hx, hz, &mut assigned, out_cmds);

    let unfinished_fac = obs.my_buildings.iter().find(|b| b.kind == BuildingKind::Factory && !b.is_complete());
    let first_fac_site = (!has_fac && unfinished_fac.is_none() && desired_bldg.is_some_and(|(bk, _)| bk == BuildingKind::Factory))
        .then_some(prestage_pos).flatten();
    let approaching_t2 = desired_bldg.is_some_and(|(bk, cost)| bk != BuildingKind::Barracks && obs.economy.credits >= (cost - 260.0).max(0.0));
    let (repair_targets, own_crit_bldg, safe_derricks, mut derrick_slots) =
        collect_repair_and_derrick_targets(obs, mem, engineers.len(), has_fac, hx, hz, ox, oz);

    let income = obs.economy.passive_income_per_sec.max(10.0);
    let cap_bounty = if obs.oil_derricks.iter().any(|d| d.team != obs.team_id && d.is_capturing() && d.garrison_count == obs.team_id && d.build_progress >= 0.65) { 250.0 } else { 0.0 };
    let (fac_recall_ids, fac_prestage_ready) = compute_first_fac_recalls(obs, mem, &engineers, &assigned, first_fac_site, income, cap_bounty);
    let mut peeled_from_derrick: BTreeSet<u32> = BTreeSet::new();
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
        if eng.is_working() {
            // Peel off a duplicate Derrick capturer if a 2nd uncontested Derrick was just uncovered!
            let dup_d = safe_derricks.iter().copied().find(|d| {
                d.build_progress < 0.72 && in_r_le(eng.x, eng.z, d.x, d.z, 7.5) && !peeled_from_derrick.contains(&d.id)
                    && team_units(obs).any(|o| o.id != eng.id && o.kind == UnitKind::Engineer && o.is_working() && in_r_le(o.x, o.z, d.x, d.z, 7.5))
            });
            let free_d = dup_d.and_then(|dd| {
                safe_derricks.iter().copied().find(|o| {
                    o.id != dd.id && derrick_slots.get(&o.id).copied().unwrap_or(0) > 0
                        && !team_units(obs).any(|u| u.kind == UnitKind::Engineer && in_r_le(u.x, u.z, o.x, o.z, 22.0))
                })
            });
            if let (Some(dd), Some(fd)) = (dup_d, free_d) {
                peeled_from_derrick.insert(dd.id);
                if let Some(rem) = derrick_slots.get_mut(&fd.id) { *rem = rem.saturating_sub(1); }
                repair_batches.entry(fd.id).or_insert_with(|| (CommandPriority::TacticalMicro, Vec::new())).1.push(eng.id);
            }
            assigned.insert(eng.id);
            continue;
        }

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

        // Prioritize high-value safe scrap (200 cr Tank wrecks in 1.5s) BEFORE field-repairing Tanks!
        let max_scrap_home = if approaching_t2 && eng_idx == 0 { 48.0 } else { (map_diag * 0.92).max(240.0) };
        if let Some((sid, sx, sz)) = find_safe_scrap_target(obs, mem, params, eng, &claimed_scrap, hx, hz, ox, oz, max_scrap_home) {
            claimed_scrap.insert(sid);
            // Let a busy Engineer finish its active scrap sweep without ping-ponging between adjacent wrecks.
            let heading_to_scrap = eng.is_busy && mem.last_move_target.get(&eng.id).is_some_and(|&(lx, lz)| {
                mem.remembered_scrap.values().any(|&(rx, rz, _, _)| in_r_le(lx, lz, rx, rz, 26.0))
            });
            if (!eng.is_busy && since >= 10) || (!heading_to_scrap && !mem.moved_near_recently(eng.id, sx, sz, 12.0) && since >= 28) || since >= 110 {
                push_scrap(out_cmds, obs.player_id, eng.id, sid, sx, sz);
            }
            assigned.insert(eng.id);
            continue;
        }
        if !approaching_t2 && has_fac && try_field_repair_tank(obs, eng, since, &mut tank_repair_batches) {
            assigned.insert(eng.id);
            continue;
        }
        if (!approaching_t2 || eng_idx >= 1) && (!mem.intel.own_under_attack || (engineers.len() >= 3 && eng_idx >= 1))
            && try_assign_derrick(obs, mem, eng, since, &safe_derricks, &mut derrick_slots, first_fac_site, fac_prestage_ready, cap_bounty, income, &mut repair_batches)
        {
            assigned.insert(eng.id);
            continue;
        }
        // Pre-Factory zero-idle Derrick scout (1v1): send idle Eng#1 to unexplored home corner at t=25..75s.
        if !mem.is_2v2() && !has_fac && !approaching_t2 && !mem.intel.own_under_attack && !mem.intel.enemy_rush_advancing
            && mem.intel.owned_derricks < 2 && obs.economy.credits < 1050.0 && obs.tick < 1500
        {
            let wps = mem.natural_scout_waypoints(obs, eng_idx % 2 == 1);
            let order = if eng_idx == 0 { [1usize, 4, 0, 2] } else { [0, 1, 2, 4] };
            if let Some((sx, sz)) = order.into_iter().map(|i| wps[i]).find(|&(wx, wz)| {
                obs.fow_at(wx, wz) == FowState::Unexplored && !in_r(eng.x, eng.z, wx, wz, 10.0)
            }) {
                let en_route = eng.is_busy && mem.moved_near_recently(eng.id, sx, sz, 8.0);
                if (!eng.is_busy && since >= 16) || (!en_route && since >= 70) {
                    push_move(out_cmds, CommandPriority::ArmyMovement, obs.player_id, vec![eng.id], sx, sz);
                }
                assigned.insert(eng.id);
                continue;
            }
        }
        if !eng.auto_mode_enabled { auto_mode_ids.push(eng.id); assigned.insert(eng.id); continue; }
        if !eng.is_busy && since >= 54 {
            let team_tanks = team_units(obs).filter(|u| u.kind == UnitKind::Tank && !u.is_docked()).count();
            let send_fwd = has_fac && !mem.intel.own_under_attack && !approaching_t2 && team_tanks >= 5
                && eng_idx == 1
                && !obs.enemy_units.iter().any(|e| enemy_in_threat_r(e, fwd_rally_pos.0, fwd_rally_pos.1, 60.0, 28.0, 24.0));
            if send_fwd {
                if !in_r_le(eng.x, eng.z, fwd_rally_pos.0, fwd_rally_pos.1, 16.0) { fwd_rally_ids.push(eng.id); }
            } else if !in_r_le(eng.x, eng.z, hx, hz, 16.0) {
                return_home_ids.push(eng.id);
            }
        }
    }

    flush_engineer_batches(obs, repair_batches, tank_repair_batches, prestage_move_ids, prestage_pos, auto_mode_ids, return_home_ids, fwd_rally_ids, fwd_rally_pos, hx, hz, out_cmds);
}
