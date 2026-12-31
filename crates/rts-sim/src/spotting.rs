//! Multi-spotter latency, localization error, capacity limits, and bracketing for indirect fire.
//!
//! Only `TankCannon` and `Bazooka` use spotted fire. Direct-sight targets and other weapons bypass
//! this system entirely.

use std::collections::BTreeMap;
use std::f32::consts::TAU;

use serde::{Deserialize, Serialize};

use crate::combat::{det_signed, det_unit};
use crate::fow::FowSystem;
use crate::soa::{BuildingStore, UnitStore};
use crate::spatial::SpatialHash;
use crate::terrain::TerrainGrid;
use crate::types::{
    is_pos_in_smoke, BuildingKind, ProjectileKind, SmokeCloud, UnitKind, BLDG_FLAG_ALIVE,
    MAX_TEAMS, SIM_TICK_DT, UNIT_FLAG_ALIVE, UNIT_FLAG_DOCKED, UNIT_FLAG_FORTIFIED,
    UNIT_FLAG_GARRISONED, UNIT_FLAG_MOVING, UNIT_FLAG_STEALTH,
};
use crate::vars::{ticks, GameVars};

/// Extra range slack scanned around a shooter to keep stale-position spotted targets visible.
pub const MAX_SPOT_DRIFT: f32 = 8.0;

/// Maximum ticks after last direct sight during which a direct->spotted handoff stays warm.
pub const WARM_HANDOFF_TICKS: u32 = 30;

const LAY_SALT_R1: u32 = 0x5907_1A01;
const LAY_SALT_R2: u32 = 0x5907_1A02;
const LAY_SALT_THETA: u32 = 0x5907_1A03;
const BIAS_SALT_R1: u32 = 0x5907_B101;
const BIAS_SALT_R2: u32 = 0x5907_B102;
const BIAS_SALT_THETA: u32 = 0x5907_B103;
const VEL_SALT_ANG: u32 = 0x5907_C201;
const VEL_SALT_SPD: u32 = 0x5907_C202;
const ACQ_SALT: u32 = 0x5907_D301;

/// A single coordinate callout produced by spotters at `obs_tick`, usable at `deliver_tick`.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct SpotReport {
    pub obs_tick: u32,
    pub deliver_tick: u32,
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub vx: f32,
    pub vz: f32,
    pub error_radius: f32,
}

/// Per-`(team, enemy entity)` spotting track.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SpotTrack {
    pub target_id: u32,
    pub is_building: bool,
    /// Assigned friendly spotters (`spotters[0]` is primary, rest are fusion spotters).
    pub spotters: Vec<u32>,
    /// Monotonic counter used to seed deterministic per-report noise.
    pub report_seq: u32,
    /// Last tick the team had live vision of this target.
    pub last_seen_tick: u32,
    /// Next tick spotters will sample a new pending report.
    pub next_sample_tick: u32,
    /// Latest report delivered to the team net (`None` during initial call-in delay).
    pub active: Option<SpotReport>,
    /// In-transit report waiting for `deliver_tick` to arrive.
    pub pending: Option<SpotReport>,
    /// Current correlated target localization bias `(x, z)` in world tiles.
    pub bias_x: f32,
    pub bias_z: f32,
    /// Last tick bracketing refined this track's shared bias.
    pub last_track_bracket_tick: u32,
}

/// Demand emitted by a shooter during parallel target acquisition.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SpotDemand {
    pub target_id: u32,
    pub is_building: bool,
    pub is_ordered: bool,
    pub is_priority: bool,
    pub warm_handoff: bool,
    pub in_range: bool,
}

/// Per-team spotting tracks kept sorted by `target_id` for O(log K) lookup and determinism.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SpottingSystem {
    pub teams: Vec<Vec<SpotTrack>>,
}

#[derive(Debug, Clone, Copy)]
struct SpotterCandidate {
    id: u32,
    target_cap: u8,
    bracket_cap: u8,
    error_sigma: f32,
    latency_mult: f32,
    angle: f32,
}

#[derive(Debug, Default)]
struct TargetDemand {
    is_building: bool,
    is_ordered: bool,
    is_priority: bool,
    warm_handoff: bool,
    in_range: bool,
    requesters: Vec<(usize, u32, bool, bool, bool)>, // (shooter_idx, shooter_id, is_ordered, is_tank, in_range)
}

#[derive(Debug, Clone, Copy)]
struct TargetInfo {
    x: f32,
    y: f32,
    z: f32,
    vx: f32,
    vz: f32,
    flags: u32,
    reveal_timer: f32,
    half_extent: f32,
    is_building: bool,
}

/// Draws a deterministic center-weighted offset `(x, z)` inside a disk of radius `radius`.
#[inline]
fn det_disk_offset(
    seed_a: u32,
    seed_b: u32,
    radius: f32,
    salt_r1: u32,
    salt_r2: u32,
    salt_theta: u32,
) -> (f32, f32) {
    if radius <= 1e-5 {
        return (0.0, 0.0);
    }
    let r_norm = 0.5 * (det_unit(seed_a, seed_b ^ salt_r1) + det_unit(seed_a, seed_b ^ salt_r2));
    let theta = det_unit(seed_a, seed_b ^ salt_theta) * TAU;
    let r = r_norm * radius;
    (theta.cos() * r, theta.sin() * r)
}

/// Initial deterministic per-shooter indirect lay error offset for `(shooter_id, target_id)`.
pub(crate) fn initial_lay_bias(
    vars: &GameVars,
    shooter_id: u32,
    target_id: u32,
    dist: f32,
    range: f32,
    in_smoke: bool,
) -> (f32, f32) {
    let sp = &vars.spotting;
    let dist_share = (dist / range.max(1.0)).clamp(sp.near_error_share, 1.0);
    let smoke_mult = if in_smoke {
        sp.shooter_in_smoke_error_mult
    } else {
        1.0
    };
    let radius = sp.base_lay_error * dist_share * smoke_mult;
    det_disk_offset(
        shooter_id,
        target_id,
        radius,
        LAY_SALT_R1,
        LAY_SALT_R2,
        LAY_SALT_THETA,
    )
}

/// Computes the shooter's effective indirect spread multiplier given `bracket_steps` and smoke.
#[inline]
pub(crate) fn spotted_spread_mult(vars: &GameVars, bracket_steps: u8, in_smoke: bool) -> f32 {
    let sp = &vars.spotting;
    let max_s = sp.bracket_max_steps.max(1) as f32;
    let t = (bracket_steps as f32 / max_s).clamp(0.0, 1.0);
    let base = sp.spread_mult + (sp.spread_mult_bracketed - sp.spread_mult) * t;
    if in_smoke {
        base * sp.shooter_in_smoke_error_mult
    } else {
        base
    }
}

