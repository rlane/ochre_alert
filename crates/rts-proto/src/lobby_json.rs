//! Multi-match Host/Join multiplayer lobby JSON message schemas carried inside
//! binary frames `0x0B ClientLobbyJson` and `0x8A ServerLobbyJson` (`docs/NET_PROTOCOL.md`).

use rts_sim::types::MapId;
use rts_sim::MapTier;
use serde::{Deserialize, Serialize};

/// Maximum UTF-8 byte length of a single `LobbyJson` payload.
pub const MAX_LOBBY_JSON_BYTES: usize = 65_536;

/// Default map type label for newly created lobbies.
pub const DEFAULT_MAP_TYPE: &str = "Alpine Village";

/// Map type labels exposed in Host/Join lobbies, with the layout each one selects.
pub const SUPPORTED_MAP_TYPES: &[(&str, MapId)] = &[
    ("Alpine Village", MapId::AlpineVillage),
    ("Urban Desert", MapId::UrbanDesert),
    ("Farmland", MapId::Farmland),
    ("Timberline", MapId::Timberline),
    ("High-Rim Basin", MapId::HighRimBasin),
    ("Industrial Canals", MapId::IndustrialCanals),
    ("Red-Rock Mesa", MapId::RedRockMesa),
    ("Great Lake", MapId::GreatLake),
    ("Pacific Atoll", MapId::PacificAtoll),
];

/// Default canonical map size tier (`256×256`).
pub const DEFAULT_MAP_SIZE: &str = "medium";

/// Default map width/height in tiles (`256`).
pub const DEFAULT_MAP_DIM: u16 = 256;

/// Supported canonical map size tiers exposed in Host/Join lobbies.
pub const SUPPORTED_MAP_SIZES: &[&str] = &["small", "medium", "large", "huge"];

fn default_map_size_string() -> String {
    DEFAULT_MAP_SIZE.to_string()
}

/// Default AI difficulty tier (`1 = Normal`, `100%` base passive income).
pub const DEFAULT_AI_DIFFICULTY: u8 = 1;

const fn default_map_dim() -> u16 {
    DEFAULT_MAP_DIM
}

const fn default_ai_difficulty() -> u8 {
    DEFAULT_AI_DIFFICULTY
}

/// Returns the auto-default canonical `map_size` tier for a given `max_players` count:
/// - `<= 2` -> `"small"` (`192×192`)
/// - `3..=8` -> `"medium"` (`256×256`)
/// - `9..=16` -> `"large"` (`320×320`)
/// - `17..=32` -> `"huge"` (`384×384`)
pub const fn default_map_size_for_players(max_players: u8) -> &'static str {
    if max_players <= 2 {
        "small"
    } else if max_players <= 8 {
        "medium"
    } else if max_players <= 16 {
        "large"
    } else {
        "huge"
    }
}

/// Maps a canonical `map_size` string (`"small" | "medium" | "large" | "huge"`) to `(width, height)`.
pub fn map_size_dimensions(map_size: &str) -> (u16, u16) {
    match map_size.trim().to_ascii_lowercase().as_str() {
        "small" => (192, 192),
        "large" => (320, 320),
        "huge" => (384, 384),
        _ => (256, 256),
    }
}

/// Maps `(width, height)` back to the closest canonical `map_size` tier.
pub const fn map_size_from_dims(width: u16, height: u16) -> &'static str {
    match MapTier::from_dims(width as u32, height as u32) {
        MapTier::Small => "small",
        MapTier::Medium => "medium",
        MapTier::Large => "large",
        MapTier::Huge => "huge",
    }
}

/// Normalizes an incoming `map_size` string to one of `SUPPORTED_MAP_SIZES`,
/// falling back to `fallback` (normalized) if omitted or unrecognized.
pub fn normalize_map_size(raw: Option<&str>, fallback: &str) -> String {
    if let Some(val) = raw {
        let trimmed = val.trim();
        for &supported in SUPPORTED_MAP_SIZES {
            if trimmed.eq_ignore_ascii_case(supported) {
                return supported.to_string();
            }
        }
    }
    let fb = fallback.trim();
    for &supported in SUPPORTED_MAP_SIZES {
        if fb.eq_ignore_ascii_case(supported) {
            return supported.to_string();
        }
    }
    DEFAULT_MAP_SIZE.to_string()
}

