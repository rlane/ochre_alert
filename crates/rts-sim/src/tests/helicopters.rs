//! Rockets, helipads and flight.

use super::support::*;
use crate::combat::acquire_and_plan_fire_detailed;
use crate::types::UNIT_FLAG_LOW_AMMO;
use crate::*;

#[test]
fn helicopter_air_to_air_rockets_and_manual_helipad_reload() {
    let mut world = World::new_match(MatchConfig::on_proving_ground(2));
    let (hx, hz) = world
        .terrain
        .find_nearest_passable(UnitKind::Tank, 46.0, 210.0, 12);
    let pad_id = world.spawn_match_building(BuildingKind::Helipad, 0, 0, hx, hz, 1.0);
    let heli0 = world.spawn_match_unit(UnitKind::Helicopter, 0, 0, hx + 8.0, hz, 0.0);
    let enemy_heli = world.spawn_match_unit(UnitKind::Helicopter, 1, 1, hx + 18.0, hz, 0.0);
    // Enemy helicopter has 0 rockets -> cannot engage air, so heli0 intercepts safely!
    let ehi = world.units.index_of(enemy_heli).unwrap();
    world.units.rocket_count[ehi] = 0;

    // Let heli0 fire air-to-air rockets
    for _ in 0..45 {
        world.step();
    }
    assert!(world.counters.heli_rockets_fired >= 1);

    // Remove enemy helicopter so heli0 doesn't immediately spend a newly reloaded rocket on the same tick
    if let Some(ei) = world.units.index_of(enemy_heli) {
        world.units.hp[ei] = 0.0;
    }
    world.step();

    // Empty heli0 rockets and manually order return to Helipad
    let hi = world.units.index_of(heli0).expect("heli0 should survive");
    world.units.rocket_count[hi] = 0;
    world.units.flags[hi] |= UNIT_FLAG_LOW_AMMO;
    world.apply_player_command(PlayerCommand::HelipadReload {
        player_id: 0,
        heli_ids: vec![heli0],
        helipad_id: pad_id,
        shift_queue: false,
    });
    for _ in 0..160 {
        world.step();
        if world.counters.heli_reloads_completed >= 1 {
            break;
        }
    }
    assert!(world.counters.heli_reloads_completed >= 1);
    let hi2 = world.units.index_of(heli0).unwrap();
    assert_eq!(
        world.units.rocket_count[hi2],
        defaults().helicopter.max_rockets
    );
    assert_eq!(world.units.flags[hi2] & UNIT_FLAG_LOW_AMMO, 0);
}

#[test]
fn heli_reload_micro_prevents_air_stacking() {
    let mut w = World::new_scenario("heli_reload_micro").unwrap();
    // Order all Team 0 low-ammo helicopters to reload at the same Helipad to stress air separation
    let pad_id = (0..w.buildings.len())
        .find(|&bi| {
            w.buildings.team[bi] == 0 && w.buildings.kind[bi] == BuildingKind::Helipad as u8
        })
        .map(|bi| w.buildings.ids[bi])
        .unwrap();
    let heli_ids: Vec<u32> = (0..w.units.len())
        .filter(|&i| w.units.team[i] == 0 && w.units.kind[i] == UnitKind::Helicopter as u8)
        .map(|i| w.units.ids[i])
        .collect();
    w.apply_player_command(PlayerCommand::HelipadReload {
        player_id: 0,
        heli_ids,
        helipad_id: pad_id,
        shift_queue: false,
    });

    for _ in 0..120 {
        w.step();
    }
    let tel = w.compute_pathing_telemetry();
    assert_eq!(
        tel.severe_air_overlap_pairs, 0,
        "helicopters must not stack into one dot (air_overlaps={}, worst_ratio={:.2})",
        tel.air_overlap_pairs, tel.worst_overlap_ratio
    );
}

