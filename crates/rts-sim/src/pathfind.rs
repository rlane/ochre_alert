//! Which way to go: flow fields, shared by all units of a team that head for the same place.
//!
//! The nav grid has one cell per tile. A cell is open if a unit fits when it stands in the
//! middle. A field holds the travel time from every cell to its goal, as the solution of the
//! eikonal equation (a fast marching method), so units can walk in any direction, not just eight.
//!
//! Besides terrain and buildings, fields know about a team's own dug_in: see [`DugIn`].

use std::collections::HashMap;
use std::sync::{Arc, OnceLock};

#[cfg(feature = "parallel")]
use rayon::prelude::*;
use serde::{Deserialize, Serialize};

use crate::terrain::TerrainGrid;
pub use crate::types::NavLayer;
use crate::types::{TerrainCell, MAX_TEAMS};

/// Goals in the same square of this many tiles share a field, unless something separates them.
const GOAL_BUCKET: usize = 8;
const MAX_CACHED_FIELDS: usize = 384;
/// Fields that nobody has asked for this long are dropped.
const FIELD_LIFETIME_TICKS: u32 = 200;
/// How often to call [`FlowFieldCache::set_dug_in`].
pub const DUG_IN_INTERVAL_TICKS: u32 = 20;
/// Closer than this, units head for their exact goal instead of following the shared field.
const NEAR_GOAL: f32 = 12.0;

/// Cost of crossing a tile of open ground.
const OPEN_COST: u16 = 40;
/// Cost added where someone is dug in: worth a detour of about 50 tiles per tile.
const DUG_IN_COST: u16 = 2000;
/// Blocked cells around the grid, so that neighbors' coordinates need no bounds checks.
const PAD: usize = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
struct FlowKey {
    layer: u8,
    team: u8,
    /// The cell that the field leads to.
    seed: u32,
}

/// A unit's need to know which way to go to reach `goal`.
#[derive(Debug, Clone, Copy)]
pub struct FlowRequest {
    pub layer: NavLayer,
    pub team: u8,
    /// Where the unit is, as `(x, z)`.
    pub from: (f32, f32),
    pub goal: (f32, f32),
}

/// Where one team's units are dug in. Part of a checkpoint, since it is only updated now and then.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct DugIn {
    map_width: u32,
    /// Tiles by layer, sorted.
    tiles: [Vec<u32>; 2],
}

impl DugIn {
    pub fn new(map_width: u32) -> Self {
        Self {
            map_width,
            tiles: Default::default(),
        }
    }

    /// Adds the tiles whose middle is within `radius` of `(x, z)`.
    pub fn add(&mut self, layer: NavLayer, (x, z): (f32, f32), radius: f32) {
        let first = |v: f32| (v - radius - 0.5).ceil().max(0.0) as u32;
        let last = |v: f32| (v + radius - 0.5).floor().max(0.0) as u32;
        for iz in first(z)..=last(z) {
            for ix in first(x)..=last(x).min(self.map_width - 1) {
                let (dx, dz) = (ix as f32 + 0.5 - x, iz as f32 + 0.5 - z);
                if dx * dx + dz * dz <= radius * radius {
                    self.tiles[layer as usize].push(iz * self.map_width + ix);
                }
            }
        }
    }

    /// Call it after the last unit was added.
    pub fn finish(&mut self) {
        for tiles in &mut self.tiles {
            tiles.sort_unstable();
            tiles.dedup();
        }
    }
}

/// Costs of entering the cells of a padded nav grid, 0 if a cell is blocked.
#[derive(Debug, Default)]
struct NavCosts {
    stride: usize,
    max_x: usize,
    max_z: usize,
    cost: Vec<u16>,
    /// Whether somebody is dug in here. Empty if nobody is anywhere.
    solid: Vec<bool>,
    /// The solid cells, sorted.
    solid_cells: Vec<u32>,
    /// Lazily computed 4-neighbor connected component id per padded cell (`0` = blocked).
    components: OnceLock<Vec<u32>>,
}

impl NavCosts {
    fn is_open(&self, cell: usize) -> bool {
        self.cost[cell] != 0
    }

    fn is_free(&self, cell: usize) -> bool {
        self.cost[cell] != 0 && !(!self.solid.is_empty() && self.solid[cell])
    }

    #[inline]
    fn cell(&self, x: f32, z: f32) -> usize {
        let ix = (x.max(0.0) as usize).min(self.max_x);
        let iz = (z.max(0.0) as usize).min(self.max_z);
        (iz + PAD) * self.stride + ix + PAD
    }

    /// The middle of `cell`.
    fn center(&self, cell: usize) -> (f32, f32) {
        (
            (cell % self.stride) as f32 - PAD as f32 + 0.5,
            (cell / self.stride) as f32 - PAD as f32 + 0.5,
        )
    }

    fn is_line_free(&self, from: (f32, f32), to: (f32, f32)) -> bool {
        let (dx, dz) = (to.0 - from.0, to.1 - from.1);
        let steps = ((dx * dx + dz * dz).sqrt() * 2.0).ceil().max(1.0);
        (1..=steps as u32).all(|k| {
            let t = k as f32 / steps;
            self.is_free(self.cell(from.0 + dx * t, from.1 + dz * t))
        })
    }

    fn neighbors(&self, cell: usize) -> [usize; 4] {
        [cell + 1, cell - 1, cell + self.stride, cell - self.stride]
    }

    /// The open cell nearest to `cell`, if there is one within 12 tiles.
    fn nearest_open(&self, cell: usize) -> usize {
        if self.is_open(cell) {
            return cell;
        }
        let (cx, cz) = ((cell % self.stride) as i32, (cell / self.stride) as i32);
        let (w, h) = (self.stride as i32, (self.cost.len() / self.stride) as i32);
        for r in 1..=12_i32 {
            let ring = (-r..=r).flat_map(|dz| (-r..=r).map(move |dx| (dx, dz)));
            let nearest = ring
                .filter(|(dx, dz)| dx.abs().max(dz.abs()) == r)
                .map(|(dx, dz)| (dx * dx + dz * dz, cx + dx, cz + dz))
                .filter(|&(_, x, z)| x >= 0 && z >= 0 && x < w && z < h)
                .map(|(d, x, z)| (d, (z * w + x) as usize))
                .filter(|&(_, c)| self.is_open(c))
                .min();
            if let Some((_, c)) = nearest {
                return c;
            }
        }
        cell
    }

    /// The nearest open cell within Chebyshev radius `max_r`, if any.
    fn nearest_open_within(&self, cell: usize, max_r: i32) -> Option<usize> {
        if self.is_open(cell) {
            return Some(cell);
        }
        let (cx, cz) = ((cell % self.stride) as i32, (cell / self.stride) as i32);
        let (w, h) = (self.stride as i32, (self.cost.len() / self.stride) as i32);
        for r in 1..=max_r {
            let mut best: Option<(i32, usize)> = None;
            for dz in -r..=r {
                for dx in -r..=r {
                    if dx.abs().max(dz.abs()) != r {
                        continue;
                    }
                    let (x, z) = (cx + dx, cz + dz);
                    if x < 0 || z < 0 || x >= w || z >= h {
                        continue;
                    }
                    let c = (z * w + x) as usize;
                    if self.is_open(c) {
                        let d_sq = dx * dx + dz * dz;
                        if best.is_none_or(|b| d_sq < b.0) {
                            best = Some((d_sq, c));
                        }
                    }
                }
            }
            if let Some((_, c)) = best {
                return Some(c);
            }
        }
        None
    }

    fn components(&self) -> &[u32] {
        self.components.get_or_init(|| {
            let len = self.cost.len();
            let mut labels = vec![0u32; len];
            let mut next_label = 1u32;
            let mut stack = Vec::new();
            for start in self.stride..len.saturating_sub(self.stride) {
                if self.cost[start] == 0 || labels[start] != 0 {
                    continue;
                }
                let label = next_label;
                next_label += 1;
                labels[start] = label;
                stack.push(start);
                while let Some(c) = stack.pop() {
                    for next in self.neighbors(c) {
                        if self.cost[next] != 0 && labels[next] == 0 {
                            labels[next] = label;
                            stack.push(next);
                        }
                    }
                }
            }
            labels
        })
    }

