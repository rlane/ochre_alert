//! Moves units one tick, and pushes overlapping ones apart.

use crate::fow::FowSystem;
use crate::pathfind::{FlowFieldCache, NavLayer};
use crate::sim::footprint::building_aabb_clearance_vector;
use crate::sim::footprint::is_unit_footprint_fully_clear;
use crate::sim::UnitStepOut;
use crate::sim::World;
use crate::soa::{BuildingStore, UnitStore};
use crate::spatial::SpatialHash;
use crate::terrain::TerrainGrid;
use crate::types::{
    turn_toward, wrap_angle, TerrainCell, UnitKind, UnitOrder, HELI_HOVER_ALTITUDE, SIM_TICK_DT,
    SUPPRESSION_MOVE_SLOW_MAX, UNIT_FLAG_ALIVE, UNIT_FLAG_DOCKED, UNIT_FLAG_FORTIFIED,
    UNIT_FLAG_FORTIFYING, UNIT_FLAG_GARRISONED, UNIT_FLAG_LOW_AMMO, UNIT_FLAG_MOVING,
    UNIT_FLAG_SHOOTING, UNIT_FLAG_STEALTH, UNIT_FLAG_WORKING,
};
use std::f32::consts::TAU;

impl World {
    /// Firm iterative physical separation (ground layer & air layer independently).
    ///
    /// - Resolves unit-unit overlaps over `iterations` relaxation passes using the spatial hash.
    /// - Preserves Tank crush (moving Tanks do NOT separate away from unfortified enemy Infantry/Engineers).
    /// - Fortified Infantry have zero displacement weight (immovable sandbags).
    /// - Reloading Helicopters have zero displacement weight so waiting Helicopters orbit cleanly.
    /// - Clamps every ground displacement to `terrain.is_passable` so separation NEVER pushes
    ///   a Tank into Forest/Water/Cliff or any unit into a Building footprint.
    pub(super) fn resolve_iterative_separation(&mut self, iterations: usize) {
        let n = self.units.len();
        if n <= 1 {
            return;
        }
        let min_b = 2.0_f32;
        let max_x = self.terrain.width as f32 - 2.0;
        let max_z = self.terrain.height as f32 - 2.0;
        let sim_time = (self.tick as f32) * SIM_TICK_DT;

        self.sep_push_x.resize(n, 0.0);
        self.sep_push_z.resize(n, 0.0);

        for _iter in 0..iterations {
            self.spatial.rebuild_units_only(&self.units);
            self.sep_push_x.fill(0.0);
            self.sep_push_z.fill(0.0);
            let push_x = &mut self.sep_push_x;
            let push_z = &mut self.sep_push_z;

            for i in 0..n {
                let fi = self.units.flags[i];
                if (fi & UNIT_FLAG_ALIVE) == 0
                    || (fi & (UNIT_FLAG_GARRISONED | UNIT_FLAG_DOCKED)) != 0
                {
                    continue;
                }
                let kind_i = UnitKind::from_u8(self.units.kind[i]).unwrap_or(UnitKind::Infantry);
                let ri = kind_i.radius();
                let xi = self.units.pos_x[i];
                let zi = self.units.pos_z[i];
                let i_air = kind_i.is_air();
                let i_fort = (fi & (UNIT_FLAG_FORTIFIED | UNIT_FLAG_FORTIFYING)) != 0;
                let i_moving = (fi & UNIT_FLAG_MOVING) != 0;
                let i_reloading = i_air && self.units.reload_progress[i] > 0.0;
                let i_immovable = i_fort || i_reloading;

                let query_r = (ri + 1.35) * 1.52;
                let mut resolve_pair = |j: usize| {
                    if j <= i {
                        return;
                    }
                    let fj = self.units.flags[j];
                    if (fj & UNIT_FLAG_ALIVE) == 0
                        || (fj & (UNIT_FLAG_GARRISONED | UNIT_FLAG_DOCKED)) != 0
                    {
                        return;
                    }
                    let j_fort = (fj & (UNIT_FLAG_FORTIFIED | UNIT_FLAG_FORTIFYING)) != 0;
                    let j_reloading = i_air && self.units.reload_progress[j] > 0.0;
                    let j_immovable = j_fort || j_reloading;
                    // Fast skip for fortified-vs-fortified pairs (huge speedup in 120-unit entrenched blobs!)
                    if i_immovable && j_immovable {
                        return;
                    }
                    let kind_j =
                        UnitKind::from_u8(self.units.kind[j]).unwrap_or(UnitKind::Infantry);
                    let rj = kind_j.radius();
                    let j_moving = (fj & UNIT_FLAG_MOVING) != 0;
                    let same_team = self.units.team[i] == self.units.team[j];

                    // Preserve Tank Crush: do NOT push a moving Tank away from unfortified enemy Infantry/Engineer!
                    if !i_air && !same_team {
                        let i_crushes_j = kind_i == UnitKind::Tank
                            && i_moving
                            && matches!(kind_j, UnitKind::Infantry | UnitKind::Engineer)
                            && !j_fort;
                        let j_crushes_i = kind_j == UnitKind::Tank
                            && j_moving
                            && matches!(kind_i, UnitKind::Infantry | UnitKind::Engineer)
                            && !i_fort;
                        if i_crushes_j || j_crushes_i {
                            return;
                        }
                    }

                    // Generous, readable spacing between friendly units while keeping enemy contact crisp
                    let sep_mult = if same_team {
                        if kind_i == UnitKind::Tank && kind_j == UnitKind::Tank {
                            1.38
                        } else {
                            1.42
                        }
                    } else {
                        1.12
                    };
                    let min_dist = (ri + rj) * sep_mult;
                    let dx = self.units.pos_x[j] - xi;
                    let dz = self.units.pos_z[j] - zi;
                    let d_sq = dx * dx + dz * dz;
                    if d_sq >= min_dist * min_dist {
                        return;
                    }

                    let (nx, nz, dist) = if d_sq > 1e-6 {
                        let d = d_sq.sqrt();
                        (dx / d, dz / d, d)
                    } else {
                        let ang = ((self.units.ids[i].wrapping_mul(2654435761)
                            ^ self.units.ids[j].wrapping_mul(40503))
                            % 360) as f32
                            * (TAU / 360.0);
                        (ang.cos(), ang.sin(), 0.0)
                    };

                    let pen = min_dist - dist;
                    // Gentle relaxation on micro-contacts prevents separation ping-pong vibration
                    let relax = if same_team && pen < 0.14 { 0.50 } else { 0.85 };
                    let overlap = pen * relax;
                    let (wi, wj) = if i_fort || i_reloading {
                        if j_fort || j_reloading {
                            (0.0, 0.0)
                        } else {
                            (0.0, 1.0)
                        }
                    } else if j_fort || j_reloading {
                        (1.0, 0.0)
                    } else if i_moving && !j_moving {
                        if kind_i == UnitKind::Tank
                            && matches!(kind_j, UnitKind::Infantry | UnitKind::Engineer)
                            && same_team
                        {
                            // Allied foot soldiers step smoothly aside for rolling friendly armor
                            (0.25, 0.75)
                        } else {
                            (0.72, 0.28)
                        }
                    } else if !i_moving && j_moving {
                        if kind_j == UnitKind::Tank
                            && matches!(kind_i, UnitKind::Infantry | UnitKind::Engineer)
                            && same_team
                        {
                            (0.75, 0.25)
                        } else {
                            (0.28, 0.72)
                        }
                    } else {
                        (0.5, 0.5)
                    };

                    push_x[i] -= nx * overlap * wi;
                    push_z[i] -= nz * overlap * wi;
                    push_x[j] += nx * overlap * wj;
                    push_z[j] += nz * overlap * wj;
                };

                if i_air {
                    self.spatial
                        .for_each_air_unit(xi, zi, query_r, &mut resolve_pair);
                } else {
                    self.spatial
                        .for_each_ground_unit(xi, zi, query_r, &mut resolve_pair);
                }
            }

            // Apply clamped displacements strictly respecting terrain & building passability
            let mut any_moved = false;
            for i in 0..n {
                let mut dx = self.sep_push_x[i];
                let mut dz = self.sep_push_z[i];
                let mag_sq = dx * dx + dz * dz;
                if mag_sq < 1e-7 {
                    continue;
                }
                let mag = mag_sq.sqrt();
                let max_step = 1.25_f32;
                if mag > max_step {
                    dx *= max_step / mag;
                    dz *= max_step / mag;
                }

                let kind = UnitKind::from_u8(self.units.kind[i]).unwrap_or(UnitKind::Infantry);
                let ox = self.units.pos_x[i];
                let oz = self.units.pos_z[i];
                let nx = (ox + dx).clamp(min_b, max_x);
                let nz = (oz + dz).clamp(min_b, max_z);
                let margin = kind.footprint_clearance_margin();

                if kind.is_air()
                    || is_unit_footprint_fully_clear(
                        &self.terrain,
                        &self.buildings,
                        &self.spatial,
                        kind,
                        nx,
                        nz,
                        margin,
                    )
                {
                    self.units.pos_x[i] = nx;
                    self.units.pos_z[i] = nz;
                    any_moved = true;
                } else if is_unit_footprint_fully_clear(
                    &self.terrain,
                    &self.buildings,
                    &self.spatial,
                    kind,
                    nx,
                    oz,
                    margin,
                ) {
                    self.units.pos_x[i] = nx;
                    any_moved = true;
                } else if is_unit_footprint_fully_clear(
                    &self.terrain,
                    &self.buildings,
                    &self.spatial,
                    kind,
                    ox,
                    nz,
                    margin,
                ) {
                    self.units.pos_z[i] = nz;
                    any_moved = true;
                } else {
                    // Half-step along displacement if full step grazed a bank or wall
                    let hx = (ox + dx * 0.5).clamp(min_b, max_x);
                    let hz = (oz + dz * 0.5).clamp(min_b, max_z);
                    if is_unit_footprint_fully_clear(
                        &self.terrain,
                        &self.buildings,
                        &self.spatial,
                        kind,
                        hx,
                        hz,
                        margin,
                    ) {
                        self.units.pos_x[i] = hx;
                        self.units.pos_z[i] = hz;
                        any_moved = true;
                    }
                }
            }
            if !any_moved {
                break;
            }
        }

        // Refresh Y elevation / hover altitude after final separation pass
        for i in 0..n {
            let fi = self.units.flags[i];
            if (fi & UNIT_FLAG_ALIVE) == 0 || (fi & (UNIT_FLAG_GARRISONED | UNIT_FLAG_DOCKED)) != 0
            {
                continue;
            }
            let kind = UnitKind::from_u8(self.units.kind[i]).unwrap_or(UnitKind::Infantry);
            let ground_y = self
                .terrain
                .sample_height(self.units.pos_x[i], self.units.pos_z[i]);
            self.units.pos_y[i] = if kind.is_air() {
                ground_y.max(0.0)
                    + HELI_HOVER_ALTITUDE
                    + 0.22 * (sim_time * 2.4 + self.units.phase[i]).sin()
            } else {
                ground_y
            };
        }
    }