/// Extrapolates a delivered report's position forward by clamped staleness.
#[inline]
pub(crate) fn extrapolate_report(vars: &GameVars, report: &SpotReport, tick: u32) -> (f32, f32) {
    let staleness = (tick.saturating_sub(report.obs_tick) as f32 * SIM_TICK_DT)
        .min(vars.spotting.max_extrap_sec);
    (
        report.x + report.vx * staleness,
        report.z + report.vz * staleness,
    )
}

impl SpottingSystem {
    pub fn new(team_count: u8) -> Self {
        let tc = (team_count as usize).clamp(1, MAX_TEAMS);
        Self {
            teams: vec![Vec::new(); tc],
        }
    }

    pub fn is_empty(&self) -> bool {
        self.teams.iter().all(Vec::is_empty)
    }

    #[inline]
    pub fn active_report(&self, team: u8, target_id: u32) -> Option<&SpotReport> {
        let tracks = self.teams.get(team as usize)?;
        let idx = tracks
            .binary_search_by_key(&target_id, |t| t.target_id)
            .ok()?;
        tracks[idx].active.as_ref()
    }

    #[inline]
    pub fn track(&self, team: u8, target_id: u32) -> Option<&SpotTrack> {
        let tracks = self.teams.get(team as usize)?;
        let idx = tracks
            .binary_search_by_key(&target_id, |t| t.target_id)
            .ok()?;
        Some(&tracks[idx])
    }

    #[inline]
    fn track_mut(&mut self, team: u8, target_id: u32) -> Option<&mut SpotTrack> {
        let tracks = self.teams.get_mut(team as usize)?;
        let idx = tracks
            .binary_search_by_key(&target_id, |t| t.target_id)
            .ok()?;
        Some(&mut tracks[idx])
    }

    #[inline]
    fn ensure_track(
        &mut self,
        team: usize,
        target_id: u32,
        is_building: bool,
        tick: u32,
    ) -> (usize, bool) {
        let tracks = &mut self.teams[team];
        match tracks.binary_search_by_key(&target_id, |t| t.target_id) {
            Ok(idx) => (idx, false),
            Err(idx) => {
                tracks.insert(
                    idx,
                    SpotTrack {
                        target_id,
                        is_building,
                        spotters: Vec::new(),
                        report_seq: 0,
                        last_seen_tick: tick,
                        next_sample_tick: tick,
                        active: None,
                        pending: None,
                        bias_x: 0.0,
                        bias_z: 0.0,
                        last_track_bracket_tick: 0,
                    },
                );
                (idx, true)
            }
        }
    }

    /// True if `team` has a track for `target_id` with an assigned spotter delivering or holding a report.
    #[inline]
    pub fn has_spot_coverage(&self, team: u8, target_id: u32) -> bool {
        self.track(team, target_id)
            .is_some_and(|t| !t.spotters.is_empty() && (t.active.is_some() || t.pending.is_some()))
    }

    /// Promotes any in-transit report whose `deliver_tick <= tick` into `active`.
    pub fn promote_ready(&mut self, tick: u32) {
        for tracks in &mut self.teams {
            for track in tracks {
                if let Some(pending) = track.pending {
                    if pending.deliver_tick <= tick {
                        track.active = Some(pending);
                        track.pending = None;
                    }
                }
            }
        }
    }

