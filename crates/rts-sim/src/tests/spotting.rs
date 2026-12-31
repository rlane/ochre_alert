//! Tests for multi-spotter latency, error, capacity limits, bracketing, and smoke rules.

use super::support::*;
use crate::combat::acquire_and_plan_fire_detailed;
use crate::soa::BAZOOKA_STATE_BAZOOKA;
use crate::types::{UNIT_FLAG_BAZOOKA_MODE, UNIT_FLAG_FORTIFIED, UNIT_FLAG_HOLD_FIRE};
use crate::*;

#[test]
fn tank_and_bazooka_wait_for_spotter_call_in_delay_while_direct_sight_is_immediate() {
    // 1. Direct sight Tank (20t <= 30t vision): can plan immediately on tick 0.
    let mut wd = new_open_arena();
    let tank_d = wd.spawn_match_unit(UnitKind::Tank, 0, 0, 100.0, 128.0, 0.0);
    let _enemy_d = wd.spawn_match_unit(UnitKind::Tank, 1, 1, 120.0, 128.0, std::f32::consts::PI);
    wd.refresh_spatial_and_fow();
    let tdi = wd.units.index_of(tank_d).unwrap();
    let plan = acquire_and_plan_fire_detailed(
        &wd.vars,
        tdi,
        wd.tick,
        &wd.units,
        &wd.buildings,
        &wd.spatial,
        &wd.fow,
        &wd.spotting,
        Some(&wd.terrain),
        &wd.smoke_clouds,
        0,
        &mut Vec::new(),
    )
    .expect("Direct sight tank should acquire immediately");
    assert!(plan.direct_target_id != 0);
    assert!(plan.spotted_init.is_none());

    // 2. Spotted Tank (44t > 30t vision, < 60t range): no fire before deliver_tick, fires after.
    let mut ws = new_open_arena();
    let tank_s = ws.spawn_match_unit(UnitKind::Tank, 0, 0, 80.0, 128.0, 0.0);
    let scout = ws.spawn_match_unit(UnitKind::Infantry, 0, 0, 118.0, 134.0, 0.0);
    let enemy_s = ws.spawn_match_unit(UnitKind::Tank, 1, 1, 124.0, 128.0, std::f32::consts::PI);
    let si = ws.units.index_of(scout).unwrap();
    ws.units.flags[si] |= UNIT_FLAG_FORTIFIED | UNIT_FLAG_HOLD_FIRE;
    let ei = ws.units.index_of(enemy_s).unwrap();
    ws.units.weapon_cd[ei] = 999.0;
    ws.refresh_spatial_and_fow();

    // Step 1 tick: demand emitted and pending report queued, NOT delivered yet.
    ws.step();
    let tsi = ws.units.index_of(tank_s).unwrap();
    assert_eq!(ws.units.weapon_cd[tsi], 0.0);
    let track = ws
        .spotting
        .track(0, enemy_s)
        .expect("SpotTrack should be created on first tick");
    assert!(
        track.active.is_none(),
        "Initial report must wait for call-in delay"
    );
    let deliver_tick = track
        .pending
        .expect("Pending report must be in transit")
        .deliver_tick;
    assert!(deliver_tick > ws.tick);

    // Step until deliver_tick - 1: still no active report, tank hasn't fired.
    while ws.tick + 1 < deliver_tick {
        ws.step();
        let tsi = ws.units.index_of(tank_s).unwrap();
        assert_eq!(
            ws.units.weapon_cd[tsi], 0.0,
            "Tank must not fire before deliver_tick"
        );
    }

    // Step past deliver_tick: active report arrives and tank fires!
    let mut fired = false;
    for _ in 0..40 {
        ws.step();
        let tsi = ws.units.index_of(tank_s).unwrap();
        if ws.units.weapon_cd[tsi] > 0.0 {
            fired = true;
            break;
        }
    }
    assert!(fired, "Tank must fire once spotter report is delivered");
    assert!(ws.spotting.active_report(0, enemy_s).is_some());

    // 3. Spotted-only Bazooka (29.5t > 27t vision, < 31t range): must NOT use spotter reports.
    let mut wb = new_open_arena();
    let inf = wb.spawn_match_unit(UnitKind::Infantry, 0, 0, 80.0, 128.0, 0.0);
    let scout_b = wb.spawn_match_unit(UnitKind::Infantry, 0, 0, 106.0, 134.0, 0.0);
    let enemy_b = wb.spawn_match_unit(UnitKind::Tank, 1, 1, 109.5, 128.0, std::f32::consts::PI);
    let ii = wb.units.index_of(inf).unwrap();
    wb.units.flags[ii] |= UNIT_FLAG_FORTIFIED | UNIT_FLAG_BAZOOKA_MODE;
    wb.units.bazooka_state[ii] = BAZOOKA_STATE_BAZOOKA;
    let sbi = wb.units.index_of(scout_b).unwrap();
    wb.units.flags[sbi] |= UNIT_FLAG_FORTIFIED | UNIT_FLAG_HOLD_FIRE;
    let ebi = wb.units.index_of(enemy_b).unwrap();
    wb.units.weapon_cd[ebi] = 999.0;
    wb.refresh_spatial_and_fow();

    let mut saw_laser = false;
    for _ in 0..60 {
        wb.step();
        if !wb.fx.bazooka_lasers.is_empty() {
            saw_laser = true;
            break;
        }
    }
    assert!(
        !saw_laser,
        "Bazooka must NOT engage targets beyond direct sight via spotter reports"
    );
    assert!(
        wb.spotting.track(0, enemy_b).is_none(),
        "Bazooka must NOT create a spot track for indirect fire"
    );
}

#[test]
fn lone_spotter_caps_target_reports_and_multiple_spotters_cover_all() {
    let mut w = new_open_arena();
    let _tank = w.spawn_match_unit(UnitKind::Tank, 0, 0, 80.0, 128.0, 0.0);
    // Single open-ground Infantry spotter (C_t = 2).
    let scout = w.spawn_match_unit(UnitKind::Infantry, 0, 0, 118.0, 128.0, 0.0);
    let si = w.units.index_of(scout).unwrap();
    w.units.flags[si] |= UNIT_FLAG_HOLD_FIRE;

    // 15 enemy tanks all inside Tank range (42-46t) and spotter vision.
    let mut enemies = Vec::new();
    for k in 0..15 {
        let ex = 122.0 + (k % 3) as f32 * 1.5;
        let ez = 114.0 + (k as f32) * 2.0;
        let eid = w.spawn_match_unit(UnitKind::Tank, 1, 1, ex, ez, std::f32::consts::PI);
        let ei = w.units.index_of(eid).unwrap();
        w.units.weapon_cd[ei] = 999.0;
        enemies.push(eid);
    }
    w.refresh_spatial_and_fow();

    // Ensure the lone Tank only gets demands for visible enemies; run 40 ticks.
    for _ in 0..40 {
        w.step();
    }
    let assigned_lone = enemies
        .iter()
        .filter(|&&eid| {
            w.spotting
                .track(0, eid)
                .is_some_and(|t| !t.spotters.is_empty())
        })
        .count();
    let cap = w.vars.spotting.inf_targets as usize;
    assert_eq!(cap, 2);
    assert!(
        assigned_lone <= cap,
        "Lone open-ground Infantry must cover at most {cap} targets, covered {assigned_lone}"
    );
    assert_eq!(
        assigned_lone, cap,
        "Lone open-ground Infantry should fill its {cap} target slots"
    );

    // Add 4 more fortified Infantry spotters (4 * 3 = 12 + 2 = 14) -> total 14, or 5 -> 17 >= 15!
    for k in 0..5 {
        let sid = w.spawn_match_unit(UnitKind::Infantry, 0, 0, 118.0, 116.0 + k as f32 * 6.0, 0.0);
        let si = w.units.index_of(sid).unwrap();
        w.units.flags[si] |= UNIT_FLAG_FORTIFIED | UNIT_FLAG_HOLD_FIRE;
    }
    w.refresh_spatial_and_fow();
    for _ in 0..40 {
        w.step();
    }
    let assigned_multi = enemies
        .iter()
        .filter(|&&eid| {
            w.spotting
                .track(0, eid)
                .is_some_and(|t| !t.spotters.is_empty())
        })
        .count();
    assert_eq!(
        assigned_multi, 15,
        "Multiple spotters should cover all 15 enemy targets (got {assigned_multi})"
    );
}

