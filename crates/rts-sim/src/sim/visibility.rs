//! What each team can see: fog of war, stealth and remembered buildings.

use crate::sim::World;
use crate::types::{
    is_pos_in_smoke, BuildingKind, SmokeCloud, BLDG_FLAG_ALIVE, BLDG_FLAG_RUINED, MAX_TEAMS,
    NEUTRAL_ID, UNIT_FLAG_ALIVE, UNIT_FLAG_DOCKED, UNIT_FLAG_GARRISONED, UNIT_FLAG_REVEALED,
    UNIT_FLAG_STEALTH,
};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Sticky last-seen state of a Civilian Building stored per team for Fog-of-War memory (#27).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct LastSeenCivState {
    pub team: u8,
    pub owner: u8,
    pub garrison_count: u8,
    pub ruined: bool,
}

impl World {
    /// Rebuilds spatial hash and refreshes per-team FoW immediately (used by scenarios & checkpoints).
    pub fn refresh_spatial_and_fow(&mut self) {
        self.spatial
            .rebuild(&self.units, &self.buildings, &self.scrap);
        // Scenarios edit the terrain before they call this.
        self.fow.forget_cache();
        self.fow.update_with_smoke(
            &self.vars,
            &self.terrain,
            &self.units,
            &self.buildings,
            &self.smoke_clouds,
        );
        self.update_last_seen_civilian_buildings();
        self.discover_flattened_crops();
        self.fow
            .sync_tile_grid(self.local_team_id, &mut self.terrain);
    }

    /// Returns a slice of all currently active battlefield smoke clouds (for `rts-server` & ABI snapshots).
    #[inline]
    pub fn active_smoke_clouds(&self) -> &[SmokeCloud] {
        &self.smoke_clouds
    }

    // -----------------------------------------------------------------------
    // Public Query API (for `rts-server`, `rts-ai`, `rts-soak`, `rts-wasm`)
    // -----------------------------------------------------------------------

    #[inline]
    pub fn team_fow_grid(&self, team: u8) -> Option<&[u8]> {
        self.fow.team_grid(team)
    }

    #[inline]
    pub fn fow_grid_dims(&self) -> (usize, usize) {
        (self.fow.fow_w, self.fow.fow_h)
    }

    #[inline]
    pub fn is_unit_visible_to_team(&self, unit_idx: usize, viewer_team: u8) -> bool {
        let flags = self.units.flags[unit_idx];
        if (flags & UNIT_FLAG_ALIVE) == 0 {
            return false;
        }
        if self.units.team[unit_idx] == viewer_team || viewer_team == NEUTRAL_ID {
            return true;
        }
        if (flags & UNIT_FLAG_DOCKED) != 0 {
            return false;
        }
        if !self.smoke_clouds.is_empty() {
            let ux = self.units.pos_x[unit_idx];
            let uz = self.units.pos_z[unit_idx];
            if is_pos_in_smoke(&self.smoke_clouds, ux, uz) {
                let close_r = self.vars.smoke.vision;
                let close_r_sq = close_r * close_r;
                let mut has_close_observer = false;
                self.spatial
                    .for_each_ground_unit(ux, uz, close_r + 0.5, |oi| {
                        if has_close_observer
                            || self.units.team[oi] != viewer_team
                            || (self.units.flags[oi] & UNIT_FLAG_ALIVE) == 0
                            || (self.units.flags[oi] & UNIT_FLAG_DOCKED) != 0
                        {
                            return;
                        }
                        let dx = self.units.pos_x[oi] - ux;
                        let dz = self.units.pos_z[oi] - uz;
                        if dx * dx + dz * dz <= close_r_sq {
                            has_close_observer = true;
                        }
                    });
                if !has_close_observer {
                    self.spatial.for_each_air_unit(ux, uz, close_r + 0.5, |oi| {
                        // Airborne helicopters cannot see into smoke, even directly overhead.
                        if has_close_observer
                            || self.units.is_airborne(oi)
                            || self.units.team[oi] != viewer_team
                            || (self.units.flags[oi] & UNIT_FLAG_ALIVE) == 0
                            || (self.units.flags[oi] & UNIT_FLAG_DOCKED) != 0
                        {
                            return;
                        }
                        let dx = self.units.pos_x[oi] - ux;
                        let dz = self.units.pos_z[oi] - uz;
                        if dx * dx + dz * dz <= close_r_sq {
                            has_close_observer = true;
                        }
                    });
                }
                if !has_close_observer {
                    self.spatial.for_each_building(ux, uz, close_r + 3.0, |bi| {
                        if has_close_observer
                            || self.buildings.team[bi] != viewer_team
                            || (self.buildings.flags[bi] & BLDG_FLAG_ALIVE) == 0
                        {
                            return;
                        }
                        let dx = self.buildings.pos_x[bi] - ux;
                        let dz = self.buildings.pos_z[bi] - uz;
                        if dx * dx + dz * dz <= close_r_sq {
                            has_close_observer = true;
                        }
                    });
                }
                if !has_close_observer {
                    return false;
                }
                if (flags & UNIT_FLAG_GARRISONED) != 0 {
                    return false;
                }
                let stealthed = (flags & UNIT_FLAG_STEALTH) != 0;
                return !(stealthed && (flags & UNIT_FLAG_REVEALED) == 0);
            }
        }
        self.fow
            .is_unit_visible_to_team(&self.units, unit_idx, viewer_team)
    }

