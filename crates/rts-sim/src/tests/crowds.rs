//! How well crowds of units get past each other: a benchmark of jams, jitter and shoving.
//!
//! Everything is measured from where units actually are each tick, not from what steering says
//! about them, so a unit that "politely waits" forever counts as jammed.
//!
//! `cargo test -p rts-sim crowd_benchmark -- --nocapture` prints the table.

use super::support::new_open_arena;
use crate::types::{wrap_angle, UNIT_FLAG_FORTIFIED};
use crate::*;
use std::f32::consts::{FRAC_PI_2, PI};
use UnitKind::{Infantry, Tank};

/// Units that were given an order, and where they should end up.
struct Group {
    player_id: u8,
    ids: Vec<u32>,
    goal: (f32, f32),
    /// Being this close to the goal counts as having arrived.
    radius: f32,
}

struct Case {
    name: &'static str,
    world: World,
    groups: Vec<Group>,
    seconds: u32,
    limits: Limits,
}

/// The worst results that still pass.
#[derive(Clone, Copy)]
struct Limits {
    arrived_pct: f32,
    slowdown: f32,
    jammed_sec: f32,
    jitter: f32,
    shoved: f32,
}

#[derive(Debug, Default)]
struct Report {
    arrived_pct: f32,
    /// Time until arrival, relative to driving there in a straight line at full speed.
    slowdown: f32,
    /// Seconds per ordered unit spent hardly moving before it arrived.
    jammed_sec: f32,
    /// Times per unit and minute that a unit was moved back where it came from.
    jitter: f32,
    /// The same for turning back and forth.
    wiggle: f32,
    /// The farthest that a tank without orders was moved, in tiles.
    shoved: f32,
    /// Most pairs of units inside each other at once.
    overlaps: usize,
    /// Unit-ticks inside terrain or buildings.
    illegal: usize,
}

fn dist(a: (f32, f32), b: (f32, f32)) -> f32 {
    (a.0 - b.0).hypot(a.1 - b.1)
}

