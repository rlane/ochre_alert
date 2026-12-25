//! Test worlds and helpers shared by the other files.

use crate::*;

/// Creates a flat, open-ground 1v1 test arena (cleared of starting units/buildings)
/// so every RPS micro-duel measures pure DESIGN.md combat balance deterministically.
pub fn new_open_arena() -> World {
    let mut w = World::new_match(MatchConfig::on_proving_ground(2));
    w.units = UnitStore::with_capacity(64);
    w.buildings = BuildingStore::with_capacity(16);
    w.scrap = ScrapStore::with_capacity(32);
    w.projectiles = ProjectileStore::with_capacity(128);
    for ps in &mut w.players {
        ps.unit_count = 0;
        ps.has_built_production = false;
    }
    w.terrain.river_sdf.fill(32.0);
    w.terrain.bridges.clear();
    w.map_features = MapFeatures::default();
    for z in 60..200 {
        for x in 60..200 {
            let idx = w.terrain.index(x, z);
            w.terrain.cells[idx] = TerrainCell::Open as u8;
            w.terrain.heights[idx] = 1.0;
            w.terrain.building_occ[idx] = 0;
        }
    }
    w.fow = FowSystem::new(w.terrain.width, w.terrain.height, w.team_count);
    w.refresh_spatial_and_fow();
    w
}

/// For tests that need units to fire as soon as they have a target.
pub fn skip_reactions(w: &mut World) {
    w.vars.reaction.min_time = 0.0;
    w.vars.reaction.max_time = 0.0;
}

pub fn alive_count(w: &World, team: u8, kind: UnitKind) -> usize {
    (0..w.units.len())
        .filter(|&i| w.units.team[i] == team && w.units.kind[i] == kind as u8)
        .count()
}

pub fn dig_in(w: &mut World, uid: u32, ticks: usize) {
    w.apply_player_command(PlayerCommand::Fortify {
        player_id: 0,
        unit_ids: vec![uid],
        enable: Some(true),
        shift_queue: false,
    });
    for _ in 0..ticks {
        w.step();
    }
}

pub fn move_unit(w: &mut World, uid: u32, x: f32, z: f32, shift_queue: bool) {
    w.apply_player_command(PlayerCommand::Move {
        player_id: 0,
        unit_ids: vec![uid],
        x,
        z,
        shift_queue,
    });
}
