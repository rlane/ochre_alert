//! Encodes ticks for clients: what each may see, by priority, as changes since the last snapshot.

use std::collections::hash_map::Entry;
use std::collections::{BTreeMap, HashMap};

use rts_sim::sim::LastSeenCivState;
use rts_sim::types::{
    FowState, BLDG_FLAG_RUINED, NEUTRAL_ID, UNIT_FLAG_FORTIFYING, UNIT_FLAG_SELECTED,
    UNIT_FLAG_SHOOTING, UNIT_FLAG_SUPPRESSED,
};
use rts_sim::view::BuildingSight;

use crate::fow::{
    apply_fow_patch, compute_fow_patch, encode_fow_rle, encode_fow_rle_uniform, FowPatchRun,
};
use crate::messages::{
    ArtilleryFlareFxEvent, BazookaLaserFxEvent, BuildingDelta, BuildingQueueState,
    CreditPopupFxEvent, DeltaSnapshot, FireBallisticEvent, FullBaselineSnapshot, ImpactEvent,
    NoiseFxEvent, PlayerEconomyState, QuantizedBuilding, QuantizedScrap, QuantizedSmokeCloud,
    QuantizedUnit, ScrapDelta, ShotFxEvent, TacticalAlertFxEvent, TileRun, UnitDelta, NO_PLAYER,
    OMNISCIENT_TEAM, UNIT_DIRTY_FLAGS, UNIT_DIRTY_HP, UNIT_DIRTY_ROCKETS,
};
use crate::quant::quantize_coord;
use crate::sight::{building_kind, mask_enemy_building, TeamSight};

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
    /// Which teams the simulation lets see each unit (bit `t` = team `t`). A unit must also pass
    /// [`TeamSight::sees_unit`]. Empty = only that counts.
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
    /// Launches of this tick.
    pub ballistics: Vec<FireBallisticEvent>,
    /// What came into sight of some teams after its launch, and those teams (bit `t` = team `t`).
    /// The viewer gets it as if it had been launched there, and doesn't learn where from.
    pub sighted_ballistics: Vec<(FireBallisticEvent, u32)>,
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
    /// Flattened crops that each watching team knows of, and all of them for `OMNISCIENT_TEAM`.
    /// Tiles are only ever added, at the end.
    pub team_flattened_crops: BTreeMap<u8, Vec<u32>>,
    /// Gunfire of this tick, and which teams hear it (bit `t` = team `t`).
    pub noises: Vec<(NoiseFxEvent, u32)>,
    /// Active bazooka laser-pointer aiming beams of this tick.
    pub bazooka_lasers: Vec<BazookaLaserFxEvent>,
}

impl OmniscientTickView {
    /// Seconds until the player can call artillery again, or `0.0` when ready.
    pub fn player_artillery_cooldown(&self, player_id: u8) -> f32 {
        cooldown_of(&self.player_artillery_cooldowns, player_id)
    }

    /// Seconds until the player can call smoke again, or `0.0` when ready.
    pub fn player_smoke_cooldown(&self, player_id: u8) -> f32 {
        cooldown_of(&self.player_smoke_cooldowns, player_id)
    }
}

fn cooldown_of(cooldowns: &[(u8, f32)], player_id: u8) -> f32 {
    let entry = cooldowns.iter().find(|&&(id, _)| id == player_id);
    entry.map_or(0.0, |&(_, seconds)| seconds.max(0.0))
}

/// Wire bit `0x0100` in [`QuantizedUnit::flags`] carrying `UNIT_FLAG_SUPPRESSED` (`0x0001_0000`).
///
/// Client-local `UNIT_FLAG_SELECTED` (`0x0100`) is never transmitted over the wire, so reusing
/// bit `0x0100` preserves the 22-byte `QuantizedUnit` layout and `.oareplay` binary compatibility.
/// Clients unpack wire bit `0x0100` back to ABI bit `0x0001_0000` before applying local selection.
pub const WIRE_UNIT_FLAG_SUPPRESSED: u16 = 0x0100;

