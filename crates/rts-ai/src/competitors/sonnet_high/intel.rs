//! FoW-only memory: where home is, which enemy units were seen lately, which enemy bases exist.

use std::collections::BTreeMap;

use rts_sim::types::{FowState, UnitKind};

use crate::observe::{BotObservation, ObservedUnit};

use super::orders::dist;

#[derive(Debug, Clone, Copy)]
pub struct Sighting {
    pub x: f32,
    pub z: f32,
    pub strength: f32,
    pub kind: UnitKind,
    pub tick: u32,
}

#[derive(Debug, Clone, Copy)]
pub struct Site {
    pub x: f32,
    pub z: f32,
}

#[derive(Default)]
pub struct Intel {
    home: Option<(f32, f32)>,
    pub seen: BTreeMap<u32, Sighting>,
    pub sites: BTreeMap<u32, Site>,
    /// Latched while an early Infantry rush looks likely.
    pub rush: bool,
    /// Largest number of enemy Infantry accounted for at once during the opening.
    pub rush_size: usize,
    armor_seen: bool,
}

/// Rough combat value: a healthy Infantry is 1.
pub fn strength(u: &ObservedUnit) -> f32 {
    let hp = (u.hp / u.max_hp.max(1.0)).clamp(0.25, 1.0);
    match u.kind {
        UnitKind::Tank => 4.5 * hp,
        UnitKind::Helicopter => 4.0 * hp,
        UnitKind::Infantry if u.is_fortified() || u.is_garrisoned() => 1.8 * hp,
        UnitKind::Infantry => hp,
        UnitKind::Engineer => 0.0,
    }
}

impl Intel {
    pub fn update(&mut self, obs: &BotObservation<'_>) {
        if self.home.is_none() {
            self.home = obs
                .my_buildings
                .first()
                .map(|b| (b.x, b.z))
                .or_else(|| obs.my_units.first().map(|u| (u.x, u.z)));
        }

        for e in &obs.enemy_units {
            self.seen.insert(
                e.id,
                Sighting {
                    x: e.x,
                    z: e.z,
                    strength: strength(e),
                    kind: e.kind,
                    tick: obs.tick,
                },
            );
        }
        // Forget old sightings, and ones whose spot we can see is now empty.
        self.seen.retain(|_, s| {
            let age = obs.tick.saturating_sub(s.tick);
            age < 900 && !(age > 40 && obs.fow_at(s.x, s.z) == FowState::Visible)
        });

        self.detect_rush(obs);

        for b in &obs.enemy_buildings {
            if b.kind.is_production() {
                self.sites.insert(
                    b.id,
                    Site {
                        x: b.x,
                        z: b.z,
                    },
                );
            }
        }
        self.sites.retain(|id, s| {
            obs.fow_at(s.x, s.z) != FowState::Visible
                || obs.enemy_buildings.iter().any(|b| b.id == *id)
        });
    }

    /// Massed Infantry and no armor in the opening means a rush, not a tech build.
    fn detect_rush(&mut self, obs: &BotObservation<'_>) {
        self.armor_seen |= obs.enemy_units.iter().any(|e| e.kind == UnitKind::Tank);
        let (hx, hz) = self.home();
        let recent = self
            .seen
            .values()
            .filter(|s| s.kind == UnitKind::Infantry && obs.tick.saturating_sub(s.tick) <= 600);
        let (mut total, mut close) = (0, 0);
        for s in recent {
            total += 1;
            if dist(s.x, s.z, hx, hz) < 80.0 {
                close += 1;
            }
        }
        let many = match obs.tick {
            0..2400 => 6,
            2400..3600 => 8,
            _ => 11,
        };
        if obs.tick < 5200 && !self.armor_seen && (total >= many || close >= 4) {
            self.rush = true;
            self.rush_size = self.rush_size.max(total);
        }
        // Over once armor shows, or the window has passed with home quiet.
        if self.armor_seen || (obs.tick > 4400 && close == 0) {
            self.rush = false;
        }
    }

    /// Enemy Infantry sighted and not yet written off.
    pub fn enemy_infantry(&self) -> usize {
        self.seen
            .values()
            .filter(|s| s.kind == UnitKind::Infantry)
            .count()
    }

    pub fn home(&self) -> (f32, f32) {
        self.home.unwrap_or((0.0, 0.0))
    }

    /// Nearest known enemy base, else the point mirrored through the map center.
    pub fn enemy_anchor(&self, obs: &BotObservation<'_>) -> (f32, f32) {
        let (hx, hz) = self.home();
        self.sites
            .values()
            .min_by(|a, b| dist(a.x, a.z, hx, hz).total_cmp(&dist(b.x, b.z, hx, hz)))
            .map(|s| (s.x, s.z))
            .unwrap_or((obs.map_width as f32 - hx, obs.map_height as f32 - hz))
    }

    /// Point `d` tiles from home toward the enemy (negative: away), snapped to open ground.
    pub fn along_axis(&self, obs: &BotObservation<'_>, d: f32) -> (f32, f32) {
        let (hx, hz) = self.home();
        let (ex, ez) = self.enemy_anchor(obs);
        let len = dist(hx, hz, ex, ez).max(1.0);
        obs.find_nearest_fair_passable(
            UnitKind::Tank,
            (hx + (ex - hx) / len * d).clamp(6.0, obs.map_width as f32 - 6.0),
            (hz + (ez - hz) / len * d).clamp(6.0, obs.map_height as f32 - 6.0),
            12,
        )
    }

    pub fn enemy_strength(&self) -> f32 {
        self.seen.values().map(|s| s.strength).sum()
    }

    /// Strength of enemies sighted in the last 6 seconds within `r` of a point.
    pub fn enemy_strength_near(&self, obs: &BotObservation<'_>, x: f32, z: f32, r: f32) -> f32 {
        self.seen
            .values()
            .filter(|s| obs.tick.saturating_sub(s.tick) <= 120 && dist(s.x, s.z, x, z) <= r)
            .map(|s| s.strength)
            .sum()
    }

    /// True if any enemy combat unit is currently visible within `r`.
    pub fn danger(&self, obs: &BotObservation<'_>, x: f32, z: f32, r: f32) -> bool {
        obs.enemy_units
            .iter()
            .any(|e| e.kind != UnitKind::Engineer && dist(e.x, e.z, x, z) <= r)
    }
}
