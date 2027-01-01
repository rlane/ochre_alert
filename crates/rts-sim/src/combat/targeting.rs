//! Chooses which enemy a unit shoots at.
//!
//! Enemies are considered in groups (the ordered target, aircraft, ground units, buildings), and
//! the first group with a target that is safe to shoot at wins. Within a group the best score
//! does: the distance, weighed by how well the weapon suits the target.

use super::friendly_fire::is_shot_safe_from_friendly_fire;
use super::geometry::{has_clear_bazooka_line, infantry_muzzle_pos, longest_side};
use super::weapons::{Weapon, WeaponSlot, WeaponStats};
use crate::fow::FowSystem;
use crate::soa::{BuildingStore, UnitStore, BAZOOKA_STATE_BAZOOKA, BAZOOKA_STATE_PACKING};
use crate::spatial::SpatialHash;
use crate::spotting::{
    extrapolate_report, has_target_los, initial_lay_bias, spotted_spread_mult, SpotDemand,
    SpottingSystem, MAX_SPOT_DRIFT, WARM_HANDOFF_TICKS,
};
use crate::terrain::TerrainGrid;
use crate::types::{
    is_pos_in_smoke, wrap_angle, BuildingKind, ProjectileKind, SmokeCloud, UnitKind, UnitOrder,
    BLDG_FLAG_ALIVE, BLDG_FLAG_RUINED, NEUTRAL_ID, UNIT_FLAG_ALIVE, UNIT_FLAG_DOCKED,
    UNIT_FLAG_FORTIFIED, UNIT_FLAG_FORTIFYING, UNIT_FLAG_HOLD_FIRE, UNIT_FLAG_MOVING,
    UNIT_FLAG_REVEALED, UNIT_FLAG_STEALTH,
};
use crate::vars::GameVars;

/// How many targets of one group are checked for allies in the way before the unit gives up and
/// holds fire. Without a limit, large packed armies check hundreds.
const MAX_FRIENDLY_FIRE_CHECKS: usize = 14;

/// Half-angle of a helicopter's forward flight cone (`60°`). Targets or long move orders
/// outside this cone would force sideways strafing or reversing.
pub(crate) const HELI_FORWARD_ARC_RAD: f32 = std::f32::consts::FRAC_PI_3;

/// Minimum squared distance from destination at which a helicopter enforces forward flight.
const HELI_FAST_FLIGHT_STOP_SQ: f32 = 1.5 * 1.5;

/// Returns the travel heading when helicopter `i` should fly nose-forward instead of strafing
/// or reversing:
/// - Always for `HelipadReload` / `RepairAtBuilding` orders (at any distance beyond 1.5 tiles)
/// - For `Move` / `FormationSlot` orders when latched in `heli_retreat_mode`, or while remaining
///   distance exceeds `vars.helicopter.reverse_max_dist`.
pub(crate) fn heli_forward_flight_dir(
    vars: &GameVars,
    units: &UnitStore,
    buildings: &BuildingStore,
    i: usize,
) -> Option<f32> {
    if units.kind[i] != UnitKind::Helicopter as u8 {
        return None;
    }
    let order = units.order_queue[i].front().copied()?;
    match order {
        UnitOrder::HelipadReload { helipad_id }
        | UnitOrder::RepairAtBuilding {
            building_id: helipad_id,
        } => {
            let bi = buildings.index_of(helipad_id)?;
            let dx = buildings.pos_x[bi] - units.pos_x[i];
            let dz = buildings.pos_z[bi] - units.pos_z[i];
            (dx * dx + dz * dz > HELI_FAST_FLIGHT_STOP_SQ).then(|| dz.atan2(dx))
        }
        UnitOrder::Move { x, z } | UnitOrder::FormationSlot { x, z, .. } => {
            let dx = x - units.pos_x[i];
            let dz = z - units.pos_z[i];
            let dist_sq = dx * dx + dz * dz;
            if dist_sq <= HELI_FAST_FLIGHT_STOP_SQ {
                return None;
            }
            let max_rev = vars.helicopter.reverse_max_dist;
            if units.heli_retreat_mode[i] != 0 || dist_sq > max_rev * max_rev {
                Some(dz.atan2(dx))
            } else {
                None
            }
        }
        _ => None,
    }
}

