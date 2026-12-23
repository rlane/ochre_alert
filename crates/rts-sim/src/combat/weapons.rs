//! What every weapon does. All weapon balance numbers are in this file, apart from the ones the
//! tank's reload shares with its ready rack (`TANK_BASE_RELOAD_SEC` and friends in `types.rs`)
//! and artillery, which no unit carries.

use crate::types::{ProjectileKind, TANK_BASE_RELOAD_SEC};

/// One weapon, or one way of using it.
#[derive(Debug, Clone, Copy)]
pub struct WeaponSpec {
    pub projectile: ProjectileKind,
    pub slot: WeaponSlot,
    /// Tiles.
    pub range: f32,
    pub damage: f32,
    pub cooldown_sec: f32,
    pub spread: Spread,
    pub flight: Flight,
    /// Tiles. 0 for a weapon that does not explode.
    pub splash_radius: f32,
    /// Damage multiplier against buildings.
    pub siege_mult: f32,
}

/// Which of a unit's two cooldown timers a weapon uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WeaponSlot {
    /// `UnitStore::weapon_cd`
    Primary,
    /// `UnitStore::secondary_cd`
    Secondary,
}

/// How far a shot may stray from the aim, in radians to each side.
#[derive(Debug, Clone, Copy)]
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
}

/// How a shell or rocket travels.
#[derive(Debug, Clone, Copy)]
pub struct Flight {
    /// Tiles per second.
    pub speed: f32,
    /// The furthest, in tiles, that the shooter aims ahead of a moving target.
    pub max_lead: f32,
    /// Limits on the expected time to the target.
    pub min_sec: f32,
    pub max_sec: f32,
    /// How long the projectile lives after it should have hit.
    pub extra_sec: f32,
}

impl Flight {
    /// Not a projectile, but a ray that hits as soon as it is fired.
    pub const INSTANT: Flight = Flight {
        speed: f32::INFINITY,
        max_lead: 0.0,
        min_sec: 0.0,
        max_sec: 0.0,
        extra_sec: 0.0,
    };

    /// Expected time to cover `distance`.
    #[inline]
    pub fn duration(&self, distance: f32) -> f32 {
        (distance / self.speed).clamp(self.min_sec, self.max_sec)
    }
}

/// Building damage multiplier of small arms.
pub(super) const SMALL_ARMS_SIEGE_MULT: f32 = 0.5;

/// Infantry against infantry and engineers.
pub const RIFLE: WeaponSpec = WeaponSpec {
    projectile: ProjectileKind::RifleTracer,
    slot: WeaponSlot::Primary,
    range: 16.0,
    damage: 13.0,
    cooldown_sec: 0.45,
    spread: Spread {
        base: 0.02,
        at_range: 0.08,
        curve: 1.4,
        moving: 0.06,
        fortified_mult: 0.72,
    },
    flight: Flight::INSTANT,
    splash_radius: 0.0,
    siege_mult: SMALL_ARMS_SIEGE_MULT,
};

/// Infantry against tanks, buildings and helicopters. Only while fortified, garrisoned, or
/// standing still for `INF_BAZOOKA_UNFORTIFIED_WAIT_SEC`.
pub const BAZOOKA: WeaponSpec = WeaponSpec {
    projectile: ProjectileKind::Bazooka,
    slot: WeaponSlot::Secondary,
    range: 28.0,
    damage: 68.0,
    cooldown_sec: 2.2,
    spread: Spread {
        base: 0.025,
        at_range: 0.09,
        curve: 1.5,
        // Only widens the lane that must be clear of allies: the shot itself has no penalty.
        moving: 0.05,
        fortified_mult: 0.75,
    },
    flight: Flight {
        speed: 26.0,
        max_lead: 0.0,
        min_sec: 0.08,
        max_sec: 1.8,
        extra_sec: 0.45,
    },
    splash_radius: 1.35,
    siege_mult: 0.7,
};

/// How the bazooka flies at a helicopter: faster, straighter, and ahead of the target.
/// Target choice and the friendly-fire check go by `BAZOOKA` for both.
pub const BAZOOKA_ANTI_AIR: WeaponSpec = WeaponSpec {
    spread: Spread {
        base: 0.015,
        at_range: 0.055,
        ..BAZOOKA.spread
    },
    flight: Flight {
        speed: 34.0,
        max_lead: 10.0,
        min_sec: 0.08,
        max_sec: 1.6,
        extra_sec: 0.45,
    },
    ..BAZOOKA
};

