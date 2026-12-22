//! Strict per-team Fog-of-War culling, interest/priority tiering, and stateful delta encoding/decoding.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use rts_sim::sim::LastSeenCivState;
use rts_sim::types::{
    BuildingKind, FowState, ProjectileKind, BLDG_FLAG_CAPTURING, BLDG_FLAG_PRODUCING,
    BLDG_FLAG_RELOADING_HELI, BLDG_FLAG_REPAIRING_UNIT, BLDG_FLAG_RUINED, BLDG_FLAG_SELECTED,
    BLDG_FLAG_UNDER_CONSTRUCTION, NEUTRAL_ID, UNIT_FLAG_DOCKED, UNIT_FLAG_FORTIFYING,
    UNIT_FLAG_GARRISONED, UNIT_FLAG_HOLD_FIRE, UNIT_FLAG_LOF_BLOCKED, UNIT_FLAG_REVEALED,
    UNIT_FLAG_SELECTED, UNIT_FLAG_SHOOTING, UNIT_FLAG_STEALTH, UNIT_FLAG_SUPPRESSED,
};

use crate::codec::ProtoError;
use crate::fow::{
    apply_fow_patch, compute_fow_patch, decode_fow_rle, encode_fow_rle, encode_fow_rle_uniform,
    FowPatchRun,
};
use crate::messages::{
    ArtilleryFlareFxEvent, BuildingQueueState, CreditPopupFxEvent, DeltaSnapshot,
    FireBallisticEvent, FullBaselineSnapshot, ImpactEvent, PlayerEconomyState, QuantizedBuilding,
    QuantizedScrap, QuantizedSmokeCloud, QuantizedUnit, ShotFxEvent, TacticalAlertFxEvent,
    NO_PLAYER, OMNISCIENT_TEAM, UNIT_DIRTY_FLAGS, UNIT_DIRTY_HP, UNIT_DIRTY_ROCKETS,
};
use crate::quant::{
    dequantize_ballistic_vel, dequantize_coord, dequantize_height, dequantize_scatter_radius,
    quantize_coord,
};

/// Viewport bounds reported by `CameraInterest` (in quantized 1/64 tile coords).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CameraViewport {
    pub min_x: u16,
    pub min_z: u16,
    pub max_x: u16,
    pub max_z: u16,
    pub zoom_level: u16,
}

impl Default for CameraViewport {
    fn default() -> Self {
        Self {
            min_x: 0,
            min_z: 0,
            max_x: u16::MAX,
            max_z: u16::MAX,
            zoom_level: quantize_coord(64.0),
        }
    }
}

impl CameraViewport {
    /// Returns true if `(qx, qz)` lies within viewport bounds plus `margin_tiles`.
    #[inline]
    pub fn contains_with_margin(&self, qx: u16, qz: u16, margin_tiles: f32) -> bool {
        let m = quantize_coord(margin_tiles);
        let lo_x = self.min_x.saturating_sub(m);
        let hi_x = self.max_x.saturating_add(m);
        let lo_z = self.min_z.saturating_sub(m);
        let hi_z = self.max_z.saturating_add(m);
        qx >= lo_x && qx <= hi_x && qz >= lo_z && qz <= hi_z
    }
}

/// Raw omniscient quantized entities for one simulation tick prior to FoW filtering.
#[derive(Debug, Clone, Default)]
pub struct OmniscientTickView {
    pub tick: u32,
    pub map_width: u16,
    pub map_height: u16,
    pub units: Vec<QuantizedUnit>,
    /// Optional authoritative per-unit team visibility bitmask (bit `t` = visible to team `t`).
    /// When present (same length as `units`), `filter_world` intersects it with quantized FoW checks
    /// to eliminate even sub-tile quantization boundary discrepancies.
    pub unit_team_vis_mask: Vec<u32>,
    pub buildings: Vec<QuantizedBuilding>,
    /// Optional per-team sticky last-seen Civilian Building state from `World::last_seen_civ` (#27).
    /// Keyed by `team_id -> (building_id -> LastSeenCivState)`.
    pub team_last_seen_civ: BTreeMap<u8, BTreeMap<u32, LastSeenCivState>>,
    pub scrap: Vec<QuantizedScrap>,
    /// Optional authoritative per-scrap team visibility bitmask (bit `t` = visible to team `t`).
    pub scrap_team_vis_mask: Vec<u32>,
    pub players: Vec<PlayerEconomyState>,
    pub production_queues: Vec<BuildingQueueState>,
    pub shot_fx: Vec<ShotFxEvent>,
    pub ballistics: Vec<FireBallisticEvent>,
    pub impacts: Vec<ImpactEvent>,
    pub credit_popups: Vec<CreditPopupFxEvent>,
    pub tactical_alerts: Vec<TacticalAlertFxEvent>,
    pub artillery_flares: Vec<ArtilleryFlareFxEvent>,
    /// Per-player live artillery cooldown in seconds (`(player_id, cooldown_sec)` for players with `> 0.0`).
    pub player_artillery_cooldowns: Vec<(u8, f32)>,
    /// Per-player live smoke barrage cooldown in seconds (`(player_id, cooldown_sec)` for players with `> 0.0`).
    pub player_smoke_cooldowns: Vec<(u8, f32)>,
    /// Active battlefield smoke clouds (`remaining_sec > 0.0`).
    pub smoke_clouds: Vec<QuantizedSmokeCloud>,
}

impl OmniscientTickView {
    /// Returns the live artillery cooldown (seconds) for `player_id`, or `0.0` when ready.
    #[inline]
    pub fn player_artillery_cooldown(&self, player_id: u8) -> f32 {
        self.player_artillery_cooldowns
            .iter()
            .find_map(|&(pid, cd)| if pid == player_id { Some(cd.max(0.0)) } else { None })
            .unwrap_or(0.0)
    }

    /// Returns the live smoke barrage cooldown (seconds) for `player_id`, or `0.0` when ready.
    #[inline]
    pub fn player_smoke_cooldown(&self, player_id: u8) -> f32 {
        self.player_smoke_cooldowns
            .iter()
            .find_map(|&(pid, cd)| if pid == player_id { Some(cd.max(0.0)) } else { None })
            .unwrap_or(0.0)
    }
}

/// Helper to query a team's FoW tile state safely with bounds clamping.
#[inline]
pub fn fow_at_quantized(
    fow_grid: &[u8],
    map_width: u16,
    map_height: u16,
    qx: u16,
    qz: u16,
) -> u8 {
    let w = map_width as usize;
    let h = map_height as usize;
    if w == 0 || h == 0 || fow_grid.len() < w * h {
        return FowState::Unexplored as u8;
    }
    let tx = (dequantize_coord(qx).floor() as isize).clamp(0, w as isize - 1) as usize;
    let tz = (dequantize_coord(qz).floor() as isize).clamp(0, h as isize - 1) as usize;
    fow_grid[tz * w + tx]
}