/// The unit that is looking for something to shoot at, and what it can know about the world.
pub(super) struct Shooter<'a> {
    pub vars: &'a GameVars,
    pub i: usize,
    pub tick: u32,
    pub units: &'a UnitStore,
    pub buildings: &'a BuildingStore,
    pub spatial: &'a SpatialHash,
    pub fow: &'a FowSystem,
    pub spotting: &'a SpottingSystem,
    pub terrain: Option<&'a TerrainGrid>,
    pub smoke_clouds: &'a [SmokeCloud],

    pub kind: UnitKind,
    pub team: u8,
    pub id: u32,
    pub px: f32,
    pub py: f32,
    pub pz: f32,
    pub is_moving: bool,
    is_airborne: bool,
    is_fortified: bool,
    hold_fire: bool,
    bazooka_state: u8,
    in_smoke: bool,
    /// How much further than usual the unit shoots from where it is: in buildings and on hills.
    reach_mult: f32,
    /// Cached direct-sight radius (without fog range multiplier).
    vision: f32,
    /// Suppressed units shoot less accurately.
    suppression_spread_mult: f32,
    /// When set, this helicopter is in fast forward flight and ignores targets outside its
    /// forward cone (`HELI_FORWARD_ARC_RAD`) around this travel heading.
    heli_flight_dir: Option<f32>,
}

/// Independent per-unit bazooka target assessment within `bazooka.range * reach_mult`.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct BazookaDemand {
    pub force_rifle: bool,
    pub force_bazooka: bool,
    /// Threat-weighted fraction of engageable targets that need a bazooka (`0.0..=1.0`).
    pub probability: f32,
    /// True if any engageable enemy unit or building lies within bazooka center-to-center range.
    pub any_enemy_in_baz_range: bool,
}

/// Evaluates whether stationary Infantry `i` wants to deploy/keep its bazooka without any
/// cross-unit coordination inside the simulation. Only direct-sight targets count (indirect
/// spotting fire is Tank-only).
#[allow(clippy::too_many_arguments)]
pub(crate) fn bazooka_target_demand(
    vars: &GameVars,
    i: usize,
    tick: u32,
    units: &UnitStore,
    buildings: &BuildingStore,
    spatial: &SpatialHash,
    fow: &FowSystem,
    spotting: &SpottingSystem,
    terrain: Option<&TerrainGrid>,
    smoke_clouds: &[SmokeCloud],
    ordered_target_id: u32,
) -> BazookaDemand {
    let flags = units.flags[i];
    if (flags & UNIT_FLAG_ALIVE) == 0 || (flags & UNIT_FLAG_DOCKED) != 0 {
        return BazookaDemand::default();
    }
    if ordered_target_id == 0 && (flags & UNIT_FLAG_HOLD_FIRE) != 0 {
        return BazookaDemand::default();
    }
    let (px, pz) = (units.pos_x[i], units.pos_z[i]);
    let py = units.pos_y[i];
    let base_reach = vars.reach_mult(units, i, buildings);
    let reach_mult = base_reach * vars.fog.range_mult(UnitKind::Infantry, py);
    let vision = vars.unit(UnitKind::Infantry).vision * base_reach
        + vars.fog.vision_bonus(UnitKind::Infantry, py);
    let shooter = Shooter {
        vars,
        i,
        tick,
        units,
        buildings,
        spatial,
        fow,
        spotting,
        terrain,
        smoke_clouds,
        kind: UnitKind::Infantry,
        team: units.team[i],
        id: units.ids[i],
        px,
        py,
        pz,
        is_moving: (flags & UNIT_FLAG_MOVING) != 0,
        is_airborne: false,
        is_fortified: (flags & UNIT_FLAG_FORTIFIED) != 0,
        hold_fire: (flags & UNIT_FLAG_HOLD_FIRE) != 0,
        bazooka_state: units.bazooka_state[i],
        in_smoke: is_pos_in_smoke(smoke_clouds, px, pz),
        reach_mult,
        vision,
        suppression_spread_mult: 1.0,
        heli_flight_dir: None,
    };
    let baz_range = vars.weapons.bazooka.range * reach_mult;
    let baz_range_sq = baz_range * baz_range;
    let scan_range = baz_range;

    let check_baz_target = |target: &Target| -> bool {
        let d_sq = (target.x - px).powi(2) + (target.z - pz).powi(2);
        shooter.has_direct_sight_to(target)
            && d_sq <= baz_range_sq
            && shooter.has_clear_bazooka_line(target)
    };

    if ordered_target_id != 0 {
        if let Some(ti) = units.index_of(ordered_target_id) {
            if shooter.can_engage_unit(ti) {
                let kind = UnitKind::from_u8(units.kind[ti]).unwrap_or(UnitKind::Infantry);
                let is_baz = matches!(kind, UnitKind::Tank | UnitKind::Helicopter);
                if is_baz {
                    let is_air = kind == UnitKind::Helicopter;
                    let tgt = shooter.unit_target(ti, if is_air { 0.0 } else { 0.5 }, true);
                    return BazookaDemand {
                        force_bazooka: check_baz_target(&tgt),
                        ..Default::default()
                    };
                }
                return BazookaDemand {
                    force_rifle: true,
                    ..Default::default()
                };
            }
        } else if let Some(bi) = buildings.index_of(ordered_target_id) {
            if shooter.can_engage_building(bi) {
                let bkind = BuildingKind::from_u8(buildings.kind[bi]);
                let is_civ = bkind.is_some_and(BuildingKind::is_civilian);
                let is_bridge = bkind.is_some_and(BuildingKind::is_bridge);
                if !is_civ || shooter.has_enemy_inside(bi) {
                    let aim_height = if is_bridge { 0.0 } else { 1.2 };
                    let tgt = shooter.building_target(bi, aim_height, true);
                    return BazookaDemand {
                        force_bazooka: check_baz_target(&tgt),
                        ..Default::default()
                    };
                }
            }
        }
    }

    if shooter.hold_fire {
        return BazookaDemand::default();
    }

    let mut w_baz = 0.0_f32;
    let mut w_rif = 0.0_f32;
    let mut any_enemy_in_baz_range = false;
    spatial.for_each_air_unit(px, pz, scan_range, |ti| {
        if ti == i || units.team[ti] == shooter.team {
            return;
        }
        let dx = units.pos_x[ti] - px;
        let dz = units.pos_z[ti] - pz;
        if dx * dx + dz * dz > baz_range_sq || !shooter.can_engage_unit(ti) {
            return;
        }
        any_enemy_in_baz_range = true;
        let tgt = shooter.unit_target(ti, 0.0, false);
        if check_baz_target(&tgt) {
            w_baz += 4.0;
        }
    });
    spatial.for_each_ground_unit(px, pz, scan_range, |ti| {
        if ti == i || units.team[ti] == shooter.team {
            return;
        }
        let dx = units.pos_x[ti] - px;
        let dz = units.pos_z[ti] - pz;
        if dx * dx + dz * dz > baz_range_sq || !shooter.can_engage_unit(ti) {
            return;
        }
        any_enemy_in_baz_range = true;
        match UnitKind::from_u8(units.kind[ti]).unwrap_or(UnitKind::Infantry) {
            UnitKind::Tank => {
                let tgt = shooter.unit_target(ti, 0.5, false);
                if check_baz_target(&tgt) {
                    w_baz += 3.0;
                }
            }
            UnitKind::Helicopter => {
                let tgt = shooter.unit_target(ti, 0.0, false);
                if check_baz_target(&tgt) {
                    w_baz += 4.0;
                }
            }
            UnitKind::Infantry | UnitKind::Engineer => {
                let tgt = shooter.unit_target(ti, 0.5, false);
                if shooter.has_direct_sight_to(&tgt) {
                    w_rif += 1.0;
                }
            }
        }
    });
    spatial.for_each_building(px, pz, scan_range, |bi| {
        let team = buildings.team[bi];
        if team == shooter.team || (team == NEUTRAL_ID && buildings.garrison_count[bi] == 0) {
            return;
        }
        let dx = buildings.pos_x[bi] - px;
        let dz = buildings.pos_z[bi] - pz;
        if dx * dx + dz * dz > baz_range_sq {
            return;
        }
        // Never auto-target intact bridges; only explicit AttackEntity demolishes them.
        if BuildingKind::from_u8(buildings.kind[bi]).is_some_and(BuildingKind::is_bridge) {
            return;
        }
        if team == NEUTRAL_ID && !shooter.has_enemy_inside(bi) {
            return;
        }
        if shooter.can_engage_building(bi) {
            any_enemy_in_baz_range = true;
            let tgt = shooter.building_target(bi, 1.4, false);
            if check_baz_target(&tgt) {
                w_baz += 2.0;
            }
        }
    });
    let total = w_baz + w_rif;
    BazookaDemand {
        probability: if w_baz > 0.0 && total > 0.0 {
            (w_baz / total).clamp(0.0, 1.0)
        } else {
            0.0
        },
        any_enemy_in_baz_range,
        ..Default::default()
    }
}

