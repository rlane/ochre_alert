//! Multi-layer LRU-cached Flow-Field Pathfinding (`InfantryLayer` & `TankLayer`).
//!
//! Uses a 2-tile coarse navigation grid (`128x128` for a 256x256 map) with 4-cell
//! (8-world-tile) goal bucketing so large armies share flow fields without LRU
//! thrashing, and shoreline/edge cells always steer cleanly toward the nearest
//! reachable neighbor (never straight into water or cliffs).

use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap};

use crate::terrain::TerrainGrid;
pub use crate::types::NavLayer;
use crate::types::TerrainCell;

/// Coarse navigation tile shift (`1 << 1` = 2 world tiles per flow cell).
const NAV_SHIFT: u32 = 1;
/// Goal quantization shift (`1 << 2` = 4 nav cells = 8 world tiles per shared flow field).
const GOAL_BUCKET_SHIFT: u32 = 2;
const MAX_CACHED_FIELDS: usize = 96;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct FlowKey {
    layer: NavLayer,
    bucket_x: u16,
    bucket_z: u16,
}

/// Precomputed 2D steering vector field over the coarse nav grid.
#[derive(Debug, Clone)]
pub struct FlowField {
    pub nav_w: usize,
    pub nav_h: usize,
    /// Unit steering vectors `(dir_x, dir_z)` per coarse cell.
    pub dir_x: Vec<f32>,
    pub dir_z: Vec<f32>,
    last_used_tick: u32,
}

/// LRU cache of multi-layer flow fields, automatically invalidated on obstacle changes.
#[derive(Debug, Clone)]
pub struct FlowFieldCache {
    nav_w: usize,
    nav_h: usize,
    obstacle_version: u32,
    entries: HashMap<FlowKey, FlowField>,
}

impl FlowFieldCache {
    pub fn new(map_width: u32, map_height: u32) -> Self {
        let nav_w = ((map_width as usize) >> NAV_SHIFT).max(1);
        let nav_h = ((map_height as usize) >> NAV_SHIFT).max(1);
        Self {
            nav_w,
            nav_h,
            obstacle_version: 0,
            entries: HashMap::with_capacity(MAX_CACHED_FIELDS),
        }
    }

    #[inline]
    pub fn to_nav_cell(&self, x: f32, z: f32) -> (u16, u16) {
        let nx = ((x.max(0.0) as usize) >> NAV_SHIFT).min(self.nav_w - 1) as u16;
        let nz = ((z.max(0.0) as usize) >> NAV_SHIFT).min(self.nav_h - 1) as u16;
        (nx, nz)
    }

    #[inline]
    fn to_goal_bucket(&self, x: f32, z: f32) -> (u16, u16) {
        let (nx, nz) = self.to_nav_cell(x, z);
        (nx >> GOAL_BUCKET_SHIFT, nz >> GOAL_BUCKET_SHIFT)
    }

    #[inline]
    fn bucket_center_nav(&self, bx: u16, bz: u16) -> (u16, u16) {
        let half = (1usize << GOAL_BUCKET_SHIFT) / 2;
        let gx = (((bx as usize) << GOAL_BUCKET_SHIFT) + half).min(self.nav_w - 1) as u16;
        let gz = (((bz as usize) << GOAL_BUCKET_SHIFT) + half).min(self.nav_h - 1) as u16;
        (gx, gz)
    }

    /// Invalidates cached fields whenever building occupancy changes.
    pub fn sync_obstacles(&mut self, terrain: &TerrainGrid) {
        if self.obstacle_version != terrain.obstacle_version {
            self.entries.clear();
            self.obstacle_version = terrain.obstacle_version;
        }
    }

    /// Ensures flow fields exist for a batch of `(layer, goal_x, goal_z)` requests.
    /// Deduplicates by 8-tile goal bucket so large armies share 1-2 fields with zero thrashing.
    pub fn ensure_fields(
        &mut self,
        terrain: &TerrainGrid,
        requests: &[(NavLayer, f32, f32)],
        tick: u32,
    ) {
        self.sync_obstacles(terrain);
        for &(layer, gx, gz) in requests {
            let (bucket_x, bucket_z) = self.to_goal_bucket(gx, gz);
            let key = FlowKey {
                layer,
                bucket_x,
                bucket_z,
            };
            if let Some(entry) = self.entries.get_mut(&key) {
                entry.last_used_tick = tick;
                continue;
            }
            if self.entries.len() >= MAX_CACHED_FIELDS {
                if let Some((&evict_key, _)) =
                    self.entries.iter().min_by_key(|(_, ff)| ff.last_used_tick)
                {
                    self.entries.remove(&evict_key);
                }
            }
            let (goal_x, goal_z) = self.bucket_center_nav(bucket_x, bucket_z);
            let ff =
                compute_flow_field(terrain, self.nav_w, self.nav_h, layer, goal_x, goal_z, tick);
            self.entries.insert(key, ff);
        }
    }

