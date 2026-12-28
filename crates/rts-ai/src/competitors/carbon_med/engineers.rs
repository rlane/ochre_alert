//! Engineer micro: survival retreat, pre-staged build, multi-Derrick/scrap eco, and Field Tank Medic.

use std::collections::{BTreeMap, BTreeSet};
use rts_sim::types::{FowState, ProjectileKind, UnitKind, NEUTRAL_ID};
use crate::apm::CommandPriority;
use crate::observe::{BotObservation, ObservedBuilding, ObservedUnit};

use super::memory::TacticalMemory;
use super::orders::{PendingBuild, PrioritizedCmd, ORDER_WORK};
use super::placement::{desired_next_building, find_build_site_with_fallback, team_role_info, TechFocus};
use super::plans::Playbook;
use super::recon::{clamp_map, dist_sq, has_complete_t2, opp_base, pick_own_half_fow_frontier, step_clamped, vanguard_tank_centroid};

/// Checks whether a point is outside enemy rifle/bazooka threat and screened from enemy Tank cannons.
pub fn is_point_safe_for_field_medic(obs: &BotObservation<'_>, mem: &TacticalMemory, px: f32, pz: f32) -> bool {
    let tank_screened = |ex: f32, ez: f32, d2: f32| obs.my_units.iter().chain(obs.ally_units.iter())
        .any(|t| t.kind == UnitKind::Tank && !t.is_docked() && t.hp > t.max_hp * 0.50 && dist_sq(t.x, t.z, ex, ez) + 20.0 < d2);
    !obs.enemy_units.iter().any(|e| match e.kind {
        UnitKind::Engineer => false,
        UnitKind::Tank => {
            let d2 = dist_sq(e.x, e.z, px, pz);
            d2 < 35.5 * 35.5 || (d2 < 48.8 * 48.8 && !tank_screened(e.x, e.z, d2))
        }
        _ => dist_sq(e.x, e.z, px, pz) < 23.5 * 23.5,
    }) && !mem.recent_shell_shooters.iter().any(|&(sx, sz, _)| {
        let d2 = dist_sq(sx, sz, px, pz);
        d2 < 35.5 * 35.5 || (d2 < 49.2 * 49.2 && !tank_screened(sx, sz, d2))
    })
}

/// Returns true if an enemy unit or production building threatens the Engineer's destination or midpoint.
#[allow(clippy::too_many_arguments)]
fn enemy_blocks_eng_path(obs: &BotObservation<'_>, mem: &TacticalMemory, px: f32, pz: f32, mx: f32, mz: f32, tr: f32, mtr: f32, or_r: f32, mor_r: f32, bldg_r: f32) -> bool {
    obs.enemy_units.iter().any(|e| match e.kind {
        UnitKind::Tank => dist_sq(e.x, e.z, px, pz) < tr * tr || dist_sq(e.x, e.z, mx, mz) < mtr * mtr,
        UnitKind::Helicopter => dist_sq(e.x, e.z, px, pz) < 38.0 * 38.0 || dist_sq(e.x, e.z, mx, mz) < 35.0 * 35.0,
        UnitKind::Engineer => false,
        _ => dist_sq(e.x, e.z, px, pz) < or_r * or_r || dist_sq(e.x, e.z, mx, mz) < mor_r * mor_r,
    }) || mem.recent_shell_shooters.iter().any(|&(sx, sz, _)| {
        dist_sq(sx, sz, px, pz) < tr * tr || dist_sq(sx, sz, mx, mz) < mtr * mtr
    }) || mem.pending_noises.iter().any(|n| {
        let r = if n.kind == ProjectileKind::TankShell { tr } else { or_r };
        dist_sq(n.x, n.z, px, pz) < r * r || dist_sq(n.x, n.z, mx, mz) < (r * 0.85).powi(2)
    }) || obs.enemy_buildings.iter().any(|b| b.kind.is_production() && dist_sq(b.x, b.z, px, pz) < bldg_r * bldg_r)
}

/// Picks the highest-priority wounded friendly or allied Tank safe for field repair.
fn pick_medic_tank<'a>(obs: &'a BotObservation<'_>, mem: &TacticalMemory, eng: &ObservedUnit, prev_work_t: Option<u32>, hp_mul: f32, own_pen: f32, in_range: impl Fn(&ObservedUnit) -> bool) -> Option<&'a ObservedUnit> {
    obs.my_units.iter().chain(obs.ally_units.iter())
        .filter(|t| t.kind == UnitKind::Tank && !t.is_docked() && !mem.docking_vehicles.contains_key(&t.id) && t.hp < t.max_hp * hp_mul && in_range(t) && is_point_safe_for_field_medic(obs, mem, t.x, t.z))
        .min_by(|a, b| {
            let sc = |u: &ObservedUnit| (u.hp / u.max_hp.max(1.0)) * 25.0 + dist_sq(eng.x, eng.z, u.x, u.z).sqrt() * 0.4
                + if u.owner == obs.player_id { 0.0 } else { own_pen } + if prev_work_t == Some(u.id) { -18.0 } else { 0.0 };
            sc(a).total_cmp(&sc(b))
        })
}

