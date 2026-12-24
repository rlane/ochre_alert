//! Measurements of how well units move, for tests and playtests. Nothing here affects a match.

use crate::pathfind::NavLayer;
use crate::sim::footprint::has_footprint_building_aabb_violation;
use crate::sim::World;
use crate::types::{
    wrap_angle, TerrainCell, UnitKind, UnitOrder, SIM_TICK_DT, UNIT_FLAG_ALIVE, UNIT_FLAG_DOCKED,
    UNIT_FLAG_FORTIFIED, UNIT_FLAG_FORTIFYING, UNIT_FLAG_GARRISONED, UNIT_FLAG_MOVING,
};
use serde::{Deserialize, Serialize};

/// Quantitative pathing, steering, footprint legality, and continuous motion diagnostics for automated playtesting.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PathingTelemetry {
    pub tick: u32,
    pub unit_count: usize,
    pub moving_count: usize,
    pub stuck_moving_count: usize,
    pub heading_jitter_count: usize,
    pub ground_overlap_pairs: usize,
    pub severe_ground_overlap_pairs: usize,
    pub air_overlap_pairs: usize,
    pub severe_air_overlap_pairs: usize,
    pub worst_overlap_ratio: f32,
    pub min_neighbor_dist: f32,
    pub illegal_terrain_count: usize,
    pub building_overlap_count: usize,
    pub avg_arrival_spread: f32,
    /// Ground units whose 8-point perimeter radius touches impassable terrain (Water/Cliff/Forest for Tanks).
    pub footprint_terrain_violations: u32,
    /// Ground units whose 8-point perimeter radius overlaps a building footprint/AABB.
    pub footprint_building_violations: u32,
    /// Mean path tortuosity (`arc_length / net_displacement`) across active movers since last reset (`1.0` = straight).
    pub avg_path_tortuosity: f32,
    /// Count of hull heading reversals `> 110°` within `0.5 s` since last `reset_motion_metrics()`.
    pub angular_thrash_events: u32,
    /// Count of mid-transit unit-ticks where an active mover dropped to near-zero speed since last reset.
    pub stutter_ticks: u32,
    /// Count of ground units completing full river/bridge crossings since last `reset_motion_metrics()`.
    pub chokepoint_crossings: u32,
}

impl World {
    /// Resets the continuous per-tick motion telemetry window (`avg_path_tortuosity`,
    /// `angular_thrash_events`, `stutter_ticks`, `chokepoint_crossings`).
    pub fn reset_motion_metrics(&mut self) {
        self.motion_angular_thrash_events = 0;
        self.motion_stutter_ticks = 0;
        self.motion_chokepoint_crossings = 0;
        let n = self.units.len();
        for i in 0..n {
            let px = self.units.pos_x[i];
            let pz = self.units.pos_z[i];
            self.units.motion_start_x[i] = px;
            self.units.motion_start_z[i] = pz;
            self.units.motion_arc_len[i] = 0.0;
            self.units.heading_hist_len[i] = 0;
            self.units.heading_hist_head[i] = 0;
            let on_br = self.terrain.is_on_bridge_deck(px, pz)
                || self.terrain.cell_at_world(px, pz) == TerrainCell::Bridge;
            self.units.on_bridge[i] = u8::from(on_br);
            self.units.bridge_entry_x[i] = px;
            self.units.bridge_entry_z[i] = pz;
        }
    }

