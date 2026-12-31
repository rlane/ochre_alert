//! Which unit beats which.

use super::support::*;
use crate::combat::{acquire_and_plan_fire_detailed, execute_fire_actions};
use crate::types::{
    UNIT_FLAG_FORTIFIED, UNIT_FLAG_GARRISONED, UNIT_FLAG_LOW_AMMO, UNIT_FLAG_MOVING,
    UNIT_FLAG_STEALTH,
};
use crate::*;

#[test]
fn rps_1_close_range_infantry_defeat_tank_with_bazookas() {
    let mut w = new_open_arena();
    let cx = 128.0_f32;
    let cz = 128.0_f32;

    // 1 Tank (team 1) at center facing west
    let _tank = w.spawn_match_unit(UnitKind::Tank, 1, 1, cx, cz, std::f32::consts::PI);

    // 4 fortified Infantry (team 0) flanking the Tank's sides & rear (exploiting #19 directional armor;
    // only fortified or garrisoned Infantry can fire Bazookas!)
    let offsets = [-2.2_f32, -1.2, 1.2, 2.2];
    for &ang in &offsets {
        let ix = cx - 5.0 * ang.cos();
        let iz = cz + 5.0 * ang.sin();
        let uid = w.spawn_match_unit(UnitKind::Infantry, 0, 0, ix, iz, 0.0);
        let ui = w.units.index_of(uid).unwrap();
        w.units.flags[ui] |= UNIT_FLAG_FORTIFIED;
    }
    w.refresh_spatial_and_fow();

    let mut bazookas_fired = 0usize;
    let mut tank_died_tick = None;
    for t in 1..=240 {
        w.step();
        bazookas_fired +=
            w.fx.ballistics
                .iter()
                .filter(|b| b.kind == ProjectileKind::Bazooka && b.team == 0)
                .count();
        if alive_count(&w, 1, UnitKind::Tank) == 0 {
            tank_died_tick = Some(t);
            break;
        }
    }

    let inf_left = alive_count(&w, 0, UnitKind::Infantry);
    assert!(
        tank_died_tick.is_some(),
        "4 close-range Infantry should destroy 1 Tank within 12s"
    );
    assert!(
        bazookas_fired >= 6,
        "Infantry should use bazookas against Tank, got {bazookas_fired}"
    );
    assert!(
        inf_left >= 2,
        "At least 2 of 4 close-range Infantry should survive killing 1 Tank, got {inf_left}"
    );
}

#[test]
fn rps_2_long_range_tank_outranges_and_defeats_fortified_infantry() {
    let mut w = new_open_arena();
    // 2 Fortified Infantry at 28.6 tiles (strictly outside 28-tile bazooka range, inside 30-tile Tank sight & 36-tile Tank range)
    let tank_id = w.spawn_match_unit(UnitKind::Tank, 0, 0, 99.5, 128.0, 0.0);

    let inf_a = w.spawn_match_unit(UnitKind::Infantry, 1, 1, 128.0, 126.2, std::f32::consts::PI);
    let inf_b = w.spawn_match_unit(UnitKind::Infantry, 1, 1, 128.0, 129.8, std::f32::consts::PI);
    for uid in [inf_a, inf_b] {
        let ui = w.units.index_of(uid).unwrap();
        w.units.flags[ui] |= UNIT_FLAG_FORTIFIED;
    }
    w.refresh_spatial_and_fow();

    // #18: Tank shells are very ineffective against fortified Infantry (~0.10x raw damage),
    // so fortified Infantry survive many shells (> 20s) while Tank safely outranges them at 29.5 tiles.
    let mut shells_fired = 0usize;
    for _ in 1..=400 {
        w.step();
        shells_fired +=
            w.fx.ballistics
                .iter()
                .filter(|b| b.kind == ProjectileKind::TankShell && b.team == 0)
                .count();
    }
    assert!(
        shells_fired >= 7,
        "Tank at 29.5 tiles should fire sustained shells, got {shells_fired}"
    );
    assert!(
        alive_count(&w, 1, UnitKind::Infantry) >= 1,
        "Fortified Infantry must survive sustained Tank shell bombardment (#18)"
    );
    let ti = w
        .units
        .index_of(tank_id)
        .expect("Tank should survive outranging Fortified Infantry");
    assert!(
        (w.units.hp[ti] - UnitKind::Tank.max_hp()).abs() < 1e-3,
        "Tank at 29.5 tiles should outrange 28-tile Infantry bazookas and take 0 dmg, hp={}",
        w.units.hp[ti]
    );
}

