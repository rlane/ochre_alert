//! What a viewer may see of a tick. Everything that is sent to a client passes through here.

use rts_sim::types::{
    split_heli_aux, BuildingKind, FowState, ProjectileKind, BLDG_FLAG_SELECTED, NEUTRAL_ID,
    UNIT_FLAG_DOCKED, UNIT_FLAG_GARRISONED, UNIT_FLAG_HOLD_FIRE, UNIT_FLAG_LOF_BLOCKED,
    UNIT_FLAG_REVEALED, UNIT_FLAG_STEALTH,
};
use rts_sim::view::{BuildingSight, BuildingView};
use rts_sim::UnitKind;

use crate::messages::{
    ArtilleryFlareFxEvent, BazookaLaserFxEvent, FireBallisticEvent, ImpactEvent, QuantizedBuilding,
    QuantizedScrap, QuantizedSmokeCloud, QuantizedUnit, ShotFxEvent, NO_PLAYER, OMNISCIENT_TEAM,
};
use crate::quant::{
    dequantize_ballistic_vel, dequantize_coord, dequantize_height, dequantize_ratio,
    dequantize_scatter_radius, quantize_coord, quantize_ratio,
};

const UNEXPLORED: u8 = FowState::Unexplored as u8;
const SHROUD: u8 = FowState::Shroud as u8;
const VISIBLE: u8 = FowState::Visible as u8;

/// A team's Fog of War, and what the team may see through it.
#[derive(Debug, Clone, Copy)]
pub struct TeamSight<'a> {
    team: u8,
    /// One [`FowState`] per tile. Empty if unknown, which hides everything.
    fow: &'a [u8],
    width: usize,
    height: usize,
}

impl<'a> TeamSight<'a> {
    /// `team` may be `OMNISCIENT_TEAM`, which sees everything and needs no `fow`.
    pub fn new(team: u8, fow: &'a [u8], map_width: u16, map_height: u16) -> Self {
        let (width, height) = (usize::from(map_width), usize::from(map_height));
        let has_grid = team != OMNISCIENT_TEAM && fow.len() == width * height;
        Self {
            team,
            fow: if has_grid { fow } else { &[] },
            width,
            height,
        }
    }

    pub fn is_omniscient(&self) -> bool {
        self.team == OMNISCIENT_TEAM
    }