    /// Computes quantitative pathing, overlap/bunching, jitter, and terrain compliance metrics.
    pub fn compute_pathing_telemetry(&self) -> PathingTelemetry {
        let n = self.units.len();
        let mut tel = PathingTelemetry {
            tick: self.tick,
            unit_count: 0,
            worst_overlap_ratio: 1.0,
            min_neighbor_dist: f32::MAX,
            ..Default::default()
        };

        let mut nearest_sum = 0.0_f32;
        let mut nearest_cnt = 0usize;

        for i in 0..n {
            let fi = self.units.flags[i];
            if (fi & UNIT_FLAG_ALIVE) == 0 || (fi & (UNIT_FLAG_GARRISONED | UNIT_FLAG_DOCKED)) != 0
            {
                continue;
            }
            tel.unit_count += 1;

            let kind_i = UnitKind::from_u8(self.units.kind[i]).unwrap_or(UnitKind::Infantry);
            let xi = self.units.pos_x[i];
            let zi = self.units.pos_z[i];
            let ri = kind_i.radius();

            if (fi & UNIT_FLAG_MOVING) != 0 {
                tel.moving_count += 1;
            }
            if self.units.stuck_ticks.get(i).copied().unwrap_or(0) >= 15 {
                tel.stuck_moving_count += 1;
            }
            if self.units.heading_flip_ticks.get(i).copied().unwrap_or(0) > 0 {
                tel.heading_jitter_count += 1;
            }

            if !kind_i.is_air() {
                if !self.terrain.is_terrain_passable(kind_i, xi, zi) {
                    tel.illegal_terrain_count += 1;
                }
                let ix = (xi.floor() as i32).clamp(0, self.terrain.width as i32 - 1) as u32;
                let iz = (zi.floor() as i32).clamp(0, self.terrain.height as i32 - 1) as u32;
                if self.terrain.building_at(ix, iz) != 0 {
                    tel.building_overlap_count += 1;
                }
                if let Some(layer) = NavLayer::for_unit(kind_i) {
                    if !self
                        .terrain
                        .is_footprint_terrain_passable(xi, zi, ri, layer)
                    {
                        tel.footprint_terrain_violations += 1;
                    }
                }
                if !self.terrain.is_footprint_building_clear(xi, zi, ri)
                    || has_footprint_building_aabb_violation(
                        &self.buildings,
                        &self.spatial,
                        xi,
                        zi,
                        ri,
                    )
                {
                    tel.footprint_building_violations += 1;
                }
            }

            let mut best_d = f32::MAX;
            let mut visit = |j: usize| {
                if j == i || j >= n {
                    return;
                }
                let fj = self.units.flags[j];
                if (fj & UNIT_FLAG_ALIVE) == 0
                    || (fj & (UNIT_FLAG_GARRISONED | UNIT_FLAG_DOCKED)) != 0
                {
                    return;
                }
                let kind_j = UnitKind::from_u8(self.units.kind[j]).unwrap_or(UnitKind::Infantry);
                let d = ((self.units.pos_x[j] - xi).powi(2) + (self.units.pos_z[j] - zi).powi(2))
                    .sqrt();
                if d < best_d {
                    best_d = d;
                }
                if j > i {
                    // Ignore intentional tank-crush contact vs unfortified enemy infantry/engineer
                    let crush_pair = !kind_i.is_air()
                        && self.units.team[i] != self.units.team[j]
                        && ((kind_i == UnitKind::Tank
                            && matches!(kind_j, UnitKind::Infantry | UnitKind::Engineer)
                            && (fj & UNIT_FLAG_FORTIFIED) == 0)
                            || (kind_j == UnitKind::Tank
                                && matches!(kind_i, UnitKind::Infantry | UnitKind::Engineer)
                                && (fi & UNIT_FLAG_FORTIFIED) == 0));
                    if crush_pair {
                        return;
                    }
                    let min_sep = ri + kind_j.radius();
                    let ratio = d / min_sep.max(0.1);
                    if ratio < tel.worst_overlap_ratio {
                        tel.worst_overlap_ratio = ratio;
                    }
                    if d < tel.min_neighbor_dist {
                        tel.min_neighbor_dist = d;
                    }
                    if kind_i.is_air() {
                        if ratio < 0.80 {
                            tel.air_overlap_pairs += 1;
                        }
                        if ratio < 0.55 {
                            tel.severe_air_overlap_pairs += 1;
                        }
                    } else {
                        if ratio < 0.80 {
                            tel.ground_overlap_pairs += 1;
                        }
                        if ratio < 0.55 {
                            tel.severe_ground_overlap_pairs += 1;
                        }
                    }
                }
            };

            if kind_i.is_air() {
                self.spatial.for_each_air_unit(xi, zi, 12.0, &mut visit);
            } else {
                self.spatial.for_each_ground_unit(xi, zi, 12.0, &mut visit);
            }

            if best_d < f32::MAX {
                nearest_sum += best_d;
                nearest_cnt += 1;
            }
        }

        if tel.min_neighbor_dist == f32::MAX {
            tel.min_neighbor_dist = 0.0;
        }
        tel.avg_arrival_spread = if nearest_cnt > 0 {
            nearest_sum / (nearest_cnt as f32)
        } else {
            0.0
        };

        // Continuous motion telemetry over active window since last `reset_motion_metrics()`
        let mut tort_sum = 0.0_f32;
        let mut tort_cnt = 0usize;
        for i in 0..n {
            let fi = self.units.flags[i];
            if (fi & UNIT_FLAG_ALIVE) == 0 || (fi & (UNIT_FLAG_GARRISONED | UNIT_FLAG_DOCKED)) != 0
            {
                continue;
            }
            let arc = self.units.motion_arc_len.get(i).copied().unwrap_or(0.0);
            if arc >= 2.0 {
                let dx = self.units.pos_x[i] - self.units.motion_start_x[i];
                let dz = self.units.pos_z[i] - self.units.motion_start_z[i];
                let net = (dx * dx + dz * dz).sqrt();
                let ratio = (arc / net.max(0.5)).clamp(1.0, 10.0);
                tort_sum += ratio;
                tort_cnt += 1;
            }
        }
        tel.avg_path_tortuosity = if tort_cnt > 0 {
            tort_sum / (tort_cnt as f32)
        } else {
            1.0
        };
        tel.angular_thrash_events = self.motion_angular_thrash_events;
        tel.stutter_ticks = self.motion_stutter_ticks;
        tel.chokepoint_crossings = self.motion_chokepoint_crossings;
        tel
    }