fn run(case: &mut Case) -> Report {
    let w = &mut case.world;
    w.refresh_spatial_and_fow();
    for g in &case.groups {
        w.apply_player_command(PlayerCommand::Move {
            player_id: g.player_id,
            unit_ids: g.ids.clone(),
            x: g.goal.0,
            z: g.goal.1,
            shift_queue: false,
        });
    }
    let n = w.units.len();
    let pos = |w: &World, i: usize| (w.units.pos_x[i], w.units.pos_z[i]);
    let group_of: Vec<Option<usize>> = (0..n)
        .map(|i| {
            let id = w.units.ids[i];
            case.groups.iter().position(|g| g.ids.contains(&id))
        })
        .collect();
    let start: Vec<_> = (0..n).map(|i| pos(w, i)).collect();
    let ticks = case.seconds * 20;
    let mut history = vec![start.clone()];
    let mut arrived_at = vec![None; n];
    let mut last_move = vec![(0.0_f32, 0.0_f32); n];
    let mut last_turn = vec![0.0_f32; n];
    let mut hull: Vec<f32> = w.units.hull_heading.clone();
    let mut r = Report::default();
    let (mut jammed, mut reversals, mut wiggles) = (0u32, 0u32, 0u32);

    for tick in 1..=ticks {
        w.step();
        assert_eq!(w.units.len(), n, "{}: nobody should die", case.name);
        let now: Vec<_> = (0..n).map(|i| pos(w, i)).collect();
        assert!(
            now.iter().all(|p| p.0.is_finite() && p.1.is_finite()),
            "{}: a unit is nowhere",
            case.name
        );
        let before = history.last().unwrap();
        let second_ago = &history[history.len().saturating_sub(20)];
        let mut overlaps = 0;
        for i in 0..n {
            let kind = UnitKind::from_u8(w.units.kind[i]).unwrap();
            let step = (now[i].0 - before[i].0, now[i].1 - before[i].1);
            let (a, b) = (step.0.hypot(step.1), last_move[i].0.hypot(last_move[i].1));
            if a > 0.015 {
                let dot = step.0 * last_move[i].0 + step.1 * last_move[i].1;
                reversals += u32::from(b > 0.015 && dot < -0.3 * a * b);
                last_move[i] = step;
            }
            let turn = wrap_angle(w.units.hull_heading[i] - hull[i]);
            if turn.abs() > 0.05 {
                wiggles += u32::from(turn * last_turn[i] < 0.0);
                last_turn[i] = turn;
            }
            hull[i] = w.units.hull_heading[i];

            if let Some(g) = group_of[i].map(|g| &case.groups[g]) {
                if arrived_at[i].is_none() {
                    if dist(now[i], g.goal) <= g.radius {
                        arrived_at[i] = Some(tick);
                    } else if tick >= 20 && dist(now[i], second_ago[i]) < 0.4 {
                        jammed += 1;
                    }
                }
            } else if kind == Tank {
                r.shoved = r.shoved.max(dist(now[i], start[i]));
            }
            for j in 0..i {
                let reach = kind.radius() + UnitKind::from_u8(w.units.kind[j]).unwrap().radius();
                overlaps += usize::from(dist(now[i], now[j]) < reach * 0.8);
            }
        }
        r.overlaps = r.overlaps.max(overlaps);
        let tel = w.compute_pathing_telemetry();
        r.illegal +=
            (tel.footprint_terrain_violations + tel.footprint_building_violations) as usize;
        history.push(now);
    }

    let ordered: Vec<usize> = (0..n).filter(|&i| group_of[i].is_some()).collect();
    let count = ordered.len() as f32;
    for &i in &ordered {
        let g = &case.groups[group_of[i].unwrap()];
        let kind = UnitKind::from_u8(w.units.kind[i]).unwrap();
        let ideal = (dist(start[i], g.goal) - g.radius).max(1.0) / w.vars.unit(kind).speed;
        let took = arrived_at[i].unwrap_or(ticks) as f32 * SIM_TICK_DT;
        r.slowdown += took / ideal / count;
        r.arrived_pct += 100.0 * f32::from(u8::from(arrived_at[i].is_some())) / count;
    }
    let unit_minutes = n as f32 * case.seconds as f32 / 60.0;
    r.jammed_sec = jammed as f32 * SIM_TICK_DT / count;
    r.jitter = reversals as f32 / unit_minutes;
    r.wiggle = wiggles as f32 / unit_minutes;
    r
}

/// Flat and empty, except for walls that the cases add.
fn arena() -> World {
    let mut w = new_open_arena();
    w.terrain.cells.fill(TerrainCell::Open as u8);
    w.terrain.heights.fill(1.0);
    w.terrain.building_occ.fill(0);
    w.players[0].unit_cap = 500;
    // Neither team has lost.
    w.spawn_match_building(BuildingKind::Barracks, 0, 0, 14.0, 242.0, 1.0);
    w.spawn_match_building(BuildingKind::Barracks, 1, 1, 242.0, 14.0, 1.0);
    w
}

fn block(w: &mut World, cell: TerrainCell, xs: (u32, u32), zs: (u32, u32)) {
    for z in zs.0..zs.1 {
        for x in xs.0..xs.1 {
            w.terrain.set_cell(x, z, cell, 1.0);
        }
    }
    w.flow_fields = pathfind::FlowFieldCache::new(w.terrain.width, w.terrain.height);
}

/// Moves a unit a little off its place. Armies in perfect rows meet in perfect symmetry, and
/// jam in ways that never happen in a match.
fn scatter(x: f32, z: f32) -> (f32, f32) {
    let noise = |n: f32| (n * 12.99 + 78.2).sin() * 0.12;
    (x + noise(x + z * 3.0), z + noise(z * 5.0 + x))
}

