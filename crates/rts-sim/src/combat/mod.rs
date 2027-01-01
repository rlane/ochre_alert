//! Two-tier ballistics (swept-ray small arms + multi-tick physical ordnance),
//! distance-based dispersion, full friendly fire, tank crush, and splash damage.
//!
//! In the order a shot happens:
//!
//! - [`weapons`]: which weapons there are. Their numbers are in `game_vars.toml`.
//! - [`targeting`]: which enemy a unit shoots at, and with which weapon.
//! - [`friendly_fire`]: whether that shot would endanger an ally.
//! - [`fire_plan`]: where the unit aims, and the shot it fires.
//! - [`fire`]: carries out planned shots: cooldowns, ammunition, and rays that hit at once.
//! - [`ordnance`]: moves shells and rockets each tick, and detonates them.
//! - [`garrison`]: whether a hit on a building also hurts the units inside.
//! - [`damage`] and [`suppression`]: what a hit does to units and buildings.
//! - [`crush`] and [`cleanup`]: tanks driving over infantry, and removal of the dead.

mod cleanup;
mod crush;
mod damage;
mod fire;
mod fire_plan;
mod friendly_fire;
mod garrison;
mod geometry;
mod ordnance;
mod random;
mod suppression;
mod targeting;
mod weapons;

use crate::soa::{BuildingStore, UnitStore};
use crate::spatial::SpatialHash;
use crate::terrain::TerrainGrid;
use crate::types::{MechanicsCounters, WorldFxQueue};
use crate::vars::GameVars;

pub use cleanup::cleanup_destroyed_entities;
pub use crush::resolve_tank_crush;
pub use damage::*;
pub use fire::{execute_fire_actions, FireAction};
pub(crate) use fire_plan::acquire_and_plan_fire_with_scratch;
pub use fire_plan::{
    acquire_and_plan_fire_detailed, helicopter_strafe_speed_mult, PlannedCombat, PlannedLaser,
};
pub(crate) use geometry::{has_clear_bazooka_line, infantry_muzzle_pos};
pub use ordnance::step_ordnance_and_splash;
pub(crate) use random::{det_signed, det_unit};
pub use suppression::apply_suppression_pulse;
pub(crate) use targeting::{bazooka_target_demand, heli_forward_flight_dir, HELI_FORWARD_ARC_RAD};
pub use weapons::*;

/// The parts of the world that a shot can change, and what is needed to find what it hits.
struct Battlefield<'a> {
    vars: &'a GameVars,
    tick: u32,
    units: &'a mut UnitStore,
    buildings: &'a mut BuildingStore,
    terrain: &'a TerrainGrid,
    spatial: &'a SpatialHash,
    fx: &'a mut WorldFxQueue,
    counters: &'a mut MechanicsCounters,
}
