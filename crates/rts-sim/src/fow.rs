//! Per-team parallel Fog of War, elevation line-of-sight, and stealth visibility queries.

#[cfg(feature = "parallel")]
use rayon::prelude::*;
use serde::{Deserialize, Serialize};

use crate::soa::{BuildingStore, ScrapStore, UnitStore};
use crate::terrain::TerrainGrid;
use crate::types::{
    BuildingKind, FowState, SmokeCloud, TerrainCell, UnitKind, BLDG_FLAG_ALIVE, MAX_SMOKE_CLOUDS,
    MAX_TEAMS, NEUTRAL_ID, SCRAP_FLAG_ACTIVE, SMOKE_CLOSE_VISION_RADIUS, UNIT_FLAG_ALIVE,
    UNIT_FLAG_DOCKED, UNIT_FLAG_GARRISONED, UNIT_FLAG_REVEALED, UNIT_FLAG_STEALTH,
};

/// FoW grid cell shift (`1 << 1` = 2 world tiles per FoW cell -> `128x128` per team).
const FOW_SHIFT: u32 = 1;

/// Vision emitter collected per team for parallel FoW stamping.
#[derive(Debug, Clone, Copy)]
struct VisionEmitter {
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
    /// If true (Phase 0 demo mode), all tiles report `FowState::Visible`.
    pub omniscient_override: bool,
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
            omniscient_override: false,
        }
    }

    #[inline]
    fn to_fow_cell(&self, x: f32, z: f32) -> (usize, usize) {
        let fx = ((x.max(0.0) as usize) >> FOW_SHIFT).min(self.fow_w - 1);
        let fz = ((z.max(0.0) as usize) >> FOW_SHIFT).min(self.fow_h - 1);
        (fx, fz)
    }

    /// Recomputes live vision and updates explored shroud across all teams in parallel (no smoke).
    pub fn update(&mut self, terrain: &TerrainGrid, units: &UnitStore, buildings: &BuildingStore) {
        self.update_with_smoke(terrain, units, buildings, &[]);
    }

    /// Recomputes live vision and updates explored shroud across all teams in parallel,
    /// applying smoke cloud sight-line blocking and close-range-only vision when `smoke_clouds`
    /// contains active clouds (`remaining_sec > 0.0`). Zero overhead when `smoke_clouds` is empty.
    pub fn update_with_smoke(
        &mut self,
        terrain: &TerrainGrid,
        units: &UnitStore,
        buildings: &BuildingStore,
        smoke_clouds: &[SmokeCloud],
    ) {
        if self.omniscient_override {
            for grid in &mut self.teams {
                grid.fill(FowState::Visible as u8);
            }
            return;
        }

        // Gather emitters per team
        let mut emitters: Vec<Vec<VisionEmitter>> = vec![Vec::new(); self.team_count];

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
            // High ground extends vision radius slightly (DESIGN.md Section 5)
            let elev_bonus = if kind.is_air() {
                0.0
            } else {
                (units.pos_y[i] - 1.0).max(0.0) * 1.2
            };
            emitters[team].push(VisionEmitter {
                x: units.pos_x[i],
                z: units.pos_z[i],
                y: units.pos_y[i],
                radius: kind.vision_radius() + elev_bonus,
                is_air: kind.is_air(),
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
            emitters[team].push(VisionEmitter {
                x: buildings.pos_x[i],
                z: buildings.pos_z[i],
                y: buildings.pos_y[i] + 1.5,
                radius: kind.vision_radius(),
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
        let smoke_slice = &active_smoke[..active_smoke_len];

        let fow_w = self.fow_w;
        let fow_h = self.fow_h;

        #[cfg(feature = "parallel")]
        {
            self.teams
                .par_iter_mut()
                .zip(emitters.par_iter())
                .for_each(|(grid, team_emitters)| {
                    stamp_team_vision(grid, fow_w, fow_h, terrain, team_emitters, smoke_slice);
                });
        }

        #[cfg(not(feature = "parallel"))]
        {
            for (grid, team_emitters) in self.teams.iter_mut().zip(emitters.iter()) {
                stamp_team_vision(grid, fow_w, fow_h, terrain, team_emitters, smoke_slice);
            }
        }
    }

    /// Writes `team`'s FoW grid upsampled into the `width * height` tile array (`TerrainGrid.fow`).
    pub fn write_to_tile_grid(
        &self,
        team: u8,
        out_fow: &mut [u8],
        map_width: u32,
        map_height: u32,
    ) {
        if self.omniscient_override || (team as usize) >= self.team_count {
            out_fow.fill(FowState::Visible as u8);
            return;
        }
        let src = &self.teams[team as usize];
        let mw = map_width as usize;
        let mh = map_height as usize;
        for tz in 0..mh {
            let fz = (tz >> FOW_SHIFT).min(self.fow_h - 1);
            let src_row = fz * self.fow_w;
            let dst_row = tz * mw;
            for tx in 0..mw {
                let fx = (tx >> FOW_SHIFT).min(self.fow_w - 1);
                out_fow[dst_row + tx] = src[src_row + fx];
            }
        }
    }

    /// Raw coarse FoW slice for `team` (used by `rts-server` baseline snapshots).
    pub fn team_grid(&self, team: u8) -> Option<&[u8]> {
        self.teams.get(team as usize).map(|v| v.as_slice())
    }

    /// Returns `FowState` at world coordinates `(x, z)` for `team`.
    #[inline]
    pub fn state_at(&self, team: u8, x: f32, z: f32) -> FowState {
        if self.omniscient_override {
            return FowState::Visible;
        }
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
    /// - Enemy stealthed Infantry (in forest or garrisoned) are NEVER visible unless
    ///   temporarily `UNIT_FLAG_REVEALED` (firing or proximity-detected).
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
        if units.team[unit_idx] == viewer_team
            || viewer_team == NEUTRAL_ID
            || self.omniscient_override
        {
            return true;
        }
        if (flags & UNIT_FLAG_DOCKED) != 0 {
            return false;
        }
        if !self.is_live_visible(viewer_team, units.pos_x[unit_idx], units.pos_z[unit_idx]) {
            return false;
        }
        let stealthed = (flags & (UNIT_FLAG_STEALTH | UNIT_FLAG_GARRISONED)) != 0;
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
        if viewer_team == NEUTRAL_ID || self.omniscient_override {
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
        if buildings.team[bldg_idx] == viewer_team
            || viewer_team == NEUTRAL_ID
            || self.omniscient_override
        {
            return true;
        }
        self.is_explored(
            viewer_team,
            buildings.pos_x[bldg_idx],
            buildings.pos_z[bldg_idx],
        )
    }
}

fn stamp_team_vision(
    grid: &mut [u8],
    fow_w: usize,
    fow_h: usize,
    terrain: &TerrainGrid,
    emitters: &[VisionEmitter],
    active_smoke: &[(f32, f32, f32, f32)],
) {
    // Downgrade previous live vision (`2`) to explored shroud (`1`); keep `0` unexplored.
    for cell in grid.iter_mut() {
        if *cell == FowState::Visible as u8 {
            *cell = FowState::Shroud as u8;
        }
    }

    let cell_scale = (1u32 << FOW_SHIFT) as f32;

    // Zero-overhead fast path when no smoke clouds exist on the battlefield.
    if active_smoke.is_empty() {
        for e in emitters {
            stamp_emitter_unblocked(grid, fow_w, fow_h, terrain, e, e.radius, cell_scale);
        }
        return;
    }

    let close_r = SMOKE_CLOSE_VISION_RADIUS;
    let close_r_sq = close_r * close_r;
    let mut near_smoke = [(0.0_f32, 0.0_f32, 0.0_f32); MAX_SMOKE_CLOUDS];

    for e in emitters {
        let mut near_count = 0usize;
        let mut obs_in_smoke = false;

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
                if d_sq <= cr_sq {
                    obs_in_smoke = true;
                    break;
                }
                near_smoke[near_count] = (cx, cz, cr_sq);
                near_count += 1;
            }
        }

        if obs_in_smoke {
            // Observer INSIDE smoke: effective vision strictly clamped to SMOKE_CLOSE_VISION_RADIUS (3.5 tiles).
            let eff_r = e.radius.min(close_r);
            stamp_emitter_unblocked(grid, fow_w, fow_h, terrain, e, eff_r, cell_scale);
            continue;
        }

        if near_count == 0 {
            // Observer's vision circle does not overlap any smoke cloud -> untouched fast path.
            stamp_emitter_unblocked(grid, fow_w, fow_h, terrain, e, e.radius, cell_scale);
            continue;
        }

        // Observer OUTSIDE all smoke clouds with >= 1 smoke cloud overlapping its vision circle:
        // block any tile inside smoke (> 3.5 tiles away) or whose 2D sight-line segment intersects a smoke cloud.
        let r_cells = (e.radius / cell_scale).ceil() as i32;
        let r_sq = e.radius * e.radius;
        let ecx = (e.x / cell_scale).floor() as i32;
        let ecz = (e.z / cell_scale).floor() as i32;

        let min_z = (ecz - r_cells).max(0);
        let max_z = (ecz + r_cells).min(fow_h as i32 - 1);
        let min_x = (ecx - r_cells).max(0);
        let max_x = (ecx + r_cells).min(fow_w as i32 - 1);
        let local_smoke = &near_smoke[..near_count];

        for fz in min_z..=max_z {
            let wz = (fz as f32 + 0.5) * cell_scale;
            let dz = wz - e.z;
            let dz_sq = dz * dz;
            if dz_sq > r_sq {
                continue;
            }
            let row = (fz as usize) * fow_w;

            for fx in min_x..=max_x {
                let idx = row + (fx as usize);
                if grid[idx] == FowState::Visible as u8 {
                    continue;
                }
                let wx = (fx as f32 + 0.5) * cell_scale;
                let dx = wx - e.x;
                let dist_sq = dx * dx + dz_sq;
                if dist_sq > r_sq {
                    continue;
                }
                if dist_sq > close_r_sq
                    && is_sightline_blocked_by_smoke(e.x, e.z, dx, dz, dist_sq, local_smoke)
                {
                    continue;
                }
                // Elevation LOS check for ground units across cliffs
                if !e.is_air
                    && dist_sq > 16.0
                    && is_blocked_by_cliff(terrain, e.x, e.z, e.y, wx, wz)
                {
                    continue;
                }
                grid[idx] = FowState::Visible as u8;
            }
        }
    }
}

#[inline]
fn stamp_emitter_unblocked(
    grid: &mut [u8],
    fow_w: usize,
    fow_h: usize,
    terrain: &TerrainGrid,
    e: &VisionEmitter,
    radius: f32,
    cell_scale: f32,
) {
    let r_cells = (radius / cell_scale).ceil() as i32;
    let r_sq = radius * radius;
    let ecx = (e.x / cell_scale).floor() as i32;
    let ecz = (e.z / cell_scale).floor() as i32;

    let min_z = (ecz - r_cells).max(0);
    let max_z = (ecz + r_cells).min(fow_h as i32 - 1);
    let min_x = (ecx - r_cells).max(0);
    let max_x = (ecx + r_cells).min(fow_w as i32 - 1);

    for fz in min_z..=max_z {
        let wz = (fz as f32 + 0.5) * cell_scale;
        let dz = wz - e.z;
        let dz_sq = dz * dz;
        if dz_sq > r_sq {
            continue;
        }
        let row = (fz as usize) * fow_w;

        for fx in min_x..=max_x {
            let idx = row + (fx as usize);
            if grid[idx] == FowState::Visible as u8 {
                continue;
            }
            let wx = (fx as f32 + 0.5) * cell_scale;
            let dx = wx - e.x;
            let dist_sq = dx * dx + dz_sq;
            if dist_sq > r_sq {
                continue;
            }
            // Elevation LOS check for ground units across cliffs
            if !e.is_air && dist_sq > 16.0 && is_blocked_by_cliff(terrain, e.x, e.z, e.y, wx, wz) {
                continue;
            }
            grid[idx] = FowState::Visible as u8;
        }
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

#[inline]
fn is_blocked_by_cliff(terrain: &TerrainGrid, ox: f32, oz: f32, oy: f32, tx: f32, tz: f32) -> bool {
    let dx = tx - ox;
    let dz = tz - oz;
    // Sample 3 intermediate points along the sightline for fast cliff LOS blocking
    for step in 1..=3 {
        let t = (step as f32) * 0.25;
        let sx = ox + dx * t;
        let sz = oz + dz * t;
        if terrain.cell_at_world(sx, sz) == TerrainCell::Cliff
            && terrain.sample_height(sx, sz) > oy + 1.2
        {
            return true;
        }
    }
    false
}