#[test]
fn helicopter_rotates_to_target_enforces_rocket_5pct_and_gun_25pct_cones_and_strafes_slower() {
    use crate::combat::helicopter_strafe_speed_mult;
    use std::f32::consts::{FRAC_PI_2, PI};

    // Verify off-axis speed scaling curve: 100% forward, ~55% sideways, ~45% reverse
    assert!((helicopter_strafe_speed_mult(0.0, 0.0) - 1.0).abs() < 1e-4);
    assert!((helicopter_strafe_speed_mult(FRAC_PI_2, 0.0) - 0.55).abs() < 0.02);
    assert!((helicopter_strafe_speed_mult(PI, 0.0) - 0.45).abs() < 0.02);
    {
        assert!(defaults().helicopter.rocket_aim_degrees <= 9.0);
        assert!(defaults().helicopter.gun_aim_degrees <= 22.5);
    }

    // 1. Helicopter facing away (PI) from an enemy Tank to the East (0 rad):
    //    must NOT fire rockets on tick 1, must rotate hull_heading toward 0, and fire once within ±9°!
    let mut w = World::new_match(MatchConfig::on_proving_ground(2));
    let heli_id = w.spawn_match_unit(UnitKind::Helicopter, 0, 0, 120.0, 120.0, PI);
    let _enemy_tank = w.spawn_match_unit(UnitKind::Tank, 1, 1, 134.0, 120.0, PI);

    w.step();
    let hi1 = w.units.index_of(heli_id).unwrap();
    assert_eq!(
        w.units.rocket_count[hi1],
        defaults().helicopter.max_rockets,
        "Helicopter facing 180° away must NOT launch rockets before aligning nose"
    );

    let mut fired_at_err: Option<f32> = None;
    for _ in 0..80 {
        w.step();
        let hi = w.units.index_of(heli_id).unwrap();
        if w.units.rocket_count[hi] < defaults().helicopter.max_rockets {
            let mut err = w.units.hull_heading[hi] - 0.0_f32;
            while err > PI {
                err -= std::f32::consts::TAU;
            }
            while err < -PI {
                err += std::f32::consts::TAU;
            }
            fired_at_err = Some(err.abs());
            break;
        }
    }
    let err = fired_at_err.expect("Helicopter should rotate onto enemy Tank and launch rockets");
    assert!(
        err <= defaults().helicopter.rocket_aim_degrees.to_radians() + 0.05,
        "Rockets should only launch once nose aligned within ±9° (err={err:.3} rad)"
    );

    // 2. Compare forward flight distance vs short sideways strafe (<= reverse_max_dist) while locked onto target
    let mut w_fwd = World::new_match(MatchConfig::on_proving_ground(2));
    let h_fwd = w_fwd.spawn_match_unit(UnitKind::Helicopter, 0, 0, 120.0, 120.0, 0.0);
    w_fwd.apply_player_command(PlayerCommand::Move {
        player_id: 0,
        unit_ids: vec![h_fwd],
        x: 131.0,
        z: 120.0,
        shift_queue: false,
    });
    for _ in 0..16 {
        w_fwd.step();
    }
    let fwd_dist = w_fwd.units.pos_x[w_fwd.units.index_of(h_fwd).unwrap()] - 120.0;

    let mut w_strafe = World::new_match(MatchConfig::on_proving_ground(2));
    let h_str = w_strafe.spawn_match_unit(UnitKind::Helicopter, 0, 0, 120.0, 120.0, 0.0);
    // Enemy directly East keeps nose locked East (0 rad) while helicopter strafes 11 tiles South (<= 12t)
    let _lock_target = w_strafe.spawn_match_unit(UnitKind::Tank, 1, 1, 136.0, 120.0, PI);
    w_strafe.apply_player_command(PlayerCommand::Move {
        player_id: 0,
        unit_ids: vec![h_str],
        x: 120.0,
        z: 131.0,
        shift_queue: false,
    });
    for _ in 0..16 {
        w_strafe.step();
    }
    let strafe_dist = w_strafe.units.pos_z[w_strafe.units.index_of(h_str).unwrap()] - 120.0;
    let ratio = strafe_dist / fwd_dist.max(0.1);
    assert!(
        ratio > 0.40 && ratio < 0.72,
        "Short sideways strafing (<= reverse_max_dist) while engaging should be ~55% of forward speed (fwd={fwd_dist:.2}, strafe={strafe_dist:.2}, ratio={ratio:.2})"
    );
}

