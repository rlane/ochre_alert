//! Hit points: cover, armor, and who gets told about a hit.

use super::Battlefield;
use crate::soa::{BuildingStore, UnitStore};
use crate::types::{
    ProjectileKind, TacticalAlertEvent, UnitKind, WorldFxQueue, ALERT_KIND_BUILDING_UNDER_ATTACK,
    ALERT_KIND_UNIT_UNDER_ATTACK, ARTILLERY_VS_FORTIFIED_INF_MULT, COVER_DAMAGE_MULT,
    FORTIFY_DAMAGE_MULT, MIN_COVER_FORTIFY_DAMAGE_MULT, NEUTRAL_ID, UNIT_FLAG_ALIVE,
    UNIT_FLAG_FORTIFIED, UNIT_FLAG_GARRISONED, UNIT_FLAG_HOLD_FIRE, UNIT_FLAG_STEALTH,
};

/// Returns `true` if building `bi` belongs to `team` OR is a neutral Civilian Building
/// currently garrisoned by at least one alive unit of `team`.
#[inline]
pub fn is_friendly_building(
    buildings: &BuildingStore,
    units: &UnitStore,
    bi: usize,
    team: u8,
) -> bool {
    if buildings.team[bi] == team {
        return true;
    }
    if buildings.team[bi] == NEUTRAL_ID && !buildings.garrison_units[bi].is_empty() {
        return buildings.garrison_units[bi].iter().any(|&uid| {
            units.index_of(uid).is_some_and(|ui| {
                (units.flags[ui] & UNIT_FLAG_ALIVE) != 0 && units.team[ui] == team
            })
        });
    }
    false
}

/// Additional anti-fortified resistance applied to Tank shells hitting fortified Infantry
/// on top of base `FORTIFY_DAMAGE_MULT` (`0.34 * 0.28 ~= 0.095x` raw tank shell damage).
pub const TANK_SHELL_VS_FORTIFIED_INF_MULT: f32 = 0.28;

/// Directional Tank armor damage multipliers relative to hull facing:
/// - Front (`|angle| <= 45°`): `0.65x` (strong front glacis)
/// - Sides (`45° < |angle| <= 135°`): `1.15x`
/// - Rear (`|angle| > 135°`): `1.65x` (vulnerable engine deck)
pub const TANK_ARMOR_FRONT_MULT: f32 = 0.65;
pub const TANK_ARMOR_SIDE_MULT: f32 = 1.15;
pub const TANK_ARMOR_REAR_MULT: f32 = 1.65;

/// Computes directional armor damage multiplier for an incoming hit vector `(incoming_dx, incoming_dz)`
/// pointing from target Tank center toward the projectile's incoming direction, relative to `hull_heading`.
#[inline]
pub fn tank_directional_armor_mult(hull_heading: f32, incoming_dx: f32, incoming_dz: f32) -> f32 {
    if incoming_dx * incoming_dx + incoming_dz * incoming_dz < 1e-6 {
        return 1.0;
    }
    let incoming_ang = incoming_dz.atan2(incoming_dx);
    let abs_ang = crate::types::wrap_angle(incoming_ang - hull_heading).abs();
    if abs_ang <= std::f32::consts::FRAC_PI_4 {
        TANK_ARMOR_FRONT_MULT
    } else if abs_ang <= 3.0 * std::f32::consts::FRAC_PI_4 {
        TANK_ARMOR_SIDE_MULT
    } else {
        TANK_ARMOR_REAR_MULT
    }
}

/// Applies damage to a unit respecting Fortified (`0.34`) and Forest/Garrison cover (`0.60`),
/// floored at `MIN_COVER_FORTIFY_DAMAGE_MULT` (`0.28`) when stacked.
/// Immediately disables `UNIT_FLAG_HOLD_FIRE` whenever any damage is done.
#[inline]
pub fn apply_unit_damage(units: &mut UnitStore, ui: usize, raw_damage: f32) {
    let flags = units.flags[ui];
    if (flags & UNIT_FLAG_ALIVE) != 0 {
        lose_hp(
            units,
            ui,
            raw_damage * cover_mult(flags, FORTIFY_DAMAGE_MULT),
        );
    }
}