#[derive(Clone, Copy)]
pub(super) struct Target {
    pub entity_id: u32,
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub vx: f32,
    pub vz: f32,
    pub is_air: bool,
    /// A tank, a helicopter on the ground, or a building.
    pub is_armored: bool,
    is_building: bool,
    is_helicopter: bool,
    /// The unit was ordered to attack this.
    pub is_ordered: bool,
    flags: u32,
    reveal_timer: f32,
    half_extent: f32,
}

/// Initial indirect-fire lay state returned when a shooter selects a spotted target.
#[derive(Debug, Clone, Copy)]
pub struct PlannedSpottedInit {
    pub target_id: u32,
    pub lay_bias_x: f32,
    pub lay_bias_z: f32,
    pub anchor_x: f32,
    pub anchor_z: f32,
}

/// A target in range, with the weapon to use on it.
#[derive(Clone, Copy)]
pub(crate) struct Candidate<'a> {
    pub(super) target: Target,
    pub weapon: Weapon<'a>,
    pub dist: f32,
    /// Lower is better.
    score: f32,
    pub spotted_spread_mult: f32,
    pub spotted_init: Option<PlannedSpottedInit>,
}

pub(super) enum Choice<'a> {
    Safe(Candidate<'a>),
    /// There are targets, but allies are in the way of all of them. This is the best one.
    Blocked(Candidate<'a>),
}

impl<'a> Shooter<'a> {
    /// `None` if the unit cannot shoot at all at the moment.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        vars: &'a GameVars,
        i: usize,
        tick: u32,
        units: &'a UnitStore,
        buildings: &'a BuildingStore,
        spatial: &'a SpatialHash,
        fow: &'a FowSystem,
        spotting: &'a SpottingSystem,
        terrain: Option<&'a TerrainGrid>,
        smoke_clouds: &'a [SmokeCloud],
    ) -> Option<Self> {
        let flags = units.flags[i];
        if (flags & UNIT_FLAG_ALIVE) == 0 || (flags & UNIT_FLAG_DOCKED) != 0 {
            return None;
        }
        // Helicopters have to be in the air to aim.
        if units.landing[i] > 0.0 {
            return None;
        }
        let kind = UnitKind::from_u8(units.kind[i])?;
        if kind == UnitKind::Engineer {
            return None;
        }
        // Infantry cannot shoot while digging in, packing up, or stowing the bazooka.
        if kind == UnitKind::Infantry
            && ((flags & UNIT_FLAG_FORTIFYING) != 0
                || units.bazooka_state[i] == BAZOOKA_STATE_PACKING)
        {
            return None;
        }

        let (px, pz) = (units.pos_x[i], units.pos_z[i]);
        let py = units.pos_y[i];
        let base_reach = vars.reach_mult(units, i, buildings);
        let is_moving = (flags & UNIT_FLAG_MOVING) != 0;
        let is_airborne = units.is_airborne(i);
        let is_fortified = (flags & UNIT_FLAG_FORTIFIED) != 0;
        let suppression = units.suppression.get(i).copied().unwrap_or(0.0);
        Some(Self {
            vars,
            i,
            tick,
            units,
            buildings,
            spatial,
            fow,
            spotting,
            terrain,
            smoke_clouds,
            kind,
            team: units.team[i],
            id: units.ids[i],
            px,
            py,
            pz,
            is_moving,
            is_airborne,
            is_fortified,
            hold_fire: (flags & UNIT_FLAG_HOLD_FIRE) != 0,
            bazooka_state: units.bazooka_state[i],
            in_smoke: !is_airborne && is_pos_in_smoke(smoke_clouds, px, pz),
            reach_mult: base_reach * vars.fog.range_mult(kind, py),
            vision: vars.unit(kind).vision * base_reach + vars.fog.vision_bonus(kind, py),
            suppression_spread_mult: 1.0
                + vars.suppression.spread_increase * suppression.clamp(0.0, 1.0),
            heli_flight_dir: heli_forward_flight_dir(vars, units, buildings, i),
        })
    }

    /// Whether the weapon has cooled down.
    #[inline]
    pub fn is_ready(&self, weapon: Weapon) -> bool {
        let cooldown = match weapon.slot {
            WeaponSlot::Primary => self.units.weapon_cd[self.i],
            WeaponSlot::Secondary => self.units.secondary_cd[self.i],
        };
        cooldown <= 0.0
    }

    /// How far, in radians, a shot at a target `dist` away may stray to each side.
    #[inline]
    pub fn spread(&self, weapon: &WeaponStats, dist: f32, moving: bool) -> f32 {
        let fortified_mult = if self.is_fortified {
            weapon.spread.fortified_mult
        } else {
            1.0
        };
        weapon.spread_angle(dist, moving) * fortified_mult * self.suppression_spread_mult
    }

    fn has_rockets(&self) -> bool {
        self.units.rocket_count[self.i] > 0
    }

    /// How far the unit can shoot with `weapon` from where it is.
    #[inline]
    pub fn range(&self, weapon: &WeaponStats) -> f32 {
        weapon.range * self.reach_mult
    }

    /// The longest range of the weapons that the unit can use now.
    fn max_range(&self) -> f32 {
        let weapons = &self.vars.weapons;
        let range = match self.kind {
            UnitKind::Infantry if self.bazooka_state == BAZOOKA_STATE_BAZOOKA => {
                weapons.bazooka.range
            }
            UnitKind::Infantry => weapons.rifle.range,
            UnitKind::Tank => weapons.tank_cannon.range,
            UnitKind::Helicopter if self.has_rockets() => weapons.heli_rocket.range,
            UnitKind::Helicopter => weapons.heli_gun.range,
            UnitKind::Engineer => 0.0,
        };
        range * self.reach_mult
    }

    /// The weapon that the unit uses against `target`, at any distance.
    fn weapon_against(&self, target: &Target) -> Option<Weapon<'a>> {
        let weapons = &self.vars.weapons;
        match self.kind {
            UnitKind::Infantry if self.bazooka_state == BAZOOKA_STATE_BAZOOKA => {
                (target.is_air || target.is_armored).then_some(weapons.bazooka())
            }
            UnitKind::Infantry => (!(target.is_air || target.is_armored)
                || target.is_building
                || (target.is_helicopter && !target.is_air))
                .then_some(weapons.rifle()),
            UnitKind::Tank => (!target.is_air).then_some(weapons.tank_cannon()),
            // Rockets are too scarce to spend on infantry and engineers unasked.
            UnitKind::Helicopter
                if self.has_rockets()
                    && (target.is_air || target.is_armored || target.is_ordered) =>
            {
                Some(weapons.heli_rocket())
            }
            UnitKind::Helicopter => (!target.is_air).then_some(weapons.heli_gun()),
            UnitKind::Engineer => None,
        }
    }

    /// Finds the best target for the unit using a caller-owned scratch buffer.
    /// `ordered_target_id` is 0 without an attack order.
    pub fn choose_target_with_scratch<'g>(
        &self,
        ordered_target_id: u32,
        demands_out: &mut Vec<SpotDemand>,
        group_buf: &'g mut Vec<Candidate<'a>>,
    ) -> Option<Choice<'a>> {
        group_buf.clear();
        let mut search = Search {
            shooter: self,
            group: group_buf,
            blocked: None,
            demands: demands_out,
        };
        if ordered_target_id != 0 {
            search.add_ordered_target(ordered_target_id);
            if let Some(best) = search.finish_group() {
                return Some(Choice::Safe(best));
            }
        }
        if !self.hold_fire {
            let groups = [
                Search::add_aircraft,
                Search::add_ground_units,
                Search::add_buildings,
            ];
            for add_group in groups {
                add_group(&mut search);
                if let Some(best) = search.finish_group() {
                    return Some(Choice::Safe(best));
                }
            }
        }
        search.blocked.map(Choice::Blocked)
    }

    fn unit_uses_spotting(&self) -> bool {
        self.kind == UnitKind::Tank
    }

    /// True if a straight-line bazooka rocket from this infantry clears intervening terrain.
    fn has_clear_bazooka_line(&self, target: &Target) -> bool {
        let Some(terrain) = self.terrain else {
            return true;
        };
        let aim_angle = (target.z - self.pz).atan2(target.x - self.px);
        let muzzle = infantry_muzzle_pos(self.units, self.buildings, self.i, aim_angle);
        let stop_margin = if target.is_building {
            target.half_extent + 0.75
        } else {
            1.25
        };
        has_clear_bazooka_line(terrain, muzzle, [target.x, target.y, target.z], stop_margin)
    }

    /// True if this shooter has direct, unassisted line of sight to `target`.
    fn has_direct_sight_to(&self, target: &Target) -> bool {
        let vision = self.vision;
        let dx = target.x - self.px;
        let dz = target.z - self.pz;
        let dist_sq = dx * dx + dz * dz;
        let is_unrevealed_stealth = !target.is_building
            && (target.flags & UNIT_FLAG_STEALTH) != 0
            && target.reveal_timer <= 0.0;
        if is_unrevealed_stealth {
            let det_r = self.vars.stealth_detect_radius_for(self.kind, target.flags);
            if dist_sq > det_r * det_r {
                return false;
            }
        }
        let Some(terrain) = self.terrain else {
            return if target.is_building && target.half_extent > 0.0 {
                let edge_dist = (dist_sq.sqrt() - target.half_extent).max(0.0);
                edge_dist <= vision
            } else {
                dist_sq <= vision * vision
            };
        };
        if has_target_los(
            self.fow,
            terrain,
            self.px,
            self.py,
            self.pz,
            vision,
            self.is_airborne,
            target.x,
            target.z,
            target.is_building,
            target.half_extent,
            self.smoke_clouds,
            self.vars.smoke.vision,
        ) {
            return true;
        }
        // Coarse 2x2 FoW cell boundary guard (strictly monotonic: independent of allies):
        // if this unit's own vision covers the target's FoW cell center without smoke or cliff
        // occlusion, treat it as direct sight so a lone unit never radios coordinates to itself.
        if !self.in_smoke
            && !is_unrevealed_stealth
            && !target.is_building
            && !self.target_in_smoke(target.x, target.z)
        {
            let cell_cx = (target.x * 0.5).floor() * 2.0 + 1.0;
            let cell_cz = (target.z * 0.5).floor() * 2.0 + 1.0;
            if self.fow.has_direct_los(
                terrain,
                self.px,
                self.py,
                self.pz,
                vision,
                self.is_airborne,
                cell_cx,
                cell_cz,
                self.smoke_clouds,
                self.vars.smoke.vision,
            ) {
                return true;
            }
        }
        false
    }

    /// True if the target lies inside smoke (hard-blocked for airborne helis and ground shooters > 3.5t).
    fn target_in_smoke(&self, x: f32, z: f32) -> bool {
        !self.smoke_clouds.is_empty() && is_pos_in_smoke(self.smoke_clouds, x, z)
    }

    fn can_engage_unit(&self, ti: usize) -> bool {
        let units = self.units;
        let flags = units.flags[ti];
        if (flags & UNIT_FLAG_ALIVE) == 0
            || (flags & UNIT_FLAG_DOCKED) != 0
            || units.team[ti] == self.team
        {
            return false;
        }
        let (tx, tz) = (units.pos_x[ti], units.pos_z[ti]);
        if self.target_in_smoke(tx, tz) {
            if self.is_airborne {
                return false;
            }
            let dx = tx - self.px;
            let dz = tz - self.pz;
            let is_close = dx * dx + dz * dz <= self.vars.smoke.vision * self.vars.smoke.vision;
            let is_hidden = (flags & UNIT_FLAG_STEALTH) != 0 && (flags & UNIT_FLAG_REVEALED) == 0;
            return is_close && !is_hidden;
        }
        self.fow.is_unit_visible_to_team(units, ti, self.team)
    }

    fn can_engage_building(&self, bi: usize) -> bool {
        let buildings = self.buildings;
        let kind = BuildingKind::from_u8(buildings.kind[bi]).unwrap_or(BuildingKind::Barracks);
        if (buildings.flags[bi] & BLDG_FLAG_ALIVE) == 0
            || kind.is_indestructible()
            || (kind.is_bridge() && (buildings.flags[bi] & BLDG_FLAG_RUINED) != 0)
            || buildings.team[bi] == self.team
        {
            return false;
        }
        let (bx, bz) = (buildings.pos_x[bi], buildings.pos_z[bi]);
        if self.target_in_smoke(bx, bz) {
            if self.is_airborne {
                return false;
            }
            let dx = bx - self.px;
            let dz = bz - self.pz;
            let edge_dist = (dx * dx + dz * dz).sqrt() - longest_side(buildings, bi) * 0.5;
            return edge_dist <= self.vars.smoke.vision;
        }
        let half_ext = longest_side(buildings, bi) * 0.5;
        if self
            .fow
            .is_building_live_visible(self.team, bx, bz, half_ext)
        {
            return true;
        }
        let dx = bx - self.px;
        let dz = bz - self.pz;
        let dist = dx.hypot(dz);
        if dist <= half_ext {
            return true;
        }
        let t = (dist - half_ext) / dist;
        self.fow
            .is_live_visible(self.team, self.px + dx * t, self.pz + dz * t)
    }

    /// Whether any live enemy unit is inside building `bi`.
    fn has_enemy_inside(&self, bi: usize) -> bool {
        if self.buildings.garrison_count[bi] == 0 {
            return false;
        }
        self.buildings.garrison_units[bi].iter().any(|&uid| {
            self.units.index_of(uid).is_some_and(|ui| {
                (self.units.flags[ui] & UNIT_FLAG_ALIVE) != 0
                    && self.units.hp[ui] > 0.0
                    && self.units.team[ui] != self.team
            })
        })
    }

    fn unit_target(&self, ti: usize, aim_height: f32, is_ordered: bool) -> Target {
        let units = self.units;
        let kind = UnitKind::from_u8(units.kind[ti]).unwrap_or(UnitKind::Infantry);
        Target {
            entity_id: units.ids[ti],
            x: units.pos_x[ti],
            y: units.pos_y[ti] + aim_height,
            z: units.pos_z[ti],
            vx: units.vel_x[ti],
            vz: units.vel_z[ti],
            is_air: units.is_airborne(ti),
            is_armored: kind == UnitKind::Tank || (kind.is_air() && !units.is_airborne(ti)),
            is_building: false,
            is_helicopter: kind.is_air(),
            is_ordered,
            flags: units.flags[ti],
            reveal_timer: units.reveal_timer[ti],
            half_extent: 0.0,
        }
    }

    fn building_target(&self, bi: usize, aim_height: f32, is_ordered: bool) -> Target {
        Target {
            entity_id: self.buildings.ids[bi],
            x: self.buildings.pos_x[bi],
            y: self.buildings.pos_y[bi] + aim_height,
            z: self.buildings.pos_z[bi],
            vx: 0.0,
            vz: 0.0,
            is_air: false,
            is_armored: true,
            is_building: true,
            is_helicopter: false,
            is_ordered,
            flags: 0,
            reveal_timer: 1.0,
            half_extent: longest_side(self.buildings, bi) * 0.5,
        }
    }
}