#[test]
fn lone_spotter_caps_bracketing_for_seven_tanks_and_multi_spotters_scale_it() {
    let mut w = new_open_arena();
    let mut tanks = Vec::new();
    for k in 0..7 {
        let tid = w.spawn_match_unit(UnitKind::Tank, 0, 0, 80.0, 118.0 + k as f32 * 3.0, 0.0);
        tanks.push(tid);
    }
    // Single fortified Infantry spotter (C_b = 2).
    let scout = w.spawn_match_unit(UnitKind::Infantry, 0, 0, 118.0, 140.0, 0.0);
    let si = w.units.index_of(scout).unwrap();
    w.units.flags[si] |= UNIT_FLAG_FORTIFIED | UNIT_FLAG_HOLD_FIRE;
    let enemy = w.spawn_match_unit(UnitKind::Tank, 1, 1, 124.0, 127.0, std::f32::consts::PI);
    let ei = w.units.index_of(enemy).unwrap();
    w.units.hp[ei] = 50_000.0;
    w.units.max_hp[ei] = 50_000.0;
    w.units.weapon_cd[ei] = 999.0;
    w.refresh_spatial_and_fow();

    // Run long enough for initial report + several volleys.
    for _ in 0..160 {
        let ei = w.units.index_of(enemy).unwrap();
        w.units.hp[ei] = 50_000.0;
        w.step();
    }
    let linked_lone = tanks
        .iter()
        .filter(|&&tid| {
            let ti = w.units.index_of(tid).unwrap();
            w.units.bracket_spotter_id[ti] != 0
        })
        .count();
    let bracketed_lone = tanks
        .iter()
        .filter(|&&tid| {
            let ti = w.units.index_of(tid).unwrap();
            w.units.bracket_steps[ti] > 0
        })
        .count();
    let cb = w.vars.spotting.fortified_inf_brackets as usize;
    assert_eq!(cb, 2);
    assert!(
        linked_lone <= cb,
        "Lone fortified Infantry must bracket at most {cb} tanks, linked {linked_lone}"
    );
    assert!(
        bracketed_lone > 0 && bracketed_lone <= cb,
        "Paired tanks should bracket down while unpaired stay at 0 (got {bracketed_lone})"
    );

    // Add 3 more fortified Infantry spotters (total C_b = 8 >= 7) -> all 7 tanks get paired!
    for k in 0..3 {
        let sid = w.spawn_match_unit(UnitKind::Infantry, 0, 0, 118.0, 114.0 + k as f32 * 4.0, 0.0);
        let si = w.units.index_of(sid).unwrap();
        w.units.flags[si] |= UNIT_FLAG_FORTIFIED | UNIT_FLAG_HOLD_FIRE;
    }
    w.refresh_spatial_and_fow();
    for _ in 0..120 {
        let ei = w.units.index_of(enemy).unwrap();
        w.units.hp[ei] = 50_000.0;
        w.step();
    }
    let linked_multi = tanks
        .iter()
        .filter(|&&tid| {
            let ti = w.units.index_of(tid).unwrap();
            w.units.bracket_spotter_id[ti] != 0
        })
        .count();
    assert_eq!(
        linked_multi, 7,
        "4 fortified Infantry spotters should link all 7 tanks (got {linked_multi})"
    );
}

#[test]
fn flanking_multi_spotters_beat_single_and_colocated_spotters() {
    let run_case = |spotter_positions: &[(f32, f32)]| -> f32 {
        let mut w = new_open_arena();
        let _tank = w.spawn_match_unit(UnitKind::Tank, 0, 0, 80.0, 128.0, 0.0);
        let enemy = w.spawn_match_unit(UnitKind::Tank, 1, 1, 124.0, 128.0, std::f32::consts::PI);
        let ei = w.units.index_of(enemy).unwrap();
        w.units.weapon_cd[ei] = 999.0;
        for &(sx, sz) in spotter_positions {
            let sid = w.spawn_match_unit(UnitKind::Infantry, 0, 0, sx, sz, 0.0);
            let si = w.units.index_of(sid).unwrap();
            w.units.flags[si] |= UNIT_FLAG_FORTIFIED | UNIT_FLAG_HOLD_FIRE;
        }
        w.refresh_spatial_and_fow();
        for _ in 0..60 {
            w.step();
        }
        w.spotting
            .active_report(0, enemy)
            .expect("Active report expected")
            .error_radius
    };

    let err_single = run_case(&[(110.0, 128.0)]);
    let err_colocated = run_case(&[(110.0, 128.0), (110.0, 129.0)]);
    let err_flanking = run_case(&[(110.0, 128.0), (124.0, 142.0)]);

    assert!(
        err_colocated < err_single,
        "Two spotters should fuse to smaller error than one ({err_colocated:.3} vs {err_single:.3})"
    );
    assert!(
        err_flanking < err_colocated,
        "90-degree flanking spotters should triangulate better than co-located ({err_flanking:.3} vs {err_colocated:.3})"
    );
}

#[test]
fn bracketing_resets_when_target_or_shooter_moves() {
    let mut w = new_open_arena();
    let tank = w.spawn_match_unit(UnitKind::Tank, 0, 0, 80.0, 128.0, 0.0);
    let scout = w.spawn_match_unit(UnitKind::Infantry, 0, 0, 118.0, 134.0, 0.0);
    let si = w.units.index_of(scout).unwrap();
    w.units.flags[si] |= UNIT_FLAG_FORTIFIED | UNIT_FLAG_HOLD_FIRE;
    let enemy = w.spawn_match_unit(UnitKind::Tank, 1, 1, 124.0, 128.0, std::f32::consts::PI);
    let ei = w.units.index_of(enemy).unwrap();
    w.units.hp[ei] = 50_000.0;
    w.units.max_hp[ei] = 50_000.0;
    w.units.weapon_cd[ei] = 999.0;
    w.refresh_spatial_and_fow();

    for _ in 0..160 {
        let ei = w.units.index_of(enemy).unwrap();
        w.units.hp[ei] = 50_000.0;
        w.step();
    }
    let ti = w.units.index_of(tank).unwrap();
    assert!(
        w.units.bracket_steps[ti] > 0,
        "Stationary tank should accumulate bracket steps"
    );

    // Move enemy > bracket_reset_dist (4.5t) -> bracketing resets to 0.
    let ei = w.units.index_of(enemy).unwrap();
    w.units.pos_z[ei] += 6.0;
    w.step();
    let ti = w.units.index_of(tank).unwrap();
    assert_eq!(
        w.units.bracket_steps[ti], 0,
        "Target displacement > 4.5t must reset bracketing"
    );

    // Re-accumulate bracketing, then move shooter > shooter_move_reset_dist (3.0t).
    for _ in 0..160 {
        let ei = w.units.index_of(enemy).unwrap();
        w.units.hp[ei] = 50_000.0;
        w.step();
    }
    let ti = w.units.index_of(tank).unwrap();
    assert!(
        w.units.bracket_steps[ti] > 0,
        "Stationary tank should re-accumulate bracket steps after target stopped"
    );
    w.units.pos_z[ti] += 4.5;
    w.step();
    let ti = w.units.index_of(tank).unwrap();
    assert_eq!(
        w.units.bracket_steps[ti], 0,
        "Shooter displacement > 3.0t must reset bracketing"
    );
}

#[test]
fn infantry_rifles_and_bazookas_never_use_spotting_even_in_smoke() {
    let mut w = new_open_arena();
    // Put a Rifle infantry and a Bazooka infantry inside smoke, with an external scout seeing
    // an enemy Tank (20t) and enemy Infantry (12t) outside smoke.
    let rifle = w.spawn_match_unit(UnitKind::Infantry, 0, 0, 100.0, 128.0, 0.0);
    let baz = w.spawn_match_unit(UnitKind::Infantry, 0, 0, 100.0, 130.0, 0.0);
    let bi = w.units.index_of(baz).unwrap();
    w.units.flags[bi] |= UNIT_FLAG_FORTIFIED | UNIT_FLAG_BAZOOKA_MODE;
    w.units.bazooka_state[bi] = BAZOOKA_STATE_BAZOOKA;

    let scout = w.spawn_match_unit(UnitKind::Infantry, 0, 0, 118.0, 140.0, 0.0);
    let si = w.units.index_of(scout).unwrap();
    w.units.flags[si] |= UNIT_FLAG_FORTIFIED | UNIT_FLAG_HOLD_FIRE;

    let enemy_inf =
        w.spawn_match_unit(UnitKind::Infantry, 1, 1, 112.0, 128.0, std::f32::consts::PI);
    let enemy_tank = w.spawn_match_unit(UnitKind::Tank, 1, 1, 120.0, 130.0, std::f32::consts::PI);
    for eid in [enemy_inf, enemy_tank] {
        let ei = w.units.index_of(eid).unwrap();
        w.units.flags[ei] |= UNIT_FLAG_HOLD_FIRE;
    }

    w.smoke_clouds.push(SmokeCloud {
        x: 100.0,
        z: 129.0,
        radius: defaults().smoke.cloud_radius,
        remaining_sec: defaults().smoke.cloud_time,
        max_duration_sec: defaults().smoke.cloud_time,
    });
    w.refresh_spatial_and_fow();

    let mut baz_fired = false;
    let mut rifle_fired = false;
    for _ in 0..100 {
        w.step();
        let ri = w.units.index_of(rifle).unwrap();
        let bi = w.units.index_of(baz).unwrap();
        if w.units.weapon_cd[ri] > 0.0 {
            rifle_fired = true;
        }
        if w.units.secondary_cd[bi] > 0.0 {
            baz_fired = true;
        }
    }
    assert!(
        !rifle_fired,
        "Rifle infantry inside smoke must NOT shoot spotted targets > 3.5t"
    );
    assert!(
        !baz_fired,
        "Bazooka infantry inside smoke must NOT shoot spotted tanks > 3.5t"
    );
}

