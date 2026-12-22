//! Where buildings may stand and where units appear.

use crate::sim::footprint::is_clear_of_building_aabbs_scan;
use crate::sim::World;
use crate::soa::UnitSpawn;
use crate::terrain::SAME_TEAM_BUILDING_KEEPOUT_TILES;
use crate::types::{
    BuildingKind, TerrainCell, UnitKind, BLDG_FLAG_ALIVE, HELI_HOVER_ALTITUDE, HELI_MAX_ROCKETS,
    NEUTRAL_ID, UNIT_FLAG_ALIVE, UNIT_FLAG_DOCKED, UNIT_FLAG_GARRISONED, UNIT_FLAG_STEALTH,
};
use std::f32::consts::TAU;

impl World {
    /// Checks whether `team` can legally place `kind` centered at world `(cx, cz)`, enforcing:
    /// 1. Open buildable terrain (`river_sdf >= 0.75`, `building_occ == 0`)
    /// 2. `4`-tile forest clearance (no `TerrainCell::Forest` within 4 tiles Chebyshev of any footprint cell)
    /// 3. Non-overlap against all alive buildings
    /// 4. `6`-tile edge-to-edge keep-out gap against all alive same-team production buildings (`Barracks`/`Factory`/`Helipad`).
    pub fn can_place_building_at_for_team(
        &self,
        kind: BuildingKind,
        cx: f32,
        cz: f32,
        team: u8,
    ) -> bool {
        if !self
            .terrain
            .can_place_building_with_forest_clearance_at(kind, cx, cz)
        {
            return false;
        }
        let (fp_x, fp_z) = kind.footprint();
        let hx_a = (fp_x as f32) * 0.5;
        let hz_a = (fp_z as f32) * 0.5;
        let enforce_team_keepout = team != NEUTRAL_ID && kind.is_production();

        for bi in 0..self.buildings.len() {
            if (self.buildings.flags[bi] & BLDG_FLAG_ALIVE) == 0 {
                continue;
            }
            let hx_b = (self.buildings.footprint_x[bi] as f32) * 0.5;
            let hz_b = (self.buildings.footprint_z[bi] as f32) * 0.5;
            let gap_x = (cx - self.buildings.pos_x[bi]).abs() - (hx_a + hx_b);
            let gap_z = (cz - self.buildings.pos_z[bi]).abs() - (hz_a + hz_b);
            let edge_gap = gap_x.max(gap_z);

            if edge_gap < -0.01 {
                return false;
            }
            if enforce_team_keepout && self.buildings.team[bi] == team {
                let bkind = BuildingKind::from_u8(self.buildings.kind[bi])
                    .unwrap_or(BuildingKind::Barracks);
                if bkind.is_production() && edge_gap < SAME_TEAM_BUILDING_KEEPOUT_TILES - 1e-4 {
                    return false;
                }
            }
        }
        true
    }

    /// Integer-grid building placement helper enforcing `4`-tile forest clearance and `6`-tile
    /// same-team building keep-out (shared by sim, AI bots, and `SimBridge::can_place_building`).
    #[inline]
    pub fn can_place_building_for_team(
        &self,
        gx: i32,
        gz: i32,
        kind: BuildingKind,
        team: u8,
    ) -> bool {
        self.can_place_building_at_for_team(kind, gx as f32, gz as f32, team)
    }

    /// Finds the nearest world position where `kind`'s full 8-point footprint (`radius + margin`)
    /// clears both terrain and exact alive building AABBs.
    pub(super) fn find_footprint_clear_pos(
        &self,
        kind: UnitKind,
        x: f32,
        z: f32,
        margin: f32,
        max_radius: i32,
    ) -> (f32, f32) {
        let min_b = (2.0 + kind.radius() + margin).min(6.0);
        let cx = x.clamp(min_b, self.terrain.width as f32 - min_b);
        let cz = z.clamp(min_b, self.terrain.height as f32 - min_b);
        if kind.is_air() {
            return (cx, cz);
        }
        let check_r = kind.radius() + margin;
        if self
            .terrain
            .is_unit_footprint_passable(kind, cx, cz, margin)
            && is_clear_of_building_aabbs_scan(&self.buildings, cx, cz, check_r)
        {
            return (cx, cz);
        }
        let base_x = cx.floor() as i32;
        let base_z = cz.floor() as i32;
        for r in 1..=max_radius {
            let mut best: Option<(f32, f32, f32)> = None;
            for dz in -r..=r {
                for dx in -r..=r {
                    if dx.abs() != r && dz.abs() != r {
                        continue;
                    }
                    let tx = (base_x + dx) as f32 + 0.5;
                    let tz = (base_z + dz) as f32 + 0.5;
                    if self
                        .terrain
                        .is_unit_footprint_passable(kind, tx, tz, margin)
                        && is_clear_of_building_aabbs_scan(&self.buildings, tx, tz, check_r)
                    {
                        let d_sq = (tx - cx).powi(2) + (tz - cz).powi(2);
                        if best.is_none_or(|b| d_sq < b.0) {
                            best = Some((d_sq, tx, tz));
                        }
                    }
                }
            }
            if let Some((_, bx, bz)) = best {
                return (bx, bz);
            }
        }
        self.terrain
            .find_nearest_footprint_passable(kind, cx, cz, margin, max_radius)
    }