    /// Advances spotting assignments, delivers mature reports, samples new reports,
    /// and validates/resets per-shooter bracketing state.
    #[allow(clippy::too_many_arguments)]
    pub fn step(
        &mut self,
        vars: &GameVars,
        tick: u32,
        team_count: u8,
        fow: &FowSystem,
        terrain: &TerrainGrid,
        spatial: &SpatialHash,
        units: &mut UnitStore,
        buildings: &BuildingStore,
        smoke_clouds: &[SmokeCloud],
        demands_per_unit: &[Vec<SpotDemand>],
    ) {
        let tc = (team_count as usize).clamp(1, MAX_TEAMS);
        if self.teams.len() < tc {
            self.teams.resize_with(tc, Vec::new);
        }

        let sp = &vars.spotting;
        let grace_ticks = u32::from(ticks(sp.memory_grace));
        let shooter_reset_sq = sp.shooter_move_reset_dist * sp.shooter_move_reset_dist;
        let target_reset_sq = sp.bracket_reset_dist * sp.bracket_reset_dist;

        // 1. Validate & reset per-shooter indirect lay / bracketing state.
        let mut teams_needing_reassign = [false; MAX_TEAMS];
        for i in 0..units.len() {
            let tid = units.spot_target_id[i];
            if tid == 0 {
                if units.bracket_spotter_id[i] != 0 {
                    units.bracket_spotter_id[i] = 0;
                }
                continue;
            }
            let flags = units.flags[i];
            let team = units.team[i];
            if (flags & UNIT_FLAG_ALIVE) == 0
                || (flags & UNIT_FLAG_DOCKED) != 0
                || (team as usize) >= tc
            {
                clear_shooter_spot(units, i);
                continue;
            }
            let Some(tinfo) = lookup_target(tid, team, fow, units, buildings) else {
                let alive = units.index_of(tid).is_some_and(|ui| {
                    (units.flags[ui] & UNIT_FLAG_ALIVE) != 0
                        && (units.flags[ui] & UNIT_FLAG_DOCKED) == 0
                }) || buildings
                    .index_of(tid)
                    .is_some_and(|bi| (buildings.flags[bi] & BLDG_FLAG_ALIVE) != 0);
                if alive && self.track(team, tid).is_some() {
                    units.bracket_spotter_id[i] = 0;
                } else {
                    clear_shooter_spot(units, i);
                }
                continue;
            };
            // Check movement reset conditions for bracketing.
            let sdx = units.pos_x[i] - units.shooter_anchor_x[i];
            let sdz = units.pos_z[i] - units.shooter_anchor_z[i];
            let tdx = tinfo.x - units.bracket_anchor_x[i];
            let tdz = tinfo.z - units.bracket_anchor_z[i];
            if sdx * sdx + sdz * sdz > shooter_reset_sq || tdx * tdx + tdz * tdz > target_reset_sq {
                units.bracket_steps[i] = 0;
                units.shooter_anchor_x[i] = units.pos_x[i];
                units.shooter_anchor_z[i] = units.pos_z[i];
                units.bracket_anchor_x[i] = tinfo.x;
                units.bracket_anchor_z[i] = tinfo.z;
                let dist = (tinfo.x - units.pos_x[i]).hypot(tinfo.z - units.pos_z[i]);
                let kind = UnitKind::from_u8(units.kind[i]).unwrap_or(UnitKind::Tank);
                let range = match kind {
                    UnitKind::Tank => vars.weapons.tank_cannon.range,
                    _ => vars.weapons.bazooka.range,
                } * vars.reach_mult(units, i, buildings)
                    * vars.fog.range_mult(kind, units.pos_y[i]);
                let in_smoke = !units.is_airborne(i)
                    && is_pos_in_smoke(smoke_clouds, units.pos_x[i], units.pos_z[i]);
                let (bx, bz) = initial_lay_bias(
                    vars,
                    units.ids[i].wrapping_add(tick),
                    tid,
                    dist,
                    range,
                    in_smoke,
                );
                units.lay_bias_x[i] = bx;
                units.lay_bias_z[i] = bz;
            }
            // Validate assigned fire-direction spotter.
            let bsid = units.bracket_spotter_id[i];
            if bsid != 0
                && spotter_candidate(
                    vars,
                    fow,
                    terrain,
                    units,
                    buildings,
                    smoke_clouds,
                    team,
                    bsid,
                    &tinfo,
                )
                .is_none()
            {
                units.bracket_spotter_id[i] = 0;
                teams_needing_reassign[team as usize] = true;
            }
        }

        // 2. Group demands per team (BTreeMap ensures deterministic order across threads).
        let mut team_demands: Vec<BTreeMap<u32, TargetDemand>> =
            (0..tc).map(|_| BTreeMap::new()).collect();
        let demand_len = demands_per_unit.len().min(units.len());
        for (i, unit_demands) in demands_per_unit.iter().enumerate().take(demand_len) {
            if unit_demands.is_empty() {
                continue;
            }
            let flags = units.flags[i];
            if (flags & UNIT_FLAG_ALIVE) == 0 || (flags & UNIT_FLAG_DOCKED) != 0 {
                continue;
            }
            let team = units.team[i] as usize;
            if team >= tc {
                continue;
            }
            let sid = units.ids[i];
            let is_tank = units.kind[i] == UnitKind::Tank as u8;
            for d in unit_demands {
                let entry = team_demands[team].entry(d.target_id).or_default();
                entry.is_building = d.is_building;
                entry.is_ordered |= d.is_ordered;
                entry.is_priority |= d.is_priority;
                entry.warm_handoff |= d.warm_handoff;
                entry.in_range |= d.in_range;
                if let Some(existing) = entry.requesters.iter_mut().find(|r| r.0 == i) {
                    existing.2 |= d.is_ordered;
                    existing.4 |= d.in_range;
                } else {
                    entry
                        .requesters
                        .push((i, sid, d.is_ordered, is_tank, d.in_range));
                }
            }
        }

        let max_unit_search = vars
            .units
            .helicopter
            .vision
            .max(vars.units.tank.vision * 1.5 + 10.0)
            .max(vars.units.infantry.vision * 1.5 + 10.0)
            + 12.0;
        let max_bldg_search = vars
            .buildings
            .helipad
            .vision
            .max(vars.buildings.barracks.vision)
            .max(vars.buildings.factory.vision)
            .max(vars.buildings.civilian_tower.vision)
            .max(vars.buildings.oil_derrick.vision)
            + 6.0;

        // 3. Per-team track lifecycle, 3-pass assignment, and report sampling.
        for (team_idx, demands) in team_demands.iter().enumerate().take(tc) {
            let team = team_idx as u8;

            // Prune dead / expired tracks, update last_seen_tick, and promote mature pending reports.
            let mut spotter_lost = false;
            {
                let tracks = &mut self.teams[team_idx];
                tracks.retain_mut(|track| {
                    let Some(tinfo) = lookup_target(track.target_id, team, fow, units, buildings)
                    else {
                        let alive = if track.is_building {
                            buildings
                                .index_of(track.target_id)
                                .is_some_and(|bi| (buildings.flags[bi] & BLDG_FLAG_ALIVE) != 0)
                        } else {
                            units.index_of(track.target_id).is_some_and(|ui| {
                                (units.flags[ui] & UNIT_FLAG_ALIVE) != 0
                                    && (units.flags[ui] & UNIT_FLAG_DOCKED) == 0
                            })
                        };
                        if !alive || tick.saturating_sub(track.last_seen_tick) > grace_ticks {
                            return false;
                        }
                        // Target temporarily left team FoW: drop active spotters & in-flight report,
                        // keep track warm for flicker grace.
                        track.spotters.clear();
                        track.pending = None;
                        if track
                            .active
                            .is_some_and(|r| tick.saturating_sub(r.obs_tick) > grace_ticks)
                        {
                            track.active = None;
                        }
                        return true;
                    };

                    if !demands.contains_key(&track.target_id) {
                        track.spotters.clear();
                        track.pending = None;
                        if track
                            .active
                            .is_some_and(|r| tick.saturating_sub(r.obs_tick) > grace_ticks)
                        {
                            track.active = None;
                        }
                        if tick.saturating_sub(track.last_seen_tick) > grace_ticks {
                            return false;
                        }
                    } else {
                        track.last_seen_tick = tick;
                        if let Some(pending) = track.pending {
                            if pending.deliver_tick <= tick {
                                track.active = Some(pending);
                                track.pending = None;
                            }
                        }
                        if track.spotters.iter().any(|&sid| {
                            spotter_candidate(
                                vars,
                                fow,
                                terrain,
                                units,
                                buildings,
                                smoke_clouds,
                                team,
                                sid,
                                &tinfo,
                            )
                            .is_none()
                        }) {
                            spotter_lost = true;
                        }
                    }
                    true
                });
            }

            // Ensure tracks exist for all demanded targets and check whether immediate assignment is needed.
            let mut any_new_track = false;
            for (&target_id, demand) in demands {
                let (_, was_new) = self.ensure_track(team_idx, target_id, demand.is_building, tick);
                any_new_track |= was_new;
            }
            let need_assign = teams_needing_reassign[team_idx]
                || spotter_lost
                || any_new_track
                || (tick + u32::from(team)).is_multiple_of(5);

            // Track how many targets each primary spotter is currently carrying for cadence load.
            let mut primary_target_load: BTreeMap<u32, u8> = BTreeMap::new();

            if need_assign && !demands.is_empty() {
                // Collect candidate observing spotters for each demanded target.
                let mut candidates_by_target: BTreeMap<u32, Vec<SpotterCandidate>> =
                    BTreeMap::new();
                for (&target_id, _demand) in demands {
                    let Some(tinfo) = lookup_target(target_id, team, fow, units, buildings) else {
                        continue;
                    };
                    let mut cands = collect_spotter_candidates(
                        vars,
                        fow,
                        terrain,
                        spatial,
                        units,
                        buildings,
                        smoke_clouds,
                        team,
                        &tinfo,
                        max_unit_search,
                        max_bldg_search,
                    );
                    cands.sort_by_key(|c| c.id);
                    candidates_by_target.insert(target_id, cands);
                }

                // Deterministic target priority order:
                // (in_range DESC, is_ordered DESC, requester_count DESC, is_priority DESC, target_id ASC)
                let mut target_order: Vec<u32> = demands.keys().copied().collect();
                target_order.sort_by(|a, b| {
                    let da = &demands[a];
                    let db = &demands[b];
                    db.in_range
                        .cmp(&da.in_range)
                        .then_with(|| db.is_ordered.cmp(&da.is_ordered))
                        .then_with(|| db.requesters.len().cmp(&da.requesters.len()))
                        .then_with(|| db.is_priority.cmp(&da.is_priority))
                        .then_with(|| a.cmp(b))
                });

                let mut used_targets: BTreeMap<u32, u8> = BTreeMap::new();
                let mut used_brackets: BTreeMap<u32, u8> = BTreeMap::new();

                // Pass 1: Primary target coverage (one spotter per demanded target up to C_t).
                for &target_id in &target_order {
                    let idx = self.teams[team_idx]
                        .binary_search_by_key(&target_id, |t| t.target_id)
                        .expect("track ensured");
                    let prev_primary = self.teams[team_idx][idx].spotters.first().copied();
                    let Some(cands) = candidates_by_target.get(&target_id) else {
                        self.teams[team_idx][idx].spotters.clear();
                        self.teams[team_idx][idx].pending = None;
                        continue;
                    };

                    let kept = prev_primary.and_then(|pid| {
                        cands.iter().copied().find(|c| {
                            c.id == pid
                                && used_targets.get(&c.id).copied().unwrap_or(0) < c.target_cap
                        })
                    });

                    let chosen = kept.or_else(|| {
                        cands
                            .iter()
                            .copied()
                            .filter(|c| {
                                used_targets.get(&c.id).copied().unwrap_or(0) < c.target_cap
                            })
                            .min_by(|a, b| {
                                let la = used_targets.get(&a.id).copied().unwrap_or(0) as f32;
                                let lb = used_targets.get(&b.id).copied().unwrap_or(0) as f32;
                                let ca = a.error_sigma * (1.0 + 0.25 * la);
                                let cb = b.error_sigma * (1.0 + 0.25 * lb);
                                ca.total_cmp(&cb).then_with(|| a.id.cmp(&b.id))
                            })
                    });

                    let track = &mut self.teams[team_idx][idx];
                    track.spotters.clear();
                    if let Some(c) = chosen {
                        track.spotters.push(c.id);
                        *used_targets.entry(c.id).or_default() += 1;
                    } else {
                        track.pending = None;
                    }
                }

                // Pass 1b: 1-hop augmenting swap for any uncovered target whose candidate spotter
                // currently covers another target that has a spare alternative spotter.
                let has_spare_cap = candidates_by_target
                    .values()
                    .flatten()
                    .any(|c| used_targets.get(&c.id).copied().unwrap_or(0) < c.target_cap);
                if has_spare_cap {
                    let mut primary_of: BTreeMap<u32, Vec<usize>> = BTreeMap::new();
                    for &tid in &target_order {
                        let idx = self.teams[team_idx]
                            .binary_search_by_key(&tid, |t| t.target_id)
                            .expect("track ensured");
                        if let Some(&pid) = self.teams[team_idx][idx].spotters.first() {
                            primary_of.entry(pid).or_default().push(idx);
                        }
                    }
                    let mut swap_done = true;
                    while swap_done {
                        swap_done = false;
                        for &t_un in &target_order {
                            let un_idx = self.teams[team_idx]
                                .binary_search_by_key(&t_un, |t| t.target_id)
                                .expect("track ensured");
                            if !self.teams[team_idx][un_idx].spotters.is_empty() {
                                continue;
                            }
                            let Some(un_cands) = candidates_by_target.get(&t_un) else {
                                continue;
                            };
                            let mut found: Option<(u32, usize, u32)> = None;
                            'search: for cand in un_cands {
                                let Some(owned) = primary_of.get(&cand.id) else {
                                    continue;
                                };
                                for &prev_idx in owned {
                                    let t_prev = self.teams[team_idx][prev_idx].target_id;
                                    let Some(prev_cands) = candidates_by_target.get(&t_prev) else {
                                        continue;
                                    };
                                    if let Some(alt) = prev_cands.iter().find(|c2| {
                                        c2.id != cand.id
                                            && used_targets.get(&c2.id).copied().unwrap_or(0)
                                                < c2.target_cap
                                    }) {
                                        found = Some((cand.id, prev_idx, alt.id));
                                        break 'search;
                                    }
                                }
                            }
                            if let Some((s_id, prev_idx, s2_id)) = found {
                                self.teams[team_idx][prev_idx].spotters[0] = s2_id;
                                self.teams[team_idx][un_idx].spotters.push(s_id);
                                *used_targets.entry(s2_id).or_default() += 1;
                                if let Some(list) = primary_of.get_mut(&s_id) {
                                    list.retain(|&idx| idx != prev_idx);
                                    list.push(un_idx);
                                }
                                primary_of.entry(s2_id).or_default().push(prev_idx);
                                swap_done = true;
                            }
                        }
                    }
                }

                // Pass 2: Multi-spotter fusion (spare target slots up to max_fusion_spotters).
                let max_fusion = usize::from(sp.max_fusion_spotters.max(1));
                for &target_id in &target_order {
                    let idx = self.teams[team_idx]
                        .binary_search_by_key(&target_id, |t| t.target_id)
                        .expect("track ensured");
                    if self.teams[team_idx][idx].spotters.is_empty() {
                        continue;
                    }
                    let Some(cands) = candidates_by_target.get(&target_id) else {
                        continue;
                    };
                    while self.teams[team_idx][idx].spotters.len() < max_fusion {
                        let existing_angles: Vec<f32> = self.teams[team_idx][idx]
                            .spotters
                            .iter()
                            .filter_map(|&eid| cands.iter().find(|c| c.id == eid).map(|c| c.angle))
                            .collect();
                        let best_extra = cands
                            .iter()
                            .copied()
                            .filter(|c| {
                                !self.teams[team_idx][idx].spotters.contains(&c.id)
                                    && used_targets.get(&c.id).copied().unwrap_or(0) < c.target_cap
                            })
                            .max_by(|a, b| {
                                let score = |c: &SpotterCandidate| {
                                    let max_sin = existing_angles
                                        .iter()
                                        .map(|&ang| (c.angle - ang).sin().abs())
                                        .fold(0.0_f32, f32::max);
                                    (1.0 + sp.triangulation_bonus * max_sin)
                                        / c.error_sigma.max(0.05)
                                };
                                score(a).total_cmp(&score(b)).then_with(|| b.id.cmp(&a.id))
                            });
                        let Some(extra) = best_extra else {
                            break;
                        };
                        self.teams[team_idx][idx].spotters.push(extra.id);
                        *used_targets.entry(extra.id).or_default() += 1;
                    }
                }

                // Clear bracket_spotter_id on all alive team units that aren't paired below.
                // Collect active requesters whose demanded target actually has a spotter.
                // (shooter_idx, shooter_id, target_id, in_range, is_ordered, matches_active_target, is_tank, already_paired)
                let mut shooter_reqs: Vec<(usize, u32, u32, bool, bool, bool, bool, bool)> =
                    Vec::new();
                for (&target_id, demand) in demands {
                    let has_spotter = self.teams[team_idx]
                        .binary_search_by_key(&target_id, |t| t.target_id)
                        .ok()
                        .is_some_and(|idx| !self.teams[team_idx][idx].spotters.is_empty());
                    if !has_spotter {
                        continue;
                    }
                    for &(si, sid, is_ordered, is_tank, in_range) in &demand.requesters {
                        let active_tid = units.spot_target_id[si];
                        if active_tid != 0 && target_id != active_tid && !is_ordered {
                            continue;
                        }
                        let matches_active_target = active_tid == target_id;
                        let already_paired =
                            matches_active_target && units.bracket_spotter_id[si] != 0;
                        shooter_reqs.push((
                            si,
                            sid,
                            target_id,
                            in_range,
                            is_ordered,
                            matches_active_target,
                            is_tank,
                            already_paired,
                        ));
                    }
                }
                shooter_reqs.sort_by(|a, b| {
                    b.3.cmp(&a.3)
                        .then_with(|| b.4.cmp(&a.4))
                        .then_with(|| b.5.cmp(&a.5))
                        .then_with(|| b.6.cmp(&a.6))
                        .then_with(|| b.7.cmp(&a.7))
                        .then_with(|| a.1.cmp(&b.1))
                });

                // Pass 3: Assign finite fire-direction (bracketing) links `spotter <-> shooter`.
                let mut paired_shooters: Vec<(usize, u32)> = Vec::new();
                let mut seen_shooters: BTreeMap<u32, ()> = BTreeMap::new();
                for &(si, sid, target_id, _, _, _, _, _) in &shooter_reqs {
                    if seen_shooters.contains_key(&sid) {
                        continue;
                    }
                    let Some(cands) = candidates_by_target.get(&target_id) else {
                        continue;
                    };
                    let prev_bs = units.bracket_spotter_id[si];
                    let kept = (prev_bs != 0 && units.spot_target_id[si] == target_id)
                        .then_some(prev_bs)
                        .and_then(|pid| {
                            cands.iter().copied().find(|c| {
                                c.id == pid
                                    && used_brackets.get(&c.id).copied().unwrap_or(0)
                                        < c.bracket_cap
                            })
                        });
                    let chosen = kept.or_else(|| {
                        cands
                            .iter()
                            .copied()
                            .filter(|c| {
                                used_brackets.get(&c.id).copied().unwrap_or(0) < c.bracket_cap
                            })
                            .min_by(|a, b| {
                                a.error_sigma
                                    .total_cmp(&b.error_sigma)
                                    .then_with(|| a.id.cmp(&b.id))
                            })
                    });
                    seen_shooters.insert(sid, ());
                    if let Some(c) = chosen {
                        paired_shooters.push((si, c.id));
                        *used_brackets.entry(c.id).or_default() += 1;
                    } else {
                        paired_shooters.push((si, 0));
                    }
                }
                // Apply Pass 3 assignments; clear any unpaired team shooter whose target wasn't in demands.
                for i in 0..units.len() {
                    if units.team[i] == team
                        && units.bracket_spotter_id[i] != 0
                        && !seen_shooters.contains_key(&units.ids[i])
                    {
                        units.bracket_spotter_id[i] = 0;
                    }
                }
                for (si, bsid) in paired_shooters {
                    units.bracket_spotter_id[si] = bsid;
                }
            } else if demands.is_empty() {
                for i in 0..units.len() {
                    if units.team[i] == team && units.bracket_spotter_id[i] != 0 {
                        units.bracket_spotter_id[i] = 0;
                    }
                }
            }

            // Expire stale reports on unassigned/overflow tracks and compute primary spotter load.
            for track in &mut self.teams[team_idx] {
                if track.spotters.is_empty() {
                    if track
                        .active
                        .is_some_and(|r| tick.saturating_sub(r.obs_tick) > grace_ticks)
                    {
                        track.active = None;
                    }
                } else if let Some(&pid) = track.spotters.first() {
                    *primary_target_load.entry(pid).or_default() += 1;
                }
            }

            // Sample new pending reports for tracks that have spotters and are ready.
            let num_tracks = self.teams[team_idx].len();
            for ti in 0..num_tracks {
                let (target_id, needs_sample, spotter_ids) = {
                    let t = &self.teams[team_idx][ti];
                    (
                        t.target_id,
                        !t.spotters.is_empty() && t.pending.is_none() && t.next_sample_tick <= tick,
                        t.spotters.clone(),
                    )
                };
                if !needs_sample {
                    continue;
                }
                let Some(tinfo) = lookup_target(target_id, team, fow, units, buildings) else {
                    continue;
                };
                let mut valid_cands: Vec<SpotterCandidate> = Vec::new();
                for sid in spotter_ids {
                    if let Some(c) = spotter_candidate(
                        vars,
                        fow,
                        terrain,
                        units,
                        buildings,
                        smoke_clouds,
                        team,
                        sid,
                        &tinfo,
                    ) {
                        valid_cands.push(c);
                    }
                }
                if valid_cands.is_empty() {
                    self.teams[team_idx][ti].spotters.clear();
                    continue;
                }

                // Inverse-variance fusion + cross-bearing triangulation bonus.
                let inv_var_sum: f32 = valid_cands
                    .iter()
                    .map(|c| {
                        let s = c.error_sigma.max(0.05);
                        1.0 / (s * s)
                    })
                    .sum();
                let fused_sigma = (1.0 / inv_var_sum.max(1e-4)).sqrt();
                let mut max_sin = 0.0_f32;
                for a in 0..valid_cands.len() {
                    for b in (a + 1)..valid_cands.len() {
                        let s = (valid_cands[a].angle - valid_cands[b].angle).sin().abs();
                        if s > max_sin {
                            max_sin = s;
                        }
                    }
                }
                let tri_mult = 1.0 - sp.triangulation_bonus * max_sin;
                let error_radius = (fused_sigma * tri_mult).max(sp.bracket_min_error);

                let best_latency = valid_cands
                    .iter()
                    .map(|c| c.latency_mult)
                    .fold(f32::INFINITY, f32::min);
                let primary_load = valid_cands
                    .first()
                    .and_then(|c| primary_target_load.get(&c.id).copied())
                    .unwrap_or(1);

                let warm_handoff = demands.get(&target_id).is_some_and(|d| d.warm_handoff);

                let track = &mut self.teams[team_idx][ti];
                track.report_seq = track.report_seq.wrapping_add(1);
                let seed_b = (u32::from(team) << 24) ^ track.report_seq;
                let (nx, nz) = det_disk_offset(
                    target_id,
                    seed_b,
                    error_radius,
                    BIAS_SALT_R1,
                    BIAS_SALT_R2,
                    BIAS_SALT_THETA,
                );
                let rho = if track.active.is_none() {
                    0.0
                } else {
                    sp.bias_correlation
                };
                let keep = (1.0 - rho * rho).max(0.0).sqrt();
                track.bias_x = rho * track.bias_x + keep * nx;
                track.bias_z = rho * track.bias_z + keep * nz;
                let bias_len = track.bias_x.hypot(track.bias_z);
                if bias_len > error_radius && bias_len > 1e-4 {
                    let s = error_radius / bias_len;
                    track.bias_x *= s;
                    track.bias_z *= s;
                }

                // Noisy damped velocity estimate (0 for buildings).
                let (vx, vz) = if tinfo.is_building || (tinfo.vx == 0.0 && tinfo.vz == 0.0) {
                    (0.0, 0.0)
                } else {
                    let d_ang = det_signed(target_id, seed_b ^ VEL_SALT_ANG) * sp.vel_angle_noise;
                    let d_spd =
                        1.0 + det_signed(target_id, seed_b ^ VEL_SALT_SPD) * sp.vel_speed_noise;
                    let scale = sp.vel_trust * d_spd;
                    let (sa, ca) = d_ang.sin_cos();
                    (
                        (tinfo.vx * ca - tinfo.vz * sa) * scale,
                        (tinfo.vx * sa + tinfo.vz * ca) * scale,
                    )
                };

                let base_delay = if track.active.is_none() && !warm_handoff {
                    let lo = sp.acquire_min;
                    let span = (sp.acquire_max - lo).max(0.0);
                    lo + span * det_unit(target_id, seed_b ^ ACQ_SALT)
                } else {
                    sp.relay_latency
                };
                let delay_ticks =
                    u32::from(ticks((base_delay * best_latency).max(SIM_TICK_DT))).max(1);
                let deliver_tick = tick.saturating_add(delay_ticks);

                let cadence_sec = (sp.report_interval
                    * (1.0 + sp.load_cadence_inc * primary_load.saturating_sub(1) as f32)
                    * if valid_cands.len() >= 2 {
                        sp.multi_cadence_mult
                    } else {
                        1.0
                    })
                .max(sp.min_report_interval);
                let cadence_ticks = u32::from(ticks(cadence_sec)).max(1);
                track.next_sample_tick = tick.saturating_add(cadence_ticks);

                track.pending = Some(SpotReport {
                    obs_tick: tick,
                    deliver_tick,
                    x: tinfo.x + track.bias_x,
                    y: tinfo.y,
                    z: tinfo.z + track.bias_z,
                    vx,
                    vz,
                    error_radius,
                });
            }
        }
    }

    /// Processes an ordnance impact to apply per-shooter bracketing when the shooter's assigned
    /// fire-direction spotter observes the impact near the target.
    #[allow(clippy::too_many_arguments)]
    pub fn on_ordnance_impact(
        &mut self,
        vars: &GameVars,
        tick: u32,
        fow: &FowSystem,
        terrain: &TerrainGrid,
        units: &mut UnitStore,
        buildings: &BuildingStore,
        smoke_clouds: &[SmokeCloud],
        team: u8,
        source_id: u32,
        projectile_target_id: u32,
        kind: ProjectileKind,
        impact_x: f32,
        impact_z: f32,
    ) {
        if !matches!(kind, ProjectileKind::TankShell | ProjectileKind::Bazooka) {
            return;
        }
        let Some(si) = units.index_of(source_id) else {
            return;
        };
        if units.team[si] != team || (units.flags[si] & UNIT_FLAG_ALIVE) == 0 {
            return;
        }
        let target_id = units.spot_target_id[si];
        let bsid = units.bracket_spotter_id[si];
        if target_id == 0 || bsid == 0 {
            return;
        }
        if projectile_target_id != 0 && projectile_target_id != target_id {
            return;
        }
        let sp = &vars.spotting;
        let min_iv = u32::from(ticks(sp.bracket_min_interval));
        if units.last_bracket_tick[si] != 0
            && tick.saturating_sub(units.last_bracket_tick[si]) < min_iv
        {
            return;
        }

        // Verify the assigned fire-direction spotter is alive, undocked, same team, and sees the impact.
        let impact_info = TargetInfo {
            x: impact_x,
            y: terrain.sample_height(impact_x, impact_z),
            z: impact_z,
            vx: 0.0,
            vz: 0.0,
            flags: 0,
            reveal_timer: 1.0,
            half_extent: 0.0,
            is_building: false,
        };
        if spotter_candidate(
            vars,
            fow,
            terrain,
            units,
            buildings,
            smoke_clouds,
            team,
            bsid,
            &impact_info,
        )
        .is_none()
        {
            return;
        }

        // Verify impact landed within `bracket_observe_radius` of the tracked target.
        let Some(tinfo) = lookup_target(target_id, team, fow, units, buildings) else {
            return;
        };
        let dx = impact_x - tinfo.x;
        let dz = impact_z - tinfo.z;
        if dx * dx + dz * dz > sp.bracket_observe_radius * sp.bracket_observe_radius {
            return;
        }

        // Shrink this shooter's lay bias toward `bracket_min_error`.
        units.bracket_steps[si] = units.bracket_steps[si]
            .saturating_add(1)
            .min(sp.bracket_max_steps);
        let len = units.lay_bias_x[si].hypot(units.lay_bias_z[si]);
        if len > sp.bracket_min_error && len > 1e-4 {
            let new_len = (len * sp.bracket_decay).max(sp.bracket_min_error);
            let scale = new_len / len;
            units.lay_bias_x[si] *= scale;
            units.lay_bias_z[si] *= scale;
        }
        units.last_bracket_tick[si] = tick.max(1);

        // Gently refine the shared track bias (throttled per track).
        if let Some(track) = self.track_mut(team, target_id) {
            if track.last_track_bracket_tick == 0
                || tick.saturating_sub(track.last_track_bracket_tick) >= min_iv
            {
                let tlen = track.bias_x.hypot(track.bias_z);
                if tlen > sp.bracket_min_error && tlen > 1e-4 {
                    let new_len = (tlen * 0.75).max(sp.bracket_min_error);
                    let scale = new_len / tlen;
                    track.bias_x *= scale;
                    track.bias_z *= scale;
                }
                track.last_track_bracket_tick = tick.max(1);
            }
        }
    }
}