/// Checks if any tile covered by a building footprint is at least `min_state` (`1=Shroud`, `2=Visible`).
pub fn building_fow_state(
    fow_grid: &[u8],
    map_width: u16,
    map_height: u16,
    b: &QuantizedBuilding,
) -> u8 {
    let w = map_width as usize;
    let h = map_height as usize;
    if w == 0 || h == 0 || fow_grid.len() < w * h {
        return FowState::Unexplored as u8;
    }
    let cx = dequantize_coord(b.pos_x);
    let cz = dequantize_coord(b.pos_z);
    let half_x = (b.footprint_x.max(1) as f32) * 0.5;
    let half_z = (b.footprint_z.max(1) as f32) * 0.5;
    let min_tx = ((cx - half_x).floor() as isize).clamp(0, w as isize - 1) as usize;
    let max_tx = ((cx + half_x).floor() as isize).clamp(0, w as isize - 1) as usize;
    let min_tz = ((cz - half_z).floor() as isize).clamp(0, h as isize - 1) as usize;
    let max_tz = ((cz + half_z).floor() as isize).clamp(0, h as isize - 1) as usize;

    let mut best = FowState::Unexplored as u8;
    for tz in min_tz..=max_tz {
        let row = tz * w;
        for tx in min_tx..=max_tx {
            let s = fow_grid[row + tx];
            if s > best {
                best = s;
                if best == FowState::Visible as u8 {
                    return best;
                }
            }
        }
    }
    best
}

/// Strict per-team Fog-of-War visibility predicate for a quantized unit.
///
/// Guarantees:
/// - Friendly units (`unit.team == viewer_team`) are always visible.
/// - Enemy units are NEVER visible if outside live vision (`FowState::Visible`),
///   if garrisoned (`UNIT_FLAG_GARRISONED`), or if stealthed without reveal
///   (`UNIT_FLAG_STEALTH` set and `UNIT_FLAG_REVEALED` unset).
#[inline]
pub fn is_unit_visible(
    unit: &QuantizedUnit,
    viewer_team: u8,
    fow_grid: &[u8],
    map_width: u16,
    map_height: u16,
) -> bool {
    if viewer_team == OMNISCIENT_TEAM || unit.team == viewer_team {
        return true;
    }
    let flags = unit.flags as u32;
    if (flags & UNIT_FLAG_GARRISONED) != 0 || (flags & UNIT_FLAG_DOCKED) != 0 {
        return false;
    }
    if (flags & UNIT_FLAG_STEALTH) != 0 && (flags & UNIT_FLAG_REVEALED) == 0 {
        return false;
    }
    fow_at_quantized(fow_grid, map_width, map_height, unit.pos_x, unit.pos_z)
        == FowState::Visible as u8
}

/// Strict per-team FoW visibility predicate for a scrap pile (requires live vision).
#[inline]
pub fn is_scrap_visible(
    scrap: &QuantizedScrap,
    viewer_team: u8,
    fow_grid: &[u8],
    map_width: u16,
    map_height: u16,
) -> bool {
    if viewer_team == OMNISCIENT_TEAM {
        return true;
    }
    fow_at_quantized(fow_grid, map_width, map_height, scrap.pos_x, scrap.pos_z)
        == FowState::Visible as u8
}

/// Strict per-team FoW visibility predicate for a ballistic ordnance launch event.
#[inline]
fn is_ballistic_visible(
    e: &FireBallisticEvent,
    viewer_team: u8,
    fow_grid: &[u8],
    w: u16,
    h: u16,
) -> bool {
    if viewer_team == OMNISCIENT_TEAM || e.team == viewer_team {
        return true;
    }
    if fow_at_quantized(fow_grid, w, h, e.origin_x, e.origin_z) == FowState::Visible as u8 {
        return true;
    }
    // Descending off-map artillery & smoke shells spawn ~8 tiles up-wind of impact: reveal them if
    // the viewer has live vision on the target zone where the shell descends!
    if e.kind == ProjectileKind::ArtilleryShell as u8 || e.kind == ProjectileKind::SmokeShell as u8
    {
        let vy = dequantize_ballistic_vel(e.vel_y);
        if vy < -1.0 {
            let oy = dequantize_height(e.origin_y).max(0.0);
            let t = (oy / -vy).clamp(0.0, 1.5);
            let lx = dequantize_coord(e.origin_x) + dequantize_ballistic_vel(e.vel_x) * t;
            let lz = dequantize_coord(e.origin_z) + dequantize_ballistic_vel(e.vel_z) * t;
            if fow_at_quantized(fow_grid, w, h, quantize_coord(lx), quantize_coord(lz))
                == FowState::Visible as u8
            {
                return true;
            }
        }
    }
    false
}

/// Strict per-team FoW visibility predicate for an Artillery / Smoke warning flare (`FX_KIND_ARTILLERY_FLARE = 7`).
/// Routed unconditionally to the calling team AND to any other team with `FowState::Visible` on the tile.
#[inline]
fn is_artillery_flare_visible(
    e: &ArtilleryFlareFxEvent,
    viewer_team: u8,
    fow_grid: &[u8],
    w: u16,
    h: u16,
) -> bool {
    viewer_team == OMNISCIENT_TEAM
        || e.team == viewer_team
        || fow_at_quantized(fow_grid, w, h, e.pos_x, e.pos_z) == FowState::Visible as u8
}

/// Per-team FoW visibility predicate for an active battlefield smoke cloud.
///
/// Visible whenever `viewer_team == OMNISCIENT_TEAM`, OR the cloud's center tile is at least
/// `FowState::Shroud` (explored or live-visible), OR any tile within the cloud's radius is
/// at least `FowState::Shroud` — ensuring players always see smoke blocking their FoW while
/// unexplored territory never leaks hidden smoke drops.
#[inline]
pub fn is_smoke_cloud_visible(
    cloud: &QuantizedSmokeCloud,
    viewer_team: u8,
    fow_grid: &[u8],
    map_width: u16,
    map_height: u16,
) -> bool {
    if viewer_team == OMNISCIENT_TEAM {
        return true;
    }
    let w = map_width as usize;
    let h = map_height as usize;
    if w == 0 || h == 0 || fow_grid.len() < w * h {
        return false;
    }
    if fow_at_quantized(fow_grid, map_width, map_height, cloud.pos_x, cloud.pos_z)
        >= FowState::Shroud as u8
    {
        return true;
    }
    let cx = dequantize_coord(cloud.pos_x);
    let cz = dequantize_coord(cloud.pos_z);
    let r = dequantize_scatter_radius(cloud.radius_q4);
    let r2 = r * r;
    let min_tx = ((cx - r).floor() as isize).clamp(0, w as isize - 1) as usize;
    let max_tx = ((cx + r).floor() as isize).clamp(0, w as isize - 1) as usize;
    let min_tz = ((cz - r).floor() as isize).clamp(0, h as isize - 1) as usize;
    let max_tz = ((cz + r).floor() as isize).clamp(0, h as isize - 1) as usize;
    for tz in min_tz..=max_tz {
        let row = tz * w;
        let dz = (tz as f32 + 0.5) - cz;
        let dz2 = dz * dz;
        for tx in min_tx..=max_tx {
            let dx = (tx as f32 + 0.5) - cx;
            if dx * dx + dz2 <= r2 && fow_grid[row + tx] >= FowState::Shroud as u8 {
                return true;
            }
        }
    }
    false
}

/// Wire bit `0x0100` in [`QuantizedUnit::flags`] carrying `UNIT_FLAG_SUPPRESSED` (`0x0001_0000`).
///
/// Client-local `UNIT_FLAG_SELECTED` (`0x0100`) is never transmitted over the wire, so reusing
/// bit `0x0100` preserves the 22-byte `QuantizedUnit` layout and `.oareplay` binary compatibility.
/// Clients unpack wire bit `0x0100` back to ABI bit `0x0001_0000` before applying local selection.
pub const WIRE_UNIT_FLAG_SUPPRESSED: u16 = 0x0100;

