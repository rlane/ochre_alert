//! Canonical self-contained Bug Report Bundle (`.oabug.json` v1) shared across
//! `rts-proto`, `rts-server`, `rts-wasm`, and browser/CLI tooling.
//!
//! Pure Rust and `wasm32`-clean (zero native dependencies), pairing human/agent-readable
//! JSON metadata and command logs with base64-encoded `.oastate` checkpoints (and optional
//! `.oareplay` streams) so any reported state can be inspected directly, restored immediately,
//! or deterministically replayed from tick 0.

use serde::{Deserialize, Serialize};

use rts_sim::types::MapId;

use crate::command::NetCommand;
use crate::messages::PROTOCOL_VERSION;

/// Canonical format identifier written into every `.oabug.json` bundle.
pub const BUG_REPORT_FORMAT_ID: &str = "ochre-alert-bug-report";

/// Schema version of [`BugReportBundle`].
pub const BUG_REPORT_FORMAT_VERSION: u32 = 1;

/// Initial match/scenario configuration recorded at tick 0 so a replay can be reconstructed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BugReportInitialSetup {
    /// Setup kind: `"skirmish"`, `"scenario"`, `"checkpoint"`, `"multiplayer"`, or `"benchmark"`.
    pub kind: String,
    /// Scenario name when `kind == "scenario"`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scenario_name: Option<String>,
    pub player_count: u8,
    pub team_count: u8,
    /// Resolved `BotProfile` IDs for AI slots (when applicable).
    #[serde(default)]
    pub bot_profiles: Vec<String>,
    /// AI difficulty (`0=Easy` .. `3=Brutal`). Reports saved before this field existed read as Normal.
    #[serde(default = "normal_ai_difficulty")]
    pub ai_difficulty: u8,
    pub map: MapId,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub allow_cheats: bool,
}

fn normal_ai_difficulty() -> u8 {
    1
}

impl Default for BugReportInitialSetup {
    fn default() -> Self {
        Self {
            kind: "skirmish".to_string(),
            scenario_name: None,
            player_count: 2,
            team_count: 2,
            bot_profiles: Vec::new(),
            ai_difficulty: normal_ai_difficulty(),
            map: MapId::default(),
            allow_cheats: false,
        }
    }
}

/// Single executed wire command entry in a bug report's chronological replay log.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BugReportCommand {
    pub tick: u32,
    pub player_id: u8,
    #[serde(default)]
    pub flags: u8,
    pub command: NetCommand,
}

/// Raw `SimBridge` ring-buffer command entry for bit-exact offline WASM replay from tick 0.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct BugReportSimCommand {
    pub tick: u32,
    pub cmd_type: u32,
    pub player_id: u8,
    pub team_id: u8,
    pub flags: u16,
    pub target_entity_id: u32,
    pub param0: u32,
    pub args: [f32; 4],
}

/// A console command that changed the match.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BugReportCheat {
    pub tick: u32,
    pub input: String,
}

/// Atomic entity-ID selection event recorded by `SimBridge` (`select_entity_ids` / `select_building_ids`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BugReportSelectionEvent {
    pub tick: u32,
    pub is_building: bool,
    pub ids: Vec<u32>,
}