struct Search<'s, 'g, 'a> {
    shooter: &'s Shooter<'a>,
    group: &'g mut Vec<Candidate<'a>>,
    blocked: Option<Candidate<'a>>,
    demands: &'s mut Vec<SpotDemand>,
}

impl<'a> Search<'_, '_, 'a> {
    fn add_ordered_target(&mut self, id: u32) {
        let s = self.shooter;
        if let Some(ti) = s.units.index_of(id) {
            if s.can_engage_unit(ti) {
                let is_air = s.units.kind[ti] == UnitKind::Helicopter as u8;
                let aim_height = if is_air { 0.0 } else { 0.5 };
                self.add(s.unit_target(ti, aim_height, true), 4.0);
            }
        } else if let Some(bi) = s.buildings.index_of(id) {
            if s.can_engage_building(bi) {
                let bkind = BuildingKind::from_u8(s.buildings.kind[bi]);
                let is_civ = bkind.is_some_and(BuildingKind::is_civilian);
                let is_bridge = bkind.is_some_and(BuildingKind::is_bridge);
                if !is_civ || s.has_enemy_inside(bi) {
                    let aim_height = if is_bridge { 0.0 } else { 1.2 };
                    self.add(s.building_target(bi, aim_height, true), 3.0);
                }
            }
        }
    }

