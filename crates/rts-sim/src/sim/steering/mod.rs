//! Moves units one tick, and pushes overlapping ones apart.
//!
//! [`step_single_match_unit`] works out one unit's next position from the state all units had at
//! the start of the tick, so units can be stepped in parallel. It goes through these phases:
//!
//! 1. `arrival`: is the unit close enough to its goal to stop, and what does it do there?
//! 2. `avoidance`: which way to go, given the flow field and the units nearby?
//! 3. `escape`: is it wedged, and is there a way out?
//! 4. `motion`: turn and drive that way, without entering obstacles or shoving allies.
//!
//! The order of the arithmetic matters: a different rounding gives a different match, and breaks
//! replays. The golden tests in `crates/rts-sim/tests` notice.

mod arrival;
mod avoidance;
mod escape;
mod motion;
mod progress;
mod separation;

use crate::fow::FowSystem;
use crate::pathfind::FlowFieldCache;
use crate::sim::footprint::is_unit_footprint_fully_clear;
use crate::sim::UnitStepOut;
use crate::soa::{BuildingStore, UnitStore};
use crate::spatial::SpatialHash;
use crate::terrain::TerrainGrid;
use crate::types::*;

/// Whether other units can bump into this one.
#[inline]
fn is_on_field(flags: u32) -> bool {
    (flags & UNIT_FLAG_ALIVE) != 0 && (flags & (UNIT_FLAG_GARRISONED | UNIT_FLAG_DOCKED)) == 0
}

#[inline]
fn is_dug_in(flags: u32) -> bool {
    (flags & (UNIT_FLAG_FORTIFIED | UNIT_FLAG_FORTIFYING)) != 0
}

/// What is known about the unit and its goal at the start of the tick.
#[derive(Clone, Copy)]
struct Ctx<'a> {
    i: usize,
    units: &'a UnitStore,
    buildings: &'a BuildingStore,
    terrain: &'a TerrainGrid,
    spatial: &'a SpatialHash,
    flow_fields: &'a FlowFieldCache,
    fow: &'a FowSystem,

    dt: f32,
    min_b: f32,
    max_x: f32,
    max_z: f32,

    kind: UnitKind,
    my_team: u8,
    my_r: f32,
    /// Clearance kept from terrain and buildings.
    margin: f32,

    front_order: Option<UnitOrder>,
    is_move_like: bool,
    is_formation_slot: bool,
    formation_facing: Option<f32>,
    target_x: f32,
    target_z: f32,
    dx: f32,
    dz: f32,
    dist_sq: f32,
    dist: f32,
    goal_dir_x: f32,
    goal_dir_z: f32,

    // What the unit had committed to in the last tick.
    prev_wall_side: i8,
    prev_wall_ticks: u8,
    prev_escape_heading: f32,
    prev_escape_ticks: u8,
    prev_osc_ticks: u8,
    prev_settle_ticks: u8,
}

