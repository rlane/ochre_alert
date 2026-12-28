//! Forkable full-world simulation checkpoints (`.oastate`) for Ochre Alert.
//!
//! Binary envelope (`12-byte` little-endian header + compressed payload):
//! - `[0..4]`:  magic `b"OAST"`
//! - `[4..6]`:  `u16` format version (`1`)
//! - `[6..8]`:  `u16` compression codec (`0 = raw JSON`, `1 = zstd`, `2 = deflate/miniz_oxide`)
//! - `[8..12]`: `u32` uncompressed JSON byte length
//! - `[12..]`:  payload bytes
//!
//! Native targets encode with real `zstd` (`codec = 1`) and decode all codecs (`0`, `1`, `2`).
//! WASM targets decode `zstd` (`codec = 1`, via pure-Rust `ruzstd`) and `deflate` (`codec = 2`)
//! and encode with `deflate` (`codec = 2`, via `miniz_oxide`), guaranteeing 100% seamless
//! round-trip compatibility between native server/soak tools and the browser WASM runtime.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::fow::FowSystem;
use crate::map_features::MapFeatures;
use crate::pathfind::DugIn;
use crate::sim::{FlattenedCrops, LastSeenCivState, World};
use crate::soa::{BuildingStore, ProjectileStore, ScrapStore, UnitStore};
use crate::terrain::{MapMetadata, TerrainGrid};
use crate::types::{
    ActiveMapPing, MatchStatus, MechanicsCounters, Noise, PendingArtilleryStrike, PlayerState,
    SmokeCloud,
};
use crate::vars::{defaults, GameVars};

pub const CHECKPOINT_MAGIC: &[u8; 4] = b"OAST";
pub const CHECKPOINT_VERSION: u16 = 1;

pub const CODEC_RAW: u16 = 0;
pub const CODEC_ZSTD: u16 = 1;
pub const CODEC_DEFLATE: u16 = 2;

/// Complete serializable snapshot of an active simulation [`World`].
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorldCheckpoint {
    /// Only in matches where cheats changed some.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vars: Option<GameVars>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub cheats_allowed: bool,
    pub tick: u32,
    pub paused: bool,
    pub match_status: MatchStatus,
    pub team_count: u8,
    pub local_player_id: u8,
    pub local_team_id: u8,
    pub selected_building_id: u32,
    pub next_entity_id: u32,
    pub map_metadata: Option<MapMetadata>,
    #[serde(default)]
    pub map_features: MapFeatures,
    pub terrain: TerrainGrid,
    #[serde(default, skip_serializing_if = "FlattenedCrops::is_empty")]
    pub flattened_crops: FlattenedCrops,
    pub fow: FowSystem,
    pub players: Vec<PlayerState>,
    pub units: UnitStore,
    pub buildings: BuildingStore,
    pub scrap: ScrapStore,
    pub projectiles: ProjectileStore,
    pub counters: MechanicsCounters,
    pub camera_bounds: [f32; 4],
    #[serde(default)]
    pub last_seen_civ: Vec<HashMap<u32, LastSeenCivState>>,
    #[serde(default)]
    pub pending_artillery: Vec<PendingArtilleryStrike>,
    #[serde(default)]
    pub smoke_clouds: Vec<SmokeCloud>,
    #[serde(default)]
    pub map_pings: Vec<ActiveMapPing>,
    #[serde(default)]
    pub noises: Vec<Noise>,
    /// Where each team's units are dug in, as far as the flow fields know.
    #[serde(default)]
    pub dug_in: Vec<[DugIn; 2]>,
}

impl World {
    /// Serializes the full authoritative [`World`] into versioned compressed `.oastate` bytes.
    pub fn to_checkpoint_bytes(&self) -> Result<Vec<u8>, String> {
        let cp = WorldCheckpoint {
            vars: (&self.vars != defaults()).then(|| self.vars.clone()),
            cheats_allowed: self.cheats_allowed,
            tick: self.tick,
            paused: self.paused,
            match_status: self.match_status,
            team_count: self.team_count,
            local_player_id: self.local_player_id,
            local_team_id: self.local_team_id,
            selected_building_id: self.selected_building_id,
            next_entity_id: self.next_entity_id_raw(),
            map_metadata: self.map_metadata.clone(),
            map_features: self.map_features.clone(),
            terrain: self.terrain.clone(),
            flattened_crops: self.flattened_crops.clone(),
            fow: self.fow.clone(),
            players: self.players.clone(),
            units: self.units.clone(),
            buildings: self.buildings.clone(),
            scrap: self.scrap.clone(),
            projectiles: self.projectiles.clone(),
            counters: self.counters.clone(),
            camera_bounds: self.camera_bounds,
            last_seen_civ: self.last_seen_civ.clone(),
            pending_artillery: self.pending_artillery.clone(),
            smoke_clouds: self.smoke_clouds.clone(),
            map_pings: self.map_pings.clone(),
            noises: self.noises.clone(),
            dug_in: self.flow_fields.dug_in(),
        };

        let raw = serde_json::to_vec(&cp)
            .map_err(|e| format!("failed to serialize WorldCheckpoint JSON: {e}"))?;
        let uncompressed_len =
            u32::try_from(raw.len()).map_err(|_| "checkpoint exceeds 4 GiB limit".to_string())?;

        #[cfg(not(target_arch = "wasm32"))]
        let (codec, payload) = {
            let compressed =
                zstd::bulk::compress(&raw, 3).map_err(|e| format!("zstd compress failed: {e}"))?;
            (CODEC_ZSTD, compressed)
        };

        #[cfg(target_arch = "wasm32")]
        let (codec, payload) = {
            let compressed = miniz_oxide::deflate::compress_to_vec(&raw, 6);
            (CODEC_DEFLATE, compressed)
        };

        let mut out = Vec::with_capacity(12 + payload.len());
        out.extend_from_slice(CHECKPOINT_MAGIC);
        out.extend_from_slice(&CHECKPOINT_VERSION.to_le_bytes());
        out.extend_from_slice(&codec.to_le_bytes());
        out.extend_from_slice(&uncompressed_len.to_le_bytes());
        out.extend_from_slice(&payload);
        Ok(out)
    }

