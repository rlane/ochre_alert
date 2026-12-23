//! Writes a paused, fully visible checkpoint of an authored map for `tools/playtest/map-shots.mjs`.
//! Matches only show a client what its team has explored, so a skirmish cannot be used for this.
//!
//! usage: map_scene <mapId> <teams> <out.oastate> [--size=256] [--seed=0] [--units] [--battle]
//!   --seed    picks a generated layout; 0 is the standard one
//!   --units   adds squads, garrisons, and helicopters above the first few buildings of each size
//!   --battle  sets every team's squad on a collision course at the most open spot of the map,
//!             leaves the match running, and prints that spot

use rts_sim::sim::World;
use rts_sim::types::{
    BuildingKind, MapId, MatchConfig, PlayerCommand, TerrainCell, UnitKind, NEUTRAL_ID,
};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [map, teams, out, rest @ ..] = args.as_slice() else {
        panic!("usage: map_scene <mapId> <teams> <out.oastate> [--size=256] [--units] [--battle]");
    };
    let teams: u8 = teams.parse().expect("team count");
    let size = rest
        .iter()
        .find_map(|a| a.strip_prefix("--size="))
        .map_or(256, |s| s.parse().expect("map size"));
    let seed = rest
        .iter()
        .find_map(|a| a.strip_prefix("--seed="))
        .map_or(0, |s| s.parse().expect("seed"));
    let mut config = MatchConfig::symmetric_sized(seed, teams, teams, size, size);
    config.map = MapId::from_id(map).expect("map ID");
    assert_eq!(config.map.id(), map, "unknown map id");
    let mut world = World::new_match(config);
    assert_eq!(
        world.map_metadata.as_ref().unwrap().map.id(),
        map,
        "no layout for these settings"
    );
    if rest.iter().any(|a| a == "--units") {
        add_units(&mut world);
    }
    if rest.iter().any(|a| a == "--battle") {
        add_battle(&mut world, teams);
    } else {
        world.local_team_id = NEUTRAL_ID; // Sees everything.
        world.paused = true;
    }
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

fn add_battle(world: &mut World, teams: u8) {
    let open_tiles = |cx: i32, cz: i32| {
        (-14..=14)
            .flat_map(|dz| (-14..=14).map(move |dx| (cx + dx, cz + dz)))
            .filter(|&(x, z)| world.terrain.cell_at(x as u32, z as u32) == TerrainCell::Open)
            .count()
    };
    let far = world.terrain.width as i32 - 20;
    let (x, z) = (20..=far)
        .step_by(6)
        .flat_map(|z| (20..=far).step_by(6).map(move |x| (x, z)))
        // Away from bases: a team that loses its first Engineer there has lost the match
        .filter(|&(x, z)| {
            (0..world.units.len()).all(|i| {
                (world.units.pos_x[i] - x as f32).hypot(world.units.pos_z[i] - z as f32) > 45.0
            })
        })
        .max_by_key(|&(x, z)| open_tiles(x, z))
        .expect("the map has open ground");
    println!("{x},{z}");
    for team in 0..teams {
        let angle = f32::from(team) / f32::from(teams) * std::f32::consts::TAU + 0.8;
        let (cos, sin) = (angle.cos(), angle.sin());
        // The viewer's team is twice as strong, so that it lives to see the aftermath
        let (tanks, infantry) = if team == 0 { (8, 16) } else { (4, 8) };
        let unit_ids = (0..tanks + infantry)
            .map(|k| {
                let (kind, slot, count, out, gap) = if k < tanks {
                    (UnitKind::Tank, k, tanks, 11.0, 3.0)
                } else {
                    (UnitKind::Infantry, k - tanks, infantry, 14.0, 1.3)
                };
                let side = (slot as f32 - (count - 1) as f32 * 0.5) * gap;
                let ux = x as f32 + cos * out - sin * side;
                let uz = z as f32 + sin * out + cos * side;
                world.spawn_match_unit(kind, team, team, ux, uz, angle + std::f32::consts::PI)
            })
            .collect();
        world.apply_player_command(PlayerCommand::AttackMove {
            player_id: team,
            unit_ids,
            x: x as f32,
            z: z as f32,
            shift_queue: false,
        });
    }
}