/// Retreats endangered Engineers and dispatches pending construction, build staging, and critical repairs.
#[allow(clippy::too_many_arguments)]
fn handle_survival_and_base_builds(obs: &BotObservation<'_>, mem: &TacticalMemory, engineers: &[ObservedUnit], focus: TechFocus, allow_full_tech: bool, home_x: f32, home_z: f32, safe_x: f32, safe_z: f32, assigned: &mut BTreeSet<u32>, out_cmds: &mut Vec<PrioritizedCmd>) {
    for eng in engineers {
        if assigned.contains(&eng.id) { continue; }
        let tank_crush = obs.enemy_units.iter().any(|e| e.kind == UnitKind::Tank && dist_sq(e.x, e.z, eng.x, eng.z) < 10.5 * 10.5);
        let near_own_bldg = dist_sq(eng.x, eng.z, home_x, home_z) <= 19.0 * 19.0 || obs.my_buildings.iter().any(|b| dist_sq(eng.x, eng.z, b.x, b.z) <= 16.0 * 16.0);
        let crit_finishing = eng.is_working() && obs.my_buildings.iter().any(|b| ((!b.is_complete() && b.build_progress >= 0.72) || (b.is_complete() && b.hp < b.max_hp * 0.35)) && dist_sq(eng.x, eng.z, b.x, b.z) < 7.5 * 7.5);
        let eng_hit = mem.last_hit_tick.get(&eng.id).is_some_and(|&t| obs.tick.saturating_sub(t) <= 80);
        let screened_from = |ex: f32, ez: f32| -> bool {
            let de = dist_sq(ex, ez, eng.x, eng.z).sqrt();
            !eng_hit && de >= 38.0 && obs.my_units.iter().chain(obs.ally_units.iter()).any(|t| {
                t.kind == UnitKind::Tank && !t.is_docked() && t.hp > t.max_hp * 0.50 && dist_sq(t.x, t.z, ex, ez).sqrt() + 7.5 < de
            })
        };
        let finishing_derrick = eng.is_working() && eng.hp >= eng.max_hp * 0.65
            && obs.oil_derricks.iter().any(|d| d.team != obs.team_id && d.is_capturing() && d.garrison_count == obs.team_id && d.build_progress >= 0.56 && dist_sq(eng.x, eng.z, d.x, d.z) <= 6.8 * 6.8)
            && !obs.enemy_units.iter().any(|e| e.kind == UnitKind::Tank && dist_sq(e.x, e.z, eng.x, eng.z) < 48.0 * 48.0)
            && obs.enemy_units.iter().filter(|e| e.kind != UnitKind::Engineer && dist_sq(e.x, e.z, eng.x, eng.z) < 22.0 * 22.0).count() <= 1
            && !obs.enemy_units.iter().any(|e| e.kind != UnitKind::Engineer && dist_sq(e.x, e.z, eng.x, eng.z) < 13.5 * 13.5);
        let fire_danger = !near_own_bldg && !finishing_derrick && (obs.enemy_units.iter().any(|e| match e.kind {
            UnitKind::Tank => dist_sq(e.x, e.z, eng.x, eng.z) < 50.0 * 50.0 && !screened_from(e.x, e.z),
            UnitKind::Helicopter => dist_sq(e.x, e.z, eng.x, eng.z) < 36.5 * 36.5,
            UnitKind::Engineer => false,
            _ => dist_sq(e.x, e.z, eng.x, eng.z) < 21.0 * 21.0,
        }) || mem.recent_shell_shooters.iter().any(|&(sx, sz, ht)| {
            obs.tick.saturating_sub(ht) <= 96 && dist_sq(sx, sz, eng.x, eng.z) < 50.2 * 50.2 && !screened_from(sx, sz)
        }) || mem.pending_noises.iter().any(|n| {
            let lim = if n.kind == ProjectileKind::TankShell { 50.5_f32 } else if matches!(n.kind, ProjectileKind::HeliGunTracer | ProjectileKind::HeliRocket) { 36.0 } else { 20.5 };
            dist_sq(n.x, n.z, eng.x, eng.z) < lim * lim && (n.kind != ProjectileKind::TankShell || !screened_from(n.x, n.z))
        }));
        let hunter = (!near_own_bldg).then_some(None).unwrap_or_else(|| {
            (!crit_finishing).then(|| {
                obs.enemy_units.iter().filter(|e| {
                    let d2 = dist_sq(e.x, e.z, eng.x, eng.z);
                    let hr = if e.kind == UnitKind::Tank { 49.0_f32 } else if e.kind == UnitKind::Helicopter { 30.5 } else { 18.5 };
                    e.kind != UnitKind::Engineer && d2 < hr * hr
                        && (eng.hp < eng.max_hp * 0.85 || dist_sq(e.x, e.z, safe_x, safe_z) < 20.5 * 20.5
                            || !obs.my_units.iter().chain(obs.ally_units.iter()).any(|a| a.kind != UnitKind::Engineer && !a.is_docked() && dist_sq(a.x, a.z, e.x, e.z) + 9.0 < d2))
                }).min_by(|a, b| dist_sq(a.x, a.z, eng.x, eng.z).total_cmp(&dist_sq(b.x, b.z, eng.x, eng.z)))
            }).flatten()
        });
        if tank_crush || fire_danger || hunter.is_some() {
            let (rx, rz) = if let Some(ne) = hunter.filter(|ne| dist_sq(ne.x, ne.z, safe_x, safe_z) < 20.5 * 20.5 || dist_sq(eng.x, eng.z, safe_x, safe_z) <= 4.0 * 4.0) {
                let (kx, kz) = step_clamped(obs, eng.x, eng.z, (eng.x - ne.x) + (home_x - ne.x) * 0.35, (eng.z - ne.z) + (home_z - ne.z) * 0.35, 0.5, 13.0, 6.0);
                obs.find_nearest_fair_passable(UnitKind::Engineer, kx, kz, 6)
            } else if !tank_crush && dist_sq(eng.x, eng.z, home_x, home_z) > 46.0 * 46.0 {
                let (kx, kz) = step_clamped(obs, eng.x, eng.z, home_x - eng.x, home_z - eng.z, 0.5, 18.0, 6.0);
                obs.find_nearest_fair_passable(UnitKind::Engineer, kx, kz, 6)
            } else { (safe_x, safe_z) };
            mem.push_move(obs, out_cmds, CommandPriority::CriticalSurvival, eng, rx, rz, 12, 2.5);
            assigned.insert(eng.id);
        }
    }

    let has_incomplete_own = obs.my_buildings.iter().any(|b| !b.is_complete());
    let mut reserve_one_for_build = has_incomplete_own;
    let incoming_bounty = obs.oil_derricks.iter().filter(|d| d.team != obs.team_id && d.is_capturing() && d.garrison_count == obs.team_id && d.build_progress >= 0.48).count() as f32 * 220.0;
    let stage_margin = if engineers.len() >= 2 { 190.0 } else { 110.0 };
    if mem.pending_build.is_none() {
        if let Some((bkind, min_cr)) = desired_next_building(obs, mem, focus, allow_full_tech, false).filter(|&(_, mc)| obs.economy.credits + incoming_bounty >= (mc - stage_margin).max(0.0)) {
            reserve_one_for_build = true;
            let builder = engineers.iter().filter(|e| !assigned.contains(&e.id))
                .min_by(|a, b| (a.is_working() as u8).cmp(&(b.is_working() as u8)).then_with(|| dist_sq(a.x, a.z, home_x, home_z).total_cmp(&dist_sq(b.x, b.z, home_x, home_z))))
                .or_else(|| {
                    (obs.economy.credits >= min_cr).then(|| {
                        engineers.iter().filter(|e| {
                            e.hp >= e.max_hp * 0.55
                                && !obs.enemy_units.iter().any(|eu| (eu.kind == UnitKind::Tank && dist_sq(eu.x, eu.z, e.x, e.z) < 13.0 * 13.0) || (eu.kind != UnitKind::Engineer && dist_sq(eu.x, eu.z, e.x, e.z) < 10.5 * 10.5))
                        }).min_by(|a, b| dist_sq(a.x, a.z, home_x, home_z).total_cmp(&dist_sq(b.x, b.z, home_x, home_z)))
                    }).flatten()
                });
            if let Some(builder) = builder {
                if let Some((bx, bz)) = find_build_site_with_fallback(obs, bkind, home_x, home_z, Some((builder.x, builder.z)), obs.player_id, mem.build_retry_count, &mem.failed_build_sites) {
                    if obs.economy.credits >= min_cr {
                        out_cmds.push(PrioritizedCmd::build_order(obs.player_id, PendingBuild { engineer_id: builder.id, kind: bkind, x: bx, z: bz, issued_tick: obs.tick }));
                        assigned.insert(builder.id);
                    } else if !builder.is_working() && dist_sq(builder.x, builder.z, bx, bz) > 4.0 * 4.0 {
                        let (sx, sz) = obs.find_nearest_fair_passable(UnitKind::Engineer, bx, bz, 5);
                        mem.push_move(obs, out_cmds, CommandPriority::TacticalMicro, builder, sx, sz, 24, 2.5);
                        assigned.insert(builder.id);
                    }
                } else if obs.economy.credits >= min_cr && !builder.is_working() {
                    let (cx, cz) = (obs.map_width as f32 * 0.5, obs.map_height as f32 * 0.5);
                    let (wx, wz) = step_clamped(obs, builder.x, builder.z, cx - builder.x, cz - builder.z, 1.0, 22.0, 8.0);
                    let (sx, sz) = obs.find_nearest_fair_passable(UnitKind::Engineer, wx, wz, 8);
                    mem.push_move(obs, out_cmds, CommandPriority::TacticalMicro, builder, sx, sz, 24, 3.0);
                    assigned.insert(builder.id);
                }
            }
        }
    }

    if has_incomplete_own && !(engineers.len() == 1 && obs.my_buildings.iter().any(|b| b.is_complete() && b.hp < b.max_hp * 0.28)) {
        if let Some(inc) = obs.my_buildings.iter().find(|b| !b.is_complete()) {
            let is_cap_d = |e: &ObservedUnit| e.is_working() && obs.oil_derricks.iter().any(|d| d.team != obs.team_id && dist_sq(e.x, e.z, d.x, d.z) <= 6.8 * 6.8);
            let max_builders = if !has_complete_t2(obs) && inc.kind == rts_sim::types::BuildingKind::Factory { 3 }
                else if !has_complete_t2(obs) && mem.playbook == Playbook::Skybaron && inc.kind == rts_sim::types::BuildingKind::Helipad { 2 }
                else { 1 };
            let mut cands: Vec<&ObservedUnit> = engineers.iter().filter(|e| !assigned.contains(&e.id) && (!is_cap_d(e) || assigned.is_empty() && engineers.len() == 1) && dist_sq(e.x, e.z, inc.x, inc.z) <= 175.0 * 175.0).collect();
            cands.sort_by(|a, b| dist_sq(a.x, a.z, inc.x, inc.z).total_cmp(&dist_sq(b.x, b.z, inc.x, inc.z)));
            let mut assist_ids = Vec::new();
            for fin in cands.into_iter().take(max_builders) {
                assigned.insert(fin.id);
                if mem.needs_work_order(fin, inc.id, obs.tick, 24) { assist_ids.push(fin.id); }
            }
            if !assist_ids.is_empty() { out_cmds.push(PrioritizedCmd::work_bldg(CommandPriority::MacroProduction, obs.player_id, assist_ids, inc.id, inc.x, inc.z)); }
        }
    }
    if let Some(ub) = obs.my_buildings.iter().filter(|b| b.kind.is_production() && b.is_complete() && (b.hp < b.max_hp * 0.85 || (b.hp < b.max_hp * 0.94 && obs.enemy_units.iter().any(|e| dist_sq(e.x, e.z, b.x, b.z) < 34.0 * 34.0)))).min_by(|a, b| (a.hp / a.max_hp.max(1.0)).total_cmp(&(b.hp / b.max_hp.max(1.0)))) {
        let mut max_rep = if ub.hp < ub.max_hp * 0.55 { 2 } else { 1 };
        if reserve_one_for_build && engineers.len() <= max_rep { max_rep = engineers.len().saturating_sub(1).max(usize::from(ub.hp < ub.max_hp * 0.35)); }
        let mut repair_ids = Vec::new();
        for eng in engineers {
            if !assigned.contains(&eng.id) && repair_ids.len() < max_rep && dist_sq(eng.x, eng.z, ub.x, ub.z) <= 48.0 * 48.0 {
                assigned.insert(eng.id); if mem.needs_work_order(eng, ub.id, obs.tick, 24) { repair_ids.push(eng.id); }
            }
        }
        if !repair_ids.is_empty() { out_cmds.push(PrioritizedCmd::work_bldg(CommandPriority::CriticalSurvival, obs.player_id, repair_ids, ub.id, ub.x, ub.z)); }
    }
}