    fn component_near(&self, pos: (f32, f32), max_r: i32) -> u32 {
        let Some(c) = self.nearest_open_within(self.cell(pos.0, pos.1), max_r) else {
            return 0;
        };
        self.components()[c]
    }

    fn perimeter_component_matches(
        &self,
        terrain: &TerrainGrid,
        center: (f32, f32),
        door: (f32, f32),
        want: u32,
    ) -> bool {
        if want == 0 {
            return false;
        }
        let labels = self.components();
        let fy = terrain.sample_height(center.0, center.1);
        if let Some(c_door) = self.nearest_open_within(self.cell(door.0, door.1), 2) {
            let (gx, gz) = self.center(c_door);
            let door_d_sq = (gx - door.0).powi(2) + (gz - door.1).powi(2);
            let center_d_sq = (gx - center.0).powi(2) + (gz - center.1).powi(2);
            if labels[c_door] == want
                && (door_d_sq <= 2.75 * 2.75 || center_d_sq <= 5.6 * 5.6)
                && (terrain.sample_height(gx, gz) - fy).abs() <= 1.2
            {
                return true;
            }
        }
        let c_mid = self.cell(center.0, center.1);
        let (cx, cz) = ((c_mid % self.stride) as i32, (c_mid / self.stride) as i32);
        let (w, h) = (self.stride as i32, (self.cost.len() / self.stride) as i32);
        for dz in -4..=4 {
            let z = cz + dz;
            if z < 0 || z >= h {
                continue;
            }
            for dx in -4..=4 {
                let x = cx + dx;
                if x < 0 || x >= w {
                    continue;
                }
                let c = (z * w + x) as usize;
                if labels[c] != want {
                    continue;
                }
                let (gx, gz) = self.center(c);
                let center_d_sq = (gx - center.0).powi(2) + (gz - center.1).powi(2);
                if center_d_sq <= 5.6 * 5.6 && (terrain.sample_height(gx, gz) - fy).abs() <= 1.2 {
                    return true;
                }
            }
        }
        false
    }

    fn any_perimeter_component(
        &self,
        terrain: &TerrainGrid,
        center: (f32, f32),
        door: (f32, f32),
    ) -> u32 {
        let labels = self.components();
        let fy = terrain.sample_height(center.0, center.1);
        if let Some(c_door) = self.nearest_open_within(self.cell(door.0, door.1), 2) {
            let (gx, gz) = self.center(c_door);
            let label = labels[c_door];
            if label != 0 && (terrain.sample_height(gx, gz) - fy).abs() <= 1.2 {
                return label;
            }
        }
        let c_mid = self.cell(center.0, center.1);
        let (cx, cz) = ((c_mid % self.stride) as i32, (c_mid / self.stride) as i32);
        let (w, h) = (self.stride as i32, (self.cost.len() / self.stride) as i32);
        for dz in -4..=4 {
            let z = cz + dz;
            if z < 0 || z >= h {
                continue;
            }
            for dx in -4..=4 {
                let x = cx + dx;
                if x < 0 || x >= w {
                    continue;
                }
                let c = (z * w + x) as usize;
                let label = labels[c];
                if label == 0 {
                    continue;
                }
                let (gx, gz) = self.center(c);
                let center_d_sq = (gx - center.0).powi(2) + (gz - center.1).powi(2);
                if center_d_sq <= 5.6 * 5.6 && (terrain.sample_height(gx, gz) - fy).abs() <= 1.2 {
                    return label;
                }
            }
        }
        0
    }

    /// Whether units dug in around `goal` leave no way to it from `from`. Only notices small gaps
    /// between them, of up to 64 tiles.
    fn is_enclosed(&self, goal: usize, from: usize) -> bool {
        let mut seen = vec![goal];
        let mut next = 0;
        while next < seen.len() {
            if seen[next] == from || seen.len() > 64 {
                return false;
            }
            for cell in self.neighbors(seen[next]) {
                if self.is_free(cell) && !seen.contains(&cell) {
                    seen.push(cell);
                }
            }
            next += 1;
        }
        true
    }

    /// The cell that stands for all goals in the same bucket that can be reached from `goal`
    /// without leaving the bucket: the one closest to the bucket's middle.
    fn seed_for(&self, goal: usize) -> usize {
        let goal = self.nearest_open(goal);
        let (gx, gz) = (goal % self.stride - PAD, goal / self.stride - PAD);
        let (x0, z0) = (gx - gx % GOAL_BUCKET, gz - gz % GOAL_BUCKET);
        let mut seen = 1u64 << ((gz - z0) * GOAL_BUCKET + gx - x0);
        let mut todo = vec![goal];
        let mut best = (usize::MAX, goal);
        while let Some(cell) = todo.pop() {
            let (x, z) = (cell % self.stride - PAD - x0, cell / self.stride - PAD - z0);
            let off =
                (2 * x + 1).abs_diff(GOAL_BUCKET).pow(2) + (2 * z + 1).abs_diff(GOAL_BUCKET).pow(2);
            best = best.min((off, cell));
            for next in self.neighbors(cell) {
                let nx = (next % self.stride).wrapping_sub(PAD + x0);
                let nz = (next / self.stride).wrapping_sub(PAD + z0);
                if nx < GOAL_BUCKET && nz < GOAL_BUCKET && self.is_open(next) {
                    let bit = 1u64 << (nz * GOAL_BUCKET + nx);
                    if seen & bit == 0 {
                        seen |= bit;
                        todo.push(next);
                    }
                }
            }
        }
        best.1
    }
}

/// Slots of the L1-resident circular near ring in [`BucketQueue`].
const NEAR_BUCKETS: usize = 128;
const NEAR_MASK: usize = NEAR_BUCKETS - 1;
const MAX_SPARE_DISTS: usize = 32;

/// Standard terrain step costs (`OPEN_COST * {0.6, 0.8, 1.0, 1.2, 2.2}` with optional `+20` wall).
const STANDARD_COSTS: [usize; 10] = [24, 32, 40, 44, 48, 52, 60, 68, 88, 108];

#[inline(always)]
fn floor_nonneg(v: f32) -> f32 {
    if v < 8_388_608.0 {
        (v as u32) as f32
    } else {
        v
    }
}

struct SqrtTable {
    offsets: [u16; 109],
    values: Vec<f32>,
}

impl SqrtTable {
    fn get() -> &'static Self {
        static TABLE: OnceLock<SqrtTable> = OnceLock::new();
        TABLE.get_or_init(|| {
            let mut offsets = [u16::MAX; 109];
            let mut values = Vec::new();
            for &c in &STANDARD_COSTS {
                offsets[c] = values.len() as u16;
                let cf = c as f32;
                let two_c_sq = 2.0 * cf * cf;
                for gap in 0..c {
                    let gf = gap as f32;
                    values.push((two_c_sq - gf * gf).sqrt());
                }
            }
            Self { offsets, values }
        })
    }

    #[cold]
    #[inline(never)]
    fn sqrt_fallback(c: u32, gap: u32) -> f32 {
        let (cf, gf) = (c as f32, gap as f32);
        (2.0 * cf * cf - gf * gf).sqrt()
    }

    /// # Safety
    /// Caller must ensure `gap < c`.
    #[inline(always)]
    unsafe fn sqrt_unchecked(&self, c: u32, gap: u32) -> f32 {
        let cu = c as usize;
        if cu < self.offsets.len() {
            let off = *self.offsets.get_unchecked(cu);
            if off != u16::MAX {
                return *self.values.get_unchecked(off as usize + gap as usize);
            }
        }
        Self::sqrt_fallback(c, gap)
    }

    #[cfg(test)]
    #[inline(always)]
    fn sqrt(&self, c: usize, gap: usize) -> f32 {
        assert!(gap < c);
        unsafe { self.sqrt_unchecked(c as u32, gap as u32) }
    }
}

