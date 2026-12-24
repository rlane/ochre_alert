//! Time budgets.

use super::support::*;
use crate::types::UNIT_FLAG_FORTIFIED;
use crate::*;

#[test]
#[ignore = "measures wall-clock time; run with `cargo test --workspace -- --ignored --test-threads=1`"]
fn battle_of_2000_units_meets_20hz_budget() {
    let mut world = World::new_battle(7, DEFAULT_BATTLE_UNITS);
    world.step(); // Works out the flow fields for all orders at once.
    let start = std::time::Instant::now();
    let ticks = 60;
    for _ in 0..ticks {
        world.step();
    }
    let avg_ms = start.elapsed().as_secs_f64() * 1000.0 / ticks as f64;
    eprintln!(
        "[PERF battle units={}] avg={avg_ms:.2}ms",
        world.units.len()
    );
    assert!(
        avg_ms < 45.0,
        "2000-unit tick exceeded 45ms budget: avg={avg_ms:.2}ms"
    );
}

#[test]
#[ignore = "measures wall-clock time; run with `cargo test --workspace -- --ignored --test-threads=1`"]
fn bugreport_tick101985_dense_32p_384x384_cluster_tick_budget() {
    use std::time::Instant;

    // Realistic 32-player 384x384 late-game dense-cluster battle (~550 units, 120 densely
    // packed red fortified infantry in a 25x25 area under heavy blue armor/infantry/heli fire,
    // plus active flow-field orders across all 32 players and periodic building destruction).
    let cfg = MatchConfig::symmetric_sized(382429, 32, 2, 384, 384);
    let mut w = World::new_match(cfg);

    // Spawn 120 tightly packed Red fortified Infantry in a 25x25 battlefront zone
    let (cx, cz) = w
        .terrain
        .find_nearest_passable(UnitKind::Infantry, 220.0, 192.0, 32);
    let mut red_blob = Vec::with_capacity(120);
    for k in 0..120usize {
        let rx = (cx + ((k % 12) as f32 - 5.5) * 1.9).clamp(6.0, 378.0);
        let rz = (cz + ((k / 12) as f32 - 5.0) * 1.9).clamp(6.0, 378.0);
        let (px, pz) = w
            .terrain
            .find_nearest_passable(UnitKind::Infantry, rx, rz, 6);
        let owner = (1 + (k % 15) * 2) as u8; // Team 1 players
        let uid = w.spawn_match_unit(UnitKind::Infantry, 1, owner, px, pz, std::f32::consts::PI);
        if let Some(ui) = w.units.index_of(uid) {
            w.units.flags[ui] |= UNIT_FLAG_FORTIFIED;
        }
        red_blob.push(uid);
    }

    // Spawn 24 Blue Tanks, 40 Blue Infantry, 6 Blue Helicopters assaulting the red blob
    for k in 0..24usize {
        let rx = (cx - 26.0 - (k / 6) as f32 * 4.0).clamp(6.0, 378.0);
        let rz = (cz + ((k % 6) as f32 - 2.5) * 4.5).clamp(6.0, 378.0);
        let (px, pz) = w.terrain.find_nearest_passable(UnitKind::Tank, rx, rz, 10);
        let owner = ((k % 16) * 2) as u8;
        let uid = w.spawn_match_unit(UnitKind::Tank, 0, owner, px, pz, 0.0);
        w.apply_player_command(PlayerCommand::Move {
            player_id: owner,
            unit_ids: vec![uid],
            x: (cx - 10.0).clamp(6.0, 378.0),
            z: rz,
            shift_queue: false,
        });
    }
    for k in 0..40usize {
        let rx = (cx - 15.0 - (k / 10) as f32 * 2.2).clamp(6.0, 378.0);
        let rz = (cz + ((k % 10) as f32 - 4.5) * 2.2).clamp(6.0, 378.0);
        let (px, pz) = w
            .terrain
            .find_nearest_passable(UnitKind::Infantry, rx, rz, 8);
        let owner = ((k % 16) * 2) as u8;
        let uid = w.spawn_match_unit(UnitKind::Infantry, 0, owner, px, pz, 0.0);
        if k % 2 == 0 {
            if let Some(ui) = w.units.index_of(uid) {
                w.units.flags[ui] |= UNIT_FLAG_FORTIFIED;
            }
        }
    }
    for k in 0..6usize {
        let rx = (cx - 18.0).clamp(6.0, 378.0);
        let rz = (cz + (k as f32 - 2.5) * 5.0).clamp(6.0, 378.0);
        let owner = ((k % 16) * 2) as u8;
        w.spawn_match_unit(UnitKind::Helicopter, 0, owner, rx, rz, 0.0);
    }

    // Spawn ~330 more active units across both teams moving to distinct map buckets (total ~552 units)
    for k in 0..330usize {
        let team = (k & 1) as u8;
        let owner = (((k / 2) % 16) * 2 + (team as usize)) as u8;
        let base_x = if team == 0 {
            60.0 + ((k * 17) % 120) as f32
        } else {
            240.0 + ((k * 17) % 110) as f32
        };
        let base_z = 36.0 + ((k * 29) % 312) as f32;
        let kind = if k % 5 == 0 {
            UnitKind::Tank
        } else {
            UnitKind::Infantry
        };
        let (px, pz) = w.terrain.find_nearest_passable(kind, base_x, base_z, 10);
        let uid = w.spawn_match_unit(kind, team, owner, px, pz, 0.0);
        let gx = (60.0 + ((k * 43) % 260) as f32).clamp(10.0, 374.0);
        let gz = (40.0 + ((k * 61) % 300) as f32).clamp(10.0, 374.0);
        w.apply_player_command(PlayerCommand::Move {
            player_id: owner,
            unit_ids: vec![uid],
            x: gx,
            z: gz,
            shift_queue: false,
        });
    }
    // Spawn a couple sacrificial buildings to trigger obstacle_version invalidations mid-battle
    let mut temp_bldgs = Vec::new();
    for k in 0..3usize {
        let (bx, bz) =
            w.terrain
                .find_nearest_passable(UnitKind::Tank, 100.0 + k as f32 * 24.0, 100.0, 16);
        temp_bldgs.push(w.spawn_match_building(BuildingKind::Barracks, 0, 0, bx, bz, 1.0));
    }

    w.refresh_spatial_and_fow();
    // Warmup 5 ticks
    for _ in 0..5 {
        w.step();
    }

    let mut tick_ms_samples = Vec::with_capacity(60);
    for t in 0..60usize {
        // Destroy one building at tick 20 and tick 40 to measure obstacle-invalidation spike too!
        if t == 20 {
            if let Some(bi) = w.buildings.index_of(temp_bldgs[0]) {
                w.buildings.hp[bi] = 0.0;
            }
        } else if t == 40 {
            if let Some(bi) = w.buildings.index_of(temp_bldgs[1]) {
                w.buildings.hp[bi] = 0.0;
            }
        }
        let t0 = Instant::now();
        w.step();
        let ms = t0.elapsed().as_secs_f64() * 1000.0;
        tick_ms_samples.push(ms);
    }

    let mut sorted = tick_ms_samples.clone();
    sorted.sort_by(|a, b| a.total_cmp(b));
    let avg_ms = sorted.iter().sum::<f64>() / sorted.len() as f64;
    let p50_ms = sorted[sorted.len() / 2];
    let p95_ms = sorted[(sorted.len() * 95) / 100];
    let max_ms = *sorted.last().unwrap();
    eprintln!(
        "[PERF tick-101985 32p 384x384 units={}] avg={avg_ms:.2}ms p50={p50_ms:.2}ms p95={p95_ms:.2}ms max={max_ms:.2}ms",
        w.units.len()
    );
    assert!(
        avg_ms < 25.0,
        "32p 384x384 dense-cluster avg tick {avg_ms:.2}ms exceeded 25ms target (p95={p95_ms:.2}ms, max={max_ms:.2}ms)"
    );
}