    #[inline]
    pub fn is_scrap_visible_to_team(&self, scrap_idx: usize, viewer_team: u8) -> bool {
        self.fow
            .is_scrap_visible_to_team(&self.scrap, scrap_idx, viewer_team)
    }

    #[inline]
    pub fn is_building_visible_to_team(&self, bldg_idx: usize, viewer_team: u8) -> bool {
        if (self.buildings.flags[bldg_idx] & BLDG_FLAG_ALIVE) == 0 {
            return false;
        }
        if self.buildings.team[bldg_idx] == viewer_team || viewer_team == NEUTRAL_ID {
            return true;
        }
        if BuildingKind::from_u8(self.buildings.kind[bldg_idx]).is_some_and(BuildingKind::is_bridge)
        {
            return self.fow.is_bridge_explored(
                &self.terrain,
                viewer_team,
                self.buildings.look[bldg_idx] as usize,
                self.buildings.pos_x[bldg_idx],
                self.buildings.pos_z[bldg_idx],
            );
        }
        self.fow
            .is_building_visible_to_team(&self.buildings, bldg_idx, viewer_team)
    }

    /// Returns the occupant `(team_id, owner_id)` for a garrisoned civilian building, if any.
    #[inline]
    pub fn building_garrison_occupant(&self, bldg_idx: usize) -> Option<(u8, u8)> {
        let occupants = self.buildings.garrison_units.get(bldg_idx)?;
        for &uid in occupants {
            if let Some(ui) = self.units.index_of(uid) {
                return Some((self.units.team[ui], self.units.owner[ui]));
            }
        }
        None
    }

    /// Returns the sticky last-seen Civilian Building state for `viewer_team` and `building_id` (#27).
    #[inline]
    pub fn last_seen_civ_state(
        &self,
        viewer_team: u8,
        building_id: u32,
    ) -> Option<LastSeenCivState> {
        self.last_seen_civ
            .get(viewer_team as usize)
            .and_then(|map| map.get(&building_id).copied())
    }

    /// Updates each team's sticky last-seen Civilian Building memory whenever a Civilian Building
    /// lies inside that team's live Visible (non-FoW) vision (#27).
    pub fn update_last_seen_civilian_buildings(&mut self) {
        let teams_n = (self.team_count as usize).clamp(1, MAX_TEAMS);
        if self.last_seen_civ.len() < teams_n {
            self.last_seen_civ.resize_with(teams_n, HashMap::new);
        }
        for bi in 0..self.buildings.len() {
            if (self.buildings.flags[bi] & BLDG_FLAG_ALIVE) == 0 {
                continue;
            }
            let bkind =
                BuildingKind::from_u8(self.buildings.kind[bi]).unwrap_or(BuildingKind::Barracks);
            if !bkind.is_civilian() && !bkind.is_bridge() {
                continue;
            }
            let bid = self.buildings.ids[bi];
            let bx = self.buildings.pos_x[bi];
            let bz = self.buildings.pos_z[bi];
            let garr_count = self.buildings.garrison_count[bi];
            let ruined = (self.buildings.flags[bi] & BLDG_FLAG_RUINED) != 0;
            let (occ_team, occ_owner) = if garr_count > 0 {
                self.building_garrison_occupant(bi)
                    .unwrap_or((self.buildings.team[bi], self.buildings.owner[bi]))
            } else {
                (NEUTRAL_ID, NEUTRAL_ID)
            };
            let live_state = LastSeenCivState {
                team: occ_team,
                owner: occ_owner,
                garrison_count: garr_count,
                ruined,
            };
            for (t_idx, team_map) in self.last_seen_civ.iter_mut().enumerate().take(teams_n) {
                let team_id = t_idx as u8;
                let visible = if bkind.is_bridge() {
                    self.fow.is_bridge_live_visible(
                        &self.terrain,
                        team_id,
                        self.buildings.look[bi] as usize,
                        bx,
                        bz,
                    )
                } else {
                    let half_ext =
                        self.buildings.footprint_x[bi].max(self.buildings.footprint_z[bi]) as f32
                            * 0.5;
                    self.fow.is_building_live_visible(team_id, bx, bz, half_ext)
                };
                if occ_team == team_id || visible {
                    team_map.insert(bid, live_state);
                } else if let Some(prev) = team_map.get_mut(&bid) {
                    // If this team lost its own garrison and no longer has vision here, clear its
                    // stale friendly occupancy so the building shows as unoccupied in FoW without
                    // leaking whether an enemy has moved in.
                    if prev.team == team_id {
                        *prev = LastSeenCivState {
                            team: NEUTRAL_ID,
                            owner: NEUTRAL_ID,
                            garrison_count: 0,
                            ruined: prev.ruined,
                        };
                    }
                }
            }
        }
    }

