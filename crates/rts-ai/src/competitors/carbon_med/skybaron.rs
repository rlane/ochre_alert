//! `Playbook::Skybaron`: Helipad-before-Factory gunship packs, air-cavalry rear-Derrick drops
//! (`LoadTransport` / `UnloadTransport`), and `39t`-spotted `48t` Tank cannon closeouts.

use std::collections::BTreeSet;
use rts_sim::types::{BuildingKind, UnitKind, NEUTRAL_ID};
use rts_sim::vars::DefaultStats;
use crate::apm::CommandPriority;
use crate::geo::flank_waypoint;
use crate::observe::{BotObservation, ObservedBuilding, ObservedUnit};

use super::air::{count_enemy_aa_at, pick_safe_heli_hover, try_reload_or_dock_heli};
use super::memory::TacticalMemory;
use super::orders::PrioritizedCmd;
use super::placement::BuildingCounts;
use super::recon::{civ_extra_r, clamp_map, dist_sq, opp_base, pick_exploration_target, step_clamped, vanguard_tank_centroid};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AirliftPhase {
    #[default]
    Idle,
    Boarding,
    Transit,
    Unloading,
}

#[derive(Debug, Clone, Default)]
pub struct AirliftState {
    pub phase: AirliftPhase,
    pub heli_id: Option<u32>,
    pub derrick_id: Option<u32>,
    pub crew_ids: Vec<u32>,
    pub lz: (f32, f32),
    pub phase_deadline: u32,
    pub cooldown_until: u32,
}

impl AirliftState {
    /// Resets the airlift mission and imposes a cooldown before the next drop.
    pub fn reset(&mut self, next_cd: u32) {
        self.phase = AirliftPhase::Idle;
        self.heli_id = None;
        self.derrick_id = None;
        self.crew_ids.clear();
        self.cooldown_until = next_cd;
    }

    /// Returns true if `unit_id` is currently boarding an airlift Helicopter (must not receive other orders).
    pub fn locks_ground_unit(&self, unit_id: u32, tick: u32) -> bool {
        self.phase == AirliftPhase::Boarding && tick < self.phase_deadline && self.crew_ids.contains(&unit_id)
    }
}

/// Chooses the next building for `Playbook::Skybaron`: Barracks -> Helipad -> Factory -> 2nd Helipad/Factory.
pub fn desired_building(obs: &BotObservation<'_>, mem: &TacticalMemory, bc: &BuildingCounts) -> Option<(BuildingKind, f32)> {
    let cost_of = |k: BuildingKind| Some((k, k.credit_cost() as f32));
    if bc.helipads == 0 { return cost_of(BuildingKind::Helipad); }
    if bc.complete_helipads == 0 { return None; }

    let minted_helis = mem.skybaron_helis_minted.len()
        + obs.my_buildings.iter().filter(|b| b.kind == BuildingKind::Helipad).map(|b| b.queue_len).sum::<usize>();
    let my_tanks = obs.my_units.iter().filter(|u| u.kind == UnitKind::Tank).count();

    if bc.factories == 0 {
        return (minted_helis >= 2 || obs.tick >= 3600 || obs.economy.credits >= 1750.0 || mem.recent_enemy_inf >= 10)
            .then(|| (BuildingKind::Factory, BuildingKind::Factory.credit_cost() as f32));
    }
    if bc.complete_factories == 0 { return None; }

    if bc.helipads < 2 && (obs.economy.credits >= 1550.0 || (my_tanks >= 3 && obs.economy.credits >= 1350.0)) {
        return cost_of(BuildingKind::Helipad);
    }
    if bc.factories < 2 && (mem.saving_second_factory || obs.economy.credits >= 2250.0) {
        return cost_of(BuildingKind::Factory);
    }
    if obs.economy.credits >= 2400.0 && bc.barracks < 2 {
        return cost_of(BuildingKind::Barracks);
    }
    None
}