    /// Finds a passable tile near `(x, z)` clear of existing same-layer units so newly spawned
    /// or respawned units never stack onto allies at busy Barracks/Factory egresses.
    pub(super) fn find_clear_unit_spawn(
        &self,
        kind: UnitKind,
        team: u8,
        x: f32,
        z: f32,
    ) -> (f32, f32) {
        let min_b = 2.5_f32;
        let max_x = self.terrain.width as f32 - 2.5;
        let max_z = self.terrain.height as f32 - 2.5;
        let cx = x.clamp(min_b, max_x);
        let cz = z.clamp(min_b, max_z);
        let my_r = kind.radius();
        let is_air = kind.is_air();

        let is_clear = |tx: f32, tz: f32| -> bool {
            if !is_air {
                let margin = kind.footprint_clearance_margin();
                if !self
                    .terrain
                    .is_unit_footprint_passable(kind, tx, tz, margin)
                    || !is_clear_of_building_aabbs_scan(&self.buildings, tx, tz, my_r + margin)
                {
                    return false;
                }
            }
            for i in 0..self.units.len() {
                let f = self.units.flags[i];
                if (f & UNIT_FLAG_ALIVE) == 0
                    || (f & (UNIT_FLAG_GARRISONED | UNIT_FLAG_DOCKED)) != 0
                {
                    continue;
                }
                let ok = UnitKind::from_u8(self.units.kind[i]).unwrap_or(UnitKind::Infantry);
                if ok.is_air() != is_air {
                    continue;
                }
                let mult = if self.units.team[i] == team {
                    1.38
                } else {
                    0.95
                };
                let min_d = (my_r + ok.radius()) * mult;
                let d_sq = (self.units.pos_x[i] - tx).powi(2) + (self.units.pos_z[i] - tz).powi(2);
                if d_sq < min_d * min_d {
                    return false;
                }
            }
            true
        };

        if is_clear(cx, cz) {
            return (cx, cz);
        }

        let step = (my_r * 2.15).max(1.5);
        for ring in 1..=8 {
            let r = (ring as f32) * step;
            let samples = 8 * ring;
            for s in 0..samples {
                let ang = (s as f32) * TAU / (samples as f32);
                let tx = (cx + ang.cos() * r).clamp(min_b, max_x);
                let tz = (cz + ang.sin() * r).clamp(min_b, max_z);
                if is_clear(tx, tz) {
                    return (tx, tz);
                }
            }
        }

        if is_air {
            (cx, cz)
        } else {
            self.terrain.find_nearest_footprint_passable(
                kind,
                cx,
                cz,
                kind.footprint_clearance_margin(),
                10,
            )
        }
    }

    /// Finds a clear unit spawn position strictly in front of a production building's doorway/bay.
    /// Matches `web/src/renderer/geometries.ts` + `sceneRenderer.ts` (`+X` door for `team != 1`,
    /// `-X` door for `team == 1`), fanning across `±Z` and outward in `door_dir` when busy.
    pub(super) fn find_building_door_spawn(
        &self,
        bkind: BuildingKind,
        bteam: u8,
        bx: f32,
        bz: f32,
        unit_kind: UnitKind,
        unit_team: u8,
    ) -> (f32, f32, f32) {
        let door_dir = if bteam == 1 { -1.0_f32 } else { 1.0_f32 };
        let door_heading = if bteam == 1 {
            std::f32::consts::PI
        } else {
            0.0_f32
        };
        let min_b = 2.5_f32;
        let max_x = self.terrain.width as f32 - 2.5;
        let max_z = self.terrain.height as f32 - 2.5;
        let my_r = unit_kind.radius();
        let is_air = unit_kind.is_air();

        let is_clear = |tx: f32, tz: f32| -> bool {
            if !is_air {
                let margin = unit_kind.footprint_clearance_margin();
                if !self
                    .terrain
                    .is_unit_footprint_passable(unit_kind, tx, tz, margin)
                    || !is_clear_of_building_aabbs_scan(&self.buildings, tx, tz, my_r + margin)
                {
                    return false;
                }
            }
            for ui in 0..self.units.len() {
                let f = self.units.flags[ui];
                if (f & UNIT_FLAG_ALIVE) == 0
                    || (f & (UNIT_FLAG_GARRISONED | UNIT_FLAG_DOCKED)) != 0
                {
                    continue;
                }
                let ok = UnitKind::from_u8(self.units.kind[ui]).unwrap_or(UnitKind::Infantry);
                if ok.is_air() != is_air {
                    continue;
                }
                let same_team = self.units.team[ui] == unit_team;
                let mult = if !same_team {
                    1.05
                } else if unit_kind == UnitKind::Tank && ok == UnitKind::Tank {
                    1.38
                } else {
                    1.40
                };
                let min_d = (my_r + ok.radius()) * mult;
                let d_sq =
                    (self.units.pos_x[ui] - tx).powi(2) + (self.units.pos_z[ui] - tz).powi(2);
                if d_sq < min_d * min_d {
                    return false;
                }
            }
            true
        };

        let (base_dist, depth_steps, lat_steps): (f32, &[f32], &[f32]) = match bkind {
            BuildingKind::Barracks => (2.85, &[0.0, 1.25, 2.5, 3.75], &[0.0, 1.2, -1.2, 2.4, -2.4]),
            BuildingKind::Factory => (4.15, &[0.0, 2.2, 4.4], &[0.0, 2.3, -2.3, 4.2, -4.2]),
            _ => (2.8, &[0.0, 2.0], &[0.0, 2.0, -2.0]),
        };

        for &d_off in depth_steps {
            let tx = (bx + door_dir * (base_dist + d_off)).clamp(min_b, max_x);
            for &z_off in lat_steps {
                let tz = (bz + z_off).clamp(min_b, max_z);
                if is_clear(tx, tz) {
                    return (tx, tz, door_heading);
                }
            }
        }

        let fallback_x = (bx + door_dir * base_dist).clamp(min_b, max_x);
        let (fx, fz) = self.find_clear_unit_spawn(unit_kind, unit_team, fallback_x, bz);
        (fx, fz, door_heading)
    }