#[inline]
fn clear_shooter_spot(units: &mut UnitStore, i: usize) {
    units.spot_target_id[i] = 0;
    units.bracket_spotter_id[i] = 0;
    units.lay_bias_x[i] = 0.0;
    units.lay_bias_z[i] = 0.0;
    units.bracket_steps[i] = 0;
}

/// Looks up an enemy target entity if it is alive, undocked, and live-visible to `viewer_team`.
fn lookup_target(
    target_id: u32,
    viewer_team: u8,
    fow: &FowSystem,
    units: &UnitStore,
    buildings: &BuildingStore,
) -> Option<TargetInfo> {
    if let Some(ti) = units.index_of(target_id) {
        if !fow.is_unit_visible_to_team(units, ti, viewer_team) || units.team[ti] == viewer_team {
            return None;
        }
        return Some(TargetInfo {
            x: units.pos_x[ti],
            y: units.pos_y[ti],
            z: units.pos_z[ti],
            vx: units.vel_x[ti],
            vz: units.vel_z[ti],
            flags: units.flags[ti],
            reveal_timer: units.reveal_timer[ti],
            half_extent: 0.0,
            is_building: false,
        });
    }
    if let Some(bi) = buildings.index_of(target_id) {
        if (buildings.flags[bi] & BLDG_FLAG_ALIVE) == 0
            || buildings.team[bi] == viewer_team
            || (BuildingKind::from_u8(buildings.kind[bi]).is_some_and(BuildingKind::is_bridge)
                && (buildings.flags[bi] & crate::types::BLDG_FLAG_RUINED) != 0)
        {
            return None;
        }
        let bx = buildings.pos_x[bi];
        let bz = buildings.pos_z[bi];
        let half_extent = buildings.footprint_x[bi].max(buildings.footprint_z[bi]) as f32 * 0.5;
        let visible = fow.is_live_visible(viewer_team, bx, bz)
            || (half_extent > 0.0
                && (fow.is_live_visible(viewer_team, bx - half_extent, bz)
                    || fow.is_live_visible(viewer_team, bx + half_extent, bz)
                    || fow.is_live_visible(viewer_team, bx, bz - half_extent)
                    || fow.is_live_visible(viewer_team, bx, bz + half_extent)));
        if !visible {
            return None;
        }
        return Some(TargetInfo {
            x: bx,
            y: buildings.pos_y[bi],
            z: bz,
            vx: 0.0,
            vz: 0.0,
            flags: 0,
            reveal_timer: 1.0,
            half_extent,
            is_building: true,
        });
    }
    None
}

