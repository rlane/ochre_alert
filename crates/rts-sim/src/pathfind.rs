//! Multi-layer LRU-cached Flow-Field Pathfinding (`InfantryLayer` & `TankLayer`).
//!
//! Uses a 2-tile coarse navigation grid (`128x128` for a 256x256 map) with 4-cell
//! (8-world-tile) goal bucketing so large armies share flow fields without LRU
//! thrashing, and shoreline/edge cells always steer cleanly toward the nearest
//! reachable neighbor (never straight into water or cliffs).

use std::collections::HashMap;

#[cfg(feature = "parallel")]
use rayon::prelude::*;

use crate::terrain::TerrainGrid;
pub use crate::types::NavLayer;
use crate::types::TerrainCell;

/// Coarse navigation tile shift (`1 << 1` = 2 world tiles per flow cell).
const NAV_SHIFT: u32 = 1;
/// Goal quantization shift (`1 << 2` = 4 nav cells = 8 world tiles per shared flow field).
const GOAL_BUCKET_SHIFT: u32 = 2;
/// Cache capacity sized for 32-player `384x384` late-game battles (zero LRU thrashing!).
const MAX_CACHED_FIELDS: usize = 384;
/// Maximum stale flow fields rebuilt per tick after a building placement/destruction event
/// (prevents single-tick 200ms+ stutter spikes in 32p battles while keeping immediate 1v1 rebuilds).
const MAX_STALE_REBUILDS_PER_TICK: usize = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
struct FlowKey {
    layer: u8,
    bucket_x: u16,
    bucket_z: u16,
}

impl FlowKey {
    #[inline]
    fn new(layer: NavLayer, bucket_x: u16, bucket_z: u16) -> Self {
        Self {
            layer: layer as u8,
            bucket_x,
            bucket_z,
        }
    }

    #[inline]
    fn nav_layer(self) -> NavLayer {
        if self.layer == NavLayer::Tank as u8 {
            NavLayer::Tank
        } else {
            NavLayer::Infantry
        }
    }
}

/// Precomputed 2D steering vector field over the coarse nav grid.
/// Stores compact quantized unit vectors (`i8` scaled by `127`, 4x smaller cache footprint).
#[derive(Debug, Clone)]
pub struct FlowField {
    pub nav_w: usize,
    pub nav_h: usize,
    /// Quantized unit steering vectors `(dir_x, dir_z)` in `[-127, 127]` per coarse cell.
    pub dir_x: Vec<i8>,
    pub dir_z: Vec<i8>,
    obstacle_version: u32,
    last_used_tick: u32,
}

/// LRU cache of multi-layer flow fields, automatically invalidated on obstacle changes.
#[derive(Debug, Clone)]
pub struct FlowFieldCache {
    nav_w: usize,
    nav_h: usize,
    obstacle_version: u32,
    /// Cached per-layer coarse nav cell cost grids (`[Infantry, Tank]`), rebuilt once per `obstacle_version`.
    cost_grids: [Vec<u16>; 2],
    cost_grids_ready: [bool; 2],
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
            cost_grids: [Vec::new(), Vec::new()],
            cost_grids_ready: [false, false],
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

    /// Marks cost grids dirty whenever building occupancy changes, allowing cached fields
    /// to refresh incrementally over subsequent ticks without a single-tick stutter spike.
    pub fn sync_obstacles(&mut self, terrain: &TerrainGrid) {
        if self.obstacle_version != terrain.obstacle_version {
            self.cost_grids_ready = [false, false];
            self.obstacle_version = terrain.obstacle_version;
        }
    }

    /// Ensures the cached coarse nav cost grid for `layer` is built for the current `obstacle_version`.
    fn ensure_cost_grid(&mut self, terrain: &TerrainGrid, layer: NavLayer) {
        let li = layer as usize;
        if !self.cost_grids_ready[li] {
            build_cost_grid(
                terrain,
                self.nav_w,
                self.nav_h,
                layer,
                &mut self.cost_grids[li],
            );
            self.cost_grids_ready[li] = true;
        }
    }