    /// Spawns a unit at a clear, non-overlapping passable tile near `(x, z)`.
    pub fn spawn_match_unit(
        &mut self,
        kind: UnitKind,
        team: u8,
        owner: u8,
        x: f32,
        z: f32,
        heading: f32,
    ) -> u32 {
        let (px, pz) = self.find_clear_unit_spawn(kind, team, x, z);
        let ground_y = self.terrain.sample_height(px, pz);
        let py = if kind.is_air() {
            ground_y.max(0.0) + HELI_HOVER_ALTITUDE
        } else {
            ground_y
        };
        let id = self.alloc_entity_id();
        let rockets = if kind == UnitKind::Helicopter {
            HELI_MAX_ROCKETS
        } else {
            0
        };
        let extra_flags = if kind == UnitKind::Infantry
            && self.terrain.cell_at_world(px, pz) == TerrainCell::Forest
        {
            UNIT_FLAG_STEALTH
        } else {
            0
        };
        self.units.spawn(UnitSpawn {
            id,
            kind,
            team,
            owner,
            pos_x: px,
            pos_y: py,
            pos_z: pz,
            heading,
            target_x: px,
            target_z: pz,
            rocket_count: rockets,
            extra_flags,
            phase: ((id % 64) as f32) * 0.1,
        });
        if let Some(ps) = self.players.get_mut(owner as usize) {
            ps.unit_count = ps.unit_count.saturating_add(kind.supply_cost() as u16);
        }
        id
    }

    /// Spawns a building directly and registers its terrain footprint (pushing overlapping ground units clear).
    pub fn spawn_match_building(
        &mut self,
        kind: BuildingKind,
        team: u8,
        owner: u8,
        x: f32,
        z: f32,
        build_progress: f32,
    ) -> u32 {
        let y = self.terrain.sample_height(x, z);
        let id = self.alloc_entity_id();
        let (fx, fz) = kind.footprint();
        self.buildings
            .spawn(id, kind, team, owner, x, y, z, build_progress, 0);
        self.terrain.set_building_footprint(id, x, z, fx, fz, true);
        // Push any non-garrisoned ground units standing inside the newly claimed footprint clear
        for ui in 0..self.units.len() {
            let flags = self.units.flags[ui];
            if (flags & UNIT_FLAG_ALIVE) == 0
                || (flags & (UNIT_FLAG_GARRISONED | UNIT_FLAG_DOCKED)) != 0
            {
                continue;
            }
            let uk = UnitKind::from_u8(self.units.kind[ui]).unwrap_or(UnitKind::Infantry);
            if uk.is_air() {
                continue;
            }
            let ux = self.units.pos_x[ui];
            let uz = self.units.pos_z[ui];
            let margin = uk.footprint_clearance_margin();
            let clear = self.terrain.is_unit_footprint_passable(uk, ux, uz, margin)
                && is_clear_of_building_aabbs_scan(&self.buildings, ux, uz, uk.radius() + margin);
            if !clear {
                let (nx, nz) = self.find_footprint_clear_pos(uk, ux, uz, margin, 8);
                self.units.pos_x[ui] = nx;
                self.units.pos_z[ui] = nz;
                self.units.pos_y[ui] = self.terrain.sample_height(nx, nz);
                if (self.units.target_x[ui] - ux).abs() < 0.5
                    && (self.units.target_z[ui] - uz).abs() < 0.5
                {
                    self.units.target_x[ui] = nx;
                    self.units.target_z[ui] = nz;
                }
            }
        }
        if kind.is_production() {
            if let Some(ps) = self.players.get_mut(owner as usize) {
                ps.has_built_production = true;
            }
        }
        id
    }
}
