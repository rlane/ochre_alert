//! Per-team parallel Fog of War, elevation line-of-sight, and stealth visibility queries.

#[cfg(feature = "parallel")]
use rayon::prelude::*;
use serde::{Deserialize, Serialize};

use crate::bits::{set_bits, word_masks};
use crate::soa::{BuildingStore, ScrapStore, UnitStore};
use crate::terrain::TerrainGrid;
use crate::types::{
    BuildingKind, FowState, SmokeCloud, TerrainCell, UnitKind, BLDG_FLAG_ALIVE, MAX_SMOKE_CLOUDS,
    MAX_TEAMS, NEUTRAL_ID, SCRAP_FLAG_ACTIVE, UNIT_FLAG_ALIVE, UNIT_FLAG_DOCKED,
    UNIT_FLAG_GARRISONED, UNIT_FLAG_REVEALED, UNIT_FLAG_STEALTH,
};
use crate::vars::GameVars;

/// FoW grid cell shift (`1 << 1` = 2 world tiles per FoW cell -> `128x128` per team).
const FOW_SHIFT: u32 = 1;

/// Where along a sightline to look for cliffs that block it.
const SIGHTLINE_STEPS: [f32; 3] = [0.25, 0.5, 0.75];

/// Vision emitter collected per team for parallel FoW stamping.
#[derive(Debug, Clone, Copy)]
struct VisionEmitter {
    id: u32,
    x: f32,
    z: f32,
    y: f32,
    radius: f32,
    is_air: bool,
}

/// Per-team explored shroud and live vision bitgrids.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FowSystem {
    pub team_count: usize,
    pub fow_w: usize,
    pub fow_h: usize,
    /// Per-team combined `FowState as u8` grid (`0=Unexplored`, `1=Shroud`, `2=Visible`).
    teams: Vec<Vec<u8>>,
    /// The team that a cheat lets see the whole map.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    revealed_team: Option<u8>,
    /// Kept from earlier updates to save time; never affects results.
    #[serde(skip)]
    cache: VisionCache,
}

#[derive(Debug, Clone, Default)]
struct VisionCache {
    /// `TerrainGrid::terrain_version` that the cliff map and still-vision caches were built for.
    terrain_version: u32,
    cliffs: CliffMap,
    teams: Vec<TeamVisionCache>,
    /// The team whose vision `sync_tile_grid` wrote last.
    synced_team: Option<u8>,
}

#[derive(Debug, Clone, Default)]
struct TeamVisionCache {
    /// What the team saw in the last update, as [`LiveVision::bits`].
    /// Empty if unknown.
    last_live: Vec<u64>,
    /// Which rows of the FoW grid have changed since `sync_tile_grid` last wrote them.
    unsynced_rows: Vec<bool>,
    /// Cached vision per emitter, sorted by entity id.
    still: Vec<StillVision>,
    /// Scratch buffer swapped with `still` each tick to avoid reallocating.
    next_still: Vec<StillVision>,
    /// Scratch indices of emitters that could not reuse `still`.
    unknown: Vec<usize>,
    /// Empty between updates; kept for the allocation, like `spare_bits`.
    emitters: Vec<VisionEmitter>,
    spare_bits: Vec<u64>,
}

/// What one emitter sees, kept by entity id while the emitter stays put.
#[derive(Debug, Clone, Default)]
struct StillVision {
    id: u32,
    /// Position and vision radius, bit for bit.
    key: [u32; 4],
    is_air: bool,
    /// Words of [`LiveVision::bits`] to set. Empty until the emitter has stayed put for an update.
    words: Vec<(u32, u64)>,
}

impl StillVision {
    fn key(e: &VisionEmitter, radius: f32) -> [u32; 4] {
        [e.x, e.y, e.z, radius].map(f32::to_bits)
    }

    fn is_for(&self, e: &VisionEmitter, radius: f32) -> bool {
        self.key == Self::key(e, radius) && self.is_air == e.is_air
    }
}

impl FowSystem {
    pub fn new(map_width: u32, map_height: u32, team_count: u8) -> Self {
        let tc = (team_count as usize).clamp(1, MAX_TEAMS);
        let fow_w = ((map_width as usize) >> FOW_SHIFT).max(1);
        let fow_h = ((map_height as usize) >> FOW_SHIFT).max(1);
        let len = fow_w * fow_h;
        Self {
            team_count: tc,
            fow_w,
            fow_h,
            teams: vec![vec![FowState::Unexplored as u8; len]; tc],
            revealed_team: None,
            cache: VisionCache::default(),
        }
    }

    #[inline]
    fn to_fow_cell(&self, x: f32, z: f32) -> (usize, usize) {
        let fx = ((x.max(0.0) as usize) >> FOW_SHIFT).min(self.fow_w - 1);
        let fz = ((z.max(0.0) as usize) >> FOW_SHIFT).min(self.fow_h - 1);
        (fx, fz)
    }

    /// Recomputes live vision and updates explored shroud across all teams in parallel (no smoke).
    pub fn update(
        &mut self,
        vars: &GameVars,
        terrain: &TerrainGrid,
        units: &UnitStore,
        buildings: &BuildingStore,
    ) {
        self.update_with_smoke(vars, terrain, units, buildings, &[]);
    }