/// Authoritative `rts-sim` ABI bit for `UNIT_FLAG_SUPPRESSED` (`0x0001_0000`).
pub const SIM_UNIT_FLAG_SUPPRESSED: u32 = UNIT_FLAG_SUPPRESSED;

/// Packs a 32-bit `rts-sim` unit flag word into the 16-bit wire [`QuantizedUnit::flags`] field.
/// Strips client-local `UNIT_FLAG_SELECTED` (`0x0100`) and packs `UNIT_FLAG_SUPPRESSED`
/// (`0x0001_0000`) into [`WIRE_UNIT_FLAG_SUPPRESSED`] (`0x0100`).
#[inline]
pub const fn pack_unit_wire_flags(sim_flags: u32) -> u16 {
    let mut wire = ((sim_flags & 0xFFFF) as u16) & !(UNIT_FLAG_SELECTED as u16);
    if (sim_flags & SIM_UNIT_FLAG_SUPPRESSED) != 0 {
        wire |= WIRE_UNIT_FLAG_SUPPRESSED;
    }
    wire
}

/// Masks non-wire/secret fields on a unit before transmission to `viewer_team`.
///
/// Note: `UNIT_FLAG_SELECTED` is already stripped by [`pack_unit_wire_flags`], and wire bit
/// `0x0100` carries [`WIRE_UNIT_FLAG_SUPPRESSED`] which is intentionally preserved for BOTH
/// friendly and FoW-visible enemy units.
#[inline]
pub fn sanitize_unit_for_viewer(mut u: QuantizedUnit, viewer_team: u8) -> QuantizedUnit {
    // Strictly mask tactical/internal stance & docking flags from opposing teams under FoW.
    if viewer_team != OMNISCIENT_TEAM && u.team != viewer_team {
        u.flags &=
            !((UNIT_FLAG_HOLD_FIRE | UNIT_FLAG_LOF_BLOCKED | UNIT_FLAG_DOCKED) as u16);
    }
    // `rocket_count` carries rockets for helicopters (DESIGN.md Section 6) and fortify progress for
    // infantry (`UnitStore::aux_byte`); it means nothing for other kinds.
    if u.kind != rts_sim::UnitKind::Helicopter as u8 && u.kind != rts_sim::UnitKind::Infantry as u8
    {
        u.rocket_count = 0;
    }
    u
}

/// Masks secret fields on a building before transmission to `viewer_team`.
///
/// - For civilian buildings (#27): when `enemy_garrison_revealed` is `true` (building is in live
///   Visible vision, friendly-occupied, omniscient, or hydrated from sticky last-seen FoW memory),
///   preserves `team`, `owner`, `garrison_count`, and `BLDG_FLAG_RUINED`. When `false` (unexplored
///   or unseen center tile), masks `garrison_count` to `0`, `team`/`owner` to `NEUTRAL_ID`, and
///   clears `BLDG_FLAG_RUINED`.
/// - For `OilDerrick` (`kind == 5`): preserves `team`, `owner`, `garrison_count` (`capture_team`),
///   `build_progress` (`capture_progress`), and `BLDG_FLAG_CAPTURING` when visible/owned.
/// - For production buildings (`Barracks`/`Factory`/`Helipad`): preserves `team` and `owner`,
///   preserves `garrison_count` (active production progress `0..=255`) and `BLDG_FLAG_PRODUCING`
///   for friendly and omniscient viewers, while masking production/repair telemetry to `0` for
///   opposing teams so enemy production timing never leaks under FoW.
#[inline]
pub fn sanitize_building_for_viewer(
    mut b: QuantizedBuilding,
    viewer_team: u8,
    enemy_garrison_revealed: bool,
) -> QuantizedBuilding {
    b.flags &= !BLDG_FLAG_SELECTED;
    if b.kind == BuildingKind::OilDerrick as u8 {
        return b;
    }
    if viewer_team != OMNISCIENT_TEAM && b.team != viewer_team {
        let is_civ = b.kind == BuildingKind::CivilianSmall as u8
            || b.kind == BuildingKind::CivilianLarge as u8;
        if is_civ && !enemy_garrison_revealed {
            b.garrison_count = 0;
            b.team = NEUTRAL_ID;
            b.owner = NEUTRAL_ID;
            b.flags &= !BLDG_FLAG_RUINED;
        } else if !is_civ {
            b.garrison_count = 0;
            b.flags &= !(BLDG_FLAG_PRODUCING
                | BLDG_FLAG_RELOADING_HELI
                | BLDG_FLAG_REPAIRING_UNIT);
            // Mask live docked vehicle repair/reload progress on completed enemy production structures.
            if (b.flags & BLDG_FLAG_UNDER_CONSTRUCTION) == 0 {
                b.build_progress = 255;
            }
        }
    }
    b
}

/// Masks live capture telemetry on an explored `OilDerrick` remembered in Shroud.
#[inline]
fn mask_shroud_building(mut b: QuantizedBuilding) -> QuantizedBuilding {
    if b.kind == BuildingKind::OilDerrick as u8 {
        b.flags &= !BLDG_FLAG_CAPTURING;
        b.build_progress = 255;
        b.garrison_count = NEUTRAL_ID;
    }
    b
}

/// Filtered per-viewer snapshot ready for baseline or delta encoding.
#[derive(Debug, Clone, Default)]
pub struct FilteredTickView {
    pub tick: u32,
    pub map_width: u16,
    pub map_height: u16,
    pub viewer_team: u8,
    pub fow_grid: Vec<u8>,
    pub units: BTreeMap<u32, QuantizedUnit>,
    pub buildings: BTreeMap<u32, QuantizedBuilding>,
    pub scrap: BTreeMap<u32, QuantizedScrap>,
    pub players: Vec<PlayerEconomyState>,
    pub production_queues: BTreeMap<u32, BuildingQueueState>,
    pub shot_fx: Vec<ShotFxEvent>,
    pub ballistics: Vec<FireBallisticEvent>,
    pub impacts: Vec<ImpactEvent>,
    pub credit_popups: Vec<CreditPopupFxEvent>,
    pub tactical_alerts: Vec<TacticalAlertFxEvent>,
    pub artillery_flares: Vec<ArtilleryFlareFxEvent>,
    pub artillery_cooldown_sec: f32,
    pub smoke_cooldown_sec: f32,
    pub smoke_clouds: Vec<QuantizedSmokeCloud>,
}

