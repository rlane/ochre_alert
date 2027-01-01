//! FoW-only memory: where home is, which enemy units were seen lately, which enemy bases exist.

use std::collections::{BTreeMap, BTreeSet};

use rts_sim::types::{BuildingKind, FowState, UnitKind};

use crate::observe::{BotObservation, ObservedUnit};

use super::orders::dist;

#[derive(Debug, Clone, Copy, serde::Serialize, serde::Deserialize)]
pub struct Sighting {
    pub x: f32,
    pub z: f32,
    pub strength: f32,
    pub kind: UnitKind,
    pub tick: u32,
}

#[derive(Debug, Clone, Copy, serde::Serialize, serde::Deserialize)]
pub struct Site {
    pub x: f32,
    pub z: f32,
}

#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct Intel {
    home: Option<(f32, f32)>,
    pub seen: BTreeMap<u32, Sighting>,
    pub sites: BTreeMap<u32, Site>,
    /// Latched while an early Infantry rush looks likely.
    pub rush: bool,
    /// The alarm is on AND enemy Infantry have crossed to our side.
    pub hot: bool,
    /// Enemy Infantry sighted in the last 30 seconds (not a high-water mark).
    pub rush_size: usize,
    /// Last tick on which the ground at the enemy base was in view.
    pub base_seen_at: Option<u32>,
    armor_seen: bool,
    pub factory_seen: bool,
    /// Most enemy Helicopters ever in view at once.
    pub air: usize,
    /// Helicopters came early and in a pair or more: theirs is a gunship game.
    pub gunships: bool,
    /// Enemy Tanks we watched die: nearly dead when last seen, then gone from ground in view.
    pub tank_kills: usize,
    /// Every enemy Tank seen and when last, until we watch it die.
    tanks: BTreeMap<u32, u32>,
}

/// Helicopters first massed after this tick are a late addition, not their whole game.
const GUNSHIPS_BY: u32 = 7200;
/// Sighting strength of a Tank below 40% health.
const DYING: f32 = 4.5 * 0.4;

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

        let now_seen: BTreeSet<u32> = obs.enemy_units.iter().map(|e| e.id).collect();
        let before = self.seen.len();
        self.seen.retain(|id, s| {
            let died = s.kind == UnitKind::Tank
                && s.strength < DYING
                && obs.tick.saturating_sub(s.tick) <= 30
                && !now_seen.contains(id)
                && obs.fow_at(s.x, s.z) == FowState::Visible;
            if died {
                self.tanks.remove(id);
            }
            !died
        });
        self.tank_kills += before - self.seen.len();

        for e in &obs.enemy_units {
            if e.kind == UnitKind::Tank {
                self.tanks.insert(e.id, obs.tick);
            }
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

        let (ex, ez) = self.enemy_anchor(obs);
        if obs.fow_at(ex, ez) == FowState::Visible {
            self.base_seen_at = Some(obs.tick);
        }

        self.detect_rush(obs);
        let air = obs.enemy_units.iter().filter(|e| e.kind == UnitKind::Helicopter).count();
        self.air = self.air.max(air);
        self.gunships |= self.air >= 2 && obs.tick < GUNSHIPS_BY;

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

    /// A rush is a mass no macro opening fields: 9+ Infantry early, 6+ on our doorstep, or 7+
    /// marching our way behind a lone Engineer with no Factory (a macro screen of 8 stays home).
    /// Armor, a Factory or our own bank ends it.
    fn detect_rush(&mut self, obs: &BotObservation<'_>) {
        self.armor_seen |= obs.enemy_units.iter().any(|e| e.kind == UnitKind::Tank);
        self.factory_seen |= obs
            .enemy_buildings
            .iter()
            .any(|b| b.kind == BuildingKind::Factory);
        let (hx, hz) = self.home();
        let (ex, ez) = self.enemy_anchor(obs);
        let (mut total, mut close, mut engineers, mut advancing) = (0, 0, 0, 0);
        for s in self.seen.values() {
            let fresh = obs.tick.saturating_sub(s.tick) <= 600;
            match s.kind {
                UnitKind::Infantry if fresh => {
                    total += 1;
                    let out = dist(s.x, s.z, hx, hz);
                    if out < 55.0 {
                        close += 1;
                    }
                    if out < dist(s.x, s.z, ex, ez) && obs.tick.saturating_sub(s.tick) <= 300 {
                        advancing += 1;
                    }
                }
                UnitKind::Engineer => engineers += 1,
                _ => {}
            }
        }
        let teching = self.armor_seen || self.factory_seen;
        let early = obs.tick < 3000;
        // Every opposing player fields a normal opening, so the alarm levels scale with them.
        let foes = if obs.ally_buildings.is_empty() && obs.ally_units.is_empty() {
            1
        } else {
            2
        };
        let massed = close >= 6 * foes
            || (early
                && (total >= 9 * foes
                    || (total >= 7 * foes && engineers <= foes && advancing >= 4)));
        if obs.tick < 5200 && !teching && massed {
            self.rush = true;
        }
        // Our own Factory or a quiet late opening ends it, but never while they are coming.
        let coming = advancing >= 4 || close >= 4;
        let tooled = obs
            .my_buildings
            .iter()
            .any(|b| b.kind == BuildingKind::Factory);
        if teching || (!coming && (tooled || obs.tick > 4400)) {
            self.rush = false;
        }
        self.hot = self.rush && coming;
        self.rush_size = total;
    }

    pub fn has_seen_armor(&self) -> bool {
        self.armor_seen
    }

    /// Enemy Infantry sighted and not yet written off.
    pub fn enemy_infantry(&self) -> usize {
        self.seen
            .values()
            .filter(|s| s.kind == UnitKind::Infantry)
            .count()
    }

    /// Enemy Tanks seen in the last three minutes and not watched dying.
    pub fn enemy_tanks(&self, tick: u32) -> usize {
        self.tanks.values().filter(|&&seen| tick.saturating_sub(seen) < 3600).count()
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