/// Assigns an available Engineer to the best safe visible scrap pile or unowned Oil Derrick.
#[allow(clippy::too_many_arguments)]
fn try_assign_scrap_or_derrick(obs: &BotObservation<'_>, mem: &TacticalMemory, eng: &ObservedUnit, eng_cnt: usize, is_home_guard: bool, is_dedicated_medic: bool, has_t2: bool, enemy_near_home: bool, recalled_for_factory: usize, map_diag: f32, home_x: f32, home_z: f32, opp_x: f32, opp_z: f32, vanguard_tcx: f32, vanguard_tcz: f32, has_fwd_tanks: bool, claimed_scrap: &mut BTreeSet<u32>, derrick_claims: &mut BTreeMap<u32, usize>, out_cmds: &mut Vec<PrioritizedCmd>) -> bool {
    let scrap_r2 = if is_home_guard { 64.0 * 64.0 } else if is_dedicated_medic { 76.0 * 76.0 } else { 230.0 * 230.0 };
    let best_scrap = (!is_home_guard || (!enemy_near_home && obs.economy.credits < 1850.0 && mem.pending_build.is_none())).then(|| {
        obs.visible_scrap.iter().filter(|s| {
            if claimed_scrap.contains(&s.id) || dist_sq(eng.x, eng.z, s.x, s.z) > scrap_r2 { return false; }
            let (dh2, (mx, mz)) = (dist_sq(home_x, home_z, s.x, s.z), ((eng.x + s.x) * 0.5, (eng.z + s.z) * 0.5));
            let tank_screened = |ex: f32, ez: f32, lim2: f32| {
                let lim = lim2.sqrt();
                lim >= 38.0 && obs.my_units.iter().chain(obs.ally_units.iter()).any(|t| {
                    t.kind == UnitKind::Tank && !t.is_docked() && t.hp > t.max_hp * 0.50 && dist_sq(t.x, t.z, ex, ez).sqrt() + 7.5 < lim
                })
            };
            let scrap_blocked = obs.enemy_units.iter().any(|e| match e.kind {
                UnitKind::Engineer => false,
                UnitKind::Helicopter => dist_sq(e.x, e.z, s.x, s.z) < 40.0 * 40.0 || dist_sq(e.x, e.z, mx, mz) < 36.0 * 36.0,
                UnitKind::Tank => {
                    let (ds2, dm2) = (dist_sq(e.x, e.z, s.x, s.z), dist_sq(e.x, e.z, mx, mz));
                    ds2 < 38.0 * 38.0 || dm2 < 38.0 * 38.0 || ((ds2 < 49.0 * 49.0 || dm2 < 47.5 * 47.5) && !tank_screened(e.x, e.z, ds2.min(dm2)))
                }
                _ => dist_sq(e.x, e.z, s.x, s.z) < 21.5 * 21.5 || dist_sq(e.x, e.z, mx, mz) < 18.0 * 18.0,
            }) || (mem.peak_enemy_air_seen >= 3 && dh2 > 70.0 * 70.0 && !obs.my_units.iter().any(|u| u.kind == UnitKind::Infantry && dist_sq(u.x, u.z, s.x, s.z) < 28.0 * 28.0))
            || mem.recent_shell_shooters.iter().any(|&(sx, sz, ht)| {
                let (ds2, dm2) = (dist_sq(sx, sz, s.x, s.z), dist_sq(sx, sz, mx, mz));
                obs.tick.saturating_sub(ht) <= 110 && (ds2 < 38.5 * 38.5 || dm2 < 38.5 * 38.5 || ((ds2 < 49.0 * 49.0 || dm2 < 47.5 * 47.5) && !tank_screened(sx, sz, ds2.min(dm2))))
            }) || obs.enemy_buildings.iter().any(|b| b.kind.is_production() && dist_sq(b.x, b.z, s.x, s.z) < 24.0 * 24.0);
            if (is_home_guard && dh2 > 60.0 * 60.0) || scrap_blocked { return false; }
            if obs.ally_units.iter().any(|a| a.kind == UnitKind::Engineer && dist_sq(a.x, a.z, s.x, s.z) < (20.0 * 20.0_f32).min(dist_sq(eng.x, eng.z, s.x, s.z) * 0.72)) { return false; }
            let active_own_tanks = obs.my_units.iter().filter(|u| u.kind == UnitKind::Tank && !u.is_docked()).count();
            let own_scrap_r = if has_t2 && !has_fwd_tanks && active_own_tanks < 3 && mem.recent_enemy_tanks >= 1 { 68.0 }
                else if has_t2 && (mem.recent_enemy_tanks >= 1 || mem.seen_enemy_t2_bldg) { (map_diag * 0.38).clamp(112.0, 164.0) } else { (map_diag * 0.38).clamp(104.0, 156.0) };
            let do2 = dist_sq(opp_x, opp_z, s.x, s.z);
            let near_home = if is_home_guard { dh2 <= 60.0 * 60.0 } else { dh2 <= own_scrap_r * own_scrap_r && dh2 <= do2 * 1.16 };
            let all_f = || obs.my_units.iter().chain(obs.ally_units.iter());
            let direct_escort = !is_home_guard && obs.fow_at(s.x, s.z) == FowState::Visible
                && (all_f().any(|a| a.kind == UnitKind::Tank && !a.is_docked() && dist_sq(a.x, a.z, s.x, s.z) < 38.0 * 38.0) || all_f().filter(|a| a.kind != UnitKind::Engineer && !a.is_docked() && dist_sq(a.x, a.z, s.x, s.z) < 26.0 * 26.0).count() >= 2);
            let escorted = !is_home_guard && (direct_escort || all_f().any(|a| a.kind == UnitKind::Tank && !a.is_docked() && dist_sq(a.x, a.z, s.x, s.z) < 50.0 * 50.0) || all_f().filter(|a| a.kind != UnitKind::Engineer && !a.is_docked() && dist_sq(a.x, a.z, s.x, s.z) < 36.0 * 36.0).count() >= 2);
            let screened = !is_home_guard && has_fwd_tanks && do2 >= dist_sq(vanguard_tcx, vanguard_tcz, opp_x, opp_z) * 0.94 && dist_sq(s.x, s.z, vanguard_tcx, vanguard_tcz) <= 66.0 * 66.0;
            let in_death = mem.engineer_death_zones.iter().any(|&(zx, zz, _)| dist_sq(s.x, s.z, zx, zz) < 24.0 * 24.0 || dist_sq(mx, mz, zx, zz) < 20.0 * 20.0);
            (!in_death || escorted) && (near_home || escorted || screened)
        }).min_by(|a, b| ((dist_sq(eng.x, eng.z, a.x, a.z).sqrt() + 10.0) / (a.credit_value.max(50) as f32)).total_cmp(&((dist_sq(eng.x, eng.z, b.x, b.z).sqrt() + 10.0) / (b.credit_value.max(50) as f32))))
    }).flatten();

    if let Some(scrap) = best_scrap {
        claimed_scrap.insert(scrap.id);
        if mem.needs_work_order(eng, scrap.id, obs.tick, 32) {
            out_cmds.push(PrioritizedCmd::collect_scrap(CommandPriority::TacticalMicro, obs.player_id, vec![eng.id], scrap.id, scrap.x, scrap.z, if obs.enemy_units.is_empty() { 28.0 } else { 18.0 }));
        }
        return true;
    }

    if !is_home_guard && !is_dedicated_medic && (has_t2 || (!mem.enemy_rush_advancing && (recalled_for_factory >= 1 || obs.economy.credits < 1960.0))) {
        let own_derrick_r = map_diag * 0.78;
        let pre_own_r = (map_diag * 0.43).clamp(124.0, 198.0);
        let exp_own_d = if obs.map_width.max(obs.map_height) >= 300 { 4 } else { 3 };
        let known_own_d = obs.oil_derricks.iter().filter(|d| dist_sq(home_x, home_z, d.x, d.z) <= pre_own_r * pre_own_r && dist_sq(home_x, home_z, d.x, d.z) <= dist_sq(opp_x, opp_z, d.x, d.z) * 0.98).count();
        let unclaimed_own_d = obs.oil_derricks.iter().filter(|d| {
            d.team != obs.team_id && dist_sq(home_x, home_z, d.x, d.z) <= pre_own_r * pre_own_r && dist_sq(home_x, home_z, d.x, d.z) <= dist_sq(opp_x, opp_z, d.x, d.z) * 0.98
                && !obs.ally_units.iter().any(|a| a.kind == UnitKind::Engineer && dist_sq(a.x, a.z, d.x, d.z) <= 28.0 * 28.0)
        }).count();
        let more_fow_derricks = !has_t2 && known_own_d < exp_own_d && obs.tick < 1800 && pick_own_half_fow_frontier(obs, (home_x, home_z), (eng.x, eng.z), 0).is_some();
        let max_per_d = if unclaimed_own_d >= 2 || more_fow_derricks { 1 } else if !has_t2 || eng_cnt >= 3 { 2 } else { 1 };
        let best_derrick = obs.oil_derricks.iter().filter(|d| {
            if d.team == obs.team_id { return false; }
            let cur_claims = derrick_claims.get(&d.id).copied().unwrap_or(0);
            if cur_claims + obs.ally_units.iter().filter(|a| a.kind == UnitKind::Engineer && dist_sq(a.x, a.z, d.x, d.z) <= 14.0 * 14.0).count() >= max_per_d { return false; }
            let (dh2, do2, (mx, mz)) = (dist_sq(home_x, home_z, d.x, d.z), dist_sq(opp_x, opp_z, d.x, d.z), ((eng.x + d.x) * 0.5, (eng.z + d.z) * 0.5));
            let mid_et_r = if has_t2 && dh2 <= do2 * 0.90 { 33.0 } else { 46.5 };
            let lone_scout_own_d = !has_t2 && dh2 <= do2 * 1.04 && obs.enemy_units.iter().filter(|e| e.kind != UnitKind::Engineer && dist_sq(e.x, e.z, d.x, d.z) < 28.0 * 28.0).count() <= 1;
            let (inf_r, mid_inf_r) = if lone_scout_own_d { (17.8, 15.0) } else { (25.0, 19.0) };
            if (!has_t2 && (dh2 > own_derrick_r * own_derrick_r || dh2 > do2 * 1.18)) || enemy_blocks_eng_path(obs, mem, d.x, d.z, mx, mz, 48.0, mid_et_r, inf_r, mid_inf_r, 25.0) { return false; }
            let in_death = mem.engineer_death_zones.iter().any(|&(zx, zz, _)| dist_sq(d.x, d.z, zx, zz) < 42.0 * 42.0 || dist_sq(mx, mz, zx, zz) < 34.0 * 34.0);
            let screened = has_t2 && has_fwd_tanks && (d.team == NEUTRAL_ID || obs.fow_at(d.x, d.z) != FowState::Unexplored)
                && do2 >= dist_sq(vanguard_tcx, vanguard_tcz, opp_x, opp_z) * 0.90 && dist_sq(d.x, d.z, vanguard_tcx, vanguard_tcz) <= 74.0 * 74.0;
            let is_raid_target = mem.raid_derrick_id == Some(d.id) && !mem.raid_tank_ids.is_empty();
            let safe_our_side = if !has_t2 { dh2 <= own_derrick_r * own_derrick_r && dh2 <= do2 * 1.18 }
                else if d.team == NEUTRAL_ID { dh2 <= own_derrick_r * own_derrick_r && dh2 <= do2 * 1.45 }
                else {
                    (dh2 <= (own_derrick_r * 0.96).clamp(116.0, 184.0).powi(2) && dh2 <= do2 * 1.06 && (obs.fow_at(d.x, d.z) == FowState::Visible || (obs.fow_at(d.x, d.z) != FowState::Unexplored && dh2 <= do2 * 0.92 && !in_death)))
                        || (eng_cnt >= 3 && obs.fow_at(d.x, d.z) == FowState::Visible && do2 > 68.0 * 68.0 && dh2 <= do2 * 1.65 && !in_death)
                };
            let (mut combat_escort, mut tank_escort, mut direct_escort) = (0usize, is_raid_target, is_raid_target);
            for a in obs.my_units.iter().chain(obs.ally_units.iter()).filter(|a| a.kind != UnitKind::Engineer && !a.is_docked()) {
                let da2 = dist_sq(a.x, a.z, d.x, d.z);
                if da2 < 34.0 * 34.0 { combat_escort += 1; if a.kind == UnitKind::Tank { tank_escort = true; if da2 < 24.0 * 24.0 { direct_escort = true; } } }
            }
            if combat_escort >= 3 && obs.fow_at(d.x, d.z) == FowState::Visible { direct_escort = true; }
            let escorted = tank_escort || combat_escort >= 2 || screened;
            (!in_death || direct_escort) && (cur_claims < 1 || escorted || safe_our_side) && (safe_our_side || escorted)
        }).min_by(|a, b| {
            let sc = |d: &ObservedBuilding| {
                let my_d2 = dist_sq(eng.x, eng.z, d.x, d.z);
                let ally_at_d = obs.ally_units.iter().filter(|a| a.kind == UnitKind::Engineer && (dist_sq(a.x, a.z, d.x, d.z) <= 32.0 * 32.0 || (dist_sq(a.x, a.z, d.x, d.z) <= 58.0 * 58.0 && dist_sq(a.x, a.z, d.x, d.z) < my_d2 * 0.82))).count();
                my_d2.sqrt() + if d.is_capturing() && d.garrison_count == obs.team_id { -45.0 * d.build_progress } else { 0.0 }
                    + if mem.raid_derrick_id == Some(d.id) { -55.0 } else if d.team != NEUTRAL_ID { -26.0 } else { 0.0 } + if derrick_claims.get(&d.id).copied().unwrap_or(0) == 1 { -12.0 } else { 0.0 }
                    + if !has_t2 && ally_at_d >= 1 { 56.0 * (ally_at_d as f32) } else { 0.0 }
            };
            sc(a).total_cmp(&sc(b))
        });
        if let Some(derrick) = best_derrick {
            *derrick_claims.entry(derrick.id).or_insert(0) += 1;
            mem.push_work_bldg(obs, out_cmds, CommandPriority::TacticalMicro, eng, derrick.id, derrick.x, derrick.z, 32);
            return true;
        }
    }
    false
}