/// Server-side per-client delta encoder with FoW culling, shroud building memory, and interest tiers.
#[derive(Debug, Clone)]
pub struct ClientDeltaEncoder {
    pub viewer_player_id: u8,
    pub viewer_team: u8,
    pub camera: CameraViewport,
    /// Off-screen friendly movement replication cadence (in ticks; default 3 = ~6.7 Hz at 20 Hz).
    pub offscreen_stride_ticks: u32,
    pub last_sent_tick: u32,
    pub acked_tick: u32,
    sent_fow: Vec<u8>,
    /// Monotonic mark-and-sweep stamp eliminating temporary `BTreeMap`/`BTreeSet` allocations per tick.
    pass_stamp: u32,
    sent_units: HashMap<u32, (QuantizedUnit, u32)>,
    sent_buildings: HashMap<u32, (QuantizedBuilding, u32)>,
    sent_scrap: HashMap<u32, (QuantizedScrap, u32)>,
    sent_players: HashMap<u8, PlayerEconomyState>,
    sent_queues: HashMap<u32, (BuildingQueueState, u32)>,
    /// Last-seen snapshot of non-friendly buildings remembered while in explored shroud (`(bldg, live_stamp)`).
    explored_buildings: HashMap<u32, (QuantizedBuilding, u32)>,
    /// Last replicated local player artillery cooldown (`-1.0` forces sync on next delta).
    sent_artillery_cooldown: f32,
    /// Last replicated local player smoke barrage cooldown (`-1.0` forces sync on next delta).
    sent_smoke_cooldown: f32,
    /// True if the previous delta replicated >= 1 active smoke cloud (so expiry emits `Some(vec![])` once).
    had_smoke_clouds: bool,
}

impl ClientDeltaEncoder {
    pub fn new(viewer_player_id: u8, viewer_team: u8) -> Self {
        Self {
            viewer_player_id,
            viewer_team,
            camera: CameraViewport::default(),
            offscreen_stride_ticks: 3,
            last_sent_tick: 0,
            acked_tick: 0,
            sent_fow: Vec::new(),
            pass_stamp: 0,
            sent_units: HashMap::new(),
            sent_buildings: HashMap::new(),
            sent_scrap: HashMap::new(),
            sent_players: HashMap::new(),
            sent_queues: HashMap::new(),
            explored_buildings: HashMap::new(),
            sent_artillery_cooldown: 0.0,
            sent_smoke_cooldown: 0.0,
            had_smoke_clouds: false,
        }
    }

    #[inline]
    fn next_stamp(&mut self) -> u32 {
        self.pass_stamp = self.pass_stamp.wrapping_add(1);
        if self.pass_stamp == 0 {
            self.pass_stamp = 1;
            for entry in self.sent_units.values_mut() {
                entry.1 = 0;
            }
            for entry in self.sent_buildings.values_mut() {
                entry.1 = 0;
            }
            for entry in self.sent_scrap.values_mut() {
                entry.1 = 0;
            }
            for entry in self.sent_queues.values_mut() {
                entry.1 = 0;
            }
            for entry in self.explored_buildings.values_mut() {
                entry.1 = 0;
            }
        }
        self.pass_stamp
    }

    /// Updates viewer team (e.g. spectator switching view) and clears shroud cache.
    pub fn set_viewer_team(&mut self, viewer_team: u8) {
        self.viewer_team = viewer_team;
        self.explored_buildings.clear();
        self.sent_fow.clear();
    }

    /// Resets per-connection baseline tracking on mid-match reconnect while preserving
    /// explored shroud building memory so previously scouted structures remain visible in shroud.
    pub fn reset_for_reconnect(&mut self) {
        self.last_sent_tick = 0;
        self.acked_tick = 0;
        self.sent_fow.clear();
        self.sent_units.clear();
        self.sent_buildings.clear();
        self.sent_scrap.clear();
        self.sent_players.clear();
        self.sent_queues.clear();
        self.sent_artillery_cooldown = -1.0;
        self.sent_smoke_cooldown = -1.0;
        self.had_smoke_clouds = false;
    }

    /// Resolves visible state for a single live building under FoW, updating `self.explored_buildings`.
    #[inline]
    fn filter_live_building(
        &mut self,
        b: QuantizedBuilding,
        fow_slice: &[u8],
        w: u16,
        h: u16,
        team_civ_mem: Option<&BTreeMap<u32, LastSeenCivState>>,
        live_stamp: u32,
    ) -> Option<QuantizedBuilding> {
        let is_civ = b.kind == BuildingKind::CivilianSmall as u8
            || b.kind == BuildingKind::CivilianLarge as u8;
        if self.viewer_team == OMNISCIENT_TEAM || b.team == self.viewer_team {
            let sanitized = sanitize_building_for_viewer(b, self.viewer_team, true);
            if is_civ && self.viewer_team != OMNISCIENT_TEAM {
                self.explored_buildings
                    .insert(b.entity_id, (sanitized, live_stamp));
            } else if let Some(entry) = self.explored_buildings.get_mut(&b.entity_id) {
                entry.1 = live_stamp;
            }
            Some(sanitized)
        } else if is_civ {
            let state = building_fow_state(fow_slice, w, h, &b);
            let center_state = fow_at_quantized(fow_slice, w, h, b.pos_x, b.pos_z);
            if center_state == FowState::Visible as u8 {
                let sanitized = sanitize_building_for_viewer(b, self.viewer_team, true);
                self.explored_buildings
                    .insert(b.entity_id, (sanitized, live_stamp));
                Some(sanitized)
            } else if state >= FowState::Shroud as u8 {
                if let Some(&ls) = team_civ_mem.and_then(|m| m.get(&b.entity_id)) {
                    let mut remembered = self
                        .explored_buildings
                        .get(&b.entity_id)
                        .map(|&(rb, _)| rb)
                        .unwrap_or_else(|| {
                            sanitize_building_for_viewer(b, self.viewer_team, false)
                        });
                    remembered.team = ls.team;
                    remembered.owner = ls.owner;
                    remembered.garrison_count = ls.garrison_count;
                    remembered.flags &= !BLDG_FLAG_RUINED;
                    if ls.ruined {
                        remembered.flags |= BLDG_FLAG_RUINED;
                    }
                    self.explored_buildings
                        .insert(b.entity_id, (remembered, live_stamp));
                    Some(remembered)
                } else if let Some(entry) = self.explored_buildings.get_mut(&b.entity_id) {
                    entry.1 = live_stamp;
                    Some(mask_shroud_building(entry.0))
                } else if state == FowState::Visible as u8 {
                    // Outer footprint corner is visible while center tile has never been seen:
                    // expose structure geometry only with neutral / 0 garrison.
                    let sanitized = sanitize_building_for_viewer(b, self.viewer_team, false);
                    self.explored_buildings
                        .insert(b.entity_id, (sanitized, live_stamp));
                    Some(sanitized)
                } else {
                    None
                }
            } else {
                if let Some(entry) = self.explored_buildings.get_mut(&b.entity_id) {
                    entry.1 = live_stamp;
                }
                None
            }
        } else {
            let state = building_fow_state(fow_slice, w, h, &b);
            if state == FowState::Visible as u8 {
                let sanitized = sanitize_building_for_viewer(b, self.viewer_team, false);
                self.explored_buildings
                    .insert(b.entity_id, (sanitized, live_stamp));
                Some(sanitized)
            } else if state == FowState::Shroud as u8 {
                if let Some(entry) = self.explored_buildings.get_mut(&b.entity_id) {
                    entry.1 = live_stamp;
                    Some(mask_shroud_building(entry.0))
                } else {
                    None
                }
            } else {
                if let Some(entry) = self.explored_buildings.get_mut(&b.entity_id) {
                    entry.1 = live_stamp;
                }
                None
            }
        }
    }