#[test]
fn airborne_helicopter_ignores_own_and_intervening_smoke_but_cannot_shoot_into_smoke() {
    let mut w = new_open_arena();
    let heli = w.spawn_match_unit(UnitKind::Helicopter, 0, 0, 100.0, 128.0, 0.0);
    // Enemy A outside smoke beyond intervening cloud (120, 128).
    let enemy_open = w.spawn_match_unit(UnitKind::Tank, 1, 1, 120.0, 128.0, std::f32::consts::PI);
    // Enemy B inside smoke directly underneath helicopter (100, 128).
    let enemy_in_smoke =
        w.spawn_match_unit(UnitKind::Infantry, 1, 1, 101.0, 128.0, std::f32::consts::PI);
    for eid in [enemy_open, enemy_in_smoke] {
        let ei = w.units.index_of(eid).unwrap();
        w.units.flags[ei] |= UNIT_FLAG_HOLD_FIRE;
    }

    // Smoke cloud #1 covers the helicopter AND enemy_in_smoke.
    w.smoke_clouds.push(SmokeCloud {
        x: 100.0,
        z: 128.0,
        radius: defaults().smoke.cloud_radius,
        remaining_sec: defaults().smoke.cloud_time,
        max_duration_sec: defaults().smoke.cloud_time,
    });
    // Smoke cloud #2 lies directly between helicopter and enemy_open.
    w.smoke_clouds.push(SmokeCloud {
        x: 110.0,
        z: 128.0,
        radius: defaults().smoke.cloud_radius,
        remaining_sec: defaults().smoke.cloud_time,
        max_duration_sec: defaults().smoke.cloud_time,
    });
    w.refresh_spatial_and_fow();

    let hi = w.units.index_of(heli).unwrap();
    let eoi = w.units.index_of(enemy_open).unwrap();
    let esi = w.units.index_of(enemy_in_smoke).unwrap();

    // FoW: airborne heli sees enemy_open past own & intervening smoke, does NOT see enemy_in_smoke!
    assert_eq!(w.fow.state_at(0, 120.0, 128.0), FowState::Visible);
    assert!(w.is_unit_visible_to_team(eoi, 0));
    assert_ne!(w.fow.state_at(0, 101.0, 128.0), FowState::Visible);
    assert!(!w.is_unit_visible_to_team(esi, 0));

    // Combat: airborne heli CAN shoot enemy_open directly (no spotting delay), CANNOT shoot enemy_in_smoke even forced!
    let plan_open = acquire_and_plan_fire_detailed(
        &w.vars,
        hi,
        w.tick,
        &w.units,
        &w.buildings,
        &w.spatial,
        &w.fow,
        &w.spotting,
        Some(&w.terrain),
        &w.smoke_clouds,
        enemy_open,
        &mut Vec::new(),
    );
    assert!(plan_open.is_some() && plan_open.unwrap().direct_target_id == enemy_open);

    // Set HoldFire on heli so forced AttackEntity(enemy_in_smoke) cannot fall back to enemy_open.
    w.units.flags[hi] |= UNIT_FLAG_HOLD_FIRE;
    let plan_in_smoke = acquire_and_plan_fire_detailed(
        &w.vars,
        hi,
        w.tick,
        &w.units,
        &w.buildings,
        &w.spatial,
        &w.fow,
        &w.spotting,
        Some(&w.terrain),
        &w.smoke_clouds,
        enemy_in_smoke,
        &mut Vec::new(),
    );
    assert!(
        plan_in_smoke.is_none(),
        "Airborne helicopter must NOT shoot target inside smoke even directly overhead"
    );
}

#[test]
fn moving_and_reversing_target_evades_spotted_fire_and_direct_beats_spotted() {
    let measure_damage = |dist: f32, moving: bool, with_spotter: bool| -> f32 {
        let mut w = new_open_arena();
        let _tank = w.spawn_match_unit(UnitKind::Tank, 0, 0, 80.0, 128.0, 0.0);
        if with_spotter {
            let scout = w.spawn_match_unit(UnitKind::Infantry, 0, 0, 80.0 + dist - 8.0, 140.0, 0.0);
            let si = w.units.index_of(scout).unwrap();
            w.units.flags[si] |= UNIT_FLAG_FORTIFIED | UNIT_FLAG_HOLD_FIRE;
        }
        let enemy = w.spawn_match_unit(
            UnitKind::Tank,
            1,
            1,
            80.0 + dist,
            128.0,
            std::f32::consts::FRAC_PI_2,
        );
        let ei = w.units.index_of(enemy).unwrap();
        w.units.weapon_cd[ei] = 999.0;
        w.units.hp[ei] = 50_000.0;
        w.units.max_hp[ei] = 50_000.0;
        w.refresh_spatial_and_fow();

        let mut total_dmg = 0.0_f32;
        for step_idx in 0..400u32 {
            if moving && step_idx % 25 == 0 {
                let target_z = if (step_idx / 25) % 2 == 0 {
                    142.0
                } else {
                    114.0
                };
                w.apply_player_command(PlayerCommand::Move {
                    player_id: 1,
                    unit_ids: vec![enemy],
                    x: 80.0 + dist,
                    z: target_z,
                    shift_queue: false,
                });
            }
            let ei = w.units.index_of(enemy).unwrap();
            w.units.weapon_cd[ei] = 999.0;
            w.units.hp[ei] = 50_000.0;
            w.step();
            let ei = w.units.index_of(enemy).unwrap();
            total_dmg += (50_000.0 - w.units.hp[ei]).max(0.0);
        }
        total_dmg
    };

    let direct_dmg = measure_damage(25.0, false, false);
    let spotted_static_dmg = measure_damage(45.0, false, true);
    let spotted_moving_dmg = measure_damage(45.0, true, true);

    assert!(
        direct_dmg > spotted_static_dmg,
        "Direct sight at 25t ({direct_dmg:.1}) must deal more damage than spotted 45t ({spotted_static_dmg:.1})"
    );
    assert!(
        spotted_static_dmg > spotted_moving_dmg,
        "Stationary target at 45t ({spotted_static_dmg:.1}) must take more damage than moving/reversing target ({spotted_moving_dmg:.1})"
    );
}

#[test]
fn checkpoint_roundtrip_preserves_spotting_state_and_digests() {
    let mut w = new_open_arena();
    let _tank = w.spawn_match_unit(UnitKind::Tank, 0, 0, 80.0, 128.0, 0.0);
    let scout = w.spawn_match_unit(UnitKind::Infantry, 0, 0, 118.0, 134.0, 0.0);
    let si = w.units.index_of(scout).unwrap();
    w.units.flags[si] |= UNIT_FLAG_FORTIFIED | UNIT_FLAG_HOLD_FIRE;
    let enemy = w.spawn_match_unit(UnitKind::Tank, 1, 1, 124.0, 128.0, std::f32::consts::PI);
    let ei = w.units.index_of(enemy).unwrap();
    w.units.hp[ei] = 50_000.0;
    w.units.max_hp[ei] = 50_000.0;
    w.units.weapon_cd[ei] = 999.0;
    w.refresh_spatial_and_fow();

    // Advance until active report AND pending report AND bracketing are live.
    for _ in 0..80 {
        w.step();
    }
    assert!(!w.spotting.is_empty());

    let bytes = w.to_checkpoint_bytes().expect("checkpoint serialize");
    let mut restored = World::from_checkpoint_bytes(&bytes).expect("checkpoint restore");
    assert_eq!(w.state_digest(), restored.state_digest());

    for _ in 0..100 {
        w.step();
        restored.step();
        assert_eq!(
            w.fx_digest(),
            restored.fx_digest(),
            "fx mismatch tick {}",
            w.tick
        );
        assert_eq!(
            w.state_digest(),
            restored.state_digest(),
            "state mismatch tick {}",
            w.tick
        );
    }
}