#[test]
fn rps_3_infantry_shred_helicopter_with_rifles() {
    let mut w = new_open_arena();
    let cx = 128.0_f32;
    let cz = 128.0_f32;

    // 1 loaded Helicopter (team 1) at center
    let _heli = w.spawn_match_unit(UnitKind::Helicopter, 1, 1, cx, cz, std::f32::consts::PI);

    // 4 fortified Infantry (team 0) spread along an arc 10 tiles away so a single rocket doesn't wipe all 4
    for &ang in &[-0.9_f32, -0.3, 0.3, 0.9] {
        let ix = cx - 10.0 * ang.cos();
        let iz = cz + 10.0 * ang.sin();
        let uid = w.spawn_match_unit(UnitKind::Infantry, 0, 0, ix, iz, 0.0);
        let ui = w.units.index_of(uid).unwrap();
        w.units.flags[ui] |= UNIT_FLAG_FORTIFIED;
    }
    w.refresh_spatial_and_fow();

    let mut rifle_shots = 0usize;
    let mut bazooka_shots = 0usize;
    let mut heli_died_tick = None;
    for t in 1..=200 {
        w.step();
        rifle_shots +=
            w.fx.shots
                .iter()
                .filter(|s| s.kind == ProjectileKind::RifleTracer && s.team == 0)
                .count();
        bazooka_shots +=
            w.fx.ballistics
                .iter()
                .filter(|b| b.kind == ProjectileKind::Bazooka && b.team == 0)
                .count();
        if alive_count(&w, 1, UnitKind::Helicopter) == 0 {
            heli_died_tick = Some(t);
            break;
        }
    }

    let inf_left = alive_count(&w, 0, UnitKind::Infantry);
    assert!(
        heli_died_tick.is_some(),
        "4 Infantry should shoot down 1 Helicopter cleanly with Bazookas"
    );
    assert_eq!(
        rifle_shots, 0,
        "#24: Infantry must NEVER fire rifles at Helicopters, got {rifle_shots}"
    );
    assert!(
        bazooka_shots >= 4,
        "#24: Infantry must engage Helicopters exclusively with Bazookas, got {bazooka_shots}"
    );
    assert!(
        inf_left >= 2,
        "At least 2 Infantry should survive downing 1 Helicopter, got {inf_left}"
    );
}

#[test]
fn rps_4_two_loaded_helicopters_destroy_tank_decisively() {
    let mut w = new_open_arena();
    let _tank = w.spawn_match_unit(UnitKind::Tank, 1, 1, 128.0, 128.0, std::f32::consts::PI);
    let h1 = w.spawn_match_unit(UnitKind::Helicopter, 0, 0, 118.0, 125.0, 0.0);
    let h2 = w.spawn_match_unit(UnitKind::Helicopter, 0, 0, 118.0, 131.0, 0.0);
    w.refresh_spatial_and_fow();

    let mut heli_gun_shots = 0usize;
    let mut tank_died_tick = None;
    for t in 1..=200 {
        w.step();
        heli_gun_shots +=
            w.fx.shots
                .iter()
                .filter(|s| s.kind == ProjectileKind::HeliGunTracer && s.team == 0)
                .count();
        if alive_count(&w, 1, UnitKind::Tank) == 0 {
            tank_died_tick = Some(t);
            break;
        }
    }

    let kill_tick = tank_died_tick.expect("2 loaded Helicopters should destroy 1 Tank decisively");
    assert!(
        kill_tick <= 120,
        "2 loaded Helicopters should destroy 1 Tank within 6s, took {kill_tick} ticks"
    );
    assert!(w.counters.heli_rockets_fired >= 4);
    assert!(
        heli_gun_shots >= 2,
        "Helicopters should also weave autocannon shots"
    );
    for hid in [h1, h2] {
        let hi = w.units.index_of(hid).expect("Helicopter should survive");
        assert!(
            (w.units.hp[hi] - UnitKind::Helicopter.max_hp()).abs() < 1e-3,
            "Tank cannot hit air; Helicopter should stay at full HP"
        );
    }
}