    /// Applies strict per-team FoW filtering to an omniscient tick view.
    pub fn filter_world(
        &mut self,
        world: &OmniscientTickView,
        team_fow: &[u8],
    ) -> FilteredTickView {
        let w = world.map_width;
        let h = world.map_height;
        let expected_cells = (w as usize) * (h as usize);
        let fow_grid = if self.viewer_team == OMNISCIENT_TEAM {
            vec![FowState::Visible as u8; expected_cells]
        } else if team_fow.len() == expected_cells {
            team_fow.to_vec()
        } else {
            vec![FowState::Unexplored as u8; expected_cells]
        };

        // 1. Units (strict FoW + stealth + garrison culling, intersected with authoritative sim mask)
        let use_unit_mask =
            self.viewer_team < 32 && world.unit_team_vis_mask.len() == world.units.len();
        let team_bit = if self.viewer_team < 32 {
            1u32 << self.viewer_team
        } else {
            0
        };
        let mut units = BTreeMap::new();
        for (idx, &u) in world.units.iter().enumerate() {
            let sim_allows = !use_unit_mask
                || u.team == self.viewer_team
                || (world.unit_team_vis_mask[idx] & team_bit) != 0;
            if sim_allows && is_unit_visible(&u, self.viewer_team, &fow_grid, w, h) {
                units.insert(u.entity_id, sanitize_unit_for_viewer(u, self.viewer_team));
            }
        }

        // 2. Buildings (live in Vision, frozen last-seen in Shroud, omitted in Unexplored)
        let team_civ_mem = world.team_last_seen_civ.get(&self.viewer_team);
        let stamp = self.next_stamp();
        let mut live_building_ids = BTreeSet::new();
        let mut buildings = BTreeMap::new();
        for &b in &world.buildings {
            live_building_ids.insert(b.entity_id);
            if let Some(vis_b) =
                self.filter_live_building(b, &fow_grid, w, h, team_civ_mem, stamp)
            {
                buildings.insert(b.entity_id, vis_b);
            }
        }
        // If a remembered enemy building was destroyed AND its footprint is currently Visible,
        // forget it so it disappears cleanly when scouted!
        let mut forget_ids = Vec::new();
        for (&bid, &(remembered, _)) in &self.explored_buildings {
            if !live_building_ids.contains(&bid) {
                let state = building_fow_state(&fow_grid, w, h, &remembered);
                if state == FowState::Visible as u8 {
                    forget_ids.push(bid);
                } else if state == FowState::Shroud as u8 {
                    buildings.insert(bid, mask_shroud_building(remembered));
                }
            }
        }
        for bid in forget_ids {
            self.explored_buildings.remove(&bid);
        }

        // 3. Scrap (strict live Vision only, intersected with authoritative sim mask)
        let use_scrap_mask =
            self.viewer_team < 32 && world.scrap_team_vis_mask.len() == world.scrap.len();
        let mut scrap = BTreeMap::new();
        for (idx, &s) in world.scrap.iter().enumerate() {
            let sim_allows = !use_scrap_mask || (world.scrap_team_vis_mask[idx] & team_bit) != 0;
            if sim_allows && is_scrap_visible(&s, self.viewer_team, &fow_grid, w, h) {
                scrap.insert(s.entity_id, s);
            }
        }

        // 4. Economy & production queues (own player + teammates' basic info, or all for omniscient)
        let players: Vec<PlayerEconomyState> = if self.viewer_team == OMNISCIENT_TEAM {
            world.players.clone()
        } else {
            world
                .players
                .iter()
                .copied()
                .filter(|p| p.team_id == self.viewer_team)
                .collect()
        };

        let mut production_queues = BTreeMap::new();
        for q in &world.production_queues {
            if self.viewer_team == OMNISCIENT_TEAM {
                production_queues.insert(q.building_id, q.clone());
            } else if let Some(b) = buildings.get(&q.building_id) {
                if b.owner == self.viewer_player_id {
                    production_queues.insert(q.building_id, q.clone());
                }
            }
        }

        // 5. Fire-and-forget ballistic FX culled to team live vision
        let shot_fx: Vec<ShotFxEvent> = world
            .shot_fx
            .iter()
            .copied()
            .filter(|e| {
                self.viewer_team == OMNISCIENT_TEAM
                    || e.team == self.viewer_team
                    || fow_at_quantized(&fow_grid, w, h, e.origin_x, e.origin_z)
                        == FowState::Visible as u8
                    || fow_at_quantized(&fow_grid, w, h, e.end_x, e.end_z)
                        == FowState::Visible as u8
            })
            .collect();

        let ballistics: Vec<FireBallisticEvent> = world
            .ballistics
            .iter()
            .copied()
            .filter(|e| is_ballistic_visible(e, self.viewer_team, &fow_grid, w, h))
            .collect();

        let impacts: Vec<ImpactEvent> = world
            .impacts
            .iter()
            .copied()
            .filter(|e| {
                if self.viewer_team == OMNISCIENT_TEAM {
                    return true;
                }
                let state = fow_at_quantized(&fow_grid, w, h, e.pos_x, e.pos_z);
                if e.kind == ProjectileKind::SmokeShell as u8 && e.flags == 0 {
                    // SmokeShell immediately spawns a SmokeCloud on the same tick before FoW
                    // refresh, transitioning its tile from Visible -> Shroud! Allow explored/visible.
                    state >= FowState::Shroud as u8
                } else {
                    state == FowState::Visible as u8
                }
            })
            .collect();

        // 6. Credit popups, tactical alerts, and artillery flares
        let credit_popups: Vec<CreditPopupFxEvent> = world
            .credit_popups
            .iter()
            .copied()
            .filter(|e| {
                self.viewer_team == OMNISCIENT_TEAM
                    || (e.team == self.viewer_team
                        && (self.viewer_player_id == NO_PLAYER
                            || e.player_id == NEUTRAL_ID
                            || e.player_id == self.viewer_player_id))
            })
            .collect();

        let tactical_alerts: Vec<TacticalAlertFxEvent> = world
            .tactical_alerts
            .iter()
            .copied()
            .filter(|e| {
                self.viewer_team == OMNISCIENT_TEAM
                    || (e.team == self.viewer_team
                        && (self.viewer_player_id == NO_PLAYER
                            || e.player_id == NEUTRAL_ID
                            || e.player_id == self.viewer_player_id))
            })
            .collect();

        let artillery_flares: Vec<ArtilleryFlareFxEvent> = world
            .artillery_flares
            .iter()
            .copied()
            .filter(|e| is_artillery_flare_visible(e, self.viewer_team, &fow_grid, w, h))
            .collect();

        let artillery_cooldown_sec = if self.viewer_player_id == NO_PLAYER {
            0.0
        } else {
            world.player_artillery_cooldown(self.viewer_player_id)
        };
        let smoke_cooldown_sec = if self.viewer_player_id == NO_PLAYER {
            0.0
        } else {
            world.player_smoke_cooldown(self.viewer_player_id)
        };
        let smoke_clouds: Vec<QuantizedSmokeCloud> = world
            .smoke_clouds
            .iter()
            .copied()
            .filter(|c| is_smoke_cloud_visible(c, self.viewer_team, &fow_grid, w, h))
            .collect();

        FilteredTickView {
            tick: world.tick,
            map_width: w,
            map_height: h,
            viewer_team: self.viewer_team,
            fow_grid,
            units,
            buildings,
            scrap,
            players,
            production_queues,
            shot_fx,
            ballistics,
            impacts,
            credit_popups,
            tactical_alerts,
            artillery_flares,
            artillery_cooldown_sec,
            smoke_cooldown_sec,
            smoke_clouds,
        }
    }