/// `cols` by `rows` units around `(x, z)`.
fn grid(
    w: &mut World,
    kind: UnitKind,
    (x, z): (f32, f32),
    (cols, rows): (u32, u32),
    spacing: f32,
    heading: f32,
) -> Vec<u32> {
    let mut ids = Vec::new();
    for r in 0..rows {
        for c in 0..cols {
            let at = |k: u32, n: u32| (k as f32 - (n - 1) as f32 * 0.5) * spacing;
            let (x, z) = scatter(x + at(c, cols), z + at(r, rows));
            ids.push(w.spawn_match_unit(kind, 0, 0, x, z, heading));
        }
    }
    ids
}

const DEFAULT_LIMITS: Limits = Limits {
    arrived_pct: 100.0,
    slowdown: 2.0,
    jammed_sec: 0.5,
    jitter: 12.0,
    shoved: f32::MAX,
};

/// Tanks and infantry drive through their own idle army.
fn through_idle_army() -> Case {
    let mut w = arena();
    grid(&mut w, Infantry, (128.0, 122.0), (14, 3), 1.6, 0.0);
    grid(&mut w, Tank, (128.0, 130.0), (9, 2), 3.2, 0.0);
    let mut ids = grid(&mut w, Tank, (128.0, 150.0), (4, 3), 3.2, -FRAC_PI_2);
    ids.extend(grid(
        &mut w,
        Infantry,
        (128.0, 142.0),
        (6, 2),
        1.6,
        -FRAC_PI_2,
    ));
    Case {
        name: "through_idle_army",
        world: w,
        groups: vec![Group {
            player_id: 0,
            ids,
            goal: (128.0, 95.0),
            radius: 10.0,
        }],
        seconds: 35,
        limits: DEFAULT_LIMITS,
    }
}

/// Two groups cross at a right angle.
fn crossing() -> Case {
    let mut w = arena();
    let mut a = grid(&mut w, Tank, (100.0, 128.0), (3, 4), 3.2, 0.0);
    a.extend(grid(&mut w, Infantry, (108.0, 128.0), (2, 6), 1.6, 0.0));
    let mut b = grid(&mut w, Tank, (128.0, 156.0), (4, 3), 3.2, -FRAC_PI_2);
    b.extend(grid(
        &mut w,
        Infantry,
        (128.0, 148.0),
        (6, 2),
        1.6,
        -FRAC_PI_2,
    ));
    Case {
        name: "crossing",
        world: w,
        groups: vec![
            Group {
                player_id: 0,
                ids: a,
                goal: (160.0, 128.0),
                radius: 10.0,
            },
            Group {
                player_id: 0,
                ids: b,
                goal: (128.0, 96.0),
                radius: 10.0,
            },
        ],
        seconds: 30,
        limits: DEFAULT_LIMITS,
    }
}

/// Two groups of tanks meet head-on in a corridor that is five tanks wide.
fn head_on_corridor() -> Case {
    let mut w = arena();
    block(&mut w, TerrainCell::Cliff, (100, 156), (100, 121));
    block(&mut w, TerrainCell::Cliff, (100, 156), (135, 156));
    let a = grid(&mut w, Tank, (90.0, 128.0), (3, 3), 3.2, 0.0);
    let b = grid(&mut w, Tank, (166.0, 128.0), (3, 3), 3.2, PI);
    Case {
        name: "head_on_corridor",
        world: w,
        groups: vec![
            Group {
                player_id: 0,
                ids: a,
                goal: (172.0, 128.0),
                radius: 11.0,
            },
            Group {
                player_id: 0,
                ids: b,
                goal: (84.0, 128.0),
                radius: 11.0,
            },
        ],
        seconds: 45,
        limits: DEFAULT_LIMITS,
    }
}