    /// Recomputes live vision and updates explored shroud across all teams in parallel,
    /// applying smoke cloud sight-line blocking and close-range-only vision when `smoke_clouds`
    /// contains active clouds (`remaining_sec > 0.0`). Zero overhead when `smoke_clouds` is empty.
    pub fn update_with_smoke(
        &mut self,
        vars: &GameVars,
        terrain: &TerrainGrid,
        units: &UnitStore,
        buildings: &BuildingStore,
        smoke_clouds: &[SmokeCloud],
    ) {
        // Gather emitters per team
        self.cache
            .teams
            .resize_with(self.teams.len(), TeamVisionCache::default);
        let teams = &mut self.cache.teams;

        for i in 0..units.len() {
            let flags = units.flags[i];
            if (flags & UNIT_FLAG_ALIVE) == 0 || (flags & UNIT_FLAG_DOCKED) != 0 {
                continue;
            }
            let team = units.team[i] as usize;
            if team >= self.team_count {
                continue;
            }
            let kind = UnitKind::from_u8(units.kind[i]).unwrap_or(UnitKind::Infantry);
            teams[team].emitters.push(VisionEmitter {
                id: units.ids[i],
                x: units.pos_x[i],
                z: units.pos_z[i],
                y: units.pos_y[i],
                radius: vars.unit(kind).vision * vars.reach_mult(units, i, buildings)
                    + vars.fog.vision_bonus(kind, units.pos_y[i]),
                is_air: units.is_airborne(i),
            });
        }

        for i in 0..buildings.len() {
            if (buildings.flags[i] & BLDG_FLAG_ALIVE) == 0 {
                continue;
            }
            let team = buildings.team[i] as usize;
            if team >= self.team_count {
                continue;
            }
            let kind = BuildingKind::from_u8(buildings.kind[i]).unwrap_or(BuildingKind::Barracks);
            teams[team].emitters.push(VisionEmitter {
                id: buildings.ids[i],
                x: buildings.pos_x[i],
                z: buildings.pos_z[i],
                y: buildings.pos_y[i] + 1.5,
                radius: vars.building(kind).vision,
                is_air: false,
            });
        }

        // Compact stack-friendly active smoke cloud circles `(cx, cz, r, r_sq)` once per tick.
        let mut active_smoke = [(0.0_f32, 0.0_f32, 0.0_f32, 0.0_f32); MAX_SMOKE_CLOUDS];
        let mut active_smoke_len = 0usize;
        for c in smoke_clouds {
            if c.remaining_sec > 0.0 && active_smoke_len < MAX_SMOKE_CLOUDS {
                active_smoke[active_smoke_len] = (c.x, c.z, c.radius, c.radius * c.radius);
                active_smoke_len += 1;
            }
        }
        let close_vision = vars.smoke.vision;
        let smoke_slice = &active_smoke[..active_smoke_len];

        let fow_w = self.fow_w;
        let fow_h = self.fow_h;

        let cache = &mut self.cache;
        if cache.terrain_version != terrain.terrain_version || cache.cliffs.bits.is_empty() {
            cache.terrain_version = terrain.terrain_version;
            cache.cliffs = CliffMap::new(terrain);
            cache.teams.iter_mut().for_each(|t| t.still.clear());
        }
        let ground = Ground {
            terrain,
            cliffs: &cache.cliffs,
        };

        #[cfg(feature = "parallel")]
        {
            self.teams
                .par_iter_mut()
                .zip(cache.teams.par_iter_mut())
                .for_each(|(grid, cache)| {
                    let live = LiveVision::new(fow_w, fow_h, std::mem::take(&mut cache.spare_bits));
                    stamp_team_vision(grid, live, cache, ground, close_vision, smoke_slice);
                });
        }

        #[cfg(not(feature = "parallel"))]
        {
            let teams = self.teams.iter_mut().zip(&mut cache.teams);
            for (grid, cache) in teams {
                let live = LiveVision::new(fow_w, fow_h, std::mem::take(&mut cache.spare_bits));
                stamp_team_vision(grid, live, cache, ground, close_vision, smoke_slice);
            }
        }

        if let Some(team) = self.revealed_team {
            self.teams[team as usize].fill(FowState::Visible as u8);
            self.cache.synced_team = None;
        }
    }

    /// Cheat: marks the whole map as explored by `team`. Shows at the next update.
    pub fn explore_all(&mut self, team: u8) {
        if let Some(grid) = self.teams.get_mut(team as usize) {
            for cell in grid {
                *cell = (*cell).max(FowState::Shroud as u8);
            }
            self.cache.synced_team = None;
        }
    }

    /// Cheat: from the next update on, `team` sees the whole map, or nobody does. What a team saw
    /// this way stays explored.
    pub fn reveal_to(&mut self, team: Option<u8>) {
        self.revealed_team = team.filter(|&t| (t as usize) < self.teams.len());
        // The vision of the last update no longer says what is in the grid.
        self.forget_cache();
    }

    /// Forgets what is kept from earlier updates. Needed after editing terrain cells or heights.
    pub fn forget_cache(&mut self) {
        self.cache = VisionCache::default();
    }

    /// Writes `team`'s FoW grid upsampled into the `width * height` tile array (`TerrainGrid.fow`).
    pub fn write_to_tile_grid(
        &self,
        team: u8,
        out_fow: &mut [u8],
        map_width: u32,
        map_height: u32,
    ) {
        if (team as usize) >= self.team_count {
            out_fow.fill(FowState::Visible as u8);
            return;
        }
        let src = &self.teams[team as usize];
        let mw = map_width as usize;
        let mh = map_height as usize;
        for fz in 0..self.fow_h {
            self.write_tile_rows(src, fz, out_fow, mw, mh);
        }
    }

