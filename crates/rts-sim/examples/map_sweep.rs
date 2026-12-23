//! Generates many maps and reports how often the generator fails, and why. Run it after every change to
//! `mapgen` or `map_check`.
//!
//! usage: map_sweep <seeds> [--from=N] [--only=farmland/3/256] [--drive] [--standard] [--dump=DIR] [--layouts]
//!   --drive     also sends 20 Tanks from base to base on every map
//!   --standard  measures the standard layouts instead
//!   --dump      writes each layout as JSON
//!   --reasons   prints why each failed attempt failed
//!   --layouts   prints the measurements of every layout

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use rts_sim::map_check::{self, MapReport};
use rts_sim::map_layout::{standard_layout, MapLayout};
use rts_sim::mapgen;
use rts_sim::sim::World;
use rts_sim::types::{MapId, MatchConfig, PlayerCommand, UnitKind};

#[derive(Default)]
struct Tally {
    maps: usize,
    first_try: usize,
    fallbacks: Vec<u64>,
    slowest_ms: u128,
    total_ms: u128,
    bytes: usize,
    stuck: Vec<u64>,
    reasons: BTreeMap<String, usize>,
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let flag = |name: &str| args.iter().any(|a| a == name);
    let value = |name: &str| args.iter().find_map(|a| a.strip_prefix(name));
    let seeds: u64 = args
        .first()
        .and_then(|a| a.parse().ok())
        .expect("usage: map_sweep <seeds> [options]");
    let from: u64 = value("--from=").map_or(1, |v| v.parse().expect("seed"));
    let only = value("--only=").unwrap_or("");
    let dump = value("--dump=");

    let mut jobs = Vec::new();
    for map in MapId::ALL.into_iter().filter(|m| !m.is_classic()) {
        for teams in [2u8, 3, 4] {
            for size in [192u32, 256, 320, 384] {
                if format!("{}/{teams}/{size}", map.id()).contains(only) {
                    jobs.extend((from..from + seeds).map(|seed| (map, teams, size, seed)));
                }
            }
        }
    }
    let tallies: Mutex<BTreeMap<String, Tally>> = Mutex::default();
    let next = AtomicUsize::new(0);
    std::thread::scope(|scope| {
        for _ in 0..std::thread::available_parallelism().map_or(4, |n| n.get()) {
            scope.spawn(|| {
                while let Some(&(map, teams, size, seed)) =
                    jobs.get(next.fetch_add(1, Ordering::Relaxed))
                {
                    let name = format!("{}/{teams}/{size}", map.id());
                    let start = Instant::now();
                    let mut reasons = Vec::new();
                    let layout = if flag("--standard") {
                        standard_layout(map, teams, size).unwrap()
                    } else {
                        let layout = mapgen::generate(map, seed, teams, size).unwrap();
                        // The failed attempts again, to learn why they failed
                        let failed = if layout.is_standard() {
                            mapgen::ATTEMPT_COUNT
                        } else {
                            usize::from(layout.attempt) - 1
                        };
                        for attempt in 1..=failed {
                            reasons
                                .extend(mapgen::try_attempt(map, seed, teams, size, attempt).err());
                        }
                        layout
                    };
                    let ms = start.elapsed().as_millis();
                    if flag("--layouts") || flag("--standard") {
                        match map_check::measure(&layout) {
                            Ok(r) => print_report(&name, seed, &r),
                            Err(e) => println!("{name} seed {seed}: {e}"),
                        }
                    }
                    if let Some(dir) = dump {
                        let path = format!("{dir}/{}-{teams}-{size}-{seed}.json", map.id());
                        std::fs::write(path, serde_json::to_string(&layout).unwrap()).unwrap();
                    }
                    let bytes = layout.encode();
                    assert_eq!(
                        MapLayout::decode(&bytes).as_ref(),
                        Ok(&layout),
                        "{name} seed {seed}"
                    );
                    let stuck = flag("--drive").then(|| drive(&layout)).flatten();
                    if let Some(problem) = &stuck {
                        println!("{name} seed {seed} attempt {}: {problem}", layout.attempt);
                    }
                    let mut tallies = tallies.lock().unwrap();
                    let t = tallies.entry(name).or_default();
                    t.maps += 1;
                    t.first_try += usize::from(layout.attempt == 1);
                    if layout.is_standard() {
                        t.fallbacks.push(seed);
                    }
                    t.stuck.extend(stuck.map(|_| seed));
                    t.slowest_ms = t.slowest_ms.max(ms);
                    t.total_ms += ms;
                    t.bytes = t.bytes.max(bytes.len());
                    for r in reasons {
                        if flag("--reasons") {
                            println!("{map:?} {teams} {size} seed {seed}: {r}");
                        }
                        let kind: String = r
                            .chars()
                            .filter(|c| !c.is_ascii_digit() && !"(.),".contains(*c))
                            .collect();
                        *t.reasons.entry(kind.trim().to_string()).or_default() += 1;
                    }
                }
            });
        }
    });
    let mut reasons: BTreeMap<String, usize> = BTreeMap::new();
    let (mut maps, mut fallbacks, mut stuck) = (0, 0, 0);
    for (name, t) in &*tallies.lock().unwrap() {
        println!(
            "{name:22} maps {} first try {}% fallback {:?} stuck {:?} ms avg {} max {} bytes {} {:?}",
            t.maps, t.first_try * 100 / t.maps, t.fallbacks, t.stuck, t.total_ms / t.maps as u128, t.slowest_ms, t.bytes, t.reasons
        );
        maps += t.maps;
        fallbacks += t.fallbacks.len();
        stuck += t.stuck.len();
        for (r, n) in &t.reasons {
            *reasons.entry(r.clone()).or_default() += n;
        }
    }
    println!("TOTAL {maps} maps, {fallbacks} fallbacks, {stuck} stuck columns; failed attempts: {reasons:?}");
}