/// Canonical `.oabug.json` bundle combining metadata, command replay log, and full state snapshot.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BugReportBundle {
    pub format: String,
    pub version: u32,
    pub protocol_version: u16,
    /// Optional user-written problem description entered in the F9 Bug Report dialog.
    #[serde(default)]
    pub description: String,
    /// Optional short git commit SHA of the build that generated this report.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub git_commit: Option<String>,
    /// Optional RFC 4648 base64-encoded PNG screenshot captured from the live WebGL canvas
    /// right before opening the Bug Report modal.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub screenshot_png_b64: Option<String>,
    /// Active session mode (`"skirmish"`, `"scenario"`, `"checkpoint"`, `"multiplayer"`, `"benchmark"`).
    pub mode: String,
    /// Simulation tick at export time.
    pub tick: u32,
    pub map_seed: u64,
    pub map_width: u16,
    pub map_height: u16,
    pub local_player_id: u8,
    pub local_team_id: u8,
    pub initial_setup: BugReportInitialSetup,
    /// Chronological executed wire commands recorded from tick 0 up to `tick`.
    #[serde(default)]
    pub replay_commands: Vec<BugReportCommand>,
    /// Chronological raw `SimBridge` ring-buffer commands for bit-exact offline WASM replay.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub replay_sim_commands: Vec<BugReportSimCommand>,
    /// Chronological atomic selection events recorded by `SimBridge`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub selection_events: Vec<BugReportSelectionEvent>,
    /// Chronological console commands, each entered before the commands of the same tick.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cheats: Vec<BugReportCheat>,
    /// Optional base64-encoded `.oastate` checkpoint captured at tick 0 (guarantees exact replay
    /// even for custom scenarios or forked checkpoints).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub initial_state_b64: Option<String>,
    /// Base64-encoded `.oastate` `WorldCheckpoint` captured at `tick`.
    pub current_state_b64: String,
    /// Optional base64-encoded Zstd `.oareplay` stream (populated when exported from `rts-server`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub server_replay_b64: Option<String>,
    /// Free-form client/UI diagnostic metadata (camera, viewport, FPS, selection, browser, note).
    #[serde(default)]
    pub client_meta: serde_json::Value,
}

impl BugReportBundle {
    /// Creates a new v1 bundle from raw `.oastate` bytes and replay metadata.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        mode: impl Into<String>,
        tick: u32,
        map_seed: u64,
        map_width: u16,
        map_height: u16,
        local_player_id: u8,
        local_team_id: u8,
        initial_setup: BugReportInitialSetup,
        replay_commands: Vec<BugReportCommand>,
        initial_state_bytes: Option<&[u8]>,
        current_state_bytes: &[u8],
        server_replay_bytes: Option<&[u8]>,
        client_meta: serde_json::Value,
    ) -> Self {
        Self {
            format: BUG_REPORT_FORMAT_ID.to_string(),
            version: BUG_REPORT_FORMAT_VERSION,
            protocol_version: PROTOCOL_VERSION,
            description: String::new(),
            git_commit: None,
            screenshot_png_b64: None,
            mode: mode.into(),
            tick,
            map_seed,
            map_width,
            map_height,
            local_player_id,
            local_team_id,
            initial_setup,
            replay_commands,
            replay_sim_commands: Vec::new(),
            selection_events: Vec::new(),
            cheats: Vec::new(),
            initial_state_b64: initial_state_bytes.map(encode_base64),
            current_state_b64: encode_base64(current_state_bytes),
            server_replay_b64: server_replay_bytes.map(encode_base64),
            client_meta,
        }
    }

    /// Attaches user description, optional base64 PNG screenshot, and optional git commit metadata.
    pub fn with_details(
        mut self,
        description: impl Into<String>,
        screenshot_png_b64: Option<String>,
        git_commit: Option<String>,
    ) -> Self {
        self.description = description.into();
        self.screenshot_png_b64 = screenshot_png_b64.filter(|s| !s.trim().is_empty());
        self.git_commit = git_commit.filter(|s| !s.trim().is_empty());
        self
    }

    /// Serializes this bundle to formatted JSON (`.oabug.json`).
    pub fn to_json_pretty(&self) -> Result<String, String> {
        serde_json::to_string_pretty(self).map_err(|e| format!("bug report serialize error: {e}"))
    }

    /// Parses and validates a `.oabug.json` bundle string.
    pub fn from_json(json: &str) -> Result<Self, String> {
        let bundle: Self =
            serde_json::from_str(json).map_err(|e| format!("bug report parse error: {e}"))?;
        if bundle.format != BUG_REPORT_FORMAT_ID {
            return Err(format!(
                "unexpected bug report format {:?} (expected {:?})",
                bundle.format, BUG_REPORT_FORMAT_ID
            ));
        }
        if bundle.version != BUG_REPORT_FORMAT_VERSION {
            return Err(format!(
                "unsupported bug report version {} (expected {})",
                bundle.version, BUG_REPORT_FORMAT_VERSION
            ));
        }
        Ok(bundle)
    }

    /// Decodes `current_state_b64` back into raw `.oastate` `WorldCheckpoint` bytes.
    pub fn decode_current_state_bytes(&self) -> Result<Vec<u8>, String> {
        decode_base64(&self.current_state_b64)
    }

    /// Decodes `initial_state_b64` (if present) back into raw `.oastate` bytes.
    pub fn decode_initial_state_bytes(&self) -> Result<Option<Vec<u8>>, String> {
        self.initial_state_b64
            .as_deref()
            .map(decode_base64)
            .transpose()
    }

    /// Decodes `server_replay_b64` (if present) back into raw Zstd `.oareplay` bytes.
    pub fn decode_server_replay_bytes(&self) -> Result<Option<Vec<u8>>, String> {
        self.server_replay_b64
            .as_deref()
            .map(decode_base64)
            .transpose()
    }

    /// Decodes `screenshot_png_b64` (if present) back into raw PNG bytes.
    pub fn decode_screenshot_png_bytes(&self) -> Result<Option<Vec<u8>>, String> {
        self.screenshot_png_b64
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(decode_base64)
            .transpose()
    }
}

