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
use crate::spotting::SpottingSystem;
use crate::terrain::{MapMetadata, TerrainGrid};
use crate::types::{
    ActiveMapPing, MapPingFxEvent, MatchStatus, MechanicsCounters, Noise, PendingArtilleryStrike,
    PlayerState, SmokeCloud, MAX_PLAYERS, MAX_TEAMS,
};
use crate::vars::{defaults, GameVars};

pub const CHECKPOINT_MAGIC: &[u8; 4] = b"OAST";
pub const CHECKPOINT_VERSION: u16 = 1;

pub const CODEC_RAW: u16 = 0;
pub const CODEC_ZSTD: u16 = 1;
pub const CODEC_DEFLATE: u16 = 2;

const MAX_ENVELOPE_UNCOMPRESSED_BYTES: usize = 256 * 1024 * 1024;
const MAX_CHECKPOINT_TERRAIN_CELLS: usize = 1024 * 1024;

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
    #[serde(default, skip_serializing_if = "SpottingSystem::is_empty")]
    pub spotting: SpottingSystem,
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
    /// Per-player tactical under-attack alert & map-ping throttle timestamps.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub last_bldg_alert_tick: Vec<u32>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub last_unit_alert_tick: Vec<u32>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub last_map_ping_tick: Vec<Option<u32>>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pending_map_ping_fx: Vec<MapPingFxEvent>,
}

/// Wraps serialized JSON bytes in the binary envelope using fast compression
/// (`zstd` level 1 on native, `deflate` level 1 on `wasm32`).
pub fn compress_envelope_fast(
    magic: &[u8; 4],
    version: u16,
    raw: &[u8],
) -> Result<Vec<u8>, String> {
    compress_envelope_with_level(magic, version, raw, true)
}

/// Decompresses a binary envelope produced by `compress_envelope_*` (supports `raw`, `deflate`, `zstd`).
pub fn decompress_envelope(
    bytes: &[u8],
    expected_magic: &[u8; 4],
    expected_version: u16,
) -> Result<Vec<u8>, String> {
    if bytes.len() < 12 {
        return Err(format!(
            "envelope too short ({} bytes, expected >= 12)",
            bytes.len()
        ));
    }
    if &bytes[0..4] != expected_magic {
        return Err(format!(
            "invalid magic header (expected '{}')",
            String::from_utf8_lossy(expected_magic)
        ));
    }
    let version = u16::from_le_bytes([bytes[4], bytes[5]]);
    if version != expected_version {
        return Err(format!(
            "unsupported envelope version {version} (expected {expected_version})"
        ));
    }
    let codec = u16::from_le_bytes([bytes[6], bytes[7]]);
    let uncompressed_len = u32::from_le_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]) as usize;
    // Sanity cap at 256 MiB uncompressed JSON
    if uncompressed_len > MAX_ENVELOPE_UNCOMPRESSED_BYTES {
        return Err(format!(
            "envelope uncompressed_len {uncompressed_len} exceeds safety limit"
        ));
    }
    let payload = &bytes[12..];

    match codec {
        CODEC_RAW => {
            if payload.len() > MAX_ENVELOPE_UNCOMPRESSED_BYTES {
                return Err(format!(
                    "raw envelope payload {} exceeds safety limit",
                    payload.len()
                ));
            }
            Ok(payload.to_vec())
        }
        CODEC_DEFLATE => miniz_oxide::inflate::decompress_to_vec_with_limit(
            payload,
            MAX_ENVELOPE_UNCOMPRESSED_BYTES,
        )
        .map_err(|e| format!("deflate decompress failed: {e:?}")),
        CODEC_ZSTD => decode_zstd(payload, uncompressed_len),
        other => Err(format!("unknown envelope compression codec {other}")),
    }
}

fn compress_envelope_with_level(
    magic: &[u8; 4],
    version: u16,
    raw: &[u8],
    fast: bool,
) -> Result<Vec<u8>, String> {
    let uncompressed_len =
        u32::try_from(raw.len()).map_err(|_| "envelope exceeds 4 GiB limit".to_string())?;

    #[cfg(not(target_arch = "wasm32"))]
    let (codec, payload) = {
        let level = if fast { 1 } else { 3 };
        let compressed =
            zstd::bulk::compress(raw, level).map_err(|e| format!("zstd compress failed: {e}"))?;
        (CODEC_ZSTD, compressed)
    };

    #[cfg(target_arch = "wasm32")]
    let (codec, payload) = {
        let level = if fast { 1 } else { 6 };
        let compressed = miniz_oxide::deflate::compress_to_vec(raw, level);
        (CODEC_DEFLATE, compressed)
    };

    let mut out = Vec::with_capacity(12 + payload.len());
    out.extend_from_slice(magic);
    out.extend_from_slice(&version.to_le_bytes());
    out.extend_from_slice(&codec.to_le_bytes());
    out.extend_from_slice(&uncompressed_len.to_le_bytes());
    out.extend_from_slice(&payload);
    Ok(out)
}

