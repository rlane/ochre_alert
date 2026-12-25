//! Multi-layer LRU-cached Flow-Field Pathfinding (`InfantryLayer` & `TankLayer`).
//!
//! Uses a 2-tile coarse navigation grid (`128x128` for a 256x256 map) with 4-cell
//! (8-world-tile) goal bucketing so large armies share flow fields without LRU
//! thrashing, and shoreline/edge cells always steer cleanly toward the nearest
//! reachable neighbor (never straight into water or cliffs).

use std::collections::HashMap;
use std::sync::Arc;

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

/// A unit's need to know which way to go to reach `goal`.
#[derive(Debug, Clone, Copy)]
pub struct FlowRequest {
    pub layer: NavLayer,
    /// Where the unit is, as `(x, z)`.
    pub from: (f32, f32),
    pub goal: (f32, f32),
}

/// Blocked cells around a padded nav grid. Wide enough for the radius-2 search in
/// [`FlowField::direction`], so that no neighbor's coordinates need bounds checks.
const PAD: usize = 2;

/// Neighbors of a cell: first straight, then diagonal ones.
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

/// Movement costs of one layer on a padded nav grid.
#[derive(Debug, Default)]
struct NavCosts {
    stride: usize,
    /// Bit `i` is set if a unit can go from the cell to its neighbor in `DIRS[i]`.
    moves: Vec<u8>,
    /// Cost of a straight and of a diagonal step into each cell, if it can be entered.
    step_costs: [Vec<u8>; 2],
}

impl NavCosts {
    fn new(cell_costs: &[u16], nav_w: usize, nav_h: usize) -> Self {
        let stride = nav_w + 2 * PAD;
        let len = stride * (nav_h + 2 * PAD);
        let mut open = vec![0u8; len];
        let mut step_costs = [vec![0u8; len], vec![0u8; len]];
        for (nz, row) in cell_costs.chunks_exact(nav_w).enumerate() {
            let start = (nz + PAD) * stride + PAD;
            for (i, &cost) in (start..).zip(row) {
                if cost != u16::MAX {
                    open[i] = 1;
                    step_costs[0][i] = cost as u8;
                    step_costs[1][i] = (cost as u32 * 14 / 10) as u8;
                }
            }
        }

        let mut moves = vec![0u8; len];
        for nz in 0..nav_h {
            let start = (nz + PAD) * stride + PAD;
            let row = |oz: isize, ox: isize| {
                let start = start.wrapping_add_signed(oz * stride as isize + ox);
                &open[start..start + nav_w]
            };
            let out = &mut moves[start..start + nav_w];
            let [east, west, south, north] = [row(0, 1), row(0, -1), row(1, 0), row(-1, 0)];
            for nx in 0..nav_w {
                out[nx] = east[nx] | west[nx] << 1 | south[nx] << 2 | north[nx] << 3;
            }
            // Diagonals must not cut corners of impassable walls/cliffs
            for (i, (ox, oz)) in DIRS.into_iter().enumerate().skip(4) {
                let (across, along, target) = (row(0, ox), row(oz, 0), row(oz, ox));
                for nx in 0..nav_w {
                    out[nx] |= (across[nx] & along[nx] & target[nx]) << i;
                }
            }
        }
        Self {
            stride,
            moves,
            step_costs,
        }
    }
}

/// Slots of the circular bucket queue. The most that one step can cost is
/// `(12 + 14) * 14 / 10 = 36 < 64`, so 64 slots are exact.
const BUCKETS: usize = 64;

/// Distances to a goal over the coarse nav grid, from which units derive the way to go.
///
/// This is Dijkstra's algorithm with Dial's bucket queue, paused once it has reached every cell
/// that a unit has asked about. It resumes when one asks from farther away.
#[derive(Debug, Clone, Default)]
struct FlowField {
    costs: Arc<NavCosts>,
    /// Lowest cost found so far per padded cell, `u32::MAX` if none. Final if below `level`.
    dist: Vec<u32>,
    /// Cells to expand, by their distance modulo `BUCKETS`.
    buckets: Vec<Vec<u32>>,
    /// Number of entries in `buckets`.
    queued: usize,
    /// All cells closer than this have been expanded.
    level: u32,
    obstacle_version: u32,
    last_used_tick: u32,
}

impl FlowField {
    /// Starts over with a new goal cell, reusing the allocations.
    fn restart(&mut self, costs: Arc<NavCosts>, goal: usize) {
        self.dist.clear();
        self.dist.resize(costs.moves.len(), u32::MAX);
        self.costs = costs;
        self.buckets.resize_with(BUCKETS, Vec::new);
        self.buckets.iter_mut().for_each(Vec::clear);
        self.dist[goal] = 0;
        self.buckets[0].push(goal as u32);
        self.queued = 1;
        self.level = 0;
    }

    /// The lowest distance in the 3x3 cells around `cell` and the entry of `DIRS` that leads to
    /// it, or `None` if `cell` itself has it.
    #[inline]
    fn best_neighbor(&self, cell: usize) -> (u32, Option<(isize, isize)>) {
        let mut best = (self.dist[cell], None);
        for (ox, oz) in DIRS {
            let d = self.dist[cell.wrapping_add_signed(oz * self.costs.stride as isize + ox)];
            if d < best.0 {
                best = (d, Some((ox, oz)));
            }
        }
        best
    }