/// Positions the field medic behind the Tank vanguard or enables local EngineerAutoMode.
#[allow(clippy::too_many_arguments)]
fn micro_medic_escort_or_idle(obs: &BotObservation<'_>, mem: &TacticalMemory, eng: &ObservedUnit, is_home_guard: bool, has_fwd_tanks: bool, home_x: f32, home_z: f32, safe_x: f32, safe_z: f32, vanguard_tcx: f32, vanguard_tcz: f32, assigned: &mut BTreeSet<u32>, out_cmds: &mut Vec<PrioritizedCmd>) {
    if !is_home_guard && has_fwd_tanks && Some(eng.id) == mem.field_medic_id {
        let d = dist_sq(home_x, home_z, vanguard_tcx, vanguard_tcz).sqrt().max(1.0);
        let (ux, uz) = ((home_x - vanguard_tcx) / d, (home_z - vanguard_tcz) / d);
        let (mut raw_x, mut raw_z) = clamp_map(obs, vanguard_tcx + ux * 16.5, vanguard_tcz + uz * 16.5, 8.0);
        for _ in 0..4 {
            if !obs.enemy_units.iter().any(|e| e.kind == UnitKind::Tank && dist_sq(e.x, e.z, raw_x, raw_z) < 37.5 * 37.5) { break; }
            (raw_x, raw_z) = clamp_map(obs, raw_x + ux * 7.5, raw_z + uz * 7.5, 8.0);
        }
        let (fx, fz) = obs.find_nearest_fair_passable(UnitKind::Engineer, raw_x, raw_z, 6);
        if is_point_safe_for_field_medic(obs, mem, fx, fz) && mem.last_artillery_strike.is_none_or(|(ax, az, _)| dist_sq(fx, fz, ax, az) >= 18.0 * 18.0) {
            if !eng.auto_mode_enabled { out_cmds.push(PrioritizedCmd::auto_mode(obs.player_id, eng.id, true, fx, fz, 18.0)); }
            else { mem.push_move(obs, out_cmds, CommandPriority::ArmyMovement, eng, fx, fz, 76, 7.2); }
            assigned.insert(eng.id);
            return;
        }
    }
    if !eng.auto_mode_enabled {
        let (rx, rz) = clamp_map(obs, home_x * 0.88 + (obs.map_width as f32 * 0.5) * 0.12, home_z * 0.88 + (obs.map_height as f32 * 0.5) * 0.12, 8.0);
        out_cmds.push(PrioritizedCmd::auto_mode(obs.player_id, eng.id, true, rx, rz, 34.0));
    } else if !eng.is_busy && dist_sq(eng.x, eng.z, home_x, home_z) > 22.0 * 22.0 {
        mem.push_move(obs, out_cmds, CommandPriority::Housekeeping, eng, safe_x, safe_z, 64, 3.5);
    }
}

