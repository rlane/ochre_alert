//! Sticky Fog-of-War enemy building memory, sighting history, and gunfire noise tracker.

use std::collections::BTreeMap;

use rts_sim::types::{BuildingKind, FowState, ProjectileKind, UnitKind};

use crate::observe::{BotObservation, ObservedNoise};

/// Remembered enemy production building persisted in Shroud until checked visually.
#[derive(Debug, Clone, Copy, serde::Serialize, serde::Deserialize)]
pub struct RememberedBuilding {
    pub id: u32,
    pub kind: BuildingKind,
    pub x: f32,
    pub z: f32,
    pub last_seen_tick: u32,
}

/// Recent enemy unit sighting for short-term ambush/evasion reasoning.
#[derive(Debug, Clone, Copy, serde::Serialize, serde::Deserialize)]
pub struct UnitSighting {
    pub id: u32,
    pub kind: UnitKind,
    pub x: f32,
    pub z: f32,
    pub hp_frac: f32,
    pub stationary: bool,
    pub fortified_or_garr: bool,
    pub last_seen_tick: u32,
}

/// Recent heard gunfire contact (position known, shooter identity unknown).
#[derive(Debug, Clone, Copy, serde::Serialize, serde::Deserialize)]
pub struct NoiseContact {
    pub kind: ProjectileKind,
    pub x: f32,
    pub z: f32,
    pub last_tick: u32,
}

#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct EnemyTracker {
    pub remembered_buildings: BTreeMap<u32, RememberedBuilding>,
    pub recent_units: BTreeMap<u32, UnitSighting>,
    pub recent_noises: Vec<NoiseContact>,
    pub destroyed_prod_count: usize,
}

impl EnemyTracker {
    pub fn update(&mut self, obs: &BotObservation<'_>, noises: &[ObservedNoise]) {
        let tick = obs.tick;

        // Add/update currently visible enemy production buildings.
        let mut live_bldg_ids = Vec::new();
        for b in &obs.enemy_buildings {
            if !b.kind.is_production() {
                continue;
            }
            live_bldg_ids.push(b.id);
            self.remembered_buildings.insert(
                b.id,
                RememberedBuilding {
                    id: b.id,
                    kind: b.kind,
                    x: b.x,
                    z: b.z,
                    last_seen_tick: tick,
                },
            );
        }

        // Purge remembered buildings only when their location is actively Visible and absent.
        let mut newly_destroyed = 0usize;
        self.remembered_buildings.retain(|id, rb| {
            let keep = live_bldg_ids.contains(id) || obs.fow_at(rb.x, rb.z) != FowState::Visible;
            if !keep {
                newly_destroyed += 1;
            }
            keep
        });
        self.destroyed_prod_count = self.destroyed_prod_count.saturating_add(newly_destroyed);

        // Update visible enemy unit sightings.
        for u in &obs.enemy_units {
            self.recent_units.insert(
                u.id,
                UnitSighting {
                    id: u.id,
                    kind: u.kind,
                    x: u.x,
                    z: u.z,
                    hp_frac: u.hp / u.max_hp.max(1.0),
                    stationary: !u.is_moving(),
                    fortified_or_garr: u.is_fortified() || u.is_garrisoned(),
                    last_seen_tick: tick,
                },
            );
        }
        // Expire old sightings after 12 seconds (or if Visible and gone).
        self.recent_units.retain(|id, s| {
            let age = tick.saturating_sub(s.last_seen_tick);
            if age == 0 {
                return true;
            }
            age < 240
                && !obs.enemy_units.iter().any(|u| u.id == *id)
                && obs.fow_at(s.x, s.z) != FowState::Visible
        });

        // Merge incoming gunfire noises with short decay (6 seconds).
        self.recent_noises
            .retain(|n| tick.saturating_sub(n.last_tick) < 120);
        for &n in noises {
            if let Some(existing) = self
                .recent_noises
                .iter_mut()
                .find(|c| c.kind == n.kind && (c.x - n.x).hypot(c.z - n.z) < 6.0)
            {
                existing.x = n.x;
                existing.z = n.z;
                existing.last_tick = tick.saturating_sub(n.age_ticks);
            } else if self.recent_noises.len() < 48 {
                self.recent_noises.push(NoiseContact {
                    kind: n.kind,
                    x: n.x,
                    z: n.z,
                    last_tick: tick.saturating_sub(n.age_ticks),
                });
            }
        }
    }

    /// Returns the position of the remembered enemy production building closest to `(ref_x, ref_z)`
    /// (never averages across separate bases, which in 2v2 points into empty midfield).
    pub fn nearest_enemy_base(&self, ref_x: f32, ref_z: f32) -> Option<(f32, f32)> {
        self.remembered_buildings
            .values()
            .min_by(|a, b| {
                (a.x - ref_x)
                    .hypot(a.z - ref_z)
                    .total_cmp(&(b.x - ref_x).hypot(b.z - ref_z))
            })
            .map(|b| (b.x, b.z))
    }

    /// Returns count of remembered enemy buildings of `kind`.
    pub fn remembered_count(&self, kind: BuildingKind) -> usize {
        self.remembered_buildings
            .values()
            .filter(|b| b.kind == kind)
            .count()
    }
}
