//! Static terrain & strategic geometry layer derived strictly from `obs.terrain` and own spawn.

use rts_sim::types::TerrainCell;

use crate::geo::{clamp_map, nearest_bridge_between};
use crate::observe::BotObservation;

/// Pre-computed map axes, landmarks, bridges, and anchor coordinates.
#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct MapAnalysis {
    pub width: f32,
    pub height: f32,
    pub home: (f32, f32),
    pub ally_home: Option<(f32, f32)>,
    pub enemy_home: (f32, f32),
    pub enemy_home_confirmed: bool,
    pub center: (f32, f32),
    /// Unit vector pointing from `home` toward `enemy_home`.
    pub axis_dir: (f32, f32),
    /// Unit vector perpendicular (left/CCW) to `axis_dir`.
    pub perp_dir: (f32, f32),
    pub base_span: f32,
    pub primary_bridge: Option<(f32, f32)>,
    pub is_urban: bool,
}

impl MapAnalysis {
    pub fn init(&mut self, obs: &BotObservation<'_>) {
        self.width = obs.map_width as f32;
        self.height = obs.map_height as f32;
        self.center = (self.width * 0.5, self.height * 0.5);

        // Initialize home from starting Engineer or first building.
        if let Some(b) = obs.my_buildings.first() {
            self.home = (b.x, b.z);
        } else if let Some(u) = obs.my_units.first() {
            self.home = (u.x, u.z);
        } else {
            self.home = (self.width * 0.2, self.height * 0.2);
        }

        // Map symmetry guess: opposite across center.
        self.enemy_home = clamp_map(
            obs,
            self.width - self.home.0,
            self.height - self.home.1,
            18.0,
        );
        self.recompute_axes();

        self.primary_bridge = nearest_bridge_between(
            obs,
            self.home.0,
            self.home.1,
            self.enemy_home.0,
            self.enemy_home.1,
        );

        // Detect urban/desert (very few forest tiles => rely on Civilian Buildings for cover).
        let mut forest_hits = 0usize;
        let step = 8u32;
        let mut z = 8u32;
        while z < obs.map_height.saturating_sub(8) {
            let mut x = 8u32;
            while x < obs.map_width.saturating_sub(8) {
                if obs.terrain.cell_at(x, z) == TerrainCell::Forest {
                    forest_hits += 1;
                }
                x += step;
            }
            z += step;
        }
        self.is_urban = forest_hits < 12;
    }

    pub fn refresh_anchors(&mut self, obs: &BotObservation<'_>) {
        if let Some(b) = obs.my_buildings.iter().find(|b| b.kind.is_production()) {
            // Smoothly anchor home near own production cluster centroid.
            let prod: Vec<_> = obs
                .my_buildings
                .iter()
                .filter(|b| b.kind.is_production())
                .collect();
            let sx: f32 = prod.iter().map(|b| b.x).sum();
            let sz: f32 = prod.iter().map(|b| b.z).sum();
            self.home = (sx / prod.len() as f32, sz / prod.len() as f32);
            let _ = b;
        } else if let Some(u) = obs.my_units.first() {
            if self.home.0 == 0.0 && self.home.1 == 0.0 {
                self.home = (u.x, u.z);
            }
        }

        // Track 2v2 ally base anchor.
        let ally_prod: Vec<_> = obs
            .ally_buildings
            .iter()
            .filter(|b| b.kind.is_production())
            .collect();
        if !ally_prod.is_empty() {
            let sx: f32 = ally_prod.iter().map(|b| b.x).sum();
            let sz: f32 = ally_prod.iter().map(|b| b.z).sum();
            self.ally_home = Some((sx / ally_prod.len() as f32, sz / ally_prod.len() as f32));
        }

        self.recompute_axes();
    }

    pub fn refine_enemy_home(&mut self, x: f32, z: f32) {
        if !self.enemy_home_confirmed {
            self.enemy_home = (x, z);
            self.enemy_home_confirmed = true;
            self.recompute_axes();
        } else {
            self.enemy_home = (
                self.enemy_home.0 * 0.85 + x * 0.15,
                self.enemy_home.1 * 0.85 + z * 0.15,
            );
            self.recompute_axes();
        }
    }

    fn recompute_axes(&mut self) {
        let dx = self.enemy_home.0 - self.home.0;
        let dz = self.enemy_home.1 - self.home.1;
        let len = dx.hypot(dz).max(1.0);
        self.base_span = len;
        self.axis_dir = (dx / len, dz / len);
        self.perp_dir = (-self.axis_dir.1, self.axis_dir.0);
    }

    /// World point along `home -> enemy_home` at normalized progress `t` and lateral offset `lat`.
    pub fn axis_point(&self, t: f32, lat: f32) -> (f32, f32) {
        let x = self.home.0 + self.axis_dir.0 * (self.base_span * t) + self.perp_dir.0 * lat;
        let z = self.home.1 + self.axis_dir.1 * (self.base_span * t) + self.perp_dir.1 * lat;
        (
            x.clamp(8.0, (self.width - 8.0).max(8.0)),
            z.clamp(8.0, (self.height - 8.0).max(8.0)),
        )
    }

    /// Normalized progress of `(x, z)` from `home` (0.0) to `enemy_home` (1.0).
    pub fn progress_of(&self, x: f32, z: f32) -> f32 {
        let dx = x - self.home.0;
        let dz = z - self.home.1;
        (dx * self.axis_dir.0 + dz * self.axis_dir.1) / self.base_span.max(1.0)
    }

    /// Angle facing from `home` toward `enemy_home`.
    pub fn forward_heading(&self) -> f32 {
        self.axis_dir.1.atan2(self.axis_dir.0)
    }
}
