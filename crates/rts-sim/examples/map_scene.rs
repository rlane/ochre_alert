//! Writes a paused, fully visible checkpoint of an authored map for `tools/playtest/map-shots.mjs`.
//! Matches only show a client what its team has explored, so a skirmish cannot be used for this.
//!
//! usage: map_scene <mapId> <teams> <out.oastate> [--units]
//!   --units  adds squads, garrisons, and helicopters above the first few buildings of each size

use rts_sim::sim::World;
use rts_sim::types::{BuildingKind, MapId, MatchConfig, PlayerCommand, UnitKind, NEUTRAL_ID};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [map, teams, out, rest @ ..] = args.as_slice() else {
        panic!("usage: map_scene <mapId> <teams> <out.oastate> [--units]");
    };
    let teams: u8 = teams.parse().expect("team count");
    let mut config = MatchConfig::symmetric(1, teams, teams);
    config.map = MapId::from_id(map);
    assert_eq!(config.map.id(), map, "unknown map id");
    let mut world = World::new_match(config);
    if rest.iter().any(|a| a == "--units") {
        add_units(&mut world);
    }
    world.local_team_id = NEUTRAL_ID; // Sees everything.
    world.paused = true;
    world.refresh_spatial_and_fow();
    let bytes = world.to_checkpoint_bytes().expect("encode checkpoint");
    std::fs::write(out, bytes).expect("write checkpoint");
}

fn add_units(world: &mut World) {
    let civilians: Vec<(u32, BuildingKind, f32, f32)> = (0..world.buildings.len())
        .filter_map(|i| {
            let kind = BuildingKind::from_u8(world.buildings.kind[i])?;
            let (x, z) = (world.buildings.pos_x[i], world.buildings.pos_z[i]);
            kind.is_civilian()
                .then_some((world.buildings.ids[i], kind, x, z))
        })
        .collect();
    let mut seen = [0u8; 8];
    for (building_id, kind, x, z) in civilians {
        let nth = seen[kind as usize];
        seen[kind as usize] += 1;
        if nth >= 4 {
            continue;
        }
        let team = nth % 2;
        let half = f32::from(kind.footprint().0) * 0.5;
        // Alternate: a garrison in one building, helicopters crossing the next
        if nth < 2 {
            let unit_ids = (0..5)
                .map(|k| {
                    let along = k as f32 - 2.0;
                    world.spawn_match_unit(
                        UnitKind::Infantry,
                        team,
                        team,
                        x + along,
                        z + half + 1.5,
                        0.0,
                    )
                })
                .collect();
            world.apply_player_command(PlayerCommand::Garrison {
                player_id: team,
                unit_ids,
                building_id,
                shift_queue: false,
            });
        } else {
            for k in 0..4 {
                let along = (k as f32 - 1.5) * 4.0;
                world.spawn_match_unit(UnitKind::Helicopter, team, team, x + along, z, 0.0);
            }
        }
        let (tank_x, tank_z) =
            world
                .terrain
                .find_nearest_passable(UnitKind::Tank, x - half - 3.0, z, 8);
        world.spawn_match_unit(UnitKind::Tank, team, team, tank_x, tank_z, 0.6);
    }
    for _ in 0..30 {
        world.step();
    }
}