    /// Like [`Self::write_to_tile_grid`] for the grid that belongs to this `FowSystem`: writes only
    /// what has changed since the last call.
    pub fn sync_tile_grid(&mut self, team: u8, terrain: &mut TerrainGrid) {
        let (mw, mh) = (terrain.width, terrain.height);
        let cache = &mut self.cache;
        let is_synced = cache.synced_team == Some(team);
        cache.synced_team = Some(team);
        let unsynced = match cache.teams.get_mut(team as usize) {
            Some(team) => std::mem::take(&mut team.unsynced_rows),
            None => Vec::new(),
        };
        if !is_synced || unsynced.len() != self.fow_h {
            self.write_to_tile_grid(team, &mut terrain.fow, mw, mh);
        } else {
            let src = &self.teams[team as usize];
            for (fz, _) in unsynced.iter().enumerate().filter(|(_, &changed)| changed) {
                self.write_tile_rows(src, fz, &mut terrain.fow, mw as usize, mh as usize);
            }
        }
        if let Some(team) = self.cache.teams.get_mut(team as usize) {
            team.unsynced_rows = unsynced;
            team.unsynced_rows.clear();
            team.unsynced_rows.resize(self.fow_h, false);
        }
    }

    /// Writes the tile rows that row `fz` of the FoW grid `src` covers.
    fn write_tile_rows(&self, src: &[u8], fz: usize, out_fow: &mut [u8], mw: usize, mh: usize) {
        const SCALE: usize = 1 << FOW_SHIFT;
        let first = fz * SCALE;
        // Tiles past the last whole FoW cell belong to that cell.
        let last = if fz + 1 == self.fow_h {
            mh
        } else {
            (first + SCALE).min(mh)
        };
        if first >= last {
            return;
        }
        let src_row = &src[fz * self.fow_w..(fz + 1) * self.fow_w];
        let dst = &mut out_fow[first * mw..(first + 1) * mw];
        for (tiles, &state) in dst.as_chunks_mut::<SCALE>().0.iter_mut().zip(src_row) {
            *tiles = [state; SCALE];
        }
        let covered = (self.fow_w * SCALE).min(mw / SCALE * SCALE);
        dst[covered..].fill(src_row[self.fow_w - 1]);
        for tz in first + 1..last {
            out_fow.copy_within(first * mw..(first + 1) * mw, tz * mw);
        }
    }

    /// Raw coarse FoW slice for `team` (used by `rts-server` baseline snapshots).
    pub fn team_grid(&self, team: u8) -> Option<&[u8]> {
        self.teams.get(team as usize).map(|v| v.as_slice())
    }

    /// Returns `FowState` at world coordinates `(x, z)` for `team`.
    #[inline]
    pub fn state_at(&self, team: u8, x: f32, z: f32) -> FowState {
        let Some(grid) = self.teams.get(team as usize) else {
            return FowState::Unexplored;
        };
        let (fx, fz) = self.to_fow_cell(x, z);
        match grid[fz * self.fow_w + fx] {
            2 => FowState::Visible,
            1 => FowState::Shroud,
            _ => FowState::Unexplored,
        }
    }

    #[inline]
    pub fn is_live_visible(&self, team: u8, x: f32, z: f32) -> bool {
        self.state_at(team, x, z) == FowState::Visible
    }

    #[inline]
    fn is_explored(&self, team: u8, x: f32, z: f32) -> bool {
        self.state_at(team, x, z) != FowState::Unexplored
    }

    /// Authoritative anti-maphack visibility check for a unit viewed by `viewer_team`.
    ///
    /// Enforces DESIGN.md Section 5:
    /// - Friendly units are always visible.
    /// - Enemy units outside live vision are NEVER visible.
    /// - Enemy stealthed Infantry (in forest or crops) are NEVER visible unless
    ///   temporarily `UNIT_FLAG_REVEALED` (firing or proximity-detected).
    /// - Individual docked or garrisoned enemy unit records stay hidden (occupied civilian
    ///   buildings expose their team and garrison count via the building view itself).
    #[inline]
    pub fn is_unit_visible_to_team(
        &self,
        units: &UnitStore,
        unit_idx: usize,
        viewer_team: u8,
    ) -> bool {
        let flags = units.flags[unit_idx];
        if (flags & UNIT_FLAG_ALIVE) == 0 {
            return false;
        }
        if units.team[unit_idx] == viewer_team || viewer_team == NEUTRAL_ID {
            return true;
        }
        if (flags & (UNIT_FLAG_DOCKED | UNIT_FLAG_GARRISONED)) != 0 {
            return false;
        }
        if !self.is_live_visible(viewer_team, units.pos_x[unit_idx], units.pos_z[unit_idx]) {
            return false;
        }
        let stealthed = (flags & UNIT_FLAG_STEALTH) != 0;
        !(stealthed && (flags & UNIT_FLAG_REVEALED) == 0)
    }

    /// Authoritative visibility check for a scrap pile viewed by `viewer_team`.
    #[inline]
    pub fn is_scrap_visible_to_team(
        &self,
        scrap: &ScrapStore,
        scrap_idx: usize,
        viewer_team: u8,
    ) -> bool {
        if (scrap.flags[scrap_idx] & SCRAP_FLAG_ACTIVE) == 0 {
            return false;
        }
        if viewer_team == NEUTRAL_ID {
            return true;
        }
        self.is_live_visible(viewer_team, scrap.pos_x[scrap_idx], scrap.pos_z[scrap_idx])
    }