    /// Generates a `FullBaselineSnapshot` (for initial join, mid-match reconnect, or spectator switch)
    /// and resets the encoder's baseline state to match it.
    pub fn build_baseline(
        &mut self,
        world: &OmniscientTickView,
        team_fow: &[u8],
    ) -> FullBaselineSnapshot {
        let w = world.map_width;
        let h = world.map_height;
        let expected_cells = (w as usize) * (h as usize);
        let is_omni = self.viewer_team == OMNISCIENT_TEAM;
        let fow_slice: &[u8] = if !is_omni && team_fow.len() == expected_cells {
            team_fow
        } else {
            &[]
        };

        let fow_rle = if is_omni {
            self.sent_fow.clear();
            encode_fow_rle_uniform(expected_cells, FowState::Visible as u8)
        } else if fow_slice.len() == expected_cells {
            if self.sent_fow.len() == expected_cells {
                self.sent_fow.copy_from_slice(fow_slice);
            } else {
                self.sent_fow = fow_slice.to_vec();
            }
            encode_fow_rle(&self.sent_fow)
        } else {
            self.sent_fow.clear();
            self.sent_fow.resize(expected_cells, FowState::Unexplored as u8);
            encode_fow_rle_uniform(expected_cells, FowState::Unexplored as u8)
        };

        let stamp = self.next_stamp();
        self.sent_units.clear();
        self.sent_buildings.clear();
        self.sent_scrap.clear();
        self.sent_players.clear();
        self.sent_queues.clear();

        let use_unit_mask =
            self.viewer_team < 32 && world.unit_team_vis_mask.len() == world.units.len();
        let team_bit = if self.viewer_team < 32 {
            1u32 << self.viewer_team
        } else {
            0
        };
        let mut units = Vec::with_capacity(world.units.len());
        for (idx, &u) in world.units.iter().enumerate() {
            let sim_allows = !use_unit_mask
                || u.team == self.viewer_team
                || (world.unit_team_vis_mask[idx] & team_bit) != 0;
            if sim_allows && is_unit_visible(&u, self.viewer_team, fow_slice, w, h) {
                let su = sanitize_unit_for_viewer(u, self.viewer_team);
                self.sent_units.insert(su.entity_id, (su, stamp));
                units.push(su);
            }
        }

        let team_civ_mem = world.team_last_seen_civ.get(&self.viewer_team);
        let mut buildings = Vec::with_capacity(world.buildings.len());
        for &b in &world.buildings {
            if let Some(vis_b) =
                self.filter_live_building(b, fow_slice, w, h, team_civ_mem, stamp)
            {
                self.sent_buildings.insert(vis_b.entity_id, (vis_b, stamp));
                buildings.push(vis_b);
            }
        }
        if !is_omni && !self.explored_buildings.is_empty() {
            let mut forget_ids = Vec::new();
            for (&bid, &(remembered, lstamp)) in &self.explored_buildings {
                if lstamp != stamp {
                    let state = building_fow_state(fow_slice, w, h, &remembered);
                    if state == FowState::Visible as u8 {
                        forget_ids.push(bid);
                    } else if state == FowState::Shroud as u8 {
                        let mb = mask_shroud_building(remembered);
                        self.sent_buildings.insert(bid, (mb, stamp));
                        buildings.push(mb);
                    }
                }
            }
            for bid in forget_ids {
                self.explored_buildings.remove(&bid);
            }
        }

        let use_scrap_mask =
            self.viewer_team < 32 && world.scrap_team_vis_mask.len() == world.scrap.len();
        let mut scrap = Vec::with_capacity(world.scrap.len());
        for (idx, &s) in world.scrap.iter().enumerate() {
            let sim_allows = !use_scrap_mask || (world.scrap_team_vis_mask[idx] & team_bit) != 0;
            if sim_allows && is_scrap_visible(&s, self.viewer_team, fow_slice, w, h) {
                self.sent_scrap.insert(s.entity_id, (s, stamp));
                scrap.push(s);
            }
        }

        let mut players = Vec::new();
        for &p in &world.players {
            if is_omni || p.team_id == self.viewer_team {
                self.sent_players.insert(p.player_id, p);
                players.push(p);
            }
        }

        let mut production_queues = Vec::new();
        for q in &world.production_queues {
            let keep = if is_omni {
                true
            } else {
                self.sent_buildings
                    .get(&q.building_id)
                    .is_some_and(|&(b, _)| b.owner == self.viewer_player_id)
            };
            if keep {
                self.sent_queues.insert(q.building_id, (q.clone(), stamp));
                production_queues.push(q.clone());
            }
        }

        self.last_sent_tick = world.tick;
        // Force immediate cooldown sync on next DeltaSnapshot if player is currently on cooldown
        // (e.g. after mid-match reconnect), with zero overhead when cooldown == 0.0.
        let curr_cd = if self.viewer_player_id == NO_PLAYER {
            0.0
        } else {
            world.player_artillery_cooldown(self.viewer_player_id)
        };
        self.sent_artillery_cooldown = if self.viewer_player_id != NO_PLAYER && curr_cd > 0.0 {
            -1.0
        } else {
            0.0
        };
        let curr_smoke_cd = if self.viewer_player_id == NO_PLAYER {
            0.0
        } else {
            world.player_smoke_cooldown(self.viewer_player_id)
        };
        self.sent_smoke_cooldown = if self.viewer_player_id != NO_PLAYER && curr_smoke_cd > 0.0 {
            -1.0
        } else {
            0.0
        };
        self.had_smoke_clouds = false;

        FullBaselineSnapshot {
            tick: world.tick,
            map_width: w,
            map_height: h,
            viewer_team: self.viewer_team,
            fow_rle,
            players,
            production_queues,
            units,
            buildings,
            scrap,
        }
    }

    /// Generates a FoW-culled, interest-tiered `DeltaSnapshot` relative to `self.last_sent_tick`.
    pub fn build_delta(&mut self, world: &OmniscientTickView, team_fow: &[u8]) -> DeltaSnapshot {
        self.build_delta_with_fow_patch(world, team_fow, None)
    }

