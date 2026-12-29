//! The client's side of replication: applies snapshots to rebuild what the server sent.

use std::collections::{BTreeMap, BTreeSet};

use crate::codec::ProtoError;
use crate::fow::{apply_fow_patch, decode_fow_rle};
use crate::messages::{
    ArtilleryFlareFxEvent, BazookaLaserFxEvent, BuildingQueueState, CreditPopupFxEvent,
    DeltaSnapshot, FireBallisticEvent, FullBaselineSnapshot, ImpactEvent, NoiseFxEvent,
    PlayerEconomyState, QuantizedBuilding, QuantizedScrap, QuantizedSmokeCloud, QuantizedUnit,
    ShotFxEvent, TacticalAlertFxEvent, TileRun,
};

/// Client-side replicated state reconstructed from `FullBaselineSnapshot` + `DeltaSnapshot`s.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ClientViewState {
    pub tick: u32,
    pub map_width: u16,
    pub map_height: u16,
    pub viewer_team: u8,
    pub fow_grid: Vec<u8>,
    pub units: BTreeMap<u32, QuantizedUnit>,
    pub buildings: BTreeMap<u32, QuantizedBuilding>,
    pub scrap: BTreeMap<u32, QuantizedScrap>,
    pub players: BTreeMap<u8, PlayerEconomyState>,
    pub production_queues: BTreeMap<u32, BuildingQueueState>,
    /// Tiles of flattened crops that the viewer knows of.
    pub flattened_crops: BTreeSet<u32>,
    pub last_shot_fx: Vec<ShotFxEvent>,
    pub last_ballistics: Vec<FireBallisticEvent>,
    pub last_impacts: Vec<ImpactEvent>,
    pub last_credit_popups: Vec<CreditPopupFxEvent>,
    pub last_tactical_alerts: Vec<TacticalAlertFxEvent>,
    pub last_artillery_flares: Vec<ArtilleryFlareFxEvent>,
    pub artillery_cooldown_sec: Option<f32>,
    pub smoke_cooldown_sec: Option<f32>,
    pub smoke_clouds: Vec<QuantizedSmokeCloud>,
    pub last_noises: Vec<NoiseFxEvent>,
    pub last_bazooka_lasers: Vec<BazookaLaserFxEvent>,
}

impl ClientViewState {
    pub fn apply_baseline(&mut self, snap: &FullBaselineSnapshot) -> Result<(), ProtoError> {
        let expected_cells = (snap.map_width as usize) * (snap.map_height as usize);
        let fow_grid = decode_fow_rle(&snap.fow_rle, expected_cells)?;

        self.tick = snap.tick;
        self.map_width = snap.map_width;
        self.map_height = snap.map_height;
        self.viewer_team = snap.viewer_team;
        self.fow_grid = fow_grid;

        self.units.clear();
        for &u in &snap.units {
            self.units.insert(u.entity_id, u);
        }

        self.buildings.clear();
        for &b in &snap.buildings {
            self.buildings.insert(b.entity_id, b);
        }

        self.scrap.clear();
        for &s in &snap.scrap {
            self.scrap.insert(s.entity_id, s);
        }

        self.players.clear();
        for &p in &snap.players {
            self.players.insert(p.player_id, p);
        }

        self.production_queues.clear();
        for q in &snap.production_queues {
            if !q.queue.is_empty() {
                self.production_queues.insert(q.building_id, q.clone());
            }
        }

        self.flattened_crops.clear();
        self.add_flattened_crops(&snap.flattened_crops);

        self.last_shot_fx.clear();
        self.last_ballistics.clear();
        self.last_impacts.clear();
        self.last_credit_popups.clear();
        self.last_tactical_alerts.clear();
        self.last_artillery_flares.clear();
        self.artillery_cooldown_sec = None;
        self.smoke_cooldown_sec = None;
        self.smoke_clouds.clear();
        self.last_noises.clear();
        Ok(())
    }

    fn add_flattened_crops(&mut self, runs: &[TileRun]) {
        let tiles = runs.iter().flat_map(|run| run.tiles());
        self.flattened_crops.extend(tiles);
    }

    pub fn apply_delta(&mut self, delta: &DeltaSnapshot) -> Result<(), ProtoError> {
        if delta.base_tick != self.tick {
            return Err(ProtoError::BaseTickMismatch {
                expected: self.tick,
                got: delta.base_tick,
            });
        }

        apply_fow_patch(&mut self.fow_grid, &delta.fow_patch)?;

        for &u in &delta.units_created {
            self.units.insert(u.entity_id, u);
        }
        for d in &delta.units_updated {
            if let Some(u) = self.units.get_mut(&d.entity_id) {
                u.apply_delta(d);
            }
        }
        for &id in &delta.units_destroyed {
            self.units.remove(&id);
        }

        for &b in &delta.buildings_created {
            self.buildings.insert(b.entity_id, b);
        }
        for d in &delta.buildings_updated {
            if let Some(b) = self.buildings.get_mut(&d.entity_id) {
                b.apply_delta(d);
            }
        }
        for &id in &delta.buildings_destroyed {
            self.buildings.remove(&id);
        }

        for &s in &delta.scrap_created {
            self.scrap.insert(s.entity_id, s);
        }
        for d in &delta.scrap_updated {
            if let Some(s) = self.scrap.get_mut(&d.entity_id) {
                s.apply_delta(d);
            }
        }
        for &id in &delta.scrap_destroyed {
            self.scrap.remove(&id);
        }

        for &p in &delta.players {
            self.players.insert(p.player_id, p);
        }
        for q in &delta.production_queues {
            if q.queue.is_empty() {
                self.production_queues.remove(&q.building_id);
            } else {
                self.production_queues.insert(q.building_id, q.clone());
            }
        }

        self.add_flattened_crops(&delta.flattened_crops);

        self.last_shot_fx = delta.shot_fx.clone();
        self.last_ballistics = delta.ballistics.clone();
        self.last_impacts = delta.impacts.clone();
        self.last_credit_popups = delta.credit_popups.clone();
        self.last_tactical_alerts = delta.tactical_alerts.clone();
        self.last_artillery_flares = delta.artillery_flares.clone();
        if let Some(cd) = delta.artillery_cooldown_sec {
            self.artillery_cooldown_sec = Some(cd);
        }
        if let Some(cd) = delta.smoke_cooldown_sec {
            self.smoke_cooldown_sec = Some(cd);
        }
        if let Some(ref clouds) = delta.smoke_clouds {
            self.smoke_clouds = clouds.clone();
        }
        self.last_noises = delta.noises.clone();
        self.last_bazooka_lasers = delta.bazooka_lasers.clone();
        self.tick = delta.tick;
        Ok(())
    }
}