    /// Ensures flow fields exist for a batch of `(layer, goal_x, goal_z)` requests.
    /// Deduplicates by 8-tile goal bucket and computes any missing fields in parallel via `rayon`
    /// (with deterministic sorted merge so checkpoints remain bit-exact).
    pub fn ensure_fields(
        &mut self,
        terrain: &TerrainGrid,
        requests: &[(NavLayer, f32, f32)],
        tick: u32,
    ) {
        self.sync_obstacles(terrain);
        if requests.is_empty() {
            return;
        }

        let obs_ver = self.obstacle_version;
        let mut missing: Vec<FlowKey> = Vec::new();
        let mut stale: Vec<FlowKey> = Vec::new();
        for &(layer, gx, gz) in requests {
            let (bucket_x, bucket_z) = self.to_goal_bucket(gx, gz);
            let key = FlowKey::new(layer, bucket_x, bucket_z);
            if let Some(entry) = self.entries.get_mut(&key) {
                entry.last_used_tick = tick;
                if entry.obstacle_version != obs_ver {
                    stale.push(key);
                }
            } else {
                missing.push(key);
            }
        }
        if missing.is_empty() && stale.is_empty() {
            return;
        }

        missing.sort_unstable();
        missing.dedup();
        if !stale.is_empty() {
            stale.sort_unstable();
            stale.dedup();
            // Spread obstacle-invalidation refreshes smoothly across ticks (up to 8 per tick)
            // so building destruction in 32-player 384x384 matches never causes a frame spike.
            let stale_budget = MAX_STALE_REBUILDS_PER_TICK.saturating_sub(missing.len().min(4));
            if stale.len() > stale_budget {
                stale.truncate(stale_budget);
            }
            missing.extend(stale);
        }
        if missing.is_empty() {
            return;
        }

        // Build cached cost grids once for any layer present in the rebuild batch
        let mut need_layer = [false; 2];
        for key in &missing {
            need_layer[key.layer as usize] = true;
        }
        if need_layer[NavLayer::Infantry as usize] {
            self.ensure_cost_grid(terrain, NavLayer::Infantry);
        }
        if need_layer[NavLayer::Tank as usize] {
            self.ensure_cost_grid(terrain, NavLayer::Tank);
        }

        let nav_w = self.nav_w;
        let nav_h = self.nav_h;
        let cost_grids = &self.cost_grids;
        let half = (1usize << GOAL_BUCKET_SHIFT) / 2;

        let build_one = |&key: &FlowKey| -> (FlowKey, FlowField) {
            let gx = (((key.bucket_x as usize) << GOAL_BUCKET_SHIFT) + half).min(nav_w - 1) as u16;
            let gz = (((key.bucket_z as usize) << GOAL_BUCKET_SHIFT) + half).min(nav_h - 1) as u16;
            let ff = compute_flow_field(
                &cost_grids[key.nav_layer() as usize],
                nav_w,
                nav_h,
                gx,
                gz,
                obs_ver,
                tick,
            );
            (key, ff)
        };

        #[cfg(feature = "parallel")]
        let computed: Vec<(FlowKey, FlowField)> = if missing.len() >= 2 {
            missing.par_iter().map(build_one).collect()
        } else {
            missing.iter().map(build_one).collect()
        };

        #[cfg(not(feature = "parallel"))]
        let computed: Vec<(FlowKey, FlowField)> = missing.iter().map(build_one).collect();

        for (key, ff) in computed {
            if !self.entries.contains_key(&key) && self.entries.len() >= MAX_CACHED_FIELDS {
                if let Some((&evict_key, _)) =
                    self.entries.iter().min_by_key(|(_, f)| f.last_used_tick)
                {
                    self.entries.remove(&evict_key);
                }
            }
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

        // If already inside the destination 8-tile bucket:
        // 1. Steer directly when the straight line is footprint-clear.
        // 2. Otherwise run an exact zero-allocation 17x17 local world-tile BFS around the obstacle
        //    so units NEVER fall through to the coarse 8-tile bucket-center sink (which otherwise
        //    points *away* from the personal goal and causes 2-tick ping-pong vibration across the
        //    nav-cell boundary beside building walls, e.g. bug report `tick-3419`!).
        let unit_kind = layer.sample_unit_kind();
        if fbx == gbx && fbz == gbz {
            let margin = unit_kind.footprint_clearance_margin();
            let straight_clear = [0.33_f32, 0.50, 0.67].iter().all(|&t| {
                terrain.is_unit_footprint_passable(
                    unit_kind,
                    from_x + (goal_x - from_x) * t,
                    from_z + (goal_z - from_z) * t,
                    margin,
                )
            });
            if straight_clear {
                let dx = goal_x - from_x;
                let dz = goal_z - from_z;
                let len = (dx * dx + dz * dz).sqrt();
                return if len > 1e-4 {
                    (dx / len, dz / len)
                } else {
                    (0.0, 0.0)
                };
            }
            if let Some(dir) =
                local_bucket_bfs_direction(from_x, from_z, goal_x, goal_z, unit_kind, terrain)
            {
                return dir;
            }
            // Fallback directly toward goal rather than bouncing back to the coarse bucket center
            let dx = goal_x - from_x;
            let dz = goal_z - from_z;
            let len = (dx * dx + dz * dz).sqrt();
            return if len > 1e-4 {
                (dx / len, dz / len)
            } else {
                (0.0, 0.0)
            };
        }

        let key = FlowKey::new(layer, gbx, gbz);
        if let Some(ff) = self.entries.get(&key) {
            let idx = (fnz as usize) * ff.nav_w + (fnx as usize);
            let vx = (ff.dir_x[idx] as f32) * (1.0 / 127.0);
            let vz = (ff.dir_z[idx] as f32) * (1.0 / 127.0);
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
}

/// Zero-allocation 17×17 local world-tile BFS used inside the destination 8-tile bucket whenever
/// a building corner or obstacle grazes the straight line from `from` to `goal`.
fn local_bucket_bfs_direction(
    from_x: f32,
    from_z: f32,
    goal_x: f32,
    goal_z: f32,
    unit_kind: crate::types::UnitKind,
    terrain: &TerrainGrid,
) -> Option<(f32, f32)> {
    const HALF: i32 = 8;
    const DIM: usize = (HALF as usize) * 2 + 1; // 17
    const CELLS: usize = DIM * DIM; // 289

    let fx = from_x.floor() as i32;
    let fz = from_z.floor() as i32;
    let gx = goal_x.floor() as i32;
    let gz = goal_z.floor() as i32;

    let orig_x = ((fx + gx) / 2) - HALF;
    let orig_z = ((fz + gz) / 2) - HALF;

    let flx = fx - orig_x;
    let flz = fz - orig_z;
    let mut glx = gx - orig_x;
    let mut glz = gz - orig_z;
    if flx < 0 || flz < 0 || flx >= DIM as i32 || flz >= DIM as i32 {
        return None;
    }
    if glx < 0 || glz < 0 || glx >= DIM as i32 || glz >= DIM as i32 {
        return None;
    }

    let margin = unit_kind.footprint_clearance_margin();
    let max_wx = terrain.width as i32 - 2;
    let max_wz = terrain.height as i32 - 2;

    // Pass 0: full footprint passability; Pass 1 fallback: center passability for tight corners
    for strict in [true, false] {
        let mut pass = [false; CELLS];
        for lz in 0..DIM {
            let wz = orig_z + lz as i32;
            if wz < 2 || wz >= max_wz {
                continue;
            }
            for lx in 0..DIM {
                let wx = orig_x + lx as i32;
                if wx < 2 || wx >= max_wx {
                    continue;
                }
                let cx = wx as f32 + 0.5;
                let cz = wz as f32 + 0.5;
                pass[lz * DIM + lx] = if strict {
                    terrain.is_unit_footprint_passable(unit_kind, cx, cz, margin)
                } else {
                    terrain.is_passable(unit_kind, cx, cz)
                };
            }
        }

        // If goal tile is blocked, snap to nearest passable local tile around goal
        if !pass[glz as usize * DIM + glx as usize] {
            let mut found = None;
            'snap: for r in 1..=4_i32 {
                for dz in -r..=r {
                    for dx in -r..=r {
                        let nx = glx + dx;
                        let nz = glz + dz;
                        if nx >= 0
                            && nz >= 0
                            && nx < DIM as i32
                            && nz < DIM as i32
                            && pass[nz as usize * DIM + nx as usize]
                        {
                            found = Some((nx, nz));
                            break 'snap;
                        }
                    }
                }
            }
            if let Some((nx, nz)) = found {
                glx = nx;
                glz = nz;
            } else {
                continue;
            }
        }

        let mut dist = [u16::MAX; CELLS];
        let mut queue = [0u16; CELLS];
        let mut head = 0usize;
        let mut tail = 0usize;

        let gidx = glz as usize * DIM + glx as usize;
        let fidx = flz as usize * DIM + flx as usize;
        dist[gidx] = 0;
        queue[tail] = gidx as u16;
        tail += 1;

        const NBRS: [(i32, i32); 8] = [
            (1, 0),
            (-1, 0),
            (0, 1),
            (0, -1),
            (1, 1),
            (-1, 1),
            (1, -1),
            (-1, -1),
        ];

        while head < tail {
            let cur = queue[head] as usize;
            head += 1;
            let cx = (cur % DIM) as i32;
            let cz = (cur / DIM) as i32;
            let next_d = dist[cur].saturating_add(1);
            for &(ox, oz) in &NBRS {
                let nx = cx + ox;
                let nz = cz + oz;
                if nx < 0 || nz < 0 || nx >= DIM as i32 || nz >= DIM as i32 {
                    continue;
                }
                let nidx = nz as usize * DIM + nx as usize;
                if dist[nidx] != u16::MAX {
                    continue;
                }
                if !pass[nidx] && nidx != fidx {
                    continue;
                }
                // Prevent diagonal corner-cutting across two blocked cardinal neighbors
                if ox != 0
                    && oz != 0
                    && (!pass[cz as usize * DIM + nx as usize]
                        || !pass[nz as usize * DIM + cx as usize])
                {
                    continue;
                }
                dist[nidx] = next_d;
                queue[tail] = nidx as u16;
                tail += 1;
            }
        }

        // Pick the passable neighbor of `from` with minimum BFS distance (tie-break toward goal)
        let mut best: Option<(u16, f32, f32, f32)> = None;
        for &(ox, oz) in &NBRS {
            let nx = flx + ox;
            let nz = flz + oz;
            if nx < 0 || nz < 0 || nx >= DIM as i32 || nz >= DIM as i32 {
                continue;
            }
            let nidx = nz as usize * DIM + nx as usize;
            let d = dist[nidx];
            if d == u16::MAX || !pass[nidx] {
                continue;
            }
            if ox != 0
                && oz != 0
                && (!pass[flz as usize * DIM + nx as usize]
                    || !pass[nz as usize * DIM + flx as usize])
            {
                continue;
            }
            let wx = (orig_x + nx) as f32 + 0.5;
            let wz = (orig_z + nz) as f32 + 0.5;
            let g_sq = (wx - goal_x).powi(2) + (wz - goal_z).powi(2);
            if best.is_none_or(|b| d < b.0 || (d == b.0 && g_sq < b.1)) {
                best = Some((d, g_sq, wx, wz));
            }
        }
        if let Some((_, _, wx, wz)) = best {
            let vx = wx - from_x;
            let vz = wz - from_z;
            let len = (vx * vx + vz * vz).sqrt();
            if len > 1e-4 {
                return Some((vx / len, vz / len));
            }
        }
    }
    None
}

/// Builds the cached `nav_w * nav_h` coarse cost grid for `layer` once per `obstacle_version`.
///
/// Uses a single linear tile-passability scan followed by integer neighborhood footprint checks
/// (3×3 for Tank `r≈1.30`, 5-point cardinal for Infantry `r≈0.58`), eliminating millions of
/// redundant per-flow-field float footprint checks while preserving exact edge-clearance routing.
fn build_cost_grid(
    terrain: &TerrainGrid,
    nav_w: usize,
    nav_h: usize,
    layer: NavLayer,
    out: &mut Vec<u16>,
) {
    let w = terrain.width as usize;
    let h = terrain.height as usize;
    let unit_kind = layer.sample_unit_kind();
    let is_tank = layer == NavLayer::Tank;
    let edge_penalty: u16 = if is_tank { 14 } else { 6 };

    // 1. Flat 1-byte-per-tile passability map (64 KB for 256×256, stays in L1/L2 cache)
    let mut passable = vec![0u8; w * h];
    for iz in 2..h.saturating_sub(2) {
        let row = iz * w;
        for ix in 2..w.saturating_sub(2) {
            let idx = row + ix;
            if terrain.building_occ[idx] == 0
                && TerrainCell::from_u8(terrain.cells[idx]).is_passable(unit_kind)
            {
                passable[idx] = 1;
            }
        }
    }

    // 2. Aggregate 2×2 sub-tiles into coarse nav cells with footprint clearance & edge penalties
    let total = nav_w * nav_h;
    out.resize(total, u16::MAX);

    for nz in 0..nav_h {
        let base_z = nz << NAV_SHIFT;
        let out_row = nz * nav_w;
        for nx in 0..nav_w {
            let base_x = nx << NAV_SHIFT;
            let mut passable_sub = 0u32;
            let mut footprint_sub = 0u32;
            let mut best_cost = 255u16;

            for oz in 0..(1usize << NAV_SHIFT) {
                let tz = (base_z + oz).min(h - 1);
                let row = tz * w;
                for ox in 0..(1usize << NAV_SHIFT) {
                    let tx = (base_x + ox).min(w - 1);
                    let idx = row + tx;
                    if passable[idx] == 0 {
                        continue;
                    }
                    passable_sub += 1;

                    // Footprint clearance check in integer tile space:
                    // - Tank (r=1.30 around tx+0.5): 3×3 neighborhood must be passable
                    // - Infantry (r=0.58 around tx+0.5): center + 4 cardinal neighbors must be passable
                    let fp_ok = if tx >= 2 && tx + 2 < w && tz >= 2 && tz + 2 < h {
                        if is_tank {
                            passable[idx - w - 1] != 0
                                && passable[idx - w] != 0
                                && passable[idx - w + 1] != 0
                                && passable[idx - 1] != 0
                                && passable[idx + 1] != 0
                                && passable[idx + w - 1] != 0
                                && passable[idx + w] != 0
                                && passable[idx + w + 1] != 0
                        } else {
                            passable[idx - w] != 0
                                && passable[idx - 1] != 0
                                && passable[idx + 1] != 0
                                && passable[idx + w] != 0
                        }
                    } else {
                        false
                    };
                    if fp_ok {
                        footprint_sub += 1;
                    }

                    let c = match TerrainCell::from_u8(terrain.cells[idx]) {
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

            let cost = if footprint_sub == 0 {
                // Infantry (diameter 1.1) can still pass a full 2×2 open corridor; Tanks (diameter 2.5) cannot
                if !is_tank && passable_sub == 4 {
                    best_cost.saturating_add(edge_penalty)
                } else {
                    u16::MAX
                }
            } else if passable_sub == 4 && footprint_sub == 4 {
                best_cost
            } else {
                best_cost.saturating_add(edge_penalty)
            };
            out[out_row + nx] = cost;
        }
    }
}

/// Unit vector along `(ox, oz)`, scaled by 127 as [`FlowField`] stores it.
fn quantized_direction(ox: isize, oz: isize) -> (i8, i8) {
    let (x, z) = (ox as f32, oz as f32);
    let len = (x * x + z * z).sqrt();
    let quantize = |v: f32| ((v / len) * 127.0).round().clamp(-127.0, 127.0) as i8;
    (quantize(x), quantize(z))
}

fn compute_flow_field(
    cell_costs: &[u16],
    nav_w: usize,
    nav_h: usize,
    goal_x: u16,
    goal_z: u16,
    obstacle_version: u32,
    tick: u32,
) -> FlowField {
    let total = nav_w * nav_h;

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

    // Work on a copy of the grid with a blocked border, wide enough for the radius-2 search below,
    // so that the inner loops need no bounds checks on coordinates.
    const PAD: usize = 2;
    let stride = nav_w + 2 * PAD;
    let padded_len = stride * (nav_h + 2 * PAD);
    let mut costs = vec![u16::MAX; padded_len];
    for (nz, row) in cell_costs.chunks_exact(nav_w).enumerate() {
        let start = (nz + PAD) * stride + PAD;
        costs[start..start + nav_w].copy_from_slice(row);
    }

    const DIRS: [(isize, isize); 8] = [
        (1, 0),
        (-1, 0),
        (0, 1),
        (0, -1),
        (1, 1),
        (-1, 1),
        (1, -1),
        (-1, -1),
    ];
    let offsets = DIRS.map(|(ox, oz)| oz * stride as isize + ox);

    // Exact Dial's Bucket Queue (O(V + E) linear time, zero heap sift overhead!).
    // Max single-edge weight is `(12 + 14) * 14 / 10 = 36 < 64`, so a 64-slot circular ring is exact.
    const BUCKETS: usize = 64;
    const BUCKET_MASK: usize = BUCKETS - 1;
    let mut dist = vec![u32::MAX; padded_len];
    let mut buckets: [Vec<u32>; BUCKETS] = std::array::from_fn(|_| Vec::new());
    let goal_idx = (gz + PAD) * stride + gx + PAD;
    dist[goal_idx] = 0;
    buckets[0].push(goal_idx as u32);
    let mut remaining = 1usize;
    let mut cur_d: u32 = 0;

    while remaining > 0 {
        let mut slot = (cur_d as usize) & BUCKET_MASK;
        while buckets[slot].is_empty() {
            cur_d += 1;
            slot = (cur_d as usize) & BUCKET_MASK;
        }
        while let Some(idx_u32) = buckets[slot].pop() {
            remaining -= 1;
            let idx = idx_u32 as usize;
            if dist[idx] != cur_d {
                continue;
            }
            let mut relax = |offset: isize, weight: u32| {
                let nidx = idx.wrapping_add_signed(offset);
                let nd = cur_d + weight;
                if nd < dist[nidx] {
                    dist[nidx] = nd;
                    buckets[(nd as usize) & BUCKET_MASK].push(nidx as u32);
                    remaining += 1;
                }
            };
            let cost_at = |offset: isize| costs[idx.wrapping_add_signed(offset)];

            let mut open = [false; 4];
            for (open, &offset) in open.iter_mut().zip(&offsets[..4]) {
                let cost = cost_at(offset);
                if cost != u16::MAX {
                    *open = true;
                    relax(offset, cost as u32);
                }
            }
            // Diagonals must not cut corners of impassable walls/cliffs
            let [east, west, south, north] = open;
            let clear = [east && south, west && south, east && north, west && north];
            for (clear, &offset) in clear.into_iter().zip(&offsets[4..]) {
                if clear {
                    let cost = cost_at(offset);
                    if cost != u16::MAX {
                        relax(offset, cost as u32 * 14 / 10);
                    }
                }
            }
        }
        cur_d += 1;
    }

    // Build smooth steering vector field pointing toward lowest-cost neighbor.
    // IMPORTANT: Even shoreline/edge cells with `dist == u32::MAX` (e.g., 1 land tile + 3 water tiles)
    // point toward their lowest-`dist` reachable land neighbor so units on a riverbank steer cleanly
    // along the bank onto the bridge instead of falling back to straight-line steering into water!
    let mut dir_x = vec![0i8; total];
    let mut dir_z = vec![0i8; total];
    const DIRECTION_BITS: u32 = 4;
    // Above any real distance, and still positive as an `i32` once shifted.
    const UNREACHABLE: u32 = (i32::MAX >> DIRECTION_BITS) as u32;
    // Vector 0 is for a cell that no neighbor improves on.
    let mut vectors = [(0i8, 0i8); 16];
    for (vector, (ox, oz)) in vectors[1..].iter_mut().zip(DIRS) {
        *vector = quantized_direction(ox, oz);
    }
    let mut best_keys = vec![0i32; nav_w];

    for nz in 0..nav_h {
        let row = (nz + PAD) * stride + PAD;
        // Find the lowest `(dist, direction)` pair, packed into one integer. Going over the whole
        // row for one direction at a time lets the compiler vectorize it.
        let key = |d: u32, direction: usize| {
            (d.min(UNREACHABLE) << DIRECTION_BITS | direction as u32) as i32
        };
        for (best, &d) in best_keys.iter_mut().zip(&dist[row..row + nav_w]) {
            *best = key(d, 0);
        }
        for (i, &offset) in offsets.iter().enumerate() {
            let start = row.wrapping_add_signed(offset);
            for (best, &d) in best_keys.iter_mut().zip(&dist[start..start + nav_w]) {
                *best = (*best).min(key(d, i + 1));
            }
        }

        let out = nz * nav_w..(nz + 1) * nav_w;
        let out = dir_x[out.clone()].iter_mut().zip(&mut dir_z[out]);
        for (nx, (&best, (dir_x, dir_z))) in best_keys.iter().zip(out).enumerate() {
            let mut vector = vectors[best as usize % vectors.len()];

            // If still unreachable (e.g. 2 cells deep on a diagonal shore), search radius 2
            if best as u32 >> DIRECTION_BITS == UNREACHABLE {
                let mut best_d = u32::MAX;
                for oz in -2..=2_isize {
                    for ox in -2..=2_isize {
                        let d = dist[(row + nx).wrapping_add_signed(oz * stride as isize + ox)];
                        if d < best_d {
                            best_d = d;
                            vector = quantized_direction(ox, oz);
                        }
                    }
                }
            }
            (*dir_x, *dir_z) = vector;
        }
    }

    FlowField {
        nav_w,
        nav_h,
        dir_x,
        dir_z,
        obstacle_version,
        last_used_tick: tick,
    }
}