impl WorldCheckpoint {
    /// Fills backward-compatible default columns and validates dimensions and SoA lengths.
    pub fn validate(&mut self) -> Result<(), String> {
        let w = self.terrain.width as usize;
        let h = self.terrain.height as usize;
        if w == 0 || h == 0 {
            return Err("checkpoint terrain dimensions must be > 0".to_string());
        }
        let cells_n = w
            .checked_mul(h)
            .ok_or_else(|| "checkpoint terrain dimensions overflow".to_string())?;
        if cells_n > MAX_CHECKPOINT_TERRAIN_CELLS {
            return Err(format!(
                "checkpoint terrain cell count {cells_n} exceeds limit {MAX_CHECKPOINT_TERRAIN_CELLS}"
            ));
        }
        if self.terrain.heights.len() != cells_n {
            return Err(format!(
                "checkpoint terrain.heights length {} != expected {cells_n}",
                self.terrain.heights.len()
            ));
        }
        if self.terrain.cells.len() != cells_n {
            return Err(format!(
                "checkpoint terrain.cells length {} != expected {cells_n}",
                self.terrain.cells.len()
            ));
        }
        if self.team_count as usize > MAX_TEAMS {
            return Err(format!(
                "checkpoint team_count {} exceeds MAX_TEAMS {MAX_TEAMS}",
                self.team_count
            ));
        }
        if self.players.len() > MAX_PLAYERS {
            return Err(format!(
                "checkpoint players length {} exceeds MAX_PLAYERS {MAX_PLAYERS}",
                self.players.len()
            ));
        }
        self.units.fill_missing_columns();
        self.units.validate_columns("units")?;
        self.buildings.fill_missing_columns();
        self.buildings.validate_columns("buildings")?;
        self.scrap.fill_missing_columns();
        self.scrap.validate_columns("scrap")?;
        self.projectiles.fill_missing_columns();
        self.projectiles.validate_columns("projectiles")?;
        Ok(())
    }
}

impl World {
    /// Captures the full authoritative [`World`] into a serializable [`WorldCheckpoint`].
    pub fn to_checkpoint_struct(&self) -> WorldCheckpoint {
        let (last_bldg_alert_tick, last_unit_alert_tick, last_map_ping_tick) =
            self.alert_throttle_snapshot();
        WorldCheckpoint {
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
            spotting: self.spotting.clone(),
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
            last_bldg_alert_tick,
            last_unit_alert_tick,
            last_map_ping_tick,
            pending_map_ping_fx: self.pending_map_ping_fx.clone(),
        }
    }

    /// Serializes the full authoritative [`World`] into versioned compressed `.oastate` bytes.
    pub fn to_checkpoint_bytes(&self) -> Result<Vec<u8>, String> {
        let cp = self.to_checkpoint_struct();
        let raw = serde_json::to_vec(&cp)
            .map_err(|e| format!("failed to serialize WorldCheckpoint JSON: {e}"))?;
        compress_envelope_with_level(CHECKPOINT_MAGIC, CHECKPOINT_VERSION, &raw, false)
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
        let raw = decompress_envelope(bytes, CHECKPOINT_MAGIC, CHECKPOINT_VERSION)?;
        let cp: WorldCheckpoint = serde_json::from_slice(&raw)
            .map_err(|e| format!("failed to deserialize WorldCheckpoint JSON: {e}"))?;
        World::try_from_checkpoint_struct(cp)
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
    let decoder = ruzstd::decoding::StreamingDecoder::new(payload)
        .map_err(|e| format!("ruzstd init failed: {e}"))?;
    let mut limited = decoder.take((MAX_ENVELOPE_UNCOMPRESSED_BYTES as u64) + 1);
    let mut out = Vec::new();
    limited
        .read_to_end(&mut out)
        .map_err(|e| format!("ruzstd decompress failed: {e}"))?;
    if out.len() > MAX_ENVELOPE_UNCOMPRESSED_BYTES {
        return Err(format!(
            "zstd decompressed payload exceeds safety limit ({MAX_ENVELOPE_UNCOMPRESSED_BYTES} bytes)"
        ));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wrap(
        magic: &[u8; 4],
        version: u16,
        codec: u16,
        uncompressed_len: usize,
        payload: &[u8],
    ) -> Vec<u8> {
        let mut out = Vec::with_capacity(12 + payload.len());
        out.extend_from_slice(magic);
        out.extend_from_slice(&version.to_le_bytes());
        out.extend_from_slice(&codec.to_le_bytes());
        out.extend_from_slice(&(uncompressed_len as u32).to_le_bytes());
        out.extend_from_slice(payload);
        out
    }

    #[test]
    fn cross_codec_raw_deflate_zstd_roundtrip() {
        let raw = br#"{"hello":"ochre-alert","n":42}"#;
        let magic = b"OASV";
        let version = 1u16;

        let env_raw = wrap(magic, version, CODEC_RAW, raw.len(), raw);
        let deflated = miniz_oxide::deflate::compress_to_vec(raw, 1);
        let env_deflate = wrap(magic, version, CODEC_DEFLATE, raw.len(), &deflated);
        let env_fast = compress_envelope_fast(magic, version, raw).expect("compress fast");

        assert_eq!(decompress_envelope(&env_raw, magic, version).unwrap(), raw);
        assert_eq!(
            decompress_envelope(&env_deflate, magic, version).unwrap(),
            raw
        );
        assert_eq!(decompress_envelope(&env_fast, magic, version).unwrap(), raw);
        assert!(decompress_envelope(&env_raw, b"OAST", version).is_err());
        assert!(decompress_envelope(&env_raw, magic, version + 1).is_err());
        let oversized = wrap(magic, version, CODEC_RAW, 300 * 1024 * 1024, raw);
        assert!(decompress_envelope(&oversized, magic, version).is_err());
        let bad_codec = wrap(magic, version, 99, raw.len(), raw);
        assert!(decompress_envelope(&bad_codec, magic, version).is_err());
    }
}