/// Wave launch rule for `Playbook::Skybaron`: commits ground armor earlier under Gunship air cover.
#[allow(clippy::too_many_arguments)]
pub fn should_launch_wave(
    obs: &BotObservation<'_>,
    mem: &TacticalMemory,
    tm_n: usize,
    total_tanks: usize,
    team_tanks: usize,
    total_helis: usize,
    ally_helis: usize,
    team_pwr: usize,
    team_enemy_pwr: usize,
    reserve_tanks: usize,
    committed_heavy: usize,
    est_team_tanks: usize,
    vis_tanks: usize,
    near_cap: bool,
) -> Option<&'static str> {
    if near_cap { return Some("near supply cap"); }
    if obs.tick < mem.base_attack_until || mem.enemy_rush_advancing { return None; }

    let team_helis = total_helis + ally_helis;
    let eff_et = est_team_tanks.max(vis_tanks) + mem.recent_enemy_helis / 2;
    if committed_heavy >= 2 && (reserve_tanks >= 1 || total_helis >= 1) && team_tanks + team_helis >= eff_et && team_pwr >= team_enemy_pwr {
        return Some("reinforcing air-ground strike");
    }

    let min_tanks = if tm_n == 2 { 7 } else { 4 };
    let combined_heavy = team_tanks + (team_helis * 3) / 4;
    let ready = total_tanks >= (if tm_n == 2 { 3 } else { 4 })
        && team_tanks >= min_tanks
        && (team_helis >= tm_n || team_tanks >= min_tanks + 3)
        && combined_heavy >= eff_et + 2 * tm_n
        && team_pwr + 4 >= team_enemy_pwr;
    ready.then_some("air-spotted armor push")
}

/// Finds a safe, unowned distant Oil Derrick and a Tank-passable landing zone `(lx, lz)` beside it.
fn pick_airlift_derrick(obs: &BotObservation<'_>, mem: &TacticalMemory, hx: f32, hz: f32, ox: f32, oz: f32) -> Option<(u32, f32, f32)> {
    obs.oil_derricks.iter()
        .filter(|d| {
            d.team != obs.team_id
                && (!d.is_capturing() || d.garrison_count != obs.team_id)
                && dist_sq(d.x, d.z, hx, hz) > 74.0 * 74.0
                && dist_sq(d.x, d.z, ox, oz) > 46.0 * 46.0
                && count_enemy_aa_at(obs, mem, d.x, d.z, 35.0) == 0
                && !obs.enemy_units.iter().any(|e| e.kind != UnitKind::Engineer && dist_sq(e.x, e.z, d.x, d.z) < 28.0 * 28.0)
                && !obs.my_units.iter().chain(obs.ally_units.iter()).any(|u| u.kind == UnitKind::Engineer && !u.is_docked() && dist_sq(u.x, u.z, d.x, d.z) < 36.0 * 36.0)
        })
        .min_by(|a, b| {
            let sc = |d: &ObservedBuilding| {
                dist_sq(d.x, d.z, hx, hz).sqrt() * 0.45 - if d.team != NEUTRAL_ID { 35.0 } else { 0.0 }
            };
            sc(a).total_cmp(&sc(b))
        })
        .and_then(|d| {
            let (raw_x, raw_z) = step_clamped(obs, d.x, d.z, hx - d.x, hz - d.z, 1.0, 7.2, 7.0);
            let (lx, lz) = obs.find_nearest_fair_passable(UnitKind::Tank, raw_x, raw_z, 8);
            (obs.is_fair_passable(UnitKind::Tank, lx, lz) && dist_sq(lx, lz, d.x, d.z) <= 14.0 * 14.0)
                .then_some((d.id, lx, lz))
        })
}