#[test]
fn helipad_reclaims_leaked_slot_when_occupant_moves_away_cancels_or_dies() {
    let mut w = new_open_arena();
    let pad1 = w.spawn_match_building(BuildingKind::Helipad, 0, 0, 100.0, 100.0, 1.0);
    let pad2 = w.spawn_match_building(BuildingKind::Helipad, 0, 0, 114.0, 100.0, 1.0);

    let heli_a = w.spawn_match_unit(UnitKind::Helicopter, 0, 0, 101.0, 100.0, 0.0);
    let heli_b = w.spawn_match_unit(UnitKind::Helicopter, 0, 0, 101.5, 101.0, 0.0);
    let heli_full = w.spawn_match_unit(UnitKind::Helicopter, 0, 0, 104.0, 100.0, 0.0);

    let ai = w.units.index_of(heli_a).unwrap();
    let bi_u = w.units.index_of(heli_b).unwrap();
    w.units.rocket_count[ai] = 0;
    w.units.flags[ai] |= UNIT_FLAG_LOW_AMMO;
    w.units.rocket_count[bi_u] = 0;
    w.units.flags[bi_u] |= UNIT_FLAG_LOW_AMMO;

    // 1. heli_a starts reloading on pad1, then player moves heli_a away mid-reload!
    w.apply_player_command(PlayerCommand::HelipadReload {
        player_id: 0,
        heli_ids: vec![heli_a],
        helipad_id: pad1,
        shift_queue: false,
    });
    for _ in 0..25 {
        w.step();
    }
    let p1_idx = w.buildings.index_of(pad1).unwrap();
    assert_eq!(w.buildings.reloading_heli_id[p1_idx], heli_a);
    let ai_mid = w.units.index_of(heli_a).unwrap();
    assert!(w.units.reload_progress[ai_mid] > 0.8);

    // Re-issuing HelipadReload on the SAME pad must NOT reset reload progress
    let prog_before_spam = w.units.reload_progress[ai_mid];
    w.apply_player_command(PlayerCommand::HelipadReload {
        player_id: 0,
        heli_ids: vec![heli_a],
        helipad_id: pad1,
        shift_queue: false,
    });
    assert!(
        (w.units.reload_progress[w.units.index_of(heli_a).unwrap()] - prog_before_spam).abs()
            < 1e-5,
        "spamming ReturnToHelipad on the same pad should preserve reload_progress"
    );

    // Now move heli_a away mid-reload (stays ALIVE!) -> must immediately release pad1 & clear reload_progress!
    w.apply_player_command(PlayerCommand::Move {
        player_id: 0,
        unit_ids: vec![heli_a],
        x: 100.0,
        z: 84.0,
        shift_queue: false,
    });
    assert_eq!(
        w.buildings.reloading_heli_id[p1_idx], 0,
        "moving a reloading helicopter away must immediately release the Helipad slot"
    );
    assert_eq!(
        w.units.reload_progress[w.units.index_of(heli_a).unwrap()],
        0.0,
        "moving away must clear stale reload_progress"
    );

    // 2. Now heli_b (empty) reloads cleanly on pad1!
    w.apply_player_command(PlayerCommand::HelipadReload {
        player_id: 0,
        heli_ids: vec![heli_b],
        helipad_id: pad1,
        shift_queue: false,
    });
    for _ in 0..120 {
        w.step();
    }
    let bi_after = w.units.index_of(heli_b).unwrap();
    assert_eq!(
        w.units.rocket_count[bi_after],
        defaults().helicopter.max_rockets,
        "heli_b must reload cleanly on unoccupied pad1 after heli_a moved away"
    );
    assert_eq!(w.units.flags[bi_after] & UNIT_FLAG_LOW_AMMO, 0);

    // 3. Exact tick-24381 bug-report state recovery: pre-corrupted stale `reloading_heli_id`
    //    pointing to a live full-ammo heli 11 tiles away with stale `reload_progress = 1.60`
    let bi_b = w.units.index_of(heli_b).unwrap();
    w.units.rocket_count[bi_b] = 0;
    w.units.flags[bi_b] |= UNIT_FLAG_LOW_AMMO;
    w.units.pos_x[bi_b] = 101.7;
    w.units.pos_z[bi_b] = 100.1;
    let fi = w.units.index_of(heli_full).unwrap();
    w.units.pos_x[fi] = 102.0;
    w.units.pos_z[fi] = 89.0;
    w.units.rocket_count[fi] = defaults().helicopter.max_rockets;
    w.units.reload_progress[fi] = 1.60;
    w.units.order_queue[fi].clear();
    w.buildings.reloading_heli_id[p1_idx] = heli_full;
    w.apply_player_command(PlayerCommand::HelipadReload {
        player_id: 0,
        heli_ids: vec![heli_b],
        helipad_id: pad1,
        shift_queue: false,
    });
    for _ in 0..120 {
        w.step();
    }
    assert_eq!(
        w.units.reload_progress[w.units.index_of(heli_full).unwrap()],
        0.0,
        "stale reload_progress on idle heli must be cleared"
    );
    assert_eq!(
        w.units.rocket_count[w.units.index_of(heli_b).unwrap()],
        defaults().helicopter.max_rockets,
        "empty heli on pad with leaked slot must reclaim slot and reload to 8/8 rockets"
    );

    // 4. Auto-assign (`helipad_id == 0`, hotkey R) with mixed full + 2 empty helis & 2 pads:
    //    skips full heli and spreads the 2 empty helis across pad1 + pad2 simultaneously!
    let ai2 = w.units.index_of(heli_a).unwrap();
    let bi2 = w.units.index_of(heli_b).unwrap();
    w.units.rocket_count[ai2] = 0;
    w.units.rocket_count[bi2] = 0;
    w.units.pos_x[ai2] = 100.5;
    w.units.pos_z[ai2] = 101.0;
    w.units.pos_x[bi2] = 101.5;
    w.units.pos_z[bi2] = 101.0;
    w.apply_player_command(PlayerCommand::HelipadReload {
        player_id: 0,
        heli_ids: vec![heli_full, heli_a, heli_b],
        helipad_id: 0,
        shift_queue: false,
    });
    assert!(
        w.units.order_queue[w.units.index_of(heli_full).unwrap()].is_empty(),
        "hotkey R auto-reload should skip full-ammo helicopters"
    );
    let ord_a = w.units.order_queue[w.units.index_of(heli_a).unwrap()]
        .front()
        .copied();
    let ord_b = w.units.order_queue[w.units.index_of(heli_b).unwrap()]
        .front()
        .copied();
    assert_ne!(
        ord_a, ord_b,
        "hotkey R should spread 2 empty helicopters across 2 free Helipads (pad1={pad1}, pad2={pad2})"
    );
    for _ in 0..140 {
        w.step();
    }
    assert_eq!(
        w.units.rocket_count[w.units.index_of(heli_a).unwrap()],
        defaults().helicopter.max_rockets
    );
    assert_eq!(
        w.units.rocket_count[w.units.index_of(heli_b).unwrap()],
        defaults().helicopter.max_rockets
    );
}

