//! Uniform 2D Spatial Hash Grid rebuilt each tick for fast local neighborhood queries.

use crate::soa::{BuildingStore, ScrapStore, UnitStore};
use crate::types::{
    UnitKind, BLDG_FLAG_ALIVE, SCRAP_FLAG_ACTIVE, UNIT_FLAG_ALIVE, UNIT_FLAG_DOCKED,
    UNIT_FLAG_GARRISONED,
};

/// Cell size in world tiles (8x8 -> 32x32 grid for a 256x256 map).
pub const SPATIAL_CELL_SHIFT: u32 = 3;
pub const SPATIAL_CELL_SIZE: f32 = (1u32 << SPATIAL_CELL_SHIFT) as f32;

/// Contiguous bucketed spatial hash for ground units, air units, buildings, and scrap.
#[derive(Debug, Clone)]
pub struct SpatialHash {
    pub grid_w: usize,
    pub grid_h: usize,
    ground_units: Vec<Vec<u32>>,
    air_units: Vec<Vec<u32>>,
    buildings: Vec<Vec<u32>>,
    scrap: Vec<Vec<u32>>,
}

impl SpatialHash {
    pub fn new(map_width: u32, map_height: u32) -> Self {
        let grid_w = ((map_width as usize) >> SPATIAL_CELL_SHIFT).max(1) + 1;
        let grid_h = ((map_height as usize) >> SPATIAL_CELL_SHIFT).max(1) + 1;
        let total = grid_w * grid_h;
        Self {
            grid_w,
            grid_h,
            ground_units: vec![Vec::new(); total],
            air_units: vec![Vec::new(); total],
            buildings: vec![Vec::new(); total],
            scrap: vec![Vec::new(); total],
        }
    }

    #[inline]
    fn cell_coords(&self, x: f32, z: f32) -> (usize, usize) {
        let cx = ((x.max(0.0) as usize) >> SPATIAL_CELL_SHIFT).min(self.grid_w - 1);
        let cz = ((z.max(0.0) as usize) >> SPATIAL_CELL_SHIFT).min(self.grid_h - 1);
        (cx, cz)
    }

    #[inline]
    fn cell_idx(&self, cx: usize, cz: usize) -> usize {
        cz * self.grid_w + cx
    }

    /// Rebuilds all buckets from current SoA entity positions with zero bucket reallocation.
    pub fn rebuild(&mut self, units: &UnitStore, buildings: &BuildingStore, scrap: &ScrapStore) {
        for b in &mut self.ground_units {
            b.clear();
        }
        for b in &mut self.air_units {
            b.clear();
        }
        for b in &mut self.buildings {
            b.clear();
        }
        for b in &mut self.scrap {
            b.clear();
        }

        for i in 0..units.len() {
            let flags = units.flags[i];
            if (flags & UNIT_FLAG_ALIVE) == 0
                || (flags & (UNIT_FLAG_GARRISONED | UNIT_FLAG_DOCKED)) != 0
            {
                continue;
            }
            let (cx, cz) = self.cell_coords(units.pos_x[i], units.pos_z[i]);
            let idx = self.cell_idx(cx, cz);
            if units.kind[i] == UnitKind::Helicopter as u8 {
                self.air_units[idx].push(i as u32);
            } else {
                self.ground_units[idx].push(i as u32);
            }
        }

        for i in 0..buildings.len() {
            if (buildings.flags[i] & BLDG_FLAG_ALIVE) == 0 {
                continue;
            }
            let (cx, cz) = self.cell_coords(buildings.pos_x[i], buildings.pos_z[i]);
            let idx = self.cell_idx(cx, cz);
            self.buildings[idx].push(i as u32);
        }

        for i in 0..scrap.len() {
            if (scrap.flags[i] & SCRAP_FLAG_ACTIVE) == 0 {
                continue;
            }
            let (cx, cz) = self.cell_coords(scrap.pos_x[i], scrap.pos_z[i]);
            let idx = self.cell_idx(cx, cz);
            self.scrap[idx].push(i as u32);
        }
    }