    /// Authoritative visibility check for a building (visible if friendly, live, or explored).
    #[inline]
    pub fn is_building_visible_to_team(
        &self,
        buildings: &BuildingStore,
        bldg_idx: usize,
        viewer_team: u8,
    ) -> bool {
        if (buildings.flags[bldg_idx] & BLDG_FLAG_ALIVE) == 0 {
            return false;
        }
        if buildings.team[bldg_idx] == viewer_team || viewer_team == NEUTRAL_ID {
            return true;
        }
        self.is_explored(
            viewer_team,
            buildings.pos_x[bldg_idx],
            buildings.pos_z[bldg_idx],
        )
    }

    /// True if a building's center or any cardinal footprint edge is in `viewer_team`'s live vision.
    #[inline]
    pub fn is_building_live_visible(
        &self,
        viewer_team: u8,
        bx: f32,
        bz: f32,
        half_extent: f32,
    ) -> bool {
        self.is_live_visible(viewer_team, bx, bz)
            || (half_extent > 0.0
                && (self.is_live_visible(viewer_team, bx - half_extent, bz)
                    || self.is_live_visible(viewer_team, bx + half_extent, bz)
                    || self.is_live_visible(viewer_team, bx, bz - half_extent)
                    || self.is_live_visible(viewer_team, bx, bz + half_extent)))
    }

    /// Direct line-of-sight check between observer `(ox, oy, oz)` with `vision_radius` and
    /// target `(tx, tz)`, accounting for smoke clouds and ground cliff occlusion.
    #[allow(clippy::too_many_arguments)]
    pub fn has_direct_los(
        &self,
        terrain: &TerrainGrid,
        ox: f32,
        oy: f32,
        oz: f32,
        vision_radius: f32,
        is_air: bool,
        tx: f32,
        tz: f32,
        smoke_clouds: &[SmokeCloud],
        close_smoke_vision: f32,
    ) -> bool {
        let dx = tx - ox;
        let dz = tz - oz;
        let dist_sq = dx * dx + dz * dz;
        if is_air {
            // Airborne helicopters ignore smoke on their own tile and intervening tiles,
            // and ignore cliffs, but cannot see into smoke clouds.
            if dist_sq > vision_radius * vision_radius {
                return false;
            }
            return smoke_clouds.is_empty() || !crate::types::is_pos_in_smoke(smoke_clouds, tx, tz);
        }

        if !smoke_clouds.is_empty() && crate::types::is_pos_in_smoke(smoke_clouds, ox, oz) {
            let max_r = vision_radius.min(close_smoke_vision);
            return dist_sq <= max_r * max_r;
        }
        if dist_sq > vision_radius * vision_radius {
            return false;
        }
        if !smoke_clouds.is_empty() && dist_sq > close_smoke_vision * close_smoke_vision {
            let mut near_smoke = [(0.0_f32, 0.0_f32, 0.0_f32); MAX_SMOKE_CLOUDS];
            let mut near_count = 0usize;
            for c in smoke_clouds {
                if c.remaining_sec > 0.0 && near_count < MAX_SMOKE_CLOUDS {
                    near_smoke[near_count] = (c.x, c.z, c.radius * c.radius);
                    near_count += 1;
                }
            }
            if is_sightline_blocked_by_smoke(ox, oz, dx, dz, dist_sq, &near_smoke[..near_count]) {
                return false;
            }
        }
        if dist_sq > 16.0 {
            let use_cliffs = self.cache.terrain_version == terrain.terrain_version
                && !self.cache.cliffs.bits.is_empty();
            for t in SIGHTLINE_STEPS {
                let sx = ox + dx * t;
                let sz = oz + dz * t;
                let is_cliff = if use_cliffs {
                    let (ix, iz) = terrain.tile_at_world(sx, sz);
                    self.cache.cliffs.contains(ix, iz)
                } else {
                    terrain.cell_at_world(sx, sz) == TerrainCell::Cliff
                };
                if is_cliff && terrain.sample_height(sx, sz) > oy + 1.2 {
                    return false;
                }
            }
        }
        true
    }

    /// True if any point sampled along bridge `bridge_idx` (both abutments, midpoint, and
    /// ~4-tile steps along the span) is currently live-visible to `viewer_team`.
    pub fn is_bridge_live_visible(
        &self,
        terrain: &TerrainGrid,
        viewer_team: u8,
        bridge_idx: usize,
        fallback_x: f32,
        fallback_z: f32,
    ) -> bool {
        let Some(bridge) = terrain.bridges.get(bridge_idx) else {
            return self.is_live_visible(viewer_team, fallback_x, fallback_z);
        };
        let len = (bridge.x1 - bridge.x0).hypot(bridge.z1 - bridge.z0);
        let steps = (len / 4.0).ceil().max(2.0) as usize;
        for s in 0..=steps {
            let t = s as f32 / steps as f32;
            let px = bridge.x0 + (bridge.x1 - bridge.x0) * t;
            let pz = bridge.z0 + (bridge.z1 - bridge.z0) * t;
            if self.is_live_visible(viewer_team, px, pz) {
                return true;
            }
        }
        false
    }