impl Ctx<'_> {
    fn can_move_to(&self, x: f32, z: f32) -> bool {
        self.kind.is_air()
            || is_unit_footprint_fully_clear(
                self.terrain,
                self.buildings,
                self.spatial,
                self.kind,
                x,
                z,
                self.margin,
            )
    }

    /// Calls `visit` for each unit nearby in the same layer, ground or air, including this one.
    fn for_each_neighbour(&self, x: f32, z: f32, radius: f32, visit: impl FnMut(usize)) {
        if self.kind.is_air() {
            self.spatial.for_each_air_unit(x, z, radius, visit);
        } else {
            self.spatial.for_each_ground_unit(x, z, radius, visit);
        }
    }

    /// Whether a stationary or fortified ally stands at `(qx, qz)`.
    fn is_static_ally_at(&self, qx: f32, qz: f32) -> bool {
        let Ctx {
            i,
            units,
            spatial,
            kind,
            my_team,
            my_r,
            ..
        } = *self;
        if kind.is_air() {
            return false;
        }
        let mut hit = false;
        spatial.for_each_ground_unit(qx, qz, my_r + 1.85, |oi| {
            if hit || oi == i || units.team[oi] != my_team {
                return;
            }
            let of = units.flags[oi];
            if !is_on_field(of) {
                return;
            }
            let is_static = is_dug_in(of) || (of & UNIT_FLAG_MOVING) == 0;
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
    }

    fn suppressed_speed_mult(&self) -> f32 {
        if !matches!(self.kind, UnitKind::Infantry | UnitKind::Engineer) {
            return 1.0;
        }
        let suppression = self.units.suppression.get(self.i).copied().unwrap_or(0.0);
        1.0 - SUPPRESSION_MOVE_SLOW_MAX * suppression.clamp(0.0, 1.0)
    }
}

/// The unit's new state, worked out phase by phase.
struct Steering<'a> {
    ctx: Ctx<'a>,

    pos_x: f32,
    pos_z: f32,
    vel_x: f32,
    vel_z: f32,
    hull: f32,
    flags: u32,
    reached_goal: bool,
    /// Standing still to let an ally pass, which doesn't count as being stuck.
    yielding_to_ally: bool,

    /// Direction along the flow field, before avoiding anything.
    base_dir_x: f32,
    base_dir_z: f32,
    /// Direction to go in this tick.
    steer_x: f32,
    steer_z: f32,
    /// There is no way forward: stand still this tick.
    must_wait: bool,

    /// Going around a line of friendly units: +1 to its left, -1 to its right, 0 if not.
    wall_side: i8,
    wall_ticks: u8,
    escape_heading: f32,
    escape_ticks: u8,
    /// Boxed in on all sides: ticks to stand still before looking again.
    settle_ticks: u8,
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
    let kind = UnitKind::from_u8(units.kind[i]).unwrap_or(UnitKind::Infantry);
    let pos_x = units.pos_x[i];
    let pos_z = units.pos_z[i];
    let hull = units.hull_heading[i];
    let target_x = units.target_x[i];
    let target_z = units.target_z[i];
    let flags = units.flags[i] & !UNIT_FLAG_SHOOTING;

    if !is_on_field(flags) {
        return UnitStepOut {
            pos_x,
            pos_y: units.pos_y[i],
            pos_z,
            vel_x: 0.0,
            vel_z: 0.0,
            hull_heading: hull,
            turret_heading: units.turret_heading[i],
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

    let dx = target_x - pos_x;
    let dz = target_z - pos_z;
    let dist_sq = dx * dx + dz * dz;
    let dist = dist_sq.sqrt();
    let front_order = units.order_queue[i].front().copied();
    let formation_facing = match front_order {
        Some(UnitOrder::FormationSlot { facing_rad, .. }) => Some(facing_rad),
        _ => None,
    };
    let ctx = Ctx {
        i,
        units,
        buildings,
        terrain,
        spatial,
        flow_fields,
        fow,
        dt: SIM_TICK_DT,
        min_b: 2.0,
        max_x: terrain.width as f32 - 2.0,
        max_z: terrain.height as f32 - 2.0,
        kind,
        my_team: units.team[i],
        my_r: kind.radius(),
        margin: kind.footprint_clearance_margin(),
        front_order,
        is_move_like: matches!(front_order, Some(UnitOrder::Move { .. })),
        is_formation_slot: formation_facing.is_some(),
        formation_facing,
        target_x,
        target_z,
        dx,
        dz,
        dist_sq,
        dist,
        goal_dir_x: dx / dist,
        goal_dir_z: dz / dist,
        prev_wall_side: units.wall_bypass_side.get(i).copied().unwrap_or(0),
        prev_wall_ticks: units.wall_bypass_ticks.get(i).copied().unwrap_or(0),
        prev_escape_heading: units.escape_heading.get(i).copied().unwrap_or(hull),
        prev_escape_ticks: units.escape_ticks.get(i).copied().unwrap_or(0),
        prev_osc_ticks: units.osc_ticks.get(i).copied().unwrap_or(0),
        prev_settle_ticks: units.osc_settle_ticks.get(i).copied().unwrap_or(0),
    };
    let mut steering = Steering {
        ctx,
        pos_x,
        pos_z,
        vel_x: 0.0,
        vel_z: 0.0,
        hull,
        flags,
        reached_goal: false,
        yielding_to_ally: false,
        base_dir_x: 0.0,
        base_dir_z: 0.0,
        steer_x: 0.0,
        steer_z: 0.0,
        must_wait: false,
        wall_side: 0,
        wall_ticks: 0,
        escape_heading: ctx.prev_escape_heading,
        escape_ticks: 0,
        settle_ticks: 0,
    };
    // Units keep advancing while they fire at enemies in range, at a cost in accuracy (`combat`).
    if is_dug_in(flags) {
        steering.flags &= !UNIT_FLAG_MOVING;
    } else {
        steering.advance();
    }
    steering.finish(tick)
}

impl Steering<'_> {
    fn advance(&mut self) {
        let stop_r = self.stop_radius();
        if self.is_at_goal(stop_r) {
            self.hold_position(stop_r);
            return;
        }
        let crowd = self.crowd_at_goal();
        if self.is_blocked_by_arrived(&crowd) {
            self.reached_goal = true;
            self.flags &= !UNIT_FLAG_MOVING;
            return;
        }

        let sidestepping_tank = self.choose_direction(&crowd);
        self.escape_if_wedged();
        if self.must_wait {
            self.flags &= !UNIT_FLAG_MOVING;
            self.yielding_to_ally = true;
            if self.ctx.is_move_like && self.ctx.dist <= crowd.radius {
                self.reached_goal = true;
            }
        } else {
            self.drive(&crowd, sidestepping_tank);
        }
    }

    fn finish(self, tick: u32) -> UnitStepOut {
        let Ctx {
            i,
            units,
            terrain,
            kind,
            ..
        } = self.ctx;
        let mut flags = self.flags;
        let turret = if kind == UnitKind::Tank {
            units.turret_heading[i]
        } else {
            self.hull
        };

        let ground_y = terrain.sample_height(self.pos_x, self.pos_z);
        let pos_y = if kind.is_air() {
            let sim_time = (tick as f32) * self.ctx.dt;
            ground_y.max(0.0) + HELI_HOVER_ALTITUDE + 0.22 * (sim_time * 2.4 + units.phase[i]).sin()
        } else {
            ground_y
        };

        if kind == UnitKind::Infantry {
            if terrain.cell_at_world(self.pos_x, self.pos_z) == TerrainCell::Forest {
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
            pos_x: self.pos_x,
            pos_y,
            pos_z: self.pos_z,
            vel_x: self.vel_x,
            vel_z: self.vel_z,
            hull_heading: self.hull,
            turret_heading: turret,
            target_x: self.ctx.target_x,
            target_z: self.ctx.target_z,
            flags,
            has_manual_order: units.has_manual_order[i],
            spawn_tracer: false,
            reached_goal: self.reached_goal,
            yielding_to_ally: self.yielding_to_ally,
            wall_bypass_side: self.wall_side,
            wall_bypass_ticks: self.wall_ticks,
            escape_heading: self.escape_heading,
            escape_ticks: self.escape_ticks,
            osc_settle_ticks: self.settle_ticks,
        }
    }
}
