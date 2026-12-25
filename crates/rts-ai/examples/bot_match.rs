//! Plays a bot match on one map and reports how long each simulation step takes, and how well
//! units get around: how much of the time those with somewhere to go stand still, and how often
//! per minute a unit on the ground is moved back where it came from.
//!
//! usage: cargo run --release -p rts-ai --example bot_match -- <mapId> <teams> <players> <minutes> [size] [seed]

use std::collections::HashMap;
use std::time::Instant;

use rts_ai::{BotDifficulty, BotManager, BotProfile};
use rts_sim::sim::World;
use rts_sim::types::{BuildingKind, MapId, MatchConfig, MatchStatus, UnitKind, UnitOrder};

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
    println!("minute  units  civilian   step ms: median   p99   max   jammed %  jitter");
    let mut tracks = HashMap::new();
    for minute in 1..=minutes.parse::<u32>().expect("minutes") {
        let mut steps: Vec<f64> = Vec::with_capacity(1200);
        let mut motion = Motion::default();
        for _ in 0..1200 {
            bots.step_world(&mut world);
            let start = Instant::now();
            world.step();
            steps.push(start.elapsed().as_secs_f64() * 1000.0);
            motion.watch(&world, &mut tracks);
            if let MatchStatus::Victory { winning_team } = world.match_status {
                println!("team {winning_team} won in minute {minute}");
                return;
            }
        }
        steps.sort_by(f64::total_cmp);
        println!(
            "{minute:>6}  {:>5}  {:>8}  {:>15.2} {:>5.2} {:>5.2}  {:>9.2} {:>7.2}",
            world.units.len(),
            civilians(&world),
            steps[600],
            steps[1187],
            steps[1199],
            100.0 * motion.jammed as f64 / motion.travelling.max(1) as f64,
            1200.0 * motion.reversals as f64 / motion.on_ground.max(1) as f64,
        );
    }
}

/// Unit-ticks in which something happened.
#[derive(Default)]
struct Motion {
    on_ground: u32,
    reversals: u32,
    /// With a move order that ends farther than 8 tiles away.
    travelling: u32,
    /// Those that got less than 0.4 tiles away within a second.
    jammed: u32,
}

/// Where a unit was in the last second, and which way it moved last.
#[derive(Default)]
struct Track {
    recent: Vec<(f32, f32)>,
    last_step: (f32, f32),
}

impl Motion {
    fn watch(&mut self, world: &World, tracks: &mut HashMap<u32, Track>) {
        let units = &world.units;
        for i in 0..units.len() {
            if units.kind[i] == UnitKind::Helicopter as u8 {
                continue;
            }
            self.on_ground += 1;
            let at = (units.pos_x[i], units.pos_z[i]);
            let track = tracks.entry(units.ids[i]).or_default();
            if let Some(&before) = track.recent.last() {
                let step = (at.0 - before.0, at.1 - before.1);
                let (a, b) = (step.0.hypot(step.1), track.last_step.0.hypot(track.last_step.1));
                if a > 0.015 {
                    let dot = step.0 * track.last_step.0 + step.1 * track.last_step.1;
                    self.reversals += u32::from(b > 0.015 && dot < -0.3 * a * b);
                    track.last_step = step;
                }
            }
            track.recent.push(at);
            let to_go = (units.target_x[i] - at.0).hypot(units.target_z[i] - at.1);
            let ordered = matches!(
                units.order_queue[i].front(),
                Some(UnitOrder::Move { .. } | UnitOrder::FormationSlot { .. })
            );
            if !ordered || to_go < 8.0 {
                track.recent.drain(..track.recent.len() - 1);
            } else if track.recent.len() > 20 {
                let from = track.recent.remove(0);
                self.travelling += 1;
                self.jammed += u32::from((at.0 - from.0).hypot(at.1 - from.1) < 0.4);
            }
        }
    }
}