    /// Updates continuous per-tick motion telemetry after movement, separation, and footprint clearance.
    pub(super) fn record_motion_telemetry(&mut self) {
        const THRASH_RAD: f32 = 1.919_862_2; // 110 degrees
        let n = self.units.len().min(self.prev_pos_scratch.len());
        for i in 0..n {
            let fi = self.units.flags[i];
            if (fi & UNIT_FLAG_ALIVE) == 0 || (fi & (UNIT_FLAG_GARRISONED | UNIT_FLAG_DOCKED)) != 0
            {
                continue;
            }
            let kind = UnitKind::from_u8(self.units.kind[i]).unwrap_or(UnitKind::Infantry);
            let (prev_x, prev_z) = self.prev_pos_scratch[i];
            let cur_x = self.units.pos_x[i];
            let cur_z = self.units.pos_z[i];
            let step_dist = ((cur_x - prev_x).powi(2) + (cur_z - prev_z).powi(2)).sqrt();

            // 1. Arc length accumulation for path tortuosity
            if step_dist > 1e-4 {
                self.units.motion_arc_len[i] += step_dist;
            }

            let active_move = matches!(
                self.units.order_queue[i].front(),
                Some(UnitOrder::Move { .. } | UnitOrder::FormationSlot { .. })
            );
            let immobile = (fi & (UNIT_FLAG_FORTIFIED | UNIT_FLAG_FORTIFYING)) != 0;

            // 2. Angular thrash detection: hull heading reversal > 110° within 0.5 s (10 ticks)
            //    (skip Infantry & Helicopters actively locking hull facing onto combat targets).
            let combat_aim_locked = matches!(kind, UnitKind::Infantry | UnitKind::Helicopter)
                && self.units.no_target_ticks[i] < 12;
            if active_move && !immobile && !combat_aim_locked && (fi & UNIT_FLAG_MOVING) != 0 {
                let hull = self.units.hull_heading[i];
                let hist_len = self.units.heading_hist_len[i] as usize;
                let mut thrashed = false;
                for &prev_h in self.units.heading_hist[i].iter().take(hist_len) {
                    if wrap_angle(hull - prev_h).abs() > THRASH_RAD {
                        thrashed = true;
                        break;
                    }
                }
                if thrashed {
                    self.motion_angular_thrash_events =
                        self.motion_angular_thrash_events.saturating_add(1);
                    self.units.heading_hist_len[i] = 0;
                    self.units.heading_hist_head[i] = 0;
                } else {
                    let head = self.units.heading_hist_head[i] as usize;
                    self.units.heading_hist[i][head] = hull;
                    self.units.heading_hist_head[i] = ((head + 1) % 10) as u8;
                    if hist_len < 10 {
                        self.units.heading_hist_len[i] = (hist_len + 1) as u8;
                    }
                }
            } else {
                self.units.heading_hist_len[i] = 0;
                self.units.heading_hist_head[i] = 0;
            }

            // 3. Mid-transit stutter ticks: active mover far from target dropping to near-zero speed
            let actively_fighting =
                self.units.weapon_cd[i] > 0.0 || self.units.secondary_cd[i] > 0.0;
            let yielding = self
                .unit_step_scratch
                .get(i)
                .is_some_and(|o| o.yielding_to_ally);
            if active_move
                && !actively_fighting
                && !yielding
                && !immobile
                && self.units.motion_arc_len[i] > 0.5
            {
                let gx = self.units.target_x[i] - cur_x;
                let gz = self.units.target_z[i] - cur_z;
                if gx * gx + gz * gz > 20.25 {
                    let expected_step = self.vars.unit(kind).speed * SIM_TICK_DT;
                    if step_dist < expected_step * 0.10 {
                        self.motion_stutter_ticks = self.motion_stutter_ticks.saturating_add(1);
                    }
                }
            }

            // 4. Chokepoint (river/bridge) crossings completed
            if !kind.is_air() {
                let on_br = self.terrain.is_on_bridge_deck(cur_x, cur_z)
                    || self.terrain.cell_at_world(cur_x, cur_z) == TerrainCell::Bridge;
                if on_br {
                    if self.units.on_bridge[i] == 0 {
                        self.units.on_bridge[i] = 1;
                        self.units.bridge_entry_x[i] = cur_x;
                        self.units.bridge_entry_z[i] = cur_z;
                    }
                } else if self.units.on_bridge[i] != 0 {
                    let bx = cur_x - self.units.bridge_entry_x[i];
                    let bz = cur_z - self.units.bridge_entry_z[i];
                    if bx * bx + bz * bz >= 16.0 {
                        self.motion_chokepoint_crossings =
                            self.motion_chokepoint_crossings.saturating_add(1);
                    }
                    self.units.on_bridge[i] = 0;
                }
            }
        }
    }
}