#[test]
fn rps_5_air_to_air_loaded_heli_beats_empty_heli_and_empty_fires_zero() {
    let mut w = new_open_arena();
    let loaded_id = w.spawn_match_unit(UnitKind::Helicopter, 0, 0, 120.0, 128.0, 0.0);
    let empty_id = w.spawn_match_unit(
        UnitKind::Helicopter,
        1,
        1,
        132.0,
        128.0,
        std::f32::consts::PI,
    );
    let ei = w.units.index_of(empty_id).unwrap();
    w.units.rocket_count[ei] = 0;
    w.units.flags[ei] |= UNIT_FLAG_LOW_AMMO;
    w.refresh_spatial_and_fow();

    let mut empty_team_shots = 0usize;
    let mut empty_died_tick = None;
    for t in 1..=200 {
        w.step();
        empty_team_shots += w.fx.shots.iter().filter(|s| s.team == 1).count();
        empty_team_shots += w.fx.ballistics.iter().filter(|b| b.team == 1).count();
        if w.units.index_of(empty_id).is_none() {
            empty_died_tick = Some(t);
            break;
        }
    }

    assert!(
        empty_died_tick.is_some(),
        "Loaded Helicopter should destroy empty Helicopter air-to-air"
    );
    assert_eq!(
        empty_team_shots, 0,
        "Empty Helicopter must fire 0 shots at enemy air"
    );
    let li = w
        .units
        .index_of(loaded_id)
        .expect("Loaded Helicopter should survive");
    assert!(
        (w.units.hp[li] - UnitKind::Helicopter.max_hp()).abs() < 1e-3,
        "Loaded Helicopter should take 0 dmg from empty Helicopter"
    );
    assert!(
        w.units.rocket_count[li] < defaults().helicopter.max_rockets,
        "Loaded Helicopter should consume air-to-air rockets"
    );
}

#[test]
fn rps_6_tank_siege_demolishes_garrisoned_civilian_building_and_ejects_low_hp() {
    let mut w = new_open_arena();
    let civ_id = w.spawn_match_building(
        BuildingKind::CivilianSmall,
        NEUTRAL_ID,
        NEUTRAL_ID,
        132.0,
        128.0,
        1.0,
    );
    let bi = w.buildings.index_of(civ_id).unwrap();

    // Garrison 4 team 1 Infantry inside the CivilianSmall building
    let mut inf_ids = Vec::new();
    for _ in 0..4 {
        let uid = w.spawn_match_unit(UnitKind::Infantry, 1, 1, 132.0, 128.0, std::f32::consts::PI);
        let ui = w.units.index_of(uid).unwrap();
        w.units.flags[ui] |= UNIT_FLAG_GARRISONED | UNIT_FLAG_STEALTH;
        w.units.garrison_building_id[ui] = civ_id;
        w.buildings.garrison_units[bi].push(uid);
        w.buildings.garrison_count[bi] += 1;
        inf_ids.push(uid);
    }

    // 2 Tanks (team 0) at 14 tiles (outside Infantry 13-tile bazooka range) siege the building
    let t1 = w.spawn_match_unit(UnitKind::Tank, 0, 0, 118.0, 125.5, 0.0);
    let t2 = w.spawn_match_unit(UnitKind::Tank, 0, 0, 118.0, 130.5, 0.0);
    w.refresh_spatial_and_fow();
    w.apply_player_command(PlayerCommand::AttackEntity {
        player_id: 0,
        unit_ids: vec![t1, t2],
        target_id: civ_id,
        shift_queue: false,
    });

    let mut collapse_event = None;
    for _ in 1..=300 {
        w.step();
        if let Some(ev) =
            w.fx.impacts
                .iter()
                .find(|e| e.is_building_collapse)
                .copied()
        {
            collapse_event = Some(ev);
            break;
        }
    }

    let ev = collapse_event.expect("2 Tanks should demolish garrisoned CivilianSmall within 15s");
    assert_eq!(ev.building_kind, BuildingKind::CivilianSmall as u8);
    assert_eq!(ev.footprint, [3, 3]);
    assert_eq!(w.counters.civilian_collapses, 1);
    // Some may have died before, from shells that got through the walls.
    let ejected = w.counters.ejected_infantry as usize;
    assert!((1..=4).contains(&ejected), "{ejected} ejected");

    let expected_eject_hp = UnitKind::Infantry.max_hp() * defaults().cover.collapse_hp;
    let mut surviving_ejected = 0usize;
    for uid in inf_ids {
        if let Some(ui) = w.units.index_of(uid) {
            assert_eq!(
                w.units.flags[ui] & UNIT_FLAG_GARRISONED,
                0,
                "Ejected Infantry must no longer be garrisoned"
            );
            assert!(
                w.units.hp[ui] <= expected_eject_hp + 0.01 && w.units.hp[ui] >= 10.0,
                "Ejected Infantry HP should be ~25% ({expected_eject_hp}), got {}",
                w.units.hp[ui]
            );
            surviving_ejected += 1;
        }
    }
    assert_eq!(
        surviving_ejected, ejected,
        "The garrisoned Infantry should eject at low HP"
    );
}