#[test]
fn selected_spotting_info_json_reports_shooters_spotters_and_radio_links() {
    let mut w = new_open_arena();
    let tank = w.spawn_match_unit(UnitKind::Tank, 0, 0, 80.0, 128.0, 0.0);
    let scout = w.spawn_match_unit(UnitKind::Infantry, 0, 0, 118.0, 134.0, 0.0);
    let si = w.units.index_of(scout).unwrap();
    w.units.flags[si] |= UNIT_FLAG_FORTIFIED | UNIT_FLAG_HOLD_FIRE;
    let enemy = w.spawn_match_unit(UnitKind::Tank, 1, 1, 124.0, 128.0, std::f32::consts::PI);
    let ei = w.units.index_of(enemy).unwrap();
    w.units.hp[ei] = 50_000.0;
    w.units.max_hp[ei] = 50_000.0;
    w.units.weapon_cd[ei] = 999.0;
    w.refresh_spatial_and_fow();

    // Tick 1: pending call-in state.
    w.step();
    let pending_json: serde_json::Value =
        serde_json::from_str(&w.selected_spotting_info_json(0, &[tank, scout], &[])).unwrap();
    assert_eq!(pending_json["tick"], w.tick);
    assert_eq!(pending_json["shooters"].as_array().unwrap().len(), 1);
    assert_eq!(pending_json["shooters"][0]["pending_call_in"], true);
    assert_eq!(pending_json["spotters"].as_array().unwrap().len(), 1);
    assert_eq!(pending_json["spotters"][0]["entity_id"], scout);
    assert_eq!(pending_json["radio_links"].as_array().unwrap().len(), 1);
    assert_eq!(pending_json["radio_links"][0]["from_id"], scout);
    assert_eq!(pending_json["radio_links"][0]["to_id"], tank);

    // Spotter-only and shooter-only queries must emit the exact same radio links.
    let scout_only_json: serde_json::Value =
        serde_json::from_str(&w.selected_spotting_info_json(0, &[scout], &[])).unwrap();
    let tank_only_json: serde_json::Value =
        serde_json::from_str(&w.selected_spotting_info_json(0, &[tank], &[])).unwrap();
    assert_eq!(
        scout_only_json["radio_links"],
        tank_only_json["radio_links"]
    );

    // Advance until active & bracketed.
    for _ in 0..160 {
        let ei = w.units.index_of(enemy).unwrap();
        w.units.hp[ei] = 50_000.0;
        w.step();
    }

    let active_json: serde_json::Value =
        serde_json::from_str(&w.selected_spotting_info_json(0, &[tank, scout], &[])).unwrap();
    let s0 = &active_json["shooters"][0];
    assert_eq!(s0["pending_call_in"], false);
    assert!(s0["bracket_steps"].as_u64().unwrap() > 0);
    assert!(
        s0["error_radius"].as_f64().unwrap() < s0["initial_error_radius"].as_f64().unwrap(),
        "Bracketed error radius should shrink below initial baseline"
    );
    let scout_info = active_json["spotters"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["entity_id"] == scout)
        .unwrap();
    assert_eq!(scout_info["used_targets"], 1);
    assert_eq!(scout_info["target_cap"], 3);
    assert_eq!(scout_info["used_brackets"], 1);
    assert_eq!(scout_info["bracket_cap"], 2);
    assert_eq!(scout_info["supported_shooters"], 1);
    assert_eq!(active_json["radio_links"][0]["is_bracketed"], true);

    // Enemy player cannot inspect team 0 units.
    let foreign_json: serde_json::Value =
        serde_json::from_str(&w.selected_spotting_info_json(1, &[tank, scout], &[])).unwrap();
    assert!(foreign_json["shooters"].as_array().unwrap().is_empty());
    assert!(foreign_json["spotters"].as_array().unwrap().is_empty());
    assert!(foreign_json["radio_links"].as_array().unwrap().is_empty());
}

#[test]
fn garrisoned_infantry_acts_as_spotter_with_fortified_profile() {
    let mut w = new_open_arena();
    let bldg = w.spawn_match_building(
        BuildingKind::CivilianSmall,
        NEUTRAL_ID,
        NEUTRAL_ID,
        118.0,
        134.0,
        1.0,
    );
    let scout = w.spawn_match_unit(UnitKind::Infantry, 0, 0, 118.0, 134.0, 0.0);
    let si = w.units.index_of(scout).unwrap();
    let bi = w.buildings.index_of(bldg).unwrap();
    w.units.flags[si] |= crate::types::UNIT_FLAG_GARRISONED | UNIT_FLAG_HOLD_FIRE;
    w.units.garrison_building_id[si] = bldg;
    w.buildings.garrison_units[bi].push(scout);
    w.buildings.garrison_count[bi] = 1;

    let tank = w.spawn_match_unit(UnitKind::Tank, 0, 0, 80.0, 128.0, 0.0);
    let enemy = w.spawn_match_unit(UnitKind::Tank, 1, 1, 124.0, 128.0, std::f32::consts::PI);
    let ei = w.units.index_of(enemy).unwrap();
    w.units.weapon_cd[ei] = 999.0;
    w.refresh_spatial_and_fow();

    let mut fired = false;
    for _ in 0..80 {
        w.step();
        let ti = w.units.index_of(tank).unwrap();
        if w.units.weapon_cd[ti] > 0.0 {
            fired = true;
            break;
        }
    }
    assert!(
        fired,
        "Tank must receive reports from garrisoned infantry and fire"
    );
    let track = w.spotting.track(0, enemy).expect("garrison spot track");
    assert_eq!(track.spotters.first().copied(), Some(scout));

    let json: serde_json::Value =
        serde_json::from_str(&w.selected_spotting_info_json(0, &[scout], &[])).unwrap();
    let info = json["spotters"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["entity_id"] == scout)
        .expect("garrisoned scout telemetry");
    assert_eq!(info["fortified_or_garrisoned"], true);
    assert_eq!(info["target_cap"], w.vars.spotting.fortified_inf_targets);
    assert_eq!(info["bracket_cap"], w.vars.spotting.fortified_inf_brackets);
}

#[test]
fn in_range_targets_and_unassisted_shooters_beat_out_of_range_and_direct_shooters_for_slots() {
    let mut w = new_open_arena();
    let tank = w.spawn_match_unit(UnitKind::Tank, 0, 0, 80.0, 128.0, 0.0);
    let ti = w.units.index_of(tank).unwrap();
    w.units.weapon_cd[ti] = 999.0;
    // Open-ground Infantry spotter (C_t = 2).
    let scout = w.spawn_match_unit(UnitKind::Infantry, 0, 0, 130.0, 128.0, 0.0);
    let si = w.units.index_of(scout).unwrap();
    w.units.flags[si] |= UNIT_FLAG_HOLD_FIRE;

    // Two out-of-range enemies (63t, 64t -> spawned first, lower IDs!) and one in-range enemy (45t -> highest ID).
    let oor1 = w.spawn_match_unit(UnitKind::Tank, 1, 1, 143.0, 126.0, std::f32::consts::PI);
    let oor2 = w.spawn_match_unit(UnitKind::Tank, 1, 1, 144.0, 130.0, std::f32::consts::PI);
    let in_rng = w.spawn_match_unit(UnitKind::Tank, 1, 1, 125.0, 128.0, std::f32::consts::PI);
    for eid in [oor1, oor2, in_rng] {
        let ei = w.units.index_of(eid).unwrap();
        w.units.weapon_cd[ei] = 999.0;
    }
    w.refresh_spatial_and_fow();
    w.step();

    let tr = w.spotting.track(0, in_rng).expect("in-range track");
    assert!(
        !tr.spotters.is_empty(),
        "In-range enemy must win a spotter slot over out-of-range lower-ID enemies"
    );

    // Add a direct-sight enemy (20t from tank) — tank switches to direct fire and clears blind demands.
    let direct = w.spawn_match_unit(UnitKind::Tank, 1, 1, 100.0, 128.0, std::f32::consts::PI);
    let di = w.units.index_of(direct).unwrap();
    w.units.weapon_cd[di] = 999.0;
    let mut demands = Vec::new();
    let ti = w.units.index_of(tank).unwrap();
    w.refresh_spatial_and_fow();
    let plan = acquire_and_plan_fire_detailed(
        &w.vars,
        ti,
        w.tick,
        &w.units,
        &w.buildings,
        &w.spatial,
        &w.fow,
        &w.spotting,
        Some(&w.terrain),
        &w.smoke_clouds,
        0,
        &mut demands,
    )
    .expect("direct plan");
    assert_eq!(plan.direct_target_id, direct);
    assert!(
        demands.is_empty(),
        "Shooter taking a safe direct-sight target must not emit blind spot demands"
    );
}

#[test]
fn high_ground_tank_uses_actual_vision_not_weapon_range_mult_for_direct_sight() {
    let mut w = new_open_arena();
    // Raise a plateau around (100, 128) to height 4.8t.
    let h_val = 4.8_f32;
    for iz in 122..=134 {
        for ix in 94..=106 {
            w.terrain
                .set_cell(ix as u32, iz as u32, TerrainCell::Open, h_val);
        }
    }
    let tank = w.spawn_match_unit(UnitKind::Tank, 0, 0, 100.0, 128.0, 0.0);
    // Actual vision on y=4.8 is 30.0 + 2.0*(4.8 - 1.0) = 37.6 (minus FoW cell margin).
    // Old buggy code multiplied by fog.range_mult (1 + 0.05*4.8 = 1.24) -> ~43.3t!
    // Place enemy at 42.5t (outside 37.6t vision, inside buggy direct radius) with a forward scout.
    let _scout = w.spawn_match_unit(UnitKind::Infantry, 0, 0, 136.0, 134.0, 0.0);
    let enemy = w.spawn_match_unit(UnitKind::Tank, 1, 1, 142.5, 128.0, std::f32::consts::PI);
    let ei = w.units.index_of(enemy).unwrap();
    w.units.weapon_cd[ei] = 999.0;
    w.refresh_spatial_and_fow();

    let ti = w.units.index_of(tank).unwrap();
    let mut demands = Vec::new();
    let plan = acquire_and_plan_fire_detailed(
        &w.vars,
        ti,
        w.tick,
        &w.units,
        &w.buildings,
        &w.spatial,
        &w.fow,
        &w.spotting,
        Some(&w.terrain),
        &w.smoke_clouds,
        0,
        &mut demands,
    );
    assert!(
        plan.is_none(),
        "High-ground tank must NOT get instant direct sight past its real vision radius"
    );
    assert!(
        demands.iter().any(|d| d.target_id == enemy),
        "High-ground tank must request a spotter report for a target beyond real vision"
    );
}