/// Forty tanks go over one bridge.
fn bridge_40_tanks() -> Case {
    let mut w = World::new_match(MatchConfig::on_proving_ground(2));
    w.units = UnitStore::with_capacity(64);
    w.players[0].unit_cap = 500;
    let mut ids = Vec::new();
    for k in 0..40 {
        let (along, across) = ((k / 5) as f32 * 3.0, ((k % 5) as f32 - 2.0) * 3.0);
        // The road runs from the south-west to the north-east.
        let (x, z) = (
            112.0 - along * 0.7 + across * 0.7,
            144.0 + along * 0.7 + across * 0.7,
        );
        ids.push(w.spawn_match_unit(Tank, 0, 0, x, z, -PI / 4.0));
    }
    Case {
        name: "bridge_40_tanks",
        world: w,
        groups: vec![Group {
            player_id: 0,
            ids,
            goal: (158.0, 98.0),
            radius: 16.0,
        }],
        seconds: 60,
        limits: Limits {
            slowdown: 3.0,
            ..DEFAULT_LIMITS
        },
    }
}

/// Tanks and infantry go through a base with narrow streets.
fn dense_base() -> Case {
    let mut w = arena();
    for row in 0..4 {
        for col in 0..5 {
            let x = 110.0 + col as f32 * 9.0 + (row % 2) as f32 * 4.0;
            let kind = if (row + col) % 2 == 0 {
                BuildingKind::Barracks
            } else {
                BuildingKind::Factory
            };
            w.spawn_match_building(kind, 0, 0, x, 112.0 + row as f32 * 9.0, 1.0);
        }
    }
    let mut ids = grid(&mut w, Tank, (128.0, 156.0), (6, 2), 3.2, -FRAC_PI_2);
    ids.extend(grid(
        &mut w,
        Infantry,
        (128.0, 162.0),
        (8, 2),
        1.6,
        -FRAC_PI_2,
    ));
    Case {
        name: "dense_base",
        world: w,
        groups: vec![Group {
            player_id: 0,
            ids,
            goal: (128.0, 92.0),
            radius: 11.0,
        }],
        seconds: 45,
        limits: DEFAULT_LIMITS,
    }
}

/// Tanks go past the ragged edge of a forest, and through gaps between single trees.
fn forest_edge() -> Case {
    let mut w = arena();
    let mut seed = 5u32;
    for z in 100..150 {
        for x in 100..160 {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let edge = 126 + (seed >> 28);
            let lone_tree = x % 6 == 0 && z % 6 == 0 && !(seed >> 20).is_multiple_of(3);
            if x < edge - 6 || lone_tree {
                w.terrain.set_cell(x, z, TerrainCell::Forest, 1.0);
            }
        }
    }
    let ids = grid(&mut w, Tank, (128.0, 164.0), (5, 3), 3.2, -FRAC_PI_2);
    Case {
        name: "forest_edge",
        world: w,
        groups: vec![Group {
            player_id: 0,
            ids,
            goal: (126.0, 86.0),
            radius: 10.0,
        }],
        seconds: 40,
        limits: DEFAULT_LIMITS,
    }
}

/// Infantry walks through parked tanks, which should not notice.
fn infantry_past_tanks() -> Case {
    let mut w = arena();
    grid(&mut w, Tank, (128.0, 128.0), (6, 2), 3.4, 0.0);
    let ids = grid(&mut w, Infantry, (128.0, 145.0), (10, 3), 1.4, -FRAC_PI_2);
    Case {
        name: "infantry_past_tanks",
        world: w,
        groups: vec![Group {
            player_id: 0,
            ids,
            goal: (128.0, 108.0),
            radius: 9.0,
        }],
        seconds: 25,
        limits: Limits {
            shoved: 0.01,
            ..DEFAULT_LIMITS
        },
    }
}