    /// Zero-FoW-clone fast-path variant of [`Self::build_delta`] accepting an optional precomputed
    /// `(prev_tick, patch)` shared across all teammates on the same team.
    pub fn build_delta_with_fow_patch(
        &mut self,
        world: &OmniscientTickView,
        team_fow: &[u8],
        shared_team_fow_patch: Option<(u32, &[FowPatchRun])>,
    ) -> DeltaSnapshot {
        let w = world.map_width;
        let h = world.map_height;
        let expected_cells = (w as usize) * (h as usize);
        let is_omni = self.viewer_team == OMNISCIENT_TEAM;
        let base_tick = self.last_sent_tick;
        let stride = self.offscreen_stride_ticks.max(1);
        let flush_offscreen = world.tick.is_multiple_of(stride);

        let fow_slice: &[u8] = if !is_omni && team_fow.len() == expected_cells {
            team_fow
        } else {
            &[]
        };

        // 1. FoW incremental patch (in-place update of self.sent_fow: zero 147 KB heap alloc per tick!)
        let fow_patch = if is_omni {
            Vec::new()
        } else if fow_slice.len() == expected_cells && self.sent_fow.len() == expected_cells {
            if let Some((prev_tick, patch)) = shared_team_fow_patch {
                if base_tick == prev_tick {
                    if !patch.is_empty() {
                        let _ = apply_fow_patch(&mut self.sent_fow, patch);
                    }
                    patch.to_vec()
                } else {
                    let patch = compute_fow_patch(&self.sent_fow, fow_slice);
                    if !patch.is_empty() {
                        let _ = apply_fow_patch(&mut self.sent_fow, &patch);
                    }
                    patch
                }
            } else {
                let patch = compute_fow_patch(&self.sent_fow, fow_slice);
                if !patch.is_empty() {
                    let _ = apply_fow_patch(&mut self.sent_fow, &patch);
                }
                patch
            }
        } else {
            if fow_slice.len() == expected_cells {
                self.sent_fow = fow_slice.to_vec();
            } else {
                self.sent_fow.clear();
                self.sent_fow.resize(expected_cells, FowState::Unexplored as u8);
            }
            Vec::new()
        };

        let stamp = self.next_stamp();
        let team_bit = if self.viewer_team < 32 {
            1u32 << self.viewer_team
        } else {
            0
        };

        // 2. Units create / update (with interest tiering) / destroy (direct O(N) mark-and-sweep)
        let use_unit_mask =
            self.viewer_team < 32 && world.unit_team_vis_mask.len() == world.units.len();
        let mut units_created = Vec::new();
        let mut units_updated = Vec::new();
        let mut units_destroyed = Vec::new();

        let viewer_team = self.viewer_team;
        let camera = self.camera;
        for (idx, &u) in world.units.iter().enumerate() {
            let sim_allows = !use_unit_mask
                || u.team == viewer_team
                || (world.unit_team_vis_mask[idx] & team_bit) != 0;
            if !sim_allows || !is_unit_visible(&u, viewer_team, fow_slice, w, h) {
                continue;
            }
            let curr = sanitize_unit_for_viewer(u, viewer_team);
            match self.sent_units.get_mut(&curr.entity_id) {
                None => {
                    units_created.push(curr);
                    self.sent_units.insert(curr.entity_id, (curr, stamp));
                }
                Some(entry) => {
                    entry.1 = stamp;
                    if let Some(delta) = curr.diff_from(&entry.0) {
                        let high_priority =
                            is_unit_high_priority(viewer_team, &camera, &curr, delta.dirty_mask);
                        if high_priority || flush_offscreen {
                            units_updated.push(delta);
                            entry.0 = curr;
                        }
                    }
                }
            }
        }
        self.sent_units.retain(|&id, entry| {
            if entry.1 != stamp {
                units_destroyed.push(id);
                false
            } else {
                true
            }
        });
        if units_destroyed.len() > 1 {
            units_destroyed.sort_unstable();
        }

        // 3. Buildings create / update / destroy (live in Vision, frozen last-seen in Shroud)
        let team_civ_mem = world.team_last_seen_civ.get(&self.viewer_team);
        let mut buildings_created = Vec::new();
        let mut buildings_updated = Vec::new();
        let mut buildings_destroyed = Vec::new();

        for &b in &world.buildings {
            let Some(curr) = self.filter_live_building(b, fow_slice, w, h, team_civ_mem, stamp)
            else {
                continue;
            };
            match self.sent_buildings.get_mut(&curr.entity_id) {
                None => {
                    buildings_created.push(curr);
                    self.sent_buildings.insert(curr.entity_id, (curr, stamp));
                }
                Some(entry) => {
                    entry.1 = stamp;
                    if let Some(delta) = curr.diff_from(&entry.0) {
                        buildings_updated.push(delta);
                        entry.0 = curr;
                    }
                }
            }
        }
        if !is_omni && !self.explored_buildings.is_empty() {
            let mut forget_ids = Vec::new();
            for (&bid, &(remembered, lstamp)) in &self.explored_buildings {
                if lstamp != stamp {
                    let state = building_fow_state(fow_slice, w, h, &remembered);
                    if state == FowState::Visible as u8 {
                        forget_ids.push(bid);
                    } else if state == FowState::Shroud as u8 {
                        let curr = mask_shroud_building(remembered);
                        match self.sent_buildings.get_mut(&bid) {
                            None => {
                                buildings_created.push(curr);
                                self.sent_buildings.insert(bid, (curr, stamp));
                            }
                            Some(entry) => {
                                entry.1 = stamp;
                                if let Some(delta) = curr.diff_from(&entry.0) {
                                    buildings_updated.push(delta);
                                    entry.0 = curr;
                                }
                            }
                        }
                    }
                }
            }
            for bid in forget_ids {
                self.explored_buildings.remove(&bid);
            }
        }
        self.sent_buildings.retain(|&id, entry| {
            if entry.1 != stamp {
                buildings_destroyed.push(id);
                false
            } else {
                true
            }
        });
        if buildings_destroyed.len() > 1 {
            buildings_destroyed.sort_unstable();
        }

        // 4. Scrap create / update / destroy
        let use_scrap_mask =
            self.viewer_team < 32 && world.scrap_team_vis_mask.len() == world.scrap.len();
        let mut scrap_created = Vec::new();
        let mut scrap_updated = Vec::new();
        let mut scrap_destroyed = Vec::new();

        for (idx, &curr) in world.scrap.iter().enumerate() {
            let sim_allows = !use_scrap_mask || (world.scrap_team_vis_mask[idx] & team_bit) != 0;
            if !sim_allows || !is_scrap_visible(&curr, self.viewer_team, fow_slice, w, h) {
                continue;
            }
            match self.sent_scrap.get_mut(&curr.entity_id) {
                None => {
                    scrap_created.push(curr);
                    self.sent_scrap.insert(curr.entity_id, (curr, stamp));
                }
                Some(entry) => {
                    entry.1 = stamp;
                    if let Some(delta) = curr.diff_from(&entry.0) {
                        scrap_updated.push(delta);
                        entry.0 = curr;
                    }
                }
            }
        }
        self.sent_scrap.retain(|&id, entry| {
            if entry.1 != stamp {
                scrap_destroyed.push(id);
                false
            } else {
                true
            }
        });
        if scrap_destroyed.len() > 1 {
            scrap_destroyed.sort_unstable();
        }

        // 5. Economy changes
        let mut players_changed = Vec::new();
        for &p in &world.players {
            if (is_omni || p.team_id == self.viewer_team)
                && self.sent_players.get(&p.player_id) != Some(&p)
            {
                self.sent_players.insert(p.player_id, p);
                players_changed.push(p);
            }
        }

        // 6. Production queue changes
        let mut queues_changed = Vec::new();
        for q in &world.production_queues {
            let keep = if is_omni {
                true
            } else {
                self.sent_buildings
                    .get(&q.building_id)
                    .is_some_and(|&(b, st)| st == stamp && b.owner == self.viewer_player_id)
            };
            if !keep {
                continue;
            }
            match self.sent_queues.get_mut(&q.building_id) {
                None => {
                    self.sent_queues.insert(q.building_id, (q.clone(), stamp));
                    queues_changed.push(q.clone());
                }
                Some(entry) => {
                    entry.1 = stamp;
                    if entry.0 != *q {
                        entry.0 = q.clone();
                        queues_changed.push(q.clone());
                    }
                }
            }
        }
        let mut cleared_queues = Vec::new();
        self.sent_queues.retain(|&bid, entry| {
            if entry.1 != stamp {
                cleared_queues.push(bid);
                false
            } else {
                true
            }
        });
        if cleared_queues.len() > 1 {
            cleared_queues.sort_unstable();
        }
        for bid in cleared_queues {
            queues_changed.push(BuildingQueueState {
                building_id: bid,
                progress_q8: 0,
                queue: Vec::new(),
            });
        }

        // 7. Fire-and-forget FX filtered to viewer FoW/team
        let shot_fx: Vec<ShotFxEvent> = world
            .shot_fx
            .iter()
            .copied()
            .filter(|e| {
                is_omni
                    || e.team == self.viewer_team
                    || fow_at_quantized(fow_slice, w, h, e.origin_x, e.origin_z)
                        == FowState::Visible as u8
                    || fow_at_quantized(fow_slice, w, h, e.end_x, e.end_z)
                        == FowState::Visible as u8
            })
            .collect();

        let ballistics: Vec<FireBallisticEvent> = world
            .ballistics
            .iter()
            .copied()
            .filter(|e| is_ballistic_visible(e, self.viewer_team, fow_slice, w, h))
            .collect();

        let impacts: Vec<ImpactEvent> = world
            .impacts
            .iter()
            .copied()
            .filter(|e| {
                if is_omni {
                    return true;
                }
                let state = fow_at_quantized(fow_slice, w, h, e.pos_x, e.pos_z);
                if e.kind == ProjectileKind::SmokeShell as u8 && e.flags == 0 {
                    // SmokeShell immediately spawns a SmokeCloud on the same tick before FoW
                    // refresh, transitioning its tile from Visible -> Shroud! Allow explored/visible.
                    state >= FowState::Shroud as u8
                } else {
                    state == FowState::Visible as u8
                }
            })
            .collect();

        let credit_popups: Vec<CreditPopupFxEvent> = world
            .credit_popups
            .iter()
            .copied()
            .filter(|e| {
                is_omni
                    || (e.team == self.viewer_team
                        && (self.viewer_player_id == NO_PLAYER
                            || e.player_id == NEUTRAL_ID
                            || e.player_id == self.viewer_player_id))
            })
            .collect();

        let tactical_alerts: Vec<TacticalAlertFxEvent> = world
            .tactical_alerts
            .iter()
            .copied()
            .filter(|e| {
                is_omni
                    || (e.team == self.viewer_team
                        && (self.viewer_player_id == NO_PLAYER
                            || e.player_id == NEUTRAL_ID
                            || e.player_id == self.viewer_player_id))
            })
            .collect();

        let artillery_flares: Vec<ArtilleryFlareFxEvent> = world
            .artillery_flares
            .iter()
            .copied()
            .filter(|e| is_artillery_flare_visible(e, self.viewer_team, fow_slice, w, h))
            .collect();

        // 8. Local player's live artillery & smoke cooldowns + FoW-filtered active smoke clouds.
        // Trailing fields are positional on the wire (artillery_cooldown_sec -> smoke_cooldown_sec -> smoke_clouds),
        // so whenever a later field is emitted, earlier cooldowns carry the player's exact live values.
        let visible_smoke_clouds: Vec<QuantizedSmokeCloud> = world
            .smoke_clouds
            .iter()
            .copied()
            .filter(|c| is_smoke_cloud_visible(c, self.viewer_team, fow_slice, w, h))
            .collect();
        let emit_smoke_clouds = !visible_smoke_clouds.is_empty() || self.had_smoke_clouds;
        let smoke_clouds = if emit_smoke_clouds {
            self.had_smoke_clouds = !visible_smoke_clouds.is_empty();
            Some(visible_smoke_clouds)
        } else {
            None
        };

        let curr_arty_cd = if self.viewer_player_id == NO_PLAYER {
            0.0
        } else {
            world.player_artillery_cooldown(self.viewer_player_id)
        };
        let curr_smoke_cd = if self.viewer_player_id == NO_PLAYER {
            0.0
        } else {
            world.player_smoke_cooldown(self.viewer_player_id)
        };

        let smoke_cd_changed = self.viewer_player_id != NO_PLAYER
            && ((curr_smoke_cd - self.sent_smoke_cooldown).abs() >= 0.04
                || (curr_smoke_cd <= 0.0 && self.sent_smoke_cooldown != 0.0));
        let emit_smoke_cd = smoke_cd_changed || emit_smoke_clouds;

        let arty_cd_changed = self.viewer_player_id != NO_PLAYER
            && ((curr_arty_cd - self.sent_artillery_cooldown).abs() >= 0.04
                || (curr_arty_cd <= 0.0 && self.sent_artillery_cooldown != 0.0));
        let emit_arty_cd = arty_cd_changed || emit_smoke_cd;

        let artillery_cooldown_sec = if emit_arty_cd {
            if self.viewer_player_id != NO_PLAYER {
                self.sent_artillery_cooldown = curr_arty_cd;
            }
            Some(curr_arty_cd)
        } else {
            None
        };

        let smoke_cooldown_sec = if emit_smoke_cd {
            if self.viewer_player_id != NO_PLAYER {
                self.sent_smoke_cooldown = curr_smoke_cd;
            }
            Some(curr_smoke_cd)
        } else {
            None
        };

        self.last_sent_tick = world.tick;

        DeltaSnapshot {
            tick: world.tick,
            base_tick,
            players: players_changed,
            production_queues: queues_changed,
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
            credit_popups,
            tactical_alerts,
            artillery_flares,
            artillery_cooldown_sec,
            smoke_cooldown_sec,
            smoke_clouds,
        }
    }
}

