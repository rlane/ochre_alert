//! Plays a bot match on one map and reports how long each simulation step takes.
//!
//! usage: cargo run --release -p rts-ai --example bot_match -- <mapId> <teams> <players> <minutes> [size] [seed]

use std::time::Instant;

use rts_ai::{BotDifficulty, BotManager, BotProfile};
use rts_sim::sim::World;
use rts_sim::types::{BuildingKind, MapId, MatchConfig, MatchStatus};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [map, teams, players, minutes, rest @ ..] = args.as_slice() else {
        panic!("usage: bot_match <mapId> <teams> <players> <minutes> [size] [seed]");
    };
    let teams: u8 = teams.parse().expect("teams");
    let size = rest.first().map_or(256, |s| s.parse().expect("map size"));
    let seed = rest.get(1).map_or(7, |s| s.parse().expect("seed"));
    let mut config = MatchConfig::symmetric_sized(seed, players.parse().expect("players"), teams, size, size);
    config.map = MapId::from_id(map).expect("map ID");
    assert_eq!(config.map.id(), map, "unknown map id");
    let mut world = World::new_match(config);

    let profiles = BotProfile::ALL;
    // Seats a team apart share a profile, so both sides field the same bots
    let per_team = world.players.len().div_ceil(usize::from(teams));
    let slots: Vec<_> = world
        .players
        .iter()
        .enumerate()
        .map(|(i, p)| (p.player_id, p.team_id, true, profiles[i % per_team % profiles.len()]))
        .collect();
    let mut bots = BotManager::for_world_players_with_profiles(&slots, BotDifficulty::Normal, true);

    let civilians = |w: &World| {
        (0..w.buildings.len())
            .filter(|&i| BuildingKind::from_u8(w.buildings.kind[i]).is_some_and(|k| k.is_civilian()))
            .count()
    };
    println!("{map} {teams} teams {players} players, {} civilian buildings", civilians(&world));
    println!("minute  units  civilian   step ms: median   p99   max");
    for minute in 1..=minutes.parse::<u32>().expect("minutes") {
        let mut steps: Vec<f64> = Vec::with_capacity(1200);
        for _ in 0..1200 {
            bots.step_world(&mut world);
            let start = Instant::now();
            world.step();
            steps.push(start.elapsed().as_secs_f64() * 1000.0);
            if let MatchStatus::Victory { winning_team } = world.match_status {
                println!("team {winning_team} won in minute {minute}");
                return;
            }
        }
        steps.sort_by(f64::total_cmp);
        println!(
            "{minute:>6}  {:>5}  {:>8}  {:>15.2} {:>5.2} {:>5.2}",
            world.units.len(),
            civilians(&world),
            steps[600],
            steps[1187],
            steps[1199]
        );
    }
}