/// Infantry is sent to a spot where tanks are parked.
fn infantry_onto_tanks() -> Case {
    let mut w = arena();
    grid(&mut w, Tank, (128.0, 118.0), (3, 2), 3.0, 0.0);
    let ids = grid(&mut w, Infantry, (128.0, 140.0), (8, 4), 1.4, -FRAC_PI_2);
    Case {
        name: "infantry_onto_tanks",
        world: w,
        groups: vec![Group {
            player_id: 0,
            ids,
            goal: (128.0, 118.0),
            radius: 9.0,
        }],
        seconds: 20,
        limits: Limits {
            // Tanks let those out who got stuck between them.
            shoved: 2.0,
            ..DEFAULT_LIMITS
        },
    }
}

/// Sixty units of all kinds are sent to a single point, and should come to rest.
fn sixty_to_one_point() -> Case {
    let mut w = arena();
    let mut ids = grid(&mut w, Tank, (128.0, 150.0), (6, 4), 3.2, -FRAC_PI_2);
    ids.extend(grid(
        &mut w,
        Infantry,
        (128.0, 138.0),
        (12, 3),
        1.6,
        -FRAC_PI_2,
    ));
    Case {
        name: "sixty_to_one_point",
        world: w,
        groups: vec![Group {
            player_id: 0,
            ids,
            goal: (128.0, 108.0),
            radius: 15.0,
        }],
        seconds: 40,
        limits: DEFAULT_LIMITS,
    }
}

/// A long line of dug-in infantry, with the only way round far to the side.
fn long_dug_in_line() -> Case {
    let mut w = arena();
    block(&mut w, TerrainCell::Cliff, (70, 104), (124, 132));
    for id in grid(&mut w, Infantry, (124.0, 128.0), (24, 1), 1.7, FRAC_PI_2) {
        let ui = w.units.index_of(id).unwrap();
        w.units.flags[ui] |= UNIT_FLAG_FORTIFIED;
    }
    let mut ids = grid(&mut w, Tank, (112.0, 146.0), (4, 2), 3.2, -FRAC_PI_2);
    ids.extend(grid(
        &mut w,
        Infantry,
        (112.0, 140.0),
        (6, 2),
        1.6,
        -FRAC_PI_2,
    ));
    Case {
        name: "long_dug_in_line",
        world: w,
        groups: vec![Group {
            player_id: 0,
            ids,
            goal: (112.0, 108.0),
            radius: 9.0,
        }],
        seconds: 40,
        limits: Limits {
            slowdown: 2.5,
            jammed_sec: 0.8,
            ..DEFAULT_LIMITS
        },
    }
}

/// Forty tanks have to get through a wall with a narrow gap ahead and another one farther off.
fn two_gaps() -> Case {
    let mut w = arena();
    block(&mut w, TerrainCell::Cliff, (60, 125), (124, 130));
    block(&mut w, TerrainCell::Cliff, (130, 150), (124, 130));
    block(&mut w, TerrainCell::Cliff, (155, 200), (124, 130));
    let ids = grid(&mut w, Tank, (127.0, 150.0), (8, 5), 3.2, -FRAC_PI_2);
    Case {
        name: "two_gaps",
        world: w,
        groups: vec![Group {
            player_id: 0,
            ids,
            goal: (127.0, 96.0),
            radius: 14.0,
        }],
        seconds: 45,
        limits: Limits {
            slowdown: 2.5,
            ..DEFAULT_LIMITS
        },
    }
}