    /// Whether [`Self::direction`] is known at `cell`. Any distance below `level` is final and
    /// the others end up no lower than that, so the lowest one around is enough.
    #[inline]
    fn is_known(&self, cell: usize) -> bool {
        self.queued == 0 || self.best_neighbor(cell).0 < self.level
    }

    /// Continues the search until the direction at `cell` is known.
    fn search_to(&mut self, cell: usize) {
        while !self.is_known(cell) {
            // Checking after every level would take longer than the few levels it can save.
            for _ in 0..8 {
                self.expand_level();
            }
        }
    }

    fn expand_level(&mut self) {
        let costs = &*self.costs;
        // Lets the compiler drop bounds checks below.
        let dist = &mut self.dist[..costs.moves.len()];
        let offsets = DIRS.map(|(ox, oz)| oz * costs.stride as isize + ox);
        let level = self.level;
        self.level += 1;
        // Every step costs something, so this adds nothing to the bucket being expanded.
        let mut bucket = std::mem::take(&mut self.buckets[level as usize % BUCKETS]);
        self.queued -= bucket.len();
        for &cell in &bucket {
            let cell = cell as usize;
            if dist[cell] != level {
                continue;
            }
            let mut moves = costs.moves[cell];
            while moves != 0 {
                let direction = moves.trailing_zeros() as usize;
                moves &= moves - 1;
                let next = cell.wrapping_add_signed(offsets[direction]);
                let d = level + costs.step_costs[direction / 4][next] as u32;
                if d < dist[next] {
                    dist[next] = d;
                    self.buckets[d as usize % BUCKETS].push(next as u32);
                    self.queued += 1;
                }
            }
        }
        bucket.clear();
        self.buckets[level as usize % BUCKETS] = bucket;
    }

    /// Which way to go from `cell`, as a unit vector rounded to multiples of 1/127.
    /// Zero at the goal, and where there is no way to it.
    ///
    /// IMPORTANT: Even shoreline/edge cells with `dist == u32::MAX` (e.g., 1 land tile + 3 water
    /// tiles) point toward their lowest-`dist` reachable land neighbor so units on a riverbank steer
    /// cleanly along the bank onto the bridge instead of falling back to straight-line steering into
    /// water!
    fn direction(&self, cell: usize) -> (f32, f32) {
        let (mut best_d, mut best) = self.best_neighbor(cell);
        // If still unreachable (e.g. 2 cells deep on a diagonal shore), search radius 2
        if best_d == u32::MAX {
            for oz in -2..=2_isize {
                for ox in -2..=2_isize {
                    let d =
                        self.dist[cell.wrapping_add_signed(oz * self.costs.stride as isize + ox)];
                    if d < best_d {
                        best_d = d;
                        best = Some((ox, oz));
                    }
                }
            }
        }
        let Some((ox, oz)) = best else {
            return (0.0, 0.0);
        };
        let (x, z) = (ox as f32, oz as f32);
        let len = (x * x + z * z).sqrt();
        let quantize = |v: f32| ((v / len) * 127.0).round() * (1.0 / 127.0);
        (quantize(x), quantize(z))
    }
}