#[test]
fn helicopter_smart_rocket_discipline_retreat_nose_unlock_ballistic_lead_and_proximity_fuze() {
    use std::f32::consts::PI;

    // 1. Smart Rocket Discipline: Heli auto-engaging Infantry uses chin gun ONLY (0 rockets fired!)
    let mut w = new_open_arena();
    let heli = w.spawn_match_unit(UnitKind::Helicopter, 0, 0, 100.0, 120.0, 0.0);
    let inf = w.spawn_match_unit(UnitKind::Infantry, 1, 1, 112.0, 120.0, PI);
    let inf_i = w.units.index_of(inf).unwrap();
    w.units.hp[inf_i] = 500.0; // tanky dummy infantry
    w.units.max_hp[inf_i] = 500.0;
    for _ in 0..30 {
        w.step();
    }
    assert_eq!(
        w.units.rocket_count[w.units.index_of(heli).unwrap()],
        defaults().helicopter.max_rockets,
        "Helicopter must NOT auto-fire rockets at Infantry (chin gun only)"
    );
    assert!(
        w.units.hp[w.units.index_of(inf).unwrap()] < 500.0,
        "Helicopter chin gun should still damage Infantry"
    );

    // Explicit AttackEntity on Infantry DOES allow rockets!
    w.apply_player_command(PlayerCommand::AttackEntity {
        player_id: 0,
        unit_ids: vec![heli],
        target_id: inf,
        shift_queue: false,
    });
    for _ in 0..20 {
        w.step();
    }
    assert!(
        w.units.rocket_count[w.units.index_of(heli).unwrap()] < defaults().helicopter.max_rockets,
        "Explicit AttackEntity on Infantry should allow Helicopter rockets"
    );

    // 2. Release Nose-Lock on Retreat: fleeing 180° away from enemy Tank turns forward & runs at full speed!
    let mut wr = new_open_arena();
    let h_ret = wr.spawn_match_unit(UnitKind::Helicopter, 0, 0, 120.0, 120.0, 0.0);
    let _enemy_tank = wr.spawn_match_unit(UnitKind::Tank, 1, 1, 134.0, 120.0, PI);
    // Step 5 ticks so Heli locks onto enemy Tank to the East
    for _ in 0..5 {
        wr.step();
    }
    // Issue retreat Move order directly West (180° away from enemy Tank!)
    wr.apply_player_command(PlayerCommand::Move {
        player_id: 0,
        unit_ids: vec![h_ret],
        x: 60.0,
        z: 120.0,
        shift_queue: false,
    });
    // Step 60 ticks (3.0s): ~0.83s turn + ~2.17s full 10.5 speed >> reverse crawl (4.725 * 3 = 14.2 tiles)
    for _ in 0..60 {
        wr.step();
    }
    let hi = wr.units.index_of(h_ret).unwrap();
    let fled_dist = 120.0 - wr.units.pos_x[hi];
    let heading_err = crate::types::wrap_angle(wr.units.hull_heading[hi] - PI).abs();
    assert!(
        heading_err < 0.25,
        "Retreating Helicopter should rotate nose forward toward West (err={heading_err:.2} rad)"
    );
    assert!(
        fled_dist > 20.0,
        "Retreating Helicopter should flee at full speed, not 45% reverse-crawl (fled={fled_dist:.2})"
    );

    // 3. 1st-Order Ballistic Velocity Lead for Tank shell vs moving target
    let mut wl = new_open_arena();
    let tank = wl.spawn_match_unit(UnitKind::Tank, 0, 0, 100.0, 120.0, 0.0);
    let mover = wl.spawn_match_unit(
        UnitKind::Tank,
        1,
        1,
        126.0,
        120.0,
        std::f32::consts::FRAC_PI_2,
    );
    let mi = wl.units.index_of(mover).unwrap();
    wl.units.vel_x[mi] = 0.0;
    wl.units.vel_z[mi] = 5.4; // moving South at full Tank speed
    wl.refresh_spatial_and_fow();
    let ti = wl.units.index_of(tank).unwrap();
    let lead_aim = acquire_and_plan_fire_detailed(
        defaults(),
        ti,
        wl.tick,
        &wl.units,
        &wl.buildings,
        &wl.spatial,
        &wl.fow,
        &wl.spotting,
        None,
        &[],
        0,
        &mut Vec::new(),
    )
    .expect("Tank should acquire moving enemy Tank")
    .aim_angle;
    assert!(
        lead_aim > 0.04 && lead_aim < 0.12,
        "2x-speed Tank ballistic lead should aim cleanly ahead (+Z) of South-moving target (~0.061 rad), got aim={lead_aim:.4} rad"
    );

    // 4. 1.8-tile Proximity Fuze on Helicopter air-to-air rocket passing 1.65 tiles off-center of enemy Heli
    let mut wp = new_open_arena();
    let enemy_heli = wp.spawn_match_unit(UnitKind::Helicopter, 1, 1, 120.0, 121.65, PI);
    let ehi = wp.units.index_of(enemy_heli).unwrap();
    let ey = wp.units.pos_y[ehi];
    let hp0 = wp.units.hp[ehi];
    wp.projectiles.spawn_ordnance(ProjectileSpawn {
        x: 115.0,
        y: ey,
        z: 120.0,
        vx: 34.0,
        vy: 0.0,
        vz: 0.0,
        kind: ProjectileKind::HeliRocket,
        team: 0,
        owner: 0,
        source_id: 99999,
        damage: 90.0,
        splash_radius: defaults().weapons.heli_rocket.splash_radius.unwrap(),
        siege_mult: 1.15,
        hits_air: true,
        max_age_sec: 1.0,
    });
    for _ in 0..8 {
        wp.step();
    }
    assert!(
        wp.units.hp[wp.units.index_of(enemy_heli).unwrap()] < hp0,
        "Heli air-to-air rocket passing within 1.8 tiles (1.65) must detonate via proximity fuze"
    );
}