/// Two enemy columns of tanks meet on a bridge. None of them can be destroyed.
fn enemies_on_bridge() -> Case {
    let mut w = World::new_match(MatchConfig::on_proving_ground(2));
    w.units = UnitStore::with_capacity(64);
    let mut groups = Vec::new();
    for (player_id, sign) in [(0, 1.0), (1, -1.0)] {
        let mut ids = Vec::new();
        for k in 0..12 {
            let (along, across) = (20.0 + (k / 4) as f32 * 3.4, ((k % 4) as f32 - 1.5) * 3.0);
            let (x, z) = (
                128.0 + sign * (across - along) * 0.7,
                128.0 + sign * (across + along) * 0.7,
            );
            let (x, z) = scatter(x, z);
            let heading = if sign > 0.0 { -PI / 4.0 } else { PI * 0.75 };
            ids.push(w.spawn_match_unit(Tank, player_id, player_id, x, z, heading));
        }
        let goal = (128.0 + sign * 22.0, 128.0 - sign * 22.0);
        groups.push(Group {
            player_id,
            ids,
            goal,
            radius: 11.0,
        });
    }
    w.units.hp.fill(1e9);
    w.units.max_hp.fill(1e9);
    Case {
        name: "enemies_on_bridge",
        world: w,
        groups,
        seconds: 45,
        limits: Limits {
            slowdown: 3.0,
            ..DEFAULT_LIMITS
        },
    }
}

#[test]
fn crowd_benchmark() {
    let cases: [fn() -> Case; 12] = [
        through_idle_army,
        crossing,
        head_on_corridor,
        bridge_40_tanks,
        dense_base,
        forest_edge,
        infantry_past_tanks,
        infantry_onto_tanks,
        sixty_to_one_point,
        long_dug_in_line,
        two_gaps,
        enemies_on_bridge,
    ];
    let results: Vec<_> = std::thread::scope(|s| {
        let threads = cases.map(|make| {
            s.spawn(move || {
                let mut case = make();
                let report = run(&mut case);
                (case.name, case.limits, report)
            })
        });
        threads.into_iter().map(|t| t.join().unwrap()).collect()
    });

    println!(
        "\n{:<22}{:>9}{:>9}{:>9}{:>9}{:>9}{:>9}{:>9}{:>9}",
        "case",
        "arrived%",
        "slowdown",
        "jam s",
        "jitter",
        "wiggle",
        "shoved",
        "overlaps",
        "illegal"
    );
    let mut failures = Vec::new();
    for (name, limits, r) in &results {
        println!(
            "{name:<22}{:>9.1}{:>9.2}{:>9.2}{:>9.1}{:>9.1}{:>9.2}{:>9}{:>9}",
            r.arrived_pct,
            r.slowdown,
            r.jammed_sec,
            r.jitter,
            r.wiggle,
            r.shoved,
            r.overlaps,
            r.illegal
        );
        let ok = r.arrived_pct > limits.arrived_pct - 0.01
            && r.slowdown <= limits.slowdown
            && r.jammed_sec <= limits.jammed_sec
            && r.jitter <= limits.jitter
            && r.shoved <= limits.shoved
            && r.overlaps == 0
            && r.illegal == 0;
        if !ok {
            failures.push(*name);
        }
    }
    assert!(
        failures.is_empty(),
        "too slow, jammed or jittery: {failures:?}"
    );
}

#[test]
fn idle_units_step_aside_and_go_back() {
    let mut w = arena();
    let idle = grid(&mut w, Tank, (128.0, 128.0), (5, 1), 2.8, 0.7);
    let posts: Vec<_> = (0..w.units.len())
        .map(|i| (w.units.pos_x[i], w.units.pos_z[i]))
        .collect();
    let mover = w.spawn_match_unit(Tank, 0, 0, 128.0, 142.0, -FRAC_PI_2);
    w.refresh_spatial_and_fow();
    super::support::move_unit(&mut w, mover, 128.0, 110.0, false);
    let mut stepped_aside = 0.0_f32;
    for _ in 0..500 {
        w.step();
        for i in 0..idle.len() {
            stepped_aside = stepped_aside.max(dist((w.units.pos_x[i], w.units.pos_z[i]), posts[i]));
        }
    }
    let mover = w.units.index_of(mover).unwrap();
    assert!(w.units.pos_z[mover] < 112.0, "did not get through");
    assert!(stepped_aside > 0.8, "nobody made way");
    for (i, &post) in posts.iter().enumerate() {
        let off = dist((w.units.pos_x[i], w.units.pos_z[i]), post);
        assert!(off < 0.6, "tank {i} ended up {off} tiles from its post");
        assert!(
            wrap_angle(w.units.hull_heading[i] - 0.7).abs() < 0.1,
            "tank {i} faces elsewhere"
        );
    }
}

