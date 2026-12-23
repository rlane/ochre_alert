//! A match that starts with two large armies which attack each other. It is what the benchmarks
//! run, since it is much more than any real match has.

use std::f32::consts::TAU;
use std::sync::Arc;

use crate::map_layout::standard_layout;
use crate::sim::World;
use crate::types::{BuildingKind, MapId, MatchConfig, PlayerCommand, Rng, UnitKind};

pub const DEFAULT_BATTLE_UNITS: usize = 2000;

const PLAYERS: u8 = 8;
/// Units are spread around their team's place, this far at most.
const ARMY_RADIUS: f32 = 46.0;
/// Where an army starts, on the way from its base to the middle of the map.
const ADVANCE: f32 = 0.45;

impl World {
    /// A 4v4 match on the standard Farmland with `unit_count` units, which all attack-move to the enemy's
    /// base. More than fit on the map are left out.
    pub fn new_battle(seed: u64, unit_count: usize) -> Self {
        let mut config = MatchConfig::symmetric(seed, PLAYERS, 2);
        config.layout = standard_layout(MapId::Farmland, 2, config.map_width).map(Arc::new);
        let mut world = Self::new_match(config);
        let mut rng = Rng::new(seed);
        let (width, height) = (world.terrain.width as f32, world.terrain.height as f32);
        let bases: Vec<(f32, f32)> = world
            .map_metadata
            .iter()
            .flat_map(|map| &map.spawn_regions)
            .map(|region| (region.center_x, region.center_z))
            .collect();

        for owner in 0..PLAYERS {
            world.spawn_base(owner);
        }

        let mut armies = vec![Vec::new(); PLAYERS as usize];
        for i in world.units.len()..unit_count {
            let owner = (i % PLAYERS as usize) as u8;
            let team = world.players[owner as usize].team_id;
            let kind = match (i / PLAYERS as usize) % 20 {
                0..=10 => UnitKind::Infantry,
                11..=16 => UnitKind::Tank,
                _ => UnitKind::Helicopter,
            };
            let (base_x, base_z) = bases[team as usize];
            let angle = rng.range_f32(0.0, TAU);
            let distance = rng.range_f32(0.0, 1.0).sqrt() * ARMY_RADIUS;
            let x = base_x + (width / 2.0 - base_x) * ADVANCE + angle.cos() * distance;
            let z = base_z + (height / 2.0 - base_z) * ADVANCE + angle.sin() * distance;
            let heading = (height / 2.0 - base_z).atan2(width / 2.0 - base_x);
            let id = world.spawn_match_unit(kind, team, owner, x, z, heading);
            armies[owner as usize].push(id);
        }

        world.refresh_spatial_and_fow();
        for (owner, unit_ids) in armies.into_iter().enumerate() {
            let team = world.players[owner].team_id;
            let (x, z) = bases[1 - team as usize];
            world.apply_player_command(PlayerCommand::AttackMove {
                player_id: owner as u8,
                unit_ids,
                x,
                z,
                shift_queue: false,
            });
        }
        world
    }

    /// The buildings that keep a player in the match, as close to their engineer as they fit.
    fn spawn_base(&mut self, owner: u8) {
        let team = self.players[owner as usize].team_id;
        let Some(engineer) = self.units.owner.iter().position(|&o| o == owner) else {
            return;
        };
        let (x, z) = (self.units.pos_x[engineer], self.units.pos_z[engineer]);
        for kind in [BuildingKind::Barracks, BuildingKind::Factory] {
            let place = (4..40)
                .flat_map(|distance| {
                    (0..16).map(move |i| {
                        let angle = i as f32 * TAU / 16.0;
                        let distance = distance as f32;
                        (
                            (x + angle.cos() * distance).round(),
                            (z + angle.sin() * distance).round(),
                        )
                    })
                })
                .find(|&(x, z)| self.can_place_building_at_for_team(kind, x, z, team));
            if let Some((x, z)) = place {
                self.spawn_match_building(kind, team, owner, x, z, 1.0);
                self.players[owner as usize].has_built_production = true;
            }
        }
    }
}