/// Checks direct line of sight from observer `(ox, oy, oz)` to `target`, using footprint edge
/// distance when `target.is_building` so large buildings in smoke remain engageable.
#[allow(clippy::too_many_arguments)]
pub(crate) fn has_target_los(
    fow: &FowSystem,
    terrain: &TerrainGrid,
    ox: f32,
    oy: f32,
    oz: f32,
    vision: f32,
    is_air: bool,
    tx: f32,
    tz: f32,
    is_building: bool,
    half_extent: f32,
    smoke_clouds: &[SmokeCloud],
    close_smoke_vision: f32,
) -> bool {
    if !is_building || half_extent <= 0.0 {
        return fow.has_direct_los(
            terrain,
            ox,
            oy,
            oz,
            vision,
            is_air,
            tx,
            tz,
            smoke_clouds,
            close_smoke_vision,
        );
    }
    let dx = tx - ox;
    let dz = tz - oz;
    let center_dist = dx.hypot(dz);
    let edge_dist = (center_dist - half_extent).max(0.0);
    let target_smoked = !smoke_clouds.is_empty() && is_pos_in_smoke(smoke_clouds, tx, tz);
    if target_smoked {
        if is_air {
            return false;
        }
        return edge_dist <= vision.min(close_smoke_vision);
    }
    let obs_smoked = !is_air && !smoke_clouds.is_empty() && is_pos_in_smoke(smoke_clouds, ox, oz);
    if obs_smoked {
        return edge_dist <= vision.min(close_smoke_vision);
    }
    if center_dist <= half_extent {
        return true;
    }
    let near_t = (center_dist - half_extent) / center_dist;
    let nx = ox + dx * near_t;
    let nz = oz + dz * near_t;
    fow.has_direct_los(
        terrain,
        ox,
        oy,
        oz,
        vision,
        is_air,
        nx,
        nz,
        smoke_clouds,
        close_smoke_vision,
    )
}