    /// True if any point sampled along bridge `bridge_idx` has been explored by `viewer_team`.
    pub fn is_bridge_explored(
        &self,
        terrain: &TerrainGrid,
        viewer_team: u8,
        bridge_idx: usize,
        fallback_x: f32,
        fallback_z: f32,
    ) -> bool {
        let Some(bridge) = terrain.bridges.get(bridge_idx) else {
            return self.is_explored(viewer_team, fallback_x, fallback_z);
        };
        let len = (bridge.x1 - bridge.x0).hypot(bridge.z1 - bridge.z0);
        let steps = (len / 4.0).ceil().max(2.0) as usize;
        for s in 0..=steps {
            let t = s as f32 / steps as f32;
            let px = bridge.x0 + (bridge.x1 - bridge.x0) * t;
            let pz = bridge.z0 + (bridge.z1 - bridge.z0) * t;
            if self.is_explored(viewer_team, px, pz) {
                return true;
            }
        }
        false
    }
}

/// Which tiles are cliffs, one bit per tile.
#[derive(Debug, Clone, Default)]
struct CliffMap {
    words_per_row: usize,
    bits: Vec<u64>,
}

impl CliffMap {
    fn new(terrain: &TerrainGrid) -> Self {
        let width = terrain.width as usize;
        let words_per_row = width.div_ceil(64);
        let mut bits = Vec::with_capacity(words_per_row * terrain.height as usize);
        for row in terrain.cells.chunks_exact(width) {
            bits.extend(row.chunks(64).map(|tiles| {
                tiles.iter().rev().fold(0u64, |word, &cell| {
                    word << 1 | (cell == TerrainCell::Cliff as u8) as u64
                })
            }));
        }
        Self {
            words_per_row,
            bits,
        }
    }

    #[inline]
    fn row(&self, iz: u32) -> &[u64] {
        &self.bits[iz as usize * self.words_per_row..][..self.words_per_row]
    }

    /// Whether any of the tiles `min_x..=max_x` in row `iz` is a cliff.
    #[inline]
    fn any_in_row(&self, iz: u32, min_x: u32, max_x: u32) -> bool {
        let row = self.row(iz);
        word_masks(min_x as usize, max_x as usize).any(|(w, mask)| row[w] & mask != 0)
    }

    #[inline]
    fn contains(&self, ix: u32, iz: u32) -> bool {
        self.row(iz)[ix as usize / 64] >> (ix % 64) & 1 != 0
    }
}

/// The terrain, with what the fog of war precomputes about it.
#[derive(Clone, Copy)]
struct Ground<'a> {
    terrain: &'a TerrainGrid,
    cliffs: &'a CliffMap,
}

/// Cells that one team sees right now, one bit per FoW cell.
struct LiveVision {
    fow_w: usize,
    fow_h: usize,
    words_per_row: usize,
    bits: Vec<u64>,
}

impl LiveVision {
    /// Nothing seen yet. Reuses the allocation of `bits`.
    fn new(fow_w: usize, fow_h: usize, mut bits: Vec<u64>) -> Self {
        let words_per_row = fow_w.div_ceil(64);
        bits.clear();
        bits.resize(words_per_row * fow_h, 0);
        Self {
            fow_w,
            fow_h,
            words_per_row,
            bits,
        }
    }

    /// Whether the cells `first..=last` of row `fz` are all marked.
    #[inline]
    fn is_all_marked(&self, fz: usize, first: usize, last: usize) -> bool {
        let row = &self.bits[fz * self.words_per_row..][..self.words_per_row];
        word_masks(first, last).all(|(w, mask)| mask & !row[w] == 0)
    }

    /// Marks the cells `first..=last` of row `fz` for which `is_visible(fx)` is true.
    /// Adds all of those cells to `record`, if given. Otherwise it does not ask about cells that
    /// are marked already.
    #[inline]
    fn mark_where(
        &mut self,
        fz: usize,
        first: usize,
        last: usize,
        is_visible: Option<impl Fn(usize) -> bool>,
        mut record: Option<&mut Vec<(u32, u64)>>,
    ) {
        let row_start = fz * self.words_per_row;
        let row = &mut self.bits[row_start..][..self.words_per_row];
        for (w, mut mask) in word_masks(first, last) {
            let word = &mut row[w];
            if let Some(is_visible) = &is_visible {
                let unknown = if record.is_some() {
                    mask
                } else {
                    mask & !*word
                };
                for bit in set_bits(unknown) {
                    if !is_visible(w * 64 + bit) {
                        mask &= !(1 << bit);
                    }
                }
            }
            *word |= mask;
            if let Some(record) = record.as_deref_mut() {
                record.push(((row_start + w) as u32, mask));
            }
        }
    }

