//! Tanks flattening the crops that they drive over, and which teams know about it.

use serde::{Deserialize, Serialize};

use crate::sim::World;
use crate::types::{
    TerrainCell, UnitKind, MAX_TEAMS, NEUTRAL_ID, UNIT_FLAG_ALIVE, UNIT_FLAG_DOCKED,
};

/// A Tank flattens the tiles whose centers are this close (tiles) to its own: as wide as it is.
const FLATTEN_DIST: f32 = UnitKind::Tank.radius();

/// The tiles of [`TerrainCell::FlattenedCrops`], as indices into `TerrainGrid::cells`.
///
/// Tracks through a field would give away tanks in the Fog of War, so teams learn of a flattened
/// tile only when they see it. Tiles are never removed, and new ones go to the end of the lists.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct FlattenedCrops {
    all: Vec<u32>,
    /// By team, in the order in which it saw them.
    known: Vec<Vec<u32>>,
    /// Tiles that some teams have yet to see (bit `t` = team `t`).
    unseen: Vec<(u32, u8)>,
}

impl FlattenedCrops {
    pub fn is_empty(&self) -> bool {
        self.all.is_empty()
    }

    /// The flattened tiles that `team` has seen. `NEUTRAL_ID` knows all.
    pub fn known_to(&self, team: u8) -> &[u32] {
        if team == NEUTRAL_ID {
            return &self.all;
        }
        self.known.get(usize::from(team)).map_or(&[], Vec::as_slice)
    }
}

impl World {
    /// Flattens the crops under all Tanks. Infantry there lose their cover on their next step.
    pub(super) fn flatten_crops_under_tanks(&mut self) {
        let teams = usize::from(self.team_count).clamp(1, MAX_TEAMS);
        let all_teams = u8::MAX >> (MAX_TEAMS - teams);
        for i in 0..self.units.len() {
            let flags = self.units.flags[i];
            if self.units.kind[i] != UnitKind::Tank as u8
                || (flags & UNIT_FLAG_ALIVE) == 0
                || (flags & UNIT_FLAG_DOCKED) != 0
            {
                continue;
            }
            let (x, z) = (self.units.pos_x[i], self.units.pos_z[i]);
            let (x0, z0) = self
                .terrain
                .tile_at_world(x - FLATTEN_DIST, z - FLATTEN_DIST);
            let (x1, z1) = self
                .terrain
                .tile_at_world(x + FLATTEN_DIST, z + FLATTEN_DIST);
            for iz in z0..=z1 {
                for ix in x0..=x1 {
                    let (dx, dz) = (ix as f32 + 0.5 - x, iz as f32 + 0.5 - z);
                    let tile = self.terrain.index(ix, iz);
                    if self.terrain.cells[tile] == TerrainCell::Crops as u8
                        && dx * dx + dz * dz <= FLATTEN_DIST * FLATTEN_DIST
                    {
                        self.terrain.cells[tile] = TerrainCell::FlattenedCrops as u8;
                        self.flattened_crops.all.push(tile as u32);
                        self.flattened_crops.unseen.push((tile as u32, all_teams));
                    }
                }
            }
        }
    }

    /// Tells each team about the flattened crops in its sight. Call after updating the Fog of War.
    pub(super) fn discover_flattened_crops(&mut self) {
        let FlattenedCrops { known, unseen, .. } = &mut self.flattened_crops;
        if unseen.is_empty() {
            return;
        }
        known.resize_with(MAX_TEAMS, Vec::new);
        let width = self.terrain.width;
        let fow = &self.fow;
        unseen.retain_mut(|(tile, teams)| {
            let (x, z) = ((*tile % width) as f32 + 0.5, (*tile / width) as f32 + 0.5);
            for (team, known) in known.iter_mut().enumerate() {
                if *teams & 1 << team != 0 && fow.is_live_visible(team as u8, x, z) {
                    *teams &= !(1 << team);
                    known.push(*tile);
                }
            }
            *teams != 0
        });
    }

    /// Writes the terrain cells as `team` knows them: crops that were flattened out of its sight
    /// still stand. `NEUTRAL_ID` knows everything.
    pub fn write_known_cells(&self, team: u8, out: &mut Vec<u8>) {
        out.clear();
        out.extend_from_slice(&self.terrain.cells);
        if team == NEUTRAL_ID {
            return;
        }
        for &(tile, teams) in &self.flattened_crops.unseen {
            if u32::from(teams) >> team.min(31) & 1 != 0 {
                out[tile as usize] = TerrainCell::Crops as u8;
            }
        }
    }
}
