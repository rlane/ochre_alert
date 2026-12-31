//! Tests for multi-spotter latency, error, capacity limits, bracketing, and smoke rules.

use super::support::*;
use crate::combat::acquire_and_plan_fire_detailed;
use crate::soa::BAZOOKA_STATE_BAZOOKA;
use crate::types::{
    UNIT_FLAG_BAZOOKA_MODE, UNIT_FLAG_FORTIFIED, UNIT_FLAG_HOLD_FIRE,
};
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

    // 2. Spotted Tank (44t > 30t vision, < 48t range): no fire before deliver_tick, fires after.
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
    assert!(track.active.is_none(), "Initial report must wait for call-in delay");
    let deliver_tick = track.pending.expect("Pending report must be in transit").deliver_tick;
    assert!(deliver_tick > ws.tick);

    // Step until deliver_tick - 1: still no active report, tank hasn't fired.
    while ws.tick + 1 < deliver_tick {
        ws.step();
        let tsi = ws.units.index_of(tank_s).unwrap();
        assert_eq!(ws.units.weapon_cd[tsi], 0.0, "Tank must not fire before deliver_tick");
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

    // 3. Spotted Bazooka (29.5t > 27t vision, < 31t range): laser paints reported point.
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

    wb.step();
    assert!(wb.fx.bazooka_lasers.is_empty(), "No bazooka laser before spot report arrives");
    let mut saw_laser = false;
    for _ in 0..60 {
        wb.step();
        if let Some(laser) = wb.fx.bazooka_lasers.first() {
            saw_laser = true;
            let report = wb.spotting.active_report(0, enemy_b).unwrap();
            let ii = wb.units.index_of(inf).unwrap();
            assert_eq!(wb.units.spot_target_id[ii], enemy_b);
            let true_dist = (laser.end[0] - 109.5).hypot(laser.end[2] - 128.0);
            assert!(
                true_dist <= report.error_radius + wb.vars.spotting.base_lay_error + 1.0,
                "Laser end should track reported point (offset={true_dist:.2})"
            );
            break;
        }
    }
    assert!(saw_laser, "Bazooka must paint laser once spotter report arrives");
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
}

#[test]
fn rifles_never_use_spotting_and_bazookas_shoot_out_of_smoke() {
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

    let enemy_inf = w.spawn_match_unit(UnitKind::Infantry, 1, 1, 112.0, 128.0, std::f32::consts::PI);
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
    assert!(!rifle_fired, "Rifle infantry inside smoke must NOT shoot spotted targets > 3.5t");
    assert!(baz_fired, "Bazooka infantry inside smoke MUST shoot spotted tanks outside smoke");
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
                let target_z = if (step_idx / 25) % 2 == 0 { 142.0 } else { 114.0 };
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
        assert_eq!(w.fx_digest(), restored.fx_digest(), "fx mismatch tick {}", w.tick);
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

    // Tick 1: pending call-in state with real in-flight report packet.
    w.step();
    let pending_json: serde_json::Value =
        serde_json::from_str(&w.selected_spotting_info_json(0, &[tank, scout], &[])).unwrap();
    assert_eq!(pending_json["tick"], w.tick);
    assert_eq!(pending_json["shooters"].as_array().unwrap().len(), 1);
    assert_eq!(pending_json["shooters"][0]["pending_call_in"], true);
    assert_eq!(pending_json["spotters"].as_array().unwrap().len(), 2);
    assert_eq!(pending_json["radio_links"].as_array().unwrap().len(), 1);
    assert_eq!(pending_json["radio_links"][0]["from_id"], scout);
    assert_eq!(pending_json["radio_links"][0]["to_id"], tank);
    let pending_packets = pending_json["packets"].as_array().unwrap();
    assert!(
        pending_packets.iter().any(|p| {
            p["kind"] == "report"
                && p["from_id"] == scout
                && p["to_id"] == tank
                && p["start_tick"].as_u64().unwrap() <= w.tick as u64
                && p["end_tick"].as_u64().unwrap() > w.tick as u64
        }),
        "expected an in-flight report packet during call-in, got {pending_packets:?}"
    );

    // Spotter-only and shooter-only queries must emit the exact same packets.
    let scout_only_json: serde_json::Value =
        serde_json::from_str(&w.selected_spotting_info_json(0, &[scout], &[])).unwrap();
    let tank_only_json: serde_json::Value =
        serde_json::from_str(&w.selected_spotting_info_json(0, &[tank], &[])).unwrap();
    assert_eq!(scout_only_json["packets"], tank_only_json["packets"]);

    // Advance until active & bracketed, tracking real report and bracket packets.
    let mut saw_active_report_packet = false;
    let mut saw_bracket_packet = false;
    for _ in 0..160 {
        let ei = w.units.index_of(enemy).unwrap();
        w.units.hp[ei] = 50_000.0;
        w.step();
        let snap: serde_json::Value =
            serde_json::from_str(&w.selected_spotting_info_json(0, &[tank, scout], &[])).unwrap();
        let tick = snap["tick"].as_u64().unwrap();
        let pending = snap["shooters"]
            .as_array()
            .unwrap()
            .first()
            .and_then(|s| s["pending_call_in"].as_bool())
            .unwrap_or(true);
        for p in snap["packets"].as_array().unwrap() {
            if p["from_id"] == scout
                && p["to_id"] == tank
                && p["start_tick"].as_u64().unwrap() <= tick
                && p["end_tick"].as_u64().unwrap() > tick
            {
                if p["kind"] == "report" && !pending {
                    saw_active_report_packet = true;
                } else if p["kind"] == "bracket" {
                    saw_bracket_packet = true;
                }
            }
        }
    }
    assert!(
        saw_active_report_packet,
        "expected at least one in-flight report packet while active"
    );
    assert!(
        saw_bracket_packet,
        "expected at least one in-flight bracket correction packet after impacts"
    );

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
    assert!(foreign_json["packets"].as_array().unwrap().is_empty());
}