/// Reusable two-tier bucket queue: a compact 128-slot L1-resident circular ring for distances
/// within `[level, level + 128)`, plus a cold overflow vector for rare high-cost jumps (e.g. dug-in
/// tiles). Preserves exact FIFO order within equal distances.
#[derive(Debug)]
struct BucketQueue {
    /// Circular ring for distances in `[level, level + NEAR_BUCKETS)`.
    near: Vec<Vec<u32>>,
    /// Bit `idx` is set iff `near[idx]` is non-empty.
    near_mask: u128,
    /// Total entries currently stored in `near`.
    near_queued: usize,
    /// Overflow entries with distance `>= level + NEAR_BUCKETS`.
    far: Vec<(u32, u32)>,
    /// Minimum distance present in `far`, or `u32::MAX` when `far` is empty.
    far_min: u32,
    /// Reusable buffer swapped with the bucket currently being popped.
    pop_buf: Vec<u32>,
}

impl Default for BucketQueue {
    fn default() -> Self {
        Self {
            near: Vec::new(),
            near_mask: 0,
            near_queued: 0,
            far: Vec::new(),
            far_min: u32::MAX,
            pop_buf: Vec::new(),
        }
    }
}

impl Clone for BucketQueue {
    fn clone(&self) -> Self {
        Self::default()
    }
}

impl BucketQueue {
    fn ensure_init(&mut self) {
        if self.near.is_empty() {
            self.near.resize_with(NEAR_BUCKETS, Vec::new);
        }
    }

    #[inline(always)]
    fn is_empty(&self) -> bool {
        self.near_queued == 0 && self.far.is_empty()
    }

    #[inline(always)]
    fn push_near(&mut self, d: u32, cell: u32) {
        let idx = d as usize & NEAR_MASK;
        self.near_mask |= 1u128 << idx;
        // SAFETY: `ensure_init` guarantees `self.near.len() == NEAR_BUCKETS`.
        unsafe { self.near.get_unchecked_mut(idx) }.push(cell);
        self.near_queued += 1;
    }

    #[cold]
    #[inline(never)]
    fn push_far(&mut self, d: u32, cell: u32) {
        self.far.push((d, cell));
        if d < self.far_min {
            self.far_min = d;
        }
    }

    #[cold]
    #[inline(never)]
    fn promote_far(&mut self, next_min_d: u32) {
        let next_limit = next_min_d.saturating_add(NEAR_BUCKETS as u32);
        let mut far = std::mem::take(&mut self.far);
        let mut w = 0usize;
        let mut new_far_min = u32::MAX;
        for i in 0..far.len() {
            let (d, cell) = far[i];
            if d < next_limit {
                self.push_near(d, cell);
            } else {
                far[w] = (d, cell);
                w += 1;
                if d < new_far_min {
                    new_far_min = d;
                }
            }
        }
        far.truncate(w);
        self.far = far;
        self.far_min = new_far_min;
    }

    #[cold]
    #[inline(never)]
    fn pop_next_from_far(&mut self) -> Option<(u32, Vec<u32>)> {
        if self.far.is_empty() {
            return None;
        }
        let level = self.far_min;
        let next_limit = level.saturating_add(1).saturating_add(NEAR_BUCKETS as u32);
        let mut bucket = std::mem::take(&mut self.pop_buf);
        bucket.clear();
        let mut far = std::mem::take(&mut self.far);
        let mut w = 0usize;
        let mut new_far_min = u32::MAX;
        for i in 0..far.len() {
            let (d, cell) = far[i];
            if d == level {
                bucket.push(cell);
            } else if d < next_limit {
                self.push_near(d, cell);
            } else {
                far[w] = (d, cell);
                w += 1;
                if d < new_far_min {
                    new_far_min = d;
                }
            }
        }
        far.truncate(w);
        self.far = far;
        self.far_min = new_far_min;
        Some((level, bucket))
    }

    #[inline]
    fn pop_next_level(&mut self, from_level: u32) -> Option<(u32, Vec<u32>)> {
        if self.near_mask != 0 {
            let shift = from_level & (NEAR_BUCKETS as u32 - 1);
            let delta = self.near_mask.rotate_right(shift).trailing_zeros();
            let level = from_level + delta;
            let idx = level as usize & NEAR_MASK;
            self.near_mask &= !(1u128 << idx);
            // SAFETY: `ensure_init` guarantees `self.near.len() == NEAR_BUCKETS`.
            let bucket = std::mem::replace(
                unsafe { self.near.get_unchecked_mut(idx) },
                std::mem::take(&mut self.pop_buf),
            );
            self.near_queued -= bucket.len();
            let next_min_d = level + 1;
            if self.far_min < next_min_d.saturating_add(NEAR_BUCKETS as u32) {
                self.promote_far(next_min_d);
            }
            Some((level, bucket))
        } else {
            self.pop_next_from_far()
        }
    }

    #[inline]
    fn recycle_pop_buf(&mut self, mut buf: Vec<u32>) {
        buf.clear();
        self.pop_buf = buf;
    }
}

/// Travel times to a goal, from which units derive the way to go.
///
/// While paused, only the remaining `(dist, cell)` frontier entries are stored; active expansion
/// borrows a shared [`BucketQueue`] so cached fields do not each own thousands of bucket `Vec`s.
#[derive(Debug, Clone, Default)]
struct FlowField {
    costs: Arc<NavCosts>,
    /// Lowest time found so far per padded cell, `u32::MAX` if none. Final if below `level`.
    dist: Vec<u32>,
    /// Remaining `(dist, cell)` entries when the search is paused, empty when finished.
    frontier: Vec<(u32, u32)>,
    /// All cells closer than this have been expanded.
    level: u32,
    /// Of who was dug in that `costs` are based on, see `TeamCosts`.
    version: u32,
    obstacle_version: u32,
    last_used_tick: u32,
}

impl FlowField {
    /// Starts over with a new goal cell, reusing the allocations.
    fn restart(&mut self, costs: Arc<NavCosts>, goal: usize) {
        self.dist.clear();
        self.dist.resize(costs.cost.len(), u32::MAX);
        self.costs = costs;
        self.frontier.clear();
        self.dist[goal] = 0;
        self.frontier.push((0, goal as u32));
        self.level = 0;
    }

    /// Loads paused frontier entries into `queue`, pruning any stale entries.
    fn load_frontier(&mut self, queue: &mut BucketQueue) {
        queue.ensure_init();
        debug_assert!(queue.is_empty());
        let near_limit = self.level.saturating_add(NEAR_BUCKETS as u32);
        for (d, cell) in self.frontier.drain(..) {
            if self.dist[cell as usize] == d {
                if d < near_limit {
                    queue.push_near(d, cell);
                } else {
                    queue.push_far(d, cell);
                }
            }
        }
    }

    /// Drains `queue` back into `self.frontier` in ascending distance order, pruning stale entries.
    fn save_frontier(&mut self, queue: &mut BucketQueue) {
        self.frontier.clear();
        let mut cursor = self.level;
        while queue.near_mask != 0 {
            let shift = cursor & (NEAR_BUCKETS as u32 - 1);
            let delta = queue.near_mask.rotate_right(shift).trailing_zeros();
            let d = cursor + delta;
            let idx = d as usize & NEAR_MASK;
            queue.near_mask &= !(1u128 << idx);
            // SAFETY: `ensure_init` guarantees `queue.near.len() == NEAR_BUCKETS`.
            let bucket = std::mem::replace(
                unsafe { queue.near.get_unchecked_mut(idx) },
                std::mem::take(&mut queue.pop_buf),
            );
            queue.near_queued -= bucket.len();
            for &cell in &bucket {
                if self.dist[cell as usize] == d {
                    self.frontier.push((d, cell));
                }
            }
            queue.recycle_pop_buf(bucket);
            cursor = d + 1;
        }
        if !queue.far.is_empty() {
            let far_start = self.frontier.len();
            for (d, cell) in queue.far.drain(..) {
                if self.dist[cell as usize] == d {
                    self.frontier.push((d, cell));
                }
            }
            queue.far_min = u32::MAX;
            // Stable sort preserves exact FIFO order within equal distances.
            self.frontier[far_start..].sort_by_key(|&(d, _)| d);
        }
        debug_assert!(queue.is_empty());
    }

