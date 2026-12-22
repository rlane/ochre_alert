//! Zero-copy Render Snapshot, HUD Telemetry, FX Events, and SPSC Command Ring Buffer ABI (v2).
//!
//! Layout matches `/home/rlane/rts/docs/WASM_BRIDGE_ABI.md` byte-for-byte.
//! All v1 record layouts (`SnapshotHeader`, `UnitRenderRecord`, `BuildingRenderRecord`,
//! `ScrapRenderRecord`, `ProjectileRenderRecord`, `CommandRingHeader`, `CommandRecord`)
//! are preserved verbatim; v2 adds `PlayerHudBuffer`, `FxEventRecord`, and opcodes `14..=23`.

use std::sync::atomic::{AtomicU32, Ordering};

use crate::sim::World;
use crate::types::{
    MatchStatus, ARTILLERY_COST, MAX_SMOKE_CLOUDS as TYPES_MAX_SMOKE_CLOUDS, NEUTRAL_ID,
    PARALLEL_ENABLED, SIM_FLAG_DEMO_WORLD, SIM_FLAG_MATCH_OVER, SIM_FLAG_PARALLEL,
    SIM_FLAG_PAUSED, SIM_TICK_DT,
};

// ---------------------------------------------------------------------------
// ABI Constants & Strides (32-bit words)
// ---------------------------------------------------------------------------

pub const ABI_VERSION: u32 = 2;

pub const SNAPSHOT_HEADER_WORDS: usize = 16;
pub const UNIT_STRIDE_WORDS: usize = 12;
pub const BUILDING_STRIDE_WORDS: usize = 8;
pub const SCRAP_STRIDE_WORDS: usize = 6;
pub const PROJECTILE_STRIDE_WORDS: usize = 8;
pub const PLAYER_HUD_WORDS: usize = 20;
pub const FX_EVENT_STRIDE_WORDS: usize = 8;
pub const MAX_SMOKE_CLOUDS: usize = TYPES_MAX_SMOKE_CLOUDS;
pub const SMOKE_CLOUD_STRIDE_WORDS: usize = 4;

pub const COMMAND_RING_HEADER_WORDS: usize = 4;
pub const COMMAND_STRIDE_WORDS: usize = 8;

pub const DEFAULT_MAX_UNITS: usize = 4096;
pub const DEFAULT_MAX_BUILDINGS: usize = 1024;
pub const DEFAULT_MAX_SCRAP: usize = 2048;
pub const DEFAULT_MAX_PROJECTILES: usize = 2048;
pub const DEFAULT_MAX_FX_EVENTS: usize = 512;
pub const DEFAULT_COMMAND_RING_CAPACITY: usize = 1024;

// SnapshotHeader word indices (16 words = 64 B)
pub const HDR_ABI_VERSION: usize = 0;
pub const HDR_TICK: usize = 1;
pub const HDR_SIM_TIME_SEC: usize = 2;
pub const HDR_TICK_DT_SEC: usize = 3;
pub const HDR_MAP_WIDTH: usize = 4;
pub const HDR_MAP_HEIGHT: usize = 5;
pub const HDR_UNIT_COUNT: usize = 6;
pub const HDR_BUILDING_COUNT: usize = 7;
pub const HDR_SCRAP_COUNT: usize = 8;
pub const HDR_PROJECTILE_COUNT: usize = 9;
pub const HDR_MAX_UNITS: usize = 10;
pub const HDR_MAX_BUILDINGS: usize = 11;
pub const HDR_MAX_SCRAP: usize = 12;
pub const HDR_MAX_PROJECTILES: usize = 13;
pub const HDR_LAST_TICK_MS: usize = 14;
pub const HDR_SIM_FLAGS: usize = 15;

// UnitRenderRecord word offsets (12 words = 48 B)
pub const UNIT_POS_X: usize = 0;
pub const UNIT_POS_Y: usize = 1;
pub const UNIT_POS_Z: usize = 2;
pub const UNIT_VEL_X: usize = 3;
pub const UNIT_VEL_Z: usize = 4;
pub const UNIT_HULL_HEADING: usize = 5;
pub const UNIT_TURRET_HEADING: usize = 6;
pub const UNIT_HP_RATIO: usize = 7;
pub const UNIT_ENTITY_ID: usize = 8;
pub const UNIT_META_PACKED: usize = 9;
pub const UNIT_FLAGS: usize = 10;
pub const UNIT_HP_PACKED: usize = 11;

// BuildingRenderRecord word offsets (8 words = 32 B)
pub const BLDG_POS_X: usize = 0;
pub const BLDG_POS_Y: usize = 1;
pub const BLDG_POS_Z: usize = 2;
pub const BLDG_HP_RATIO: usize = 3;
pub const BLDG_BUILD_PROGRESS: usize = 4;
pub const BLDG_ENTITY_ID: usize = 5;
pub const BLDG_META_PACKED: usize = 6;
pub const BLDG_FLAGS_SIZE: usize = 7;

// ScrapRenderRecord word offsets (6 words = 24 B)
pub const SCRAP_POS_X: usize = 0;
pub const SCRAP_POS_Y: usize = 1;
pub const SCRAP_POS_Z: usize = 2;
pub const SCRAP_ROTATION: usize = 3;
pub const SCRAP_ENTITY_ID: usize = 4;
pub const SCRAP_VALUE_PACKED: usize = 5;

// ProjectileRenderRecord word offsets (8 words = 32 B)
pub const PROJ_POS_X: usize = 0;
pub const PROJ_POS_Y: usize = 1;
pub const PROJ_POS_Z: usize = 2;
pub const PROJ_PREV_X: usize = 3;
pub const PROJ_PREV_Y: usize = 4;
pub const PROJ_PREV_Z: usize = 5;
pub const PROJ_META_PACKED: usize = 6;
pub const PROJ_AGE_SEC: usize = 7;