    /// Rebuilds ONLY ground & air unit buckets (leaving buildings & scrap intact — ideal for
    /// iterative physical separation passes).
    pub fn rebuild_units_only(&mut self, units: &UnitStore) {
        for b in &mut self.ground_units {
            b.clear();
        }
        for b in &mut self.air_units {
            b.clear();
        }
        for i in 0..units.len() {
            let flags = units.flags[i];
            if (flags & UNIT_FLAG_ALIVE) == 0
                || (flags & (UNIT_FLAG_GARRISONED | UNIT_FLAG_DOCKED)) != 0
            {
                continue;
            }
            let (cx, cz) = self.cell_coords(units.pos_x[i], units.pos_z[i]);
            let idx = self.cell_idx(cx, cz);
            if units.kind[i] == UnitKind::Helicopter as u8 {
                self.air_units[idx].push(i as u32);
            } else {
                self.ground_units[idx].push(i as u32);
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
    pub fn for_each_ground_unit<F: FnMut(usize)>(&self, x: f32, z: f32, radius: f32, mut f: F) {
        let (x0, x1, z0, z1) = self.query_bounds(x, z, radius);
        for cz in z0..=z1 {
            let row = cz * self.grid_w;
            for cx in x0..=x1 {
                for &idx in &self.ground_units[row + cx] {
                    f(idx as usize);
                }
            }
        }
    }

    #[inline]
    pub fn for_each_ground_unit_aabb<F: FnMut(usize)>(
        &self,
        min_x: f32,
        max_x: f32,
        min_z: f32,
        max_z: f32,
        mut f: F,
    ) {
        let (x0, x1, z0, z1) = self.query_aabb_bounds(min_x, max_x, min_z, max_z);
        for cz in z0..=z1 {
            let row = cz * self.grid_w;
            for cx in x0..=x1 {
                for &idx in &self.ground_units[row + cx] {
                    f(idx as usize);
                }
            }
        }
    }

    #[inline]
    pub fn for_each_air_unit<F: FnMut(usize)>(&self, x: f32, z: f32, radius: f32, mut f: F) {
        let (x0, x1, z0, z1) = self.query_bounds(x, z, radius);
        for cz in z0..=z1 {
            let row = cz * self.grid_w;
            for cx in x0..=x1 {
                for &idx in &self.air_units[row + cx] {
                    f(idx as usize);
                }
            }
        }
    }

    #[inline]
    pub fn for_each_air_unit_aabb<F: FnMut(usize)>(
        &self,
        min_x: f32,
        max_x: f32,
        min_z: f32,
        max_z: f32,
        mut f: F,
    ) {
        let (x0, x1, z0, z1) = self.query_aabb_bounds(min_x, max_x, min_z, max_z);
        for cz in z0..=z1 {
            let row = cz * self.grid_w;
            for cx in x0..=x1 {
                for &idx in &self.air_units[row + cx] {
                    f(idx as usize);
                }
            }
        }
    }

    #[inline]
    pub fn for_each_building<F: FnMut(usize)>(&self, x: f32, z: f32, radius: f32, mut f: F) {
        let (x0, x1, z0, z1) = self.query_bounds(x, z, radius);
        for cz in z0..=z1 {
            let row = cz * self.grid_w;
            for cx in x0..=x1 {
                for &idx in &self.buildings[row + cx] {
                    f(idx as usize);
                }
            }
        }
    }

    #[inline]
    pub fn for_each_building_aabb<F: FnMut(usize)>(
        &self,
        min_x: f32,
        max_x: f32,
        min_z: f32,
        max_z: f32,
        mut f: F,
    ) {
        let (x0, x1, z0, z1) = self.query_aabb_bounds(min_x, max_x, min_z, max_z);
        for cz in z0..=z1 {
            let row = cz * self.grid_w;
            for cx in x0..=x1 {
                for &idx in &self.buildings[row + cx] {
                    f(idx as usize);
                }
            }
        }
    }

    #[inline]
    pub fn for_each_scrap<F: FnMut(usize)>(&self, x: f32, z: f32, radius: f32, mut f: F) {
        let (x0, x1, z0, z1) = self.query_bounds(x, z, radius);
        for cz in z0..=z1 {
            let row = cz * self.grid_w;
            for cx in x0..=x1 {
                for &idx in &self.scrap[row + cx] {
                    f(idx as usize);
                }
            }
        }
    }
}
