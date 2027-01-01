//! Whether a unit has arrived, and what it does once it has.

use super::contact::kind_of;
use super::{is_dug_in, is_on_field, Ctx, Steering};
use crate::combat::{has_clear_bazooka_line, infantry_muzzle_pos};
use crate::fow::FowSystem;
use crate::pathfind::{FlowRequest, NavLayer};
use crate::soa::{BuildingStore, UnitStore};
use crate::spotting::{has_target_los, SpottingSystem};
use crate::terrain::TerrainGrid;
use crate::types::*;
use crate::vars::GameVars;

/// How long units try to get closer to a goal nearby.
const GIVE_UP_TICKS: u16 = 100;

/// Computes the distance at which unit `i` should stop advancing on an `AttackEntity` order.
/// Keeps closing when the target is blocked by stealth, smoke, cliffs, or saturated spotters
/// instead of stalling outside effective fire capability.
#[allow(clippy::too_many_arguments)]
pub(super) fn attack_stop_radius(
    vars: &GameVars,
    i: usize,
    units: &UnitStore,
    buildings: &BuildingStore,
    terrain: &TerrainGrid,
    fow: &FowSystem,
    spotting: &SpottingSystem,
    smoke_clouds: &[SmokeCloud],
    target_id: u32,
) -> f32 {
    let kind = UnitKind::from_u8(units.kind[i]).unwrap_or(UnitKind::Infantry);
    if kind == UnitKind::Engineer {
        return 2.5;
    }
    let my_team = units.team[i];
    let (px, py, pz) = (units.pos_x[i], units.pos_y[i], units.pos_z[i]);
    let is_airborne = units.is_airborne(i);
    let in_smoke =
        !is_airborne && !smoke_clouds.is_empty() && is_pos_in_smoke(smoke_clouds, px, pz);

    let (tx, ty, tz, target_flags, reveal_timer, half_extent, is_building, is_baz_target, fow_vis) =
        if let Some(ti) = units.index_of(target_id) {
            if (units.flags[ti] & UNIT_FLAG_ALIVE) == 0 || (units.flags[ti] & UNIT_FLAG_DOCKED) != 0
            {
                return 10.0;
            }
            let target_kind = UnitKind::from_u8(units.kind[ti]);
            let is_baz = matches!(target_kind, Some(UnitKind::Tank | UnitKind::Helicopter));
            let is_air = target_kind == Some(UnitKind::Helicopter);
            (
                units.pos_x[ti],
                units.pos_y[ti] + if is_air { 0.0 } else { 0.5 },
                units.pos_z[ti],
                units.flags[ti],
                units.reveal_timer[ti],
                0.0_f32,
                false,
                is_baz,
                fow.is_unit_visible_to_team(units, ti, my_team),
            )
        } else if let Some(bi) = buildings.index_of(target_id) {
            if (buildings.flags[bi] & BLDG_FLAG_ALIVE) == 0 {
                return 10.0;
            }
            let half_ext = buildings.footprint_x[bi].max(buildings.footprint_z[bi]) as f32 * 0.5;
            let (bx, bz) = (buildings.pos_x[bi], buildings.pos_z[bi]);
            let bdx = bx - px;
            let bdz = bz - pz;
            let bdist = bdx.hypot(bdz);
            let bvis =
                fow.is_building_live_visible(my_team, bx, bz, half_ext) || bdist <= half_ext || {
                    let t = (bdist - half_ext) / bdist;
                    fow.is_live_visible(my_team, px + bdx * t, pz + bdz * t)
                };
            let is_bridge =
                BuildingKind::from_u8(buildings.kind[bi]).is_some_and(BuildingKind::is_bridge);
            let aim_h = if is_bridge { 0.0 } else { 1.2 };
            (
                bx,
                buildings.pos_y[bi] + aim_h,
                bz,
                0,
                1.0,
                half_ext,
                true,
                true,
                bvis,
            )
        } else {
            return 10.0;
        };

    let dist = (tx - px).hypot(tz - pz);
    let unit_vision = vars.unit(kind).vision * vars.reach_mult(units, i, buildings)
        + vars.fog.vision_bonus(kind, py);
    let target_in_smoke = !smoke_clouds.is_empty() && is_pos_in_smoke(smoke_clouds, tx, tz);
    let is_unrevealed_stealth =
        !is_building && (target_flags & UNIT_FLAG_STEALTH) != 0 && reveal_timer <= 0.0;

    let mut has_direct = fow_vis
        && (!is_unrevealed_stealth || dist <= vars.stealth_detect_radius_for(kind, target_flags))
        && has_target_los(
            fow,
            terrain,
            px,
            py,
            pz,
            unit_vision,
            is_airborne,
            tx,
            tz,
            is_building,
            half_extent,
            smoke_clouds,
            vars.smoke.vision,
        );
    if !has_direct
        && fow_vis
        && !in_smoke
        && !is_unrevealed_stealth
        && !is_building
        && !target_in_smoke
    {
        let cell_cx = (tx * 0.5).floor() * 2.0 + 1.0;
        let cell_cz = (tz * 0.5).floor() * 2.0 + 1.0;
        has_direct = fow.has_direct_los(
            terrain,
            px,
            py,
            pz,
            unit_vision,
            is_airborne,
            cell_cx,
            cell_cz,
            smoke_clouds,
            vars.smoke.vision,
        );
    }

    if has_direct && kind == UnitKind::Infantry && is_baz_target {
        let aim_angle = (tz - pz).atan2(tx - px);
        let muzzle = infantry_muzzle_pos(units, buildings, i, aim_angle);
        let stop_margin = if is_building {
            half_extent + 0.75
        } else {
            1.25
        };
        if !has_clear_bazooka_line(terrain, muzzle, [tx, ty, tz], stop_margin) {
            has_direct = false;
        }
    }

    let can_use_spotting = kind == UnitKind::Tank;
    let has_spot_coverage = can_use_spotting
        && fow_vis
        && !target_in_smoke
        && spotting.has_spot_coverage(my_team, target_id);

    if target_in_smoke {
        if is_airborne {
            return (vars.weapons.heli_gun.range - 10.0).max(12.0);
        }
        return (vars.smoke.vision - 0.5).max(1.5) + half_extent;
    }
    if is_unrevealed_stealth && !has_direct && !has_spot_coverage {
        return (vars.stealth_detect_radius_for(kind, target_flags) - 0.8).max(2.0);
    }
    if has_direct || has_spot_coverage {
        return match kind {
            UnitKind::Tank => (vars.weapons.tank_cannon.range - 2.0).max(20.0),
            UnitKind::Helicopter => (vars.weapons.heli_gun.range - 7.0).max(12.0),
            UnitKind::Infantry if is_baz_target => (vars.weapons.bazooka.range - 3.5).max(16.0),
            UnitKind::Infantry => (vars.weapons.rifle.range - 2.5).max(10.0),
            UnitKind::Engineer => 2.5,
        };
    }
    if dist <= unit_vision {
        2.5 + half_extent
    } else {
        (unit_vision - 2.0).max(10.0) + half_extent
    }
}