#[test]
fn rps_7_distance_based_accuracy_and_moving_spread_ordering() {
    // 1. Direct formula verification across Infantry Rifle & Tank Cannon
    let inf_close_stat = defaults().weapons.rifle.spread_angle(4.0, false);
    let inf_far_stat = defaults().weapons.rifle.spread_angle(15.0, false);
    let inf_far_mov = defaults().weapons.rifle.spread_angle(15.0, true);
    assert!(inf_close_stat < inf_far_stat && inf_far_stat < inf_far_mov);

    let tank_close_stat = defaults().weapons.tank_cannon.spread_angle(6.0, false);
    let tank_far_stat = defaults().weapons.tank_cannon.spread_angle(22.0, false);
    let tank_far_mov = defaults().weapons.tank_cannon.spread_angle(22.0, true);
    assert!(tank_close_stat < tank_far_stat && tank_far_stat < tank_far_mov);

    // 2. Statistical hit-rate verification over N = 200 live swept-ray shots
    let measure_hit_rate = |dist: f32, moving: bool| -> usize {
        let mut w = new_open_arena();
        let shooter = w.spawn_match_unit(UnitKind::Infantry, 0, 0, 100.0, 128.0, 0.0);
        let target = w.spawn_match_unit(
            UnitKind::Infantry,
            1,
            1,
            100.0 + dist,
            128.0,
            std::f32::consts::PI,
        );
        let si = w.units.index_of(shooter).unwrap();
        let ti = w.units.index_of(target).unwrap();
        if moving {
            w.units.flags[si] |= UNIT_FLAG_MOVING;
        }
        w.refresh_spatial_and_fow();

        let mut hits = 0usize;
        for tick in 1..=200u32 {
            w.units.weapon_cd[si] = 0.0;
            w.units.hp[ti] = UnitKind::Infantry.max_hp();
            w.fx.clear();
            let plan = acquire_and_plan_fire_detailed(
                defaults(),
                si,
                tick,
                &w.units,
                &w.buildings,
                &w.spatial,
                &w.fow,
                &w.spotting,
                None,
                &[],
                target,
                &mut Vec::new(),
            )
            .expect("target should be in range");
            if let Some(fire) = plan.action {
                execute_fire_actions(
                    defaults(),
                    w.tick,
                    &[fire],
                    &mut w.units,
                    &mut w.buildings,
                    &mut w.projectiles,
                    &w.terrain,
                    &w.spatial,
                    &mut w.fx,
                    &mut w.counters,
                );
            }
            if w.units.hp[ti] < UnitKind::Infantry.max_hp() {
                hits += 1;
            }
        }
        hits
    };

    let close_stat_hits = measure_hit_rate(4.0, false);
    let far_stat_hits = measure_hit_rate(15.0, false);
    let far_mov_hits = measure_hit_rate(15.0, true);

    assert!(
        close_stat_hits > far_stat_hits,
        "close stationary hits ({close_stat_hits}/200) must exceed far stationary ({far_stat_hits}/200)"
    );
    assert!(
        far_stat_hits > far_mov_hits,
        "far stationary hits ({far_stat_hits}/200) must exceed far moving ({far_mov_hits}/200)"
    );
    assert!(
        close_stat_hits >= 190,
        "point-blank stationary accuracy should be nearly 100%, got {close_stat_hits}/200"
    );
}