    /// Goes on with other costs, which may only differ in who is dug in. Returns false if the
    /// search has already depended on a difference, so that it has to start over.
    fn adopt_costs(&mut self, costs: &Arc<NavCosts>) -> bool {
        let (old, new) = (&self.costs.solid_cells, &costs.solid_cells);
        // The search has only looked at the costs of cells that it found a way to.
        let (mut i, mut j) = (0, 0);
        while i < old.len() && j < new.len() {
            match old[i].cmp(&new[j]) {
                std::cmp::Ordering::Equal => {
                    i += 1;
                    j += 1;
                }
                std::cmp::Ordering::Less => {
                    if self.dist[old[i] as usize] != u32::MAX {
                        return false;
                    }
                    i += 1;
                }
                std::cmp::Ordering::Greater => {
                    if self.dist[new[j] as usize] != u32::MAX {
                        return false;
                    }
                    j += 1;
                }
            }
        }
        let is_unaffected = old[i..].iter().all(|&c| self.dist[c as usize] == u32::MAX)
            && new[j..].iter().all(|&c| self.dist[c as usize] == u32::MAX);
        if is_unaffected {
            self.costs = costs.clone();
        }
        is_unaffected
    }

    fn is_final(&self, cell: usize) -> bool {
        self.frontier.is_empty() || self.dist[cell] < self.level
    }

    #[cfg(test)]
    fn expand_next(&mut self, queue: &mut BucketQueue) -> bool {
        let Some((level, bucket)) = queue.pop_next_level(self.level) else {
            return false;
        };
        let dist_len = self.dist.len();
        assert_eq!(dist_len, self.costs.cost.len());
        let stride = self.costs.stride;
        let margin = stride + 1;
        let limit = dist_len.saturating_sub(2 * margin);
        let table = SqrtTable::get();
        let dist_ptr = self.dist.as_mut_ptr();
        let cost_ptr = self.costs.cost.as_ptr();
        self.level = level.saturating_add(1);
        if level < 1_000_000_000 {
            expand_bucket_fast(
                level, &bucket, dist_ptr, cost_ptr, stride, margin, limit, table, queue,
            );
        } else {
            expand_bucket_slow(
                level, &bucket, dist_ptr, cost_ptr, stride, margin, limit, table, queue,
            );
        }
        queue.recycle_pop_buf(bucket);
        true
    }

    #[inline(never)]
    fn expand_until(&mut self, needed: &[usize], queue: &mut BucketQueue) {
        let dist_len = self.dist.len();
        assert_eq!(dist_len, self.costs.cost.len());
        for &c in needed {
            assert!(c < dist_len);
        }
        if needed.iter().all(|&c| self.dist[c] < self.level) {
            return;
        }
        let table = SqrtTable::get();
        let stride = self.costs.stride;
        let margin = stride + 1;
        let limit = dist_len.saturating_sub(2 * margin);
        let dist_ptr = self.dist.as_mut_ptr();
        let cost_ptr = self.costs.cost.as_ptr();
        while !queue.is_empty()
            && needed
                .iter()
                .any(|&c| unsafe { *dist_ptr.add(c) } >= self.level)
        {
            let Some((level, bucket)) = queue.pop_next_level(self.level) else {
                break;
            };
            self.level = level.saturating_add(1);
            if level < 1_000_000_000 {
                expand_bucket_fast(
                    level, &bucket, dist_ptr, cost_ptr, stride, margin, limit, table, queue,
                );
            } else {
                expand_bucket_slow(
                    level, &bucket, dist_ptr, cost_ptr, stride, margin, limit, table, queue,
                );
            }
            queue.recycle_pop_buf(bucket);
        }
    }

    /// The four cells whose middles surround `(x, z)`, and how much each one counts.
    fn surrounding(&self, (x, z): (f32, f32)) -> [(usize, f32); 4] {
        let (x, z) = ((x - 0.5).max(0.0), (z - 0.5).max(0.0));
        let (fx, fz) = (x - floor_nonneg(x), z - floor_nonneg(z));
        let cell = self.costs.cell(x, z);
        let stride = self.costs.stride;
        [
            (cell, (1.0 - fx) * (1.0 - fz)),
            (cell + 1, fx * (1.0 - fz)),
            (cell + stride, (1.0 - fx) * fz),
            (cell + stride + 1, fx * fz),
        ]
    }

    /// The closest cell up to two away for which `is_good` holds, or else the one at `from`.
    fn closest_nearby(&self, from: (f32, f32), is_good: impl Fn(usize) -> bool) -> usize {
        let cell = self.costs.cell(from.0, from.1);
        let corner = cell - 2 * self.costs.stride - 2;
        let mut best = (f32::MAX, cell);
        for near in (0..5).flat_map(|z| (0..5).map(move |x| corner + z * self.costs.stride + x)) {
            let (x, z) = self.costs.center(near);
            let d_sq = (x - from.0) * (x - from.0) + (z - from.1) * (z - from.1);
            if d_sq < best.0 && is_good(near) {
                best = (d_sq, near);
            }
        }
        best.1
    }

    /// Cells to go by at `from`: those around it that are free. If there are none, the unit
    /// stands in a dug_in or was squeezed against something. Then it is the closest free cell.
    fn guides(&self, from: (f32, f32)) -> ([(usize, f32); 4], bool) {
        let mut cells = self.surrounding(from);
        let is_free = |(cell, _): &(usize, f32)| self.costs.is_free(*cell);
        if cells.iter().any(is_free) {
            cells
                .iter_mut()
                .filter(|c| !is_free(c))
                .for_each(|c| c.1 = 0.0);
            return (cells, true);
        }
        let refuge = self.closest_nearby(from, |c| self.costs.is_free(c));
        let own = self.closest_nearby(from, |c| self.costs.is_open(c));
        ([(refuge, 0.0), (own, 0.0), (own, 0.0), (own, 0.0)], false)
    }

    /// Whether [`Self::direction`] is known at `from` (while the field is paused).
    fn is_known(&self, from: (f32, f32)) -> bool {
        self.frontier.is_empty() || {
            let (cells, are_free) = self.guides(from);
            let mut needed = cells
                .iter()
                .filter(|(_, weight)| !are_free || *weight > 0.0);
            needed.all(|&(cell, _)| !self.costs.is_open(cell) || self.is_final(cell))
        }
    }

    /// Continues the search until the direction at `from` is known.
    fn search_to(&mut self, from: (f32, f32), queue: &mut BucketQueue) {
        if queue.is_empty() {
            return;
        }
        let (cells, are_free) = self.guides(from);
        let mut needed = [0usize; 4];
        let mut needed_len = 0usize;
        for (cell, weight) in cells {
            if (!are_free || weight > 0.0) && self.costs.is_open(cell) {
                needed[needed_len] = cell;
                needed_len += 1;
            }
        }
        if needed_len == 0 {
            return;
        }
        self.expand_until(&needed[..needed_len], queue);
    }

    /// Downhill from the middle of `cell`.
    fn slope(&self, cell: usize) -> (f32, f32) {
        let here = self.dist[cell];
        let along = |step: usize| {
            let (up, down) = (self.dist[cell + step], self.dist[cell - step]);
            let drop = here.saturating_sub(up.min(down)) as f32;
            if up <= down {
                drop
            } else {
                -drop
            }
        };
        normalize(along(1), along(self.costs.stride))
    }

    /// Which way to go from `from`, as a unit vector. Zero at the goal, and where there is no way
    /// to it.
    fn direction(&self, from: (f32, f32)) -> (f32, f32) {
        let (cells, are_free) = self.guides(from);
        if !are_free {
            let [(refuge, _), (own, _), ..] = cells;
            return if self.dist[own] == u32::MAX && self.dist[refuge] == u32::MAX {
                (0.0, 0.0)
            } else if self.dist[refuge] <= self.dist[own] {
                let to = self.costs.center(refuge);
                normalize(to.0 - from.0, to.1 - from.1)
            } else {
                // Going on through the others is better than any way around it.
                self.slope(own)
            };
        }
        let (mut x, mut z) = (0.0, 0.0);
        let mut nearest = (0.0, (0.0, 0.0));
        for (cell, weight) in cells {
            if weight == 0.0 || self.dist[cell] == u32::MAX {
                continue;
            }
            let (sx, sz) = self.slope(cell);
            x += sx * weight;
            z += sz * weight;
            if weight > nearest.0 {
                nearest = (weight, (sx, sz));
            }
        }
        // Where ways to both sides of an obstacle are equally long, the average is no use.
        if x * x + z * z > 0.25 * nearest.0 {
            normalize(x, z)
        } else {
            nearest.1
        }
    }
}