#[test]
fn helipad_damaged_heli_dock_repair_even_with_full_rockets_reload_and_destroy_eject() {
    let mut w = new_open_arena();
    w.players[0].passive_income_per_sec = 0.0;
    w.players[0].credits = 1000.0;

    let pad = w.spawn_match_building(BuildingKind::Helipad, 0, 0, 120.0, 120.0, 1.0);
    let heli = w.spawn_match_unit(UnitKind::Helicopter, 0, 0, 122.0, 120.0, 0.0);
    let hi = w.units.index_of(heli).unwrap();
    // Full 8/8 rockets, but damaged HP (110 / 260)!
    assert_eq!(w.units.rocket_count[hi], defaults().helicopter.max_rockets);
    w.units.hp[hi] = 110.0;

    // Hotkey R (`helipad_id == 0`) MUST dock damaged Helicopter even when rockets are 8/8!
    w.apply_player_command(PlayerCommand::HelipadReload {
        player_id: 0,
        heli_ids: vec![heli],
        helipad_id: 0,
        shift_queue: false,
    });
    for _ in 0..5 {
        w.step();
    }
    assert_ne!(
        w.units.flags[w.units.index_of(heli).unwrap()] & UNIT_FLAG_DOCKED,
        0,
        "Damaged Helicopter with 8/8 rockets must dock inside Helipad"
    );
    // Step 110 ticks (5.5s; 230 HP @ 50 HP/s = 4.6s) -> fully repaired & auto-exited!
    for _ in 0..110 {
        w.step();
    }
    let hi2 = w.units.index_of(heli).unwrap();
    assert!(
        (w.units.hp[hi2] - defaults().units.helicopter.max_hp).abs() < 0.1,
        "Helipad should repair Helicopter to 100% HP"
    );
    assert_eq!(
        w.units.flags[hi2] & UNIT_FLAG_DOCKED,
        0,
        "Helicopter should auto-exit once full HP & rockets"
    );

    // Eject button (`eject_docked_unit`) while both reloading & repairing
    w.units.hp[hi2] = 120.0;
    w.units.rocket_count[hi2] = 0;
    w.units.pos_x[hi2] = 121.0;
    w.units.pos_z[hi2] = 120.0;
    w.order_repair_at_building(0, &[heli], pad, false);
    for _ in 0..5 {
        w.step();
    }
    assert_ne!(
        w.units.flags[w.units.index_of(heli).unwrap()] & UNIT_FLAG_DOCKED,
        0
    );
    assert!(w.eject_docked_unit(0, pad));
    assert_eq!(
        w.units.flags[w.units.index_of(heli).unwrap()] & UNIT_FLAG_DOCKED,
        0
    );
    assert_eq!(
        w.buildings.reloading_heli_id[w.buildings.index_of(pad).unwrap()],
        0
    );
}