    /// Updates a grid of `FowState`: cells seen now are visible, those seen before are shroud.
    /// `last` holds the `bits` that were written to the grid before this, or nothing if unknown.
    /// Notes the rows that it changes in `changed_rows`.
    fn write_states(&self, grid: &mut [u8], last: &[u64], changed_rows: &mut Vec<bool>) {
        if last.len() == self.bits.len() {
            for (i, (&now, &last)) in self.bits.iter().zip(last).enumerate() {
                let start = i / self.words_per_row * self.fow_w + i % self.words_per_row * 64;
                let changed = now ^ last;
                if changed == 0 {
                    continue;
                }
                if let Some(row) = changed_rows.get_mut(i / self.words_per_row) {
                    *row = true;
                }
                for bit in set_bits(changed) {
                    let is_live = now >> bit & 1 != 0;
                    grid[start + bit] = if is_live {
                        FowState::Visible as u8
                    } else {
                        FowState::Shroud as u8
                    };
                }
            }
            return;
        }
        // Empty stands for unknown, so that all rows are synced.
        changed_rows.clear();
        let rows = self.bits.chunks_exact(self.words_per_row);
        for (cells, words) in grid.chunks_exact_mut(self.fow_w).zip(rows) {
            for (cells, &word) in cells.chunks_mut(64).zip(words) {
                for (cells, byte) in cells.chunks_mut(8).zip(word.to_le_bytes()) {
                    for (bit, cell) in cells.iter_mut().enumerate() {
                        let live = (byte >> bit) & 1;
                        *cell = (*cell)
                            .min(FowState::Shroud as u8)
                            .max(live * FowState::Visible as u8);
                    }
                }
            }
        }
    }
}

fn stamp_team_vision(
    grid: &mut [u8],
    mut live: LiveVision,
    cache: &mut TeamVisionCache,
    ground: Ground,
    close_vision: f32,
    active_smoke: &[(f32, f32, f32, f32)],
) {
    let emitters = &mut cache.emitters;
    emitters.sort_unstable_by_key(|e| e.id);
    let old_still = &mut cache.still;
    let next_still = &mut cache.next_still;
    next_still.clear();
    let unknown = &mut cache.unknown;
    unknown.clear();
    let mut near_smoke = [(0.0_f32, 0.0_f32, 0.0_f32); MAX_SMOKE_CLOUDS];

    // Start with the vision that is known, matched by entity id so spawns/deaths do not
    // invalidate subsequent emitters. The rest is faster where the team sees already.
    let mut p = 0usize;
    for (i, e) in emitters.iter().enumerate() {
        while p < old_still.len() && old_still[p].id < e.id {
            p += 1;
        }
        let still = if p < old_still.len() && old_still[p].id == e.id {
            let s = std::mem::take(&mut old_still[p]);
            p += 1;
            s
        } else {
            StillVision {
                id: e.id,
                ..StillVision::default()
            }
        };
        let (radius, near_count) = vision_in_smoke(e, close_vision, active_smoke, &mut near_smoke);
        if near_count == 0 && !still.words.is_empty() && still.is_for(e, radius) {
            for &(wi, word) in &still.words {
                live.bits[wi as usize] |= word;
            }
        } else {
            unknown.push(i);
        }
        next_still.push(still);
    }
    std::mem::swap(old_still, next_still);
    next_still.clear();

    for &i in unknown.iter() {
        let (e, still) = (&emitters[i], &mut old_still[i]);
        let (radius, near_count) = vision_in_smoke(e, close_vision, active_smoke, &mut near_smoke);
        let near_smoke = &near_smoke[..near_count];
        let record = if near_count > 0 {
            None
        } else if still.is_for(e, radius) {
            Some(&mut still.words)
        } else {
            still.key = StillVision::key(e, radius);
            still.is_air = e.is_air;
            still.words.clear();
            None
        };
        stamp_emitter(
            &mut live,
            ground,
            e,
            radius,
            close_vision,
            near_smoke,
            record,
        );
    }
    live.write_states(grid, &cache.last_live, &mut cache.unsynced_rows);
    cache.spare_bits = std::mem::replace(&mut cache.last_live, live.bits);
    emitters.clear();
}

/// How far `e` sees, and how many of `active_smoke`'s clouds might block its view. Writes those to
/// `near_smoke`.
#[inline]
fn vision_in_smoke(
    e: &VisionEmitter,
    close_vision: f32,
    active_smoke: &[(f32, f32, f32, f32)],
    near_smoke: &mut [(f32, f32, f32); MAX_SMOKE_CLOUDS],
) -> (f32, usize) {
    let mut near_count = 0usize;
    // Fast circle-circle overlap reject against active smoke clouds.
    for &(cx, cz, cr, cr_sq) in active_smoke {
        let sdx = cx - e.x;
        let sdz = cz - e.z;
        let sum_r = e.radius + cr;
        if sdx.abs() > sum_r || sdz.abs() > sum_r {
            continue;
        }
        let d_sq = sdx * sdx + sdz * sdz;
        if d_sq <= sum_r * sum_r {
            if !e.is_air && d_sq <= cr_sq {
                // Ground observer INSIDE smoke: effective vision strictly clamped to
                // `smoke.vision`, which no smoke blocks.
                return (e.radius.min(close_vision), 0);
            }
            near_smoke[near_count] = (cx, cz, cr_sq);
            near_count += 1;
        }
    }
    (e.radius, near_count)
}