/// Replays seek by restoring checkpoints, so a restored match has to go on exactly like the
/// original, whatever the original's flow fields have been through.
#[test]
fn a_restored_checkpoint_goes_on_the_same() {
    let mut case = long_dug_in_line();
    let w = &mut case.world;
    w.refresh_spatial_and_fow();
    for (k, &id) in case.groups[0].ids.iter().enumerate() {
        let x = 90.0 + 9.0 * (k % 7) as f32;
        super::support::move_unit(w, id, x, 100.0 + 9.0 * (k / 7) as f32, false);
    }
    for checkpoint_after in [47, 25, 31] {
        for _ in 0..checkpoint_after {
            w.step();
        }
        let bytes = w.to_checkpoint_bytes().unwrap();
        let mut copy = World::from_checkpoint_bytes(&bytes).unwrap();
        for tick in 0..90 {
            w.step();
            copy.step();
            assert_eq!(w.units.pos_x, copy.units.pos_x, "after {tick} ticks");
            assert_eq!(w.units.pos_z, copy.units.pos_z, "after {tick} ticks");
        }
    }
}

#[test]
fn units_stop_at_allies_dug_in_around_their_goal() {
    let mut w = arena();
    for k in 0..8 {
        let (sin, cos) = (k as f32 * PI / 4.0).sin_cos();
        let id = w.spawn_match_unit(Tank, 0, 0, 128.0 + cos * 3.6, 128.0 + sin * 3.6, 0.0);
        let ui = w.units.index_of(id).unwrap();
        w.units.flags[ui] |= UNIT_FLAG_FORTIFIED;
    }
    let movers = grid(&mut w, Tank, (128.0, 146.0), (2, 1), 3.2, -FRAC_PI_2);
    w.refresh_spatial_and_fow();
    for &id in &movers {
        super::support::move_unit(&mut w, id, 128.0, 128.0, false);
    }
    for _ in 0..400 {
        w.step();
    }
    for &id in &movers {
        let ui = w.units.index_of(id).unwrap();
        assert!(w.units.order_queue[ui].is_empty(), "still trying");
        assert!(w.units.pos_z[ui] < 138.0, "stopped too early");
    }
}

#[test]
fn tanks_let_a_trapped_soldier_out() {
    let mut w = arena();
    for k in 0..7 {
        let (sin, cos) = (k as f32 * PI * 2.0 / 7.0).sin_cos();
        w.spawn_match_unit(Tank, 0, 0, 128.0 + cos * 3.1, 128.0 + sin * 3.1, 0.0);
    }
    let soldier = w.spawn_match_unit(Infantry, 0, 0, 128.0, 128.0, 0.0);
    w.refresh_spatial_and_fow();
    super::support::move_unit(&mut w, soldier, 150.0, 128.0, false);
    for _ in 0..260 {
        w.step();
    }
    let ui = w.units.index_of(soldier).unwrap();
    assert!(w.units.pos_x[ui] > 140.0, "still trapped");
}

#[test]
fn opposite_requests_to_make_way_cancel_out() {
    let mut w = arena();
    let ids = [(128.0, 128.0), (126.0, 126.5), (130.0, 129.5)]
        .map(|(x, z)| w.spawn_match_unit(Tank, 0, 0, x, z, 0.0));
    w.refresh_spatial_and_fow();
    let [asked, east, west] = ids.map(|id| w.units.index_of(id).unwrap());
    w.units.want_x[east] = 4.0;
    w.units.want_x[west] = -4.0;
    w.step();
    assert!(w.units.pos_x[asked].is_finite() && w.units.steer_x[asked].is_finite());
}