#[test]
fn tanks_can_engage_every_building_size_within_smoke_edge_distance() {
    for bkind in [
        BuildingKind::Factory,
        BuildingKind::CivilianBlock,
        BuildingKind::CivilianTower,
    ] {
        let mut w = new_open_arena();
        let (fx, fz) = bkind.footprint();
        let half = fx.max(fz) as f32 * 0.5;
        let bx = 128.0;
        let bz = 128.0;
        let bldg = w.spawn_match_building(bkind, 1, 1, bx, bz, 1.0);
        // Position tank 2.5t from the building's edge (inside 3.5t smoke vision).
        let tank = w.spawn_match_unit(UnitKind::Tank, 0, 0, bx - half - 2.5, bz, 0.0);
        w.smoke_clouds.push(SmokeCloud {
            x: bx,
            z: bz,
            radius: defaults().smoke.cloud_radius,
            remaining_sec: defaults().smoke.cloud_time,
            max_duration_sec: defaults().smoke.cloud_time,
        });
        w.refresh_spatial_and_fow();

        let ti = w.units.index_of(tank).unwrap();
        let plan = acquire_and_plan_fire_detailed(
            &w.vars,
            ti,
            w.tick,
            &w.units,
            &w.buildings,
            &w.spatial,
            &w.fow,
            &w.spotting,
            Some(&w.terrain),
            &w.smoke_clouds,
            bldg,
            &mut Vec::new(),
        );
        assert!(
            plan.is_some_and(|p| p.direct_target_id == bldg),
            "Tank within 2.5t of smoked {bkind:?} edge must engage directly"
        );
    }
}

#[test]
fn attack_orders_close_in_for_forest_stealth_and_saturated_spotters() {
    // 1. Rifle ordered on forest-stealthed enemy revealed by a hold-fire ally closes inside 6.5t and fires.
    let mut wr = new_open_arena();
    for iz in 126..=130 {
        for ix in 124..=128 {
            wr.terrain.set_cell(ix, iz, TerrainCell::Forest, 1.0);
        }
    }
    let rifle = wr.spawn_match_unit(UnitKind::Infantry, 0, 0, 100.0, 128.0, 0.0);
    let revealer = wr.spawn_match_unit(UnitKind::Infantry, 0, 0, 122.0, 130.0, 0.0);
    let ri = wr.units.index_of(revealer).unwrap();
    wr.units.flags[ri] |= UNIT_FLAG_HOLD_FIRE;
    let enemy = wr.spawn_match_unit(UnitKind::Infantry, 1, 1, 126.0, 128.0, std::f32::consts::PI);
    let ei = wr.units.index_of(enemy).unwrap();
    wr.units.flags[ei] |= crate::types::UNIT_FLAG_STEALTH | UNIT_FLAG_HOLD_FIRE;
    wr.refresh_spatial_and_fow();
    wr.apply_player_command(PlayerCommand::AttackEntity {
        player_id: 0,
        unit_ids: vec![rifle],
        target_id: enemy,
        shift_queue: false,
    });
    let mut rifle_fired = false;
    for _ in 0..200 {
        wr.step();
        if !wr.fx.shots.is_empty() {
            rifle_fired = true;
            break;
        }
    }
    let rifle_dist = {
        let idx = wr.units.index_of(rifle).unwrap();
        (wr.units.pos_x[idx] - 126.0).hypot(wr.units.pos_z[idx] - 128.0)
    };
    assert!(
        rifle_fired && rifle_dist <= wr.vars.stealth.infantry_detect_radius + 0.5,
        "Rifle itself must close inside forest detection range and fire (fired={rifle_fired}, dist={rifle_dist:.2})"
    );

    // 2. Helicopter ordered on forest-stealthed enemy (revealer on hold-fire) closes inside 8.0t and fires.
    let mut wh = new_open_arena();
    for iz in 126..=130 {
        for ix in 124..=128 {
            wh.terrain.set_cell(ix, iz, TerrainCell::Forest, 1.0);
        }
    }
    let heli = wh.spawn_match_unit(UnitKind::Helicopter, 0, 0, 96.0, 128.0, 0.0);
    let revealer_h = wh.spawn_match_unit(UnitKind::Infantry, 0, 0, 122.0, 130.0, 0.0);
    let rhi = wh.units.index_of(revealer_h).unwrap();
    wh.units.flags[rhi] |= UNIT_FLAG_HOLD_FIRE;
    let enemy_h = wh.spawn_match_unit(UnitKind::Infantry, 1, 1, 126.0, 128.0, std::f32::consts::PI);
    let ehi = wh.units.index_of(enemy_h).unwrap();
    wh.units.flags[ehi] |= crate::types::UNIT_FLAG_STEALTH | UNIT_FLAG_HOLD_FIRE;
    wh.refresh_spatial_and_fow();
    wh.apply_player_command(PlayerCommand::AttackEntity {
        player_id: 0,
        unit_ids: vec![heli],
        target_id: enemy_h,
        shift_queue: false,
    });
    let mut heli_fired = false;
    for _ in 0..200 {
        wh.step();
        if !wh.fx.shots.is_empty() || !wh.fx.ballistics.is_empty() {
            heli_fired = true;
            break;
        }
    }
    let heli_dist = {
        let idx = wh.units.index_of(heli).unwrap();
        (wh.units.pos_x[idx] - 126.0).hypot(wh.units.pos_z[idx] - 128.0)
    };
    assert!(
        heli_fired && heli_dist <= wh.vars.stealth.heli_forest_detect_radius + 0.5,
        "Helicopter itself must close inside forest detection range and fire (fired={heli_fired}, dist={heli_dist:.2})"
    );

    // 3. Tank ordered on overflow target beyond a saturated scout's slots must advance closer while uncovered.
    let mut wt = new_open_arena();
    let t1 = wt.spawn_match_unit(UnitKind::Tank, 0, 0, 80.0, 124.0, 0.0);
    let t2 = wt.spawn_match_unit(UnitKind::Tank, 0, 0, 80.0, 132.0, 0.0);
    let tank = wt.spawn_match_unit(UnitKind::Tank, 0, 0, 80.0, 128.0, 0.0);
    let scout = wt.spawn_match_unit(UnitKind::Infantry, 0, 0, 118.0, 128.0, 0.0);
    let si = wt.units.index_of(scout).unwrap();
    wt.units.flags[si] |= UNIT_FLAG_HOLD_FIRE; // open infantry C_t = 2
    let e1 = wt.spawn_match_unit(UnitKind::Tank, 1, 1, 123.0, 124.0, std::f32::consts::PI);
    let e2 = wt.spawn_match_unit(UnitKind::Tank, 1, 1, 123.0, 132.0, std::f32::consts::PI);
    let e3 = wt.spawn_match_unit(UnitKind::Tank, 1, 1, 125.0, 128.0, std::f32::consts::PI);
    for eid in [e1, e2, e3] {
        let ei = wt.units.index_of(eid).unwrap();
        wt.units.hp[ei] = 50_000.0;
        wt.units.weapon_cd[ei] = 999.0;
    }
    wt.refresh_spatial_and_fow();
    // Saturate both scout slots with higher-priority ordered targets (e1, e2) from lower-ID tanks.
    wt.apply_player_command(PlayerCommand::AttackEntity {
        player_id: 0,
        unit_ids: vec![t1],
        target_id: e1,
        shift_queue: false,
    });
    wt.apply_player_command(PlayerCommand::AttackEntity {
        player_id: 0,
        unit_ids: vec![t2],
        target_id: e2,
        shift_queue: false,
    });
    for _ in 0..10 {
        wt.step();
    }
    wt.apply_player_command(PlayerCommand::AttackEntity {
        player_id: 0,
        unit_ids: vec![tank],
        target_id: e3,
        shift_queue: false,
    });
    let init_x = wt.units.pos_x[wt.units.index_of(tank).unwrap()];
    wt.step();
    assert!(
        wt.spotting
            .track(0, e3)
            .is_none_or(|t| t.spotters.is_empty()),
        "e3 must remain uncovered when both scout slots are saturated by ordered e1/e2"
    );
    for _ in 0..60 {
        wt.step();
    }
    let final_x = wt.units.pos_x[wt.units.index_of(tank).unwrap()];
    assert!(
        final_x > init_x + 4.0,
        "Tank ordered onto uncovered saturated target must advance closer (init={init_x:.1}, final={final_x:.1})"
    );
}