    /// The Fog of War grid, unless it is unknown or not needed.
    pub fn fow(&self) -> Option<&'a [u8]> {
        (!self.fow.is_empty()).then_some(self.fow)
    }

    /// Whether `team` has no secrets from this viewer.
    fn is_friend(&self, team: u8) -> bool {
        self.is_omniscient() || self.team == team
    }

    /// The [`FowState`] of the tile at a position. Positions outside the map count as its edge.
    #[inline]
    pub fn state_at(&self, x: u16, z: u16) -> u8 {
        if self.fow.is_empty() {
            return UNEXPLORED;
        }
        let tx = clamp_tile(dequantize_coord(x), self.width);
        let tz = clamp_tile(dequantize_coord(z), self.height);
        self.fow[tz * self.width + tx]
    }

    fn sees_position(&self, x: u16, z: u16) -> bool {
        self.is_omniscient() || self.state_at(x, z) == VISIBLE
    }

    /// The best [`FowState`] of the tiles that a building stands on.
    pub fn state_of_building(&self, b: &QuantizedBuilding) -> u8 {
        if self.fow.is_empty() {
            return UNEXPLORED;
        }
        let (cx, cz) = (dequantize_coord(b.pos_x), dequantize_coord(b.pos_z));
        let half_x = f32::from(b.footprint_x.max(1)) * 0.5;
        let half_z = f32::from(b.footprint_z.max(1)) * 0.5;
        let (x0, x1) = (
            clamp_tile(cx - half_x, self.width),
            clamp_tile(cx + half_x, self.width),
        );
        let (z0, z1) = (
            clamp_tile(cz - half_z, self.height),
            clamp_tile(cz + half_z, self.height),
        );
        let mut best = UNEXPLORED;
        for z in z0..=z1 {
            for &state in &self.fow[z * self.width + x0..=z * self.width + x1] {
                if state == VISIBLE {
                    return VISIBLE;
                }
                best = best.max(state);
            }
        }
        best
    }

    /// Enemies must be in live vision, and neither inside a building nor hidden by stealth.
    #[inline]
    pub fn sees_unit(&self, unit: &QuantizedUnit) -> bool {
        if self.is_friend(unit.team) {
            return true;
        }
        let flags = u32::from(unit.flags);
        let inside = (flags & (UNIT_FLAG_GARRISONED | UNIT_FLAG_DOCKED)) != 0;
        let stealthy = (flags & UNIT_FLAG_STEALTH) != 0 && (flags & UNIT_FLAG_REVEALED) == 0;
        !inside && !stealthy && self.state_at(unit.pos_x, unit.pos_z) == VISIBLE
    }

    #[inline]
    pub fn sees_scrap(&self, scrap: &QuantizedScrap) -> bool {
        self.sees_position(scrap.pos_x, scrap.pos_z)
    }

    pub fn sees_shot(&self, e: &ShotFxEvent) -> bool {
        self.is_friend(e.team)
            || self.sees_position(e.origin_x, e.origin_z)
            || self.sees_position(e.end_x, e.end_z)
    }

    pub fn sees_bazooka_laser(&self, e: &BazookaLaserFxEvent) -> bool {
        self.is_friend(e.team)
            || self.sees_position(e.origin_x, e.origin_z)
            || self.sees_position(e.end_x, e.end_z)
    }

    pub fn sees_ballistic(&self, e: &FireBallisticEvent) -> bool {
        if self.is_friend(e.team) || self.sees_position(e.origin_x, e.origin_z) {
            return true;
        }
        // Artillery and smoke shells appear in the air, some tiles away from where they land.
        // Whoever sees the target sees them come down.
        let falls_from_the_sky = e.kind == ProjectileKind::ArtilleryShell as u8
            || e.kind == ProjectileKind::SmokeShell as u8;
        let vel_y = dequantize_ballistic_vel(e.vel_y);
        if !falls_from_the_sky || vel_y >= -1.0 {
            return false;
        }
        let height = dequantize_height(e.origin_y).max(0.0);
        let t = (height / -vel_y).clamp(0.0, 1.5);
        let x = dequantize_coord(e.origin_x) + dequantize_ballistic_vel(e.vel_x) * t;
        let z = dequantize_coord(e.origin_z) + dequantize_ballistic_vel(e.vel_z) * t;
        self.sees_position(quantize_coord(x), quantize_coord(z))
    }

    pub fn sees_impact(&self, e: &ImpactEvent) -> bool {
        // A smoke shell turns its own target from visible to shroud before this is checked.
        let is_smoke = e.kind == ProjectileKind::SmokeShell as u8 && e.flags == 0;
        let needed = if is_smoke { SHROUD } else { VISIBLE };
        self.is_omniscient() || self.state_at(e.pos_x, e.pos_z) >= needed
    }

    pub fn sees_flare(&self, e: &ArtilleryFlareFxEvent) -> bool {
        self.is_friend(e.team) || self.sees_position(e.pos_x, e.pos_z)
    }

    /// Smoke blocks vision, so it shows if any part of it is over explored ground.
    pub fn sees_smoke(&self, cloud: &QuantizedSmokeCloud) -> bool {
        if self.is_omniscient() || self.state_at(cloud.pos_x, cloud.pos_z) >= SHROUD {
            return true;
        }
        if self.fow.is_empty() {
            return false;
        }
        let (cx, cz) = (dequantize_coord(cloud.pos_x), dequantize_coord(cloud.pos_z));
        let r = dequantize_scatter_radius(cloud.radius_q4);
        let xs = clamp_tile(cx - r, self.width)..=clamp_tile(cx + r, self.width);
        let mut zs = clamp_tile(cz - r, self.height)..=clamp_tile(cz + r, self.height);
        zs.any(|z| {
            xs.clone().any(|x| {
                let (dx, dz) = (x as f32 + 0.5 - cx, z as f32 + 0.5 - cz);
                dx * dx + dz * dz <= r * r && self.fow[z * self.width + x] >= SHROUD
            })
        })
    }

    /// Whether the viewer gets credit popups and alerts for `player` of `team`. `viewer_player` is
    /// `NO_PLAYER` for spectators, who get those of the whole team.
    pub fn hears_player(&self, viewer_player: u8, team: u8, player: u8) -> bool {
        self.is_omniscient()
            || (team == self.team
                && (viewer_player == NO_PLAYER || player == NEUTRAL_ID || player == viewer_player))
    }

    /// Removes what the viewer must not know about a unit that it sees.
    #[inline]
    pub fn mask_unit(&self, mut u: QuantizedUnit) -> QuantizedUnit {
        if !self.is_friend(u.team) {
            let orders = UNIT_FLAG_HOLD_FIRE | UNIT_FLAG_LOF_BLOCKED | UNIT_FLAG_DOCKED;
            u.flags &= !(orders as u16);
            if u.kind == UnitKind::Helicopter as u8 {
                // Nobody can see who is inside.
                (u.rocket_count, _) = split_heli_aux(u.rocket_count);
            }
        }
        // Rockets of helicopters, or fortify progress of infantry (`UnitStore::aux_byte`).
        if u.kind != UnitKind::Helicopter as u8 && u.kind != UnitKind::Infantry as u8 {
            u.rocket_count = 0;
        }
        u
    }

    /// Removes what the viewer must not know about a building, given how well it knows it.
    pub fn mask_building(&self, b: QuantizedBuilding, sight: BuildingSight) -> QuantizedBuilding {
        if self.is_friend(b.team) {
            QuantizedBuilding {
                flags: b.flags & !BLDG_FLAG_SELECTED,
                ..b
            }
        } else {
            mask_enemy_building(b, sight)
        }
    }
}

/// Applies [`BuildingView::as_seen_by_enemy`] to the wire format.
pub fn mask_enemy_building(b: QuantizedBuilding, sight: BuildingSight) -> QuantizedBuilding {
    let view = BuildingView {
        kind: building_kind(&b),
        team: b.team,
        owner: b.owner,
        progress: dequantize_ratio(b.build_progress),
        detail: b.garrison_count,
        flags: b.flags,
    }
    .as_seen_by_enemy(sight);
    QuantizedBuilding {
        team: view.team,
        owner: view.owner,
        build_progress: quantize_ratio(view.progress),
        garrison_count: view.detail,
        flags: view.flags & !BLDG_FLAG_SELECTED,
        ..b
    }
}

pub(crate) fn building_kind(b: &QuantizedBuilding) -> BuildingKind {
    BuildingKind::from_u8(b.kind).unwrap_or(BuildingKind::Barracks)
}

#[inline]
fn clamp_tile(coord: f32, size: usize) -> usize {
    (coord.floor() as isize).clamp(0, size as isize - 1) as usize
}
