//! Uniform 2D Spatial Hash Grid rebuilt each tick for fast local neighborhood queries.

use crate::bits::{set_bits, word_masks};
use crate::soa::{BuildingStore, ScrapStore, UnitStore};
use crate::types::{
    UnitKind, BLDG_FLAG_ALIVE, SCRAP_FLAG_ACTIVE, UNIT_FLAG_ALIVE, UNIT_FLAG_DOCKED,
    UNIT_FLAG_GARRISONED,
};

/// Cell size in world tiles (8x8 -> 32x32 grid for a 256x256 map).
pub const SPATIAL_CELL_SHIFT: u32 = 3;

/// Entity indices by grid cell.
#[derive(Debug, Clone)]
struct Buckets {
    cells: Vec<Vec<u32>>,
    grid_w: usize,
    /// Which cells hold anything, one bit per cell and `words_per_row` words per row. Most don't.
    occupied: Vec<u64>,
    words_per_row: usize,
}

impl Buckets {
    fn new(grid_w: usize, grid_h: usize) -> Self {
        let words_per_row = grid_w.div_ceil(64);
        Self {
            cells: vec![Vec::new(); grid_w * grid_h],
            grid_w,
            occupied: vec![0; words_per_row * grid_h],
            words_per_row,
        }
    }

    fn clear(&mut self) {
        for (i, word) in self.occupied.iter_mut().enumerate() {
            let start = i / self.words_per_row * self.grid_w + i % self.words_per_row * 64;
            for bit in set_bits(std::mem::take(word)) {
                self.cells[start + bit].clear();
            }
        }
    }

    #[inline]
    fn push(&mut self, (cx, cz): (usize, usize), entity: u32) {
        self.occupied[cz * self.words_per_row + cx / 64] |= 1 << (cx % 64);
        self.cells[cz * self.grid_w + cx].push(entity);
    }

    /// Calls `f` with the entities in cells `x0..=x1` by `z0..=z1`, row by row.
    #[inline]
    fn for_each(&self, (x0, x1, z0, z1): (usize, usize, usize, usize), mut f: impl FnMut(usize)) {
        for cz in z0..=z1 {
            let row = &self.cells[cz * self.grid_w..][..self.grid_w];
            let occupied = &self.occupied[cz * self.words_per_row..][..self.words_per_row];
            for (w, mask) in word_masks(x0, x1) {
                for bit in set_bits(occupied[w] & mask) {
                    for &idx in &row[w * 64 + bit] {
                        f(idx as usize);
                    }
                }
            }
        }
    }
}

/// Contiguous bucketed spatial hash for ground units, air units, buildings, and scrap.
#[derive(Debug, Clone)]
pub struct SpatialHash {
    pub grid_w: usize,
    pub grid_h: usize,
    ground_units: Buckets,
    air_units: Buckets,
    buildings: Buckets,
    scrap: Buckets,
}

impl SpatialHash {
    pub fn new(map_width: u32, map_height: u32) -> Self {
        let grid_w = ((map_width as usize) >> SPATIAL_CELL_SHIFT).max(1) + 1;
        let grid_h = ((map_height as usize) >> SPATIAL_CELL_SHIFT).max(1) + 1;
        Self {
            grid_w,
            grid_h,
            ground_units: Buckets::new(grid_w, grid_h),
            air_units: Buckets::new(grid_w, grid_h),
            buildings: Buckets::new(grid_w, grid_h),
            scrap: Buckets::new(grid_w, grid_h),
        }
    }

    /// Whether both positions are in the same grid cell.
    #[inline]
    pub(crate) fn is_same_cell(&self, a: (f32, f32), b: (f32, f32)) -> bool {
        self.cell_coords(a.0, a.1) == self.cell_coords(b.0, b.1)
    }

    #[inline]
    fn cell_coords(&self, x: f32, z: f32) -> (usize, usize) {
        let cx = ((x.max(0.0) as usize) >> SPATIAL_CELL_SHIFT).min(self.grid_w - 1);
        let cz = ((z.max(0.0) as usize) >> SPATIAL_CELL_SHIFT).min(self.grid_h - 1);
        (cx, cz)
    }

    /// Rebuilds all buckets from current SoA entity positions with zero bucket reallocation.
    pub fn rebuild(&mut self, units: &UnitStore, buildings: &BuildingStore, scrap: &ScrapStore) {
        self.rebuild_units_only(units);
        self.buildings.clear();
        self.scrap.clear();

        for i in 0..buildings.len() {
            if (buildings.flags[i] & BLDG_FLAG_ALIVE) == 0 {
                continue;
            }
            let cell = self.cell_coords(buildings.pos_x[i], buildings.pos_z[i]);
            self.buildings.push(cell, i as u32);
        }

        for i in 0..scrap.len() {
            if (scrap.flags[i] & SCRAP_FLAG_ACTIVE) == 0 {
                continue;
            }
            let cell = self.cell_coords(scrap.pos_x[i], scrap.pos_z[i]);
            self.scrap.push(cell, i as u32);
        }
    }

