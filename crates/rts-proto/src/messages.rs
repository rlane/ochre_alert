//! Binary wire message types (`ClientMessage` and `ServerMessage`) matching `docs/NET_PROTOCOL.md`.

use serde::{Deserialize, Serialize};

use rts_sim::types::MapId;

use crate::codec::{ProtoError, WireReader, WireWriter};
use crate::command::NetCommand;
use crate::fow::FowPatchRun;

/// Wire protocol version negotiated on handshake.
pub const PROTOCOL_VERSION: u16 = 6;

/// Authoritative server simulation tick rate shared with `rts-sim`.
pub const DEFAULT_TICK_HZ: u16 = rts_sim::SIM_TICK_HZ as u16;

/// Maximum supported player slots per lobby.
pub const MAX_PLAYERS: u8 = 32;

/// Largest recording in a `SkirmishReplay` message. A busy player makes about 10 KB per minute.
pub const MAX_SKIRMISH_RECORDING_BYTES: usize = 4 << 20;

/// Sentinel team ID for omniscient spectators.
pub const OMNISCIENT_TEAM: u8 = 255;

/// Sentinel player ID for spectators / neutral entities.
pub const NO_PLAYER: u8 = 255;

// ---------------------------------------------------------------------------
// Dirty Bitmasks for Entity Deltas
// ---------------------------------------------------------------------------

pub const UNIT_DIRTY_POS_XZ: u8 = 0x01;
pub const UNIT_DIRTY_POS_Y: u8 = 0x02;
pub const UNIT_DIRTY_VEL_XZ: u8 = 0x04;
pub const UNIT_DIRTY_HULL: u8 = 0x08;
pub const UNIT_DIRTY_TURRET: u8 = 0x10;
pub const UNIT_DIRTY_HP: u8 = 0x20;
pub const UNIT_DIRTY_FLAGS: u8 = 0x40;
pub const UNIT_DIRTY_ROCKETS: u8 = 0x80;

pub const BLDG_DIRTY_HP: u8 = 0x01;
pub const BLDG_DIRTY_PROGRESS: u8 = 0x02;
pub const BLDG_DIRTY_GARRISON: u8 = 0x04;
pub const BLDG_DIRTY_FLAGS: u8 = 0x08;
pub const BLDG_DIRTY_OWNER_TEAM: u8 = 0x10;

pub const SCRAP_DIRTY_VALUE: u8 = 0x01;
pub const SCRAP_DIRTY_FLAGS: u8 = 0x02;

// Wire opcodes
// 0x01, 0x02 and 0x81 belonged to the binary lobby that `LobbyJson` replaced.
pub const OP_C_PLAYER_COMMAND: u8 = 0x03;
pub const OP_C_TEAM_PING: u8 = 0x04;
pub const OP_C_TEAM_DRAW_STROKE: u8 = 0x05;
pub const OP_C_CAMERA_INTEREST: u8 = 0x06;
pub const OP_C_SNAPSHOT_ACK: u8 = 0x07;
pub const OP_C_PING: u8 = 0x08;
pub const OP_C_PONG: u8 = 0x09;
pub const OP_C_SET_SPECTATOR_VIEW: u8 = 0x0A;
pub const OP_C_LOBBY_JSON: u8 = 0x0B;
pub const OP_C_SKIRMISH_REPLAY: u8 = 0x0C;

pub const OP_S_MATCH_START: u8 = 0x82;
pub const OP_S_FULL_BASELINE: u8 = 0x83;
pub const OP_S_DELTA_SNAPSHOT: u8 = 0x84;
pub const OP_S_TEAM_PING: u8 = 0x85;
pub const OP_S_TEAM_DRAW: u8 = 0x86;
pub const OP_S_MATCH_ENDED: u8 = 0x87;
pub const OP_S_PONG: u8 = 0x88;
pub const OP_S_PING: u8 = 0x89;
pub const OP_S_LOBBY_JSON: u8 = 0x8A;
pub const OP_S_BOT_THOUGHT: u8 = 0x8B;
pub const OP_S_ERROR: u8 = 0x8F;

// ---------------------------------------------------------------------------
// Shared Domain Enums & Structs
// ---------------------------------------------------------------------------

#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PingKind {
    Attack = 0,
    Defend = 1,
    ScrapHere = 2,
    NeedRepair = 3,
    Alert = 4,
}

impl PingKind {
    pub fn from_u8(v: u8) -> Result<Self, ProtoError> {
        match v {
            0 => Ok(Self::Attack),
            1 => Ok(Self::Defend),
            2 => Ok(Self::ScrapHere),
            3 => Ok(Self::NeedRepair),
            4 => Ok(Self::Alert),
            _ => Err(ProtoError::InvalidEnumValue("PingKind", v)),
        }
    }
}

#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MatchEndReason {
    Elimination = 0,
    TickLimit = 1,
    Surrender = 2,
}

impl MatchEndReason {
    pub fn from_u8(v: u8) -> Result<Self, ProtoError> {
        match v {
            0 => Ok(Self::Elimination),
            1 => Ok(Self::TickLimit),
            2 => Ok(Self::Surrender),
            _ => Err(ProtoError::InvalidEnumValue("MatchEndReason", v)),
        }
    }
}

#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ErrorCode {
    InvalidCommand = 3,
    Unauthorized = 5,
}