/// Validates and scores a single friendly spotter entity (unit or building) against `target`.
#[allow(clippy::too_many_arguments)]
fn spotter_candidate(
    vars: &GameVars,
    fow: &FowSystem,
    terrain: &TerrainGrid,
    units: &UnitStore,
    buildings: &BuildingStore,
    smoke_clouds: &[SmokeCloud],
    team: u8,
    spotter_id: u32,
    target: &TargetInfo,
) -> Option<SpotterCandidate> {
    if let Some(ui) = units.index_of(spotter_id) {
        let flags = units.flags[ui];
        if (flags & UNIT_FLAG_ALIVE) == 0
            || (flags & UNIT_FLAG_DOCKED) != 0
            || units.team[ui] != team
        {
            return None;
        }
        let kind = UnitKind::from_u8(units.kind[ui]).unwrap_or(UnitKind::Infantry);
        let (ox, oy, oz) = (units.pos_x[ui], units.pos_y[ui], units.pos_z[ui]);
        let vision = vars.unit(kind).vision * vars.reach_mult(units, ui, buildings)
            + vars.fog.vision_bonus(kind, oy);
        let is_air = units.is_airborne(ui);
        if !has_target_los(
            fow,
            terrain,
            ox,
            oy,
            oz,
            vision,
            is_air,
            target.x,
            target.z,
            target.is_building,
            target.half_extent,
            smoke_clouds,
            vars.smoke.vision,
        ) {
            return None;
        }
        let dx = target.x - ox;
        let dz = target.z - oz;
        let dist = dx.hypot(dz);
        if !target.is_building
            && (target.flags & (UNIT_FLAG_STEALTH | UNIT_FLAG_GARRISONED)) != 0
            && target.reveal_timer <= 0.0
        {
            let det_r = vars.stealth_detect_radius_for(kind, target.flags);
            if dist > det_r {
                return None;
            }
        }
        let sp = &vars.spotting;
        let is_fort_or_garr = (flags & (UNIT_FLAG_FORTIFIED | UNIT_FLAG_GARRISONED)) != 0;
        let prof = sp.unit_spotter_profile(kind, is_fort_or_garr);
        let dist_share = sp.near_error_share
            + (1.0 - sp.near_error_share) * (dist / vision.max(1.0)).clamp(0.0, 1.0);
        let moving = (flags & UNIT_FLAG_MOVING) != 0;
        let supp = units
            .suppression
            .get(ui)
            .copied()
            .unwrap_or(0.0)
            .clamp(0.0, 1.0);
        let err_state = (if moving { sp.moving_error_mult } else { 1.0 })
            * (1.0 + sp.suppressed_error_inc * supp);
        let lat_state = (if moving { sp.moving_latency_mult } else { 1.0 })
            * (1.0 + sp.suppressed_latency_inc * supp);
        return Some(SpotterCandidate {
            id: spotter_id,
            target_cap: prof.target_cap,
            bracket_cap: prof.bracket_cap,
            error_sigma: sp.base_target_error * dist_share * prof.error_mult * err_state,
            latency_mult: prof.latency_mult * lat_state,
            angle: (oz - target.z).atan2(ox - target.x),
        });
    }

    if let Some(bi) = buildings.index_of(spotter_id) {
        if (buildings.flags[bi] & BLDG_FLAG_ALIVE) == 0 || buildings.team[bi] != team {
            return None;
        }
        let bkind = BuildingKind::from_u8(buildings.kind[bi]).unwrap_or(BuildingKind::Barracks);
        let (ox, oy, oz) = (
            buildings.pos_x[bi],
            buildings.pos_y[bi] + 1.5,
            buildings.pos_z[bi],
        );
        let vision = vars.building(bkind).vision;
        if vision <= 0.0 {
            return None;
        }
        if !has_target_los(
            fow,
            terrain,
            ox,
            oy,
            oz,
            vision,
            false,
            target.x,
            target.z,
            target.is_building,
            target.half_extent,
            smoke_clouds,
            vars.smoke.vision,
        ) {
            return None;
        }
        // Buildings cannot proximity-detect unrevealed stealthed units.
        if !target.is_building
            && (target.flags & (UNIT_FLAG_STEALTH | UNIT_FLAG_GARRISONED)) != 0
            && target.reveal_timer <= 0.0
        {
            return None;
        }
        let sp = &vars.spotting;
        let prof = sp.building_spotter_profile();
        let dist = (target.x - ox).hypot(target.z - oz);
        let dist_share = sp.near_error_share
            + (1.0 - sp.near_error_share) * (dist / vision.max(1.0)).clamp(0.0, 1.0);
        return Some(SpotterCandidate {
            id: spotter_id,
            target_cap: prof.target_cap,
            bracket_cap: prof.bracket_cap,
            error_sigma: sp.base_target_error * dist_share * prof.error_mult,
            latency_mult: prof.latency_mult,
            angle: (oz - target.z).atan2(ox - target.x),
        });
    }

    None
}