/// Authoritative `rts-sim` ABI bit for `UNIT_FLAG_SUPPRESSED` (`0x0001_0000`).
pub const SIM_UNIT_FLAG_SUPPRESSED: u32 = UNIT_FLAG_SUPPRESSED;

/// Wire bit `0x0200` in [`QuantizedUnit::flags`] carrying `UNIT_FLAG_BAZOOKA_MODE` (`0x0004_0000`)
/// strictly for `UnitKind::Infantry` (bit `0x0200` is `UNIT_FLAG_LOW_AMMO`, which is Helicopter-only).
pub const WIRE_UNIT_FLAG_BAZOOKA_MODE: u16 = 0x0200;

/// Authoritative `rts-sim` ABI bit for `UNIT_FLAG_BAZOOKA_MODE` (`0x0004_0000`).
pub const SIM_UNIT_FLAG_BAZOOKA_MODE: u32 = rts_sim::UNIT_FLAG_BAZOOKA_MODE;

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

/// Like [`pack_unit_wire_flags`], and also packs `UNIT_FLAG_BAZOOKA_MODE` into bit `0x0200` for
/// `UnitKind::Infantry`.
#[inline]
pub const fn pack_unit_wire_flags_for_kind(kind: u8, sim_flags: u32) -> u16 {
    let mut wire = pack_unit_wire_flags(sim_flags);
    if kind == rts_sim::UnitKind::Infantry as u8 {
        wire &= !WIRE_UNIT_FLAG_BAZOOKA_MODE;
        if (sim_flags & SIM_UNIT_FLAG_BAZOOKA_MODE) != 0 {
            wire |= WIRE_UNIT_FLAG_BAZOOKA_MODE;
        }
    }
    wire
}

/// What the client was last told about each entity of one type.
#[derive(Debug, Clone)]
struct Replicated<T> {
    sent: HashMap<u32, Sent<T>>,
}

#[derive(Debug, Clone)]
struct Sent<T> {
    value: T,
    /// Whether the client still sees the entity this tick.
    seen: bool,
}

impl<T> Default for Replicated<T> {
    fn default() -> Self {
        Self {
            sent: HashMap::new(),
        }
    }
}

impl<T: Copy> Replicated<T> {
    /// Reports what changed about an entity that the client sees this tick. `diff` compares it
    /// with what was last sent, and may return `None` to put off sending the change.
    #[inline]
    fn update<D>(
        &mut self,
        id: u32,
        value: T,
        diff: impl FnOnce(&T) -> Option<D>,
        changes: &mut Changes<T, D>,
    ) {
        match self.sent.entry(id) {
            Entry::Vacant(entry) => {
                entry.insert(Sent { value, seen: true });
                changes.created.push(value);
            }
            Entry::Occupied(mut entry) => {
                let sent = entry.get_mut();
                sent.seen = true;
                if let Some(delta) = diff(&sent.value) {
                    changes.updated.push(delta);
                    sent.value = value;
                }
            }
        }
    }
}

impl<T> Replicated<T> {
    /// Forgets all entities that were not seen since the last call, and returns their IDs.
    fn sweep(&mut self) -> Vec<u32> {
        let mut destroyed = Vec::new();
        self.sent.retain(|&id, sent| {
            let seen = std::mem::take(&mut sent.seen);
            if !seen {
                destroyed.push(id);
            }
            seen
        });
        destroyed.sort_unstable();
        destroyed
    }
}

/// What changed for the client among the entities of one type.
struct Changes<T, D> {
    created: Vec<T>,
    updated: Vec<D>,
    destroyed: Vec<u32>,
}

impl<T, D> Default for Changes<T, D> {
    fn default() -> Self {
        Self {
            created: Vec::new(),
            updated: Vec::new(),
            destroyed: Vec::new(),
        }
    }
}