fn print_report(name: &str, seed: u64, r: &MapReport) {
    println!(
        "{name:22} {seed:6} spread {:.3} derricks {:.3} sites {:5} enemy {:.2} detour {:.2} army {:.2} second {:.2} side {:5.1} open {:.2}",
        r.route_spread, r.derrick_spread, r.factory_sites, r.enemy_route, r.detour, r.army_detour, r.second_route,
        r.roads_side_by_side, r.open_share
    );
}

/// Sends 20 Tanks from the first base to the second. Returns what went wrong.
fn drive(layout: &MapLayout) -> Option<String> {
    let mut config =
        MatchConfig::symmetric_sized(1, layout.teams, layout.teams, layout.size, layout.size);
    config.map = layout.map;
    config.layout = Some(Arc::new(layout.clone()));
    let mut world = World::new_match(config);
    let bases = &world.map_metadata.as_ref().unwrap().spawn_regions;
    let (from, to) = (
        (bases[0].center_x, bases[0].center_z),
        (bases[1].center_x, bases[1].center_z),
    );
    let unit_ids: Vec<u32> = (0..20u8)
        .map(|i| {
            let (dx, dz) = (f32::from(i % 5) * 3.0 - 6.0, f32::from(i / 5) * 3.0 - 4.5);
            world.spawn_match_unit(UnitKind::Tank, 0, 0, from.0 + dx, from.1 + dz, 0.0)
        })
        .collect();
    world.apply_player_command(PlayerCommand::Move {
        player_id: 0,
        unit_ids: unit_ids.clone(),
        x: to.0,
        z: to.1,
        shift_queue: false,
    });
    let mut first = None;
    for tick in 1..=layout.size * 10 {
        world.step();
        let there = (0..world.units.len())
            .filter(|&i| unit_ids.contains(&world.units.ids[i]))
            .filter(|&i| (world.units.pos_x[i] - to.0).hypot(world.units.pos_z[i] - to.1) < 20.0)
            .count();
        if there > 0 {
            first.get_or_insert(tick);
        }
        if there == unit_ids.len() {
            let first = first.unwrap_or(tick);
            return (tick > first + 400)
                .then(|| format!("column took from tick {first} to {tick}"));
        }
    }
    let late: Vec<_> = (0..world.units.len())
        .filter(|&i| unit_ids.contains(&world.units.ids[i]))
        .map(|i| (world.units.pos_x[i].round(), world.units.pos_z[i].round()))
        .filter(|p| (p.0 - to.0).hypot(p.1 - to.1) >= 20.0)
        .collect();
    Some(format!(
        "column never arrived, first Tank at {first:?}, stuck at {late:?}"
    ))
}