    fn add_aircraft(&mut self) {
        let s = self.shooter;
        let priority = match s.kind {
            UnitKind::Infantry if s.bazooka_state == BAZOOKA_STATE_BAZOOKA => 2.4,
            UnitKind::Helicopter if s.has_rockets() => 1.8,
            _ => return,
        };
        let scan_range = self.unit_scan_range();
        let check_range = !s.unit_uses_spotting();
        let scan_r_sq = scan_range * scan_range;
        s.spatial.for_each_air_unit(s.px, s.pz, scan_range, |ti| {
            if ti == s.i || s.units.team[ti] == s.team {
                return;
            }
            if check_range {
                let dx = s.units.pos_x[ti] - s.px;
                let dz = s.units.pos_z[ti] - s.pz;
                if dx * dx + dz * dz > scan_r_sq {
                    return;
                }
            }
            if s.can_engage_unit(ti) {
                self.add(s.unit_target(ti, 0.0, false), priority);
            }
        });
    }

    fn add_ground_units(&mut self) {
        let s = self.shooter;
        let scan_range = self.unit_scan_range();
        let check_range = !s.unit_uses_spotting();
        let scan_r_sq = scan_range * scan_range;
        s.spatial
            .for_each_ground_unit(s.px, s.pz, scan_range, |ti| {
                if ti == s.i || s.units.team[ti] == s.team {
                    return;
                }
                if check_range {
                    let dx = s.units.pos_x[ti] - s.px;
                    let dz = s.units.pos_z[ti] - s.pz;
                    if dx * dx + dz * dz > scan_r_sq {
                        return;
                    }
                }
                if !s.can_engage_unit(ti) {
                    return;
                }
                let target = s.unit_target(ti, 0.5, false);
                let priority = match (s.kind, target.is_armored) {
                    (UnitKind::Infantry, true) => 2.2,
                    (UnitKind::Helicopter, true) => 2.5,
                    (UnitKind::Tank, false) => 1.6,
                    _ => 1.3,
                };
                self.add(target, priority);
            });
    }