/// Tanks, against everything on the ground.
pub const TANK_CANNON: WeaponSpec = WeaponSpec {
    projectile: ProjectileKind::TankShell,
    slot: WeaponSlot::Primary,
    range: 54.0,
    damage: 98.0,
    // Slower with an empty ready rack, and under suppression.
    cooldown_sec: TANK_BASE_RELOAD_SEC,
    spread: Spread {
        base: 0.015,
        at_range: 0.10,
        curve: 1.8,
        moving: 0.09,
        fortified_mult: 1.0,
    },
    // Time limits cover the 54 tiles (0.614 s) with room for lead and lobbing over rises.
    flight: Flight {
        speed: 88.0,
        max_lead: 8.0,
        min_sec: 0.04,
        max_sec: 1.10,
        extra_sec: 0.30,
    },
    splash_radius: 2.00,
    siege_mult: 1.45,
};

/// Helicopters against tanks, buildings and other helicopters, and anything they are ordered to
/// attack.
pub const HELI_ROCKET: WeaponSpec = WeaponSpec {
    projectile: ProjectileKind::HeliRocket,
    slot: WeaponSlot::Secondary,
    range: 21.0,
    damage: 90.0,
    cooldown_sec: 1.05,
    spread: Spread {
        base: 0.02,
        at_range: 0.07,
        curve: 1.5,
        moving: 0.035,
        fortified_mult: 1.0,
    },
    flight: Flight {
        speed: 34.0,
        max_lead: 10.0,
        min_sec: 0.08,
        max_sec: 1.0,
        extra_sec: 0.3,
    },
    splash_radius: 2.05,
    siege_mult: 1.15,
};

/// Helicopters against infantry and engineers, and any ground target when out of rockets.
pub const HELI_GUN: WeaponSpec = WeaponSpec {
    projectile: ProjectileKind::HeliGunTracer,
    slot: WeaponSlot::Primary,
    range: 17.0,
    damage: 15.0,
    cooldown_sec: 0.35,
    spread: Spread {
        base: 0.025,
        at_range: 0.08,
        curve: 1.4,
        moving: 0.04,
        fortified_mult: 1.0,
    },
    flight: Flight::INSTANT,
    splash_radius: 0.0,
    siege_mult: SMALL_ARMS_SIEGE_MULT,
};

pub const INF_RIFLE_RANGE: f32 = RIFLE.range;
pub const INF_BAZOOKA_RANGE: f32 = BAZOOKA.range;
pub const TANK_CANNON_RANGE: f32 = TANK_CANNON.range;
pub const HELI_ROCKET_RANGE: f32 = HELI_ROCKET.range;

/// How long infantry in the open must stand still before they can use bazookas.
pub const INF_BAZOOKA_UNFORTIFIED_WAIT_SEC: f32 = 3.0;

/// Tiles per second squared. Rockets fly straight.
pub const TANK_SHELL_GRAVITY: f32 = 18.0;

/// Proximity fuze radius (tiles) when a Helicopter air-to-air rocket passes near an enemy Helicopter.
pub const HELI_AIR_PROXIMITY_FUZE_RADIUS: f32 = 1.80;

/// Non-direct AoE splash damage multiplier (direct hits remain 1.0x).
pub const SPLASH_DAMAGE_MULT: f32 = 0.75;

/// Helicopter nose alignment firing cones (radians):
/// - Rockets require nose alignment within 5% (`<= ±9°` = `0.15707964 rad`).
/// - Chin gun requires nose alignment within 25% (`<= ±22.5°` = `0.3926991 rad`).
pub const HELI_ROCKET_MAX_AIM_RAD: f32 = 0.157_079_64;
pub const HELI_GUN_MAX_AIM_RAD: f32 = std::f32::consts::FRAC_PI_8;

/// Exact local Infantry weapon muzzle tip offset matching `web/src/renderer/geometries.ts`
/// (`+X` forward, `+Z` right, `+Y` up with Three.js `rotation.y = -hull_heading`).
const INF_MUZZLE_FWD: f32 = 0.94;
const INF_MUZZLE_RIGHT: f32 = 0.22;
const INF_MUZZLE_HEIGHT: f32 = 0.56;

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

impl WeaponSpec {
    /// Whether a shot hits at once, rather than flying to its target.
    #[inline]
    pub fn is_ray(&self) -> bool {
        self.flight.speed == f32::INFINITY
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