#[inline]
fn is_unit_high_priority(
    viewer_team: u8,
    camera: &CameraViewport,
    unit: &QuantizedUnit,
    dirty_mask: u8,
) -> bool {
    // Enemy units are always full-rate when visible.
    if viewer_team == OMNISCIENT_TEAM || unit.team != viewer_team {
        return true;
    }
    // Combat / HP / stance / ammo state changes always replicate immediately.
    if (dirty_mask & (UNIT_DIRTY_HP | UNIT_DIRTY_FLAGS | UNIT_DIRTY_ROCKETS)) != 0 {
        return true;
    }
    let flags = unit.flags as u32;
    if (flags & (UNIT_FLAG_SHOOTING | UNIT_FLAG_FORTIFYING)) != 0 {
        return true;
    }
    // Units inside the client's camera viewport (+8 tile margin) replicate at full 20 Hz.
    camera.contains_with_margin(unit.pos_x, unit.pos_z, 8.0)
}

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
    pub last_shot_fx: Vec<ShotFxEvent>,
    pub last_ballistics: Vec<FireBallisticEvent>,
    pub last_impacts: Vec<ImpactEvent>,
    pub last_credit_popups: Vec<CreditPopupFxEvent>,
    pub last_tactical_alerts: Vec<TacticalAlertFxEvent>,
    pub last_artillery_flares: Vec<ArtilleryFlareFxEvent>,
    pub artillery_cooldown_sec: Option<f32>,
    pub smoke_cooldown_sec: Option<f32>,
    pub smoke_clouds: Vec<QuantizedSmokeCloud>,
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

        self.last_shot_fx.clear();
        self.last_ballistics.clear();
        self.last_impacts.clear();
        self.last_credit_popups.clear();
        self.last_tactical_alerts.clear();
        self.last_artillery_flares.clear();
        self.artillery_cooldown_sec = None;
        self.smoke_cooldown_sec = None;
        self.smoke_clouds.clear();
        Ok(())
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
        self.tick = delta.tick;
        Ok(())
    }
}