#[test]
#[ignore = "measures wall-clock time; run with `cargo test --workspace -- --ignored --test-threads=1`"]
fn fow_update_with_16_smoke_clouds_is_fast() {
    let mut wp = new_open_arena();
    for k in 0..40 {
        let fx = 60.0 + ((k % 10) as f32) * 14.0;
        let fz = 80.0 + ((k / 10) as f32) * 18.0;
        wp.spawn_match_unit(UnitKind::Tank, 0, 0, fx, fz, 0.0);
        wp.spawn_match_unit(UnitKind::Infantry, 1, 1, fx + 4.0, fz + 60.0, 0.0);
    }
    for s in 0..16 {
        wp.smoke_clouds.push(SmokeCloud {
            x: 80.0 + ((s % 4) as f32) * 28.0,
            z: 90.0 + ((s / 4) as f32) * 24.0,
            radius: defaults().smoke.cloud_radius,
            remaining_sec: defaults().smoke.cloud_time,
            max_duration_sec: defaults().smoke.cloud_time,
        });
    }
    wp.spatial.rebuild(&wp.units, &wp.buildings, &wp.scrap);
    let t0 = std::time::Instant::now();
    for _ in 0..20 {
        wp.fow.update_with_smoke(
            &wp.vars,
            &wp.terrain,
            &wp.units,
            &wp.buildings,
            &wp.smoke_clouds,
        );
    }
    let avg_ms = t0.elapsed().as_secs_f64() * 1000.0 / 20.0;
    assert!(
        avg_ms < 25.0,
        "FoW update with 16 smoke clouds & 80 units should be fast (got {avg_ms:.2} ms/tick)"
    );
}