/// Manages one Air-Cavalry Helicopter loading an Engineer + Infantry and dropping them on a distant Derrick.
fn update_airlift_mission(
    obs: &BotObservation<'_>,
    mem: &mut TacticalMemory,
    helis: &[ObservedUnit],
    hx: f32,
    hz: f32,
    ox: f32,
    oz: f32,
    busy_helis: &mut BTreeSet<u32>,
    out_cmds: &mut Vec<PrioritizedCmd>,
) {
    if mem.airlift.phase != AirliftPhase::Idle {
        let Some(hid) = mem.airlift.heli_id else { mem.airlift.reset(obs.tick + 240); return; };
        let Some(heli) = helis.iter().find(|h| h.id == hid) else { mem.airlift.reset(obs.tick + 300); return; };
        let (lx, lz) = mem.airlift.lz;
        let lz_unsafe = count_enemy_aa_at(obs, mem, lx, lz, 32.0) >= 1
            || obs.enemy_units.iter().any(|e| e.kind == UnitKind::Tank && dist_sq(e.x, e.z, lx, lz) < 25.0 * 25.0)
            || heli.hp < heli.max_hp * 0.45;
        if lz_unsafe && heli.passengers == 0 {
            mem.airlift.reset(obs.tick + 360);
            return;
        }

        match mem.airlift.phase {
            AirliftPhase::Boarding => {
                busy_helis.insert(heli.id);
                if heli.passengers >= 1 {
                    let all_aboard = mem.airlift.crew_ids.iter().all(|&cid| {
                        obs.my_units.iter().find(|u| u.id == cid).is_none_or(|u| u.is_docked())
                    });
                    if all_aboard || obs.tick >= mem.airlift.phase_deadline {
                        mem.airlift.phase = AirliftPhase::Transit;
                        mem.airlift.phase_deadline = obs.tick + 520;
                    }
                } else if obs.tick >= mem.airlift.phase_deadline {
                    mem.airlift.reset(obs.tick + 300);
                }
            }
            AirliftPhase::Transit => {
                busy_helis.insert(heli.id);
                if heli.passengers == 0 || obs.tick >= mem.airlift.phase_deadline {
                    mem.airlift.reset(obs.tick + 360);
                    return;
                }
                if lz_unsafe {
                    let (rx, rz) = clamp_map(obs, hx, hz, 10.0);
                    if dist_sq(heli.x, heli.z, rx, rz) <= 14.0 * 14.0 {
                        out_cmds.push(PrioritizedCmd::unload_transport(obs.player_id, vec![heli.id], true, heli.x, heli.z));
                        mem.airlift.phase = AirliftPhase::Unloading;
                        mem.airlift.phase_deadline = obs.tick + 80;
                    } else {
                        mem.push_move(obs, out_cmds, CommandPriority::CriticalSurvival, heli, rx, rz, 16, 3.0);
                    }
                    return;
                }
                if dist_sq(heli.x, heli.z, lx, lz) <= 11.0 * 11.0 {
                    out_cmds.push(PrioritizedCmd::unload_transport(obs.player_id, vec![heli.id], false, lx, lz));
                    mem.airlift.phase = AirliftPhase::Unloading;
                    mem.airlift.phase_deadline = obs.tick + 90;
                } else {
                    let lat = (lx - hx) * (oz - hz) - (lz - hz) * (ox - hx);
                    let sgn = if lat >= 0.0 { 1.0 } else { -1.0 };
                    let (wx, wz) = if dist_sq(heli.x, heli.z, lx, lz) > 78.0 * 78.0 {
                        let ho_d = dist_sq(hx, hz, lx, lz).sqrt().max(1.0);
                        flank_waypoint(obs, hx, hz, lx, lz, sgn, 0.52, (ho_d * 0.55).clamp(36.0, 95.0))
                    } else {
                        (lx, lz)
                    };
                    mem.push_move(obs, out_cmds, CommandPriority::TacticalMicro, heli, wx, wz, 22, 3.5);
                }
            }
            AirliftPhase::Unloading => {
                busy_helis.insert(heli.id);
                if heli.passengers == 0 || obs.tick >= mem.airlift.phase_deadline {
                    mem.airlift.reset(obs.tick + 560);
                }
            }
            AirliftPhase::Idle => {}
        }
        return;
    }

    if obs.tick < mem.airlift.cooldown_until || obs.tick < mem.base_attack_until || helis.len() < 2 { return; }
    let home_engs: Vec<&ObservedUnit> = obs.my_units.iter()
        .filter(|u| u.kind == UnitKind::Engineer && !u.is_docked() && !u.is_working() && dist_sq(u.x, u.z, hx, hz) < 42.0 * 42.0)
        .collect();
    let total_engs = obs.my_units.iter().filter(|u| u.kind == UnitKind::Engineer).count();
    if total_engs < 3 || home_engs.is_empty() || mem.pending_build.is_some() { return; }

    let Some(carrier) = helis.iter()
        .filter(|h| h.passengers == 0 && !mem.reloading_helis.contains(&h.id) && h.hp >= h.max_hp * 0.82 && dist_sq(h.x, h.z, hx, hz) < 58.0 * 58.0)
        .min_by(|a, b| dist_sq(a.x, a.z, hx, hz).total_cmp(&dist_sq(b.x, b.z, hx, hz)))
    else { return; };

    let Some((did, lx, lz)) = pick_airlift_derrick(obs, mem, hx, hz, ox, oz) else { return; };
    let eng = home_engs[0];
    let mut crew = vec![eng.id];
    for inf in obs.my_units.iter().filter(|u| {
        u.kind == UnitKind::Infantry && !u.is_docked() && !u.is_garrisoned() && !u.is_fortified()
            && Some(u.id) != mem.spotter_id && dist_sq(u.x, u.z, eng.x, eng.z) < 28.0 * 28.0
    }).take(2) {
        crew.push(inf.id);
    }

    busy_helis.insert(carrier.id);
    out_cmds.push(PrioritizedCmd::load_transport(obs.player_id, crew.clone(), carrier.id));
    mem.airlift = AirliftState {
        phase: AirliftPhase::Boarding,
        heli_id: Some(carrier.id),
        derrick_id: Some(did),
        crew_ids: crew,
        lz: (lx, lz),
        phase_deadline: obs.tick + 190,
        cooldown_until: obs.tick + 560,
    };
}