/// Dispatches a Tank-escorted flank Engineer to steal or skirt toward `mem.raid_derrick_id`.
#[allow(clippy::too_many_arguments)]
fn try_dispatch_raid_engineer(obs: &BotObservation<'_>, mem: &TacticalMemory, engineers: &[ObservedUnit], home_guard_id: Option<u32>, has_t2: bool, home_x: f32, home_z: f32, opp_x: f32, opp_z: f32, assigned: &mut BTreeSet<u32>, derrick_claims: &mut BTreeMap<u32, usize>, out_cmds: &mut Vec<PrioritizedCmd>) {
    let raid_d = has_t2.then(|| mem.raid_derrick_id.and_then(|did| obs.oil_derricks.iter().find(|d| d.id == did && d.team != obs.team_id))).flatten()
        .filter(|_| !mem.raid_tank_ids.is_empty());
    let Some(d) = raid_d else { return; };
    let Some(reng) = engineers.iter().filter(|e| Some(e.id) != home_guard_id && !assigned.contains(&e.id)).min_by(|a, b| dist_sq(a.x, a.z, d.x, d.z).total_cmp(&dist_sq(b.x, b.z, d.x, d.z))) else { return; };
    let escort_tanks: Vec<&ObservedUnit> = obs.my_units.iter().filter(|t| mem.raid_tank_ids.contains(&t.id)).collect();
    let escort_near = escort_tanks.iter().any(|t| dist_sq(t.x, t.z, d.x, d.z) <= 76.0 * 76.0);
    let (mx, mz) = ((reng.x + d.x) * 0.5, (reng.z + d.z) * 0.5);
    if escort_near && !enemy_blocks_eng_path(obs, mem, d.x, d.z, mx, mz, 36.0, 34.0, 22.0, 17.0, 25.0) {
        *derrick_claims.entry(d.id).or_insert(0) += 1;
        assigned.insert(reng.id);
        mem.push_work_bldg(obs, out_cmds, CommandPriority::TacticalMicro, reng, d.id, d.x, d.z, 32);
    } else if !escort_tanks.is_empty() && !enemy_blocks_eng_path(obs, mem, d.x, d.z, d.x, d.z, 36.0, 36.0, 22.0, 22.0, 25.0) {
        let (ex, ez) = (escort_tanks.iter().map(|t| t.x).sum::<f32>() / escort_tanks.len() as f32, escort_tanks.iter().map(|t| t.z).sum::<f32>() / escort_tanks.len() as f32);
        let (wx, wz) = if !escort_near {
            step_clamped(obs, ex, ez, home_x - ex, home_z - ez, 1.0, 13.5, 8.0)
        } else {
            let ho_d = dist_sq(home_x, home_z, opp_x, opp_z).sqrt().max(1.0);
            let (ux, uz) = ((opp_x - home_x) / ho_d, (opp_z - home_z) / ho_d);
            let lat = (d.x - home_x) * uz - (d.z - home_z) * ux;
            let sgn = if lat >= 0.0 { 1.0 } else { -1.0 };
            clamp_map(obs, mx + uz * sgn * 48.0, mz - ux * sgn * 48.0, 8.0)
        };
        let (px, pz) = obs.find_nearest_fair_passable(UnitKind::Engineer, wx, wz, 6);
        *derrick_claims.entry(d.id).or_insert(0) += 1;
        assigned.insert(reng.id);
        mem.push_move(obs, out_cmds, CommandPriority::TacticalMicro, reng, px, pz, 26, 3.5);
    }
}