/// What changed about the lasting state of the world, as opposed to momentary effects.
struct StateChanges {
    units: Changes<QuantizedUnit, UnitDelta>,
    buildings: Changes<QuantizedBuilding, BuildingDelta>,
    scrap: Changes<QuantizedScrap, ScrapDelta>,
    players: Vec<PlayerEconomyState>,
    production_queues: Vec<BuildingQueueState>,
    flattened_crops: Vec<TileRun>,
}

/// A building of another team as the viewer last saw it.
#[derive(Debug, Clone, Copy)]
struct RememberedBuilding {
    building: QuantizedBuilding,
    /// Whether it still existed this tick. The viewer finds out only by looking.
    exists: bool,
}

/// Encodes the world for one client: only what it may see, and only what changed.
#[derive(Debug, Clone)]
pub struct ClientDeltaEncoder {
    pub viewer_player_id: u8,
    pub viewer_team: u8,
    pub camera: CameraViewport,
    /// Movement of friendly units outside the camera is sent every this many ticks.
    pub offscreen_stride_ticks: u32,
    pub last_sent_tick: u32,
    sent_fow: Vec<u8>,
    sent_units: Replicated<QuantizedUnit>,
    sent_buildings: Replicated<QuantizedBuilding>,
    sent_scrap: Replicated<QuantizedScrap>,
    sent_players: HashMap<u8, PlayerEconomyState>,
    sent_queues: Replicated<BuildingQueueState>,
    /// How many of the flattened crops that the viewer knows of were sent.
    sent_flattened_crops: usize,
    /// Ordered, so that the same match always encodes to the same bytes.
    remembered_buildings: BTreeMap<u32, RememberedBuilding>,
    /// Last cooldowns sent. Negative if the client does not know the current one.
    sent_artillery_cooldown: f32,
    sent_smoke_cooldown: f32,
    /// Whether the last delta had smoke clouds. If so, the next one must say that they are gone.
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
            sent_fow: Vec::new(),
            sent_units: Replicated::default(),
            sent_buildings: Replicated::default(),
            sent_scrap: Replicated::default(),
            sent_players: HashMap::new(),
            sent_queues: Replicated::default(),
            sent_flattened_crops: 0,
            remembered_buildings: BTreeMap::new(),
            sent_artillery_cooldown: 0.0,
            sent_smoke_cooldown: 0.0,
            had_smoke_clouds: false,
        }
    }

    /// Switches a spectator to the view of another team.
    pub fn set_viewer_team(&mut self, viewer_team: u8) {
        self.viewer_team = viewer_team;
        self.remembered_buildings.clear();
        self.sent_fow.clear();
    }

    /// Forgets what the client was sent, but not which buildings it has scouted.
    pub fn reset_for_reconnect(&mut self) {
        self.last_sent_tick = 0;
        self.sent_fow.clear();
        self.forget_sent_state();
        self.sent_artillery_cooldown = -1.0;
        self.sent_smoke_cooldown = -1.0;
        self.had_smoke_clouds = false;
    }

    fn forget_sent_state(&mut self) {
        self.sent_units.sent.clear();
        self.sent_buildings.sent.clear();
        self.sent_scrap.sent.clear();
        self.sent_players.clear();
        self.sent_queues.sent.clear();
        self.sent_flattened_crops = 0;
    }

    /// Encodes everything the viewer sees, for a client that just joined, reconnected or switched
    /// its view. Later deltas build on it.
    pub fn build_baseline(
        &mut self,
        world: &OmniscientTickView,
        team_fow: &[u8],
    ) -> FullBaselineSnapshot {
        let (w, h) = (world.map_width, world.map_height);
        let sight = TeamSight::new(self.viewer_team, team_fow, w, h);
        let cells = usize::from(w) * usize::from(h);
        self.sent_fow.clear();
        let fow_rle = if sight.is_omniscient() {
            encode_fow_rle_uniform(cells, FowState::Visible as u8)
        } else if let Some(fow) = sight.fow() {
            self.sent_fow.extend_from_slice(fow);
            encode_fow_rle(fow)
        } else {
            self.sent_fow.resize(cells, FowState::Unexplored as u8);
            encode_fow_rle_uniform(cells, FowState::Unexplored as u8)
        };

        self.forget_sent_state();
        let changes = self.update_state(world, &sight);
        self.last_sent_tick = world.tick;
        // Baselines have no cooldowns, so make the next delta send any that are running.
        let (artillery, smoke) = self.cooldowns(world);
        self.sent_artillery_cooldown = if artillery > 0.0 { -1.0 } else { 0.0 };
        self.sent_smoke_cooldown = if smoke > 0.0 { -1.0 } else { 0.0 };
        self.had_smoke_clouds = false;

        FullBaselineSnapshot {
            tick: world.tick,
            map_width: w,
            map_height: h,
            viewer_team: self.viewer_team,
            fow_rle,
            players: changes.players,
            production_queues: changes.production_queues,
            units: changes.units.created,
            buildings: changes.buildings.created,
            scrap: changes.scrap.created,
            flattened_crops: changes.flattened_crops,
        }
    }

    /// Encodes what changed for the viewer since the last snapshot.
    pub fn build_delta(&mut self, world: &OmniscientTickView, team_fow: &[u8]) -> DeltaSnapshot {
        self.build_delta_with_fow_patch(world, team_fow, None)
    }

    /// [`Self::build_delta`] with the Fog of War changes since `shared_fow_patch.0`, if known.
    /// Teammates can share those instead of computing them one by one.
    pub fn build_delta_with_fow_patch(
        &mut self,
        world: &OmniscientTickView,
        team_fow: &[u8],
        shared_fow_patch: Option<(u32, &[FowPatchRun])>,
    ) -> DeltaSnapshot {
        let sight = TeamSight::new(
            self.viewer_team,
            team_fow,
            world.map_width,
            world.map_height,
        );
        let base_tick = self.last_sent_tick;
        let fow_patch = self.update_fow(world, &sight, shared_fow_patch);
        let changes = self.update_state(world, &sight);

        let me = self.viewer_player_id;
        let smoke_clouds = visible(&world.smoke_clouds, |c| sight.sees_smoke(c));
        let noises = events_for(&world.noises, self.viewer_team);
        let bazooka_lasers = visible(&world.bazooka_lasers, |e| sight.sees_bazooka_laser(e));
        let mut ballistics = visible(&world.ballistics, |e| sight.sees_ballistic(e));
        ballistics.extend(events_for(&world.sighted_ballistics, self.viewer_team));
        let emit_smoke_clouds = !smoke_clouds.is_empty()
            || self.had_smoke_clouds
            || !noises.is_empty()
            || !bazooka_lasers.is_empty();
        self.had_smoke_clouds = !smoke_clouds.is_empty();

        // These fields are positional on the wire: each one needs those before it.
        let (artillery, smoke) = self.cooldowns(world);
        let emit_smoke = emit_smoke_clouds || cooldown_changed(self.sent_smoke_cooldown, smoke);
        let emit_artillery =
            emit_smoke || cooldown_changed(self.sent_artillery_cooldown, artillery);
        if emit_smoke {
            self.sent_smoke_cooldown = smoke;
        }
        if emit_artillery {
            self.sent_artillery_cooldown = artillery;
        }

        self.last_sent_tick = world.tick;
        DeltaSnapshot {
            tick: world.tick,
            base_tick,
            players: changes.players,
            production_queues: changes.production_queues,
            fow_patch,
            units_created: changes.units.created,
            units_updated: changes.units.updated,
            units_destroyed: changes.units.destroyed,
            buildings_created: changes.buildings.created,
            buildings_updated: changes.buildings.updated,
            buildings_destroyed: changes.buildings.destroyed,
            scrap_created: changes.scrap.created,
            scrap_updated: changes.scrap.updated,
            scrap_destroyed: changes.scrap.destroyed,
            shot_fx: visible(&world.shot_fx, |e| sight.sees_shot(e)),
            ballistics,
            impacts: visible(&world.impacts, |e| sight.sees_impact(e)),
            flattened_crops: changes.flattened_crops,
            credit_popups: visible(&world.credit_popups, |e| {
                sight.hears_player(me, e.team, e.player_id)
            }),
            tactical_alerts: visible(&world.tactical_alerts, |e| {
                sight.hears_player(me, e.team, e.player_id)
            }),
            artillery_flares: visible(&world.artillery_flares, |e| sight.sees_flare(e)),
            artillery_cooldown_sec: emit_artillery.then_some(artillery),
            smoke_cooldown_sec: emit_smoke.then_some(smoke),
            smoke_clouds: emit_smoke_clouds.then_some(smoke_clouds),
            noises,
            bazooka_lasers,
        }
    }

    /// The viewer's artillery and smoke cooldowns. Spectators have none.
    fn cooldowns(&self, world: &OmniscientTickView) -> (f32, f32) {
        if self.viewer_player_id == NO_PLAYER {
            return (0.0, 0.0);
        }
        (
            world.player_artillery_cooldown(self.viewer_player_id),
            world.player_smoke_cooldown(self.viewer_player_id),
        )
    }

    fn update_fow(
        &mut self,
        world: &OmniscientTickView,
        sight: &TeamSight,
        shared_patch: Option<(u32, &[FowPatchRun])>,
    ) -> Vec<FowPatchRun> {
        if sight.is_omniscient() {
            return Vec::new();
        }
        let cells = usize::from(world.map_width) * usize::from(world.map_height);
        let Some(fow) = sight.fow() else {
            self.sent_fow.clear();
            self.sent_fow.resize(cells, FowState::Unexplored as u8);
            return Vec::new();
        };
        if self.sent_fow.len() != cells {
            self.sent_fow = fow.to_vec();
            return Vec::new();
        }
        let patch = match shared_patch {
            Some((from_tick, patch)) if from_tick == self.last_sent_tick => patch.to_vec(),
            _ => compute_fow_patch(&self.sent_fow, fow),
        };
        // Patches of the right size always apply.
        let _ = apply_fow_patch(&mut self.sent_fow, &patch);
        patch
    }

    /// Finds what the viewer sees now, and how that differs from what it was sent.
    fn update_state(&mut self, world: &OmniscientTickView, sight: &TeamSight) -> StateChanges {
        let units = self.update_units(world, sight);
        let buildings = self.update_buildings(world, sight);

        let mut scrap = Changes::default();
        for (i, &pile) in world.scrap.iter().enumerate() {
            if self.sim_allows(&world.scrap_team_vis_mask, i) && sight.sees_scrap(&pile) {
                let diff = |sent: &QuantizedScrap| pile.diff_from(sent);
                self.sent_scrap
                    .update(pile.entity_id, pile, diff, &mut scrap);
            }
        }
        scrap.destroyed = self.sent_scrap.sweep();

        let mut players = Vec::new();
        for &p in &world.players {
            let is_known = sight.is_omniscient() || p.team_id == self.viewer_team;
            if is_known && self.sent_players.insert(p.player_id, p) != Some(p) {
                players.push(p);
            }
        }
        StateChanges {
            units,
            buildings,
            scrap,
            players,
            production_queues: self.update_queues(world, sight),
            flattened_crops: self.update_flattened_crops(world),
        }
    }

    fn update_flattened_crops(&mut self, world: &OmniscientTickView) -> Vec<TileRun> {
        let Some(known) = world.team_flattened_crops.get(&self.viewer_team) else {
            return Vec::new();
        };
        let new = known.get(self.sent_flattened_crops..).unwrap_or_default();
        self.sent_flattened_crops = known.len();
        TileRun::cover(new)
    }

    /// Whether the simulation lets the viewer's team see entity `i`. It works with exact positions
    /// and knows about smoke. Without a mask, only the Fog of War grid counts.
    #[inline]
    fn sim_allows(&self, masks: &[u32], i: usize) -> bool {
        self.viewer_team >= 32
            || masks
                .get(i)
                .is_none_or(|mask| mask & (1 << self.viewer_team) != 0)
    }

    fn update_units(
        &mut self,
        world: &OmniscientTickView,
        sight: &TeamSight,
    ) -> Changes<QuantizedUnit, UnitDelta> {
        let (team, camera) = (self.viewer_team, self.camera);
        let flush_offscreen = world
            .tick
            .is_multiple_of(self.offscreen_stride_ticks.max(1));
        let mut changes = Changes::default();
        for (i, &unit) in world.units.iter().enumerate() {
            let allowed = unit.team == team || self.sim_allows(&world.unit_team_vis_mask, i);
            if !allowed || !sight.sees_unit(&unit) {
                continue;
            }
            let unit = sight.mask_unit(unit);
            let diff = |sent: &QuantizedUnit| {
                unit.diff_from(sent).filter(|delta| {
                    flush_offscreen || is_unit_high_priority(team, &camera, &unit, delta.dirty_mask)
                })
            };
            self.sent_units
                .update(unit.entity_id, unit, diff, &mut changes);
        }
        changes.destroyed = self.sent_units.sweep();
        changes
    }

    fn update_buildings(
        &mut self,
        world: &OmniscientTickView,
        sight: &TeamSight,
    ) -> Changes<QuantizedBuilding, BuildingDelta> {
        let last_seen = world.team_last_seen_civ.get(&self.viewer_team);
        let mut changes = Changes::default();
        for &b in &world.buildings {
            let last_seen = last_seen.and_then(|m| m.get(&b.entity_id)).copied();
            if let Some(b) = self.view_building(b, sight, last_seen) {
                let diff = |sent: &QuantizedBuilding| b.diff_from(sent);
                self.sent_buildings
                    .update(b.entity_id, b, diff, &mut changes);
            }
        }

        // The viewer still remembers buildings that were destroyed out of its sight.
        let viewer_team = self.viewer_team;
        let sent = &mut self.sent_buildings;
        self.remembered_buildings.retain(|&id, memory| {
            if std::mem::take(&mut memory.exists) {
                return true;
            }
            let state = sight.state_of_building(&memory.building);
            if state == FowState::Shroud as u8 {
                let b = as_remembered(memory.building, viewer_team);
                sent.update(id, b, |sent| b.diff_from(sent), &mut changes);
            }
            state != FowState::Visible as u8
        });
        changes.destroyed = self.sent_buildings.sweep();
        changes
    }

    /// An existing building as the viewer sees or remembers it, or `None` if it knows nothing.
    fn view_building(
        &mut self,
        b: QuantizedBuilding,
        sight: &TeamSight,
        last_seen: Option<LastSeenCivState>,
    ) -> Option<QuantizedBuilding> {
        if let Some(memory) = self.remembered_buildings.get_mut(&b.entity_id) {
            memory.exists = true;
        }
        if sight.is_omniscient() {
            return Some(sight.mask_building(b, BuildingSight::Live));
        }
        let kind = building_kind(&b);
        let is_civilian = kind.is_civilian();
        let is_bridge = kind.is_bridge();
        let remembers_state = is_civilian || is_bridge;
        if b.team == self.viewer_team {
            let seen = sight.mask_building(b, BuildingSight::Live);
            if is_civilian {
                self.remember(seen);
            }
            return Some(seen);
        }

        let state = sight.state_of_building(&b);
        // The garrison shows only if the middle of the building is in sight.
        let is_live = if is_civilian {
            sight.state_at(b.pos_x, b.pos_z) == FowState::Visible as u8
        } else {
            state == FowState::Visible as u8
        };
        if is_live {
            let seen = sight.mask_building(b, BuildingSight::Live);
            self.remember(seen);
            return Some(seen);
        }
        if state == FowState::Unexplored as u8 && !(is_bridge && last_seen.is_some()) {
            return None;
        }
        let memory = self.remembered_buildings.get(&b.entity_id);
        let memory = memory.map(|m| m.building);
        if remembers_state && last_seen.is_some() {
            let sanitized = last_seen.map(|s| {
                if s.team == self.viewer_team {
                    LastSeenCivState {
                        team: NEUTRAL_ID,
                        owner: NEUTRAL_ID,
                        garrison_count: 0,
                        ruined: s.ruined,
                    }
                } else {
                    s
                }
            });
            let known = BuildingSight::Remembered(sanitized);
            let mut seen = mask_enemy_building(memory.unwrap_or(b), known);
            if is_bridge {
                if (seen.flags & BLDG_FLAG_RUINED) != 0 {
                    seen.hp = 0;
                } else if seen.hp == 0 {
                    seen.hp = b.hp.max(1);
                }
            }
            self.remember(seen);
            Some(seen)
        } else if let Some(memory) = memory {
            let seen = as_remembered(memory, self.viewer_team);
            if is_civilian && memory.team == self.viewer_team {
                self.remember(seen);
            }
            Some(seen)
        } else if state == FowState::Visible as u8 {
            // Only a corner is in sight: the building shows, but not who is in it.
            let seen = sight.mask_building(b, BuildingSight::Remembered(None));
            self.remember(seen);
            Some(seen)
        } else {
            None
        }
    }

    fn remember(&mut self, building: QuantizedBuilding) {
        let memory = RememberedBuilding {
            building,
            exists: true,
        };
        self.remembered_buildings.insert(building.entity_id, memory);
    }

    /// Players see the queues of their own buildings, and omniscient spectators see all.
    fn update_queues(
        &mut self,
        world: &OmniscientTickView,
        sight: &TeamSight,
    ) -> Vec<BuildingQueueState> {
        let mut changed = Vec::new();
        for queue in &world.production_queues {
            let id = queue.building_id;
            let building = self.sent_buildings.sent.get(&id);
            let is_own = building.is_some_and(|b| b.value.owner == self.viewer_player_id);
            if !sight.is_omniscient() && !is_own {
                continue;
            }
            match self.sent_queues.sent.get_mut(&id) {
                Some(sent) if sent.value == *queue => sent.seen = true,
                _ => {
                    let value = queue.clone();
                    self.sent_queues.sent.insert(id, Sent { value, seen: true });
                    changed.push(queue.clone());
                }
            }
        }
        let cleared = self.sent_queues.sweep().into_iter();
        changed.extend(cleared.map(|building_id| BuildingQueueState {
            building_id,
            progress_q8: 0,
            queue: Vec::new(),
        }));
        changed
    }
}

