//! Fingerprints of simulation state, used to prove that a change left behaviour untouched.
//!
//! A digest hashes the serialized form, so any field added to the entity stores or player state
//! is covered without editing this file. Renaming or reordering serialized fields therefore
//! changes digests even when behaviour does not.

use std::collections::BTreeMap;
use std::io;

use serde::Serialize;

use crate::sim::World;
use crate::vars::defaults;

/// Named digests, one per part of the world, so a mismatch says what diverged.
pub type StateDigest = Vec<(&'static str, u64)>;

/// 64-bit FNV-1a, fed by `serde_json` without building the JSON in memory.
struct Fnv1a(u64);

impl Fnv1a {
    const fn new() -> Self {
        Self(0xcbf2_9ce4_8422_2325)
    }
}

impl io::Write for Fnv1a {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        for &b in bytes {
            self.0 = (self.0 ^ u64::from(b)).wrapping_mul(0x0000_0100_0000_01b3);
        }
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// Hashes the JSON form of `value`. Floats are hashed exactly, not rounded.
pub fn digest_of<T: Serialize + ?Sized>(value: &T) -> u64 {
    let mut hasher = Fnv1a::new();
    serde_json::to_writer(&mut hasher, value).expect("simulation state serializes");
    hasher.0
}

impl World {
    /// Digests everything that can influence later ticks and survives a checkpoint, plus the
    /// motion telemetry. The effects queue is per-tick; see [`World::fx_digest`].
    pub fn state_digest(&self) -> StateDigest {
        // Hash maps iterate in random order; sort them first.
        let last_seen: Vec<BTreeMap<_, _>> = self
            .last_seen_civ
            .iter()
            .map(|team| team.iter().collect())
            .collect();
        let mut digest = vec![
            ("units", digest_of(&self.units)),
            ("buildings", digest_of(&self.buildings)),
            ("projectiles", digest_of(&self.projectiles)),
            ("scrap", digest_of(&self.scrap)),
            ("players", digest_of(&self.players)),
            ("fow", digest_of(&(&self.fow, last_seen))),
            ("terrain", digest_of(&self.terrain)),
            (
                "misc",
                digest_of(&(
                    (self.tick, self.paused, self.match_status, self.team_count),
                    (self.selected_building_id, self.next_entity_id_raw()),
                    (
                        &self.pending_artillery,
                        &self.smoke_clouds,
                        &self.map_pings,
                        &self.noises,
                    ),
                    (&self.counters, self.camera_bounds),
                )),
            ),
            ("telemetry", digest_of(&self.compute_pathing_telemetry())),
        ];
        if !self.flattened_crops.is_empty() {
            digest.push(("flattened_crops", digest_of(&self.flattened_crops)));
        }
        if !self.spotting.is_empty() {
            digest.push(("spotting", digest_of(&self.spotting)));
        }
        if &self.vars != defaults() {
            digest.push(("vars", digest_of(&self.vars)));
        }
        digest
    }

    /// Digests the effects emitted by the latest [`World::step`].
    pub fn fx_digest(&self) -> u64 {
        let fx = &self.fx;
        digest_of(&(
            (&fx.shots, &fx.ballistics, &fx.impacts, &fx.unit_deaths),
            (
                &fx.credit_popups,
                &fx.alerts,
                &fx.artillery_flares,
                &fx.building_kills,
            ),
            (&fx.bazooka_lasers, &self.fx_map_pings),
        ))
    }
}