#[test]
fn nearby_ally_never_degrades_direct_sight() {
    let check = |with_ally: bool| -> u32 {
        let mut w = new_open_arena();
        let tank = w.spawn_match_unit(UnitKind::Tank, 0, 0, 100.0, 128.0, 0.0);
        let ti = w.units.index_of(tank).unwrap();
        if with_ally {
            let ally = w.spawn_match_unit(UnitKind::Infantry, 0, 0, 124.0, 134.0, 0.0);
            let ai = w.units.index_of(ally).unwrap();
            w.units.flags[ai] |= UNIT_FLAG_HOLD_FIRE;
        }
        // Enemy at 31.0t (outside 30.0t tank vision — previously lone shooter got direct sight while ally degraded it!).
        let enemy = w.spawn_match_unit(UnitKind::Tank, 1, 1, 131.0, 128.0, std::f32::consts::PI);
        let ei = w.units.index_of(enemy).unwrap();
        w.units.weapon_cd[ei] = 999.0;
        w.refresh_spatial_and_fow();
        let plan = acquire_and_plan_fire_detailed(
            &w.vars,
            ti,
            w.tick,
            &w.units,
            &w.buildings,
            &w.spatial,
            &w.fow,
            &w.spotting,
            Some(&w.terrain),
            &w.smoke_clouds,
            0,
            &mut Vec::new(),
        );
        plan.map_or(0, |p| p.direct_target_id)
    };
    let solo = check(false);
    let with_ally = check(true);
    assert_eq!(
        solo, 0,
        "Lone tank past 30.0t vision must not get inflated direct sight"
    );
    assert_eq!(
        with_ally, solo,
        "Adding a nearby ally must never degrade direct sight"
    );
}

#[test]
fn steady_state_reports_arrive_at_configured_report_interval() {
    let mut w = new_open_arena();
    let _tank = w.spawn_match_unit(UnitKind::Tank, 0, 0, 80.0, 128.0, 0.0);
    let scout = w.spawn_match_unit(UnitKind::Infantry, 0, 0, 118.0, 134.0, 0.0);
    let si = w.units.index_of(scout).unwrap();
    w.units.flags[si] |= UNIT_FLAG_FORTIFIED | UNIT_FLAG_HOLD_FIRE;
    let enemy = w.spawn_match_unit(UnitKind::Tank, 1, 1, 124.0, 128.0, std::f32::consts::PI);
    let ei = w.units.index_of(enemy).unwrap();
    w.units.hp[ei] = 50_000.0;
    w.units.weapon_cd[ei] = 999.0;
    w.refresh_spatial_and_fow();

    let mut obs_ticks = Vec::new();
    let mut last_obs = None;
    for _ in 0..160 {
        let ei = w.units.index_of(enemy).unwrap();
        w.units.hp[ei] = 50_000.0;
        w.step();
        if let Some(r) = w.spotting.active_report(0, enemy) {
            if last_obs != Some(r.obs_tick) {
                obs_ticks.push(r.obs_tick);
                last_obs = Some(r.obs_tick);
            }
        }
    }
    assert!(
        obs_ticks.len() >= 4,
        "expected at least 4 reports, got {obs_ticks:?}"
    );
    let deltas: Vec<u32> = obs_ticks.windows(2).map(|p| p[1] - p[0]).collect();
    let avg_delta = deltas.iter().sum::<u32>() as f32 / deltas.len() as f32;
    let expected = w.vars.spotting.report_interval * 20.0; // 16 ticks
    assert!(
        (avg_delta - expected).abs() <= 2.5,
        "Steady-state report interval should be ~{expected:.1} ticks (0.8s), got {avg_delta:.1} ({deltas:?})"
    );
}

#[test]
fn bracketing_survives_brief_sight_loss_and_ignores_impacts_for_previous_target() {
    let mut w = new_open_arena();
    let tank = w.spawn_match_unit(UnitKind::Tank, 0, 0, 80.0, 128.0, 0.0);
    let scout = w.spawn_match_unit(UnitKind::Infantry, 0, 0, 118.0, 134.0, 0.0);
    let si = w.units.index_of(scout).unwrap();
    w.units.flags[si] |= UNIT_FLAG_FORTIFIED | UNIT_FLAG_HOLD_FIRE;
    let enemy_a = w.spawn_match_unit(UnitKind::Tank, 1, 1, 124.0, 128.0, std::f32::consts::PI);
    let eai = w.units.index_of(enemy_a).unwrap();
    w.units.hp[eai] = 50_000.0;
    w.units.weapon_cd[eai] = 999.0;
    w.refresh_spatial_and_fow();

    for _ in 0..160 {
        let eai = w.units.index_of(enemy_a).unwrap();
        w.units.hp[eai] = 50_000.0;
        w.step();
    }
    let ti = w.units.index_of(tank).unwrap();
    let saved_steps = w.units.bracket_steps[ti];
    assert!(
        saved_steps > 0,
        "Tank must accumulate bracket steps on enemy_a"
    );

    // Conceal enemy_a behind smoke for 20 ticks (1.0s > 0.5s, inside 3.0s memory_grace).
    let saved_clouds = std::mem::take(&mut w.smoke_clouds);
    w.smoke_clouds.push(SmokeCloud {
        x: 124.0,
        z: 128.0,
        radius: 5.0,
        remaining_sec: 5.0,
        max_duration_sec: 5.0,
    });
    w.refresh_spatial_and_fow();
    for _ in 0..20 {
        w.step();
    }
    let ti = w.units.index_of(tank).unwrap();
    assert_eq!(
        w.units.bracket_steps[ti], saved_steps,
        "Loss of sight for 1.0s inside 3.0s memory_grace must preserve bracket_steps"
    );

    // Clear smoke and verify an impact tagged for a DIFFERENT projectile_target_id does not bracket enemy_a.
    w.smoke_clouds = saved_clouds;
    w.refresh_spatial_and_fow();
    w.step();
    let ti = w.units.index_of(tank).unwrap();
    let before_steps = w.units.bracket_steps[ti];
    w.units.last_bracket_tick[ti] = 0;
    w.units.bracket_spotter_id[ti] = scout;
    w.units.spot_target_id[ti] = enemy_a;
    w.spotting.on_ordnance_impact(
        &w.vars,
        w.tick,
        &w.fow,
        &w.terrain,
        &mut w.units,
        &w.buildings,
        &w.smoke_clouds,
        0,
        tank,
        enemy_a + 999, // mismatched target_id from previous shot
        ProjectileKind::TankShell,
        124.0,
        128.0,
    );
    assert_eq!(
        w.units.bracket_steps[ti], before_steps,
        "Impact from a projectile fired at another target must NOT refine current target"
    );
}

#[test]
fn telemetry_handles_unit_deaths_without_index_skew() {
    let mut w = new_open_arena();
    // Spawn victim at index 0 and tank at the LAST index so swap_remove(0) moves tank into index 0!
    let victim = w.spawn_match_unit(UnitKind::Infantry, 0, 0, 60.0, 128.0, 0.0);
    let scout = w.spawn_match_unit(UnitKind::Infantry, 0, 0, 118.0, 134.0, 0.0);
    let si = w.units.index_of(scout).unwrap();
    w.units.flags[si] |= UNIT_FLAG_FORTIFIED | UNIT_FLAG_HOLD_FIRE;
    let enemy = w.spawn_match_unit(UnitKind::Tank, 1, 1, 124.0, 128.0, std::f32::consts::PI);
    let ei = w.units.index_of(enemy).unwrap();
    w.units.hp[ei] = 50_000.0;
    w.units.weapon_cd[ei] = 999.0;
    let tank = w.spawn_match_unit(UnitKind::Tank, 0, 0, 80.0, 128.0, 0.0);
    assert_eq!(w.units.index_of(victim), Some(0));
    assert_eq!(w.units.index_of(tank), Some(w.units.len() - 1));
    w.refresh_spatial_and_fow();

    // Kill victim (index 0) on this tick so cleanup_destroyed_entities swap-removes tank into slot 0.
    let vi = w.units.index_of(victim).unwrap();
    w.units.hp[vi] = 0.0;
    w.step();
    assert_eq!(w.units.index_of(tank), Some(0));

    let json: serde_json::Value =
        serde_json::from_str(&w.selected_spotting_info_json(0, &[tank, scout], &[])).unwrap();
    let shooters = json["shooters"].as_array().unwrap();
    assert_eq!(shooters.len(), 1);
    assert_eq!(shooters[0]["unit_id"], tank);
    assert_eq!(shooters[0]["target_id"], enemy);
    assert_eq!(shooters[0]["pending_call_in"], true);
}