// PlayerHudBuffer word offsets (20 words = 80 B, ABI v2; words 0..15 preserved byte-for-byte)
pub const HUD_LOCAL_PLAYER_ID: usize = 0;
pub const HUD_LOCAL_TEAM_ID: usize = 1;
pub const HUD_CREDITS: usize = 2;
pub const HUD_INCOME_PER_SEC: usize = 3;
pub const HUD_UNIT_COUNT: usize = 4;
pub const HUD_UNIT_CAP: usize = 5;
pub const HUD_MATCH_STATUS: usize = 6; // 0=InProgress, 1=Victory, 2=Defeat, 3=Draw
pub const HUD_WINNING_TEAM: usize = 7; // 255 if none
pub const HUD_ENG_RESPAWN_SEC: usize = 8;
pub const HUD_SEL_BLDG_ID: usize = 9;
pub const HUD_SEL_BLDG_QUEUE_LEN: usize = 10;
pub const HUD_SEL_BLDG_PROGRESS: usize = 11;
pub const HUD_SEL_BLDG_QUEUE_PACKED0: usize = 12;
pub const HUD_SEL_BLDG_QUEUE_PACKED1: usize = 13;
pub const HUD_FX_EVENT_COUNT: usize = 14;
pub const HUD_MAX_FX_EVENTS: usize = 15;
pub const HUD_ARTILLERY_COOLDOWN_SEC: usize = 16; // f32 remaining cooldown (0.0 when ready)
pub const HUD_ARTILLERY_COST: usize = 17; // u32 (1000)
pub const HUD_SMOKE_COOLDOWN_SEC: usize = 18; // f32 remaining Smoke Barrage cooldown (0.0 when ready)
pub const HUD_SMOKE_CLOUD_COUNT: usize = 19; // u32 active smoke cloud count (0..=64)

// SmokeCloudRenderRecord word offsets (4 f32 words = 16 B, ABI v2)
pub const SMOKE_POS_X: usize = 0;
pub const SMOKE_POS_Z: usize = 1;
pub const SMOKE_RADIUS: usize = 2;
pub const SMOKE_REMAINING_SEC: usize = 3;

// FxEventRecord word offsets (8 words = 32 B, ABI v2)
pub const FX_POS_X: usize = 0;
pub const FX_POS_Y: usize = 1;
pub const FX_POS_Z: usize = 2;
pub const FX_END_X: usize = 3;
pub const FX_END_Y: usize = 4;
pub const FX_END_Z: usize = 5;
pub const FX_META_PACKED: usize = 6; // fx_kind | (proj_kind << 8) | (team_id << 16)
pub const FX_SCALE_OR_AGE: usize = 7;

pub const FX_KIND_SHOT_TRACER: u8 = 0;
pub const FX_KIND_IMPACT_EXPLOSION: u8 = 1;
pub const FX_KIND_BUILDING_COLLAPSE: u8 = 2;
pub const FX_KIND_ORDNANCE_LAUNCH: u8 = 3;
pub const FX_KIND_UNIT_DEATH: u8 = 4;
pub const FX_KIND_CREDIT_POPUP: u8 = 5;
pub const FX_KIND_TACTICAL_ALERT: u8 = 6;
pub const FX_KIND_ARTILLERY_FLARE: u8 = 7;
pub const FX_KIND_MAP_PING: u8 = 8;

// CommandRingHeader word offsets
pub const RING_WRITE_IDX: usize = 0;
pub const RING_READ_IDX: usize = 1;
pub const RING_CAPACITY: usize = 2;
pub const RING_STRIDE_WORDS: usize = 3;

// Command flags (upper 16 bits of word [1])
pub const CMD_FLAG_SHIFT_QUEUE: u16 = 0x0001;
pub const CMD_FLAG_ADDITIVE: u16 = 0x0002;
pub const CMD_FLAG_SUBTRACTIVE: u16 = 0x0004;
pub const CMD_FLAG_FORMATION: u16 = 0x0008;

/// Command opcodes matching `docs/WASM_BRIDGE_ABI.md` Section 4.2 (v1 `0..=13` + v2 `14..=23`).
#[repr(u32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CommandType {
    Noop = 0,
    Move = 1,
    // Opcode 2 (legacy AttackMove) maps directly to Move (unified fire-while-moving)
    Stop = 3,
    ToggleFortify = 4,
    SelectBox = 5,
    SelectEntity = 6,
    ClearSelection = 7,
    BuildStructure = 8,
    QueueUnit = 9,
    ReturnToHelipad = 10,
    SetCameraBounds = 11,
    SetSimPaused = 12,
    ResetDemo = 13,
    // ABI v2 gameplay commands
    AttackEntity = 14,
    Garrison = 15,
    Ungarrison = 16,
    RepairOrAssist = 17,
    CollectScrap = 18,
    SetEngineerAuto = 19,
    CancelQueue = 20,
    SetRally = 21,
    StartSkirmish = 22,
    SelectBuilding = 23,
    // ABI v2 gameplay extensions (100% backwards-compatible)
    HoldFire = 24,
    RepairUnit = 25,
    RepairAtBuilding = 26,
    EjectDocked = 27,
    ArtilleryCall = 28,
    SmokeCall = 29,
    MapPing = 30,
}

impl CommandType {
    #[inline]
    pub fn from_u32(v: u32) -> Self {
        match v {
            1 | 2 => Self::Move,
            3 => Self::Stop,
            4 => Self::ToggleFortify,
            5 => Self::SelectBox,
            6 => Self::SelectEntity,
            7 => Self::ClearSelection,
            8 => Self::BuildStructure,
            9 => Self::QueueUnit,
            10 => Self::ReturnToHelipad,
            11 => Self::SetCameraBounds,
            12 => Self::SetSimPaused,
            13 => Self::ResetDemo,
            14 => Self::AttackEntity,
            15 => Self::Garrison,
            16 => Self::Ungarrison,
            17 => Self::RepairOrAssist,
            18 => Self::CollectScrap,
            19 => Self::SetEngineerAuto,
            20 => Self::CancelQueue,
            21 => Self::SetRally,
            22 => Self::StartSkirmish,
            23 => Self::SelectBuilding,
            24 => Self::HoldFire,
            25 => Self::RepairUnit,
            26 => Self::RepairAtBuilding,
            27 => Self::EjectDocked,
            28 => Self::ArtilleryCall,
            29 => Self::SmokeCall,
            30 => Self::MapPing,
            _ => Self::Noop,
        }
    }
}

/// Decoded inbound command record (32 bytes / 8 words on the wire).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SimCommand {
    pub cmd_type: CommandType,
    pub player_id: u8,
    pub team_id: u8,
    pub flags: u16,
    pub target_entity_id: u32,
    pub param0: u32,
    pub arg0: f32,
    pub arg1: f32,
    pub arg2: f32,
    pub arg3: f32,
}

