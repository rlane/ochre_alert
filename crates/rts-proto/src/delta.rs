//! Strict per-team Fog-of-War culling, interest/priority tiering, and stateful delta encoding/decoding.

use std::collections::{BTreeMap, BTreeSet};

use rts_sim::sim::LastSeenCivState;
use rts_sim::types::{
    BuildingKind, FowState, BLDG_FLAG_CAPTURING, BLDG_FLAG_PRODUCING, BLDG_FLAG_RELOADING_HELI,
    BLDG_FLAG_REPAIRING_UNIT, BLDG_FLAG_RUINED, BLDG_FLAG_SELECTED, BLDG_FLAG_UNDER_CONSTRUCTION,
    NEUTRAL_ID, UNIT_FLAG_DOCKED, UNIT_FLAG_FORTIFYING, UNIT_FLAG_GARRISONED, UNIT_FLAG_HOLD_FIRE,
    UNIT_FLAG_LOF_BLOCKED, UNIT_FLAG_REVEALED, UNIT_FLAG_SELECTED, UNIT_FLAG_SHOOTING,
    UNIT_FLAG_STEALTH, UNIT_FLAG_SUPPRESSED,
};

use crate::codec::ProtoError;
use crate::fow::{apply_fow_patch, compute_fow_patch, decode_fow_rle, encode_fow_rle};
use crate::messages::{
    BuildingQueueState, CreditPopupFxEvent, DeltaSnapshot, FireBallisticEvent,
    FullBaselineSnapshot, ImpactEvent, PlayerEconomyState, QuantizedBuilding, QuantizedScrap,
    QuantizedUnit, ShotFxEvent, TacticalAlertFxEvent, NO_PLAYER, OMNISCIENT_TEAM, UNIT_DIRTY_FLAGS,
    UNIT_DIRTY_HP, UNIT_DIRTY_ROCKETS,
};
use crate::quant::{dequantize_coord, quantize_coord};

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
    // Keep rocket count visible for readability (DESIGN.md Section 6: rocket indicator on helicopters),
    // but zero for non-helicopters.
    if u.kind != rts_sim::UnitKind::Helicopter as u8 {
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
    sent_units: BTreeMap<u32, QuantizedUnit>,
    sent_buildings: BTreeMap<u32, QuantizedBuilding>,
    sent_scrap: BTreeMap<u32, QuantizedScrap>,
    sent_players: BTreeMap<u8, PlayerEconomyState>,
    sent_queues: BTreeMap<u32, BuildingQueueState>,
    /// Last-seen snapshot of non-friendly buildings remembered while in explored shroud.
    explored_buildings: BTreeMap<u32, QuantizedBuilding>,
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
            sent_units: BTreeMap::new(),
            sent_buildings: BTreeMap::new(),
            sent_scrap: BTreeMap::new(),
            sent_players: BTreeMap::new(),
            sent_queues: BTreeMap::new(),
            explored_buildings: BTreeMap::new(),
        }
    }

    /// Updates viewer team (e.g. spectator switching view) and clears shroud cache.
    pub fn set_viewer_team(&mut self, viewer_team: u8) {
        self.viewer_team = viewer_team;
        self.explored_buildings.clear();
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
        //    #27: Civilian buildings expose live team/owner/garrison_count/ruined in Visible tiles,
        //    retain sticky last-seen state (wired from `World::last_seen_civ` + `explored_buildings`)
        //    in Explored Shroud with zero live leaks, and remain omitted / neutral+0 in Unexplored.
        let team_civ_mem = world.team_last_seen_civ.get(&self.viewer_team);
        let mut live_building_ids = BTreeSet::new();
        let mut buildings = BTreeMap::new();
        for &b in &world.buildings {
            live_building_ids.insert(b.entity_id);
            let is_civ = b.kind == BuildingKind::CivilianSmall as u8
                || b.kind == BuildingKind::CivilianLarge as u8;
            if self.viewer_team == OMNISCIENT_TEAM || b.team == self.viewer_team {
                let sanitized = sanitize_building_for_viewer(b, self.viewer_team, true);
                if is_civ && self.viewer_team != OMNISCIENT_TEAM {
                    self.explored_buildings.insert(b.entity_id, sanitized);
                }
                buildings.insert(b.entity_id, sanitized);
            } else if is_civ {
                let state = building_fow_state(&fow_grid, w, h, &b);
                let center_state = fow_at_quantized(&fow_grid, w, h, b.pos_x, b.pos_z);
                if center_state == FowState::Visible as u8 {
                    let sanitized = sanitize_building_for_viewer(b, self.viewer_team, true);
                    self.explored_buildings.insert(b.entity_id, sanitized);
                    buildings.insert(b.entity_id, sanitized);
                } else if state >= FowState::Shroud as u8 {
                    if let Some(&ls) = team_civ_mem.and_then(|m| m.get(&b.entity_id)) {
                        let mut remembered = self
                            .explored_buildings
                            .get(&b.entity_id)
                            .copied()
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
                        self.explored_buildings.insert(b.entity_id, remembered);
                        buildings.insert(b.entity_id, remembered);
                    } else if let Some(&remembered) = self.explored_buildings.get(&b.entity_id) {
                        buildings.insert(b.entity_id, mask_shroud_building(remembered));
                    } else if state == FowState::Visible as u8 {
                        // Outer footprint corner is visible while center tile has never been seen:
                        // expose structure geometry only with neutral / 0 garrison.
                        let sanitized = sanitize_building_for_viewer(b, self.viewer_team, false);
                        self.explored_buildings.insert(b.entity_id, sanitized);
                        buildings.insert(b.entity_id, sanitized);
                    }
                }
            } else {
                let state = building_fow_state(&fow_grid, w, h, &b);
                if state == FowState::Visible as u8 {
                    let sanitized = sanitize_building_for_viewer(b, self.viewer_team, false);
                    self.explored_buildings.insert(b.entity_id, sanitized);
                    buildings.insert(b.entity_id, sanitized);
                } else if state == FowState::Shroud as u8 {
                    if let Some(&remembered) = self.explored_buildings.get(&b.entity_id) {
                        buildings.insert(b.entity_id, mask_shroud_building(remembered));
                    }
                }
            }
        }
        // If a remembered enemy building was destroyed AND its footprint is currently Visible,
        // forget it so it disappears cleanly when scouted!
        let mut forget_ids = Vec::new();
        for (&bid, &remembered) in &self.explored_buildings {
            if !live_building_ids.contains(&bid) {
                let state = building_fow_state(&fow_grid, w, h, &remembered);
                if state == FowState::Visible as u8 {
                    forget_ids.push(bid);
                } else if state == FowState::Shroud as u8 {
                    // Still remembered in shroud until scouted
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
            .filter(|e| {
                self.viewer_team == OMNISCIENT_TEAM
                    || e.team == self.viewer_team
                    || fow_at_quantized(&fow_grid, w, h, e.origin_x, e.origin_z)
                        == FowState::Visible as u8
            })
            .collect();

        let impacts: Vec<ImpactEvent> = world
            .impacts
            .iter()
            .copied()
            .filter(|e| {
                self.viewer_team == OMNISCIENT_TEAM
                    || fow_at_quantized(&fow_grid, w, h, e.pos_x, e.pos_z)
                        == FowState::Visible as u8
            })
            .collect();

        // 6. Credit popups & tactical alerts strictly masked to owning player / team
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
        }
    }

    /// Generates a `FullBaselineSnapshot` (for initial join, mid-match reconnect, or spectator switch)
    /// and resets the encoder's baseline state to match it.
    pub fn build_baseline(
        &mut self,
        world: &OmniscientTickView,
        team_fow: &[u8],
    ) -> FullBaselineSnapshot {
        let view = self.filter_world(world, team_fow);
        let fow_rle = encode_fow_rle(&view.fow_grid);

        self.last_sent_tick = view.tick;
        self.sent_fow = view.fow_grid;
        self.sent_units = view.units.clone();
        self.sent_buildings = view.buildings.clone();
        self.sent_scrap = view.scrap.clone();
        self.sent_players = view.players.iter().map(|p| (p.player_id, *p)).collect();
        self.sent_queues = view.production_queues.clone();

        FullBaselineSnapshot {
            tick: view.tick,
            map_width: view.map_width,
            map_height: view.map_height,
            viewer_team: view.viewer_team,
            fow_rle,
            players: view.players,
            production_queues: view.production_queues.into_values().collect(),
            units: view.units.into_values().collect(),
            buildings: view.buildings.into_values().collect(),
            scrap: view.scrap.into_values().collect(),
        }
    }

    /// Generates a FoW-culled, interest-tiered `DeltaSnapshot` relative to `self.last_sent_tick`.
    pub fn build_delta(&mut self, world: &OmniscientTickView, team_fow: &[u8]) -> DeltaSnapshot {
        let view = self.filter_world(world, team_fow);
        let base_tick = self.last_sent_tick;
        let stride = self.offscreen_stride_ticks.max(1);
        let flush_offscreen = view.tick.is_multiple_of(stride);

        // 1. FoW incremental patch
        let fow_patch = if self.sent_fow.len() == view.fow_grid.len() {
            compute_fow_patch(&self.sent_fow, &view.fow_grid)
        } else {
            Vec::new()
        };
        self.sent_fow = view.fow_grid;

        // 2. Units create / update (with interest tiering) / destroy
        let mut units_created = Vec::new();
        let mut units_updated = Vec::new();
        let mut units_destroyed = Vec::new();

        for (&id, &curr) in &view.units {
            match self.sent_units.get(&id).copied() {
                None => {
                    units_created.push(curr);
                    self.sent_units.insert(id, curr);
                }
                Some(prev) => {
                    if let Some(delta) = curr.diff_from(&prev) {
                        let high_priority = self.is_unit_high_priority(&curr, delta.dirty_mask);
                        if high_priority || flush_offscreen {
                            units_updated.push(delta);
                            self.sent_units.insert(id, curr);
                        }
                    }
                }
            }
        }
        for &old_id in self.sent_units.keys() {
            if !view.units.contains_key(&old_id) {
                units_destroyed.push(old_id);
            }
        }
        for id in &units_destroyed {
            self.sent_units.remove(id);
        }

        // 3. Buildings create / update / destroy
        let mut buildings_created = Vec::new();
        let mut buildings_updated = Vec::new();
        let mut buildings_destroyed = Vec::new();

        for (&id, &curr) in &view.buildings {
            match self.sent_buildings.get(&id).copied() {
                None => {
                    buildings_created.push(curr);
                    self.sent_buildings.insert(id, curr);
                }
                Some(prev) => {
                    if let Some(delta) = curr.diff_from(&prev) {
                        buildings_updated.push(delta);
                        self.sent_buildings.insert(id, curr);
                    }
                }
            }
        }
        for &old_id in self.sent_buildings.keys() {
            if !view.buildings.contains_key(&old_id) {
                buildings_destroyed.push(old_id);
            }
        }
        for id in &buildings_destroyed {
            self.sent_buildings.remove(id);
        }

        // 4. Scrap create / update / destroy
        let mut scrap_created = Vec::new();
        let mut scrap_updated = Vec::new();
        let mut scrap_destroyed = Vec::new();

        for (&id, &curr) in &view.scrap {
            match self.sent_scrap.get(&id).copied() {
                None => {
                    scrap_created.push(curr);
                    self.sent_scrap.insert(id, curr);
                }
                Some(prev) => {
                    if let Some(delta) = curr.diff_from(&prev) {
                        scrap_updated.push(delta);
                        self.sent_scrap.insert(id, curr);
                    }
                }
            }
        }
        for &old_id in self.sent_scrap.keys() {
            if !view.scrap.contains_key(&old_id) {
                scrap_destroyed.push(old_id);
            }
        }
        for id in &scrap_destroyed {
            self.sent_scrap.remove(id);
        }

        // 5. Economy changes
        let mut players_changed = Vec::new();
        for p in view.players {
            if self.sent_players.get(&p.player_id) != Some(&p) {
                self.sent_players.insert(p.player_id, p);
                players_changed.push(p);
            }
        }

        // 6. Production queue changes
        let mut queues_changed = Vec::new();
        for (bid, q) in &view.production_queues {
            if self.sent_queues.get(bid) != Some(q) {
                self.sent_queues.insert(*bid, q.clone());
                queues_changed.push(q.clone());
            }
        }
        let stale_queues: Vec<u32> = self
            .sent_queues
            .keys()
            .copied()
            .filter(|bid| !view.production_queues.contains_key(bid))
            .collect();
        for bid in stale_queues {
            self.sent_queues.remove(&bid);
            queues_changed.push(BuildingQueueState {
                building_id: bid,
                progress_q8: 0,
                queue: Vec::new(),
            });
        }

        self.last_sent_tick = view.tick;

        DeltaSnapshot {
            tick: view.tick,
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
            shot_fx: view.shot_fx,
            ballistics: view.ballistics,
            impacts: view.impacts,
            credit_popups: view.credit_popups,
            tactical_alerts: view.tactical_alerts,
        }
    }

    #[inline]
    fn is_unit_high_priority(&self, unit: &QuantizedUnit, dirty_mask: u8) -> bool {
        // Enemy units are always full-rate when visible.
        if self.viewer_team == OMNISCIENT_TEAM || unit.team != self.viewer_team {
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
        self.camera.contains_with_margin(unit.pos_x, unit.pos_z, 8.0)
    }
}

/// Client-side replicated state reconstructed from `FullBaselineSnapshot` + `DeltaSnapshot`s.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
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
        self.tick = delta.tick;
        Ok(())
    }
}