/// Applies ordnance damage to a unit with:
/// - Base fortify & cover multipliers (`apply_unit_damage` semantics)
/// - Extra `0.28x` anti-fortified resistance when `ProjectileKind::TankShell` hits fortified Infantry (~`0.10x` raw!)
/// - Directional Tank armor (`0.65x` front <= 45°, `1.15x` side, `1.65x` rear > 135°) for TankShell, Bazooka, and HeliRocket.
#[inline]
pub fn apply_ordnance_unit_damage(
    units: &mut UnitStore,
    ui: usize,
    raw_damage: f32,
    proj_kind: ProjectileKind,
    incoming_dx: f32,
    incoming_dz: f32,
) {
    let flags = units.flags[ui];
    if (flags & UNIT_FLAG_ALIVE) == 0 {
        return;
    }
    let mut mult = if proj_kind == ProjectileKind::ArtilleryShell {
        // Artillery punishes entrenched blobs (0.75x vs fortified Infantry instead of 0.34x * 0.28x!)
        cover_mult(flags, ARTILLERY_VS_FORTIFIED_INF_MULT)
    } else {
        cover_mult(flags, FORTIFY_DAMAGE_MULT)
    };

    if proj_kind == ProjectileKind::TankShell
        && units.kind[ui] == UnitKind::Infantry as u8
        && (flags & UNIT_FLAG_FORTIFIED) != 0
    {
        mult *= TANK_SHELL_VS_FORTIFIED_INF_MULT;
    }

    if units.kind[ui] == UnitKind::Tank as u8
        && matches!(
            proj_kind,
            ProjectileKind::TankShell | ProjectileKind::Bazooka | ProjectileKind::HeliRocket
        )
    {
        mult *= tank_directional_armor_mult(units.hull_heading[ui], incoming_dx, incoming_dz);
    }

    lose_hp(units, ui, raw_damage * mult);
}

fn cover_mult(flags: u32, fortified_mult: f32) -> f32 {
    let mut mult = 1.0_f32;
    if (flags & UNIT_FLAG_FORTIFIED) != 0 {
        mult *= fortified_mult;
    }
    if (flags & (UNIT_FLAG_STEALTH | UNIT_FLAG_GARRISONED)) != 0 {
        mult *= COVER_DAMAGE_MULT;
    }
    mult.max(MIN_COVER_FORTIFY_DAMAGE_MULT)
}

fn lose_hp(units: &mut UnitStore, ui: usize, amount: f32) {
    if amount > 0.0 {
        units.hp[ui] = (units.hp[ui] - amount).max(0.0);
        units.time_since_damaged[ui] = 0.0;
        units.flags[ui] &= !UNIT_FLAG_HOLD_FIRE;
    }
}

/// Applies damage to a building and credits `attacker_player` if it destroys an enemy's.
pub(super) fn damage_building(
    buildings: &mut BuildingStore,
    bi: usize,
    amount: f32,
    attacker_team: u8,
    attacker_player: u8,
    fx: &mut WorldFxQueue,
) {
    let was_standing = buildings.hp[bi] > 0.0;
    buildings.hp[bi] = (buildings.hp[bi] - amount).max(0.0);
    let is_enemy = buildings.team[bi] != NEUTRAL_ID && buildings.team[bi] != attacker_team;
    if was_standing && buildings.hp[bi] <= 0.0 && is_enemy {
        fx.building_kills.push(attacker_player);
    }
}

impl Battlefield<'_> {
    /// Counts a hit on an ally, or alerts the owner of an enemy unit. A shooter caught in its own
    /// blast is neither.
    pub(super) fn report_unit_hit(&mut self, ui: usize, attacker_team: u8, attacker_id: u32) {
        let units = &*self.units;
        let team = units.team[ui];
        if team == attacker_team {
            if units.ids[ui] != attacker_id {
                self.counters.friendly_fire_hits += 1;
            }
        } else if team != NEUTRAL_ID {
            self.fx.alerts.push(TacticalAlertEvent {
                pos: [units.pos_x[ui], units.pos_y[ui], units.pos_z[ui]],
                alert_kind: ALERT_KIND_UNIT_UNDER_ATTACK,
                team,
                player_id: units.owner[ui],
            });
        }
    }

    /// Counts a hit on an ally's building, or alerts the owner of an enemy one.
    pub(super) fn report_building_hit(&mut self, bi: usize, attacker_team: u8) {
        let buildings = &*self.buildings;
        if is_friendly_building(buildings, self.units, bi, attacker_team) {
            self.counters.friendly_fire_hits += 1;
        } else if buildings.team[bi] != NEUTRAL_ID {
            self.fx.alerts.push(TacticalAlertEvent {
                pos: [
                    buildings.pos_x[bi],
                    buildings.pos_y[bi],
                    buildings.pos_z[bi],
                ],
                alert_kind: ALERT_KIND_BUILDING_UNDER_ATTACK,
                team: buildings.team[bi],
                player_id: buildings.owner[bi],
            });
        }
    }
}