    /// A hash of everything in the match that matters, to tell whether two simulations of it agree.
    /// It is the same on all platforms.
    pub fn state_hash(&self) -> u64 {
        // FNV-1a on whole words.
        let mut hash = 0xCBF2_9CE4_8422_2325_u64;
        let mut add = |v: u32| hash = (hash ^ u64::from(v)).wrapping_mul(0x0000_0100_0000_01B3);
        add(self.tick);
        add(self.next_entity_id_raw());
        add(match self.match_status {
            MatchStatus::InProgress => 0,
            MatchStatus::Draw => 1,
            MatchStatus::Victory { winning_team } => 2 + u32::from(winning_team),
        });
        for p in &self.players {
            add(p.credits.to_bits());
            add(p.passive_income_per_sec.to_bits());
            add(p.units_lost);
            add(p.buildings_destroyed);
        }
        let u = &self.units;
        add(u.len() as u32);
        for i in 0..u.len() {
            add(u.ids[i]);
            add(u32::from_le_bytes([
                u.kind[i],
                u.team[i],
                u.owner[i],
                u.rocket_count[i],
            ]));
            add(u.pos_x[i].to_bits());
            add(u.pos_y[i].to_bits());
            add(u.pos_z[i].to_bits());
            add(u.hull_heading[i].to_bits());
            add(u.hp[i].to_bits());
        }
        let b = &self.buildings;
        add(b.len() as u32);
        for i in 0..b.len() {
            add(b.ids[i]);
            add(u32::from_le_bytes([b.kind[i], b.team[i], b.owner[i], 0]));
            add(b.pos_x[i].to_bits());
            add(b.pos_z[i].to_bits());
            add(b.hp[i].to_bits());
        }
        hash
    }

    /// Restores a live forkable [`World`] from `.oastate` bytes (supports `zstd`, `deflate`, `raw`).
    pub fn from_checkpoint_bytes(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() < 12 {
            return Err(format!(
                "checkpoint too short ({} bytes, expected >= 12)",
                bytes.len()
            ));
        }
        if &bytes[0..4] != CHECKPOINT_MAGIC {
            return Err("invalid .oastate magic header (expected 'OAST')".to_string());
        }
        let version = u16::from_le_bytes([bytes[4], bytes[5]]);
        if version != CHECKPOINT_VERSION {
            return Err(format!(
                "unsupported checkpoint version {version} (expected {CHECKPOINT_VERSION})"
            ));
        }
        let codec = u16::from_le_bytes([bytes[6], bytes[7]]);
        let uncompressed_len =
            u32::from_le_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]) as usize;
        // Sanity cap at 256 MiB uncompressed JSON
        if uncompressed_len > 256 * 1024 * 1024 {
            return Err(format!(
                "checkpoint uncompressed_len {uncompressed_len} exceeds safety limit"
            ));
        }
        let payload = &bytes[12..];

        let raw: Vec<u8> = match codec {
            CODEC_RAW => payload.to_vec(),
            CODEC_DEFLATE => miniz_oxide::inflate::decompress_to_vec(payload)
                .map_err(|e| format!("deflate decompress failed: {e:?}"))?,
            CODEC_ZSTD => decode_zstd(payload, uncompressed_len)?,
            other => return Err(format!("unknown checkpoint compression codec {other}")),
        };

        let mut cp: WorldCheckpoint = serde_json::from_slice(&raw)
            .map_err(|e| format!("failed to deserialize WorldCheckpoint JSON: {e}"))?;

        cp.units.rebuild_index();
        cp.buildings.rebuild_index();
        cp.scrap.rebuild_index();
        cp.projectiles.fill_missing_columns();

        Ok(World::from_checkpoint_struct(cp))
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn decode_zstd(payload: &[u8], uncompressed_len: usize) -> Result<Vec<u8>, String> {
    zstd::bulk::decompress(payload, uncompressed_len.max(1024))
        .map_err(|e| format!("zstd decompress failed: {e}"))
}

#[cfg(target_arch = "wasm32")]
fn decode_zstd(payload: &[u8], _uncompressed_len: usize) -> Result<Vec<u8>, String> {
    use std::io::Read;
    let mut decoder = ruzstd::decoding::StreamingDecoder::new(payload)
        .map_err(|e| format!("ruzstd init failed: {e}"))?;
    let mut out = Vec::new();
    decoder
        .read_to_end(&mut out)
        .map_err(|e| format!("ruzstd decompress failed: {e}"))?;
    Ok(out)
}
