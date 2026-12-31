//! Moves units one tick, and pushes overlapping ones apart.
//!
//! [`step_single_match_unit`] works out one unit's next position from the state all units had at
//! the start of the tick, so units can be stepped in parallel. It goes through these phases:
//!
//! 1. `arrival`: is the unit close enough to its goal to stop?
//! 2. `avoidance`: which way to go, given the flow field and the units nearby?
//! 3. `motion`: turn and drive that way, without entering obstacles.
//!
//! Units without orders make way for others instead (`yielding`). `contact` has the rules on who
//! gives way to whom, for all of these and for `separation`.
//!
//! The order of the arithmetic matters: a different rounding gives a different match, and breaks
//! replays. The golden tests in `crates/rts-sim/tests` notice.

mod arrival;
mod avoidance;
mod contact;
mod motion;
mod progress;
mod separation;
mod yielding;

use crate::fow::FowSystem;
use crate::pathfind::FlowFieldCache;
use crate::sim::footprint::is_unit_footprint_fully_clear;
use crate::sim::UnitStepOut;
use crate::soa::{BuildingStore, UnitStore};
use crate::spatial::SpatialHash;
use crate::spotting::SpottingSystem;
use crate::terrain::TerrainGrid;
use crate::types::*;
use crate::vars::{GameVars, UnitVars};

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
    vars: &'a GameVars,
    /// What this kind of unit is like.
    stats: &'a UnitVars,
    i: usize,
    units: &'a UnitStore,
    buildings: &'a BuildingStore,
    terrain: &'a TerrainGrid,
    spatial: &'a SpatialHash,
    flow_fields: &'a FlowFieldCache,
    fow: &'a FowSystem,
    spotting: &'a SpottingSystem,
    smoke_clouds: &'a [SmokeCloud],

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
    is_intermediate: bool,
    target_x: f32,
    target_z: f32,
    dx: f32,
    dz: f32,
    dist_sq: f32,
    dist: f32,
    goal_dir_x: f32,
    goal_dir_z: f32,
}

impl Ctx<'_> {
    #[inline]
    fn is_final_formation_slot(&self) -> bool {
        self.is_formation_slot && !self.is_intermediate
    }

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

    fn suppressed_speed_mult(&self) -> f32 {
        if !matches!(self.kind, UnitKind::Infantry | UnitKind::Engineer) {
            return 1.0;
        }
        let suppression = self.units.suppression.get(self.i).copied().unwrap_or(0.0);
        1.0 - self.vars.suppression.move_slow * suppression.clamp(0.0, 1.0)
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
    /// Direction to go in this tick, as a unit vector, and the share of full speed to go at.
    steer_x: f32,
    steer_z: f32,
    throttle: f32,

    // See `UnitStore`.
    want_x: f32,
    want_z: f32,
    way_rank: u8,
    calm_ticks: u8,
    post: Option<(f32, f32)>,
}

#[inline]
#[allow(clippy::too_many_arguments)]
pub(super) fn step_single_match_unit(
    vars: &GameVars,
    i: usize,
    units: &UnitStore,
    buildings: &BuildingStore,
    terrain: &TerrainGrid,
    spatial: &SpatialHash,
    flow_fields: &FlowFieldCache,
    fow: &FowSystem,
    spotting: &SpottingSystem,
    smoke_clouds: &[SmokeCloud],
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
            flags: flags & !UNIT_FLAG_MOVING,
            reached_goal: false,
            ..UnitStepOut::default()
        };
    }

    let dx = target_x - pos_x;
    let dz = target_z - pos_z;
    let dist_sq = dx * dx + dz * dz;
    let dist = dist_sq.sqrt();
    let front_order = units.order_queue[i].front().copied();
    let ctx = Ctx {
        vars,
        stats: vars.unit(kind),
        i,
        units,
        buildings,
        terrain,
        spatial,
        flow_fields,
        fow,
        spotting,
        smoke_clouds,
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
        is_formation_slot: matches!(front_order, Some(UnitOrder::FormationSlot { .. })),
        is_intermediate: crate::sim::orders::is_intermediate_waypoint(&units.order_queue[i]),
        target_x,
        target_z,
        dx,
        dz,
        dist_sq,
        dist,
        goal_dir_x: dx / dist,
        goal_dir_z: dz / dist,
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
        steer_x: 0.0,
        steer_z: 0.0,
        throttle: 1.0,
        want_x: 0.0,
        want_z: 0.0,
        way_rank: 0,
        calm_ticks: 0,
        post: None,
    };
    // Units keep advancing while they fire at enemies in range, at a cost in accuracy (`combat`).
    if is_dug_in(flags)
        || units.landing[i] > 0.0
        || units.bazooka_state[i] == crate::soa::BAZOOKA_STATE_PACKING
    {
        steering.flags &= !UNIT_FLAG_MOVING;
    } else {
        steering.advance();
    }
    steering.finish(tick)
}

impl Steering<'_> {
    fn advance(&mut self) {
        let is_idle = self.ctx.front_order.is_none();
        let stop_r = self.stop_radius();
        if self.is_at_goal(stop_r) {
            if self.make_way() {
                self.drive();
            } else if is_idle {
                self.return_to_post();
            } else {
                self.hold_position();
            }
            return;
        }
        if self.is_goal_taken() {
            self.reached_goal = true;
            self.flags &= !UNIT_FLAG_MOVING;
            return;
        }
        self.choose_direction();
        self.drive();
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
            units.flight_altitude(i, ground_y, (tick as f32) * self.ctx.dt)
        } else {
            ground_y
        };

        if kind == UnitKind::Infantry {
            let cover = terrain
                .cell_at_world(self.pos_x, self.pos_z)
                .cover_flags(kind);
            flags = (flags & !UNIT_COVER_FLAGS) | cover;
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
            flags,
            reached_goal: self.reached_goal,
            steer: (self.steer_x, self.steer_z),
            want: (self.want_x, self.want_z),
            way_rank: self.way_rank,
            calm_ticks: self.calm_ticks,
            post: self.post,
        }
    }
}