impl Steering<'_> {
    /// How close to its goal the unit has to get, e.g. within weapon range of its target.
    pub(super) fn stop_radius(&self) -> f32 {
        let Ctx {
            vars,
            i,
            units,
            buildings,
            terrain,
            fow,
            spotting,
            smoke_clouds,
            kind,
            front_order,
            ..
        } = self.ctx;
        let is_working = (units.flags[i] & UNIT_FLAG_WORKING) != 0;
        match front_order {
            Some(UnitOrder::FormationSlot { .. }) if self.ctx.is_intermediate => 1.6,
            Some(UnitOrder::FormationSlot { .. }) => 0.22,
            Some(UnitOrder::AttackEntity { target_id }) => attack_stop_radius(
                vars,
                i,
                units,
                buildings,
                terrain,
                fow,
                spotting,
                smoke_clouds,
                target_id,
            ),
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
            // Just outside of the helicopter.
            Some(UnitOrder::Board { .. }) => 2.9,
            Some(UnitOrder::PickUp { .. } | UnitOrder::Unload { .. }) => 0.5,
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
        }
    }

    pub(super) fn is_at_goal(&self, stop_r: f32) -> bool {
        self.ctx.dist_sq <= stop_r * stop_r
    }

    /// Stands still, facing what the order is about.
    pub(super) fn hold_position(&mut self) {
        let cx = self.ctx;
        let facing = match cx.front_order {
            Some(UnitOrder::FormationSlot { facing_rad, .. }) => {
                if cx.is_intermediate {
                    self.reached_goal = true;
                    None
                } else {
                    // Done once it faces the right way, or is busy fighting.
                    let fights = matches!(cx.kind, UnitKind::Infantry | UnitKind::Tank)
                        && cx.units.no_target_ticks[cx.i] < 12;
                    self.reached_goal = fights || wrap_angle(facing_rad - self.hull).abs() < 0.08;
                    (!fights).then_some(facing_rad)
                }
            }
            Some(
                UnitOrder::Build { .. }
                | UnitOrder::RepairOrAssist { .. }
                | UnitOrder::RepairUnit { .. },
            ) if cx.dist_sq > 1e-4 => Some(cx.dz.atan2(cx.dx)),
            // Infantry has to face its target before it digs in.
            Some(UnitOrder::AttackEntity { .. })
                if cx.dist_sq > 1e-4 && cx.kind != UnitKind::Tank =>
            {
                Some(cx.dz.atan2(cx.dx))
            }
            _ => None,
        };
        if let Some(facing) = facing {
            self.hull = turn_toward(self.hull, facing, cx.stats.turn_rate * cx.dt);
        }
        self.reached_goal |= !cx.is_formation_slot;
        self.flags &= !UNIT_FLAG_MOVING;
    }

    /// Whether allies who arrived first are in the way, so that this is as close as the unit gets.
    pub(super) fn is_goal_taken(&self) -> bool {
        let cx = self.ctx;
        let units = cx.units;
        let near = if cx.kind == UnitKind::Tank { 7.5 } else { 5.0 };
        if !(cx.is_move_like || cx.is_formation_slot) || cx.dist > near {
            return false;
        }
        let mut touching = 0;
        let mut on_goal = false;
        let mut at_dug_in = false;
        cx.for_each_neighbour(self.pos_x, self.pos_z, near + 2.0, |j| {
            let flags = units.flags[j];
            if j == cx.i || !is_on_field(flags) || (flags & UNIT_FLAG_MOVING) != 0 {
                return;
            }
            let reach = cx.my_r + kind_of(units, j).radius();
            let (x, z) = (units.pos_x[j] - self.pos_x, units.pos_z[j] - self.pos_z);
            let from_goal = (units.pos_x[j] - cx.target_x).hypot(units.pos_z[j] - cx.target_z);
            let d = x.hypot(z);
            at_dug_in |= is_dug_in(flags) && units.team[j] == cx.my_team && d < reach * 1.2 + 1.0;
            on_goal |= from_goal < reach && d < reach * 1.75;
            let ahead = x * cx.goal_dir_x + z * cx.goal_dir_z > 0.5 * d;
            touching += u32::from(ahead && from_goal < near && d < reach * 1.75);
        });
        if at_dug_in && self.is_goal_enclosed() {
            return true;
        }
        // Units in a formation have a place of their own, so they wait for it.
        let circling = units.circling_ticks[cx.i];
        let is_blocked = units.stuck_ticks[cx.i] >= 10 || circling >= 20;
        (cx.is_move_like || cx.is_intermediate)
            && (on_goal || (is_blocked && touching > 0) || circling >= GIVE_UP_TICKS)
    }

    fn is_goal_enclosed(&self) -> bool {
        let cx = self.ctx;
        NavLayer::for_unit(cx.kind).is_some_and(|layer| {
            cx.flow_fields.is_enclosed(&FlowRequest {
                layer,
                team: cx.my_team,
                from: (self.pos_x, self.pos_z),
                goal: (cx.target_x, cx.target_z),
            })
        })
    }
}