    fn add_buildings(&mut self) {
        let s = self.shooter;
        let scan_range = if s.unit_uses_spotting() {
            s.max_range() + MAX_SPOT_DRIFT
        } else if s.in_smoke {
            s.max_range().min(s.vars.smoke.vision + 3.0)
        } else {
            s.max_range()
        };
        let priority = if s.kind == UnitKind::Tank { 1.4 } else { 0.85 };
        s.spatial.for_each_building(s.px, s.pz, scan_range, |bi| {
            let team = s.buildings.team[bi];
            if team == s.team || (team == NEUTRAL_ID && s.buildings.garrison_count[bi] == 0) {
                return;
            }
            // Never auto-target intact bridges; only explicit AttackEntity demolishes them.
            if BuildingKind::from_u8(s.buildings.kind[bi]).is_some_and(BuildingKind::is_bridge) {
                return;
            }
            // Civilian buildings are only worth shooting at with an enemy inside.
            if team == NEUTRAL_ID && !s.has_enemy_inside(bi) {
                return;
            }
            if s.can_engage_building(bi) {
                self.add(s.building_target(bi, 1.4, false), priority);
            }
        });
    }

    fn unit_scan_range(&self) -> f32 {
        let s = self.shooter;
        let max_range = s.max_range();
        if s.unit_uses_spotting() {
            max_range + MAX_SPOT_DRIFT
        } else if s.in_smoke {
            max_range.min(s.vars.smoke.vision)
        } else {
            max_range
        }
    }