#[test]
fn kill_tracking_records_victim_kind_and_cause() {
    let mut world = World::new_match(MatchConfig::on_proving_ground(2));
    let (hx, hz) = world
        .terrain
        .find_nearest_passable(UnitKind::Tank, 46.0, 210.0, 12);
    world.spawn_match_unit(UnitKind::Helicopter, 0, 0, hx, hz, 0.0);
    let tank = world.spawn_match_unit(UnitKind::Tank, 1, 1, hx + 16.0, hz, 0.0);
    let ti = world.units.index_of(tank).unwrap();
    world.units.hp[ti] = 60.0;
    for _ in 0..200 {
        world.step();
        if world.units.index_of(tank).is_none() {
            break;
        }
    }
    assert!(
        world.units.index_of(tank).is_none(),
        "the rockets should kill the Tank"
    );
    let deaths = world.counters.deaths;
    assert_eq!(
        deaths[1][UnitKind::Tank as usize][KillCause::HeliRocket as usize],
        1
    );
    assert_eq!(deaths[1].iter().flatten().sum::<u32>(), 1);
    assert_eq!(deaths[0].iter().flatten().sum::<u32>(), 0);
    assert_eq!(world.counters.friendly_deaths, [[0; 4]; 2]);
}

#[test]
fn kill_tracking_records_bazooka_and_crush_and_friendly_fire() {
    let mut world = World::new_match(MatchConfig::on_proving_ground(2));
    let (hx, hz) = world
        .terrain
        .find_nearest_passable(UnitKind::Tank, 60.0, 210.0, 12);
    // Fortified Infantry shoots down a low-HP enemy Helicopter with a Bazooka.
    let inf = world.spawn_match_unit(UnitKind::Infantry, 0, 0, hx, hz, 0.0);
    let ii = world.units.index_of(inf).unwrap();
    world.units.stationary_sec[ii] = 5.0;
    let heli = world.spawn_match_unit(UnitKind::Helicopter, 1, 1, hx + 18.0, hz, 0.0);
    let hi = world.units.index_of(heli).unwrap();
    world.units.hp[hi] = 40.0;
    world.units.rocket_count[hi] = 0;

    for _ in 0..200 {
        world.step();
        if world.units.index_of(heli).is_none() {
            break;
        }
    }
    assert!(
        world.units.index_of(heli).is_none(),
        "bazooka should shoot down Helicopter"
    );
    assert_eq!(
        world.counters.deaths[1][UnitKind::Helicopter as usize][KillCause::Bazooka as usize],
        1
    );
    assert_eq!(world.counters.friendly_deaths, [[0; 4]; 2]);
}