/// Coordinates Engineer survival, building construction/repair, scrap/Derrick capture, and Tank field medic.
pub fn micro_engineers(obs: &BotObservation<'_>, mem: &mut TacticalMemory, focus: TechFocus, allow_full_tech: bool, out_cmds: &mut Vec<PrioritizedCmd>) {
    let engineers: Vec<ObservedUnit> = obs.my_units.iter().copied()
        .filter(|u| u.kind == UnitKind::Engineer && !u.is_docked() && !mem.airlift.locks_ground_unit(u.id, obs.tick))
        .collect();
    if engineers.is_empty() { return; }

    let (home_x, home_z) = mem.home(obs);
    let ((opp_x, opp_z), has_t2, (safe_x, safe_z)) = (opp_base(obs, home_x, home_z), has_complete_t2(obs), mem.safe_rear_point(obs));
    let (mut assigned, mut claimed_scrap, mut derrick_claims) = (BTreeSet::new(), BTreeSet::new(), BTreeMap::<u32, usize>::new());
    if let Some(pb) = mem.pending_build { assigned.insert(pb.engineer_id); }
    handle_survival_and_base_builds(obs, mem, &engineers, focus, allow_full_tech, home_x, home_z, safe_x, safe_z, &mut assigned, out_cmds);

    let mut repair_targets: Vec<&ObservedBuilding> = obs.my_buildings.iter().chain(obs.ally_buildings.iter()).filter(|b| !b.is_complete() || b.is_damaged()).collect();
    repair_targets.sort_by(|a, b| {
        let sc = |x: &ObservedBuilding| (if x.owner == obs.player_id { 0.0 } else { 18.0 }) + (if !x.is_complete() { 0.0 } else { 10.0 }) + (x.hp / x.max_hp.max(1.0)) * 20.0;
        sc(a).total_cmp(&sc(b))
    });
    let close_enemies_54 = obs.enemy_units.iter().filter(|e| e.kind != UnitKind::Engineer && dist_sq(e.x, e.z, home_x, home_z) < 54.0 * 54.0).count();
    let enemy_near_home = if has_t2 { obs.enemy_units.iter().any(|e| e.kind != UnitKind::Engineer && dist_sq(e.x, e.z, home_x, home_z) < 58.0 * 58.0) }
        else { close_enemies_54 >= 2 || obs.enemy_units.iter().any(|e| e.kind != UnitKind::Engineer && dist_sq(e.x, e.z, home_x, home_z) < 34.0 * 34.0) };
    let incoming_bounty = obs.oil_derricks.iter().filter(|d| d.team != obs.team_id && d.is_capturing() && d.garrison_count == obs.team_id && d.build_progress >= 0.48).count() as f32 * 220.0;
    let is_cap_d = |e: &ObservedUnit| e.is_working() && obs.oil_derricks.iter().any(|d| d.team != obs.team_id && dist_sq(e.x, e.z, d.x, d.z) <= 6.8 * 6.8);
    let min_eng_dist = engineers.iter().filter(|e| !is_cap_d(e)).map(|e| dist_sq(e.x, e.z, home_x, home_z).sqrt()).min_by(f32::total_cmp)
        .unwrap_or_else(|| engineers.iter().map(|e| dist_sq(e.x, e.z, home_x, home_z).sqrt()).fold(60.0_f32, f32::min));
    let inc_rate = obs.economy.passive_income_per_sec.max(10.0);
    let t2_target_cr = if mem.playbook == Playbook::Skybaron && !has_t2 { 1400.0 } else { 2200.0 };
    let (rec_lo, rec_hi) = if mem.playbook == Playbook::Skybaron && !has_t2 { (1060.0, 1320.0) } else { (1840.0, 2120.0) };
    let builder_recall_cr = (t2_target_cr - ((min_eng_dist / 3.6) + 3.0) * inc_rate).clamp(rec_lo, rec_hi);
    let need_home_guard = has_t2 || enemy_near_home || mem.enemy_rush_advancing || mem.pending_build.is_some() || obs.economy.credits + incoming_bounty >= builder_recall_cr;
    let home_guard_id = need_home_guard.then(|| engineers.iter().filter(|e| !assigned.contains(&e.id)).min_by(|a, b| (is_cap_d(a) as u8).cmp(&(is_cap_d(b) as u8)).then_with(|| dist_sq(a.x, a.z, home_x, home_z).total_cmp(&dist_sq(b.x, b.z, home_x, home_z)))).map(|e| e.id)).flatten();

    let forward_tanks: Vec<ObservedUnit> = if has_t2 { obs.my_units.iter().copied().filter(|u| u.kind == UnitKind::Tank && !u.is_docked() && dist_sq(u.x, u.z, home_x, home_z) > 24.0 * 24.0).collect() } else { Vec::new() };
    let forward_tank_ids: Vec<u32> = forward_tanks.iter().map(|t| t.id).collect();
    let (vanguard_tcx, vanguard_tcz) = vanguard_tank_centroid(&forward_tanks, &forward_tank_ids, opp_x, opp_z, home_x, home_z);
    if !has_t2 || engineers.len() < 2 || forward_tanks.is_empty() {
        mem.field_medic_id = None;
    } else if !mem.field_medic_id.is_some_and(|mid| Some(mid) != home_guard_id && engineers.iter().any(|e| e.id == mid && !assigned.contains(&e.id))) {
        let en_route_derrick = |e: &ObservedUnit| mem.last_unit_order.get(&e.id).is_some_and(|o| o.kind_tag == ORDER_WORK && obs.tick.saturating_sub(o.tick) <= 380 && obs.oil_derricks.iter().any(|d| d.id == o.target_id && d.team != obs.team_id));
        mem.field_medic_id = engineers.iter()
            .filter(|e| Some(e.id) != home_guard_id && !assigned.contains(&e.id) && !e.is_working() && (!en_route_derrick(e) || engineers.len() >= 4))
            .min_by(|a, b| dist_sq(a.x, a.z, vanguard_tcx, vanguard_tcz).total_cmp(&dist_sq(b.x, b.z, vanguard_tcx, vanguard_tcz))).map(|e| e.id);
    }

    if mem.playbook == Playbook::Foreclose {
        super::foreclose::try_dispatch_foreclose_engineer(obs, mem, &engineers, home_guard_id, home_x, home_z, opp_x, opp_z, &mut assigned, &mut derrick_claims, out_cmds);
    }
    try_dispatch_raid_engineer(obs, mem, &engineers, home_guard_id, has_t2, home_x, home_z, opp_x, opp_z, &mut assigned, &mut derrick_claims, out_cmds);
    let mut recalled_for_factory = engineers.iter().filter(|e| dist_sq(e.x, e.z, home_x, home_z) <= 18.0 * 18.0 || assigned.contains(&e.id)).count();
    let map_diag = ((obs.map_width as f32).powi(2) + (obs.map_height as f32).powi(2)).sqrt();
    let has_fwd_tanks = !forward_tanks.is_empty();

    for eng in &engineers {
        if assigned.contains(&eng.id) { continue; }
        let active_derrick = eng.is_working().then(|| obs.oil_derricks.iter().find(|d| d.team != obs.team_id && dist_sq(eng.x, eng.z, d.x, d.z) <= 6.8 * 6.8)).flatten();
        let derrick_worth_finishing = active_derrick.is_some_and(|d| (d.is_capturing() && d.garrison_count == obs.team_id) || (!has_t2 && engineers.len() >= 2));
        if !derrick_worth_finishing {
            if let Some(inc) = obs.my_buildings.iter().find(|b| !b.is_complete() && dist_sq(eng.x, eng.z, b.x, b.z) <= 105.0 * 105.0) {
                assigned.insert(eng.id); mem.push_work_bldg(obs, out_cmds, CommandPriority::TacticalMicro, eng, inc.id, inc.x, inc.z, 28); continue;
            }
        }
        let own_d_r = (map_diag * 0.43).clamp(124.0, 198.0);
        let exp_own_d = if obs.map_width.max(obs.map_height) >= 300 { 4 } else { 3 };
        let known_own_d = obs.oil_derricks.iter().filter(|d| dist_sq(home_x, home_z, d.x, d.z) <= own_d_r * own_d_r && dist_sq(home_x, home_z, d.x, d.z) <= dist_sq(opp_x, opp_z, d.x, d.z) * 1.02).count();
        let free_own_d = obs.oil_derricks.iter().filter(|d| d.team != obs.team_id && (!d.is_capturing() || d.garrison_count != obs.team_id) && dist_sq(home_x, home_z, d.x, d.z) <= own_d_r * own_d_r && dist_sq(home_x, home_z, d.x, d.z) <= dist_sq(opp_x, opp_z, d.x, d.z) * 0.98).count();
        let all_d_busy = !has_t2 && known_own_d >= exp_own_d && free_own_d == 0 && active_derrick.is_none();
        let near_free_d = !has_t2 && obs.oil_derricks.iter().any(|d| d.team != obs.team_id && (!d.is_capturing() || d.garrison_count != obs.team_id) && dist_sq(eng.x, eng.z, d.x, d.z) <= 28.0 * 28.0 && dist_sq(home_x, home_z, d.x, d.z) <= dist_sq(opp_x, opp_z, d.x, d.z) * 0.98);
        let eng_home_dist = dist_sq(eng.x, eng.z, home_x, home_z).sqrt();
        let eng_recall_cr = if all_d_busy { if mem.playbook == Playbook::Skybaron { 950.0 } else { 1550.0 } } else { (t2_target_cr - ((eng_home_dist / 3.6) + 3.0) * inc_rate).clamp(rec_lo, rec_hi - 10.0) };
        let want_recall = mem.enemy_rush_advancing || (Some(eng.id) == home_guard_id && recalled_for_factory < 1) || (all_d_busy && recalled_for_factory < 3) || (recalled_for_factory < 2 && active_derrick.is_none() && !near_free_d && obs.economy.credits + incoming_bounty >= t2_target_cr - 220.0);
        if !has_t2 && want_recall && (obs.economy.credits + incoming_bounty >= eng_recall_cr || mem.enemy_rush_advancing) && (!derrick_worth_finishing || mem.enemy_rush_advancing) && eng_home_dist > 15.0 {
            let (rx, rz) = if Some(eng.id) == home_guard_id { (home_x, home_z) } else { (safe_x, safe_z) };
            mem.push_move(obs, out_cmds, CommandPriority::TacticalMicro, eng, rx, rz, 24, 3.0);
            recalled_for_factory += 1; assigned.insert(eng.id); continue;
        }
        if let Some(d) = active_derrick { *derrick_claims.entry(d.id).or_insert(0) += 1; assigned.insert(eng.id); continue; }
        if eng.is_working() { assigned.insert(eng.id); continue; }
        if let Some(pb) = mem.pending_build.filter(|pb| (7.8 * 7.8..85.0 * 85.0).contains(&dist_sq(eng.x, eng.z, pb.x, pb.z))) {
            let (side_x, side_z) = step_clamped(obs, pb.x, pb.z, home_x - pb.x, home_z - pb.z, 1.0, 7.6, 6.0);
            let (sx, sz) = obs.find_nearest_fair_passable(UnitKind::Engineer, side_x, side_z, 5);
            mem.push_move(obs, out_cmds, CommandPriority::TacticalMicro, eng, sx, sz, 28, 3.0);
            assigned.insert(eng.id); continue;
        }
        let is_dedicated_medic = has_t2 && has_fwd_tanks && Some(eng.id) == mem.field_medic_id && engineers.len() >= 3;
        let repair_r2 = if is_dedicated_medic { 40.0 * 40.0 } else { 80.0 * 80.0 };
        if let Some(target) = repair_targets.iter().find(|b| dist_sq(eng.x, eng.z, b.x, b.z) <= repair_r2) {
            assigned.insert(eng.id); mem.push_work_bldg(obs, out_cmds, CommandPriority::TacticalMicro, eng, target.id, target.x, target.z, 32); continue;
        }

        let prev_work_t = mem.last_unit_order.get(&eng.id).filter(|o| o.kind_tag == ORDER_WORK).map(|o| o.target_id);
        let is_medic = Some(eng.id) == mem.field_medic_id;
        let is_home_guard = Some(eng.id) == home_guard_id;
        if has_t2 && is_medic {
            let urgent_hp = if obs.visible_scrap.iter().any(|s| s.credit_value >= 180 && dist_sq(eng.x, eng.z, s.x, s.z) <= 64.0 * 64.0) { 0.30 } else { 0.495 };
            if let Some(wt) = pick_medic_tank(obs, mem, eng, prev_work_t, urgent_hp, 3.5, |t| dist_sq(eng.x, eng.z, t.x, t.z) <= 62.0 * 62.0 || dist_sq(vanguard_tcx, vanguard_tcz, t.x, t.z) <= 46.0 * 46.0) {
                assigned.insert(eng.id);
                if mem.needs_work_order(eng, wt.id, obs.tick, 28) { out_cmds.push(PrioritizedCmd::repair_unit(CommandPriority::TacticalMicro, obs.player_id, vec![eng.id], wt.id, wt.x, wt.z)); }
                continue;
            }
        }
        if try_assign_scrap_or_derrick(obs, mem, eng, engineers.len(), is_home_guard, is_dedicated_medic, has_t2, enemy_near_home, recalled_for_factory, map_diag, home_x, home_z, opp_x, opp_z, vanguard_tcx, vanguard_tcz, has_fwd_tanks, &mut claimed_scrap, &mut derrick_claims, out_cmds) {
            assigned.insert(eng.id); continue;
        }
        if (!has_t2 || obs.tick < 5600) && !is_home_guard && !is_dedicated_medic && !enemy_near_home && !mem.enemy_rush_detected && (has_t2 || recalled_for_factory >= 1 || obs.economy.credits < 1940.0) {
            let (mut pos_fl, mut neg_fl) = (0usize, 0usize);
            for o in engineers.iter().filter(|o| o.id != eng.id).chain(obs.ally_units.iter().filter(|a| a.kind == UnitKind::Engineer)) {
                let cr = (o.x - home_x) * (opp_z - home_z) - (o.z - home_z) * (opp_x - home_x);
                if cr > 110.0 { pos_fl += 1; } else if cr < -110.0 { neg_fl += 1; }
            }
            let (da, slot) = team_role_info(obs);
            let def_fl = if da >= 1 { if slot.is_multiple_of(2) { -1 } else { 1 } } else if eng.id.is_multiple_of(2) { 1 } else { -1 };
            let fl = if pos_fl < neg_fl { 1 } else if neg_fl < pos_fl { -1 } else { def_fl };
            if let Some((fx, fz)) = pick_own_half_fow_frontier(obs, (home_x, home_z), (eng.x, eng.z), fl).or_else(|| pick_own_half_fow_frontier(obs, (home_x, home_z), (eng.x, eng.z), -fl)).or_else(|| pick_own_half_fow_frontier(obs, (home_x, home_z), (eng.x, eng.z), 0)) {
                mem.push_move(obs, out_cmds, CommandPriority::TacticalMicro, eng, fx, fz, 36, 3.2); assigned.insert(eng.id); continue;
            }
        }
        if has_t2 {
            let mr = if is_medic { 62.0 } else { 54.0 };
            if let Some(wt) = pick_medic_tank(obs, mem, eng, prev_work_t, 0.495, 3.0, |t| (dist_sq(eng.x, eng.z, t.x, t.z) <= mr * mr || (!is_home_guard && dist_sq(vanguard_tcx, vanguard_tcz, t.x, t.z) <= 46.0 * 46.0)) && (!is_home_guard || dist_sq(home_x, home_z, t.x, t.z) <= 48.0 * 48.0)) {
                assigned.insert(eng.id);
                if mem.needs_work_order(eng, wt.id, obs.tick, 28) { out_cmds.push(PrioritizedCmd::repair_unit(CommandPriority::TacticalMicro, obs.player_id, vec![eng.id], wt.id, wt.x, wt.z)); }
                continue;
            }
        }
        micro_medic_escort_or_idle(obs, mem, eng, is_home_guard, has_fwd_tanks, home_x, home_z, safe_x, safe_z, vanguard_tcx, vanguard_tcz, &mut assigned, out_cmds);
    }
}