/// Computes a slot's balanced contiguous `team_id` given `(slot_index, max_players, team_count)`.
///
/// Examples:
/// - `max_players = 8, team_count = 2` -> slots `0..=3` = Team 0, `4..=7` = Team 1.
/// - `max_players = 8, team_count = 4` -> `0..=1` = T0, `2..=3` = T1, `4..=5` = T2, `6..=7` = T3.
/// - `max_players = 6, team_count = 4` -> `0..=1` = T0, `2..=3` = T1, `4` = T2, `5` = T3.
pub fn compute_slot_team_id(slot_index: u8, max_players: u8, team_count: u8) -> u8 {
    let n = max_players.max(2) as usize;
    let t = (team_count as usize).clamp(2, n);
    let idx = (slot_index as usize).min(n - 1);
    let base = n / t;
    let rem = n % t;
    let big_total = rem * (base + 1);
    if idx < big_total {
        (idx / (base + 1)) as u8
    } else {
        (rem + (idx - big_total) / base.max(1)) as u8
    }
}

/// Returns true for experimental maps that are only enabled when running on a dev server
/// (`--web-dir` with `--env-label dev`).
pub const fn is_dev_only_map(map: MapId) -> bool {
    !matches!(
        map,
        MapId::AlpineVillage | MapId::UrbanDesert | MapId::Farmland
    )
}

/// Normalizes an incoming map type label to a supported map type string, restricting dev-only
/// maps to `DEFAULT_MAP_TYPE` when `allow_dev_maps` is false.
pub fn normalize_map_type_for_env(raw: Option<&str>, allow_dev_maps: bool) -> String {
    let trimmed = raw.unwrap_or("").trim();
    for &(supported, map) in SUPPORTED_MAP_TYPES {
        if trimmed.eq_ignore_ascii_case(supported) {
            if allow_dev_maps || !is_dev_only_map(map) {
                return supported.to_string();
            }
            break;
        }
    }
    DEFAULT_MAP_TYPE.to_string()
}

/// Normalizes an incoming map type label to a supported map type string (all maps allowed).
pub fn normalize_map_type(raw: Option<&str>) -> String {
    normalize_map_type_for_env(raw, true)
}

/// Maps a lobby map type label to the simulation's map layout.
pub fn map_type_to_map_id(map_type: &str) -> MapId {
    SUPPORTED_MAP_TYPES
        .iter()
        .find(|(label, _)| map_type.eq_ignore_ascii_case(label))
        .map_or(MapId::default(), |&(_, map)| map)
}

/// Target occupant specified in host's `assign_slot` request.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SlotAssignTarget {
    Human { client_id: u64 },
    Bot { profile: String },
    Unoccupied,
}

/// Live occupant of a lobby slot in `lobby_detail`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SlotOccupant {
    Human { client_id: u64, name: String },
    Bot { profile: String },
    Unoccupied,
}

/// Connected human participant entry (`spectators` and `connected_humans`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LobbyHumanInfo {
    pub client_id: u64,
    pub name: String,
}

/// Single player slot inside `lobby_detail`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LobbySlotView {
    pub slot_index: u8,
    pub team_id: u8,
    pub occupant: SlotOccupant,
}

/// Directory summary entry inside `lobby_list`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LobbySummary {
    pub match_id: u32,
    pub match_name: String,
    pub host_name: String,
    pub human_count: u8,
    #[serde(default)]
    pub disconnected_humans: u8,
    pub max_players: u8,
    pub team_count: u8,
    pub map_type: String,
    #[serde(default = "default_map_size_string")]
    pub map_size: String,
    #[serde(default = "default_map_dim")]
    pub map_width: u16,
    #[serde(default = "default_map_dim")]
    pub map_height: u16,
    pub in_progress: bool,
}