/// Marks what `e` sees within `radius`. Smoke in `near_smoke` blocks any tile inside it
/// (further than `close_vision`) or whose 2D sight-line segment intersects it. Adds all of the emitter's
/// vision to `record`, if given.
fn stamp_emitter(
    live: &mut LiveVision,
    ground: Ground,
    e: &VisionEmitter,
    radius: f32,
    close_vision: f32,
    near_smoke: &[(f32, f32, f32)],
    mut record: Option<&mut Vec<(u32, u64)>>,
) {
    let cell_scale = (1u32 << FOW_SHIFT) as f32;
    let close_r_sq = close_vision * close_vision;
    let r_cells = (radius / cell_scale).ceil() as i32;
    let r_sq = radius * radius;
    let ecx = (e.x / cell_scale).floor() as i32;
    let ecz = (e.z / cell_scale).floor() as i32;

    let min_z = (ecz - r_cells).max(0);
    let max_z = (ecz + r_cells).min(live.fow_h as i32 - 1);
    let min_x = (ecx - r_cells).max(0);
    let max_x = (ecx + r_cells).min(live.fow_w as i32 - 1);
    if min_x > max_x {
        return;
    }
    let check_cliffs = !e.is_air && may_be_blocked_by_cliff(ground, e.x, e.z, radius);
    let offset_x = |fx: i32| (fx as f32 + 0.5) * cell_scale - e.x;

    // The cells of a row within the circle are contiguous. Estimate the ends for many rows at a
    // time, which the compiler can vectorize.
    const ROWS: usize = 64;
    // More than the estimates can be off by, in cells.
    const MARGIN: f32 = 0.02;
    // Rounds to an integer in the lowest bits of the float. Unlike a cast, compilers can
    // vectorize this without special instructions. Good for numbers below 2^22 in size.
    const MAGIC: f32 = 12_582_912.0;
    let round = |v: f32| (v + MAGIC).to_bits() as i32 - MAGIC.to_bits() as i32;
    let offset_z = |fz: i32| (fz as f32 + 0.5) * cell_scale - e.z;
    let mut firsts = [[0i32; ROWS]; 2];
    let mut lasts = [[0i32; ROWS]; 2];

    for fz in min_z..=max_z {
        let slot = (fz - min_z) as usize % ROWS;
        if slot == 0 {
            let [first_low, first_high] = &mut firsts;
            let [last_low, last_high] = &mut lasts;
            for row in 0..ROWS.min((max_z - fz) as usize + 1) {
                let dz = offset_z(fz + row as i32);
                let half = (r_sq - dz * dz).max(0.0).sqrt();
                // Cell centers are half a cell in. Round up on the left and down on the right.
                let left = (e.x - half) / cell_scale;
                let right = (e.x + half) / cell_scale - 1.0;
                first_low[row] = round(left - MARGIN);
                first_high[row] = round(left + MARGIN);
                last_low[row] = round(right - MARGIN);
                last_high[row] = round(right + MARGIN);
            }
        }
        let dz = offset_z(fz);
        let dz_sq = dz * dz;
        if dz_sq > r_sq {
            continue;
        }

        let inside = |fx: i32| {
            let dx = offset_x(fx);
            dx * dx + dz_sq <= r_sq
        };
        // If rounding matters, there are two candidates for an end. Take the outer one if it is in.
        let mut first = firsts[0][slot];
        if first != firsts[1][slot] && !inside(first) {
            first += 1;
        }
        let mut last = lasts[1][slot];
        if last != lasts[0][slot] && !inside(last) {
            last -= 1;
        }
        let (first, last) = (first.max(min_x), last.min(max_x));
        if first > last {
            continue;
        }

        if record.is_none() && live.is_all_marked(fz as usize, first as usize, last as usize) {
            continue;
        }

        // All sightlines to this row pass through the same three rows of tiles.
        let mut cliff_steps = [(0.0_f32, 0u32); SIGHTLINE_STEPS.len()];
        let mut cliff_step_count = 0;
        if check_cliffs {
            for t in SIGHTLINE_STEPS {
                let sz = e.z + dz * t;
                let (min_ix, iz) = ground.terrain.tile_at_world(e.x + offset_x(first) * t, sz);
                let (max_ix, _) = ground.terrain.tile_at_world(e.x + offset_x(last) * t, sz);
                if ground.cliffs.any_in_row(iz, min_ix, max_ix) {
                    cliff_steps[cliff_step_count] = (t, iz);
                    cliff_step_count += 1;
                }
            }
        }
        let cliff_steps = &cliff_steps[..cliff_step_count];

        let check_cells = !cliff_steps.is_empty() || !near_smoke.is_empty();
        let is_visible = check_cells.then_some(|fx: usize| {
            let dx = offset_x(fx as i32);
            let dist_sq = dx * dx + dz_sq;
            if e.is_air {
                // Airborne helicopters see over smoke on their own tile and intervening tiles,
                // and over cliffs, but cannot see into any smoke cloud (even directly below).
                let tx = e.x + dx;
                let tz = e.z + dz;
                return !near_smoke.iter().any(|&(cx, cz, cr_sq)| {
                    let sdx = tx - cx;
                    let sdz = tz - cz;
                    sdx * sdx + sdz * sdz <= cr_sq
                });
            }
            if dist_sq > close_r_sq
                && is_sightline_blocked_by_smoke(e.x, e.z, dx, dz, dist_sq, near_smoke)
            {
                return false;
            }
            // Elevation LOS check for ground units across cliffs
            dist_sq <= 16.0
                || !cliff_steps.iter().any(|&(t, iz)| {
                    let sx = e.x + dx * t;
                    let (ix, _) = ground.terrain.tile_at_world(sx, 0.0);
                    ground.cliffs.contains(ix, iz)
                        && ground.terrain.sample_height(sx, e.z + dz * t) > e.y + 1.2
                })
        });
        live.mark_where(
            fz as usize,
            first as usize,
            last as usize,
            is_visible,
            record.as_deref_mut(),
        );
    }
}