impl ErrorCode {
    pub fn from_u8(v: u8) -> Result<Self, ProtoError> {
        match v {
            3 => Ok(Self::InvalidCommand),
            5 => Ok(Self::Unauthorized),
            _ => Err(ProtoError::InvalidEnumValue("ErrorCode", v)),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlayerRosterEntry {
    pub player_id: u8,
    pub team_id: u8,
    pub is_ai: bool,
    pub name: String,
}

impl PlayerRosterEntry {
    pub fn encode(&self, w: &mut WireWriter) {
        w.write_u8(self.player_id);
        w.write_u8(self.team_id);
        w.write_bool(self.is_ai);
        w.write_short_str(&self.name);
    }

    pub fn decode(r: &mut WireReader<'_>) -> Result<Self, ProtoError> {
        Ok(Self {
            player_id: r.read_u8()?,
            team_id: r.read_u8()?,
            is_ai: r.read_bool()?,
            name: r.read_short_str()?,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlayerEconomyState {
    pub player_id: u8,
    pub team_id: u8,
    pub credits: u32,
    /// Passive income in tenths of a credit per second (e.g., `100` = `10.0/s`).
    pub income_tenths_per_sec: u16,
    pub unit_count: u16,
    pub unit_cap: u16,
    pub engineer_respawn_ticks: u16,
    pub building_count: u8,
    pub alive: bool,
}

impl PlayerEconomyState {
    pub fn encode(&self, w: &mut WireWriter) {
        w.write_u8(self.player_id);
        w.write_u8(self.team_id);
        w.write_u32(self.credits);
        w.write_u16(self.income_tenths_per_sec);
        w.write_u16(self.unit_count);
        w.write_u16(self.unit_cap);
        w.write_u16(self.engineer_respawn_ticks);
        w.write_u8(self.building_count);
        w.write_bool(self.alive);
    }

    pub fn decode(r: &mut WireReader<'_>) -> Result<Self, ProtoError> {
        Ok(Self {
            player_id: r.read_u8()?,
            team_id: r.read_u8()?,
            credits: r.read_u32()?,
            income_tenths_per_sec: r.read_u16()?,
            unit_count: r.read_u16()?,
            unit_cap: r.read_u16()?,
            engineer_respawn_ticks: r.read_u16()?,
            building_count: r.read_u8()?,
            alive: r.read_bool()?,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BuildingQueueState {
    pub building_id: u32,
    pub progress_q8: u8,
    pub queue: Vec<u8>,
}

impl BuildingQueueState {
    pub fn encode(&self, w: &mut WireWriter) {
        w.write_u32(self.building_id);
        w.write_u8(self.progress_q8);
        let len = self.queue.len().min(u8::MAX as usize);
        w.write_u8(len as u8);
        w.write_bytes(&self.queue[..len]);
    }

    pub fn decode(r: &mut WireReader<'_>) -> Result<Self, ProtoError> {
        let building_id = r.read_u32()?;
        let progress_q8 = r.read_u8()?;
        let len = r.read_u8()? as usize;
        let queue = r.read_bytes(len)?.to_vec();
        Ok(Self {
            building_id,
            progress_q8,
            queue,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlayerMatchStats {
    pub player_id: u8,
    pub team_id: u8,
    pub units_produced: u32,
    pub units_lost: u32,
    pub buildings_destroyed: u32,
    pub scrap_collected: u32,
}

impl PlayerMatchStats {
    pub fn encode(&self, w: &mut WireWriter) {
        w.write_u8(self.player_id);
        w.write_u8(self.team_id);
        w.write_u32(self.units_produced);
        w.write_u32(self.units_lost);
        w.write_u32(self.buildings_destroyed);
        w.write_u32(self.scrap_collected);
    }

    pub fn decode(r: &mut WireReader<'_>) -> Result<Self, ProtoError> {
        Ok(Self {
            player_id: r.read_u8()?,
            team_id: r.read_u8()?,
            units_produced: r.read_u32()?,
            units_lost: r.read_u32()?,
            buildings_destroyed: r.read_u32()?,
            scrap_collected: r.read_u32()?,
        })
    }
}

// ---------------------------------------------------------------------------
// Quantized Entities & Deltas
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuantizedUnit {
    pub entity_id: u32,
    pub kind: u8,
    pub team: u8,
    pub owner: u8,
    pub pos_x: u16,
    pub pos_z: u16,
    pub pos_y: i16,
    pub vel_x: i8,
    pub vel_z: i8,
    pub hull_heading: u8,
    pub turret_heading: u8,
    pub hp: u16,
    pub flags: u16,
    pub rocket_count: u8,
}

impl QuantizedUnit {
    pub fn encode(&self, w: &mut WireWriter) {
        w.write_u32(self.entity_id);
        w.write_u8(self.kind);
        w.write_u8(self.team);
        w.write_u8(self.owner);
        w.write_u16(self.pos_x);
        w.write_u16(self.pos_z);
        w.write_i16(self.pos_y);
        w.write_i8(self.vel_x);
        w.write_i8(self.vel_z);
        w.write_u8(self.hull_heading);
        w.write_u8(self.turret_heading);
        w.write_u16(self.hp);
        w.write_u16(self.flags);
        w.write_u8(self.rocket_count);
    }

    pub fn decode(r: &mut WireReader<'_>) -> Result<Self, ProtoError> {
        Ok(Self {
            entity_id: r.read_u32()?,
            kind: r.read_u8()?,
            team: r.read_u8()?,
            owner: r.read_u8()?,
            pos_x: r.read_u16()?,
            pos_z: r.read_u16()?,
            pos_y: r.read_i16()?,
            vel_x: r.read_i8()?,
            vel_z: r.read_i8()?,
            hull_heading: r.read_u8()?,
            turret_heading: r.read_u8()?,
            hp: r.read_u16()?,
            flags: r.read_u16()?,
            rocket_count: r.read_u8()?,
        })
    }

    /// Computes a compact dirty-masked delta from `prev` to `self`, returning `None` if identical.
    pub fn diff_from(&self, prev: &Self) -> Option<UnitDelta> {
        let mut mask = 0u8;
        if self.pos_x != prev.pos_x || self.pos_z != prev.pos_z {
            mask |= UNIT_DIRTY_POS_XZ;
        }
        if self.pos_y != prev.pos_y {
            mask |= UNIT_DIRTY_POS_Y;
        }
        if self.vel_x != prev.vel_x || self.vel_z != prev.vel_z {
            mask |= UNIT_DIRTY_VEL_XZ;
        }
        if self.hull_heading != prev.hull_heading {
            mask |= UNIT_DIRTY_HULL;
        }
        if self.turret_heading != prev.turret_heading {
            mask |= UNIT_DIRTY_TURRET;
        }
        if self.hp != prev.hp {
            mask |= UNIT_DIRTY_HP;
        }
        if self.flags != prev.flags {
            mask |= UNIT_DIRTY_FLAGS;
        }
        if self.rocket_count != prev.rocket_count {
            mask |= UNIT_DIRTY_ROCKETS;
        }
        if mask == 0 {
            return None;
        }
        Some(UnitDelta {
            entity_id: self.entity_id,
            dirty_mask: mask,
            pos_x: self.pos_x,
            pos_z: self.pos_z,
            pos_y: self.pos_y,
            vel_x: self.vel_x,
            vel_z: self.vel_z,
            hull_heading: self.hull_heading,
            turret_heading: self.turret_heading,
            hp: self.hp,
            flags: self.flags,
            rocket_count: self.rocket_count,
        })
    }

    /// Applies a [`UnitDelta`] in-place.
    pub fn apply_delta(&mut self, d: &UnitDelta) {
        let m = d.dirty_mask;
        if (m & UNIT_DIRTY_POS_XZ) != 0 {
            self.pos_x = d.pos_x;
            self.pos_z = d.pos_z;
        }
        if (m & UNIT_DIRTY_POS_Y) != 0 {
            self.pos_y = d.pos_y;
        }
        if (m & UNIT_DIRTY_VEL_XZ) != 0 {
            self.vel_x = d.vel_x;
            self.vel_z = d.vel_z;
        }
        if (m & UNIT_DIRTY_HULL) != 0 {
            self.hull_heading = d.hull_heading;
        }
        if (m & UNIT_DIRTY_TURRET) != 0 {
            self.turret_heading = d.turret_heading;
        }
        if (m & UNIT_DIRTY_HP) != 0 {
            self.hp = d.hp;
        }
        if (m & UNIT_DIRTY_FLAGS) != 0 {
            self.flags = d.flags;
        }
        if (m & UNIT_DIRTY_ROCKETS) != 0 {
            self.rocket_count = d.rocket_count;
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct UnitDelta {
    pub entity_id: u32,
    pub dirty_mask: u8,
    pub pos_x: u16,
    pub pos_z: u16,
    pub pos_y: i16,
    pub vel_x: i8,
    pub vel_z: i8,
    pub hull_heading: u8,
    pub turret_heading: u8,
    pub hp: u16,
    pub flags: u16,
    pub rocket_count: u8,
}

impl UnitDelta {
    pub fn encode(&self, w: &mut WireWriter) {
        let m = self.dirty_mask;
        w.write_u32(self.entity_id);
        w.write_u8(m);
        if (m & UNIT_DIRTY_POS_XZ) != 0 {
            w.write_u16(self.pos_x);
            w.write_u16(self.pos_z);
        }
        if (m & UNIT_DIRTY_POS_Y) != 0 {
            w.write_i16(self.pos_y);
        }
        if (m & UNIT_DIRTY_VEL_XZ) != 0 {
            w.write_i8(self.vel_x);
            w.write_i8(self.vel_z);
        }
        if (m & UNIT_DIRTY_HULL) != 0 {
            w.write_u8(self.hull_heading);
        }
        if (m & UNIT_DIRTY_TURRET) != 0 {
            w.write_u8(self.turret_heading);
        }
        if (m & UNIT_DIRTY_HP) != 0 {
            w.write_u16(self.hp);
        }
        if (m & UNIT_DIRTY_FLAGS) != 0 {
            w.write_u16(self.flags);
        }
        if (m & UNIT_DIRTY_ROCKETS) != 0 {
            w.write_u8(self.rocket_count);
        }
    }

    pub fn decode(r: &mut WireReader<'_>) -> Result<Self, ProtoError> {
        let entity_id = r.read_u32()?;
        let m = r.read_u8()?;
        let (pos_x, pos_z) = if (m & UNIT_DIRTY_POS_XZ) != 0 {
            (r.read_u16()?, r.read_u16()?)
        } else {
            (0, 0)
        };
        let pos_y = if (m & UNIT_DIRTY_POS_Y) != 0 {
            r.read_i16()?
        } else {
            0
        };
        let (vel_x, vel_z) = if (m & UNIT_DIRTY_VEL_XZ) != 0 {
            (r.read_i8()?, r.read_i8()?)
        } else {
            (0, 0)
        };
        let hull_heading = if (m & UNIT_DIRTY_HULL) != 0 {
            r.read_u8()?
        } else {
            0
        };
        let turret_heading = if (m & UNIT_DIRTY_TURRET) != 0 {
            r.read_u8()?
        } else {
            0
        };
        let hp = if (m & UNIT_DIRTY_HP) != 0 {
            r.read_u16()?
        } else {
            0
        };
        let flags = if (m & UNIT_DIRTY_FLAGS) != 0 {
            r.read_u16()?
        } else {
            0
        };
        let rocket_count = if (m & UNIT_DIRTY_ROCKETS) != 0 {
            r.read_u8()?
        } else {
            0
        };
        Ok(Self {
            entity_id,
            dirty_mask: m,
            pos_x,
            pos_z,
            pos_y,
            vel_x,
            vel_z,
            hull_heading,
            turret_heading,
            hp,
            flags,
            rocket_count,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuantizedBuilding {
    pub entity_id: u32,
    pub kind: u8,
    pub team: u8,
    pub owner: u8,
    pub pos_x: u16,
    pub pos_z: u16,
    pub pos_y: i16,
    pub hp: u16,
    pub build_progress: u8,
    pub garrison_count: u8,
    pub flags: u16,
    pub footprint_x: u8,
    pub footprint_z: u8,
    /// Model of a civilian building: see `rts_sim::civilian::Look`.
    pub look: u8,
}

impl QuantizedBuilding {
    pub fn encode(&self, w: &mut WireWriter) {
        w.write_u32(self.entity_id);
        w.write_u8(self.kind);
        w.write_u8(self.team);
        w.write_u8(self.owner);
        w.write_u16(self.pos_x);
        w.write_u16(self.pos_z);
        w.write_i16(self.pos_y);
        w.write_u16(self.hp);
        w.write_u8(self.build_progress);
        w.write_u8(self.garrison_count);
        w.write_u16(self.flags);
        w.write_u8(self.footprint_x);
        w.write_u8(self.footprint_z);
        w.write_u8(self.look);
    }

    pub fn decode(r: &mut WireReader<'_>) -> Result<Self, ProtoError> {
        Ok(Self {
            entity_id: r.read_u32()?,
            kind: r.read_u8()?,
            team: r.read_u8()?,
            owner: r.read_u8()?,
            pos_x: r.read_u16()?,
            pos_z: r.read_u16()?,
            pos_y: r.read_i16()?,
            hp: r.read_u16()?,
            build_progress: r.read_u8()?,
            garrison_count: r.read_u8()?,
            flags: r.read_u16()?,
            footprint_x: r.read_u8()?,
            footprint_z: r.read_u8()?,
            look: r.read_u8()?,
        })
    }

    pub fn diff_from(&self, prev: &Self) -> Option<BuildingDelta> {
        let mut mask = 0u8;
        if self.hp != prev.hp {
            mask |= BLDG_DIRTY_HP;
        }
        if self.build_progress != prev.build_progress {
            mask |= BLDG_DIRTY_PROGRESS;
        }
        if self.garrison_count != prev.garrison_count {
            mask |= BLDG_DIRTY_GARRISON;
        }
        if self.flags != prev.flags {
            mask |= BLDG_DIRTY_FLAGS;
        }
        if self.team != prev.team || self.owner != prev.owner {
            mask |= BLDG_DIRTY_OWNER_TEAM;
        }
        if mask == 0 {
            return None;
        }
        Some(BuildingDelta {
            entity_id: self.entity_id,
            dirty_mask: mask,
            hp: self.hp,
            build_progress: self.build_progress,
            garrison_count: self.garrison_count,
            flags: self.flags,
            team: self.team,
            owner: self.owner,
        })
    }

    pub fn apply_delta(&mut self, d: &BuildingDelta) {
        let m = d.dirty_mask;
        if (m & BLDG_DIRTY_HP) != 0 {
            self.hp = d.hp;
        }
        if (m & BLDG_DIRTY_PROGRESS) != 0 {
            self.build_progress = d.build_progress;
        }
        if (m & BLDG_DIRTY_GARRISON) != 0 {
            self.garrison_count = d.garrison_count;
        }
        if (m & BLDG_DIRTY_FLAGS) != 0 {
            self.flags = d.flags;
        }
        if (m & BLDG_DIRTY_OWNER_TEAM) != 0 {
            self.team = d.team;
            self.owner = d.owner;
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct BuildingDelta {
    pub entity_id: u32,
    pub dirty_mask: u8,
    pub hp: u16,
    pub build_progress: u8,
    pub garrison_count: u8,
    pub flags: u16,
    pub team: u8,
    pub owner: u8,
}

impl BuildingDelta {
    pub fn encode(&self, w: &mut WireWriter) {
        let m = self.dirty_mask;
        w.write_u32(self.entity_id);
        w.write_u8(m);
        if (m & BLDG_DIRTY_HP) != 0 {
            w.write_u16(self.hp);
        }
        if (m & BLDG_DIRTY_PROGRESS) != 0 {
            w.write_u8(self.build_progress);
        }
        if (m & BLDG_DIRTY_GARRISON) != 0 {
            w.write_u8(self.garrison_count);
        }
        if (m & BLDG_DIRTY_FLAGS) != 0 {
            w.write_u16(self.flags);
        }
        if (m & BLDG_DIRTY_OWNER_TEAM) != 0 {
            w.write_u8(self.team);
            w.write_u8(self.owner);
        }
    }

    pub fn decode(r: &mut WireReader<'_>) -> Result<Self, ProtoError> {
        let entity_id = r.read_u32()?;
        let m = r.read_u8()?;
        let hp = if (m & BLDG_DIRTY_HP) != 0 {
            r.read_u16()?
        } else {
            0
        };
        let build_progress = if (m & BLDG_DIRTY_PROGRESS) != 0 {
            r.read_u8()?
        } else {
            0
        };
        let garrison_count = if (m & BLDG_DIRTY_GARRISON) != 0 {
            r.read_u8()?
        } else {
            0
        };
        let flags = if (m & BLDG_DIRTY_FLAGS) != 0 {
            r.read_u16()?
        } else {
            0
        };
        let (team, owner) = if (m & BLDG_DIRTY_OWNER_TEAM) != 0 {
            (r.read_u8()?, r.read_u8()?)
        } else {
            (0, 0)
        };
        Ok(Self {
            entity_id,
            dirty_mask: m,
            hp,
            build_progress,
            garrison_count,
            flags,
            team,
            owner,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuantizedScrap {
    pub entity_id: u32,
    pub pos_x: u16,
    pub pos_y: i16,
    pub pos_z: u16,
    pub rotation: u8,
    pub credit_value: u16,
    pub source_kind: u8,
    pub flags: u8,
}

impl QuantizedScrap {
    pub fn encode(&self, w: &mut WireWriter) {
        w.write_u32(self.entity_id);
        w.write_u16(self.pos_x);
        w.write_i16(self.pos_y);
        w.write_u16(self.pos_z);
        w.write_u8(self.rotation);
        w.write_u16(self.credit_value);
        w.write_u8(self.source_kind);
        w.write_u8(self.flags);
    }

    pub fn decode(r: &mut WireReader<'_>) -> Result<Self, ProtoError> {
        Ok(Self {
            entity_id: r.read_u32()?,
            pos_x: r.read_u16()?,
            pos_y: r.read_i16()?,
            pos_z: r.read_u16()?,
            rotation: r.read_u8()?,
            credit_value: r.read_u16()?,
            source_kind: r.read_u8()?,
            flags: r.read_u8()?,
        })
    }

    pub fn diff_from(&self, prev: &Self) -> Option<ScrapDelta> {
        let mut mask = 0u8;
        if self.credit_value != prev.credit_value {
            mask |= SCRAP_DIRTY_VALUE;
        }
        if self.flags != prev.flags {
            mask |= SCRAP_DIRTY_FLAGS;
        }
        if mask == 0 {
            return None;
        }
        Some(ScrapDelta {
            entity_id: self.entity_id,
            dirty_mask: mask,
            credit_value: self.credit_value,
            flags: self.flags,
        })
    }

    pub fn apply_delta(&mut self, d: &ScrapDelta) {
        if (d.dirty_mask & SCRAP_DIRTY_VALUE) != 0 {
            self.credit_value = d.credit_value;
        }
        if (d.dirty_mask & SCRAP_DIRTY_FLAGS) != 0 {
            self.flags = d.flags;
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScrapDelta {
    pub entity_id: u32,
    pub dirty_mask: u8,
    pub credit_value: u16,
    pub flags: u8,
}

impl ScrapDelta {
    pub fn encode(&self, w: &mut WireWriter) {
        w.write_u32(self.entity_id);
        w.write_u8(self.dirty_mask);
        if (self.dirty_mask & SCRAP_DIRTY_VALUE) != 0 {
            w.write_u16(self.credit_value);
        }
        if (self.dirty_mask & SCRAP_DIRTY_FLAGS) != 0 {
            w.write_u8(self.flags);
        }
    }

    pub fn decode(r: &mut WireReader<'_>) -> Result<Self, ProtoError> {
        let entity_id = r.read_u32()?;
        let dirty_mask = r.read_u8()?;
        let credit_value = if (dirty_mask & SCRAP_DIRTY_VALUE) != 0 {
            r.read_u16()?
        } else {
            0
        };
        let flags = if (dirty_mask & SCRAP_DIRTY_FLAGS) != 0 {
            r.read_u8()?
        } else {
            0
        };
        Ok(Self {
            entity_id,
            dirty_mask,
            credit_value,
            flags,
        })
    }
}

// ---------------------------------------------------------------------------
// Fire-and-Forget Ballistic FX Events
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShotFxEvent {
    pub kind: u8,
    pub team: u8,
    pub origin_x: u16,
    pub origin_y: i16,
    pub origin_z: u16,
    pub end_x: u16,
    pub end_y: i16,
    pub end_z: u16,
}

impl ShotFxEvent {
    pub fn encode(&self, w: &mut WireWriter) {
        w.write_u8(self.kind);
        w.write_u8(self.team);
        w.write_u16(self.origin_x);
        w.write_i16(self.origin_y);
        w.write_u16(self.origin_z);
        w.write_u16(self.end_x);
        w.write_i16(self.end_y);
        w.write_u16(self.end_z);
    }

    pub fn decode(r: &mut WireReader<'_>) -> Result<Self, ProtoError> {
        Ok(Self {
            kind: r.read_u8()?,
            team: r.read_u8()?,
            origin_x: r.read_u16()?,
            origin_y: r.read_i16()?,
            origin_z: r.read_u16()?,
            end_x: r.read_u16()?,
            end_y: r.read_i16()?,
            end_z: r.read_u16()?,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct FireBallisticEvent {
    pub kind: u8,
    pub team: u8,
    pub origin_x: u16,
    pub origin_y: i16,
    pub origin_z: u16,
    pub vel_x: i16,
    pub vel_y: i16,
    pub vel_z: i16,
}

impl FireBallisticEvent {
    pub fn encode(&self, w: &mut WireWriter) {
        w.write_u8(self.kind);
        w.write_u8(self.team);
        w.write_u16(self.origin_x);
        w.write_i16(self.origin_y);
        w.write_u16(self.origin_z);
        w.write_i16(self.vel_x);
        w.write_i16(self.vel_y);
        w.write_i16(self.vel_z);
    }

    pub fn decode(r: &mut WireReader<'_>) -> Result<Self, ProtoError> {
        Ok(Self {
            kind: r.read_u8()?,
            team: r.read_u8()?,
            origin_x: r.read_u16()?,
            origin_y: r.read_i16()?,
            origin_z: r.read_u16()?,
            vel_x: r.read_i16()?,
            vel_y: r.read_i16()?,
            vel_z: r.read_i16()?,
        })
    }
}

/// [`ImpactEvent::kind`] for a collapsing building; `flags` is `1 | footprint_x << 1`.
pub const IMPACT_KIND_BUILDING_COLLAPSE: u8 = 7;
/// [`ImpactEvent::kind`] for a unit's death; `flags` is its `UnitKind`.
pub const IMPACT_KIND_UNIT_DEATH: u8 = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImpactEvent {
    /// A `ProjectileKind`, or one of the `IMPACT_KIND_*` values.
    pub kind: u8,
    pub pos_x: u16,
    pub pos_y: i16,
    pub pos_z: u16,
    pub radius_q8: u8,
    pub flags: u8,
}

impl ImpactEvent {
    pub fn encode(&self, w: &mut WireWriter) {
        w.write_u8(self.kind);
        w.write_u16(self.pos_x);
        w.write_i16(self.pos_y);
        w.write_u16(self.pos_z);
        w.write_u8(self.radius_q8);
        w.write_u8(self.flags);
    }

    pub fn decode(r: &mut WireReader<'_>) -> Result<Self, ProtoError> {
        Ok(Self {
            kind: r.read_u8()?,
            pos_x: r.read_u16()?,
            pos_y: r.read_i16()?,
            pos_z: r.read_u16()?,
            radius_q8: r.read_u8()?,
            flags: r.read_u8()?,
        })
    }
}

/// One-shot floating credit award FX (`FX_KIND_CREDIT_POPUP = 5`, 11 bytes on wire).
/// Strictly filtered to owning player / team under Fog of War.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct CreditPopupFxEvent {
    /// `0 = ScrapSalvage`, `1 = DerrickBounty`
    pub source: u8,
    pub team: u8,
    pub player_id: u8,
    pub pos_x: u16,
    pub pos_y: i16,
    pub pos_z: u16,
    /// Rounded credit amount awarded (e.g. `200`, `325`, `250`).
    pub amount: u16,
}

impl CreditPopupFxEvent {
    pub fn encode(&self, w: &mut WireWriter) {
        w.write_u8(self.source);
        w.write_u8(self.team);
        w.write_u8(self.player_id);
        w.write_u16(self.pos_x);
        w.write_i16(self.pos_y);
        w.write_u16(self.pos_z);
        w.write_u16(self.amount);
    }

    pub fn decode(r: &mut WireReader<'_>) -> Result<Self, ProtoError> {
        Ok(Self {
            source: r.read_u8()?,
            team: r.read_u8()?,
            player_id: r.read_u8()?,
            pos_x: r.read_u16()?,
            pos_y: r.read_i16()?,
            pos_z: r.read_u16()?,
            amount: r.read_u16()?,
        })
    }
}

/// One-shot tactical alert FX (`FX_KIND_TACTICAL_ALERT = 6`, 9 bytes on wire).
/// Strictly filtered to owning player / team under Fog of War.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct TacticalAlertFxEvent {
    /// `0 = DerrickCaptured`, `1 = EngineerRespawned`, `2 = BuildingUnderAttack`, `3 = UnitUnderAttack`
    pub alert_kind: u8,
    pub team: u8,
    /// Affected player ID (`0..31`), or `255` (`NEUTRAL_ID`) for team-wide alerts.
    pub player_id: u8,
    pub pos_x: u16,
    pub pos_y: i16,
    pub pos_z: u16,
}

impl TacticalAlertFxEvent {
    pub fn encode(&self, w: &mut WireWriter) {
        w.write_u8(self.alert_kind);
        w.write_u8(self.team);
        w.write_u8(self.player_id);
        w.write_u16(self.pos_x);
        w.write_i16(self.pos_y);
        w.write_u16(self.pos_z);
    }

    pub fn decode(r: &mut WireReader<'_>) -> Result<Self, ProtoError> {
        Ok(Self {
            alert_kind: r.read_u8()?,
            team: r.read_u8()?,
            player_id: r.read_u8()?,
            pos_x: r.read_u16()?,
            pos_y: r.read_i16()?,
            pos_z: r.read_u16()?,
        })
    }
}

/// One-shot Artillery / Smoke Barrage warning flare FX (`FX_KIND_ARTILLERY_FLARE = 7`, 10 bytes on wire).
/// Routed to the calling team unconditionally AND any other team with `FowState::Visible` on the tile.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArtilleryFlareFxEvent {
    pub team: u8,
    pub player_id: u8,
    pub pos_x: u16,
    pub pos_y: i16,
    pub pos_z: u16,
    /// Quantized scatter radius (`radius * 4.0`, `0.25`-tile resolution, matching `netClient.ts`).
    pub scatter_radius_q4: u8,
    /// Packed flags byte matching `web/src/net/netClient.ts`:
    /// - Bit 0 (`0x01`): `1` if target tile was in `FowState::Visible`, `0` if called into `FowState::Shroud`.
    /// - Bit 1 (`0x02`): `1` if Smoke Barrage (`strikeKind = 1`), `0` if Artillery Call (`strikeKind = 0`).
    pub is_visible: u8,
}

impl ArtilleryFlareFxEvent {
    /// Packs `was_visible` (bit 0) and `is_smoke` (bit 1) into the wire `is_visible` byte.
    #[inline]
    pub const fn pack_flags(was_visible: bool, is_smoke: bool) -> u8 {
        (was_visible as u8) | ((is_smoke as u8) << 1)
    }

    /// Returns `true` if the target tile was in `FowState::Visible` (bit 0).
    #[inline]
    pub const fn target_was_visible(&self) -> bool {
        (self.is_visible & 0x01) != 0
    }

    /// Returns `true` if this flare corresponds to a Smoke Barrage (`strikeKind == 1`, bit 1).
    #[inline]
    pub const fn is_smoke_strike(&self) -> bool {
        ((self.is_visible >> 1) & 0x7f) == 1
    }

    pub fn encode(&self, w: &mut WireWriter) {
        w.write_u8(self.team);
        w.write_u8(self.player_id);
        w.write_u16(self.pos_x);
        w.write_i16(self.pos_y);
        w.write_u16(self.pos_z);
        w.write_u8(self.scatter_radius_q4);
        w.write_u8(self.is_visible);
    }

    pub fn decode(r: &mut WireReader<'_>) -> Result<Self, ProtoError> {
        Ok(Self {
            team: r.read_u8()?,
            player_id: r.read_u8()?,
            pos_x: r.read_u16()?,
            pos_y: r.read_i16()?,
            pos_z: r.read_u16()?,
            scatter_radius_q4: r.read_u8()?,
            is_visible: r.read_u8()?,
        })
    }
}

/// Gunfire that the viewer's team heard but did not see (`FX_KIND_NOISE = 9`, 5 bytes on wire).
/// Whose gun it is stays unknown.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct NoiseFxEvent {
    /// `ProjectileKind`
    pub kind: u8,
    pub pos_x: u16,
    pub pos_z: u16,
}

impl NoiseFxEvent {
    pub fn encode(&self, w: &mut WireWriter) {
        w.write_u8(self.kind);
        w.write_u16(self.pos_x);
        w.write_u16(self.pos_z);
    }

    pub fn decode(r: &mut WireReader<'_>) -> Result<Self, ProtoError> {
        Ok(Self {
            kind: r.read_u8()?,
            pos_x: r.read_u16()?,
            pos_z: r.read_u16()?,
        })
    }
}

/// Active HL2-style bazooka laser-pointer aiming beam replicated in `DeltaSnapshot` trailing section.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct BazookaLaserFxEvent {
    pub team: u8,
    /// Quantized lock progress (`0..=255` representing `0.0..=1.0`).
    pub progress: u8,
    pub origin_x: u16,
    pub origin_y: i16,
    pub origin_z: u16,
    pub end_x: u16,
    pub end_y: i16,
    pub end_z: u16,
}

impl BazookaLaserFxEvent {
    pub fn encode(&self, w: &mut WireWriter) {
        w.write_u8(self.team);
        w.write_u8(self.progress);
        w.write_u16(self.origin_x);
        w.write_i16(self.origin_y);
        w.write_u16(self.origin_z);
        w.write_u16(self.end_x);
        w.write_i16(self.end_y);
        w.write_u16(self.end_z);
    }

    pub fn decode(r: &mut WireReader<'_>) -> Result<Self, ProtoError> {
        Ok(Self {
            team: r.read_u8()?,
            progress: r.read_u8()?,
            origin_x: r.read_u16()?,
            origin_y: r.read_i16()?,
            origin_z: r.read_u16()?,
            end_x: r.read_u16()?,
            end_y: r.read_i16()?,
            end_z: r.read_u16()?,
        })
    }
}

/// Active battlefield smoke cloud replicated in `DeltaSnapshot` trailing section (8 bytes on wire).
/// Matches `web/src/net/netClient.ts` byte-for-byte.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuantizedSmokeCloud {
    /// Quantized world X (`x * 64.0`).
    pub pos_x: u16,
    /// Quantized world Z (`z * 64.0`).
    pub pos_z: u16,
    /// Quantized cloud radius (`round(radius * 4.0)`, `0.25`-tile resolution).
    pub radius_q4: u8,
    /// Quantized remaining lifetime in deciseconds (`round(remaining_sec * 10.0)`).
    pub remaining_ds: u16,
    /// Reserved flags byte (`0`).
    pub flags: u8,
}

impl QuantizedSmokeCloud {
    pub fn encode(&self, w: &mut WireWriter) {
        w.write_u16(self.pos_x);
        w.write_u16(self.pos_z);
        w.write_u8(self.radius_q4);
        w.write_u16(self.remaining_ds);
        w.write_u8(self.flags);
    }

    pub fn decode(r: &mut WireReader<'_>) -> Result<Self, ProtoError> {
        Ok(Self {
            pos_x: r.read_u16()?,
            pos_z: r.read_u16()?,
            radius_q4: r.read_u8()?,
            remaining_ds: r.read_u16()?,
            flags: r.read_u8()?,
        })
    }
}

// ---------------------------------------------------------------------------
// Snapshots (Server -> Client)
// ---------------------------------------------------------------------------

/// Consecutive map tiles, by their indices `z * map_width + x` (6 bytes on wire).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct TileRun {
    pub start_idx: u32,
    pub len: u16,
}

impl TileRun {
    /// Covers `tiles`, which may be in any order.
    pub fn cover(tiles: &[u32]) -> Vec<Self> {
        let mut tiles = tiles.to_vec();
        tiles.sort_unstable();
        let mut runs: Vec<Self> = Vec::new();
        for tile in tiles {
            match runs.last_mut() {
                Some(run) if run.start_idx + u32::from(run.len) == tile && run.len < u16::MAX => {
                    run.len += 1;
                }
                _ => runs.push(Self {
                    start_idx: tile,
                    len: 1,
                }),
            }
        }
        runs
    }

    pub fn tiles(self) -> impl Iterator<Item = u32> {
        (0..u32::from(self.len)).map(move |i| self.start_idx.saturating_add(i))
    }

    fn encode_all(runs: &[Self], w: &mut WireWriter) {
        let len = runs.len().min(u16::MAX as usize);
        w.write_u16(len as u16);
        for run in &runs[..len] {
            w.write_u32(run.start_idx);
            w.write_u16(run.len);
        }
    }

    fn decode_all(r: &mut WireReader<'_>) -> Result<Vec<Self>, ProtoError> {
        let len = r.read_u16()?;
        let mut runs = Vec::with_capacity(usize::from(len));
        for _ in 0..len {
            runs.push(Self {
                start_idx: r.read_u32()?,
                len: r.read_u16()?,
            });
        }
        Ok(runs)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FullBaselineSnapshot {
    pub tick: u32,
    pub map_width: u16,
    pub map_height: u16,
    pub viewer_team: u8,
    pub fow_rle: Vec<u8>,
    pub players: Vec<PlayerEconomyState>,
    pub production_queues: Vec<BuildingQueueState>,
    pub units: Vec<QuantizedUnit>,
    pub buildings: Vec<QuantizedBuilding>,
    pub scrap: Vec<QuantizedScrap>,
    /// All flattened crops that the viewer knows of.
    #[serde(default)]
    pub flattened_crops: Vec<TileRun>,
}

impl FullBaselineSnapshot {
    pub fn encode(&self, w: &mut WireWriter) {
        w.write_u32(self.tick);
        w.write_u16(self.map_width);
        w.write_u16(self.map_height);
        w.write_u8(self.viewer_team);
        w.write_blob(&self.fow_rle);

        let p_len = self.players.len().min(u8::MAX as usize);
        w.write_u8(p_len as u8);
        for p in &self.players[..p_len] {
            p.encode(w);
        }

        let q_len = self.production_queues.len().min(u16::MAX as usize);
        w.write_u16(q_len as u16);
        for q in &self.production_queues[..q_len] {
            q.encode(w);
        }

        let u_len = self.units.len().min(u16::MAX as usize);
        w.write_u16(u_len as u16);
        for u in &self.units[..u_len] {
            u.encode(w);
        }

        let b_len = self.buildings.len().min(u16::MAX as usize);
        w.write_u16(b_len as u16);
        for b in &self.buildings[..b_len] {
            b.encode(w);
        }

        let s_len = self.scrap.len().min(u16::MAX as usize);
        w.write_u16(s_len as u16);
        for s in &self.scrap[..s_len] {
            s.encode(w);
        }
        TileRun::encode_all(&self.flattened_crops, w);
    }

    pub fn decode(r: &mut WireReader<'_>) -> Result<Self, ProtoError> {
        let tick = r.read_u32()?;
        let map_width = r.read_u16()?;
        let map_height = r.read_u16()?;
        let viewer_team = r.read_u8()?;
        let fow_rle = r.read_blob(1_048_576)?;

        let p_len = r.read_u8()? as usize;
        let mut players = Vec::with_capacity(p_len);
        for _ in 0..p_len {
            players.push(PlayerEconomyState::decode(r)?);
        }

        let q_len = r.read_u16()? as usize;
        let mut production_queues = Vec::with_capacity(q_len);
        for _ in 0..q_len {
            production_queues.push(BuildingQueueState::decode(r)?);
        }

        let u_len = r.read_u16()? as usize;
        let mut units = Vec::with_capacity(u_len);
        for _ in 0..u_len {
            units.push(QuantizedUnit::decode(r)?);
        }

        let b_len = r.read_u16()? as usize;
        let mut buildings = Vec::with_capacity(b_len);
        for _ in 0..b_len {
            buildings.push(QuantizedBuilding::decode(r)?);
        }

        let s_len = r.read_u16()? as usize;
        let mut scrap = Vec::with_capacity(s_len);
        for _ in 0..s_len {
            scrap.push(QuantizedScrap::decode(r)?);
        }
        let flattened_crops = TileRun::decode_all(r)?;

        Ok(Self {
            tick,
            map_width,
            map_height,
            viewer_team,
            fow_rle,
            players,
            production_queues,
            units,
            buildings,
            scrap,
            flattened_crops,
        })
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct DeltaSnapshot {
    pub tick: u32,
    pub base_tick: u32,
    pub players: Vec<PlayerEconomyState>,
    pub production_queues: Vec<BuildingQueueState>,
    pub fow_patch: Vec<FowPatchRun>,
    pub units_created: Vec<QuantizedUnit>,
    pub units_updated: Vec<UnitDelta>,
    pub units_destroyed: Vec<u32>,
    pub buildings_created: Vec<QuantizedBuilding>,
    pub buildings_updated: Vec<BuildingDelta>,
    pub buildings_destroyed: Vec<u32>,
    pub scrap_created: Vec<QuantizedScrap>,
    pub scrap_updated: Vec<ScrapDelta>,
    pub scrap_destroyed: Vec<u32>,
    pub shot_fx: Vec<ShotFxEvent>,
    pub ballistics: Vec<FireBallisticEvent>,
    pub impacts: Vec<ImpactEvent>,
    /// Flattened crops that the viewer sees for the first time.
    #[serde(default)]
    pub flattened_crops: Vec<TileRun>,
    /// Backwards-compatible optional trailing FX: floating credit popups (`FX_KIND_CREDIT_POPUP = 5`).
    #[serde(default)]
    pub credit_popups: Vec<CreditPopupFxEvent>,
    /// Backwards-compatible optional trailing FX: Space-jump tactical alerts (`FX_KIND_TACTICAL_ALERT = 6`).
    #[serde(default)]
    pub tactical_alerts: Vec<TacticalAlertFxEvent>,
    /// Backwards-compatible optional trailing FX: Artillery / Smoke warning flares (`FX_KIND_ARTILLERY_FLARE = 7`).
    #[serde(default)]
    pub artillery_flares: Vec<ArtilleryFlareFxEvent>,
    /// Backwards-compatible optional trailing local player live artillery cooldown (seconds).
    #[serde(default)]
    pub artillery_cooldown_sec: Option<f32>,
    /// Backwards-compatible optional trailing local player live smoke barrage cooldown (seconds).
    #[serde(default)]
    pub smoke_cooldown_sec: Option<f32>,
    /// Backwards-compatible optional trailing active smoke clouds (8 B each, FoW-filtered).
    /// `Some(vec![])` explicitly clears client smoke clouds on expiry; `None` omits the section.
    #[serde(default)]
    pub smoke_clouds: Option<Vec<QuantizedSmokeCloud>>,
    /// Optional trailing gunfire. Needs `smoke_clouds`, or clients would forget those.
    #[serde(default)]
    pub noises: Vec<NoiseFxEvent>,
    /// Optional trailing active bazooka laser-pointer aiming beams (`FX_KIND_BAZOOKA_LASER = 10`).
    #[serde(default)]
    pub bazooka_lasers: Vec<BazookaLaserFxEvent>,
}

impl DeltaSnapshot {
    pub fn encode(&self, w: &mut WireWriter) {
        w.write_u32(self.tick);
        w.write_u32(self.base_tick);

        let p_len = self.players.len().min(u8::MAX as usize);
        w.write_u8(p_len as u8);
        for p in &self.players[..p_len] {
            p.encode(w);
        }

        let q_len = self.production_queues.len().min(u16::MAX as usize);
        w.write_u16(q_len as u16);
        for q in &self.production_queues[..q_len] {
            q.encode(w);
        }

        let f_len = self.fow_patch.len().min(u16::MAX as usize);
        w.write_u16(f_len as u16);
        for f in &self.fow_patch[..f_len] {
            f.encode(w);
        }

        let uc_len = self.units_created.len().min(u16::MAX as usize);
        w.write_u16(uc_len as u16);
        for u in &self.units_created[..uc_len] {
            u.encode(w);
        }

        let uu_len = self.units_updated.len().min(u16::MAX as usize);
        w.write_u16(uu_len as u16);
        for u in &self.units_updated[..uu_len] {
            u.encode(w);
        }

        w.write_u32_vec(&self.units_destroyed);

        let bc_len = self.buildings_created.len().min(u16::MAX as usize);
        w.write_u16(bc_len as u16);
        for b in &self.buildings_created[..bc_len] {
            b.encode(w);
        }

        let bu_len = self.buildings_updated.len().min(u16::MAX as usize);
        w.write_u16(bu_len as u16);
        for b in &self.buildings_updated[..bu_len] {
            b.encode(w);
        }

        w.write_u32_vec(&self.buildings_destroyed);

        let sc_len = self.scrap_created.len().min(u16::MAX as usize);
        w.write_u16(sc_len as u16);
        for s in &self.scrap_created[..sc_len] {
            s.encode(w);
        }

        let su_len = self.scrap_updated.len().min(u16::MAX as usize);
        w.write_u16(su_len as u16);
        for s in &self.scrap_updated[..su_len] {
            s.encode(w);
        }

        w.write_u32_vec(&self.scrap_destroyed);

        let sf_len = self.shot_fx.len().min(u16::MAX as usize);
        w.write_u16(sf_len as u16);
        for e in &self.shot_fx[..sf_len] {
            e.encode(w);
        }

        let fb_len = self.ballistics.len().min(u16::MAX as usize);
        w.write_u16(fb_len as u16);
        for e in &self.ballistics[..fb_len] {
            e.encode(w);
        }

        let im_len = self.impacts.len().min(u16::MAX as usize);
        w.write_u16(im_len as u16);
        for e in &self.impacts[..im_len] {
            e.encode(w);
        }
        TileRun::encode_all(&self.flattened_crops, w);

        // Backwards-compatible optional trailing FX, cooldowns & active smoke clouds:
        // omitted when all trailing sections are empty (0 bytes overhead on routine ticks).
        let has_smoke_clouds = self.smoke_clouds.is_some()
            || !self.noises.is_empty()
            || !self.bazooka_lasers.is_empty();
        let has_smoke_cooldown = self.smoke_cooldown_sec.is_some() || has_smoke_clouds;
        let has_cooldown = self.artillery_cooldown_sec.is_some() || has_smoke_cooldown;
        let has_flares = !self.artillery_flares.is_empty() || has_cooldown;
        let has_alerts_or_popups =
            !self.credit_popups.is_empty() || !self.tactical_alerts.is_empty() || has_flares;

        if has_alerts_or_popups {
            let cp_len = self.credit_popups.len().min(u16::MAX as usize);
            w.write_u16(cp_len as u16);
            for e in &self.credit_popups[..cp_len] {
                e.encode(w);
            }

            let ta_len = self.tactical_alerts.len().min(u16::MAX as usize);
            w.write_u16(ta_len as u16);
            for e in &self.tactical_alerts[..ta_len] {
                e.encode(w);
            }
        }
        if has_flares {
            let af_len = self.artillery_flares.len().min(u16::MAX as usize);
            w.write_u16(af_len as u16);
            for e in &self.artillery_flares[..af_len] {
                e.encode(w);
            }
        }
        if has_cooldown {
            w.write_f32(self.artillery_cooldown_sec.unwrap_or(0.0));
        }
        if has_smoke_cooldown {
            w.write_f32(self.smoke_cooldown_sec.unwrap_or(0.0));
        }
        if has_smoke_clouds {
            let clouds = self.smoke_clouds.as_deref().unwrap_or_default();
            let sc_len = clouds.len().min(u16::MAX as usize);
            w.write_u16(sc_len as u16);
            for c in &clouds[..sc_len] {
                c.encode(w);
            }
        }
        if !self.noises.is_empty() || !self.bazooka_lasers.is_empty() {
            let n_len = self.noises.len().min(u16::MAX as usize);
            w.write_u16(n_len as u16);
            for e in &self.noises[..n_len] {
                e.encode(w);
            }
        }
        if !self.bazooka_lasers.is_empty() {
            let l_len = self.bazooka_lasers.len().min(u16::MAX as usize);
            w.write_u16(l_len as u16);
            for e in &self.bazooka_lasers[..l_len] {
                e.encode(w);
            }
        }
    }

    pub fn decode(r: &mut WireReader<'_>) -> Result<Self, ProtoError> {
        let tick = r.read_u32()?;
        let base_tick = r.read_u32()?;

        let p_len = r.read_u8()? as usize;
        let mut players = Vec::with_capacity(p_len);
        for _ in 0..p_len {
            players.push(PlayerEconomyState::decode(r)?);
        }

        let q_len = r.read_u16()? as usize;
        let mut production_queues = Vec::with_capacity(q_len);
        for _ in 0..q_len {
            production_queues.push(BuildingQueueState::decode(r)?);
        }

        let f_len = r.read_u16()? as usize;
        let mut fow_patch = Vec::with_capacity(f_len);
        for _ in 0..f_len {
            fow_patch.push(FowPatchRun::decode(r)?);
        }

        let uc_len = r.read_u16()? as usize;
        let mut units_created = Vec::with_capacity(uc_len);
        for _ in 0..uc_len {
            units_created.push(QuantizedUnit::decode(r)?);
        }

        let uu_len = r.read_u16()? as usize;
        let mut units_updated = Vec::with_capacity(uu_len);
        for _ in 0..uu_len {
            units_updated.push(UnitDelta::decode(r)?);
        }

        let units_destroyed = r.read_u32_vec(16384)?;

        let bc_len = r.read_u16()? as usize;
        let mut buildings_created = Vec::with_capacity(bc_len);
        for _ in 0..bc_len {
            buildings_created.push(QuantizedBuilding::decode(r)?);
        }

        let bu_len = r.read_u16()? as usize;
        let mut buildings_updated = Vec::with_capacity(bu_len);
        for _ in 0..bu_len {
            buildings_updated.push(BuildingDelta::decode(r)?);
        }

        let buildings_destroyed = r.read_u32_vec(16384)?;

        let sc_len = r.read_u16()? as usize;
        let mut scrap_created = Vec::with_capacity(sc_len);
        for _ in 0..sc_len {
            scrap_created.push(QuantizedScrap::decode(r)?);
        }

        let su_len = r.read_u16()? as usize;
        let mut scrap_updated = Vec::with_capacity(su_len);
        for _ in 0..su_len {
            scrap_updated.push(ScrapDelta::decode(r)?);
        }

        let scrap_destroyed = r.read_u32_vec(16384)?;

        let sf_len = r.read_u16()? as usize;
        let mut shot_fx = Vec::with_capacity(sf_len);
        for _ in 0..sf_len {
            shot_fx.push(ShotFxEvent::decode(r)?);
        }

        let fb_len = r.read_u16()? as usize;
        let mut ballistics = Vec::with_capacity(fb_len);
        for _ in 0..fb_len {
            ballistics.push(FireBallisticEvent::decode(r)?);
        }

        let im_len = r.read_u16()? as usize;
        let mut impacts = Vec::with_capacity(im_len);
        for _ in 0..im_len {
            impacts.push(ImpactEvent::decode(r)?);
        }
        let flattened_crops = TileRun::decode_all(r)?;

        let mut credit_popups = Vec::new();
        if r.remaining() > 0 {
            let cp_len = r.read_u16()? as usize;
            credit_popups.reserve(cp_len);
            for _ in 0..cp_len {
                credit_popups.push(CreditPopupFxEvent::decode(r)?);
            }
        }

        let mut tactical_alerts = Vec::new();
        if r.remaining() > 0 {
            let ta_len = r.read_u16()? as usize;
            tactical_alerts.reserve(ta_len);
            for _ in 0..ta_len {
                tactical_alerts.push(TacticalAlertFxEvent::decode(r)?);
            }
        }

        let mut artillery_flares = Vec::new();
        if r.remaining() > 0 {
            let af_len = r.read_u16()? as usize;
            artillery_flares.reserve(af_len);
            for _ in 0..af_len {
                artillery_flares.push(ArtilleryFlareFxEvent::decode(r)?);
            }
        }

        let artillery_cooldown_sec = if r.remaining() >= 4 {
            Some(r.read_f32()?)
        } else {
            None
        };

        let smoke_cooldown_sec = if r.remaining() >= 4 {
            Some(r.read_f32()?)
        } else {
            None
        };

        let smoke_clouds = if r.remaining() >= 2 {
            let sc_len = r.read_u16()? as usize;
            if sc_len > 256 {
                return Err(ProtoError::LengthLimitExceeded("smoke_clouds", sc_len, 256));
            }
            let mut clouds = Vec::with_capacity(sc_len);
            for _ in 0..sc_len {
                clouds.push(QuantizedSmokeCloud::decode(r)?);
            }
            Some(clouds)
        } else {
            None
        };

        let mut noises = Vec::new();
        if r.remaining() > 0 {
            let n_len = r.read_u16()? as usize;
            noises.reserve(n_len);
            for _ in 0..n_len {
                noises.push(NoiseFxEvent::decode(r)?);
            }
        }

        let mut bazooka_lasers = Vec::new();
        if r.remaining() > 0 {
            let l_len = r.read_u16()? as usize;
            bazooka_lasers.reserve(l_len);
            for _ in 0..l_len {
                bazooka_lasers.push(BazookaLaserFxEvent::decode(r)?);
            }
        }

        Ok(Self {
            tick,
            base_tick,
            players,
            production_queues,
            fow_patch,
            units_created,
            units_updated,
            units_destroyed,
            buildings_created,
            buildings_updated,
            buildings_destroyed,
            scrap_created,
            scrap_updated,
            scrap_destroyed,
            shot_fx,
            ballistics,
            impacts,
            flattened_crops,
            credit_popups,
            tactical_alerts,
            artillery_flares,
            artillery_cooldown_sec,
            smoke_cooldown_sec,
            smoke_clouds,
            noises,
            bazooka_lasers,
        })
    }
}

// ---------------------------------------------------------------------------
// Top-Level ClientMessage & ServerMessage Envelopes
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum ClientMessage {
    PlayerCommand {
        client_seq: u32,
        flags: u8,
        command: NetCommand,
    },
    TeamPing {
        ping_kind: PingKind,
        x: u16,
        z: u16,
    },
    TeamDrawStroke {
        stroke_id: u32,
        points: Vec<(u16, u16)>,
    },
    CameraInterest {
        min_x: u16,
        min_z: u16,
        max_x: u16,
        max_z: u16,
        zoom_level: u16,
    },
    SnapshotAck {
        ack_tick: u32,
    },
    Ping {
        client_time_ms: u64,
    },
    Pong {
        server_time_ms: u64,
    },
    SetSpectatorView {
        team_id: u8,
    },
    LobbyJson {
        json: String,
    },
    /// A skirmish that the client played on its own, encoded by `rts-skirmish`.
    SkirmishReplay {
        recording: Vec<u8>,
    },
}

impl ClientMessage {
    pub fn lobby_json(msg: &crate::lobby_json::ClientLobbyMsg) -> Self {
        Self::LobbyJson {
            json: msg.to_json(),
        }
    }

    /// Converts any `rts_sim::PlayerCommand` into one or more wire [`ClientMessage`] packets,
    /// routing `PlayerCommand::MapPing` to `0x04 TeamPing` and all gameplay commands to
    /// `0x03 PlayerCommand` while incrementing `client_seq`.
    pub fn from_player_command(client_seq: &mut u32, cmd: &rts_sim::PlayerCommand) -> Vec<Self> {
        if let rts_sim::PlayerCommand::MapPing { kind, x, z, .. } = cmd {
            let ping_kind = PingKind::from_u8(*kind as u8).unwrap_or(PingKind::Attack);
            return vec![Self::TeamPing {
                ping_kind,
                x: crate::quant::quantize_coord(*x),
                z: crate::quant::quantize_coord(*z),
            }];
        }
        NetCommand::from_player_command(cmd)
            .into_iter()
            .map(|(flags, command)| {
                let seq = *client_seq;
                *client_seq = client_seq.wrapping_add(1);
                Self::PlayerCommand {
                    client_seq: seq,
                    flags,
                    command,
                }
            })
            .collect()
    }

    pub fn encode(&self) -> Vec<u8> {
        let mut w = WireWriter::with_capacity(64);
        match self {
            Self::PlayerCommand {
                client_seq,
                flags,
                command,
            } => {
                w.write_u8(OP_C_PLAYER_COMMAND);
                w.write_u32(*client_seq);
                w.write_u8(*flags);
                command.encode(&mut w);
            }
            Self::TeamPing { ping_kind, x, z } => {
                w.write_u8(OP_C_TEAM_PING);
                w.write_u8(*ping_kind as u8);
                w.write_u16(*x);
                w.write_u16(*z);
            }
            Self::TeamDrawStroke { stroke_id, points } => {
                w.write_u8(OP_C_TEAM_DRAW_STROKE);
                w.write_u32(*stroke_id);
                let len = points.len().min(64);
                w.write_u8(len as u8);
                for &(x, z) in &points[..len] {
                    w.write_u16(x);
                    w.write_u16(z);
                }
            }
            Self::CameraInterest {
                min_x,
                min_z,
                max_x,
                max_z,
                zoom_level,
            } => {
                w.write_u8(OP_C_CAMERA_INTEREST);
                w.write_u16(*min_x);
                w.write_u16(*min_z);
                w.write_u16(*max_x);
                w.write_u16(*max_z);
                w.write_u16(*zoom_level);
            }
            Self::SnapshotAck { ack_tick } => {
                w.write_u8(OP_C_SNAPSHOT_ACK);
                w.write_u32(*ack_tick);
            }
            Self::Ping { client_time_ms } => {
                w.write_u8(OP_C_PING);
                w.write_u64(*client_time_ms);
            }
            Self::Pong { server_time_ms } => {
                w.write_u8(OP_C_PONG);
                w.write_u64(*server_time_ms);
            }
            Self::SetSpectatorView { team_id } => {
                w.write_u8(OP_C_SET_SPECTATOR_VIEW);
                w.write_u8(*team_id);
            }
            Self::LobbyJson { json } => {
                w.write_u8(OP_C_LOBBY_JSON);
                w.write_blob(json.as_bytes());
            }
            Self::SkirmishReplay { recording } => {
                w.write_u8(OP_C_SKIRMISH_REPLAY);
                w.write_blob(recording);
            }
        }
        w.into_bytes()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let mut r = WireReader::new(bytes);
        let op = r.read_u8()?;
        let msg = match op {
            OP_C_PLAYER_COMMAND => Self::PlayerCommand {
                client_seq: r.read_u32()?,
                flags: r.read_u8()?,
                command: NetCommand::decode(&mut r)?,
            },
            OP_C_TEAM_PING => Self::TeamPing {
                ping_kind: PingKind::from_u8(r.read_u8()?)?,
                x: r.read_u16()?,
                z: r.read_u16()?,
            },
            OP_C_TEAM_DRAW_STROKE => {
                let stroke_id = r.read_u32()?;
                let len = r.read_u8()? as usize;
                if len > 64 {
                    return Err(ProtoError::LengthLimitExceeded("draw_points", len, 64));
                }
                let mut points = Vec::with_capacity(len);
                for _ in 0..len {
                    points.push((r.read_u16()?, r.read_u16()?));
                }
                Self::TeamDrawStroke { stroke_id, points }
            }
            OP_C_CAMERA_INTEREST => Self::CameraInterest {
                min_x: r.read_u16()?,
                min_z: r.read_u16()?,
                max_x: r.read_u16()?,
                max_z: r.read_u16()?,
                zoom_level: r.read_u16()?,
            },
            OP_C_SNAPSHOT_ACK => Self::SnapshotAck {
                ack_tick: r.read_u32()?,
            },
            OP_C_PING => Self::Ping {
                client_time_ms: r.read_u64()?,
            },
            OP_C_PONG => Self::Pong {
                server_time_ms: r.read_u64()?,
            },
            OP_C_SET_SPECTATOR_VIEW => Self::SetSpectatorView {
                team_id: r.read_u8()?,
            },
            OP_C_LOBBY_JSON => {
                let bytes = r.read_blob(crate::lobby_json::MAX_LOBBY_JSON_BYTES)?;
                let json = String::from_utf8(bytes).map_err(|_| ProtoError::InvalidUtf8)?;
                Self::LobbyJson { json }
            }
            OP_C_SKIRMISH_REPLAY => Self::SkirmishReplay {
                recording: r.read_blob(MAX_SKIRMISH_RECORDING_BYTES)?,
            },
            other => return Err(ProtoError::InvalidOpcode(other)),
        };
        r.ensure_eof()?;
        Ok(msg)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum ServerMessage {
    MatchStart {
        map_seed: u64,
        map_width: u16,
        map_height: u16,
        tick_hz: u16,
        your_player_id: u8,
        your_team_id: u8,
        is_spectator: bool,
        reconnect_token: u64,
        unit_cap: u16,
        roster: Vec<PlayerRosterEntry>,
        /// Number of teams in the match (`2..=MAX_TEAMS`).
        team_count: u8,
        map: MapId,
        /// `MapLayout::encode`d layout that the client builds its terrain from.
        layout: Vec<u8>,
        /// `MapLayout::tile_hash` of the server's terrain, to notice a client that built another map.
        tile_hash: u64,
    },
    FullBaselineSnapshot(Box<FullBaselineSnapshot>),
    DeltaSnapshot(Box<DeltaSnapshot>),
    TeamPingBroadcast {
        sender_player_id: u8,
        team_id: u8,
        ping_kind: PingKind,
        x: u16,
        z: u16,
        tick: u32,
    },
    TeamDrawBroadcast {
        sender_player_id: u8,
        team_id: u8,
        stroke_id: u32,
        tick: u32,
        points: Vec<(u16, u16)>,
    },
    MatchEnded {
        tick: u32,
        winning_team: u8,
        reason: MatchEndReason,
        stats: Vec<PlayerMatchStats>,
    },
    Pong {
        client_time_ms: u64,
        server_tick: u32,
    },
    Ping {
        server_time_ms: u64,
    },
    LobbyJson {
        json: String,
    },
    /// What a bot thinks, in a few words. Goes to everybody in the match.
    BotThought {
        player_id: u8,
        /// Its plan or situation just changed, as opposed to an idle musing.
        is_shift: bool,
        tick: u32,
        text: String,
    },
    Error {
        code: ErrorCode,
        message: String,
    },
}

impl ServerMessage {
    pub fn lobby_json(msg: &crate::lobby_json::ServerLobbyMsg) -> Self {
        Self::LobbyJson {
            json: msg.to_json(),
        }
    }

    pub fn encode(&self) -> Vec<u8> {
        let mut w = WireWriter::with_capacity(256);
        match self {
            Self::MatchStart {
                map_seed,
                map_width,
                map_height,
                tick_hz,
                your_player_id,
                your_team_id,
                is_spectator,
                reconnect_token,
                unit_cap,
                roster,
                team_count,
                map,
                layout,
                tile_hash,
            } => {
                w.write_u8(OP_S_MATCH_START);
                w.write_u64(*map_seed);
                w.write_u16(*map_width);
                w.write_u16(*map_height);
                w.write_u16(*tick_hz);
                w.write_u8(*your_player_id);
                w.write_u8(*your_team_id);
                w.write_bool(*is_spectator);
                w.write_u64(*reconnect_token);
                w.write_u16(*unit_cap);
                let len = roster.len().min(u8::MAX as usize);
                w.write_u8(len as u8);
                for entry in &roster[..len] {
                    entry.encode(&mut w);
                }
                w.write_u8((*team_count).clamp(2, rts_sim::MAX_TEAMS as u8));
                w.write_short_str(map.id());
                w.write_blob(layout);
                w.write_u64(*tile_hash);
            }
            Self::FullBaselineSnapshot(snap) => {
                w.write_u8(OP_S_FULL_BASELINE);
                snap.encode(&mut w);
            }
            Self::DeltaSnapshot(delta) => {
                w.write_u8(OP_S_DELTA_SNAPSHOT);
                delta.encode(&mut w);
            }
            Self::TeamPingBroadcast {
                sender_player_id,
                team_id,
                ping_kind,
                x,
                z,
                tick,
            } => {
                w.write_u8(OP_S_TEAM_PING);
                w.write_u8(*sender_player_id);
                w.write_u8(*team_id);
                w.write_u8(*ping_kind as u8);
                w.write_u16(*x);
                w.write_u16(*z);
                w.write_u32(*tick);
            }
            Self::TeamDrawBroadcast {
                sender_player_id,
                team_id,
                stroke_id,
                tick,
                points,
            } => {
                w.write_u8(OP_S_TEAM_DRAW);
                w.write_u8(*sender_player_id);
                w.write_u8(*team_id);
                w.write_u32(*stroke_id);
                w.write_u32(*tick);
                let len = points.len().min(64);
                w.write_u8(len as u8);
                for &(x, z) in &points[..len] {
                    w.write_u16(x);
                    w.write_u16(z);
                }
            }
            Self::MatchEnded {
                tick,
                winning_team,
                reason,
                stats,
            } => {
                w.write_u8(OP_S_MATCH_ENDED);
                w.write_u32(*tick);
                w.write_u8(*winning_team);
                w.write_u8(*reason as u8);
                let len = stats.len().min(u8::MAX as usize);
                w.write_u8(len as u8);
                for st in &stats[..len] {
                    st.encode(&mut w);
                }
            }
            Self::Pong {
                client_time_ms,
                server_tick,
            } => {
                w.write_u8(OP_S_PONG);
                w.write_u64(*client_time_ms);
                w.write_u32(*server_tick);
            }
            Self::Ping { server_time_ms } => {
                w.write_u8(OP_S_PING);
                w.write_u64(*server_time_ms);
            }
            Self::LobbyJson { json } => {
                w.write_u8(OP_S_LOBBY_JSON);
                w.write_blob(json.as_bytes());
            }
            Self::BotThought {
                player_id,
                is_shift,
                tick,
                text,
            } => {
                w.write_u8(OP_S_BOT_THOUGHT);
                w.write_u8(*player_id);
                w.write_u8(u8::from(*is_shift));
                w.write_u32(*tick);
                w.write_msg_str(text);
            }
            Self::Error { code, message } => {
                w.write_u8(OP_S_ERROR);
                w.write_u8(*code as u8);
                w.write_msg_str(message);
            }
        }
        w.into_bytes()
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, ProtoError> {
        let mut r = WireReader::new(bytes);
        let op = r.read_u8()?;
        let msg = match op {
            OP_S_MATCH_START => {
                let map_seed = r.read_u64()?;
                let map_width = r.read_u16()?;
                let map_height = r.read_u16()?;
                let tick_hz = r.read_u16()?;
                let your_player_id = r.read_u8()?;
                let your_team_id = r.read_u8()?;
                let is_spectator = r.read_bool()?;
                let reconnect_token = r.read_u64()?;
                let unit_cap = r.read_u16()?;
                let len = r.read_u8()? as usize;
                let mut roster = Vec::with_capacity(len);
                for _ in 0..len {
                    roster.push(PlayerRosterEntry::decode(&mut r)?);
                }
                let team_count = r.read_u8()?.clamp(2, rts_sim::MAX_TEAMS as u8);
                let map = r.read_map_id()?;
                let layout = r.read_blob(rts_sim::map_layout::MAX_LAYOUT_BYTES)?;
                let tile_hash = r.read_u64()?;
                Self::MatchStart {
                    map_seed,
                    map_width,
                    map_height,
                    tick_hz,
                    your_player_id,
                    your_team_id,
                    is_spectator,
                    reconnect_token,
                    unit_cap,
                    roster,
                    team_count,
                    map,
                    layout,
                    tile_hash,
                }
            }
            OP_S_FULL_BASELINE => {
                Self::FullBaselineSnapshot(Box::new(FullBaselineSnapshot::decode(&mut r)?))
            }
            OP_S_DELTA_SNAPSHOT => Self::DeltaSnapshot(Box::new(DeltaSnapshot::decode(&mut r)?)),
            OP_S_TEAM_PING => Self::TeamPingBroadcast {
                sender_player_id: r.read_u8()?,
                team_id: r.read_u8()?,
                ping_kind: PingKind::from_u8(r.read_u8()?)?,
                x: r.read_u16()?,
                z: r.read_u16()?,
                tick: r.read_u32()?,
            },
            OP_S_TEAM_DRAW => {
                let sender_player_id = r.read_u8()?;
                let team_id = r.read_u8()?;
                let stroke_id = r.read_u32()?;
                let tick = r.read_u32()?;
                let len = r.read_u8()? as usize;
                if len > 64 {
                    return Err(ProtoError::LengthLimitExceeded("draw_points", len, 64));
                }
                let mut points = Vec::with_capacity(len);
                for _ in 0..len {
                    points.push((r.read_u16()?, r.read_u16()?));
                }
                Self::TeamDrawBroadcast {
                    sender_player_id,
                    team_id,
                    stroke_id,
                    tick,
                    points,
                }
            }
            OP_S_MATCH_ENDED => {
                let tick = r.read_u32()?;
                let winning_team = r.read_u8()?;
                let reason = MatchEndReason::from_u8(r.read_u8()?)?;
                let len = r.read_u8()? as usize;
                let mut stats = Vec::with_capacity(len);
                for _ in 0..len {
                    stats.push(PlayerMatchStats::decode(&mut r)?);
                }
                Self::MatchEnded {
                    tick,
                    winning_team,
                    reason,
                    stats,
                }
            }
            OP_S_PONG => Self::Pong {
                client_time_ms: r.read_u64()?,
                server_tick: r.read_u32()?,
            },
            OP_S_PING => Self::Ping {
                server_time_ms: r.read_u64()?,
            },
            OP_S_LOBBY_JSON => {
                let bytes = r.read_blob(crate::lobby_json::MAX_LOBBY_JSON_BYTES)?;
                let json = String::from_utf8(bytes).map_err(|_| ProtoError::InvalidUtf8)?;
                Self::LobbyJson { json }
            }
            OP_S_BOT_THOUGHT => Self::BotThought {
                player_id: r.read_u8()?,
                is_shift: r.read_u8()? != 0,
                tick: r.read_u32()?,
                text: r.read_msg_str()?,
            },
            OP_S_ERROR => Self::Error {
                code: ErrorCode::from_u8(r.read_u8()?)?,
                message: r.read_msg_str()?,
            },
            other => return Err(ProtoError::InvalidOpcode(other)),
        };
        r.ensure_eof()?;
        Ok(msg)
    }
}