/// Coordinates Gunship pack strikes, air-cavalry Derrick drops, and `39t` AWACS spotting for `Skybaron`.
pub fn micro_skybaron_helis(obs: &BotObservation<'_>, mem: &mut TacticalMemory, out_cmds: &mut Vec<PrioritizedCmd>) {
    for pad in &obs.my_buildings {
        if pad.kind == BuildingKind::Helipad && pad.is_complete() && pad.is_repairing_unit() {
            let enemy_close = obs.enemy_units.iter().any(|e| e.kind != UnitKind::Engineer && dist_sq(e.x, e.z, pad.x, pad.z) < 24.0 * 24.0);
            if pad.hp < pad.max_hp * 0.42 || (pad.hp < pad.max_hp * 0.70 && enemy_close) {
                out_cmds.push(PrioritizedCmd::eject_docked(obs.player_id, pad.id));
            }
        }
    }

    let helis: Vec<ObservedUnit> = obs.my_units.iter().copied().filter(|u| u.kind == UnitKind::Helicopter && !u.is_docked()).collect();
    if helis.is_empty() {
        if mem.airlift.phase != AirliftPhase::Idle { mem.airlift.reset(obs.tick + 240); }
        return;
    }

    let (home_x, home_z) = mem.home(obs);
    let (opp_x, opp_z) = opp_base(obs, home_x, home_z);
    let mut busy_helis = BTreeSet::new();
    update_airlift_mission(obs, mem, &helis, home_x, home_z, opp_x, opp_z, &mut busy_helis, out_cmds);

    let friendly_pads: Vec<&ObservedBuilding> = obs.my_buildings.iter().chain(obs.ally_buildings.iter())
        .filter(|b| b.kind == BuildingKind::Helipad && b.is_complete()).collect();
    let mut claimed_hover_pts = Vec::new();
    let attacking_tanks: Vec<ObservedUnit> = obs.my_units.iter().copied().filter(|u| u.kind == UnitKind::Tank && mem.is_attacker(u.id))
        .chain(obs.ally_units.iter().copied().filter(|a| a.kind == UnitKind::Tank && dist_sq(a.x, a.z, home_x, home_z) > 60.0 * 60.0))
        .collect();
    let staging_tanks: Vec<ObservedUnit> = obs.my_units.iter().copied().filter(|u| u.kind == UnitKind::Tank && !u.is_docked()).collect();
    let ready_gunships = helis.iter().filter(|h| !busy_helis.contains(&h.id) && !mem.reloading_helis.contains(&h.id) && h.rocket_count >= 2 && h.hp >= h.max_hp * 0.55).count();
    let heavy_enemy_aa = mem.recent_enemy_inf >= 7 || obs.tick >= 4400;

    for heli in &helis {
        if busy_helis.contains(&heli.id) { continue; }
        let close_aa_cnt = obs.enemy_units.iter().filter(|e| {
            (e.kind == UnitKind::Infantry && (e.is_fortified() || (!e.is_moving() && !e.is_fortifying())) && dist_sq(e.x, e.z, heli.x, heli.z) < 32.4 * 32.4)
                || (e.kind == UnitKind::Helicopter && e.rocket_count > 0 && dist_sq(e.x, e.z, heli.x, heli.z) < 30.8 * 30.8)
        }).count() + mem.contested_civ_buildings.keys().filter(|&&cid| {
            obs.civilian_buildings.iter().any(|c| c.id == cid && dist_sq(c.x, c.z, heli.x, heli.z) < (32.4 + civ_extra_r(c)).powi(2))
        }).count();

        if try_reload_or_dock_heli(obs, mem, heli, &friendly_pads, close_aa_cnt, out_cmds) { continue; }

        let aa_danger = close_aa_cnt >= 1;
        let best_unit = obs.enemy_units.iter().filter(|e| {
            !(e.kind == UnitKind::Helicopter && heli.rocket_count == 0)
                && (matches!(e.kind, UnitKind::Helicopter | UnitKind::Tank | UnitKind::Engineer)
                    || (e.kind == UnitKind::Infantry && (e.is_moving() || e.is_fortifying()))
                    || dist_sq(e.x, e.z, home_x, home_z) < 54.0 * 54.0)
        }).min_by(|a, b| {
            let sc = |e: &ObservedUnit| {
                let aa_near = count_enemy_aa_at(obs, mem, e.x, e.z, 32.5) as f32;
                let kind_bias = match e.kind {
                    UnitKind::Helicopter => -38.0,
                    UnitKind::Engineer => -24.0,
                    UnitKind::Tank => -18.0,
                    UnitKind::Infantry => 14.0,
                };
                dist_sq(heli.x, heli.z, e.x, e.z).sqrt() * 0.55 + (e.hp / e.max_hp.max(1.0)) * 20.0 + aa_near * 34.0 + kind_bias
            };
            sc(a).total_cmp(&sc(b))
        });

        if let Some((tid, tx, tz, standoff, cd)) = best_unit.map(|t| {
            let st = if matches!(t.kind, UnitKind::Infantry | UnitKind::Engineer) || heli.rocket_count == 0 { 21.8 } else { 27.6 };
            (t.id, t.x, t.z, st, 22u32)
        }).or_else(|| {
            obs.enemy_buildings.iter().filter(|b| b.kind.is_production() && (!heavy_enemy_aa || ready_gunships >= 3 || !attacking_tanks.is_empty()))
                .min_by(|a, b| {
                    let sc = |eb: &ObservedBuilding| dist_sq(heli.x, heli.z, eb.x, eb.z).sqrt() * 0.6 + (eb.hp / eb.max_hp.max(1.0)) * 30.0 + count_enemy_aa_at(obs, mem, eb.x, eb.z, 32.5) as f32 * 28.0;
                    sc(a).total_cmp(&sc(b))
                })
                .map(|b| (b.id, b.x, b.z, if heli.rocket_count > 0 { 27.6 } else { 21.8 }, 28u32))
        }) {
            if best_unit.is_some_and(|t| t.kind == UnitKind::Helicopter) && heli.rocket_count > 0 && close_aa_cnt == 0 {
                if mem.needs_attack_order(heli, tid, obs.tick, 20) {
                    out_cmds.push(PrioritizedCmd::attack(CommandPriority::TacticalMicro, obs.player_id, vec![heli.id], tid, tx, tz));
                }
                continue;
            }
            let (hx, hz) = pick_safe_heli_hover(obs, mem, heli, tx, tz, standoff, home_x, home_z, &claimed_hover_pts);
            let (mx, mz) = ((heli.x + hx) * 0.5, (heli.z + hz) * 0.5);
            let aa_hover = count_enemy_aa_at(obs, mem, hx, hz, 32.6);
            let path_aa = dist_sq(heli.x, heli.z, hx, hz) > 14.0 * 14.0 && count_enemy_aa_at(obs, mem, mx, mz, 29.5) >= 1;
            if aa_hover >= 1 || path_aa {
                let (ax, az) = pick_safe_heli_hover(obs, mem, heli, tx, tz, 36.4, home_x, home_z, &claimed_hover_pts);
                claimed_hover_pts.push((ax, az));
                let prio = if aa_danger { CommandPriority::CriticalSurvival } else { CommandPriority::TacticalMicro };
                mem.push_move(obs, out_cmds, prio, heli, ax, az, 16, 2.5);
            } else if aa_danger {
                claimed_hover_pts.push((hx, hz));
                mem.push_move(obs, out_cmds, CommandPriority::TacticalMicro, heli, hx, hz, 16, 2.3);
            } else if mem.needs_attack_order(heli, tid, obs.tick, cd) {
                out_cmds.push(PrioritizedCmd::attack(CommandPriority::TacticalMicro, obs.player_id, vec![heli.id], tid, tx, tz));
            }
            continue;
        }

        if aa_danger {
            let (sx, sz) = pick_safe_heli_hover(obs, mem, heli, home_x, home_z, 15.0, home_x, home_z, &claimed_hover_pts);
            mem.push_move(obs, out_cmds, CommandPriority::CriticalSurvival, heli, sx, sz, 12, 2.5);
            continue;
        }

        let raid_derrick = obs.oil_derricks.iter()
            .filter(|d| d.team != obs.team_id && dist_sq(d.x, d.z, opp_x, opp_z) > 44.0 * 44.0 && count_enemy_aa_at(obs, mem, d.x, d.z, 33.5) == 0)
            .min_by(|a, b| {
                let sc = |d: &ObservedBuilding| {
                    let enemy_half = if dist_sq(d.x, d.z, opp_x, opp_z) <= dist_sq(d.x, d.z, home_x, home_z) * 1.15 { -45.0 } else { 0.0 };
                    dist_sq(heli.x, heli.z, d.x, d.z).sqrt() * 0.65 + enemy_half - if d.team != NEUTRAL_ID { 45.0 } else { 0.0 }
                };
                sc(a).total_cmp(&sc(b))
            });
        let (sx, sz) = if !attacking_tanks.is_empty() {
            let ids: Vec<u32> = attacking_tanks.iter().map(|t| t.id).collect();
            let (ox, oz) = pick_exploration_target(obs, home_x, home_z, &mem.remembered_enemy_buildings, mem.scout_phase, true);
            let (tcx, tcz) = vanguard_tank_centroid(&attacking_tanks, &ids, ox, oz, home_x, home_z);
            let (awx, awz) = step_clamped(obs, tcx, tcz, ox - tcx, oz - tcz, 1.0, 12.5, 8.0);
            pick_safe_heli_hover(obs, mem, heli, awx, awz, 8.0, home_x, home_z, &claimed_hover_pts)
        } else if let Some(d) = raid_derrick.filter(|_| ready_gunships >= 2 || !heavy_enemy_aa) {
            pick_safe_heli_hover(obs, mem, heli, d.x, d.z, 22.5, home_x, home_z, &claimed_hover_pts)
        } else if heavy_enemy_aa && !staging_tanks.is_empty() && ready_gunships < 3 {
            let ids: Vec<u32> = staging_tanks.iter().map(|t| t.id).collect();
            let (tcx, tcz) = vanguard_tank_centroid(&staging_tanks, &ids, opp_x, opp_z, home_x, home_z);
            pick_safe_heli_hover(obs, mem, heli, tcx, tcz, 10.0, home_x, home_z, &claimed_hover_pts)
        } else {
            let sgn = if (obs.player_id + (heli.id as u8)).is_multiple_of(2) { 1.0 } else { -1.0 };
            flank_waypoint(obs, home_x, home_z, opp_x, opp_z, sgn, 0.64, 72.0)
        };
        claimed_hover_pts.push((sx, sz));
        mem.push_move(obs, out_cmds, CommandPriority::ArmyMovement, heli, sx, sz, 28, 4.0);
    }
}