#[allow(clippy::too_many_arguments)]
#[inline(always)]
fn expand_bucket_fast(
    level: u32,
    bucket: &[u32],
    dist_ptr: *mut u32,
    cost_ptr: *const u16,
    stride: usize,
    margin: usize,
    limit: usize,
    table: &SqrtTable,
    queue: &mut BucketQueue,
) {
    let min_d = level + 1;
    let near_limit = min_d + NEAR_BUCKETS as u32;
    for &cell in bucket {
        let cell = cell as usize;
        assert!(cell.wrapping_sub(margin) < limit);
        unsafe {
            if *dist_ptr.add(cell) != level {
                continue;
            }
            for (next, side) in [
                (cell + 1, stride),
                (cell - 1, stride),
                (cell + stride, 1),
                (cell - stride, 1),
            ] {
                let cur = *dist_ptr.add(next);
                if cur <= min_d {
                    continue;
                }
                let c = u32::from(*cost_ptr.add(next));
                if c == 0 {
                    continue;
                }
                // The wave front reaches `next` from `cell` and from the lower one of the two.
                let b = (*dist_ptr.add(next + side)).min(*dist_ptr.add(next - side));
                let gap = b.abs_diff(level);
                let d = if gap >= c {
                    level + c
                } else {
                    let s = table.sqrt_unchecked(c, gap);
                    let val = ((level + b) as f32 + s) * 0.5;
                    // `level < 1e9` and `b < level + c` (`c <= u16::MAX`), so `0 <= val < 2^31`.
                    val.to_int_unchecked::<u32>().max(min_d)
                };
                if d < cur {
                    *dist_ptr.add(next) = d;
                    if d < near_limit {
                        queue.push_near(d, next as u32);
                    } else {
                        queue.push_far(d, next as u32);
                    }
                }
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
#[cold]
#[inline(never)]
fn expand_bucket_slow(
    level: u32,
    bucket: &[u32],
    dist_ptr: *mut u32,
    cost_ptr: *const u16,
    stride: usize,
    margin: usize,
    limit: usize,
    table: &SqrtTable,
    queue: &mut BucketQueue,
) {
    let min_d = level.saturating_add(1);
    let near_limit = min_d.saturating_add(NEAR_BUCKETS as u32);
    for &cell in bucket {
        let cell = cell as usize;
        assert!(cell.wrapping_sub(margin) < limit);
        unsafe {
            if *dist_ptr.add(cell) != level {
                continue;
            }
            for (next, side) in [
                (cell + 1, stride),
                (cell - 1, stride),
                (cell + stride, 1),
                (cell - stride, 1),
            ] {
                let cur = *dist_ptr.add(next);
                if cur <= min_d {
                    continue;
                }
                let c = u32::from(*cost_ptr.add(next));
                if c == 0 {
                    continue;
                }
                // The wave front reaches `next` from `cell` and from the lower one of the two.
                let b = (*dist_ptr.add(next + side)).min(*dist_ptr.add(next - side));
                let gap = b.abs_diff(level);
                let d = if gap >= c {
                    level + c
                } else {
                    let s = table.sqrt_unchecked(c, gap);
                    let val = ((level + b) as f32 + s) * 0.5;
                    (val as u32).max(min_d)
                };
                if d < cur {
                    *dist_ptr.add(next) = d;
                    if d < near_limit {
                        queue.push_near(d, next as u32);
                    } else {
                        queue.push_far(d, next as u32);
                    }
                }
            }
        }
    }
}

fn normalize(x: f32, z: f32) -> (f32, f32) {
    let len = (x * x + z * z).sqrt();
    if len > 1e-4 {
        (x / len, z / len)
    } else {
        (0.0, 0.0)
    }
}

/// What one team's fields are based on.
#[derive(Debug, Clone, Default)]
struct TeamCosts {
    dug_in: DugIn,
    /// By layer, once needed.
    costs: [Option<Arc<NavCosts>>; 2],
    /// Goes up when `dug_in` changes.
    version: u32,
}

/// Pool of recycled `FlowField::dist` buffers (never cloned with `World`).
#[derive(Debug, Default)]
struct SpareDists(Vec<Vec<u32>>);

impl Clone for SpareDists {
    fn clone(&self) -> Self {
        Self::default()
    }
}

/// Flow fields that are in use, brought up to date when obstacles change or units dig in.
///
/// Each field learns who is dug in at a tick of its own, which only depends on where it leads.
/// That spreads the work, and a match restored from a checkpoint goes on just like the original.
#[derive(Debug, Clone)]
pub struct FlowFieldCache {
    width: usize,
    height: usize,
    obstacle_version: u32,
    terrain_version: u32,
    /// Where each layer's units fit, regardless of buildings. Rebuilt when `terrain_version` changes.
    terrain_costs: [Vec<u16>; 2],
    /// By team: since the last update of who is dug in, and before it.
    teams: Vec<[TeamCosts; 2]>,
    /// Costs without units.
    plain_costs: [Option<Arc<NavCosts>>; 2],
    /// Where the field for a goal cell leads to, by layer.
    seeds: HashMap<(u8, u32), u32>,
    entries: HashMap<FlowKey, FlowField>,
    scratch: BucketQueue,
    spare_dists: SpareDists,
}

impl FlowFieldCache {
    pub fn new(map_width: u32, map_height: u32) -> Self {
        Self {
            width: map_width.max(1) as usize,
            height: map_height.max(1) as usize,
            obstacle_version: 0,
            terrain_version: 0,
            terrain_costs: Default::default(),
            teams: vec![Default::default(); MAX_TEAMS],
            plain_costs: Default::default(),
            seeds: HashMap::new(),
            entries: HashMap::new(),
            scratch: BucketQueue::default(),
            spare_dists: SpareDists::default(),
        }
    }

    fn recycle_field(&mut self, field: FlowField) {
        if !field.dist.is_empty() && self.spare_dists.0.len() < MAX_SPARE_DISTS {
            self.spare_dists.0.push(field.dist);
        }
    }

    /// Where all teams' units are dug in, now and before the last update.
    pub fn dug_in(&self) -> Vec<[DugIn; 2]> {
        let dug_in = |[now, before]: &[TeamCosts; 2]| [now.dug_in.clone(), before.dug_in.clone()];
        self.teams.iter().map(dug_in).collect()
    }

    /// Continues from a checkpoint.
    pub fn restore_dug_in(&mut self, dug_in: Vec<[DugIn; 2]>) {
        let (now, before) = dug_in
            .into_iter()
            .map(|[now, before]| (now, before))
            .unzip();
        self.set_dug_in(before);
        self.set_dug_in(now);
    }

    /// Updates where all teams' units are dug in.
    pub fn set_dug_in(&mut self, dug_in: Vec<DugIn>) {
        for ([now, before], dug_in) in self.teams.iter_mut().zip(dug_in) {
            before.clone_from(now);
            if now.dug_in != dug_in {
                *now = TeamCosts {
                    dug_in,
                    costs: Default::default(),
                    version: now.version.wrapping_add(1),
                };
            }
        }
    }

    fn sync_obstacles(&mut self, terrain: &TerrainGrid) {
        if self.terrain_version != terrain.terrain_version {
            self.terrain_version = terrain.terrain_version;
            self.obstacle_version = terrain.obstacle_version;
            self.terrain_costs = Default::default();
            self.plain_costs = Default::default();
            for team in self.teams.iter_mut().flatten() {
                team.costs = Default::default();
            }
            self.seeds.clear();
            let old_entries = std::mem::take(&mut self.entries);
            for (_, field) in old_entries {
                self.recycle_field(field);
            }
            return;
        }
        if self.obstacle_version == terrain.obstacle_version {
            return;
        }
        self.obstacle_version = terrain.obstacle_version;
        self.plain_costs = Default::default();
        for team in self.teams.iter_mut().flatten() {
            team.costs = Default::default();
        }
        self.seeds.clear();
    }

    /// The costs now, or with `age` 1, before the last update.
    fn ensure_costs(
        &mut self,
        terrain: &TerrainGrid,
        team: u8,
        age: usize,
        layer: NavLayer,
    ) -> &Arc<NavCosts> {
        let li = layer as usize;
        if self.plain_costs[li].is_none() {
            if self.terrain_costs[li].is_empty() {
                self.terrain_costs[li] = terrain_costs(terrain, layer);
            }
            let costs = plain_costs(
                terrain,
                layer,
                &self.terrain_costs[li],
                self.width,
                self.height,
            );
            self.plain_costs[li] = Some(Arc::new(costs));
        }
        let plain = self.plain_costs[li].as_ref().unwrap();
        let TeamCosts { dug_in, costs, .. } = &mut self.teams[team as usize][age];
        let dug_in = &dug_in.tiles[li];
        costs[li].get_or_insert_with(|| {
            if dug_in.is_empty() {
                return plain.clone();
            }
            let mut cost = plain.cost.clone();
            let mut solid = vec![false; cost.len()];
            let mut solid_cells = Vec::with_capacity(dug_in.len());
            for &tile in dug_in {
                let (x, z) = (tile as usize % self.width, tile as usize / self.width);
                let cell = (z + PAD) * plain.stride + x + PAD;
                if z < self.height && cost[cell] != 0 {
                    cost[cell] += DUG_IN_COST;
                    solid[cell] = true;
                    solid_cells.push(cell as u32);
                }
            }
            Arc::new(NavCosts {
                stride: plain.stride,
                max_x: plain.max_x,
                max_z: plain.max_z,
                cost,
                solid,
                solid_cells,
                components: OnceLock::new(),
            })
        })
    }

    fn costs(&self, team: u8, layer: NavLayer) -> Option<&Arc<NavCosts>> {
        self.teams[team as usize][0].costs[layer as usize].as_ref()
    }

    /// Whether a unit fits in the tile at `(x, z)`, as far as is known.
    #[inline]
    pub fn is_open(&self, team: u8, layer: NavLayer, x: f32, z: f32) -> bool {
        self.costs(team, layer)
            .is_none_or(|c| c.is_open(c.cell(x, z)))
    }

    /// Populates and returns the plain navigation costs (ignoring dug-in units) for `layer`.
    fn ensure_plain_costs(&mut self, terrain: &TerrainGrid, layer: NavLayer) -> &Arc<NavCosts> {
        self.sync_obstacles(terrain);
        let li = layer as usize;
        if self.plain_costs[li].is_none() {
            if self.terrain_costs[li].is_empty() {
                self.terrain_costs[li] = terrain_costs(terrain, layer);
            }
            let costs = plain_costs(
                terrain,
                layer,
                &self.terrain_costs[li],
                self.width,
                self.height,
            );
            self.plain_costs[li] = Some(Arc::new(costs));
        }
        self.plain_costs[li].as_ref().unwrap()
    }

    /// Whether a Tank at `from` (or currently docked at `docked_factory`) can reach the door or
    /// perimeter of the factory at `(factory_center, factory_door)` on [`NavLayer::Tank`].
    pub fn is_factory_reachable(
        &mut self,
        terrain: &TerrainGrid,
        from: (f32, f32),
        docked_factory: Option<((f32, f32), (f32, f32))>,
        factory_center: (f32, f32),
        factory_door: (f32, f32),
    ) -> bool {
        let costs = self.ensure_plain_costs(terrain, NavLayer::Tank);
        let from_comp = if let Some((dc, dd)) = docked_factory {
            costs.any_perimeter_component(terrain, dc, dd)
        } else {
            costs.component_near(from, 2)
        };
        from_comp != 0
            && costs.perimeter_component_matches(terrain, factory_center, factory_door, from_comp)
    }

    /// Whether allies are dug in all around the goal, so that there is no way to it.
    pub fn is_enclosed(&self, request: &FlowRequest) -> bool {
        self.costs(request.team, request.layer)
            .is_some_and(|costs| {
                let (from, goal) = (request.from, request.goal);
                !costs.is_line_free(from, goal)
                    && costs.is_enclosed(
                        costs.nearest_open(costs.cell(goal.0, goal.1)),
                        costs.cell(from.0, from.1),
                    )
            })
    }

    /// Ensures that [`Self::sample_direction`] can answer a batch of requests.
    pub fn ensure_fields(&mut self, terrain: &TerrainGrid, requests: &[FlowRequest], tick: u32) {
        self.sync_obstacles(terrain);
        if tick.is_multiple_of(50) {
            let expired: Vec<FlowKey> = self
                .entries
                .iter()
                .filter(|(_, f)| tick.wrapping_sub(f.last_used_tick) >= FIELD_LIFETIME_TICKS)
                .map(|(&k, _)| k)
                .collect();
            for key in expired {
                if let Some(field) = self.entries.remove(&key) {
                    self.recycle_field(field);
                }
            }
        }

        let mut sightings: Vec<(FlowKey, (f32, f32))> = Vec::with_capacity(requests.len());
        for request in requests {
            self.ensure_costs(terrain, request.team, 0, request.layer);
            let costs = self.teams[request.team as usize][0].costs[request.layer as usize]
                .as_deref()
                .unwrap();
            if is_near(request.from, request.goal) && costs.is_line_free(request.from, request.goal)
            {
                continue;
            }
            let goal = costs.cell(request.goal.0, request.goal.1);
            let seed = *self
                .seeds
                .entry((request.layer as u8, goal as u32))
                .or_insert_with(|| costs.seed_for(goal) as u32);
            let key = FlowKey {
                layer: request.layer as u8,
                team: request.team,
                seed,
            };
            sightings.push((key, request.from));
        }
        self.refresh_entries(terrain, &sightings, tick);

        // Search on where a unit is outside the known part of its field.
        sightings.retain(|(key, from)| self.entries.get(key).is_some_and(|f| !f.is_known(*from)));
        if sightings.is_empty() {
            return;
        }
        // Keeps the order of units within a field, though it doesn't matter to the result.
        sightings.sort_by_key(|(key, _)| *key);
        #[cfg(feature = "parallel")]
        if sightings[0].0 != sightings[sightings.len() - 1].0 {
            self.entries.par_iter_mut().for_each_init(
                BucketQueue::default,
                |scratch, (key, field)| {
                    let start = sightings.partition_point(|(k, _)| k < key);
                    let mut loaded = false;
                    for (_, from) in sightings[start..].iter().take_while(|(k, _)| k == key) {
                        if !loaded {
                            if field.is_known(*from) {
                                continue;
                            }
                            field.load_frontier(scratch);
                            loaded = true;
                        }
                        field.search_to(*from, scratch);
                    }
                    if loaded {
                        field.save_frontier(scratch);
                    }
                },
            );
            return;
        }
        let mut i = 0;
        while i < sightings.len() {
            let key = sightings[i].0;
            let end = sightings[i..].partition_point(|(k, _)| *k == key) + i;
            if let Some(field) = self.entries.get_mut(&key) {
                field.load_frontier(&mut self.scratch);
                for &(_, from) in &sightings[i..end] {
                    field.search_to(from, &mut self.scratch);
                }
                field.save_frontier(&mut self.scratch);
            }
            i = end;
        }
    }

    /// Starts the fields that are missing, and starts over some of those that are out of date.
    fn refresh_entries(
        &mut self,
        terrain: &TerrainGrid,
        sightings: &[(FlowKey, (f32, f32))],
        tick: u32,
    ) {
        // Whether the field is based on who was dug in before the last update.
        let age = |key: &FlowKey| {
            let turn = (key.seed + u32::from(key.team) * 13 + u32::from(key.layer) * 7)
                % DUG_IN_INTERVAL_TICKS;
            usize::from(tick % DUG_IN_INTERVAL_TICKS < turn)
        };
        let mut due: Vec<FlowKey> = Vec::new();
        for &(key, _) in sightings {
            let version = self.teams[key.team as usize][age(&key)].version;
            match self.entries.get_mut(&key) {
                Some(entry)
                    if entry.version == version
                        && entry.obstacle_version == self.obstacle_version =>
                {
                    entry.last_used_tick = tick;
                }
                _ => due.push(key),
            }
        }
        due.sort_unstable();
        due.dedup();

        for key in due {
            let layer = if key.layer == NavLayer::Tank as u8 {
                NavLayer::Tank
            } else {
                NavLayer::Infantry
            };
            // An outdated entry's allocations are reused; missing entries draw from the pool.
            let mut field = self.entries.remove(&key).unwrap_or_else(|| FlowField {
                dist: self.spare_dists.0.pop().unwrap_or_default(),
                ..FlowField::default()
            });
            let is_current =
                !field.dist.is_empty() && field.obstacle_version == self.obstacle_version;
            let costs = self.ensure_costs(terrain, key.team, age(&key), layer);
            if !(is_current && field.adopt_costs(costs)) {
                field.restart(costs.clone(), key.seed as usize);
            }
            field.version = self.teams[key.team as usize][age(&key)].version;
            field.obstacle_version = self.obstacle_version;
            field.last_used_tick = tick;
            if self.entries.len() >= MAX_CACHED_FIELDS {
                let oldest = self
                    .entries
                    .iter()
                    .map(|(k, f)| (f.last_used_tick, *k))
                    .min();
                if let Some((_, oldest)) = oldest {
                    if let Some(evicted) = self.entries.remove(&oldest) {
                        self.recycle_field(evicted);
                    }
                }
            }
            self.entries.insert(key, field);
        }
    }

    /// Which way to go from `from` to `goal`, as a unit vector. Read-only, so that units can be
    /// steered in parallel.
    pub fn sample_direction(&self, request: &FlowRequest) -> (f32, f32) {
        let FlowRequest {
            layer,
            team,
            from,
            goal,
        } = *request;
        let straight = normalize(goal.0 - from.0, goal.1 - from.1);
        let Some(costs) = self.costs(team, layer) else {
            return straight;
        };
        if is_near(from, goal) {
            if costs.is_line_free(from, goal) {
                return straight;
            }
            if let Some(direction) = local_direction(costs, from, goal) {
                return direction;
            }
        }
        let cell = costs.cell(goal.0, goal.1) as u32;
        let direction = self
            .seeds
            .get(&(layer as u8, cell))
            .and_then(|&seed| {
                self.entries.get(&FlowKey {
                    layer: layer as u8,
                    team,
                    seed,
                })
            })
            .filter(|field| field.is_known(from))
            .map(|field| field.direction(from));
        match direction {
            Some((x, z)) if x != 0.0 || z != 0.0 => (x, z),
            _ => straight,
        }
    }
}

fn is_near(from: (f32, f32), goal: (f32, f32)) -> bool {
    let (dx, dz) = (goal.0 - from.0, goal.1 - from.1);
    dx * dx + dz * dz < NEAR_GOAL * NEAR_GOAL
}

/// The way around whatever is between a unit and its goal nearby.
fn local_direction(costs: &NavCosts, from: (f32, f32), goal: (f32, f32)) -> Option<(f32, f32)> {
    const DIM: usize = 32;
    let start = costs.nearest_open(costs.cell(from.0, from.1));
    let goal_cell = costs.nearest_open(costs.cell(goal.0, goal.1));
    // The corner of a window with both in the middle.
    let corner = |a: usize, b: usize, max: usize| {
        ((a + b) / 2)
            .saturating_sub(DIM / 2)
            .clamp(PAD, (max - DIM).max(PAD))
    };
    let x0 = corner(
        start % costs.stride,
        goal_cell % costs.stride,
        costs.stride - PAD,
    );
    let z0 = corner(
        start / costs.stride,
        goal_cell / costs.stride,
        costs.cost.len() / costs.stride - PAD,
    );
    let local = |cell: usize| {
        let x = (cell % costs.stride).wrapping_sub(x0);
        let z = (cell / costs.stride).wrapping_sub(z0);
        (x < DIM && z < DIM).then(|| z * DIM + x)
    };
    let start_at = local(start)?;
    let mut steps = [u16::MAX; DIM * DIM];
    let mut queue = [0u32; DIM * DIM];
    let (mut head, mut tail) = (0, 1);
    queue[0] = goal_cell as u32;
    steps[local(goal_cell)?] = 0;
    while head < tail && steps[start_at] == u16::MAX {
        let cell = queue[head] as usize;
        head += 1;
        let next_step = steps[local(cell)?] + 1;
        for next in costs.neighbors(cell) {
            let Some(at) = local(next) else { continue };
            if steps[at] == u16::MAX && (costs.is_free(next) || next == start) {
                steps[at] = next_step;
                queue[tail] = next as u32;
                tail += 1;
            }
        }
    }
    if steps[start_at] == u16::MAX {
        return None;
    }
    // Head for the farthest cell on the way that can be reached in a straight line.
    let mut cell = start;
    let mut target = costs.center(start);
    while steps[local(cell)?] > 0 {
        let steps_of = |c: usize| local(c).map_or(u16::MAX, |at| steps[at]);
        // Alternates between the axes where possible, for a way that is close to straight.
        let (gx, gz) = (goal_cell % costs.stride, goal_cell / costs.stride);
        let off = |c: usize| {
            (c % costs.stride)
                .abs_diff(gx)
                .max((c / costs.stride).abs_diff(gz))
        };
        cell = costs
            .neighbors(cell)
            .into_iter()
            .min_by_key(|&c| (steps_of(c), off(c)))?;
        // From among those who are dug in, no line is free, but the first cell is a way out.
        let leaves_crowd = target == costs.center(start) && !costs.is_free(start);
        if !leaves_crowd && !costs.is_line_free(from, costs.center(cell)) {
            break;
        }
        target = costs.center(cell);
    }
    let direction = normalize(target.0 - from.0, target.1 - from.1);
    (direction != (0.0, 0.0)).then_some(direction)
}

/// What it costs to cross each tile, 0 where a unit doesn't fit because of the terrain.
fn terrain_costs(terrain: &TerrainGrid, layer: NavLayer) -> Vec<u16> {
    let kind = layer.sample_unit_kind();
    let mut out = Vec::with_capacity(terrain.cells.len());
    for z in 0..terrain.height {
        for x in 0..terrain.width {
            let (cx, cz) = (x as f32 + 0.5, z as f32 + 0.5);
            let on_map = x >= 2 && z >= 2 && x + 2 < terrain.width && z + 2 < terrain.height;
            let radius = kind.radius() + kind.footprint_clearance_margin();
            out.push(
                if on_map && terrain.is_footprint_terrain_passable(cx, cz, radius, layer) {
                    match terrain.cell_at(x, z) {
                        TerrainCell::Bridge => OPEN_COST * 6 / 10,
                        TerrainCell::Road => OPEN_COST * 8 / 10,
                        TerrainCell::Forest => OPEN_COST * 12 / 10,
                        TerrainCell::Ford => OPEN_COST * 22 / 10,
                        _ => OPEN_COST,
                    }
                } else {
                    0
                },
            );
        }
    }
    out
}

/// Adds buildings to [`terrain_costs`], and makes tiles next to anything solid cost more.
fn plain_costs(
    terrain: &TerrainGrid,
    layer: NavLayer,
    terrain_costs: &[u16],
    width: usize,
    height: usize,
) -> NavCosts {
    let stride = width + 2 * PAD;
    let mut cost = vec![0u16; stride * (height + 2 * PAD)];
    for (z, row) in terrain_costs.chunks_exact(width).enumerate() {
        let start = (z + PAD) * stride + PAD;
        cost[start..start + width].copy_from_slice(row);
    }
    // In the middle of a tile next to a building, a tank would touch it.
    let reach = if layer == NavLayer::Tank { 1 } else { 0 };
    for (tile, _) in terrain
        .building_occ
        .iter()
        .enumerate()
        .filter(|(_, &id)| id != 0)
    {
        let (x, z) = (tile % width + PAD, tile / width + PAD);
        for z in z - reach..=z + reach {
            cost[z * stride + x - reach..=z * stride + x + reach].fill(0);
        }
    }
    let open = cost.clone();
    for cell in stride..cost.len() - stride {
        let beside = [cell + 1, cell - 1, cell + stride, cell - stride];
        if open[cell] != 0 && beside.iter().any(|&c| open[c] == 0) {
            cost[cell] += OPEN_COST / 2;
        }
    }
    NavCosts {
        stride,
        max_x: width.saturating_sub(1),
        max_z: height.saturating_sub(1),
        cost,
        solid: Vec::new(),
        solid_cells: Vec::new(),
        components: OnceLock::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn costs(width: usize, height: usize, cost: impl Fn(usize, usize) -> u16) -> Arc<NavCosts> {
        let stride = width + 2 * PAD;
        let mut grid = vec![0; stride * (height + 2 * PAD)];
        for z in 0..height {
            for x in 0..width {
                grid[(z + PAD) * stride + x + PAD] = cost(x, z);
            }
        }
        Arc::new(NavCosts {
            stride,
            max_x: width.saturating_sub(1),
            max_z: height.saturating_sub(1),
            cost: grid,
            solid: Vec::new(),
            solid_cells: Vec::new(),
            components: OnceLock::new(),
        })
    }

    #[test]
    fn a_paused_search_gives_the_same_directions_as_a_complete_one() {
        let (width, height) = (40, 30);
        let mut seed = 7u32;
        let random: Vec<u16> = (0..width * height)
            .map(|_| {
                seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                [24, 32, 40, 48, 60, 340, 0, 0][(seed >> 16) as usize % 8]
            })
            .collect();
        let costs = costs(width, height, |x, z| random[z * width + x]);
        let goal = costs.nearest_open(costs.cell(20.5, 15.5));
        let mut complete = FlowField::default();
        complete.restart(costs.clone(), goal);
        let mut queue = BucketQueue::default();
        complete.load_frontier(&mut queue);
        while complete.expand_next(&mut queue) {}

        let mut paused_early = 0;
        for z in 0..height {
            for x in 0..width {
                let from = (x as f32 + 0.3, z as f32 + 0.6);
                let mut field = FlowField::default();
                field.restart(costs.clone(), goal);
                field.load_frontier(&mut queue);
                field.search_to(from, &mut queue);
                field.save_frontier(&mut queue);
                paused_early += usize::from(!field.frontier.is_empty());
                assert_eq!(field.direction(from), complete.direction(from), "{x},{z}");
            }
        }
        assert!(paused_early > 0);
    }

    #[test]
    fn sqrt_table_and_frontier_save_load_are_bit_exact() {
        let table = SqrtTable::get();
        for &c in &STANDARD_COSTS {
            let cf = c as f32;
            for gap in 0..c {
                let gf = gap as f32;
                let exact = (2.0 * cf * cf - gf * gf).sqrt();
                assert_eq!(table.sqrt(c, gap).to_bits(), exact.to_bits(), "{c},{gap}");
            }
        }

        let costs = costs(48, 48, |x, z| {
            STANDARD_COSTS[(x * 7 + z * 13) % STANDARD_COSTS.len()] as u16
        });
        let goal = costs.cell(24.5, 24.5);
        let mut queue = BucketQueue::default();
        let mut unpaused = FlowField::default();
        unpaused.restart(costs.clone(), goal);
        unpaused.load_frontier(&mut queue);
        while unpaused.expand_next(&mut queue) {}

        let mut paused = FlowField::default();
        paused.restart(costs, goal);
        for from in [(26.2, 24.7), (32.1, 18.4), (45.3, 44.2), (1.5, 1.5)] {
            paused.load_frontier(&mut queue);
            paused.search_to(from, &mut queue);
            paused.save_frontier(&mut queue);
            assert!(queue.is_empty());
        }
        paused.load_frontier(&mut queue);
        while paused.expand_next(&mut queue) {}
        assert_eq!(paused.dist, unpaused.dist);
    }

    #[test]
    fn floor_nonneg_and_two_tier_queue_are_bit_exact() {
        for v in [
            0.0_f32,
            0.25,
            0.99999994,
            1.0,
            42.7,
            255.9,
            8_388_607.5,
            8_388_608.0,
            1.0e9,
            f32::INFINITY,
        ] {
            assert_eq!(floor_nonneg(v).to_bits(), v.floor().to_bits(), "{v}");
        }

        let palette: [u16; 13] = [
            24,
            32,
            40,
            44,
            48,
            52,
            60,
            68,
            88,
            108,
            340,
            OPEN_COST + DUG_IN_COST,
            88 + DUG_IN_COST,
        ];
        let costs = costs(56, 56, |x, z| palette[(x * 11 + z * 17) % palette.len()]);
        let goal = costs.cell(28.5, 28.5);
        let mut queue = BucketQueue::default();
        let mut unpaused = FlowField::default();
        unpaused.restart(costs.clone(), goal);
        unpaused.load_frontier(&mut queue);
        while unpaused.expand_next(&mut queue) {}

        let mut paused = FlowField::default();
        paused.restart(costs, goal);
        for from in [
            (29.4, 28.2),
            (34.7, 22.1),
            (40.3, 40.9),
            (12.2, 48.6),
            (1.5, 1.5),
            (54.5, 54.5),
        ] {
            paused.load_frontier(&mut queue);
            paused.search_to(from, &mut queue);
            paused.save_frontier(&mut queue);
            assert!(queue.is_empty());
        }
        paused.load_frontier(&mut queue);
        while paused.expand_next(&mut queue) {}
        assert_eq!(paused.dist, unpaused.dist);
    }

    #[test]
    fn a_search_goes_on_only_if_nothing_it_has_seen_changed() {
        let plain = costs(60, 60, |_, _| OPEN_COST);
        let dug_in = |x: f32, z: f32| {
            let cell = plain.cell(x, z);
            let mut cost = plain.cost.clone();
            let mut solid = vec![false; cost.len()];
            cost[cell] += DUG_IN_COST;
            solid[cell] = true;
            Arc::new(NavCosts {
                stride: plain.stride,
                max_x: plain.max_x,
                max_z: plain.max_z,
                cost,
                solid,
                solid_cells: vec![cell as u32],
                components: OnceLock::new(),
            })
        };
        let goal = plain.cell(10.5, 10.5);
        let mut queue = BucketQueue::default();
        let mut field = FlowField::default();
        field.restart(plain.clone(), goal);
        field.load_frontier(&mut queue);
        field.search_to((20.2, 12.7), &mut queue);
        field.save_frontier(&mut queue);
        assert!(!field.adopt_costs(&dug_in(15.5, 11.5)));
        let far = dug_in(40.5, 38.5);
        assert!(field.adopt_costs(&far));

        let mut fresh = FlowField::default();
        fresh.restart(far, goal);
        for from in [(20.2, 12.7), (44.3, 42.1), (55.0, 50.0)] {
            field.load_frontier(&mut queue);
            field.search_to(from, &mut queue);
            field.save_frontier(&mut queue);
            fresh.load_frontier(&mut queue);
            fresh.search_to(from, &mut queue);
            fresh.save_frontier(&mut queue);
            assert_eq!(field.direction(from), fresh.direction(from));
        }
        // Now it has seen that cell, so it matters when it becomes free.
        assert!(!field.adopt_costs(&plain));
    }

    #[test]
    fn fields_lead_straight_to_the_goal_in_any_direction() {
        let costs = costs(80, 80, |_, _| OPEN_COST);
        let goal = costs.cell(40.5, 40.5);
        let mut queue = BucketQueue::default();
        let mut field = FlowField::default();
        field.restart(costs, goal);
        for degrees in (0..360).step_by(7) {
            let angle = (degrees as f32).to_radians();
            let from = (40.5 - angle.cos() * 30.0, 40.5 - angle.sin() * 30.0);
            field.load_frontier(&mut queue);
            field.search_to(from, &mut queue);
            field.save_frontier(&mut queue);
            let (x, z) = field.direction(from);
            let off = (x * angle.cos() + z * angle.sin())
                .clamp(-1.0, 1.0)
                .acos()
                .to_degrees();
            assert!(off < 6.0, "{degrees}°: {off}° off");
        }
    }

    #[test]
    fn goals_on_both_sides_of_a_wall_have_separate_fields() {
        let costs = costs(32, 32, |x, _| if x == 12 { 0 } else { OPEN_COST });
        let seed = |x: f32| costs.center(costs.seed_for(costs.cell(x, 12.5))).0;
        assert!(seed(9.5) < 12.0);
        assert!(seed(14.5) > 13.0);
        assert_eq!(seed(14.5), seed(15.5));
    }
}