#[test]
fn spotted_tank_hit_rate_at_45_tiles_improves_with_bracketing() {
    let mut w = new_open_arena();
    let tank = w.spawn_match_unit(UnitKind::Tank, 0, 0, 80.0, 128.0, 0.0);
    let scout = w.spawn_match_unit(UnitKind::Infantry, 0, 0, 118.0, 134.0, 0.0);
    let si = w.units.index_of(scout).unwrap();
    w.units.flags[si] |= UNIT_FLAG_FORTIFIED | UNIT_FLAG_HOLD_FIRE;
    let enemy = w.spawn_match_unit(UnitKind::Tank, 1, 1, 125.0, 128.0, std::f32::consts::PI);
    let ei = w.units.index_of(enemy).unwrap();
    w.units.hp[ei] = 50_000.0;
    w.units.weapon_cd[ei] = 999.0;
    w.refresh_spatial_and_fow();

    // Equal 180-tick windows: [0, 180) vs [180, 360).
    let mut early_dmg = 0.0_f32;
    let mut late_dmg = 0.0_f32;
    for t in 0..360 {
        let ei = w.units.index_of(enemy).unwrap();
        w.units.hp[ei] = 50_000.0;
        w.units.weapon_cd[ei] = 999.0;
        w.step();
        let ei = w.units.index_of(enemy).unwrap();
        let dealt = (50_000.0 - w.units.hp[ei]).max(0.0);
        if t < 180 {
            early_dmg += dealt;
        } else {
            late_dmg += dealt;
        }
    }
    let ti = w.units.index_of(tank).unwrap();
    assert!(
        w.units.bracket_steps[ti] >= 2,
        "Tank should reach >= 2 bracket steps at 45t"
    );
    assert!(
        late_dmg > early_dmg,
        "Bracketing at 45t should improve spotted damage output over equal 180-tick windows (late={late_dmg:.1} vs early={early_dmg:.1})"
    );
}

#[test]
fn augmenting_swap_covers_both_targets_when_greedy_would_miss() {
    let mut w = new_open_arena();
    // Target A (lower ID, seen by BOTH scout1 and scout2).
    // Target B (higher ID, seen ONLY by scout1 because scout2 is blocked by a smoke cloud).
    // Make scout1 fortified (better error_mult=0.8) so greedy Pass 1 picks scout1 for Target A,
    // leaving Target B uncovered unless Pass 1b swaps Target A to scout2 and assigns scout1 to Target B!
    w.vars.spotting.fortified_inf_targets = 1;
    w.vars.spotting.inf_targets = 1;
    let _tank = w.spawn_match_unit(UnitKind::Tank, 0, 0, 80.0, 128.0, 0.0);
    let _scout1 = w.spawn_match_unit(UnitKind::Infantry, 0, 0, 118.0, 120.0, 0.0);
    let s1i = w.units.index_of(_scout1).unwrap();
    w.units.flags[s1i] |= UNIT_FLAG_FORTIFIED | UNIT_FLAG_HOLD_FIRE;
    let _scout2 = w.spawn_match_unit(UnitKind::Infantry, 0, 0, 118.0, 136.0, 0.0);
    let s2i = w.units.index_of(_scout2).unwrap();
    w.units.flags[s2i] |= UNIT_FLAG_HOLD_FIRE;

    let target_a = w.spawn_match_unit(UnitKind::Tank, 1, 1, 124.0, 128.0, std::f32::consts::PI);
    // Target B is at (124, 110): within scout1 vision (~10t), outside scout2 vision (26t).
    // Wait: scout2 open infantry vision is 27t, so put scout2 further south at z=142 (32t from B, 15t from A).
    w.units.pos_z[s2i] = 142.0;
    let target_b = w.spawn_match_unit(UnitKind::Tank, 1, 1, 124.0, 110.0, std::f32::consts::PI);
    for eid in [target_a, target_b] {
        let ei = w.units.index_of(eid).unwrap();
        w.units.weapon_cd[ei] = 999.0;
    }
    w.refresh_spatial_and_fow();
    w.step();

    let ta = w.spotting.track(0, target_a).expect("track A");
    let tb = w.spotting.track(0, target_b).expect("track B");
    assert!(
        !ta.spotters.is_empty(),
        "Target A must stay covered via swap"
    );
    assert!(
        !tb.spotters.is_empty(),
        "Target B must be covered via 1-hop augmenting swap"
    );
}

#[test]
fn direct_enemy_does_not_drop_ordered_spotted_target_demand() {
    let mut w = new_open_arena();
    let tank = w.spawn_match_unit(UnitKind::Tank, 0, 0, 80.0, 128.0, 0.0);
    let scout = w.spawn_match_unit(UnitKind::Infantry, 0, 0, 118.0, 134.0, 0.0);
    let si = w.units.index_of(scout).unwrap();
    w.units.flags[si] |= UNIT_FLAG_FORTIFIED | UNIT_FLAG_HOLD_FIRE;
    let near_enemy = w.spawn_match_unit(UnitKind::Tank, 1, 1, 100.0, 128.0, std::f32::consts::PI);
    let far_enemy = w.spawn_match_unit(UnitKind::Tank, 1, 1, 124.0, 128.0, std::f32::consts::PI);
    for eid in [near_enemy, far_enemy] {
        let ei = w.units.index_of(eid).unwrap();
        w.units.weapon_cd[ei] = 999.0;
    }
    w.refresh_spatial_and_fow();
    w.apply_player_command(PlayerCommand::AttackEntity {
        player_id: 0,
        unit_ids: vec![tank],
        target_id: far_enemy,
        shift_queue: false,
    });
    let mut demands = Vec::new();
    let ti = w.units.index_of(tank).unwrap();
    let plan = acquire_and_plan_fire_detailed(
        &w.vars,
        ti,
        w.tick,
        &w.units,
        &w.buildings,
        &w.spatial,
        &w.fow,
        &w.spotting,
        Some(&w.terrain),
        &w.smoke_clouds,
        far_enemy,
        &mut demands,
    )
    .expect("falls through to direct near enemy while far ordered enemy is pending");
    assert_eq!(plan.direct_target_id, near_enemy);
    assert!(
        demands
            .iter()
            .any(|d| d.target_id == far_enemy && d.is_ordered),
        "Ordered spotted target demand must NOT be wiped by a direct-sight fallback target"
    );
}

#[test]
fn tank_ordered_on_spotted_stealth_infantry_keeps_standoff() {
    let mut w = new_open_arena();
    for iz in 126..=130 {
        for ix in 122..=126 {
            w.terrain.set_cell(ix, iz, TerrainCell::Forest, 1.0);
        }
    }
    let tank = w.spawn_match_unit(UnitKind::Tank, 0, 0, 80.0, 128.0, 0.0);
    let scout = w.spawn_match_unit(UnitKind::Infantry, 0, 0, 120.0, 130.0, 0.0);
    let si = w.units.index_of(scout).unwrap();
    w.units.flags[si] |= UNIT_FLAG_FORTIFIED | UNIT_FLAG_HOLD_FIRE;
    let enemy = w.spawn_match_unit(UnitKind::Infantry, 1, 1, 124.0, 128.0, std::f32::consts::PI);
    let ei = w.units.index_of(enemy).unwrap();
    w.units.flags[ei] |= crate::types::UNIT_FLAG_STEALTH | UNIT_FLAG_HOLD_FIRE;
    w.refresh_spatial_and_fow();
    w.apply_player_command(PlayerCommand::AttackEntity {
        player_id: 0,
        unit_ids: vec![tank],
        target_id: enemy,
        shift_queue: false,
    });
    for _ in 0..80 {
        w.step();
    }
    let ti = w.units.index_of(tank).unwrap();
    let dist = (w.units.pos_x[ti] - 124.0).hypot(w.units.pos_z[ti] - 128.0);
    assert!(
        dist >= 38.0,
        "Tank ordered onto spotted forest infantry must hold standoff with spotter coverage, not drive to 2.4t (dist={dist:.2})"
    );
}

#[test]
fn helicopter_ordered_on_smoked_target_holds_standoff() {
    let mut w = new_open_arena();
    let heli = w.spawn_match_unit(UnitKind::Helicopter, 0, 0, 100.0, 128.0, 0.0);
    let enemy = w.spawn_match_unit(UnitKind::Infantry, 1, 1, 124.0, 128.0, std::f32::consts::PI);
    let ei = w.units.index_of(enemy).unwrap();
    w.units.flags[ei] |= UNIT_FLAG_HOLD_FIRE;
    w.smoke_clouds.push(SmokeCloud {
        x: 124.0,
        z: 128.0,
        radius: 6.0,
        remaining_sec: 10.0,
        max_duration_sec: 10.0,
    });
    w.refresh_spatial_and_fow();
    w.apply_player_command(PlayerCommand::AttackEntity {
        player_id: 0,
        unit_ids: vec![heli],
        target_id: enemy,
        shift_queue: false,
    });
    for _ in 0..120 {
        w.step();
    }
    let hi = w.units.index_of(heli).unwrap();
    let dist = (w.units.pos_x[hi] - 124.0).hypot(w.units.pos_z[hi] - 128.0);
    assert!(
        dist >= 12.0,
        "Helicopter ordered onto smoked target must hold standoff >= 12t, not hover overhead (dist={dist:.2})"
    );
}