    /// Read-only steering lookup safe for parallel `rayon` worker threads.
    #[inline]
    pub fn sample_direction(
        &self,
        layer: NavLayer,
        from_x: f32,
        from_z: f32,
        goal_x: f32,
        goal_z: f32,
        terrain: &TerrainGrid,
    ) -> (f32, f32) {
        let (fnx, fnz) = self.to_nav_cell(from_x, from_z);
        let (fbx, fbz) = self.to_goal_bucket(from_x, from_z);
        let (gbx, gbz) = self.to_goal_bucket(goal_x, goal_z);

        // If already inside the destination 8-tile bucket and straight path is footprint-clear,
        // steer directly to the unit's exact personal dispersed slot.
        let unit_kind = layer.sample_unit_kind();
        if fbx == gbx && fbz == gbz {
            let mid_x = (from_x + goal_x) * 0.5;
            let mid_z = (from_z + goal_z) * 0.5;
            if terrain.is_unit_footprint_passable(unit_kind, mid_x, mid_z, 0.05) {
                let dx = goal_x - from_x;
                let dz = goal_z - from_z;
                let len = (dx * dx + dz * dz).sqrt();
                return if len > 1e-4 {
                    (dx / len, dz / len)
                } else {
                    (0.0, 0.0)
                };
            }
        }

        let key = FlowKey {
            layer,
            bucket_x: gbx,
            bucket_z: gbz,
        };
        if let Some(ff) = self.entries.get(&key) {
            let idx = (fnz as usize) * ff.nav_w + (fnx as usize);
            let vx = ff.dir_x[idx];
            let vz = ff.dir_z[idx];
            if vx * vx + vz * vz > 1e-4 {
                return (vx, vz);
            }
        }

        // Direct vector fallback if unreachable or uncached
        let dx = goal_x - from_x;
        let dz = goal_z - from_z;
        let len = (dx * dx + dz * dz).sqrt();
        if len > 1e-4 {
            (dx / len, dz / len)
        } else {
            (0.0, 0.0)
        }
    }

    pub fn cached_count(&self) -> usize {
        self.entries.len()
    }
}

fn nav_cell_cost(terrain: &TerrainGrid, layer: NavLayer, nx: usize, nz: usize) -> u16 {
    let base_x = (nx << NAV_SHIFT) as u32;
    let base_z = (nz << NAV_SHIFT) as u32;
    let unit_kind = layer.sample_unit_kind();
    let check_r = match layer {
        NavLayer::Infantry => unit_kind.radius() + 0.03,
        NavLayer::Tank => unit_kind.radius() + 0.05,
    };

    let mut passable_sub = 0u32;
    let mut footprint_sub = 0u32;
    let mut best_cost = 255u16;

    for oz in 0..(1u32 << NAV_SHIFT) {
        for ox in 0..(1u32 << NAV_SHIFT) {
            let tx = (base_x + ox).min(terrain.width - 1);
            let tz = (base_z + oz).min(terrain.height - 1);
            let cell = terrain.cell_at(tx, tz);
            let bldg = terrain.building_at(tx, tz);
            if bldg != 0 || !cell.is_passable(unit_kind) {
                continue;
            }
            passable_sub += 1;
            let sx = tx as f32 + 0.5;
            let sz = tz as f32 + 0.5;
            if terrain.is_footprint_passable(sx, sz, check_r, layer) {
                footprint_sub += 1;
            }
            let c = match cell {
                TerrainCell::Bridge => 6,
                TerrainCell::Road => 8,
                TerrainCell::Open => 10,
                TerrainCell::Forest => 12,
                TerrainCell::Cliff | TerrainCell::Water => 255,
            };
            if c < best_cost {
                best_cost = c;
            }
        }
    }

    if footprint_sub == 0 {
        // Also check the exact center of the 2x2 nav cell in case all 4 sub-centers clip an edge
        // while the cell center itself clears both edges (e.g., narrow bridge or corridor).
        let center_x = base_x as f32 + 1.0;
        let center_z = base_z as f32 + 1.0;
        if passable_sub >= 2 && terrain.is_footprint_passable(center_x, center_z, check_r, layer) {
            let edge_penalty = match layer {
                NavLayer::Infantry => 6,
                NavLayer::Tank => 14,
            };
            return best_cost.saturating_add(edge_penalty);
        }
        return u16::MAX;
    }

    // Prefer wide open / bridge-center cells over shoreline/wall-hugging edge cells
    if passable_sub == 4 && footprint_sub == 4 {
        best_cost
    } else {
        let edge_penalty = match layer {
            NavLayer::Infantry => 6,
            NavLayer::Tank => 14,
        };
        best_cost.saturating_add(edge_penalty)
    }
}