impl SimCommand {
    #[inline]
    pub fn encode_words(&self) -> [u32; COMMAND_STRIDE_WORDS] {
        let sender_flags = (self.player_id as u32)
            | ((self.team_id as u32) << 8)
            | ((self.flags as u32) << 16);
        [
            self.cmd_type as u32,
            sender_flags,
            self.target_entity_id,
            self.param0,
            self.arg0.to_bits(),
            self.arg1.to_bits(),
            self.arg2.to_bits(),
            self.arg3.to_bits(),
        ]
    }

    #[inline]
    pub fn decode_words(w: [u32; COMMAND_STRIDE_WORDS]) -> Self {
        let sender_flags = w[1];
        Self {
            cmd_type: CommandType::from_u32(w[0]),
            player_id: (sender_flags & 0xFF) as u8,
            team_id: ((sender_flags >> 8) & 0xFF) as u8,
            flags: ((sender_flags >> 16) & 0xFFFF) as u16,
            target_entity_id: w[2],
            param0: w[3],
            arg0: f32::from_bits(w[4]),
            arg1: f32::from_bits(w[5]),
            arg2: f32::from_bits(w[6]),
            arg3: f32::from_bits(w[7]),
        }
    }
}

/// Lock-free Single-Producer Single-Consumer (SPSC) command ring buffer.
pub struct CommandRingBuffer {
    header: Box<[AtomicU32; COMMAND_RING_HEADER_WORDS]>,
    data: Box<[AtomicU32]>,
    capacity: u32,
    mask: u32,
}

impl CommandRingBuffer {
    pub fn new(capacity: usize) -> Self {
        let cap = capacity.max(16).next_power_of_two() as u32;
        let header = Box::new([
            AtomicU32::new(0),
            AtomicU32::new(0),
            AtomicU32::new(cap),
            AtomicU32::new(COMMAND_STRIDE_WORDS as u32),
        ]);
        let total_words = (cap as usize) * COMMAND_STRIDE_WORDS;
        let mut data_vec = Vec::with_capacity(total_words);
        for _ in 0..total_words {
            data_vec.push(AtomicU32::new(0));
        }
        Self {
            header,
            data: data_vec.into_boxed_slice(),
            capacity: cap,
            mask: cap - 1,
        }
    }

    #[inline]
    pub fn header_ptr(&self) -> *const u32 {
        self.header.as_ptr() as *const u32
    }

    #[inline]
    pub fn data_ptr(&self) -> *const u32 {
        self.data.as_ptr() as *const u32
    }

    #[inline]
    pub fn capacity(&self) -> u32 {
        self.capacity
    }

    pub fn push(&self, cmd: &SimCommand) -> bool {
        let write = self.header[RING_WRITE_IDX].load(Ordering::Relaxed);
        let read = self.header[RING_READ_IDX].load(Ordering::Acquire);
        if write.wrapping_sub(read) >= self.capacity {
            return false;
        }
        let slot = (write & self.mask) as usize;
        let base = slot * COMMAND_STRIDE_WORDS;
        let words = cmd.encode_words();
        for (offset, &word) in words.iter().enumerate() {
            self.data[base + offset].store(word, Ordering::Relaxed);
        }
        self.header[RING_WRITE_IDX].store(write.wrapping_add(1), Ordering::Release);
        true
    }

    pub fn pop(&self) -> Option<SimCommand> {
        let read = self.header[RING_READ_IDX].load(Ordering::Relaxed);
        let write = self.header[RING_WRITE_IDX].load(Ordering::Acquire);
        if read == write {
            return None;
        }
        let slot = (read & self.mask) as usize;
        let base = slot * COMMAND_STRIDE_WORDS;
        let mut words = [0u32; COMMAND_STRIDE_WORDS];
        for (offset, dst) in words.iter_mut().enumerate() {
            *dst = self.data[base + offset].load(Ordering::Relaxed);
        }
        self.header[RING_READ_IDX].store(read.wrapping_add(1), Ordering::Release);
        Some(SimCommand::decode_words(words))
    }
}

/// Flat contiguous snapshot buffers matching `docs/WASM_BRIDGE_ABI.md` (v2).
pub struct RenderSnapshotBuffer {
    pub max_units: usize,
    pub max_buildings: usize,
    pub max_scrap: usize,
    pub max_projectiles: usize,
    pub max_fx_events: usize,

    pub header: Vec<u32>,
    pub units: Vec<u32>,
    pub buildings: Vec<u32>,
    pub scrap: Vec<u32>,
    pub projectiles: Vec<u32>,
    pub hud: Vec<u32>,
    pub fx_events: Vec<u32>,
    pub smoke_clouds: Vec<u32>,
}

impl RenderSnapshotBuffer {
    pub fn new(
        max_units: usize,
        max_buildings: usize,
        max_scrap: usize,
        max_projectiles: usize,
    ) -> Self {
        Self {
            max_units,
            max_buildings,
            max_scrap,
            max_projectiles,
            max_fx_events: DEFAULT_MAX_FX_EVENTS,
            header: vec![0u32; SNAPSHOT_HEADER_WORDS],
            units: vec![0u32; max_units * UNIT_STRIDE_WORDS],
            buildings: vec![0u32; max_buildings * BUILDING_STRIDE_WORDS],
            scrap: vec![0u32; max_scrap * SCRAP_STRIDE_WORDS],
            projectiles: vec![0u32; max_projectiles * PROJECTILE_STRIDE_WORDS],
            hud: vec![0u32; PLAYER_HUD_WORDS],
            fx_events: vec![0u32; DEFAULT_MAX_FX_EVENTS * FX_EVENT_STRIDE_WORDS],
            smoke_clouds: vec![0u32; MAX_SMOKE_CLOUDS * SMOKE_CLOUD_STRIDE_WORDS],
        }
    }