#[test]
fn balance_production_hp_halved_tank_turret_1_2_and_geometric_building_repair() {
    // 1. Production building HP -50% ONLY; civilian & oil derrick UNCHANGED
    assert!((BuildingKind::Barracks.max_hp() - 2000.0).abs() < 1e-3);
    assert!((BuildingKind::Factory.max_hp() - 3000.0).abs() < 1e-3);
    assert!((BuildingKind::Helipad.max_hp() - 2500.0).abs() < 1e-3);
    assert!((BuildingKind::CivilianSmall.max_hp() - 900.0).abs() < 1e-3);
    assert!((BuildingKind::CivilianLarge.max_hp() - 1800.0).abs() < 1e-3);
    assert!((BuildingKind::OilDerrick.max_hp() - 10_000.0).abs() < 1e-3);

    // 2. Tank turret traversal speed = 1.2 rad/s (~2.62s = ~53 ticks for 180°)
    assert!((defaults().tank.turret_turn_rate - 1.2).abs() < 1e-4);
    let mut wt = new_open_arena();
    let tank = wt.spawn_match_unit(UnitKind::Tank, 0, 0, 100.0, 128.0, 0.0);
    let _enemy = wt.spawn_match_unit(UnitKind::Tank, 1, 1, 80.0, 128.0, 0.0);
    let ti = wt.units.index_of(tank).unwrap();
    wt.units.weapon_cd[ti] = 99.0;
    wt.refresh_spatial_and_fow();
    // After 20 ticks (1.0s), turret should have rotated ~1.2 rad (far short of PI)
    for _ in 0..20 {
        wt.step();
    }
    let ti = wt.units.index_of(tank).unwrap();
    assert!(
        (wt.units.turret_heading[ti].abs() - 1.2).abs() < 0.15,
        "Tank turret after 1.0s should rotate ~1.2 rad, got {:.3}",
        wt.units.turret_heading[ti].abs()
    );
    // After 40 more ticks (3.0s total > 2.62s), turret should finish 180° traversal
    for _ in 0..40 {
        wt.step();
    }
    let ti = wt.units.index_of(tank).unwrap();
    assert!(
        crate::types::wrap_angle(wt.units.turret_heading[ti] - std::f32::consts::PI).abs() < 0.05,
        "Tank turret after 3.0s should complete 180° turn (got {:.3})",
        wt.units.turret_heading[ti]
    );

    // 3. Geometric diminishing returns on building repair: 1.0, 1.5, 1.75, 1.875
    assert!((engineer_building_repair_mult(0) - 0.0).abs() < 1e-5);
    assert!((engineer_building_repair_mult(1) - 1.0).abs() < 1e-5);
    assert!((engineer_building_repair_mult(2) - 1.5).abs() < 1e-5);
    assert!((engineer_building_repair_mult(3) - 1.75).abs() < 1e-5);
    assert!((engineer_building_repair_mult(4) - 1.875).abs() < 1e-5);

    // Verify live 1, 2, 3, 4 Engineer rates on both Factory AND friendly-garrisoned CivilianLarge
    for (is_civ, bkind, start_hp) in [
        (false, BuildingKind::Factory, 1000.0_f32),
        (true, BuildingKind::CivilianLarge, 400.0_f32),
    ] {
        for n_eng in 1..=4usize {
            let mut w = new_open_arena();
            w.players[0].credits = 5000.0;
            let (bteam, bowner) = if is_civ {
                (NEUTRAL_ID, NEUTRAL_ID)
            } else {
                (0, 0)
            };
            let bid = w.spawn_match_building(bkind, bteam, bowner, 120.0, 120.0, 1.0);
            let bi = w.buildings.index_of(bid).unwrap();
            w.buildings.hp[bi] = start_hp;
            if is_civ {
                let inf = w.spawn_match_unit(UnitKind::Infantry, 0, 0, 120.0, 120.0, 0.0);
                let ii = w.units.index_of(inf).unwrap();
                w.units.flags[ii] |= UNIT_FLAG_GARRISONED | UNIT_FLAG_STEALTH;
                w.units.garrison_building_id[ii] = bid;
                w.buildings.garrison_units[bi].push(inf);
                w.buildings.garrison_count[bi] = 1;
            }
            let offsets = [(4.2_f32, 0.0_f32), (-4.2, 0.0), (0.0, 4.2), (0.0, -4.2)];
            let mut engs = Vec::new();
            for &(ox, oz) in offsets.iter().take(n_eng) {
                engs.push(w.spawn_match_unit(
                    UnitKind::Engineer,
                    0,
                    0,
                    120.0 + ox,
                    120.0 + oz,
                    0.0,
                ));
            }
            w.apply_player_command(PlayerCommand::RepairOrAssist {
                player_id: 0,
                engineer_ids: engs,
                building_id: bid,
                shift_queue: false,
            });
            for _ in 0..20 {
                w.step();
            }
            let gained = w.buildings.hp[w.buildings.index_of(bid).unwrap()] - start_hp;
            let expected =
                defaults().repair.building_per_sec * engineer_building_repair_mult(n_eng);
            assert!(
                (gained - expected).abs() < 1.2,
                "bkind={bkind:?} n={n_eng}: expected {expected:.2} HP/s, got {gained:.2}"
            );
        }
    }
}