/// A building of another team that the viewer has seen, but does not see now.
fn as_remembered(b: QuantizedBuilding, viewer_team: u8) -> QuantizedBuilding {
    let kind = building_kind(&b);
    if kind.is_bridge() {
        return b; // Already as last seen (preserves ruined flag, hp and progress).
    }
    if kind.is_civilian() {
        if b.team == viewer_team {
            let ruined = (b.flags & BLDG_FLAG_RUINED) != 0;
            mask_enemy_building(
                b,
                BuildingSight::Remembered(Some(LastSeenCivState {
                    team: NEUTRAL_ID,
                    owner: NEUTRAL_ID,
                    garrison_count: 0,
                    ruined,
                })),
            )
        } else {
            b // Already as last seen.
        }
    } else {
        mask_enemy_building(b, BuildingSight::Remembered(None))
    }
}

fn visible<T: Copy>(events: &[T], is_visible: impl Fn(&T) -> bool) -> Vec<T> {
    events.iter().copied().filter(is_visible).collect()
}

/// The events whose mask has the bit of `team`.
fn events_for<T: Copy>(events: &[(T, u32)], team: u8) -> Vec<T> {
    let bit = 1_u32.checked_shl(u32::from(team)).unwrap_or(0);
    let for_team = events.iter().filter(|(_, teams)| teams & bit != 0);
    for_team.map(|&(event, _)| event).collect()
}

fn cooldown_changed(sent: f32, now: f32) -> bool {
    (now - sent).abs() >= 0.04 || (now <= 0.0 && sent != 0.0)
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