    /// Serializes the current [`World`] into flat typed-array words with zero heap allocation.
    /// In match mode, units and scrap are automatically filtered by `world.local_team_id`'s FoW.
    pub fn write_from_world(&mut self, world: &World, last_tick_ms: f32) {
        let viewer_team = if world.demo_mode {
            NEUTRAL_ID
        } else {
            world.local_team_id
        };

        // 1. Units (12 words = 48 B) — FoW-filtered for local team in match mode
        let u = &world.units;
        let mut unit_out = 0usize;
        for i in 0..u.len() {
            if unit_out >= self.max_units {
                break;
            }
            if !world.demo_mode && !world.is_unit_visible_to_team(i, viewer_team) {
                continue;
            }
            let base = unit_out * UNIT_STRIDE_WORDS;
            let max_hp = u.max_hp[i].max(1.0);
            let hp = u.hp[i].clamp(0.0, max_hp);
            let hp_ratio = hp / max_hp;
            let hp_u16 = (hp.round() as u32).min(u16::MAX as u32);
            let max_hp_u16 = (max_hp.round() as u32).min(u16::MAX as u32);

            let aux_byte = if u.kind[i] == crate::types::UnitKind::Infantry as u8 {
                let flags = u.flags[i];
                let prog = if (flags & crate::types::UNIT_FLAG_FORTIFYING) != 0 {
                    if u.fortify_target[i] == 1 {
                        (1.0 - u.fortify_timer[i] / crate::types::FORTIFY_DIG_IN_SEC).clamp(0.0, 1.0)
                    } else {
                        (u.fortify_timer[i] / crate::types::FORTIFY_PACK_UP_SEC).clamp(0.0, 1.0)
                    }
                } else if (flags & crate::types::UNIT_FLAG_FORTIFIED) != 0 {
                    1.0
                } else {
                    0.0
                };
                (prog * 255.0).round() as u8
            } else {
                u.rocket_count[i]
            };

            let meta_packed = (u.kind[i] as u32)
                | ((u.team[i] as u32) << 8)
                | ((u.owner[i] as u32) << 16)
                | ((aux_byte as u32) << 24);
            let hp_packed = hp_u16 | (max_hp_u16 << 16);

            self.units[base + UNIT_POS_X] = u.pos_x[i].to_bits();
            self.units[base + UNIT_POS_Y] = u.pos_y[i].to_bits();
            self.units[base + UNIT_POS_Z] = u.pos_z[i].to_bits();
            self.units[base + UNIT_VEL_X] = u.vel_x[i].to_bits();
            self.units[base + UNIT_VEL_Z] = u.vel_z[i].to_bits();
            self.units[base + UNIT_HULL_HEADING] = u.hull_heading[i].to_bits();
            self.units[base + UNIT_TURRET_HEADING] = u.turret_heading[i].to_bits();
            self.units[base + UNIT_HP_RATIO] = hp_ratio.to_bits();
            self.units[base + UNIT_ENTITY_ID] = u.ids[i];
            self.units[base + UNIT_META_PACKED] = meta_packed;
            let mut unit_flags =
                u.flags[i] & !(crate::types::UNIT_FLAG_AUTO_REPAIR | crate::types::UNIT_FLAG_AUTO_SCRAP);
            if u.auto_repair[i] != 0 {
                unit_flags |= crate::types::UNIT_FLAG_AUTO_REPAIR;
            }
            if u.auto_reclaim[i] != 0 {
                unit_flags |= crate::types::UNIT_FLAG_AUTO_SCRAP;
            }
            self.units[base + UNIT_FLAGS] = unit_flags;
            self.units[base + UNIT_HP_PACKED] = hp_packed;
            unit_out += 1;
        }

        // 2. Buildings (8 words = 32 B)
        let b = &world.buildings;
        let mut bldg_out = 0usize;
        for i in 0..b.len() {
            if bldg_out >= self.max_buildings {
                break;
            }
            if !world.demo_mode && !world.is_building_visible_to_team(i, viewer_team) {
                continue;
            }
            let base = bldg_out * BUILDING_STRIDE_WORDS;
            let bkind = crate::types::BuildingKind::from_u8(b.kind[i])
                .unwrap_or(crate::types::BuildingKind::Barracks);
            let (hp_ratio, pub_progress, aux_byte, visible_team, visible_owner, pub_flags) =
                if bkind.is_oil_derrick() {
                    let cap_visible = world.demo_mode
                        || viewer_team == NEUTRAL_ID
                        || b.team[i] == viewer_team
                        || world
                            .fow
                            .is_live_visible(viewer_team, b.pos_x[i], b.pos_z[i]);
                    let cap_team = b.capture_team.get(i).copied().unwrap_or(NEUTRAL_ID);
                    let cap_prog = b.capture_progress.get(i).copied().unwrap_or(0.0);
                    let active_cap = cap_visible && cap_team != NEUTRAL_ID && cap_prog > 0.0;
                    let mut fl = b.flags[i] & !crate::types::BLDG_FLAG_CAPTURING;
                    if active_cap {
                        fl |= crate::types::BLDG_FLAG_CAPTURING;
                        (
                            1.0_f32,
                            cap_prog.clamp(0.0, 1.0),
                            cap_team,
                            b.team[i],
                            b.owner[i],
                            fl,
                        )
                    } else {
                        (1.0_f32, 1.0_f32, NEUTRAL_ID, b.team[i], b.owner[i], fl)
                    }
                } else if bkind.is_production() {
                    let max_hp = b.max_hp[i].max(1.0);
                    let hp_r = (b.hp[i] / max_hp).clamp(0.0, 1.0);
                    let prod_visible = world.demo_mode
                        || viewer_team == NEUTRAL_ID
                        || b.team[i] == viewer_team;
                    let under_construction =
                        (b.flags[i] & crate::types::BLDG_FLAG_UNDER_CONSTRUCTION) != 0;
                    let producing = (b.flags[i] & crate::types::BLDG_FLAG_PRODUCING) != 0;
                    let mut fl = b.flags[i]
                        & !(crate::types::BLDG_FLAG_PRODUCING
                            | crate::types::BLDG_FLAG_RELOADING_HELI
                            | crate::types::BLDG_FLAG_REPAIRING_UNIT);
                    let mut prod_byte = 0u8;
                    let mut pub_prog = b.build_progress[i];

                    if prod_visible && !under_construction {
                        if producing && !b.queue[i].items.is_empty() {
                            let build_time = b.queue[i].items[0].build_time_sec().max(0.1);
                            let ratio = (b.queue[i].progress_sec / build_time).clamp(0.0, 1.0);
                            prod_byte = (ratio * 255.0).round() as u8;
                            fl |= crate::types::BLDG_FLAG_PRODUCING;
                        }
                        let svc_uid = b.reloading_heli_id[i];
                        if svc_uid != 0 {
                            if let Some(di) = world.units.index_of(svc_uid) {
                                let d_hp_r = (world.units.hp[di] / world.units.max_hp[di].max(1.0))
                                    .clamp(0.0, 1.0);
                                let needs_hp = world.units.hp[di] < world.units.max_hp[di] - 0.5;
                                if bkind == crate::types::BuildingKind::Factory {
                                    fl |= crate::types::BLDG_FLAG_REPAIRING_UNIT;
                                    pub_prog = d_hp_r;
                                } else if bkind == crate::types::BuildingKind::Helipad {
                                    fl |= crate::types::BLDG_FLAG_RELOADING_HELI;
                                    if needs_hp {
                                        fl |= crate::types::BLDG_FLAG_REPAIRING_UNIT;
                                    }
                                    let needs_rockets = world.units.rocket_count[di]
                                        < crate::types::HELI_MAX_ROCKETS;
                                    let rel_p = (world.units.reload_progress[di]
                                        / crate::types::HELIPAD_RELOAD_SEC)
                                        .clamp(0.0, 1.0);
                                    pub_prog = match (needs_hp, needs_rockets) {
                                        (true, true) => d_hp_r.min(rel_p),
                                        (true, false) => d_hp_r,
                                        (false, true) => rel_p,
                                        (false, false) => 1.0,
                                    };
                                }
                            }
                        } else if (b.flags[i] & crate::types::BLDG_FLAG_RELOADING_HELI) != 0 {
                            // Preserve demo-mode visual helipad indicator flag
                            fl |= crate::types::BLDG_FLAG_RELOADING_HELI;
                        }
                    }

                    (hp_r, pub_prog, prod_byte, b.team[i], b.owner[i], fl)
                } else {
                    let max_hp = b.max_hp[i].max(1.0);
                    let hp_r = (b.hp[i] / max_hp).clamp(0.0, 1.0);
                    // #27: Civilian Building garrison visibility in live Visible (non-FoW) tiles
                    // and sticky last-seen retention in Explored (Shroud) FoW (zero live leaks!).
                    let (live_garr, live_team, live_owner) = if b.garrison_count[i] == 0 {
                        (0u8, NEUTRAL_ID, NEUTRAL_ID)
                    } else {
                        let (occ_team, occ_owner) = world
                            .building_garrison_occupant(i)
                            .unwrap_or((b.team[i], b.owner[i]));
                        (b.garrison_count[i], occ_team, occ_owner)
                    };
                    let (garrison_visible, vis_team, vis_owner, vis_flags) = if world.demo_mode
                        || viewer_team == NEUTRAL_ID
                        || live_team == viewer_team
                    {
                        (live_garr, live_team, live_owner, b.flags[i])
                    } else {
                        match world.fow.state_at(viewer_team, b.pos_x[i], b.pos_z[i]) {
                            crate::types::FowState::Visible => {
                                (live_garr, live_team, live_owner, b.flags[i])
                            }
                            crate::types::FowState::Shroud => {
                                if let Some(ls) = world.last_seen_civ_state(viewer_team, b.ids[i]) {
                                    let mut fl = b.flags[i] & !crate::types::BLDG_FLAG_RUINED;
                                    if ls.ruined {
                                        fl |= crate::types::BLDG_FLAG_RUINED;
                                    }
                                    (ls.garrison_count, ls.team, ls.owner, fl)
                                } else {
                                    (
                                        0u8,
                                        NEUTRAL_ID,
                                        NEUTRAL_ID,
                                        b.flags[i] & !crate::types::BLDG_FLAG_RUINED,
                                    )
                                }
                            }
                            crate::types::FowState::Unexplored => (
                                0u8,
                                NEUTRAL_ID,
                                NEUTRAL_ID,
                                b.flags[i] & !crate::types::BLDG_FLAG_RUINED,
                            ),
                        }
                    };
                    (
                        hp_r,
                        b.build_progress[i],
                        garrison_visible,
                        vis_team,
                        vis_owner,
                        vis_flags,
                    )
                };
            let meta_packed = (b.kind[i] as u32)
                | ((visible_team as u32) << 8)
                | ((visible_owner as u32) << 16)
                | ((aux_byte as u32) << 24);
            let flags_size = (pub_flags as u32)
                | ((b.footprint_x[i] as u32) << 16)
                | ((b.footprint_z[i] as u32) << 24);

            self.buildings[base + BLDG_POS_X] = b.pos_x[i].to_bits();
            self.buildings[base + BLDG_POS_Y] = b.pos_y[i].to_bits();
            self.buildings[base + BLDG_POS_Z] = b.pos_z[i].to_bits();
            self.buildings[base + BLDG_HP_RATIO] = hp_ratio.to_bits();
            self.buildings[base + BLDG_BUILD_PROGRESS] = pub_progress.to_bits();
            self.buildings[base + BLDG_ENTITY_ID] = b.ids[i];
            self.buildings[base + BLDG_META_PACKED] = meta_packed;
            self.buildings[base + BLDG_FLAGS_SIZE] = flags_size;
            bldg_out += 1;
        }

        // 3. Scrap piles (6 words = 24 B)
        let s = &world.scrap;
        let mut scrap_out = 0usize;
        for i in 0..s.len() {
            if scrap_out >= self.max_scrap {
                break;
            }
            if !world.demo_mode && !world.is_scrap_visible_to_team(i, viewer_team) {
                continue;
            }
            let base = scrap_out * SCRAP_STRIDE_WORDS;
            let value_packed = (s.credit_value[i] as u32)
                | ((s.source_kind[i] as u32) << 16)
                | ((s.flags[i] as u32) << 24);

            self.scrap[base + SCRAP_POS_X] = s.pos_x[i].to_bits();
            self.scrap[base + SCRAP_POS_Y] = s.pos_y[i].to_bits();
            self.scrap[base + SCRAP_POS_Z] = s.pos_z[i].to_bits();
            self.scrap[base + SCRAP_ROTATION] = s.rotation[i].to_bits();
            self.scrap[base + SCRAP_ENTITY_ID] = s.ids[i];
            self.scrap[base + SCRAP_VALUE_PACKED] = value_packed;
            scrap_out += 1;
        }

        // 4. Projectiles (8 words = 32 B)
        let p = &world.projectiles;
        let projectile_count = p.len().min(self.max_projectiles);
        for i in 0..projectile_count {
            let base = i * PROJECTILE_STRIDE_WORDS;
            let meta_packed = (p.kind[i] as u32)
                | ((p.team[i] as u32) << 8)
                | ((p.flags[i] as u32) << 16);

            self.projectiles[base + PROJ_POS_X] = p.pos_x[i].to_bits();
            self.projectiles[base + PROJ_POS_Y] = p.pos_y[i].to_bits();
            self.projectiles[base + PROJ_POS_Z] = p.pos_z[i].to_bits();
            self.projectiles[base + PROJ_PREV_X] = p.prev_x[i].to_bits();
            self.projectiles[base + PROJ_PREV_Y] = p.prev_y[i].to_bits();
            self.projectiles[base + PROJ_PREV_Z] = p.prev_z[i].to_bits();
            self.projectiles[base + PROJ_META_PACKED] = meta_packed;
            self.projectiles[base + PROJ_AGE_SEC] = p.age_sec[i].to_bits();
        }

        // 5. Per-tick FX events (8 words = 32 B)
        // High-priority events (artillery flares, impacts/collapses, unit deaths, ordnance launches)
        // are emitted before high-volume rifle tracers so heavy VFX/SFX triggers are never truncated.
        let mut fx_out = 0usize;
        for flare in &world.fx.artillery_flares {
            if fx_out >= self.max_fx_events {
                break;
            }
            // Emitted to calling team unconditionally AND to any other team with live vision (FOW_VISIBLE)
            if !world.demo_mode
                && viewer_team != NEUTRAL_ID
                && flare.team != viewer_team
                && !world
                    .fow
                    .is_live_visible(viewer_team, flare.pos[0], flare.pos[2])
            {
                continue;
            }
            let base = fx_out * FX_EVENT_STRIDE_WORDS;
            let sub_kind = if flare.is_smoke { 1u32 } else { 0u32 };
            let meta = (FX_KIND_ARTILLERY_FLARE as u32)
                | (sub_kind << 8)
                | ((flare.team as u32) << 16)
                | ((flare.player_id as u32) << 24);
            self.fx_events[base + FX_POS_X] = flare.pos[0].to_bits();
            self.fx_events[base + FX_POS_Y] = flare.pos[1].to_bits();
            self.fx_events[base + FX_POS_Z] = flare.pos[2].to_bits();
            self.fx_events[base + FX_END_X] = flare.scatter_radius.to_bits();
            self.fx_events[base + FX_END_Y] = flare.warning_sec.to_bits();
            self.fx_events[base + FX_END_Z] = (if flare.was_visible { 1.0_f32 } else { 0.0_f32 }).to_bits();
            self.fx_events[base + FX_META_PACKED] = meta;
            self.fx_events[base + FX_SCALE_OR_AGE] = flare.warning_sec.to_bits();
            fx_out += 1;
        }
        for imp in &world.fx.impacts {
            if fx_out >= self.max_fx_events {
                break;
            }
            if !world.demo_mode
                && !world.fow.is_live_visible(viewer_team, imp.pos[0], imp.pos[2])
            {
                continue;
            }
            let base = fx_out * FX_EVENT_STRIDE_WORDS;
            let fx_kind = if imp.is_building_collapse {
                FX_KIND_BUILDING_COLLAPSE
            } else {
                FX_KIND_IMPACT_EXPLOSION
            };
            let bldg_kind_byte = if imp.is_building_collapse {
                (imp.building_kind as u32) << 24
            } else {
                0
            };
            let meta = (fx_kind as u32)
                | ((imp.kind as u32) << 8)
                | ((imp.team as u32) << 16)
                | bldg_kind_byte;
            self.fx_events[base + FX_POS_X] = imp.pos[0].to_bits();
            self.fx_events[base + FX_POS_Y] = imp.pos[1].to_bits();
            self.fx_events[base + FX_POS_Z] = imp.pos[2].to_bits();
            self.fx_events[base + FX_END_X] = imp.radius.to_bits();
            self.fx_events[base + FX_END_Y] = (imp.footprint[0] as f32).to_bits();
            self.fx_events[base + FX_END_Z] = (imp.footprint[1] as f32).to_bits();
            self.fx_events[base + FX_META_PACKED] = meta;
            self.fx_events[base + FX_SCALE_OR_AGE] = imp.radius.to_bits();
            fx_out += 1;
        }
        for death in &world.fx.unit_deaths {
            if fx_out >= self.max_fx_events {
                break;
            }
            if !world.demo_mode
                && !world.fow.is_live_visible(viewer_team, death.pos[0], death.pos[2])
            {
                continue;
            }
            let base = fx_out * FX_EVENT_STRIDE_WORDS;
            let meta = (FX_KIND_UNIT_DEATH as u32)
                | ((death.kind as u32) << 8)
                | ((death.team as u32) << 16);
            self.fx_events[base + FX_POS_X] = death.pos[0].to_bits();
            self.fx_events[base + FX_POS_Y] = death.pos[1].to_bits();
            self.fx_events[base + FX_POS_Z] = death.pos[2].to_bits();
            self.fx_events[base + FX_END_X] = death.heading.to_bits();
            self.fx_events[base + FX_END_Y] = 0u32;
            self.fx_events[base + FX_END_Z] = 0u32;
            self.fx_events[base + FX_META_PACKED] = meta;
            self.fx_events[base + FX_SCALE_OR_AGE] = death.kind.radius().to_bits();
            fx_out += 1;
        }
        for pop in &world.fx.credit_popups {
            if fx_out >= self.max_fx_events {
                break;
            }
            if !world.demo_mode && viewer_team != NEUTRAL_ID && pop.team != viewer_team {
                continue;
            }
            let base = fx_out * FX_EVENT_STRIDE_WORDS;
            let meta = (FX_KIND_CREDIT_POPUP as u32)
                | ((pop.source as u32) << 8)
                | ((pop.team as u32) << 16)
                | ((pop.player_id as u32) << 24);
            self.fx_events[base + FX_POS_X] = pop.pos[0].to_bits();
            self.fx_events[base + FX_POS_Y] = pop.pos[1].to_bits();
            self.fx_events[base + FX_POS_Z] = pop.pos[2].to_bits();
            self.fx_events[base + FX_END_X] = pop.amount.to_bits();
            self.fx_events[base + FX_END_Y] = 0u32;
            self.fx_events[base + FX_END_Z] = 0u32;
            self.fx_events[base + FX_META_PACKED] = meta;
            self.fx_events[base + FX_SCALE_OR_AGE] = pop.amount.to_bits();
            fx_out += 1;
        }
        for ping in &world.fx_map_pings {
            if fx_out >= self.max_fx_events {
                break;
            }
            // Strictly team-isolated (never leak enemy pings; demo/omniscient viewers see all)
            if !world.demo_mode && viewer_team != NEUTRAL_ID && ping.team != viewer_team {
                continue;
            }
            let base = fx_out * FX_EVENT_STRIDE_WORDS;
            let meta = (FX_KIND_MAP_PING as u32)
                | ((ping.kind as u32) << 8)
                | ((ping.team as u32) << 16)
                | ((ping.player_id as u32) << 24);
            self.fx_events[base + FX_POS_X] = ping.pos[0].to_bits();
            self.fx_events[base + FX_POS_Y] = ping.pos[1].to_bits();
            self.fx_events[base + FX_POS_Z] = ping.pos[2].to_bits();
            self.fx_events[base + FX_END_X] = 0u32;
            self.fx_events[base + FX_END_Y] = 0u32;
            self.fx_events[base + FX_END_Z] = 0u32;
            self.fx_events[base + FX_META_PACKED] = meta;
            self.fx_events[base + FX_SCALE_OR_AGE] = 1.0_f32.to_bits();
            fx_out += 1;
        }
        for alert in &world.fx.alerts {
            if fx_out >= self.max_fx_events {
                break;
            }
            if !world.demo_mode && viewer_team != NEUTRAL_ID && alert.team != viewer_team {
                continue;
            }
            let base = fx_out * FX_EVENT_STRIDE_WORDS;
            let meta = (FX_KIND_TACTICAL_ALERT as u32)
                | ((alert.alert_kind as u32) << 8)
                | ((alert.team as u32) << 16)
                | ((alert.player_id as u32) << 24);
            self.fx_events[base + FX_POS_X] = alert.pos[0].to_bits();
            self.fx_events[base + FX_POS_Y] = alert.pos[1].to_bits();
            self.fx_events[base + FX_POS_Z] = alert.pos[2].to_bits();
            self.fx_events[base + FX_END_X] = 0u32;
            self.fx_events[base + FX_END_Y] = 0u32;
            self.fx_events[base + FX_END_Z] = 0u32;
            self.fx_events[base + FX_META_PACKED] = meta;
            self.fx_events[base + FX_SCALE_OR_AGE] = 1.0_f32.to_bits();
            fx_out += 1;
        }
        for ball in &world.fx.ballistics {
            if fx_out >= self.max_fx_events {
                break;
            }
            if !world.demo_mode
                && !world.fow.is_live_visible(viewer_team, ball.origin[0], ball.origin[2])
            {
                continue;
            }
            let base = fx_out * FX_EVENT_STRIDE_WORDS;
            let meta = (FX_KIND_ORDNANCE_LAUNCH as u32)
                | ((ball.kind as u32) << 8)
                | ((ball.team as u32) << 16);
            self.fx_events[base + FX_POS_X] = ball.origin[0].to_bits();
            self.fx_events[base + FX_POS_Y] = ball.origin[1].to_bits();
            self.fx_events[base + FX_POS_Z] = ball.origin[2].to_bits();
            self.fx_events[base + FX_END_X] = ball.velocity[0].to_bits();
            self.fx_events[base + FX_END_Y] = ball.velocity[1].to_bits();
            self.fx_events[base + FX_END_Z] = ball.velocity[2].to_bits();
            self.fx_events[base + FX_META_PACKED] = meta;
            self.fx_events[base + FX_SCALE_OR_AGE] = 1.0_f32.to_bits();
            fx_out += 1;
        }
        for shot in &world.fx.shots {
            if fx_out >= self.max_fx_events {
                break;
            }
            if !world.demo_mode
                && !world.fow.is_live_visible(viewer_team, shot.origin[0], shot.origin[2])
                && !world.fow.is_live_visible(viewer_team, shot.end[0], shot.end[2])
            {
                continue;
            }
            let base = fx_out * FX_EVENT_STRIDE_WORDS;
            let meta = (FX_KIND_SHOT_TRACER as u32)
                | ((shot.kind as u32) << 8)
                | ((shot.team as u32) << 16);
            self.fx_events[base + FX_POS_X] = shot.origin[0].to_bits();
            self.fx_events[base + FX_POS_Y] = shot.origin[1].to_bits();
            self.fx_events[base + FX_POS_Z] = shot.origin[2].to_bits();
            self.fx_events[base + FX_END_X] = shot.end[0].to_bits();
            self.fx_events[base + FX_END_Y] = shot.end[1].to_bits();
            self.fx_events[base + FX_END_Z] = shot.end[2].to_bits();
            self.fx_events[base + FX_META_PACKED] = meta;
            self.fx_events[base + FX_SCALE_OR_AGE] = 0.14_f32.to_bits();
            fx_out += 1;
        }

        // 5b. Live Smoke Clouds (4 f32 words = 16 B, capped at MAX_SMOKE_CLOUDS = 64)
        let mut smoke_out = 0usize;
        for cloud in &world.smoke_clouds {
            if smoke_out >= MAX_SMOKE_CLOUDS {
                break;
            }
            if cloud.remaining_sec <= 0.0 {
                continue;
            }
            let base = smoke_out * SMOKE_CLOUD_STRIDE_WORDS;
            self.smoke_clouds[base + SMOKE_POS_X] = cloud.x.to_bits();
            self.smoke_clouds[base + SMOKE_POS_Z] = cloud.z.to_bits();
            self.smoke_clouds[base + SMOKE_RADIUS] = cloud.radius.to_bits();
            self.smoke_clouds[base + SMOKE_REMAINING_SEC] = cloud.remaining_sec.to_bits();
            smoke_out += 1;
        }

        // 6. Player HUD Buffer (20 words = 80 B; words 0..15 preserved byte-for-byte)
        let local_pid = world.local_player_id;
        let local_tid = world.local_team_id;
        let (credits, income, u_cnt, u_cap, eng_resp, arty_cd, smoke_cd) =
            if let Some(ps) = world.player_state(local_pid) {
                (
                    ps.credits,
                    ps.passive_income_per_sec,
                    world.player_supply_used(local_pid),
                    ps.unit_cap as u32,
                    ps.engineer_respawn_timer,
                    ps.artillery_cooldown_sec,
                    ps.smoke_cooldown_sec,
                )
            } else {
                (1500.0, 10.0, unit_out as u32, 120, 0.0, 0.0, 0.0)
            };

        let (m_status, win_team) = match world.match_status {
            MatchStatus::InProgress => (0u32, NEUTRAL_ID as u32),
            MatchStatus::Victory { winning_team } => {
                if winning_team == local_tid {
                    (1u32, winning_team as u32)
                } else {
                    (2u32, winning_team as u32)
                }
            }
            MatchStatus::Draw => (3u32, NEUTRAL_ID as u32),
        };

        let mut q_len = 0u32;
        let mut q_prog = 0.0_f32;
        let mut q_p0 = 0u32;
        let mut q_p1 = 0u32;
        if let Some(bi) = world.buildings.index_of(world.selected_building_id) {
            let q = &world.buildings.queue[bi];
            q_len = q.items.len() as u32;
            if let Some(&first_kind) = q.items.first() {
                q_prog = (q.progress_sec / first_kind.build_time_sec().max(0.1)).clamp(0.0, 1.0);
            }
            for (slot, &k) in q.items.iter().take(4).enumerate() {
                q_p0 |= (k as u32) << (slot * 8);
            }
            for (slot, &k) in q.items.iter().skip(4).take(4).enumerate() {
                q_p1 |= (k as u32) << (slot * 8);
            }
        }

        self.hud[HUD_LOCAL_PLAYER_ID] = local_pid as u32;
        self.hud[HUD_LOCAL_TEAM_ID] = local_tid as u32;
        self.hud[HUD_CREDITS] = credits.to_bits();
        self.hud[HUD_INCOME_PER_SEC] = income.to_bits();
        self.hud[HUD_UNIT_COUNT] = u_cnt;
        self.hud[HUD_UNIT_CAP] = u_cap;
        self.hud[HUD_MATCH_STATUS] = m_status;
        self.hud[HUD_WINNING_TEAM] = win_team;
        self.hud[HUD_ENG_RESPAWN_SEC] = eng_resp.to_bits();
        self.hud[HUD_SEL_BLDG_ID] = world.selected_building_id;
        self.hud[HUD_SEL_BLDG_QUEUE_LEN] = q_len;
        self.hud[HUD_SEL_BLDG_PROGRESS] = q_prog.to_bits();
        self.hud[HUD_SEL_BLDG_QUEUE_PACKED0] = q_p0;
        self.hud[HUD_SEL_BLDG_QUEUE_PACKED1] = q_p1;
        self.hud[HUD_FX_EVENT_COUNT] = fx_out as u32;
        self.hud[HUD_MAX_FX_EVENTS] = self.max_fx_events as u32;
        self.hud[HUD_ARTILLERY_COOLDOWN_SEC] = arty_cd.max(0.0).to_bits();
        self.hud[HUD_ARTILLERY_COST] = ARTILLERY_COST as u32;
        self.hud[HUD_SMOKE_COOLDOWN_SEC] = smoke_cd.max(0.0).to_bits();
        self.hud[HUD_SMOKE_CLOUD_COUNT] = smoke_out as u32;

        // 7. Header (16 words = 64 B)
        let mut sim_flags = 0u32;
        if PARALLEL_ENABLED {
            sim_flags |= SIM_FLAG_PARALLEL;
        }
        if world.paused {
            sim_flags |= SIM_FLAG_PAUSED;
        }
        if world.demo_mode {
            sim_flags |= SIM_FLAG_DEMO_WORLD;
        }
        if world.match_status != MatchStatus::InProgress {
            sim_flags |= SIM_FLAG_MATCH_OVER;
        }

        self.header[HDR_ABI_VERSION] = ABI_VERSION;
        self.header[HDR_TICK] = world.tick;
        self.header[HDR_SIM_TIME_SEC] = ((world.tick as f32) * SIM_TICK_DT).to_bits();
        self.header[HDR_TICK_DT_SEC] = SIM_TICK_DT.to_bits();
        self.header[HDR_MAP_WIDTH] = world.terrain.width;
        self.header[HDR_MAP_HEIGHT] = world.terrain.height;
        self.header[HDR_UNIT_COUNT] = unit_out as u32;
        self.header[HDR_BUILDING_COUNT] = bldg_out as u32;
        self.header[HDR_SCRAP_COUNT] = scrap_out as u32;
        self.header[HDR_PROJECTILE_COUNT] = projectile_count as u32;
        self.header[HDR_MAX_UNITS] = self.max_units as u32;
        self.header[HDR_MAX_BUILDINGS] = self.max_buildings as u32;
        self.header[HDR_MAX_SCRAP] = self.max_scrap as u32;
        self.header[HDR_MAX_PROJECTILES] = self.max_projectiles as u32;
        self.header[HDR_LAST_TICK_MS] = last_tick_ms.to_bits();
        self.header[HDR_SIM_FLAGS] = sim_flags;
    }
}