#[test]
fn only_infantry_and_helicopters_can_spot() {
    let run_with_observer = |spawn: &dyn Fn(&mut World) -> u32| -> (bool, bool, bool) {
        let mut w = new_open_arena();
        let tank = w.spawn_match_unit(UnitKind::Tank, 0, 0, 80.0, 128.0, 0.0);
        let obs_id = spawn(&mut w);
        let enemy = w.spawn_match_unit(UnitKind::Tank, 1, 1, 124.0, 128.0, std::f32::consts::PI);
        let ei = w.units.index_of(enemy).unwrap();
        w.units.hp[ei] = 50_000.0;
        w.units.max_hp[ei] = 50_000.0;
        w.units.weapon_cd[ei] = 999.0;
        w.refresh_spatial_and_fow();

        let mut ever_covered = false;
        let mut fired = false;
        for _ in 0..80 {
            w.step();
            if w.spotting.has_spot_coverage(0, enemy) {
                ever_covered = true;
            }
            let ti = w.units.index_of(tank).unwrap();
            if w.units.weapon_cd[ti] > 0.0 {
                fired = true;
            }
        }
        let bldgs = if w.buildings.index_of(obs_id).is_some() {
            vec![obs_id]
        } else {
            vec![]
        };
        let units = if w.units.index_of(obs_id).is_some() {
            vec![obs_id]
        } else {
            vec![]
        };
        let json: serde_json::Value =
            serde_json::from_str(&w.selected_spotting_info_json(0, &units, &bldgs)).unwrap();
        let reported_as_spotter = !json["spotters"].as_array().unwrap().is_empty();
        (ever_covered, fired, reported_as_spotter)
    };

    // Tank, Engineer, and Building cannot spot (even with direct live vision of the enemy).
    assert_eq!(
        run_with_observer(&|w| {
            let id = w.spawn_match_unit(UnitKind::Tank, 0, 0, 114.0, 134.0, 0.0);
            let i = w.units.index_of(id).unwrap();
            w.units.flags[i] |= UNIT_FLAG_HOLD_FIRE;
            id
        }),
        (false, false, false),
        "Tank must NOT act as a spotter"
    );
    assert_eq!(
        run_with_observer(&|w| w.spawn_match_unit(UnitKind::Engineer, 0, 0, 114.0, 134.0, 0.0)),
        (false, false, false),
        "Engineer must NOT act as a spotter"
    );
    assert_eq!(
        run_with_observer(&|w| w.spawn_match_building(
            BuildingKind::Barracks,
            0,
            0,
            116.0,
            134.0,
            1.0
        )),
        (false, false, false),
        "Building must NOT act as a spotter"
    );

    // Infantry and Helicopter DO spot and allow the Tank at 44t to fire.
    assert_eq!(
        run_with_observer(&|w| {
            let id = w.spawn_match_unit(UnitKind::Infantry, 0, 0, 118.0, 134.0, 0.0);
            let i = w.units.index_of(id).unwrap();
            w.units.flags[i] |= UNIT_FLAG_FORTIFIED | UNIT_FLAG_HOLD_FIRE;
            id
        }),
        (true, true, true),
        "Infantry must act as a spotter"
    );
    assert_eq!(
        run_with_observer(&|w| {
            let id = w.spawn_match_unit(UnitKind::Helicopter, 0, 0, 118.0, 134.0, 0.0);
            let i = w.units.index_of(id).unwrap();
            w.units.flags[i] |= UNIT_FLAG_HOLD_FIRE;
            id
        }),
        (true, true, true),
        "Helicopter must act as a spotter"
    );
}

#[test]
fn tank_uses_spotter_when_only_far_edge_of_garrisoned_building_is_visible() {
    use crate::types::{UNIT_FLAG_GARRISONED, UNIT_FLAG_REVEALED};
    for ordered in [false, true] {
        let mut w = new_open_arena();
        let (bx, bz) = (140.0_f32, 128.0_f32);
        let bldg = w.spawn_match_building(
            BuildingKind::CivilianTower,
            NEUTRAL_ID,
            NEUTRAL_ID,
            bx,
            bz,
            1.0,
        );
        let bi = w.buildings.index_of(bldg).unwrap();
        let half = w.buildings.footprint_x[bi].max(w.buildings.footprint_z[bi]) as f32 * 0.5;
        let enemy = w.spawn_match_unit(UnitKind::Infantry, 1, 1, bx, bz, 0.0);
        let ei = w.units.index_of(enemy).unwrap();
        w.units.flags[ei] |= UNIT_FLAG_GARRISONED | UNIT_FLAG_HOLD_FIRE | UNIT_FLAG_REVEALED;
        w.units.reveal_timer[ei] = 5.0;
        w.units.garrison_building_id[ei] = bldg;
        w.buildings.garrison_units[bi].push(enemy);
        w.buildings.garrison_count[bi] = 1;

        // Place open infantry spotter east of tower so ONLY the far (east) edge is live-visible.
        let scout = w.spawn_match_unit(UnitKind::Infantry, 0, 0, bx + half + 25.5, bz, 0.0);
        let si = w.units.index_of(scout).unwrap();
        w.units.flags[si] |= UNIT_FLAG_HOLD_FIRE;
        let tank = w.spawn_match_unit(UnitKind::Tank, 0, 0, bx - 45.0, bz, 0.0);
        w.refresh_spatial_and_fow();
        assert!(!w.fow.is_live_visible(0, bx, bz));
        assert!(w.fow.is_live_visible(0, bx + half, bz));
        assert!(!w.fow.is_live_visible(0, bx - half, bz));

        if ordered {
            w.apply_player_command(PlayerCommand::AttackEntity {
                player_id: 0,
                unit_ids: vec![tank],
                target_id: bldg,
                shift_queue: false,
            });
        }
        let mut fired = false;
        let mut covered = false;
        let mut min_d = 45.0_f32;
        for _ in 0..80 {
            let ei = w.units.index_of(enemy).unwrap();
            w.units.reveal_timer[ei] = 5.0;
            w.step();
            let ti = w.units.index_of(tank).unwrap();
            min_d = min_d.min((w.units.pos_x[ti] - bx).hypot(w.units.pos_z[ti] - bz));
            covered |= w.spotting.has_spot_coverage(0, bldg);
            fired |= w.units.weapon_cd[ti] > 0.0;
        }
        assert!(
            covered,
            "ordered={ordered}: Tank must gain spot coverage from far-edge-visible building"
        );
        assert!(
            fired,
            "ordered={ordered}: Tank must fire at far-edge-visible garrisoned building"
        );
        assert!(
            min_d >= 42.0,
            "ordered={ordered}: Tank must hold standoff using spotter instead of closing to direct range (min_d={min_d:.2})"
        );
    }
}

#[test]
fn tank_auto_attacks_enemy_garrisoned_building_without_fire_reveal() {
    use crate::types::UNIT_FLAG_GARRISONED;
    let mut w = new_open_arena();
    let (bx, bz) = (140.0_f32, 128.0_f32);
    let bldg = w.spawn_match_building(
        BuildingKind::CivilianSmall,
        NEUTRAL_ID,
        NEUTRAL_ID,
        bx,
        bz,
        1.0,
    );
    let bi = w.buildings.index_of(bldg).unwrap();
    let enemy = w.spawn_match_unit(UnitKind::Infantry, 1, 1, bx, bz, 0.0);
    let ei = w.units.index_of(enemy).unwrap();
    // Garrisoned enemy holds fire and has NEVER revealed itself via firing or proximity.
    w.units.flags[ei] |= UNIT_FLAG_GARRISONED | UNIT_FLAG_HOLD_FIRE;
    w.units.garrison_building_id[ei] = bldg;
    w.buildings.garrison_units[bi].push(enemy);
    w.buildings.garrison_count[bi] = 1;

    let scout = w.spawn_match_unit(UnitKind::Infantry, 0, 0, bx - 14.0, bz + 8.0, 0.0);
    let si = w.units.index_of(scout).unwrap();
    w.units.flags[si] |= UNIT_FLAG_FORTIFIED | UNIT_FLAG_HOLD_FIRE;
    let tank = w.spawn_match_unit(UnitKind::Tank, 0, 0, bx - 45.0, bz, 0.0);
    w.refresh_spatial_and_fow();

    let mut covered = false;
    let mut fired = false;
    for _ in 0..80 {
        w.step();
        covered |= w.spotting.has_spot_coverage(0, bldg);
        let ti = w.units.index_of(tank).unwrap();
        fired |= w.units.weapon_cd[ti] > 0.0;
    }
    assert!(
        covered,
        "Tank must acquire spot coverage on live-visible enemy-garrisoned building"
    );
    assert!(
        fired,
        "Tank must auto-attack live-visible enemy-garrisoned building without waiting for fire reveal"
    );
}