    pub(super) fn step_stealth_and_fow(&mut self, dt: f32) {
        // Decay firing reveal timers and check close proximity stealth detection
        for i in 0..self.units.len() {
            let flags = self.units.flags[i];
            if (flags & UNIT_FLAG_ALIVE) == 0 {
                continue;
            }
            if self.units.reveal_timer[i] > 0.0 {
                self.units.reveal_timer[i] = (self.units.reveal_timer[i] - dt).max(0.0);
            }

            let is_stealth = (flags & UNIT_FLAG_STEALTH) != 0;
            if is_stealth {
                let px = self.units.pos_x[i];
                let pz = self.units.pos_z[i];
                let my_team = self.units.team[i];
                let (ground_r, air_r) = self.vars.stealth_search_radii(flags);
                let mut enemy_close = false;

                if ground_r > 0.0 {
                    self.spatial
                        .for_each_ground_unit(px, pz, ground_r + 0.5, |oi| {
                            if enemy_close || oi == i || self.units.team[oi] == my_team {
                                return;
                            }
                            let observer = crate::types::UnitKind::from_u8(self.units.kind[oi])
                                .unwrap_or(crate::types::UnitKind::Tank);
                            let det_r = self.vars.stealth_detect_radius_for(observer, flags);
                            let d_sq = (self.units.pos_x[oi] - px).powi(2)
                                + (self.units.pos_z[oi] - pz).powi(2);
                            if d_sq <= det_r * det_r {
                                enemy_close = true;
                            }
                        });
                }
                if !enemy_close && air_r > 0.0 {
                    let air_sq = air_r * air_r;
                    self.spatial.for_each_air_unit(px, pz, air_r + 0.5, |oi| {
                        if enemy_close || self.units.team[oi] == my_team {
                            return;
                        }
                        let d_sq = (self.units.pos_x[oi] - px).powi(2)
                            + (self.units.pos_z[oi] - pz).powi(2);
                        if d_sq <= air_sq {
                            enemy_close = true;
                        }
                    });
                }

                if enemy_close || self.units.reveal_timer[i] > 0.0 {
                    self.units.flags[i] |= UNIT_FLAG_REVEALED;
                } else {
                    self.units.flags[i] &= !UNIT_FLAG_REVEALED;
                }
            } else {
                self.units.flags[i] &= !UNIT_FLAG_REVEALED;
            }
        }

        // Decay active smoke clouds before FoW update so vision restores cleanly at exact expiration
        if !self.smoke_clouds.is_empty() {
            self.smoke_clouds.retain_mut(|c| {
                c.remaining_sec -= dt;
                c.remaining_sec > 1e-3
            });
        }

        // Parallel per-team FoW update (with smoke LoS blocking) + sticky last-seen Civilian Buildings (#27)
        self.fow.update_with_smoke(
            &self.vars,
            &self.terrain,
            &self.units,
            &self.buildings,
            &self.smoke_clouds,
        );
        if !self.headless {
            self.update_last_seen_civilian_buildings();
        }
        self.discover_flattened_crops();
        if !self.headless {
            self.fow
                .sync_tile_grid(self.local_team_id, &mut self.terrain);
        }
    }
}