    /// Rebuilds ONLY ground & air unit buckets (leaving buildings & scrap intact — ideal for
    /// iterative physical separation passes).
    pub fn rebuild_units_only(&mut self, units: &UnitStore) {
        self.ground_units.clear();
        self.air_units.clear();
        for i in 0..units.len() {
            let flags = units.flags[i];
            if (flags & UNIT_FLAG_ALIVE) == 0
                || (flags & (UNIT_FLAG_GARRISONED | UNIT_FLAG_DOCKED)) != 0
            {
                continue;
            }
            let cell = self.cell_coords(units.pos_x[i], units.pos_z[i]);
            if units.kind[i] == UnitKind::Helicopter as u8 {
                self.air_units.push(cell, i as u32);
            } else {
                self.ground_units.push(cell, i as u32);
            }
        }
    }

    #[inline]
    fn query_bounds(&self, x: f32, z: f32, radius: f32) -> (usize, usize, usize, usize) {
        let min_x = (((x - radius).max(0.0) as usize) >> SPATIAL_CELL_SHIFT).min(self.grid_w - 1);
        let max_x = (((x + radius).max(0.0) as usize) >> SPATIAL_CELL_SHIFT).min(self.grid_w - 1);
        let min_z = (((z - radius).max(0.0) as usize) >> SPATIAL_CELL_SHIFT).min(self.grid_h - 1);
        let max_z = (((z + radius).max(0.0) as usize) >> SPATIAL_CELL_SHIFT).min(self.grid_h - 1);
        (min_x, max_x, min_z, max_z)
    }

    #[inline]
    fn query_aabb_bounds(
        &self,
        min_x: f32,
        max_x: f32,
        min_z: f32,
        max_z: f32,
    ) -> (usize, usize, usize, usize) {
        let x0 = ((min_x.max(0.0) as usize) >> SPATIAL_CELL_SHIFT).min(self.grid_w - 1);
        let x1 = ((max_x.max(0.0) as usize) >> SPATIAL_CELL_SHIFT).min(self.grid_w - 1);
        let z0 = ((min_z.max(0.0) as usize) >> SPATIAL_CELL_SHIFT).min(self.grid_h - 1);
        let z1 = ((max_z.max(0.0) as usize) >> SPATIAL_CELL_SHIFT).min(self.grid_h - 1);
        (x0, x1, z0, z1)
    }

    #[inline]
    pub fn for_each_ground_unit<F: FnMut(usize)>(&self, x: f32, z: f32, radius: f32, f: F) {
        self.ground_units
            .for_each(self.query_bounds(x, z, radius), f);
    }

    #[inline]
    pub fn for_each_ground_unit_aabb<F: FnMut(usize)>(
        &self,
        min_x: f32,
        max_x: f32,
        min_z: f32,
        max_z: f32,
        f: F,
    ) {
        self.ground_units
            .for_each(self.query_aabb_bounds(min_x, max_x, min_z, max_z), f);
    }

    #[inline]
    pub fn for_each_air_unit<F: FnMut(usize)>(&self, x: f32, z: f32, radius: f32, f: F) {
        self.air_units.for_each(self.query_bounds(x, z, radius), f);
    }

    #[inline]
    pub fn for_each_air_unit_aabb<F: FnMut(usize)>(
        &self,
        min_x: f32,
        max_x: f32,
        min_z: f32,
        max_z: f32,
        f: F,
    ) {
        self.air_units
            .for_each(self.query_aabb_bounds(min_x, max_x, min_z, max_z), f);
    }

    #[inline]
    pub fn for_each_building<F: FnMut(usize)>(&self, x: f32, z: f32, radius: f32, f: F) {
        self.buildings.for_each(self.query_bounds(x, z, radius), f);
    }

    #[inline]
    pub fn for_each_building_aabb<F: FnMut(usize)>(
        &self,
        min_x: f32,
        max_x: f32,
        min_z: f32,
        max_z: f32,
        f: F,
    ) {
        self.buildings
            .for_each(self.query_aabb_bounds(min_x, max_x, min_z, max_z), f);
    }

    #[inline]
    pub fn for_each_scrap<F: FnMut(usize)>(&self, x: f32, z: f32, radius: f32, f: F) {
        self.scrap.for_each(self.query_bounds(x, z, radius), f);
    }
}