/// LRU cache of multi-layer flow fields, automatically invalidated on obstacle changes.
#[derive(Debug, Clone)]
pub struct FlowFieldCache {
    nav_w: usize,
    nav_h: usize,
    obstacle_version: u32,
    /// Cached per-layer coarse nav cell cost grids (`[Infantry, Tank]`), rebuilt once per `obstacle_version`.
    cost_grids: [Vec<u16>; 2],
    /// The same, prepared for the search.
    nav_costs: [Arc<NavCosts>; 2],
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
            nav_costs: Default::default(),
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
            self.nav_costs[li] =
                Arc::new(NavCosts::new(&self.cost_grids[li], self.nav_w, self.nav_h));
            self.cost_grids_ready[li] = true;
        }
    }

    /// Index of the nav cell at world `(x, z)` in a padded grid.
    #[inline]
    fn to_padded_cell(&self, x: f32, z: f32) -> usize {
        let (nx, nz) = self.to_nav_cell(x, z);
        (nz as usize + PAD) * (self.nav_w + 2 * PAD) + nx as usize + PAD
    }

    /// Ensures that [`Self::sample_direction`] can answer a batch of requests.
    /// Deduplicates by 8-tile goal bucket and searches any new fields in parallel via `rayon`.
    pub fn ensure_fields(&mut self, terrain: &TerrainGrid, requests: &[FlowRequest], tick: u32) {
        self.sync_obstacles(terrain);
        if requests.is_empty() {
            return;
        }

        let mut sightings: Vec<(FlowKey, u32)> = Vec::with_capacity(requests.len());
        for request in requests {
            let (bucket_x, bucket_z) = self.to_goal_bucket(request.goal.0, request.goal.1);
            let key = FlowKey::new(request.layer, bucket_x, bucket_z);
            let cell = self.to_padded_cell(request.from.0, request.from.1);
            sightings.push((key, cell as u32));
        }
        self.refresh_entries(terrain, &sightings, tick);

        // Search on where a unit is outside the known part of its field.
        sightings.retain(|(key, cell)| {
            let field = self.entries.get(key);
            field.is_some_and(|f| !f.is_known(*cell as usize))
        });
        if sightings.is_empty() {
            return;
        }
        sightings.sort_unstable();
        let search = |(key, field): (&FlowKey, &mut FlowField)| {
            let start = sightings.partition_point(|(k, _)| k < key);
            for (_, cell) in sightings[start..].iter().take_while(|(k, _)| k == key) {
                field.search_to(*cell as usize);
            }
        };
        #[cfg(feature = "parallel")]
        if sightings[0].0 != sightings[sightings.len() - 1].0 {
            self.entries.par_iter_mut().for_each(search);
            return;
        }
        self.entries.iter_mut().for_each(search);
    }

    /// Starts the fields that are missing, and starts over some of those from before the last
    /// obstacle change.
    fn refresh_entries(&mut self, terrain: &TerrainGrid, sightings: &[(FlowKey, u32)], tick: u32) {
        let obs_ver = self.obstacle_version;
        let mut missing: Vec<FlowKey> = Vec::new();
        let mut stale: Vec<FlowKey> = Vec::new();
        for &(key, _) in sightings {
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

        for key in missing {
            let goal = self.goal_cell(key);
            // A stale entry's allocations are reused.
            let mut field = self.entries.remove(&key).unwrap_or_default();
            field.restart(self.nav_costs[key.layer as usize].clone(), goal);
            field.obstacle_version = obs_ver;
            field.last_used_tick = tick;
            if self.entries.len() >= MAX_CACHED_FIELDS {
                if let Some((&evict_key, _)) =
                    self.entries.iter().min_by_key(|(_, f)| f.last_used_tick)
                {
                    self.entries.remove(&evict_key);
                }
            }
            self.entries.insert(key, field);
        }
    }

    /// Padded index of the cell that the field for `key` leads to.
    fn goal_cell(&self, key: FlowKey) -> usize {
        let cell_costs = &self.cost_grids[key.nav_layer() as usize];
        let (nav_w, nav_h) = (self.nav_w, self.nav_h);
        let half = (1usize << GOAL_BUCKET_SHIFT) / 2;
        let mut gx = (((key.bucket_x as usize) << GOAL_BUCKET_SHIFT) + half).min(nav_w - 1);
        let mut gz = (((key.bucket_z as usize) << GOAL_BUCKET_SHIFT) + half).min(nav_h - 1);

        // If goal cell is blocked (e.g., building center or river), snap to nearest passable nav cell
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

        (gz + PAD) * (nav_w + 2 * PAD) + gx + PAD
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
            let cell = self.to_padded_cell(from_x, from_z);
            let (vx, vz) = if ff.is_known(cell) {
                ff.direction(cell)
            } else {
                // Not announced to `ensure_fields`: correct, but slow.
                let mut ff = ff.clone();
                ff.search_to(cell);
                ff.direction(cell)
            };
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
                    // - Tank (r=0.98 around tx+0.5): 3×3 neighborhood must be passable
                    // - Infantry (r=0.43 around tx+0.5): center + 4 cardinal neighbors must be passable
                    //   (conservative by a hair; keeps routes off terrain edges)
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
                        TerrainCell::Open | TerrainCell::Crops | TerrainCell::FlattenedCrops => 10,
                        TerrainCell::Forest => 12,
                        TerrainCell::Cliff | TerrainCell::Water => 255,
                    };
                    if c < best_cost {
                        best_cost = c;
                    }
                }
            }

            let cost = if footprint_sub == 0 {
                // Infantry (diameter 0.74) can still pass a full 2×2 open corridor; Tanks (hull + clearance ~1.96) are kept out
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_paused_search_gives_the_same_directions_as_a_complete_one() {
        let (nav_w, nav_h) = (40, 30);
        let mut seed = 7u32;
        let cell_costs: Vec<u16> = (0..nav_w * nav_h)
            .map(|_| {
                seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                [6, 8, 10, 12, 26, u16::MAX, u16::MAX][(seed >> 16) as usize % 7]
            })
            .collect();
        let costs = Arc::new(NavCosts::new(&cell_costs, nav_w, nav_h));
        let padded = |x: usize, z: usize| (z + PAD) * costs.stride + x + PAD;
        let goal = padded(20, 15);

        let mut complete = FlowField::default();
        complete.restart(costs.clone(), goal);
        while complete.queued > 0 {
            complete.expand_level();
        }

        let mut paused_early = 0;
        for z in 0..nav_h {
            for x in 0..nav_w {
                let cell = padded(x, z);
                let mut field = FlowField::default();
                field.restart(costs.clone(), goal);
                field.search_to(cell);
                paused_early += (field.queued > 0) as usize;
                assert_eq!(field.direction(cell), complete.direction(cell), "{x},{z}");
            }
        }
        assert!(paused_early > 0);
    }
}