    /// Gently nudges any ground unit whose 8-point footprint violates impassable terrain or a
    /// building AABB (e.g., from legacy checkpoints or newly placed structures) back onto legal ground.
    pub(super) fn resolve_footprint_clearance(&mut self) {
        let n = self.units.len();
        let min_b = 2.0_f32;
        let max_x = self.terrain.width as f32 - 2.0;
        let max_z = self.terrain.height as f32 - 2.0;

        for i in 0..n {
            let fi = self.units.flags[i];
            if (fi & UNIT_FLAG_ALIVE) == 0 || (fi & (UNIT_FLAG_GARRISONED | UNIT_FLAG_DOCKED)) != 0
            {
                continue;
            }
            let kind = UnitKind::from_u8(self.units.kind[i]).unwrap_or(UnitKind::Infantry);
            if kind.is_air() {
                continue;
            }
            let r = kind.radius();
            let mut px = self.units.pos_x[i];
            let mut pz = self.units.pos_z[i];

            if is_unit_footprint_fully_clear(
                &self.terrain,
                &self.buildings,
                &self.spatial,
                kind,
                px,
                pz,
                0.0,
            ) {
                continue;
            }

            let margin = kind.footprint_clearance_margin();
            for _ in 0..4 {
                let (tx, tz, t_viol) =
                    self.terrain
                        .footprint_clearance_vector(kind, px, pz, r + margin);
                let (bx, bz, b_viol) = building_aabb_clearance_vector(
                    &self.buildings,
                    &self.spatial,
                    px,
                    pz,
                    r + margin,
                );
                if t_viol == 0 && b_viol == 0 {
                    break;
                }
                let vx = tx + bx;
                let vz = tz + bz;
                let vlen = (vx * vx + vz * vz).sqrt();
                if vlen > 1e-4 {
                    px = (px + (vx / vlen) * 0.45).clamp(min_b, max_x);
                    pz = (pz + (vz / vlen) * 0.45).clamp(min_b, max_z);
                    if is_unit_footprint_fully_clear(
                        &self.terrain,
                        &self.buildings,
                        &self.spatial,
                        kind,
                        px,
                        pz,
                        0.0,
                    ) {
                        break;
                    }
                } else {
                    break;
                }
            }

            if !is_unit_footprint_fully_clear(
                &self.terrain,
                &self.buildings,
                &self.spatial,
                kind,
                px,
                pz,
                0.0,
            ) {
                (px, pz) = self.find_footprint_clear_pos(kind, px, pz, margin, 6);
            }

            self.units.pos_x[i] = px;
            self.units.pos_z[i] = pz;
            self.units.pos_y[i] = self.terrain.sample_height(px, pz);
        }
    }
}