/// Exact 2D segment-vs-circle intersection check for an observer OUTSIDE all `smoke_circles`
/// `(cx, cz, cr_sq)` looking along `(dx, dz)` with squared length `dist_sq > 0`.
/// Returns `true` both when the endpoint `(ox + dx, oz + dz)` lies inside a smoke cloud
/// (`t = 1`) and when the sight-line segment passes through a smoke cloud (`t in (0, 1)`).
#[inline]
fn is_sightline_blocked_by_smoke(
    ox: f32,
    oz: f32,
    dx: f32,
    dz: f32,
    dist_sq: f32,
    smoke_circles: &[(f32, f32, f32)],
) -> bool {
    let inv_len_sq = 1.0 / dist_sq;
    for &(cx, cz, cr_sq) in smoke_circles {
        let oc_x = cx - ox;
        let oc_z = cz - oz;
        let proj = oc_x * dx + oc_z * dz;
        if proj <= 0.0 {
            continue;
        }
        let t = (proj * inv_len_sq).min(1.0);
        let cdx = dx * t - oc_x;
        let cdz = dz * t - oc_z;
        if cdx * cdx + cdz * cdz <= cr_sq {
            return true;
        }
    }
    false
}

/// Whether there is a cliff in the square that holds all [`SIGHTLINE_STEPS`] of all sightlines
/// up to `radius` long from `(ox, oz)`.
fn may_be_blocked_by_cliff(ground: Ground, ox: f32, oz: f32, radius: f32) -> bool {
    // The last sample is at 3/4 of the sightline. One more tile covers rounding.
    let reach = radius * 0.75 + 1.0;
    let (min_x, min_z) = ground.terrain.tile_at_world(ox - reach, oz - reach);
    let (max_x, max_z) = ground.terrain.tile_at_world(ox + reach, oz + reach);
    (min_z..=max_z).any(|iz| ground.cliffs.any_in_row(iz, min_x, max_x))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tile_grid_repeats_each_fow_cell_even_when_sizes_do_not_match() {
        for (fow_size, w, h) in [
            ((8, 6), 8, 6),
            ((9, 7), 9, 7),
            ((8, 8), 13, 11),
            ((1, 1), 1, 1),
        ] {
            let mut fow = FowSystem::new(fow_size.0, fow_size.1, 1);
            for (i, cell) in fow.teams[0].iter_mut().enumerate() {
                *cell = i as u8;
            }
            let mut tiles = vec![0xff; (w * h) as usize];
            fow.write_to_tile_grid(0, &mut tiles, w, h);
            for (i, &tile) in tiles.iter().enumerate() {
                let (x, z) = (i % w as usize, i / w as usize);
                let (fx, fz) = ((x / 2).min(fow.fow_w - 1), (z / 2).min(fow.fow_h - 1));
                assert_eq!(tile as usize, fz * fow.fow_w + fx, "{w}x{h} tile {x},{z}");
            }
        }
    }

    #[test]
    fn keeping_earlier_results_changes_nothing() {
        let mut world = crate::sim::World::new_scenario("bridge_pathing").unwrap();
        let mut expected = world.terrain.fow.clone();
        let mut changes = 0;
        for tick in 0..300 {
            if tick % 70 == 69 {
                world.local_team_id = (world.local_team_id + 1) % world.team_count;
            }
            let before = world.terrain.fow.clone();
            world.step();
            let (team, terrain) = (world.local_team_id, &world.terrain);
            world
                .fow
                .write_to_tile_grid(team, &mut expected, terrain.width, terrain.height);
            assert!(terrain.fow == expected, "tick {tick}");
            changes += (before != expected) as usize;

            let mut afresh = world.fow.clone();
            afresh.forget_cache();
            for fow in [&mut world.fow, &mut afresh] {
                fow.update(&world.vars, &world.terrain, &world.units, &world.buildings);
            }
            assert!(world.fow.teams == afresh.teams, "tick {tick}");
        }
        assert!(changes > 10);
    }

    #[test]
    fn vision_covers_exactly_the_cells_within_the_radius() {
        let terrain = TerrainGrid::new(150, 90);
        let cliffs = CliffMap::new(&terrain);
        let ground = Ground {
            terrain: &terrain,
            cliffs: &cliffs,
        };
        let mut seed = 1u32;
        let mut random = |below: u32| {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (seed >> 8) % below
        };
        for i in 0..3000 {
            // Coarse steps put many cells right at the edge of the circle.
            let steps = [1.0, 4.0, 1000.0][i % 3];
            let mut coordinate = |max: u32| random(max * steps as u32) as f32 / steps;
            let (x, z, radius) = (coordinate(150), coordinate(90), coordinate(45));
            let e = VisionEmitter {
                id: 1,
                x,
                z,
                y: 0.0,
                radius,
                is_air: false,
            };
            let mut live = LiveVision::new(75, 45, Vec::new());
            stamp_emitter(&mut live, ground, &e, radius, 3.5, &[], None);
            for fz in 0..45 {
                for fx in 0..75 {
                    let dx = (fx as f32 + 0.5) * 2.0 - x;
                    let dz = (fz as f32 + 0.5) * 2.0 - z;
                    let expected = dx * dx + dz * dz <= radius * radius;
                    let seen = live.is_all_marked(fz, fx, fx);
                    assert_eq!(seen, expected, "{fx},{fz} from {x},{z} within {radius}");
                }
            }
        }
    }
}