#[allow(clippy::too_many_arguments)]
fn collect_spotter_candidates(
    vars: &GameVars,
    fow: &FowSystem,
    terrain: &TerrainGrid,
    spatial: &SpatialHash,
    units: &UnitStore,
    buildings: &BuildingStore,
    smoke_clouds: &[SmokeCloud],
    team: u8,
    target: &TargetInfo,
    max_unit_search: f32,
    max_bldg_search: f32,
) -> Vec<SpotterCandidate> {
    let mut out = Vec::new();
    spatial.for_each_ground_unit(target.x, target.z, max_unit_search, |ui| {
        if units.team[ui] == team {
            if let Some(c) = spotter_candidate(
                vars,
                fow,
                terrain,
                units,
                buildings,
                smoke_clouds,
                team,
                units.ids[ui],
                target,
            ) {
                if c.target_cap > 0 || c.bracket_cap > 0 {
                    out.push(c);
                }
            }
        }
    });
    spatial.for_each_air_unit(target.x, target.z, max_unit_search, |ui| {
        if units.team[ui] == team {
            if let Some(c) = spotter_candidate(
                vars,
                fow,
                terrain,
                units,
                buildings,
                smoke_clouds,
                team,
                units.ids[ui],
                target,
            ) {
                if c.target_cap > 0 || c.bracket_cap > 0 {
                    out.push(c);
                }
            }
        }
    });
    let max_bldg_search_sq = max_bldg_search * max_bldg_search;
    spatial.for_each_building(target.x, target.z, max_unit_search, |bi| {
        if buildings.team[bi] == team {
            let bdx = buildings.pos_x[bi] - target.x;
            let bdz = buildings.pos_z[bi] - target.z;
            if bdx * bdx + bdz * bdz <= max_bldg_search_sq {
                if let Some(c) = spotter_candidate(
                    vars,
                    fow,
                    terrain,
                    units,
                    buildings,
                    smoke_clouds,
                    team,
                    buildings.ids[bi],
                    target,
                ) {
                    if c.target_cap > 0 || c.bracket_cap > 0 {
                        out.push(c);
                    }
                }
            }
        }
        // Garrisoned infantry are excluded from the spatial hash and civilian buildings stay
        // neutral, so inspect garrisons directly regardless of building team.
        for &gid in &buildings.garrison_units[bi] {
            if let Some(ui) = units.index_of(gid) {
                if units.team[ui] == team {
                    if let Some(c) = spotter_candidate(
                        vars,
                        fow,
                        terrain,
                        units,
                        buildings,
                        smoke_clouds,
                        team,
                        gid,
                        target,
                    ) {
                        if c.target_cap > 0 || c.bracket_cap > 0 {
                            out.push(c);
                        }
                    }
                }
            }
        }
    });
    out
}