#[inline]
#[allow(clippy::too_many_arguments)]
pub(super) fn step_single_match_unit(
    i: usize,
    units: &UnitStore,
    buildings: &BuildingStore,
    terrain: &TerrainGrid,
    spatial: &SpatialHash,
    flow_fields: &FlowFieldCache,
    fow: &FowSystem,
    tick: u32,
) -> UnitStepOut {
    let dt = SIM_TICK_DT;
    let sim_time = (tick as f32) * dt;
    let kind = UnitKind::from_u8(units.kind[i]).unwrap_or(UnitKind::Infantry);
    let mut pos_x = units.pos_x[i];
    let mut pos_z = units.pos_z[i];
    let mut hull = units.hull_heading[i];
    let mut turret = units.turret_heading[i];
    let target_x = units.target_x[i];
    let target_z = units.target_z[i];
    let mut flags = units.flags[i] & !UNIT_FLAG_SHOOTING;
    let phase = units.phase[i];

    let min_b = 2.0_f32;
    let max_x = terrain.width as f32 - 2.0;
    let max_z = terrain.height as f32 - 2.0;

    if (flags & UNIT_FLAG_ALIVE) == 0 || (flags & (UNIT_FLAG_GARRISONED | UNIT_FLAG_DOCKED)) != 0 {
        return UnitStepOut {
            pos_x,
            pos_y: units.pos_y[i],
            pos_z,
            vel_x: 0.0,
            vel_z: 0.0,
            hull_heading: hull,
            turret_heading: turret,
            target_x,
            target_z,
            flags: flags & !UNIT_FLAG_MOVING,
            has_manual_order: units.has_manual_order[i],
            spawn_tracer: false,
            reached_goal: false,
            yielding_to_ally: false,
            wall_bypass_side: 0,
            wall_bypass_ticks: 0,
            escape_heading: hull,
            escape_ticks: 0,
            osc_settle_ticks: 0,
        };
    }

    let mut vel_x = 0.0_f32;
    let mut vel_z = 0.0_f32;
    let mut reached_goal = false;
    let mut yielding_to_ally = false;
    let prev_wall_side = units.wall_bypass_side.get(i).copied().unwrap_or(0);
    let prev_wall_ticks = units.wall_bypass_ticks.get(i).copied().unwrap_or(0);
    let mut out_wall_side = 0i8;
    let mut out_wall_ticks = 0u8;
    let prev_escape_heading = units.escape_heading.get(i).copied().unwrap_or(hull);
    let prev_escape_ticks = units.escape_ticks.get(i).copied().unwrap_or(0);
    let prev_osc_ticks = units.osc_ticks.get(i).copied().unwrap_or(0);
    let prev_settle_ticks = units.osc_settle_ticks.get(i).copied().unwrap_or(0);
    let mut out_escape_heading = prev_escape_heading;
    let mut out_escape_ticks = 0u8;
    let mut out_settle_ticks = 0u8;

    let immobile = (flags & (UNIT_FLAG_FORTIFIED | UNIT_FLAG_FORTIFYING)) != 0;

    // Unified Move semantics (#10): units continue advancing while automatically firing at
    // enemies in range (with moving-accuracy spread penalty applied in `combat.rs`).
    if !immobile {
        let dx = target_x - pos_x;
        let dz = target_z - pos_z;
        let dist_sq = dx * dx + dz * dz;

        // Stop threshold depends on order type (e.g., AttackEntity holds at weapon range)
        let front_order = units.order_queue[i].front().copied();
        let formation_facing = match front_order {
            Some(UnitOrder::FormationSlot { facing_rad, .. }) => Some(facing_rad),
            _ => None,
        };
        let is_formation_slot = formation_facing.is_some();
        let is_working = (units.flags[i] & UNIT_FLAG_WORKING) != 0;
        let stop_r = match front_order {
            Some(UnitOrder::FormationSlot { .. }) => 0.22,
            Some(UnitOrder::AttackEntity { target_id }) => match kind {
                UnitKind::Tank => {
                    let my_team = units.team[i];
                    let target_vis = units
                        .index_of(target_id)
                        .is_some_and(|ti| fow.is_unit_visible_to_team(units, ti, my_team))
                        || buildings.index_of(target_id).is_some_and(|bi| {
                            fow.is_live_visible(my_team, buildings.pos_x[bi], buildings.pos_z[bi])
                        });
                    if target_vis {
                        52.0
                    } else {
                        27.0
                    }
                }
                UnitKind::Helicopter => 14.0,
                UnitKind::Infantry => {
                    let is_baz_target = buildings.index_of(target_id).is_some()
                        || units.index_of(target_id).is_some_and(|ti| {
                            matches!(
                                UnitKind::from_u8(units.kind[ti]),
                                Some(UnitKind::Tank | UnitKind::Helicopter)
                            )
                        });
                    if is_baz_target {
                        22.5
                    } else {
                        12.5
                    }
                }
                UnitKind::Engineer => 2.5,
            },
            Some(UnitOrder::Build { kind: bkind, .. }) => {
                let (fx, fz) = bkind.footprint();
                // Clean standoff strictly outside the building AABB + clearance pushout zone
                (fx.max(fz) as f32) * 0.5 + kind.radius() + 1.95
            }
            Some(UnitOrder::RepairOrAssist { building_id }) => {
                let fp_max = buildings.index_of(building_id).map_or(4.0, |bi| {
                    buildings.footprint_x[bi].max(buildings.footprint_z[bi]) as f32
                });
                let base_standoff = fp_max * 0.5 + kind.radius() + 1.95;
                // Hysteresis: once actively channeling (`UNIT_FLAG_WORKING`) inside work reach,
                // stay completely stationary (`vel = 0`) instead of creeping into the building wall!
                if is_working {
                    (fp_max * 0.65 + 2.85).max(base_standoff + 0.65)
                } else {
                    base_standoff
                }
            }
            Some(UnitOrder::RepairUnit { .. }) => {
                // Clean non-vibrating standoff outside Tank separation radius (1.25 + 0.55 = 1.80, sep ~2.57);
                // matches work reach (3.9) once working so Engineer halts immediately on first repair tick!
                if is_working {
                    3.9
                } else {
                    3.0
                }
            }
            Some(UnitOrder::RepairAtBuilding { building_id }) => {
                // Approach Factory front door closely if slot is open; wait politely outside if another Tank is inside
                let slot_busy = buildings
                    .index_of(building_id)
                    .is_some_and(|bi| buildings.reloading_heli_id[bi] != 0);
                if slot_busy {
                    3.4
                } else {
                    1.8
                }
            }
            Some(UnitOrder::Garrison { .. }) => 3.5,
            Some(UnitOrder::CollectScrap { .. }) => 2.5,
            Some(UnitOrder::HelipadReload { helipad_id }) => {
                let slot_busy = buildings.index_of(helipad_id).is_some_and(|bi| {
                    let slot = buildings.reloading_heli_id[bi];
                    slot != 0 && slot != units.ids[i]
                });
                if units.reload_progress[i] > 0.0 || slot_busy {
                    3.2
                } else {
                    1.6
                }
            }
            _ => 1.6,
        };

        let was_moving = (units.flags[i] & UNIT_FLAG_MOVING) != 0;
        // Hysteresis for FormationSlot: arrive at <= 0.22, stay quietly parked up to 0.34
        // while nearby teammates finish passing, and re-seat cleanly if pushed > 0.34 tiles.
        let effective_stop_r = if is_formation_slot && !was_moving {
            0.34
        } else {
            stop_r
        };

        if dist_sq <= effective_stop_r * effective_stop_r {
            if matches!(
                front_order,
                Some(
                    UnitOrder::Build { .. }
                        | UnitOrder::RepairOrAssist { .. }
                        | UnitOrder::RepairUnit { .. }
                )
            ) && dist_sq > 1e-4
            {
                // Halt cleanly with vel = 0 and face the structure or Tank being worked on
                let face_target = dz.atan2(dx);
                hull = turn_toward(hull, face_target, kind.hull_turn_rate() * dt);
                reached_goal = true;
                flags &= !UNIT_FLAG_MOVING;
            } else if let Some(slot_facing) = formation_facing {
                let margin = kind.footprint_clearance_margin();
                let target_ok = kind.is_air()
                    || is_unit_footprint_fully_clear(
                        terrain, buildings, spatial, kind, target_x, target_z, margin,
                    );
                if target_ok && dist_sq <= stop_r * stop_r && dist_sq > 1e-4 {
                    pos_x = target_x;
                    pos_z = target_z;
                }
                let inf_combat_facing = matches!(kind, UnitKind::Infantry | UnitKind::Tank)
                    && units.no_target_ticks[i] < 12;
                if !inf_combat_facing {
                    hull = turn_toward(hull, slot_facing, kind.hull_turn_rate() * dt);
                }
                // Keep FormationSlot active (quietly parked) while any nearby same-team unit
                // is still moving/settling, so if a passing teammate nudges us aside we step
                // right back onto our exact slot once they clear!
                // Also: if an allied Tank (or same-layer ally) is driving directly toward our
                // parked spot, proactively sidestep perpendicular to its velocity to let it pass!
                let my_team = units.team[i];
                let settle_q = (kind.radius() * 4.5 + 4.5).max(7.0);
                let mut nearby_ally_settling = false;
                let mut yield_for_oncoming: Option<(f32, f32, f32)> = None; // (d_sq, ovx, ovz)
                let mut check_settling = |oi: usize| {
                    if oi == i || units.team[oi] != my_team {
                        return;
                    }
                    let of = units.flags[oi];
                    if (of & UNIT_FLAG_ALIVE) == 0
                        || (of & (UNIT_FLAG_GARRISONED | UNIT_FLAG_DOCKED)) != 0
                    {
                        return;
                    }
                    if (of & UNIT_FLAG_MOVING) != 0 {
                        nearby_ally_settling = true;
                        let ko = UnitKind::from_u8(units.kind[oi]).unwrap_or(UnitKind::Infantry);
                        let dxo = pos_x - units.pos_x[oi];
                        let dzo = pos_z - units.pos_z[oi];
                        let d_sq = dxo * dxo + dzo * dzo;
                        let yield_r = (kind.radius() + ko.radius()) * 2.25;
                        if d_sq > 1e-4 && d_sq < yield_r * yield_r {
                            let ovx = units.vel_x[oi];
                            let ovz = units.vel_z[oi];
                            let ospd = (ovx * ovx + ovz * ovz).sqrt();
                            if ospd > 0.4 {
                                let d = d_sq.sqrt();
                                // Is the moving ally heading directly at our parked position?
                                let align = (dxo * ovx + dzo * ovz) / (d * ospd);
                                // Yield eagerly to oncoming allied Tanks, or any closely blocked ally
                                let should_yield = align > 0.65
                                    && (ko == UnitKind::Tank
                                        || d < (kind.radius() + ko.radius()) * 1.65);
                                if should_yield && yield_for_oncoming.is_none_or(|y| d_sq < y.0) {
                                    yield_for_oncoming = Some((d_sq, ovx, ovz));
                                }
                            }
                        }
                    }
                };
                if kind.is_air() {
                    spatial.for_each_air_unit(pos_x, pos_z, settle_q, &mut check_settling);
                } else {
                    spatial.for_each_ground_unit(pos_x, pos_z, settle_q, &mut check_settling);
                }

                if let Some((_, ovx, ovz)) = yield_for_oncoming {
                    let olen = (ovx * ovx + ovz * ovz).sqrt().max(1e-4);
                    let perp_x = -ovz / olen;
                    let perp_z = ovx / olen;
                    // Step perpendicular to the oncoming ally's path (away from its centerline)
                    let side = if (units.ids[i] & 1) == 0 { 1.0 } else { -1.0 };
                    let margin = kind.footprint_clearance_margin();
                    let supp = units
                        .suppression
                        .get(i)
                        .copied()
                        .unwrap_or(0.0)
                        .clamp(0.0, 1.0);
                    let supp_speed_mult = if matches!(kind, UnitKind::Infantry | UnitKind::Engineer)
                    {
                        1.0 - SUPPRESSION_MOVE_SLOW_MAX * supp
                    } else {
                        1.0
                    };
                    let step_spd = kind.move_speed() * 0.85 * supp_speed_mult;
                    let try_step = |s: f32| -> Option<(f32, f32, f32, f32)> {
                        let vx = perp_x * s * step_spd;
                        let vz = perp_z * s * step_spd;
                        let nx = (pos_x + vx * dt).clamp(min_b, max_x);
                        let nz = (pos_z + vz * dt).clamp(min_b, max_z);
                        let ok = kind.is_air()
                            || is_unit_footprint_fully_clear(
                                terrain, buildings, spatial, kind, nx, nz, margin,
                            );
                        ok.then_some((nx, nz, vx, vz))
                    };
                    if let Some((nx, nz, vx, vz)) = try_step(side).or_else(|| try_step(-side)) {
                        pos_x = nx;
                        pos_z = nz;
                        vel_x = vx;
                        vel_z = vz;
                        flags |= UNIT_FLAG_MOVING;
                    } else {
                        flags &= !UNIT_FLAG_MOVING;
                    }
                } else {
                    let facing_aligned =
                        inf_combat_facing || wrap_angle(slot_facing - hull).abs() < 0.08;
                    if !nearby_ally_settling && facing_aligned && dist_sq <= stop_r * stop_r {
                        reached_goal = true;
                    }
                    flags &= !UNIT_FLAG_MOVING;
                }
            } else if matches!(front_order, Some(UnitOrder::AttackEntity { .. })) {
                // Halt cleanly inside weapon range and face the AttackEntity target
                // (so unfortified Infantry are already facing a Building/Tank/Helicopter ready to fortify!)
                if dist_sq > 1e-4 && kind != UnitKind::Tank {
                    let face_target = dz.atan2(dx);
                    hull = turn_toward(hull, face_target, kind.hull_turn_rate() * dt);
                }
                reached_goal = true;
                flags &= !UNIT_FLAG_MOVING;
            } else {
                reached_goal = true;
                flags &= !UNIT_FLAG_MOVING;
            }
        } else {
            let my_r = kind.radius();
            let dist = dist_sq.sqrt();
            let goal_dir_x = dx / dist;
            let goal_dir_z = dz / dist;

            // Crowd-aware arrival completion applies ONLY to generic single-point Move blobs
            // when stationary non-fortified allies are ACTUALLY settled near our destination
            // (`o_goal_dist <= 0.65 * crowd_r` and closer to our goal than we are — NEVER an
            // unrelated or fortified friendly wall standing 8+ tiles short of our destination!).
            let is_move_like = matches!(front_order, Some(UnitOrder::Move { .. }));
            let (crowd_r, arrived_blob_r) = if kind == UnitKind::Tank {
                (7.5_f32, 6.2_f32)
            } else {
                let cr = (my_r * 8.5).max(10.5);
                (cr, cr)
            };
            let arrived_blob_r_sq = arrived_blob_r * arrived_blob_r;
            let mut blocking_allies = 0u32;
            let mut direct_arrived_blocker = false;
            if is_move_like && dist <= crowd_r && prev_wall_ticks == 0 {
                let my_team = units.team[i];
                let mut count_allies = |oi: usize| {
                    if oi == i || units.team[oi] != my_team {
                        return;
                    }
                    let of = units.flags[oi];
                    if (of & UNIT_FLAG_ALIVE) == 0
                        || (of & UNIT_FLAG_MOVING) != 0
                        || (of & (UNIT_FLAG_FORTIFIED | UNIT_FLAG_FORTIFYING)) != 0
                    {
                        return;
                    }
                    // Only count arrived allies genuinely settled near our destination
                    // (within 65% of crowd_r — excludes walls standing 8+ tiles short of goal).
                    let odx = units.pos_x[oi] - target_x;
                    let odz = units.pos_z[oi] - target_z;
                    if odx * odx + odz * odz > arrived_blob_r_sq {
                        return;
                    }
                    let ko = UnitKind::from_u8(units.kind[oi]).unwrap_or(UnitKind::Infantry);
                    let ax = units.pos_x[oi] - pos_x;
                    let az = units.pos_z[oi] - pos_z;
                    let ad_sq = ax * ax + az * az;
                    let check_r = (my_r + ko.radius()) * 2.1;
                    let dot = ax * goal_dir_x + az * goal_dir_z;
                    if ad_sq < check_r * check_r && dot > 0.0 {
                        blocking_allies += 1;
                        let close_r = (my_r + ko.radius()) * 1.75;
                        if ad_sq < close_r * close_r && dot > ad_sq.sqrt() * 0.55 {
                            direct_arrived_blocker = true;
                        }
                    }
                };
                if kind.is_air() {
                    spatial.for_each_air_unit(pos_x, pos_z, my_r * 4.5 + 1.5, &mut count_allies);
                } else {
                    spatial.for_each_ground_unit(pos_x, pos_z, my_r * 4.5 + 1.5, &mut count_allies);
                }
            }

            if is_move_like
                && dist <= crowd_r
                && prev_wall_ticks == 0
                && (direct_arrived_blocker
                    || blocking_allies >= 2
                    || (units.stuck_ticks[i] >= 10 && blocking_allies >= 1))
            {
                reached_goal = true;
                flags &= !UNIT_FLAG_MOVING;
            } else {
                let (mut steer_x, mut steer_z) = if let Some(layer) = NavLayer::for_unit(kind) {
                    if dist_sq > 9.0
                        && (prev_wall_ticks == 0
                            || !terrain.is_unit_footprint_passable(
                                kind,
                                pos_x + goal_dir_x * (my_r * 2.5),
                                pos_z + goal_dir_z * (my_r * 2.5),
                                kind.footprint_clearance_margin(),
                            ))
                    {
                        flow_fields
                            .sample_direction(layer, pos_x, pos_z, target_x, target_z, terrain)
                    } else {
                        (goal_dir_x, goal_dir_z)
                    }
                } else {
                    (goal_dir_x, goal_dir_z)
                };

                let margin = kind.footprint_clearance_margin();
                let can_move_to = |cx: f32, cz: f32| -> bool {
                    kind.is_air()
                        || is_unit_footprint_fully_clear(
                            terrain, buildings, spatial, kind, cx, cz, margin,
                        )
                };

                // Local avoidance, forward-cone detour detection & separation steering via spatial hash
                let sep_r = (my_r * 3.0).max(2.0);
                let mut sep_x = 0.0_f32;
                let mut sep_z = 0.0_f32;
                let my_team = units.team[i];
                let base_dir_x = steer_x;
                let base_dir_z = steer_z;

                // Track closest slower/stationary/oncoming friendly blocker in the forward cone
                // (dist_sq, is_stationary, is_static_wall, is_oncoming, to_x, to_z)
                let mut closest_blocker: Option<(f32, bool, bool, bool, f32, f32)> = None;
                // Track an approaching friendly Tank when we are an unfortified Infantry/Engineer
                // holding or near a FormationSlot so we politely sidestep perpendicular to its path!
                let mut incoming_ally_tank: Option<(f32, f32, f32)> = None; // (dist_sq, tank_vx, tank_vz)
                let my_nominal_speed = kind.move_speed();

                let mut sep_visit = |oi: usize| {
                    if oi == i {
                        return;
                    }
                    let of = units.flags[oi];
                    if (of & UNIT_FLAG_ALIVE) == 0
                        || (of & (UNIT_FLAG_GARRISONED | UNIT_FLAG_DOCKED)) != 0
                    {
                        return;
                    }
                    let kind_o = UnitKind::from_u8(units.kind[oi]).unwrap_or(UnitKind::Infantry);
                    let same_team = units.team[oi] == my_team;
                    // Tanks stay on course to crush unfortified enemy Infantry/Engineers
                    if kind == UnitKind::Tank
                        && !same_team
                        && matches!(kind_o, UnitKind::Infantry | UnitKind::Engineer)
                        && (of & UNIT_FLAG_FORTIFIED) == 0
                    {
                        return;
                    }
                    let to_x = units.pos_x[oi] - pos_x;
                    let to_z = units.pos_z[oi] - pos_z;
                    let d_sq = to_x * to_x + to_z * to_z;

                    // Infantry/Engineer yield proactively to an oncoming moving allied Tank whose
                    // corridor actually intersects us, so heavy armor rolls cleanly to the front rank!
                    if is_formation_slot
                        && same_team
                        && matches!(kind, UnitKind::Infantry | UnitKind::Engineer)
                        && kind_o == UnitKind::Tank
                        && (of & UNIT_FLAG_MOVING) != 0
                        && d_sq > 1e-4
                        && d_sq < 16.0
                    {
                        let ovx = units.vel_x[oi];
                        let ovz = units.vel_z[oi];
                        let ospd_sq = ovx * ovx + ovz * ovz;
                        if ospd_sq > 0.25 {
                            let ospd = ospd_sq.sqrt();
                            let tdx = ovx / ospd;
                            let tdz = ovz / ospd;
                            // Vector from Tank toward us is (-to_x, -to_z)
                            let along = (-to_x) * tdx + (-to_z) * tdz;
                            let lateral = ((-to_x) * (-tdz) + (-to_z) * tdx).abs();
                            if along > 0.0
                                && lateral < (my_r + kind_o.radius()) * 1.55
                                && incoming_ally_tank.is_none_or(|t| d_sq < t.0)
                            {
                                incoming_ally_tank = Some((d_sq, ovx, ovz));
                            }
                        }
                    }

                    let pair_mult = if same_team {
                        if is_formation_slot {
                            // Tanks keep crisp path through allied foot soldiers who step aside
                            if kind == UnitKind::Tank
                                && matches!(kind_o, UnitKind::Infantry | UnitKind::Engineer)
                                && (of & (UNIT_FLAG_FORTIFIED | UNIT_FLAG_FORTIFYING)) == 0
                            {
                                1.10
                            } else if kind == UnitKind::Tank && kind_o == UnitKind::Tank {
                                1.32
                            } else {
                                1.35
                            }
                        } else if kind == UnitKind::Tank && kind_o == UnitKind::Tank {
                            1.44
                        } else {
                            1.48
                        }
                    } else {
                        1.28
                    };
                    let pair_r = (my_r + kind_o.radius()) * pair_mult;
                    if d_sq > 1e-4 && d_sq < pair_r * pair_r {
                        let d = d_sq.sqrt();
                        let push = (pair_r - d) / pair_r;
                        sep_x -= (to_x / d) * push;
                        sep_z -= (to_z / d) * push;
                    }
                    // Detect slower, stationary, or oncoming friendly blocker ahead in our forward cone
                    if same_team {
                        // Rolling FormationSlot Tanks let allied foot soldiers sidestep instead of swerving wide
                        let tank_passing_inf = is_formation_slot
                            && kind == UnitKind::Tank
                            && matches!(kind_o, UnitKind::Infantry | UnitKind::Engineer)
                            && (of & (UNIT_FLAG_FORTIFIED | UNIT_FLAG_FORTIFYING)) == 0;
                        if !tank_passing_inf {
                            let cone_mult = if prev_wall_ticks > 0 {
                                2.35
                            } else if is_formation_slot {
                                1.75
                            } else {
                                1.90
                            };
                            let cone_r = (my_r + kind_o.radius()) * cone_mult;
                            if d_sq > 1e-4 && d_sq < cone_r * cone_r {
                                let d = d_sq.sqrt();
                                let (ref_dir_x, ref_dir_z) = if prev_wall_ticks > 0 {
                                    (goal_dir_x, goal_dir_z)
                                } else {
                                    (base_dir_x, base_dir_z)
                                };
                                let fwd = (to_x * ref_dir_x + to_z * ref_dir_z) / d;
                                let o_fwd_speed =
                                    units.vel_x[oi] * ref_dir_x + units.vel_z[oi] * ref_dir_z;
                                let o_stat = (of & UNIT_FLAG_MOVING) == 0
                                    || (of & (UNIT_FLAG_FORTIFIED | UNIT_FLAG_FORTIFYING)) != 0;
                                let o_is_fort =
                                    (of & (UNIT_FLAG_FORTIFIED | UNIT_FLAG_FORTIFYING)) != 0;
                                let o_ally_bypassing =
                                    units.wall_bypass_ticks.get(oi).copied().unwrap_or(0) > 0
                                        && units.wall_bypass_side.get(oi).copied().unwrap_or(0)
                                            != 0;
                                let o_idle_wall = (of & UNIT_FLAG_MOVING) == 0
                                    && (units.order_queue[oi].is_empty()
                                        || matches!(
                                            units.order_queue[oi].front(),
                                            Some(UnitOrder::AttackEntity { .. })
                                        ));
                                // For `FormationSlot` orders, only treat immobile fortified walls
                                // (or allies already bypassing one) as a static wall so unfortified
                                // formation squadmates keep using smooth courtesy-sidestep without thrash!
                                let o_static_wall = if is_formation_slot {
                                    o_is_fort || o_ally_bypassing
                                } else {
                                    o_is_fort || o_ally_bypassing || o_idle_wall
                                };
                                let o_oncoming = !o_stat && o_fwd_speed < -0.25;
                                let o_spd_sq = units.vel_x[oi] * units.vel_x[oi]
                                    + units.vel_z[oi] * units.vel_z[oi];
                                // When already committed to a friendly-wall bypass lane, ignore
                                // squadmates briskly moving along the same bypass lane!
                                let o_slow_blocker = if prev_wall_side != 0 {
                                    o_static_wall || o_spd_sq < (my_nominal_speed * 0.35).powi(2)
                                } else {
                                    o_stat || o_oncoming || o_fwd_speed < my_nominal_speed * 0.55
                                };
                                let min_fwd = if prev_wall_ticks > 0 && o_static_wall {
                                    0.25
                                } else {
                                    0.55
                                };
                                let perp = (to_x * (-ref_dir_z) + to_z * ref_dir_x).abs();
                                let in_corridor =
                                    !o_static_wall || perp < (my_r + kind_o.radius()) * 1.44;
                                if fwd > min_fwd
                                    && in_corridor
                                    && o_slow_blocker
                                    && closest_blocker.is_none_or(|b| d_sq < b.0)
                                {
                                    closest_blocker =
                                        Some((d_sq, o_stat, o_static_wall, o_oncoming, to_x, to_z));
                                }
                            }
                        }
                    }
                };
                if kind.is_air() {
                    spatial.for_each_air_unit(pos_x, pos_z, sep_r + 1.8, &mut sep_visit);
                } else {
                    spatial.for_each_ground_unit(pos_x, pos_z, sep_r + 1.8, &mut sep_visit);
                }

                // Cap separation bias so units glide smoothly without oscillating; fade separation
                // gently in the final 1.2 tiles of a FormationSlot so settled neighbors don't pull off-slot.
                let sep_len = (sep_x * sep_x + sep_z * sep_z).sqrt();
                if sep_len > 0.45 {
                    sep_x *= 0.45 / sep_len;
                    sep_z *= 0.45 / sep_len;
                }
                let sep_weight = if is_formation_slot && dist < 1.6 {
                    0.40 * (dist / 1.6).clamp(0.15, 1.0)
                } else {
                    0.40
                };
                steer_x += sep_x * sep_weight;
                steer_z += sep_z * sep_weight;

                // Proactive armor-courtesy sidestep: if an allied Tank is bearing down on us,
                // step cleanly perpendicular to the Tank's travel line until it clears!
                let mut yield_behind_blocker = false;
                if let Some((_, tvx, tvz)) = incoming_ally_tank {
                    let tlen = (tvx * tvx + tvz * tvz).sqrt().max(1e-4);
                    let tdx = tvx / tlen;
                    let tdz = tvz / tlen;
                    // Perpendiculars to Tank velocity
                    let perp_x = -tdz;
                    let perp_z = tdx;
                    let side = if (units.ids[i] & 1) == 0 { 1.0 } else { -1.0 };
                    let probe = 1.6_f32;
                    let pref_ok = can_move_to(
                        (pos_x + perp_x * side * probe).clamp(min_b, max_x),
                        (pos_z + perp_z * side * probe).clamp(min_b, max_z),
                    );
                    let alt_ok = can_move_to(
                        (pos_x - perp_x * side * probe).clamp(min_b, max_x),
                        (pos_z - perp_z * side * probe).clamp(min_b, max_z),
                    );
                    let chosen = if pref_ok {
                        side
                    } else if alt_ok {
                        -side
                    } else {
                        side
                    };
                    steer_x = perp_x * chosen;
                    steer_z = perp_z * chosen;
                } else if let Some((
                    b_d_sq,
                    b_stationary,
                    b_static_wall,
                    b_oncoming,
                    _b_to_x,
                    _b_to_z,
                )) = closest_blocker
                {
                    let left_x = -base_dir_z;
                    let left_z = base_dir_x;
                    let probe_d = (my_r * 2.2).max(1.3);

                    // Friendly-Wall Flank-Bypass Scanner (#2 + tick-14595 fix): works for BOTH
                    // `Move` and `FormationSlot` orders when hitting a fortified/idle friendly wall
                    // (excluding units already settling right at their final goal/slot!).
                    let b_goal_sq =
                        (pos_x + _b_to_x - target_x).powi(2) + (pos_z + _b_to_z - target_z).powi(2);
                    let settling_at_goal = if is_formation_slot {
                        dist <= 4.5 || b_goal_sq <= 5.0 * 5.0
                    } else {
                        is_move_like
                            && ((dist <= crowd_r && blocking_allies > 0)
                                || b_goal_sq <= arrived_blob_r_sq)
                    };
                    let flank_scan = if !kind.is_air()
                        && !b_oncoming
                        && !settling_at_goal
                        && (b_static_wall || prev_wall_ticks > 0)
                    {
                        crate::wall_pathing::scan_friendly_wall_flank(
                            i,
                            kind,
                            my_team,
                            pos_x,
                            pos_z,
                            goal_dir_x,
                            goal_dir_z,
                            prev_wall_side,
                            units,
                            terrain,
                            spatial,
                            can_move_to,
                        )
                    } else {
                        crate::wall_pathing::FlankScanResult::Blocked
                    };

                    match flank_scan {
                        crate::wall_pathing::FlankScanResult::ClearAhead => {
                            // Wide passable gap straight ahead (e.g. sparse fortified Infantry):
                            // cancel any stale wall-bypass commitment and drive cleanly through!
                            out_wall_side = 0;
                            out_wall_ticks = 0;
                        }
                        crate::wall_pathing::FlankScanResult::Bypass(plan) => {
                            let single_unit_thresh = (my_r * 2.6).max(2.2);
                            let tight_bump_sq = (my_r * 3.6).powi(2);
                            let scallop_sq = ((my_r + 0.55) * 1.72).powi(2);
                            if plan.gap_dist <= single_unit_thresh {
                                // Single stationary blocker / scattered cluster edge: if a Tank
                                // on a Move order is already nose-to-sandbag, peel slightly away
                                // from the blocker normal; keep FormationSlot & Infantry arcs crisp!
                                if kind == UnitKind::Tank
                                    && !is_formation_slot
                                    && b_d_sq < scallop_sq
                                {
                                    steer_x = plan.tangent_x * 0.88 - plan.normal_x * 0.47;
                                    steer_z = plan.tangent_z * 0.88 - plan.normal_z * 0.47;
                                } else {
                                    steer_x = base_dir_x * 0.64 + plan.tangent_x * 0.77;
                                    steer_z = base_dir_z * 0.64 + plan.tangent_z * 0.77;
                                }
                                if prev_wall_ticks > 0 {
                                    out_wall_side = if plan.side > 0.0 { 1 } else { -1 };
                                    out_wall_ticks = prev_wall_ticks.saturating_sub(1);
                                }
                            } else {
                                // Multi-unit friendly wall: commit flank side & glide smoothly along
                                // the true wall-face tangent (`plan.tangent_x/z`) around the open end!
                                // If tucked inside the separation scallop between two wall units, blend
                                // strongly outward along `-plan.normal` so the unit steps cleanly outside
                                // the wall's separation envelope instead of catching on the next unit!
                                out_wall_side = if plan.side > 0.0 { 1 } else { -1 };
                                out_wall_ticks = 32;
                                let away_w = if b_d_sq < scallop_sq {
                                    0.65
                                } else if b_d_sq < tight_bump_sq {
                                    0.30
                                } else {
                                    0.0
                                };
                                steer_x =
                                    plan.tangent_x * (1.0 - away_w * 0.30) - plan.normal_x * away_w;
                                steer_z =
                                    plan.tangent_z * (1.0 - away_w * 0.30) - plan.normal_z * away_w;
                            }
                        }
                        crate::wall_pathing::FlankScanResult::Blocked => {
                            // Right-Hand Rule (COLREGs): oncoming units BOTH bear right (-1.0) so they
                            // pass port-to-port with 0 deadlock & 0 thrash; steady per-unit sign otherwise.
                            let prefer_left = if b_oncoming {
                                false
                            } else if prev_wall_side != 0 {
                                prev_wall_side > 0
                            } else {
                                (units.ids[i] & 1) == 0
                            };
                            let mut detoured = false;
                            // Try gentle 44° arc first, then wider 74° arc on FormationSlot for narrow banks
                            let arcs: &[(f32, f32)] = if is_formation_slot {
                                &[(0.72, 0.69), (0.28, 0.96)]
                            } else {
                                &[(0.72, 0.69), (0.18, 0.98)]
                            };
                            for &(fwd_w, side_w) in arcs {
                                let left_ok = can_move_to(
                                    (pos_x + (base_dir_x * fwd_w + left_x * side_w) * probe_d)
                                        .clamp(min_b, max_x),
                                    (pos_z + (base_dir_z * fwd_w + left_z * side_w) * probe_d)
                                        .clamp(min_b, max_z),
                                );
                                let right_ok = can_move_to(
                                    (pos_x + (base_dir_x * fwd_w - left_x * side_w) * probe_d)
                                        .clamp(min_b, max_x),
                                    (pos_z + (base_dir_z * fwd_w - left_z * side_w) * probe_d)
                                        .clamp(min_b, max_z),
                                );
                                if left_ok || right_ok {
                                    let side = if (prefer_left && left_ok) || !right_ok {
                                        1.0_f32
                                    } else {
                                        -1.0_f32
                                    };
                                    steer_x = base_dir_x * fwd_w + left_x * side * side_w;
                                    steer_z = base_dir_z * fwd_w + left_z * side * side_w;
                                    detoured = true;
                                    break;
                                }
                            }
                            if !detoured
                                && b_stationary
                                && b_d_sq < (my_r * 3.0).powi(2)
                                && !is_formation_slot
                            {
                                // No passable detour around a stationary ally -> yield cleanly instead of shoving!
                                yield_behind_blocker = true;
                            }
                        }
                    }
                } else if !kind.is_air()
                    && prev_wall_ticks > 0
                    && prev_wall_side != 0
                    && (!is_formation_slot || dist > 3.5)
                {
                    // Rounding the corner of a friendly wall: keep flank memory alive until we
                    // have strictly passed the wall-end unit's plane (`fwd < -0.6`), never cutting
                    // diagonally back into the corner unit!
                    out_wall_side = prev_wall_side;
                    out_wall_ticks = prev_wall_ticks - 1;
                    let left_x = -goal_dir_z;
                    let left_z = goal_dir_x;
                    let side_f = prev_wall_side as f32;
                    let mut corner_vec: Option<(f32, f32, f32, f32)> = None; // (d_sq, ox, oz, inward)
                    let probe_r = (my_r * 4.8).max(4.0);
                    spatial.for_each_ground_unit(pos_x, pos_z, probe_r + 1.5, |oi| {
                        if oi == i || units.team[oi] != my_team {
                            return;
                        }
                        let of = units.flags[oi];
                        if (of & UNIT_FLAG_ALIVE) == 0
                            || (of & (UNIT_FLAG_GARRISONED | UNIT_FLAG_DOCKED)) != 0
                        {
                            return;
                        }
                        let ko = UnitKind::from_u8(units.kind[oi]).unwrap_or(UnitKind::Infantry);
                        let is_wall = (of & (UNIT_FLAG_FORTIFIED | UNIT_FLAG_FORTIFYING)) != 0
                            || ((of & UNIT_FLAG_MOVING) == 0
                                && (units.order_queue[oi].is_empty()
                                    || matches!(
                                        units.order_queue[oi].front(),
                                        Some(UnitOrder::AttackEntity { .. })
                                    )));
                        if !is_wall {
                            return;
                        }
                        let ox = units.pos_x[oi] - pos_x;
                        let oz = units.pos_z[oi] - pos_z;
                        let d_sq = ox * ox + oz * oz;
                        let chk = (my_r + ko.radius()) * 3.15;
                        if d_sq > 1e-4 && d_sq < chk * chk {
                            let fwd = ox * goal_dir_x + oz * goal_dir_z;
                            let inward = -(ox * left_x + oz * left_z) * side_f;
                            if fwd > -0.65 && corner_vec.is_none_or(|c| d_sq < c.0) {
                                corner_vec = Some((d_sq, ox, oz, inward));
                            }
                        }
                    });
                    if let Some((cd_sq, cox, coz, inward)) = corner_vec {
                        let cd = cd_sq.sqrt().max(1e-4);
                        let cnx = cox / cd;
                        let cnz = coz / cd;
                        let (cand_sx, cand_sz, next_ticks) = if inward < 0.35 {
                            // Still approaching the end of a diagonal/offset wall in our flank
                            // direction: keep gliding smoothly outward along `left * side_f` (and
                            // away from the wall normal) until we genuinely clear the corner unit!
                            (
                                left_x * side_f * 0.92 - cnx * 0.32,
                                left_z * side_f * 0.92 - cnz * 0.32,
                                out_wall_ticks.max(12),
                            )
                        } else {
                            // Past the corner unit laterally: sweep cleanly forward around it!
                            let mut tx = -cnz;
                            let mut tz = cnx;
                            if tx * goal_dir_x + tz * goal_dir_z < 0.0 {
                                tx = -tx;
                                tz = -tz;
                            }
                            (
                                tx * 0.94 - cnx * 0.25,
                                tz * 0.94 - cnz * 0.25,
                                out_wall_ticks.max(10),
                            )
                        };
                        let clen = (cand_sx * cand_sx + cand_sz * cand_sz).sqrt().max(1e-4);
                        let probe = (my_r * 2.1).max(1.15);
                        let px_probe = (pos_x + (cand_sx / clen) * probe).clamp(min_b, max_x);
                        let pz_probe = (pos_z + (cand_sz / clen) * probe).clamp(min_b, max_z);
                        if can_move_to(px_probe, pz_probe) {
                            steer_x = cand_sx;
                            steer_z = cand_sz;
                            out_wall_ticks = next_ticks;
                        } else {
                            // Corner-rounding tangent runs straight into a building/terrain wall
                            // (e.g., pinched between a Barracks and a fortified cluster): drop stale
                            // wall-bypass state so obstacle-aware escape can take the open side!
                            out_wall_side = 0;
                            out_wall_ticks = 0;
                        }
                    }
                }

                let slen = (steer_x * steer_x + steer_z * steer_z).sqrt();
                if slen > 1e-4 {
                    steer_x /= slen;
                    steer_z /= slen;
                }

                // Helper: true if `(qx, qz)` overlaps a stationary/fortified same-team unit.
                let is_static_ally_at = |qx: f32, qz: f32| -> bool {
                    if kind.is_air() {
                        return false;
                    }
                    let mut hit = false;
                    spatial.for_each_ground_unit(qx, qz, my_r + 1.85, |oi| {
                        if hit || oi == i || units.team[oi] != my_team {
                            return;
                        }
                        let of = units.flags[oi];
                        if (of & UNIT_FLAG_ALIVE) == 0
                            || (of & (UNIT_FLAG_GARRISONED | UNIT_FLAG_DOCKED)) != 0
                        {
                            return;
                        }
                        let is_static = (of & (UNIT_FLAG_FORTIFIED | UNIT_FLAG_FORTIFYING)) != 0
                            || (of & UNIT_FLAG_MOVING) == 0;
                        if !is_static {
                            return;
                        }
                        let ko = UnitKind::from_u8(units.kind[oi]).unwrap_or(UnitKind::Infantry);
                        let r_min = (my_r + ko.radius()) * 1.32;
                        let adx = units.pos_x[oi] - qx;
                        let adz = units.pos_z[oi] - qz;
                        if adx * adx + adz * adz < r_min * r_min {
                            hit = true;
                        }
                    });
                    hit
                };

                // Systematic Anti-Oscillation & Smart Pinch Escape (ground units):
                // Replaces blind ±0.85 rad stuck peel with obstacle-aware 12-direction escape
                // probing, heading commitment, and zero-jitter settling when truly boxed in!
                if !kind.is_air() && !yield_behind_blocker && !(is_formation_slot && dist < 3.0) {
                    let probe1 = (my_r * 2.0).max(1.1);
                    let probe2 = (my_r * 4.2).max(2.3);
                    let dir_clear = |ax: f32, az: f32, d: f32| -> bool {
                        let qx = (pos_x + ax * d).clamp(min_b, max_x);
                        let qz = (pos_z + az * d).clamp(min_b, max_z);
                        can_move_to(qx, qz) && !is_static_ally_at(qx, qz)
                    };

                    let find_pinch_escape = || -> Option<f32> {
                        let prev_vx = units.vel_x[i];
                        let prev_vz = units.vel_z[i];
                        let prev_spd = (prev_vx * prev_vx + prev_vz * prev_vz).sqrt();
                        let (pvx, pvz) = if prev_spd > 0.25 {
                            (prev_vx / prev_spd, prev_vz / prev_spd)
                        } else {
                            (0.0, 0.0)
                        };
                        let probe3 = probe2 * 1.65;
                        let probe4 = probe2 * 2.40;
                        let mut best: Option<(f32, f32)> = None;
                        // Pass 0: require 2-step clearance (`probe1` & `probe2`); Pass 1: `probe1` only
                        for require_far in [true, false] {
                            for k in 0..12 {
                                let ang = (k as f32) * (TAU / 12.0);
                                let ax = ang.cos();
                                let az = ang.sin();
                                if !dir_clear(ax, az, probe1) {
                                    continue;
                                }
                                if require_far && !dir_clear(ax, az, probe2) {
                                    continue;
                                }
                                // Reward genuinely deep open corridors (e.g. passing around a
                                // 4x4 building + fortified cluster) and strongly align with true
                                // `goal_dir` rather than the flow-field direction that led into the pinch!
                                let mut depth_bonus = 0.0_f32;
                                if dir_clear(ax, az, probe3) {
                                    depth_bonus += 0.55;
                                    if dir_clear(ax, az, probe4) {
                                        depth_bonus += 0.55;
                                    }
                                }
                                let goal_align = ax * goal_dir_x + az * goal_dir_z;
                                let persist = ax * pvx + az * pvz;
                                // Slight penalty for going straight back along the flow-field ray
                                // when that direction differs from `goal_dir` and caused a pinch
                                let ff_trap_pen =
                                    if (base_dir_x * goal_dir_x + base_dir_z * goal_dir_z) < 0.65
                                        && (ax * base_dir_x + az * base_dir_z) > 0.70
                                    {
                                        -0.65
                                    } else {
                                        0.0
                                    };
                                let score =
                                    goal_align * 1.25 + persist * 0.25 + depth_bonus + ff_trap_pen;
                                if best.is_none_or(|b| score > b.0) {
                                    best = Some((score, ang));
                                }
                            }
                            if best.is_some() {
                                break;
                            }
                        }
                        best.map(|(_, ang)| ang)
                    };

                    if prev_settle_ticks > 0 {
                        // Boxed-in settle cooldown: stay 100% still (`vel = 0`, zero jitter) until
                        // cooldown ticks down or a periodic re-check discovers an open escape gap!
                        let recheck = prev_settle_ticks == 1 || prev_settle_ticks.is_multiple_of(6);
                        if recheck {
                            if let Some(esc_ang) = find_pinch_escape() {
                                out_escape_heading = esc_ang;
                                out_escape_ticks = 44;
                                out_settle_ticks = 0;
                                out_wall_side = 0;
                                out_wall_ticks = 0;
                                steer_x = esc_ang.cos();
                                steer_z = esc_ang.sin();
                            } else {
                                out_settle_ticks = prev_settle_ticks.saturating_sub(1).max(6);
                                yield_behind_blocker = true;
                            }
                        } else {
                            out_settle_ticks = prev_settle_ticks - 1;
                            yield_behind_blocker = true;
                        }
                    } else if prev_escape_ticks > 0 {
                        let ex = prev_escape_heading.cos();
                        let ez = prev_escape_heading.sin();
                        // Release early ONLY once the true `goal_dir` corridor is completely clear
                        // (3 depth probes: `probe1`, `probe2`, `probe2 * 1.55`) — NEVER abort escape
                        // to follow a static flow field back into the fortified cluster we just fled!
                        let goal_corridor_open = prev_escape_ticks <= 36
                            && dir_clear(goal_dir_x, goal_dir_z, probe1)
                            && dir_clear(goal_dir_x, goal_dir_z, probe2)
                            && dir_clear(goal_dir_x, goal_dir_z, probe2 * 1.55);
                        if goal_corridor_open {
                            // Clear of the building/cluster corner: steer smoothly toward goal!
                            steer_x = goal_dir_x;
                            steer_z = goal_dir_z;
                            out_escape_ticks = 0;
                            out_wall_side = 0;
                            out_wall_ticks = 0;
                        } else if dir_clear(ex, ez, probe1) {
                            steer_x = ex;
                            steer_z = ez;
                            out_escape_heading = prev_escape_heading;
                            out_escape_ticks = prev_escape_ticks - 1;
                            out_wall_side = 0;
                            out_wall_ticks = 0;
                        } else if let Some(esc_ang) = find_pinch_escape() {
                            steer_x = esc_ang.cos();
                            steer_z = esc_ang.sin();
                            out_escape_heading = esc_ang;
                            out_escape_ticks = 44;
                            out_wall_side = 0;
                            out_wall_ticks = 0;
                        } else {
                            out_escape_ticks = 0;
                            out_settle_ticks = 12;
                            yield_behind_blocker = true;
                        }
                    } else if (out_wall_side == 0
                        && units.stuck_ticks.get(i).copied().unwrap_or(0) >= 10)
                        || prev_osc_ticks
                            >= if out_wall_side != 0 || is_formation_slot {
                                7
                            } else {
                                4
                            }
                    {
                        if let Some(esc_ang) = find_pinch_escape() {
                            steer_x = esc_ang.cos();
                            steer_z = esc_ang.sin();
                            out_escape_heading = esc_ang;
                            out_escape_ticks = 48;
                            out_wall_side = 0;
                            out_wall_ticks = 0;
                        } else {
                            // Completely boxed in on all 360° -> settle cleanly to vel=0 (0 vibration!)
                            out_settle_ticks = 12;
                            out_wall_side = 0;
                            out_wall_ticks = 0;
                            yield_behind_blocker = true;
                        }
                    }
                }

                if yield_behind_blocker {
                    flags &= !UNIT_FLAG_MOVING;
                    yielding_to_ally = true;
                    if is_move_like && dist <= crowd_r {
                        reached_goal = true;
                    }
                } else {
                    let desired_heading = steer_z.atan2(steer_x);
                    let cell = terrain.cell_at_world(pos_x, pos_z);
                    let supp = units
                        .suppression
                        .get(i)
                        .copied()
                        .unwrap_or(0.0)
                        .clamp(0.0, 1.0);
                    let supp_speed_mult = if matches!(kind, UnitKind::Infantry | UnitKind::Engineer)
                    {
                        1.0 - SUPPRESSION_MOVE_SLOW_MAX * supp
                    } else {
                        1.0
                    };
                    let base_speed =
                        kind.move_speed() * cell.speed_multiplier(kind) * supp_speed_mult;

                    // Infantry keep facing their active/recent combat target (even while walking
                    // backwards or strafing!) and smoothly turn back to movement velocity after
                    // 12 ticks (0.6 s) without a combat target. Foot soldiers step immediately
                    // along `desired_heading` (no vehicle-style U-turn overshoot).
                    let inf_combat_facing =
                        kind == UnitKind::Infantry && units.no_target_ticks[i] < 12;
                    let heli_retreating = kind == UnitKind::Helicopter
                        && units.heli_retreat_mode[i] != 0
                        && matches!(
                            front_order,
                            Some(UnitOrder::Move { .. } | UnitOrder::FormationSlot { .. })
                        );
                    let heli_combat_facing = kind == UnitKind::Helicopter
                        && units.no_target_ticks[i] < 12
                        && !heli_retreating;
                    let pre_heading_err = wrap_angle(desired_heading - hull).abs();
                    let tank_zero_vel = (units.vel_x[i] * units.vel_x[i]
                        + units.vel_z[i] * units.vel_z[i])
                        <= 0.25 * 0.25;
                    // #17: Tanks smoothly pivot in place when stopped (`vel <= 0.25`), settling
                    // into a FormationSlot, OR facing into a friendly wall/sandbag while
                    // initiating a wall-bypass turn!
                    let pivoting_in_place = (kind == UnitKind::Tank
                        && ((pre_heading_err > 0.85
                            && out_wall_side == 0
                            && (tank_zero_vel || is_formation_slot))
                            || (out_wall_side != 0 && pre_heading_err > 1.35)))
                        || (is_formation_slot
                            && kind == UnitKind::Helicopter
                            && !heli_combat_facing
                            && pre_heading_err > 0.85);
                    let turn_rate =
                        if (pivoting_in_place && is_formation_slot) || out_wall_side != 0 {
                            kind.hull_turn_rate() * 1.35
                        } else {
                            kind.hull_turn_rate()
                        };
                    // Foot soldiers stepping sideways for an allied Tank strafe smoothly without
                    // spinning their torso 180° back and forth (0 angular thrash).
                    let sidestepping_for_armor = incoming_ally_tank.is_some()
                        && matches!(kind, UnitKind::Infantry | UnitKind::Engineer);
                    if !inf_combat_facing && !heli_combat_facing && !sidestepping_for_armor {
                        hull = turn_toward(hull, desired_heading, turn_rate * dt);
                    }
                    let move_heading = match kind {
                        UnitKind::Infantry | UnitKind::Engineer => desired_heading,
                        UnitKind::Tank => hull,
                        UnitKind::Helicopter => {
                            if heli_combat_facing {
                                // Strafe/reverse along `desired_heading` while nose stays locked on target
                                desired_heading
                            } else {
                                hull
                            }
                        }
                    };

                    // FormationSlot exact arrival snap & smooth deceleration (0 overshoot, 0 orbiting)
                    let post_heading_err = wrap_angle(desired_heading - hull).abs();
                    if is_formation_slot
                        && dist <= base_speed * dt * 1.15
                        && (matches!(kind, UnitKind::Infantry | UnitKind::Engineer)
                            || heli_combat_facing
                            || post_heading_err < 0.90)
                        && can_move_to(target_x, target_z)
                    {
                        pos_x = target_x;
                        pos_z = target_z;
                        if let Some(slot_facing) = formation_facing {
                            if !inf_combat_facing && !heli_combat_facing {
                                hull = turn_toward(hull, slot_facing, kind.hull_turn_rate() * dt);
                            }
                        }
                        // Hold slot quietly for 1+ ticks until nearby teammates finish passing
                        flags &= !UNIT_FLAG_MOVING;
                    } else if pivoting_in_place {
                        // Tracked Tank / Helicopter pivots cleanly on the spot before rolling out
                        // (prevents wide U-turn arcs & neighbor collisions on 90°/180° turns).
                        flags |= UNIT_FLAG_MOVING;
                        yielding_to_ally = true;
                    } else {
                        let mut speed = base_speed;
                        if kind == UnitKind::Helicopter {
                            // Slower off-axis strafing/reversing when moving away from helicopter nose facing
                            speed *=
                                crate::combat::helicopter_strafe_speed_mult(move_heading, hull);
                        }
                        if is_formation_slot {
                            // Decelerate smoothly in the final 1.35 tiles for crisp slot settling
                            let decel_r = (base_speed * 0.42).max(1.35);
                            if dist < decel_r {
                                speed *= (dist / decel_r).clamp(0.32, 1.0);
                            }
                            // Slow forward roll while finishing a medium vehicle turn
                            if matches!(kind, UnitKind::Tank | UnitKind::Helicopter)
                                && post_heading_err > 0.35
                            {
                                speed *= (1.0 - (post_heading_err - 0.35) / 0.65).clamp(0.25, 1.0);
                            }
                        }

                        let mut step_vx = move_heading.cos() * speed;
                        let mut step_vz = move_heading.sin() * speed;

                        // Kill vibration via convoy velocity matching: clamp inward closing speed toward
                        // any adjacent friendly unit to at most that ally's outward speed (0 if stationary)!
                        let mut blocked_by_ally = false;
                        let mut blocked_by_static_ally = false;
                        let mut primary_block_n: Option<(f32, f32)> = None;
                        let mut damp_inward = |oi: usize| {
                            if oi == i || units.team[oi] != my_team {
                                return;
                            }
                            let of = units.flags[oi];
                            if (of & UNIT_FLAG_ALIVE) == 0
                                || (of & (UNIT_FLAG_GARRISONED | UNIT_FLAG_DOCKED)) != 0
                            {
                                return;
                            }
                            let ko =
                                UnitKind::from_u8(units.kind[oi]).unwrap_or(UnitKind::Infantry);
                            let contact_mult = if is_formation_slot {
                                // Slightly tighter active-transit clearance so units pass smoothly
                                // between adjacent formation columns without wedging; friendly Tanks
                                // roll smoothly past allied Infantry who step aside and re-seat.
                                if kind == UnitKind::Tank
                                    && matches!(ko, UnitKind::Infantry | UnitKind::Engineer)
                                    && (of & (UNIT_FLAG_FORTIFIED | UNIT_FLAG_FORTIFYING)) == 0
                                {
                                    1.06
                                } else if kind == UnitKind::Tank && ko == UnitKind::Tank {
                                    1.24
                                } else {
                                    1.28
                                }
                            } else if kind == UnitKind::Tank && ko == UnitKind::Tank {
                                1.39
                            } else {
                                1.43
                            };
                            let contact_r = (my_r + ko.radius()) * contact_mult;
                            let ax = units.pos_x[oi] - pos_x;
                            let az = units.pos_z[oi] - pos_z;
                            let d_sq = ax * ax + az * az;
                            if d_sq > 1e-6 && d_sq < contact_r * contact_r {
                                let d = d_sq.sqrt();
                                let nx = ax / d;
                                let nz = az / d;
                                let vn = step_vx * nx + step_vz * nz;
                                let ally_vn =
                                    (units.vel_x[oi] * nx + units.vel_z[oi] * nz).max(0.0);
                                if vn > ally_vn {
                                    let excess = vn - ally_vn;
                                    step_vx -= nx * excess;
                                    step_vz -= nz * excess;
                                    blocked_by_ally = true;
                                    if (of & (UNIT_FLAG_FORTIFIED | UNIT_FLAG_FORTIFYING)) != 0 {
                                        blocked_by_static_ally = true;
                                    }
                                    if primary_block_n.is_none() {
                                        primary_block_n = Some((nx, nz));
                                    }
                                }
                            }
                        };
                        if kind.is_air() {
                            spatial.for_each_air_unit(
                                pos_x,
                                pos_z,
                                my_r * 3.0 + 1.5,
                                &mut damp_inward,
                            );
                        } else {
                            spatial.for_each_ground_unit(
                                pos_x,
                                pos_z,
                                my_r * 3.0 + 1.5,
                                &mut damp_inward,
                            );
                        }

                        // If a FormationSlot, Wall-Bypass, or in-transit Move unit (`dist > crowd_r`)
                        // got head-on blocked by a friendly ally, apply a smooth tangential courtesy
                        // slide (trying BOTH sides if the preferred side is occupied by a static ally!)
                        // so tracked Tanks glide around scattered sandbags instead of freezing!
                        let mut eff_speed_sq = step_vx * step_vx + step_vz * step_vz;
                        if (is_formation_slot
                            || out_wall_side != 0
                            || (is_move_like && dist > crowd_r))
                            && blocked_by_ally
                            && eff_speed_sq < (speed * 0.40) * (speed * 0.40)
                        {
                            if out_wall_side != 0 {
                                step_vx = steer_x * speed * 0.72;
                                step_vz = steer_z * speed * 0.72;
                                eff_speed_sq = step_vx * step_vx + step_vz * step_vz;
                            } else if let Some((nx, nz)) = primary_block_n {
                                let tx = -nz;
                                let tz = nx;
                                let g_dot = tx * goal_dir_x + tz * goal_dir_z;
                                let pref_sign = if g_dot.abs() > 0.12 {
                                    g_dot.signum()
                                } else if (units.ids[i] & 1) == 0 {
                                    1.0
                                } else {
                                    -1.0
                                };
                                let signs: &[f32] = if blocked_by_static_ally {
                                    &[pref_sign, -pref_sign]
                                } else {
                                    &[pref_sign]
                                };
                                for &sign in signs {
                                    let probe_x = (pos_x + tx * sign * (my_r * 1.6).max(0.9))
                                        .clamp(min_b, max_x);
                                    let probe_z = (pos_z + tz * sign * (my_r * 1.6).max(0.9))
                                        .clamp(min_b, max_z);
                                    if is_formation_slot
                                        || (can_move_to(probe_x, probe_z)
                                            && !is_static_ally_at(probe_x, probe_z))
                                    {
                                        step_vx = tx * sign * speed * 0.65;
                                        step_vz = tz * sign * speed * 0.65;
                                        eff_speed_sq = step_vx * step_vx + step_vz * step_vz;
                                        if kind == UnitKind::Tank && blocked_by_static_ally {
                                            hull = turn_toward(
                                                hull,
                                                (tz * sign).atan2(tx * sign),
                                                kind.hull_turn_rate() * 1.35 * dt,
                                            );
                                        }
                                        break;
                                    }
                                }
                            }
                        }

                        if eff_speed_sq < (speed * 0.35) * (speed * 0.35) {
                            // Wedged behind allies with no clear tangential path -> stop cleanly (0 vibration).
                            // IMPORTANT (tick-75298 fix): only treat as polite `yielding_to_ally` when
                            // blocked by a MOVING ally! When frozen against a static/fortified ally, keep
                            // `yielding_to_ally = false` so stuck/pinch escape fires within 0.5s!
                            flags &= !UNIT_FLAG_MOVING;
                            yielding_to_ally = blocked_by_ally && !blocked_by_static_ally;
                            if blocked_by_ally
                                && is_move_like
                                && dist <= crowd_r
                                && blocking_allies > 0
                                && out_wall_side == 0
                            {
                                reached_goal = true;
                            }
                        } else {
                            let cand_x = (pos_x + step_vx * dt).clamp(min_b, max_x);
                            let cand_z = (pos_z + step_vz * dt).clamp(min_b, max_z);

                            if can_move_to(cand_x, cand_z) {
                                pos_x = cand_x;
                                pos_z = cand_z;
                                vel_x = step_vx;
                                vel_z = step_vz;
                                flags |= UNIT_FLAG_MOVING;
                            } else {
                                // Smooth normal-projected & footprint-aware tangent wall-sliding
                                // (handles building corners, 45° diagonal bridges, riverbanks, and
                                // avoids bouncing back into stationary/fortified friendly clusters!).
                                let mut slid = false;
                                if !kind.is_air() {
                                    let (tx, tz, t_viol) = terrain.footprint_clearance_vector(
                                        kind,
                                        cand_x,
                                        cand_z,
                                        my_r + margin,
                                    );
                                    let (bx, bz, b_viol) = building_aabb_clearance_vector(
                                        buildings,
                                        spatial,
                                        cand_x,
                                        cand_z,
                                        my_r + margin,
                                    );
                                    if t_viol > 0 || b_viol > 0 {
                                        let nx = tx + bx;
                                        let nz = tz + bz;
                                        let nlen = (nx * nx + nz * nz).sqrt();
                                        if nlen > 1e-4 {
                                            let ux = nx / nlen;
                                            let uz = nz / nlen;
                                            // Remove inward component along obstacle normal (-u)
                                            let vn = step_vx * ux + step_vz * uz;
                                            let mut pvx =
                                                if vn < 0.0 { step_vx - ux * vn } else { step_vx };
                                            let mut pvz =
                                                if vn < 0.0 { step_vz - uz * vn } else { step_vz };
                                            let p_len = (pvx * pvx + pvz * pvz).sqrt();
                                            if p_len < speed * 0.25 {
                                                // Head-on impact: pick tangent aligned with previous
                                                // velocity / bypass side / goal so we glide consistently.
                                                let tan_x = -uz;
                                                let tan_z = ux;
                                                let ref_x = if units.vel_x[i] * units.vel_x[i]
                                                    + units.vel_z[i] * units.vel_z[i]
                                                    > 0.25
                                                {
                                                    units.vel_x[i]
                                                } else {
                                                    goal_dir_x
                                                };
                                                let ref_z = if units.vel_x[i] * units.vel_x[i]
                                                    + units.vel_z[i] * units.vel_z[i]
                                                    > 0.25
                                                {
                                                    units.vel_z[i]
                                                } else {
                                                    goal_dir_z
                                                };
                                                let t_sign = if tan_x * ref_x + tan_z * ref_z >= 0.0
                                                {
                                                    1.0
                                                } else {
                                                    -1.0
                                                };
                                                pvx = tan_x * t_sign * speed * 0.85;
                                                pvz = tan_z * t_sign * speed * 0.85;
                                            } else {
                                                let scale = (speed * 0.85) / p_len;
                                                pvx *= scale;
                                                pvz *= scale;
                                            }
                                            let sx = (pos_x + pvx * dt).clamp(min_b, max_x);
                                            let sz = (pos_z + pvz * dt).clamp(min_b, max_z);
                                            if can_move_to(sx, sz) && !is_static_ally_at(sx, sz) {
                                                pos_x = sx;
                                                pos_z = sz;
                                                vel_x = pvx;
                                                vel_z = pvz;
                                                let ang = pvz.atan2(pvx);
                                                if !inf_combat_facing {
                                                    hull = turn_toward(
                                                        hull,
                                                        ang,
                                                        kind.hull_turn_rate() * dt,
                                                    );
                                                }
                                                flags |= UNIT_FLAG_MOVING;
                                                slid = true;
                                            }
                                        }
                                    }
                                }

                                if !slid {
                                    // Order slide probes by current velocity/bypass consistency so
                                    // wall-sliding never flips +/- tick-to-tick!
                                    let prefer_pos = if out_wall_side != 0 {
                                        out_wall_side > 0
                                    } else {
                                        let cross = move_heading.cos() * units.vel_z[i]
                                            - move_heading.sin() * units.vel_x[i];
                                        if cross.abs() > 0.15 {
                                            cross > 0.0
                                        } else {
                                            (units.ids[i] & 1) == 0
                                        }
                                    };
                                    let slide_mags: [f32; 4] = [0.35, 0.72, 1.12, 1.48];
                                    let first_s = if prefer_pos { 1.0_f32 } else { -1.0_f32 };
                                    'slide: for &mag in &slide_mags {
                                        for &s in &[first_s, -first_s] {
                                            let ang = move_heading + mag * s;
                                            let svx = ang.cos() * speed * 0.85;
                                            let svz = ang.sin() * speed * 0.85;
                                            let sx = (pos_x + svx * dt).clamp(min_b, max_x);
                                            let sz = (pos_z + svz * dt).clamp(min_b, max_z);
                                            if can_move_to(sx, sz) && !is_static_ally_at(sx, sz) {
                                                pos_x = sx;
                                                pos_z = sz;
                                                vel_x = svx;
                                                vel_z = svz;
                                                if !inf_combat_facing {
                                                    hull = turn_toward(
                                                        hull,
                                                        ang,
                                                        kind.hull_turn_rate() * dt,
                                                    );
                                                }
                                                flags |= UNIT_FLAG_MOVING;
                                                slid = true;
                                                break 'slide;
                                            }
                                        }
                                    }
                                }
                                if !slid {
                                    if can_move_to(cand_x, pos_z) {
                                        pos_x = cand_x;
                                        vel_x = step_vx;
                                        flags |= UNIT_FLAG_MOVING;
                                    } else if can_move_to(pos_x, cand_z) {
                                        pos_z = cand_z;
                                        vel_z = step_vz;
                                        flags |= UNIT_FLAG_MOVING;
                                    } else if !can_move_to(pos_x, pos_z) {
                                        // Currently grazing an edge (e.g. legacy checkpoint): steer smoothly inland
                                        let (tx, tz, _) = terrain.footprint_clearance_vector(
                                            kind,
                                            pos_x,
                                            pos_z,
                                            my_r + margin,
                                        );
                                        let (bx, bz, _) = building_aabb_clearance_vector(
                                            buildings,
                                            spatial,
                                            pos_x,
                                            pos_z,
                                            my_r + margin,
                                        );
                                        let vx = tx + bx;
                                        let vz = tz + bz;
                                        let vlen = (vx * vx + vz * vz).sqrt();
                                        if vlen > 1e-4 {
                                            let svx = (vx / vlen) * speed * 0.75;
                                            let svz = (vz / vlen) * speed * 0.75;
                                            pos_x = (pos_x + svx * dt).clamp(min_b, max_x);
                                            pos_z = (pos_z + svz * dt).clamp(min_b, max_z);
                                            vel_x = svx;
                                            vel_z = svz;
                                            flags |= UNIT_FLAG_MOVING;
                                        } else {
                                            flags &= !UNIT_FLAG_MOVING;
                                        }
                                    } else {
                                        flags &= !UNIT_FLAG_MOVING;
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    } else {
        flags &= !UNIT_FLAG_MOVING;
    }

    if kind != UnitKind::Tank {
        turret = hull;
    }

    let ground_y = terrain.sample_height(pos_x, pos_z);
    let pos_y = if kind.is_air() {
        ground_y.max(0.0) + HELI_HOVER_ALTITUDE + 0.22 * (sim_time * 2.4 + phase).sin()
    } else {
        ground_y
    };

    // Infantry stealth in Forests
    if kind == UnitKind::Infantry {
        if terrain.cell_at_world(pos_x, pos_z) == TerrainCell::Forest {
            flags |= UNIT_FLAG_STEALTH;
        } else {
            flags &= !UNIT_FLAG_STEALTH;
        }
    }

    if kind == UnitKind::Helicopter {
        if units.rocket_count[i] == 0 {
            flags |= UNIT_FLAG_LOW_AMMO;
        } else {
            flags &= !UNIT_FLAG_LOW_AMMO;
        }
    }

    UnitStepOut {
        pos_x,
        pos_y,
        pos_z,
        vel_x,
        vel_z,
        hull_heading: hull,
        turret_heading: turret,
        target_x,
        target_z,
        flags,
        has_manual_order: units.has_manual_order[i],
        spawn_tracer: false,
        reached_goal,
        yielding_to_ally,
        wall_bypass_side: out_wall_side,
        wall_bypass_ticks: out_wall_ticks,
        escape_heading: out_escape_heading,
        escape_ticks: out_escape_ticks,
        osc_settle_ticks: out_settle_ticks,
    }
}
