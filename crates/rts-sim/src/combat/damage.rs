//! Hit points: cover, armor, and who gets told about a hit.

use super::suppression::suppress_fully;
use super::Battlefield;
use crate::soa::{BuildingStore, UnitStore};
use crate::types::{
    KillCause, ProjectileKind, TacticalAlertEvent, UnitKind, WorldFxQueue,
    ALERT_KIND_BUILDING_UNDER_ATTACK, ALERT_KIND_UNIT_UNDER_ATTACK, NEUTRAL_ID, UNIT_FLAG_ALIVE,
    UNIT_FLAG_FORTIFIED, UNIT_FLAG_HOLD_FIRE,
};
use crate::vars::{GameVars, SuppressionVars, TankVars};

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

/// The strong front (within 45°), the sides and the weak rear (beyond 135°) take different damage.
///
/// Computes the damage multiplier for an incoming hit vector `(incoming_dx, incoming_dz)`
/// pointing from target Tank center toward the projectile's incoming direction, relative to `hull_heading`.
/// Classifies an incoming hit vector relative to a Tank's `hull_heading`:
/// `Some(0)` = front (`<= 45°`), `Some(1)` = side (`<= 135°`), `Some(2)` = rear (`> 135°`).
#[inline]
pub fn tank_armor_zone(hull_heading: f32, incoming_dx: f32, incoming_dz: f32) -> Option<u8> {
    if incoming_dx * incoming_dx + incoming_dz * incoming_dz < 1e-6 {
        return None;
    }
    let incoming_ang = incoming_dz.atan2(incoming_dx);
    let abs_ang = crate::types::wrap_angle(incoming_ang - hull_heading).abs();
    if abs_ang <= std::f32::consts::FRAC_PI_4 {
        Some(0)
    } else if abs_ang <= 3.0 * std::f32::consts::FRAC_PI_4 {
        Some(1)
    } else {
        Some(2)
    }
}

#[inline]
pub fn tank_directional_armor_mult(
    armor: &TankVars,
    hull_heading: f32,
    incoming_dx: f32,
    incoming_dz: f32,
) -> f32 {
    match tank_armor_zone(hull_heading, incoming_dx, incoming_dz) {
        Some(0) => armor.armor_front,
        Some(1) => armor.armor_side,
        Some(2) => armor.armor_rear,
        _ => 1.0,
    }
}

/// Applies damage to a unit, reduced by fortification and cover, but to no less than
/// `cover.min_mult`.
/// Immediately disables `UNIT_FLAG_HOLD_FIRE` whenever any damage is done.
#[inline]
pub fn apply_unit_damage(vars: &GameVars, units: &mut UnitStore, ui: usize, raw_damage: f32) {
    let flags = units.flags[ui];
    if (flags & UNIT_FLAG_ALIVE) != 0 {
        lose_hp(
            &vars.suppression,
            units,
            ui,
            raw_damage * cover_mult(vars, flags, vars.cover.fortified_mult),
        );
    }
}

/// Applies ordnance damage to a unit with:
/// - Base fortify & cover multipliers (`apply_unit_damage` semantics)
/// - Extra `0.28x` anti-fortified resistance when `ProjectileKind::TankShell` hits fortified Infantry (~`0.10x` raw!)
/// - Directional Tank armor (`0.65x` front <= 45°, `1.15x` side, `1.65x` rear > 135°) for TankShell, Bazooka, and HeliRocket.
///
/// Returns the final damage actually applied (`0.0` if the unit is already dead).
#[inline]
pub fn apply_ordnance_unit_damage(
    vars: &GameVars,
    units: &mut UnitStore,
    ui: usize,
    raw_damage: f32,
    proj_kind: ProjectileKind,
    incoming_dx: f32,
    incoming_dz: f32,
) -> f32 {
    let flags = units.flags[ui];
    if (flags & UNIT_FLAG_ALIVE) == 0 {
        return 0.0;
    }
    let mut mult = if proj_kind == ProjectileKind::ArtilleryShell {
        // Artillery punishes entrenched blobs (0.75x vs fortified Infantry instead of 0.34x * 0.28x!)
        cover_mult(vars, flags, vars.cover.artillery_fortified_mult)
    } else {
        cover_mult(vars, flags, vars.cover.fortified_mult)
    };

    if proj_kind == ProjectileKind::TankShell
        && units.kind[ui] == UnitKind::Infantry as u8
        && (flags & UNIT_FLAG_FORTIFIED) != 0
    {
        mult *= vars.cover.tank_shell_fortified_mult;
    }

    if units.kind[ui] == UnitKind::Tank as u8
        && matches!(
            proj_kind,
            ProjectileKind::TankShell | ProjectileKind::Bazooka | ProjectileKind::HeliRocket
        )
    {
        mult *= tank_directional_armor_mult(
            &vars.tank,
            units.hull_heading[ui],
            incoming_dx,
            incoming_dz,
        );
    }

    let final_dmg = raw_damage * mult;
    lose_hp(&vars.suppression, units, ui, final_dmg);
    final_dmg.max(0.0)
}

fn cover_mult(vars: &GameVars, flags: u32, fortified_mult: f32) -> f32 {
    let mut mult = 1.0_f32;
    if (flags & UNIT_FLAG_FORTIFIED) != 0 {
        mult *= fortified_mult;
    }
    mult *= vars.cover_damage_mult(flags);
    mult.max(vars.cover.min_mult)
}

/// A hit that takes a big share of the health that the unit has left also pins it down.
fn lose_hp(vars: &SuppressionVars, units: &mut UnitStore, ui: usize, amount: f32) {
    if amount > 0.0 {
        if amount > units.hp[ui] * vars.heavy_hit {
            suppress_fully(vars, units, ui);
        }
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
    if amount > 0.0 {
        buildings.time_since_damaged[bi] = 0.0;
    }
    let is_enemy = buildings.team[bi] != NEUTRAL_ID && buildings.team[bi] != attacker_team;
    if was_standing && buildings.hp[bi] <= 0.0 && is_enemy {
        fx.building_kills.push(attacker_player);
    }
}

impl Battlefield<'_> {
    /// Counts a hit on an ally, or alerts the owner of an enemy unit. A shooter caught in its own
    /// blast is neither.
    /// Also remembers `cause` and `attacker_team` on the unit, for kill tracking.
    pub(super) fn report_unit_hit(
        &mut self,
        ui: usize,
        attacker_team: u8,
        attacker_id: u32,
        cause: KillCause,
    ) {
        if self.units.hp[ui] > 0.0 {
            self.units.last_hit_cause[ui] = cause as u8;
            self.units.last_hit_team[ui] = attacker_team;
        }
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