fn compute_flow_field(
    terrain: &TerrainGrid,
    nav_w: usize,
    nav_h: usize,
    layer: NavLayer,
    goal_x: u16,
    goal_z: u16,
    tick: u32,
) -> FlowField {
    let total = nav_w * nav_h;
    let mut cell_costs = vec![0u16; total];
    for nz in 0..nav_h {
        let row = nz * nav_w;
        for nx in 0..nav_w {
            cell_costs[row + nx] = nav_cell_cost(terrain, layer, nx, nz);
        }
    }

    // If goal cell is blocked (e.g., building center or river), snap to nearest passable nav cell
    let mut gx = goal_x as usize;
    let mut gz = goal_z as usize;
    if cell_costs[gz * nav_w + gx] == u16::MAX {
        'search: for r in 1..=12_i32 {
            for dz in -r..=r {
                for dx in -r..=r {
                    let nx = gx as i32 + dx;
                    let nz = gz as i32 + dz;
                    if nx >= 0 && nz >= 0 && (nx as usize) < nav_w && (nz as usize) < nav_h {
                        let ux = nx as usize;
                        let uz = nz as usize;
                        if cell_costs[uz * nav_w + ux] != u16::MAX {
                            gx = ux;
                            gz = uz;
                            break 'search;
                        }
                    }
                }
            }
        }
    }

    let mut dist = vec![u32::MAX; total];
    let mut heap: BinaryHeap<Reverse<(u32, usize)>> = BinaryHeap::with_capacity(512);
    let goal_idx = gz * nav_w + gx;
    dist[goal_idx] = 0;
    heap.push(Reverse((0, goal_idx)));

    const DIRS: [(i32, i32, u32); 8] = [
        (1, 0, 10),
        (-1, 0, 10),
        (0, 1, 10),
        (0, -1, 10),
        (1, 1, 14),
        (-1, 1, 14),
        (1, -1, 14),
        (-1, -1, 14),
    ];

    while let Some(Reverse((d, idx))) = heap.pop() {
        if d > dist[idx] {
            continue;
        }
        let cx = (idx % nav_w) as i32;
        let cz = (idx / nav_w) as i32;

        for &(ox, oz, step_mul) in &DIRS {
            let nx = cx + ox;
            let nz = cz + oz;
            if nx < 0 || nz < 0 || (nx as usize) >= nav_w || (nz as usize) >= nav_h {
                continue;
            }
            let nidx = (nz as usize) * nav_w + (nx as usize);
            let cost = cell_costs[nidx];
            if cost == u16::MAX {
                continue;
            }
            // Prevent diagonal corner cutting through impassable walls/cliffs
            if ox != 0 && oz != 0 {
                let adj1 = (cz as usize) * nav_w + (nx as usize);
                let adj2 = (nz as usize) * nav_w + (cx as usize);
                if cell_costs[adj1] == u16::MAX || cell_costs[adj2] == u16::MAX {
                    continue;
                }
            }
            let nd = d.saturating_add((cost as u32) * step_mul / 10);
            if nd < dist[nidx] {
                dist[nidx] = nd;
                heap.push(Reverse((nd, nidx)));
            }
        }
    }

    // Build smooth steering vector field pointing toward lowest-cost neighbor.
    // IMPORTANT: Even shoreline/edge cells with `dist == u32::MAX` (e.g., 1 land tile + 3 water tiles)
    // point toward their lowest-`dist` reachable land neighbor so units on a riverbank steer cleanly
    // along the bank onto the bridge instead of falling back to straight-line steering into water!
    let mut dir_x = vec![0.0_f32; total];
    let mut dir_z = vec![0.0_f32; total];

    for nz in 0..nav_h {
        for nx in 0..nav_w {
            let idx = nz * nav_w + nx;
            let cur_d = dist[idx];
            if cur_d == 0 {
                continue;
            }
            let mut best_d = cur_d;
            let mut best_dx = 0.0_f32;
            let mut best_dz = 0.0_f32;

            for &(ox, oz, _) in &DIRS {
                let tx = nx as i32 + ox;
                let tz = nz as i32 + oz;
                if tx < 0 || tz < 0 || (tx as usize) >= nav_w || (tz as usize) >= nav_h {
                    continue;
                }
                let nidx = (tz as usize) * nav_w + (tx as usize);
                if dist[nidx] < best_d {
                    best_d = dist[nidx];
                    best_dx = ox as f32;
                    best_dz = oz as f32;
                }
            }

            // If still unreachable (e.g. 2 cells deep on a diagonal shore), search radius 2
            if best_d == u32::MAX {
                for oz in -2..=2_i32 {
                    for ox in -2..=2_i32 {
                        if ox == 0 && oz == 0 {
                            continue;
                        }
                        let tx = nx as i32 + ox;
                        let tz = nz as i32 + oz;
                        if tx < 0 || tz < 0 || (tx as usize) >= nav_w || (tz as usize) >= nav_h {
                            continue;
                        }
                        let nidx = (tz as usize) * nav_w + (tx as usize);
                        if dist[nidx] < best_d {
                            best_d = dist[nidx];
                            best_dx = ox as f32;
                            best_dz = oz as f32;
                        }
                    }
                }
            }

            let len = (best_dx * best_dx + best_dz * best_dz).sqrt();
            if len > 1e-4 {
                dir_x[idx] = best_dx / len;
                dir_z[idx] = best_dz / len;
            }
        }
    }

    FlowField {
        nav_w,
        nav_h,
        dir_x,
        dir_z,
        last_used_tick: tick,
    }
}