/// Tear-free double-buffered render snapshots for main-thread / worker-thread sharing.
pub struct DoubleBufferedSnapshots {
    buffers: [RenderSnapshotBuffer; 2],
    front_index: AtomicU32,
}

impl DoubleBufferedSnapshots {
    pub fn new(
        max_units: usize,
        max_buildings: usize,
        max_scrap: usize,
        max_projectiles: usize,
    ) -> Self {
        Self {
            buffers: [
                RenderSnapshotBuffer::new(max_units, max_buildings, max_scrap, max_projectiles),
                RenderSnapshotBuffer::new(max_units, max_buildings, max_scrap, max_projectiles),
            ],
            front_index: AtomicU32::new(0),
        }
    }

    pub fn with_default_capacities(min_units: usize) -> Self {
        let max_units = min_units.max(DEFAULT_MAX_UNITS);
        Self::new(
            max_units,
            DEFAULT_MAX_BUILDINGS,
            DEFAULT_MAX_SCRAP,
            DEFAULT_MAX_PROJECTILES,
        )
    }

    #[inline]
    pub fn front_index(&self) -> u32 {
        self.front_index.load(Ordering::Acquire)
    }

    #[inline]
    pub fn front(&self) -> &RenderSnapshotBuffer {
        let idx = (self.front_index.load(Ordering::Acquire) & 1) as usize;
        &self.buffers[idx]
    }

    /// Writes into the inactive back buffer and atomically publishes it as the new front buffer.
    pub fn publish(&mut self, world: &World, last_tick_ms: f32) {
        let front = (self.front_index.load(Ordering::Relaxed) & 1) as usize;
        let back = 1 - front;
        self.buffers[back].write_from_world(world, last_tick_ms);
        self.front_index.store(back as u32, Ordering::Release);
    }

    /// Updates `last_tick_ms` in the currently published front header.
    pub fn set_front_last_tick_ms(&mut self, last_tick_ms: f32) {
        let front = (self.front_index.load(Ordering::Relaxed) & 1) as usize;
        self.buffers[front].header[HDR_LAST_TICK_MS] = last_tick_ms.to_bits();
    }
}