#[test]
fn helicopter_turns_for_long_off_axis_moves_ignores_side_rear_targets_and_flies_forward_to_helipad()
{
    use crate::types::wrap_angle;
    use std::f32::consts::{FRAC_PI_2, PI};

    // 1. Short pullback (<= 12t) keeps nose on target East and reverses.
    let mut w_short = new_open_arena();
    let h_short = w_short.spawn_match_unit(UnitKind::Helicopter, 0, 0, 120.0, 120.0, 0.0);
    let _tank_e = w_short.spawn_match_unit(UnitKind::Tank, 1, 1, 136.0, 120.0, PI);
    for _ in 0..3 {
        w_short.step();
    }
    w_short.apply_player_command(PlayerCommand::Move {
        player_id: 0,
        unit_ids: vec![h_short],
        x: 111.0, // 9 tiles behind <= 12t reverse_max_dist
        z: 120.0,
        shift_queue: false,
    });
    for _ in 0..20 {
        w_short.step();
    }
    let hi = w_short.units.index_of(h_short).unwrap();
    assert!(
        wrap_angle(w_short.units.hull_heading[hi] - 0.0).abs() < 0.25,
        "Short pullback (9t <= 12t) should keep nose aimed East (hull={:.2})",
        w_short.units.hull_heading[hi]
    );
    assert!(
        w_short.units.pos_x[hi] < 118.0,
        "Short pullback should reverse West (pos_x={:.2})",
        w_short.units.pos_x[hi]
    );

    // 2. Long sideways move (> 12t) turns nose South, flies fast, ignores tank to the East,
    //    and STILL engages a tank ahead along the flight path (South)!
    let mut w_side = new_open_arena();
    let h_side = w_side.spawn_match_unit(UnitKind::Helicopter, 0, 0, 120.0, 120.0, 0.0);
    let east_tank = w_side.spawn_match_unit(UnitKind::Tank, 1, 1, 135.0, 120.0, PI);
    let south_tank = w_side.spawn_match_unit(UnitKind::Tank, 1, 1, 122.0, 149.0, -FRAC_PI_2);
    let ei = w_side.units.index_of(east_tank).unwrap();
    let si = w_side.units.index_of(south_tank).unwrap();
    w_side.units.weapon_cd[ei] = 100.0;
    w_side.units.weapon_cd[si] = 100.0;
    w_side.refresh_spatial_and_fow();
    let east_hp0 = w_side.units.hp[ei];
    let south_hp0 = w_side.units.hp[si];
    w_side.apply_player_command(PlayerCommand::Move {
        player_id: 0,
        unit_ids: vec![h_side],
        x: 120.0,
        z: 165.0, // 45 tiles South (> 12t)
        shift_queue: false,
    });
    for _ in 0..45 {
        w_side.step();
    }
    let hi = w_side.units.index_of(h_side).unwrap();
    assert!(
        w_side.units.pos_z[hi] > 138.0,
        "Long sideways move (>12t) should turn South and fly fast (pos_z={:.2})",
        w_side.units.pos_z[hi]
    );
    assert!(
        wrap_angle(w_side.units.hull_heading[hi] - FRAC_PI_2).abs() < 0.35,
        "Long sideways move should point nose South (hull={:.2})",
        w_side.units.hull_heading[hi]
    );
    assert_eq!(
        w_side.units.hp[w_side.units.index_of(east_tank).unwrap()],
        east_hp0,
        "Helicopter flying South must ignore off-arc enemy Tank to the East"
    );
    assert!(
        w_side.units.hp[w_side.units.index_of(south_tank).unwrap()] < south_hp0,
        "Helicopter flying South should still engage enemy Tank in its forward flight arc"
    );

    // 3. Returning to Helipad for repair (even at short distance <= 12t behind) must NEVER fly
    //    sideways or in reverse, and must ignore enemies behind/beside it!
    let mut w_pad = new_open_arena();
    let pad = w_pad.spawn_match_building(BuildingKind::Helipad, 0, 0, 100.0, 120.0, 1.0);
    // Helicopter at (110, 120) facing East (0 rad): Helipad is 10 tiles behind (< 12t!),
    // while enemy Tank is 12 tiles ahead to the East.
    let h_pad = w_pad.spawn_match_unit(UnitKind::Helicopter, 0, 0, 110.0, 120.0, 0.0);
    let _tank_bait = w_pad.spawn_match_unit(UnitKind::Tank, 1, 1, 122.0, 120.0, PI);
    let hpi = w_pad.units.index_of(h_pad).unwrap();
    w_pad.units.hp[hpi] = 150.0; // damaged -> needs repair even with full rockets
    for _ in 0..3 {
        w_pad.step();
    }
    w_pad.apply_player_command(PlayerCommand::RepairAtBuilding {
        player_id: 0,
        unit_ids: vec![h_pad],
        building_id: pad,
        shift_queue: false,
    });
    let mut saw_forward_flight = false;
    for _ in 0..60 {
        w_pad.step();
        let hi = w_pad.units.index_of(h_pad).unwrap();
        if (w_pad.units.flags[hi] & UNIT_FLAG_DOCKED) != 0 {
            break;
        }
        let spd = w_pad.units.vel_x[hi].hypot(w_pad.units.vel_z[hi]);
        if spd > 1.0 {
            let move_dir = w_pad.units.vel_z[hi].atan2(w_pad.units.vel_x[hi]);
            let off_axis = wrap_angle(move_dir - w_pad.units.hull_heading[hi]).abs();
            assert!(
                off_axis < 0.9,
                "Helicopter returning to helipad must not fly sideways/reverse (off_axis={off_axis:.2} rad, spd={spd:.2})"
            );
            saw_forward_flight = true;
        }
    }
    assert!(
        saw_forward_flight,
        "Helicopter should turn and fly nose-forward toward the helipad"
    );
    let hi_end = w_pad.units.index_of(h_pad).unwrap();
    assert_ne!(
        w_pad.units.flags[hi_end] & UNIT_FLAG_DOCKED,
        0,
        "Damaged helicopter should reach and dock at the helipad cleanly"
    );
}