/// Client -> Server lobby control message (`0x0B ClientLobbyJson`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ClientLobbyMsg {
    ListLobbies,
    CreateMatch {
        match_name: String,
        max_players: u8,
        commander_name: String,
        #[serde(default)]
        map_seed: Option<u64>,
        #[serde(default)]
        team_count: Option<u8>,
        #[serde(default)]
        map_type: Option<String>,
        #[serde(default)]
        map_size: Option<String>,
        #[serde(default)]
        ai_difficulty: Option<u8>,
    },
    JoinLobby {
        match_id: u32,
        commander_name: String,
    },
    LeaveLobby,
    UpdateLobbySettings {
        #[serde(default)]
        map_seed: Option<u64>,
        #[serde(default)]
        team_count: Option<u8>,
        #[serde(default)]
        map_type: Option<String>,
        #[serde(default)]
        map_size: Option<String>,
        #[serde(default)]
        match_name: Option<String>,
        #[serde(default)]
        ai_difficulty: Option<u8>,
    },
    AssignSlot {
        slot_index: u8,
        occupant: SlotAssignTarget,
    },
    TakeSlot {
        slot_index: u8,
    },
    Spectate,
    StartMatch,
    RejoinMatch {
        match_id: u32,
        reconnect_token: String,
        #[serde(default)]
        commander_name: Option<String>,
    },
}

/// Server -> Client lobby control message (`0x8A ServerLobbyJson`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ServerLobbyMsg {
    /// The first message on every connection.
    ServerInfo {
        /// Commit the server was built from, ending in `-dirty` if there were uncommitted changes.
        git_commit: String,
        /// Lets clients of other commits play.
        allow_any_version: bool,
    },
    LobbyList {
        max_matches: u32,
        active_matches: u32,
        lobbies: Vec<LobbySummary>,
    },
    LobbyDetail {
        match_id: u32,
        match_name: String,
        host_client_id: u64,
        your_client_id: u64,
        map_seed: u64,
        team_count: u8,
        map_type: String,
        #[serde(default = "default_map_size_string")]
        map_size: String,
        #[serde(default = "default_map_dim")]
        map_width: u16,
        #[serde(default = "default_map_dim")]
        map_height: u16,
        max_players: u8,
        #[serde(default = "default_ai_difficulty")]
        ai_difficulty: u8,
        slots: Vec<LobbySlotView>,
        spectators: Vec<LobbyHumanInfo>,
        connected_humans: Vec<LobbyHumanInfo>,
    },
    LobbyLeft {
        match_id: u32,
        reason: String,
    },
    MatchSession {
        match_id: u32,
        match_name: String,
        player_id: u8,
        team_id: u8,
        #[serde(default)]
        is_spectator: bool,
        map_seed: u64,
        #[serde(default)]
        map_type: String,
        #[serde(default = "default_map_size_string")]
        map_size: String,
        #[serde(default = "default_map_dim")]
        map_width: u16,
        #[serde(default = "default_map_dim")]
        map_height: u16,
        reconnect_token: String,
    },
    LobbyError {
        code: String,
        message: String,
    },
    /// Answers `0x0C SkirmishReplay`, seconds or minutes later.
    SkirmishReplayResult {
        accepted: bool,
        /// Why not, or empty.
        reason: String,
    },
}

impl ClientLobbyMsg {
    pub fn to_json(&self) -> String {
        serde_json::to_string(self).expect("ClientLobbyMsg serialization is infallible")
    }

    pub fn from_json(json: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(json)
    }
}

impl ServerLobbyMsg {
    pub fn to_json(&self) -> String {
        serde_json::to_string(self).expect("ServerLobbyMsg serialization is infallible")
    }

    pub fn from_json(json: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(json)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dev_only_map_gating() {
        for &(label, map) in SUPPORTED_MAP_TYPES {
            let expected_dev_only = !matches!(
                map,
                MapId::AlpineVillage | MapId::UrbanDesert | MapId::Farmland
            );
            assert_eq!(is_dev_only_map(map), expected_dev_only, "{label}");
            assert_eq!(normalize_map_type_for_env(Some(label), true), label);
            assert_eq!(normalize_map_type(Some(label)), label);
            let non_dev = normalize_map_type_for_env(Some(label), false);
            if expected_dev_only {
                assert_eq!(non_dev, DEFAULT_MAP_TYPE, "{label} should be gated");
            } else {
                assert_eq!(non_dev, label, "{label} should always be allowed");
            }
        }
        assert_eq!(
            normalize_map_type_for_env(Some("timberline"), false),
            DEFAULT_MAP_TYPE
        );
        assert_eq!(
            normalize_map_type_for_env(Some("timberline"), true),
            "Timberline"
        );
    }
}
