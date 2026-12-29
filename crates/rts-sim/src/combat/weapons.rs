//! The weapons that units carry. Their numbers are in `game_vars.toml`.

use std::ops::Deref;

use serde::{Deserialize, Serialize};

use crate::types::{ProjectileKind, UNIT_SIZE_SCALE};
use crate::vars::WeaponsVars;

/// The numbers of one weapon, from `game_vars.toml`, which explains them.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WeaponStats {
    /// Tiles.
    pub range: f32,
    /// How far away, in tiles, ground units hear it fire.
    pub noise: f32,
    pub damage: f32,
    pub cooldown: f32,
    /// Damage multiplier against buildings.
    pub siege_mult: f32,
    /// Tiles. `None` for a weapon that does not explode.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub splash_radius: Option<f32>,
    pub spread: Spread,
    /// `None` for a weapon that hits as soon as it is fired.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub flight: Option<Flight>,
}

/// How far a shot may stray from the aim, in radians to each side.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Spread {
    /// At no distance.
    pub base: f32,
    /// Added at full range.
    pub at_range: f32,
    /// How late in the range `at_range` sets in: 1 is linear, more is later.
    pub curve: f32,
    /// Added while the shooter moves.
    pub moving: f32,
    /// Multiplier while the shooter is fortified.
    pub fortified_mult: f32,
    /// How far a shot may fall short or go too far, relative to how far it may stray to each side.
    /// `None` for a weapon that always gets the distance right.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub distance_mult: Option<f32>,
}

/// How a shell or rocket travels.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Flight {
    /// Tiles per second.
    pub speed: f32,
    /// The furthest, in tiles, that the shooter aims ahead of a moving target.
    pub max_lead: f32,
    /// Limits on the expected time to the target, in seconds.
    pub min_time: f32,
    pub max_time: f32,
    /// How long the projectile lives after it should have hit.
    pub extra_time: f32,
}

impl Flight {
    /// Expected time to cover `distance`.
    #[inline]
    pub fn duration(&self, distance: f32) -> f32 {
        (distance / self.speed)
            .min(self.max_time)
            .max(self.min_time)
    }
}

/// Which of a unit's two cooldown timers a weapon uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WeaponSlot {
    /// `UnitStore::weapon_cd`
    Primary,
    /// `UnitStore::secondary_cd`
    Secondary,
}

/// One weapon, or one way of using it.
#[derive(Debug, Clone, Copy)]
pub struct Weapon<'a> {
    pub projectile: ProjectileKind,
    pub slot: WeaponSlot,
    pub stats: &'a WeaponStats,
}

impl Deref for Weapon<'_> {
    type Target = WeaponStats;

    fn deref(&self) -> &WeaponStats {
        self.stats
    }
}

impl WeaponsVars {
    /// Infantry against infantry and engineers.
    #[inline]
    pub(super) fn rifle(&self) -> Weapon<'_> {
        Weapon {
            projectile: ProjectileKind::RifleTracer,
            slot: WeaponSlot::Primary,
            stats: &self.rifle,
        }
    }

    /// Infantry against tanks, buildings and helicopters while in `BAZOOKA_STATE_BAZOOKA`
    /// (after stationary sight, reaction delay, and laser-pointer aiming lock).
    ///
    /// Target choice and the friendly-fire check go by this one for aircraft too, though the
    /// rocket then flies differently.
    #[inline]
    pub(super) fn bazooka(&self) -> Weapon<'_> {
        Weapon {
            projectile: ProjectileKind::Bazooka,
            slot: WeaponSlot::Secondary,
            stats: &self.bazooka,
        }
    }

    /// Tanks, against everything on the ground.
    #[inline]
    pub(super) fn tank_cannon(&self) -> Weapon<'_> {
        Weapon {
            projectile: ProjectileKind::TankShell,
            slot: WeaponSlot::Primary,
            stats: &self.tank_cannon,
        }
    }

    /// Helicopters against tanks, buildings and other helicopters, and anything they are ordered
    /// to attack.
    #[inline]
    pub(super) fn heli_rocket(&self) -> Weapon<'_> {
        Weapon {
            projectile: ProjectileKind::HeliRocket,
            slot: WeaponSlot::Secondary,
            stats: &self.heli_rocket,
        }
    }

    /// Helicopters against infantry and engineers, and any ground target when out of rockets.
    #[inline]
    pub(super) fn heli_gun(&self) -> Weapon<'_> {
        Weapon {
            projectile: ProjectileKind::HeliGunTracer,
            slot: WeaponSlot::Primary,
            stats: &self.heli_gun,
        }
    }
}

/// Tiles per second squared. Rockets fly straight.
pub const TANK_SHELL_GRAVITY: f32 = 18.0;

/// Exact local Infantry weapon muzzle tip offset matching `web/src/renderer/geometries.ts`
/// (`+X` forward, `+Z` right, `+Y` up with Three.js `rotation.y = -hull_heading`).
const INF_MUZZLE_FWD: f32 = 0.94 * UNIT_SIZE_SCALE;
const INF_MUZZLE_RIGHT: f32 = 0.22 * UNIT_SIZE_SCALE;
const INF_MUZZLE_HEIGHT: f32 = 0.56 * UNIT_SIZE_SCALE;

/// Computes world-space Infantry rifle/bazooka muzzle tip position for a given heading `h`.
#[inline]
pub fn infantry_muzzle_world_pos(px: f32, py: f32, pz: f32, heading: f32) -> [f32; 3] {
    let ch = heading.cos();
    let sh = heading.sin();
    [
        px + ch * INF_MUZZLE_FWD - sh * INF_MUZZLE_RIGHT,
        py + INF_MUZZLE_HEIGHT,
        pz + sh * INF_MUZZLE_FWD + ch * INF_MUZZLE_RIGHT,
    ]
}

impl WeaponStats {
    /// Whether a shot hits at once, rather than flying to its target.
    #[inline]
    pub fn is_ray(&self) -> bool {
        self.flight.is_none()
    }

    /// How the shot flies. Allows enough time to get to the end of the range, even if cheats have
    /// changed that. Only for weapons that aren't rays.
    #[inline]
    pub(super) fn flight(&self) -> Flight {
        let flight = self.flight.expect("the weapon is not a ray");
        Flight {
            max_time: flight.max_time.max(1.25 * self.range / flight.speed),
            ..flight
        }
    }

    /// Distance-based angular spread formula from DESIGN.md Section 4:
    /// `SpreadAngle(d) = theta_base + k * (d / r_max)^p + theta_move`.
    #[inline]
    pub fn spread_angle(&self, distance: f32, moving: bool) -> f32 {
        let spread = &self.spread;
        let ratio = (distance / self.range.max(1.0)).clamp(0.0, 1.0);
        spread.base
            + spread.at_range * ratio.powf(spread.curve)
            + if moving { spread.moving } else { 0.0 }
    }
}