// ---------------------------------------------------------------------------
// Zero-dependency RFC 4648 Standard Base64 (wasm32-clean)
// ---------------------------------------------------------------------------

const B64_TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// Encodes `input` into standard RFC 4648 base64 (`=` padded).
pub fn encode_base64(input: &[u8]) -> String {
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    let (chunks, rem) = input.as_chunks::<3>();
    for c in chunks {
        let n = ((c[0] as u32) << 16) | ((c[1] as u32) << 8) | (c[2] as u32);
        out.push(B64_TABLE[((n >> 18) & 0x3F) as usize] as char);
        out.push(B64_TABLE[((n >> 12) & 0x3F) as usize] as char);
        out.push(B64_TABLE[((n >> 6) & 0x3F) as usize] as char);
        out.push(B64_TABLE[(n & 0x3F) as usize] as char);
    }
    match rem.len() {
        1 => {
            let n = (rem[0] as u32) << 16;
            out.push(B64_TABLE[((n >> 18) & 0x3F) as usize] as char);
            out.push(B64_TABLE[((n >> 12) & 0x3F) as usize] as char);
            out.push('=');
            out.push('=');
        }
        2 => {
            let n = ((rem[0] as u32) << 16) | ((rem[1] as u32) << 8);
            out.push(B64_TABLE[((n >> 18) & 0x3F) as usize] as char);
            out.push(B64_TABLE[((n >> 12) & 0x3F) as usize] as char);
            out.push(B64_TABLE[((n >> 6) & 0x3F) as usize] as char);
            out.push('=');
        }
        _ => {}
    }
    out
}

/// Decodes standard RFC 4648 base64 (ignoring ASCII whitespace).
pub fn decode_base64(input: &str) -> Result<Vec<u8>, String> {
    let mut out = Vec::with_capacity((input.len() / 4) * 3);
    let mut buf = [0u8; 4];
    let mut len = 0usize;
    let mut saw_pad = false;

    for b in input.bytes() {
        if b.is_ascii_whitespace() {
            continue;
        }
        if saw_pad && b != b'=' {
            return Err("invalid base64: non-padding character after '='".to_string());
        }
        if b == b'=' {
            saw_pad = true;
            buf[len] = 64; // padding sentinel
            len += 1;
        } else {
            let val = match b {
                b'A'..=b'Z' => b - b'A',
                b'a'..=b'z' => b - b'a' + 26,
                b'0'..=b'9' => b - b'0' + 52,
                b'+' => 62,
                b'/' => 63,
                other => return Err(format!("invalid base64 byte 0x{other:02x}")),
            };
            buf[len] = val;
            len += 1;
        }

        if len == 4 {
            if buf[0] == 64 || buf[1] == 64 {
                return Err("invalid base64 padding position".to_string());
            }
            let b0 = (buf[0] << 2) | (buf[1] >> 4);
            out.push(b0);
            if buf[2] != 64 {
                let b1 = (buf[1] << 4) | (buf[2] >> 2);
                out.push(b1);
                if buf[3] != 64 {
                    let b2 = (buf[2] << 6) | buf[3];
                    out.push(b2);
                }
            } else if buf[3] != 64 {
                return Err("invalid base64: single '=' in third position".to_string());
            }
            len = 0;
        }
    }

    if len != 0 {
        return Err("invalid base64 length (not a multiple of 4)".to_string());
    }
    Ok(out)
}