    /// Adds `target` to the group if the unit has a weapon that reaches it.
    fn add(&mut self, target: Target, priority: f32) {
        let s = self.shooter;
        let Some(weapon) = s.weapon_against(&target) else {
            return;
        };
        let dx = target.x - s.px;
        let dz = target.z - s.pz;
        let d_sq = dx * dx + dz * dz;
        let range = s.range(&weapon);
        let uses_spotting = weapon.projectile == ProjectileKind::TankShell;
        if !uses_spotting && (d_sq > range * range || d_sq < 0.01) {
            return;
        }
        let direct = s.has_direct_sight_to(&target);
        if direct {
            if uses_spotting && (d_sq > range * range || d_sq < 0.01) {
                return;
            }
            if weapon.projectile == ProjectileKind::Bazooka && !s.has_clear_bazooka_line(&target) {
                return;
            }
            if let Some(flight_dir) = s.heli_flight_dir {
                if !target.is_ordered
                    && wrap_angle(dz.atan2(dx) - flight_dir).abs() > HELI_FORWARD_ARC_RAD
                {
                    return;
                }
            }
            self.group.push(Candidate {
                target,
                weapon,
                dist: d_sq.sqrt(),
                score: d_sq / priority,
                spotted_spread_mult: 1.0,
                spotted_init: None,
            });
            return;
        }
        if !uses_spotting {
            return;
        }
        let demand_r = range + MAX_SPOT_DRIFT;
        if d_sq <= demand_r * demand_r {
            let warm_handoff = s.units.last_direct_target_id[s.i] == target.entity_id
                && s.tick.saturating_sub(s.units.last_direct_tick[s.i]) <= WARM_HANDOFF_TICKS;
            self.demands.push(SpotDemand {
                target_id: target.entity_id,
                is_building: target.is_building,
                is_ordered: target.is_ordered,
                is_priority: target.is_armored || target.is_air,
                warm_handoff,
                in_range: d_sq <= range * range,
            });
        }
        let Some(report) = s.spotting.active_report(s.team, target.entity_id) else {
            return;
        };
        let (rx, rz) = extrapolate_report(s.vars, report, s.tick);
        let rdx = rx - s.px;
        let rdz = rz - s.pz;
        let report_dist_sq = rdx * rdx + rdz * rdz;
        if report_dist_sq > range * range || report_dist_sq < 0.01 {
            return;
        }
        let report_dist = report_dist_sq.sqrt();
        let (lay_x, lay_z, bracket_steps) = if s.units.spot_target_id[s.i] == target.entity_id {
            (
                s.units.lay_bias_x[s.i],
                s.units.lay_bias_z[s.i],
                s.units.bracket_steps[s.i],
            )
        } else {
            let (bx, bz) = initial_lay_bias(
                s.vars,
                s.id,
                target.entity_id,
                report_dist,
                range,
                s.in_smoke,
            );
            (bx, bz, 0)
        };
        let aim_x = rx + lay_x;
        let aim_z = rz + lay_z;
        let aim_y = if target.is_air {
            target.y
        } else if let Some(terrain) = s.terrain {
            let max_x = (terrain.width as f32 - 1.0).max(0.0);
            let max_z = (terrain.height as f32 - 1.0).max(0.0);
            terrain.sample_height(aim_x.clamp(0.0, max_x), aim_z.clamp(0.0, max_z))
                + if target.is_building { 1.4 } else { 0.5 }
        } else {
            target.y
        };
        let s_mult = spotted_spread_mult(s.vars, bracket_steps, s.in_smoke);
        let aim_dist = (aim_x - s.px).hypot(aim_z - s.pz).max(0.5);
        let aim_target = Target {
            x: aim_x,
            y: aim_y,
            z: aim_z,
            vx: report.vx,
            vz: report.vz,
            ..target
        };
        let sticky = target.entity_id == s.units.spot_target_id[s.i];
        let score = (aim_dist * aim_dist / priority) * 1.35 * if sticky { 0.85 } else { 1.0 };
        self.group.push(Candidate {
            target: aim_target,
            weapon,
            dist: aim_dist,
            score,
            spotted_spread_mult: s_mult,
            spotted_init: Some(PlannedSpottedInit {
                target_id: target.entity_id,
                lay_bias_x: lay_x,
                lay_bias_z: lay_z,
                anchor_x: target.x,
                anchor_z: target.z,
            }),
        });
    }

    /// Empties the group and returns the best target in it that is safe to shoot at.
    ///
    /// The friendly-fire check is far slower than the rest, so it runs from the best target down
    /// and stops at the first safe one.
    fn finish_group(&mut self) -> Option<Candidate<'a>> {
        self.group
            .sort_unstable_by(|a, b| a.score.total_cmp(&b.score));
        let safe = self
            .group
            .iter()
            .take(MAX_FRIENDLY_FIRE_CHECKS)
            .find(|c| is_shot_safe_from_friendly_fire(self.shooter, c))
            .copied();
        if safe.is_none() {
            if let Some(&best) = self.group.first() {
                if self.blocked.is_none_or(|b| best.score < b.score) {
                    self.blocked = Some(best);
                }
            }
        }
        self.group.clear();
        safe
    }
}
