//! Weapons, damage, line of fire and friendly fire.

use super::support::*;
use crate::types::{
    UNIT_FLAG_FORTIFIED, UNIT_FLAG_GARRISONED, UNIT_FLAG_STEALTH, UNIT_FLAG_SUPPRESSED,
};
use crate::*;

#[test]
fn full_friendly_fire_applies_to_splash_and_small_arms() {
    let mut world = World::new_match(MatchConfig::on_proving_ground(2));
    let (x, z) = world
        .terrain
        .find_nearest_passable(UnitKind::Tank, 48.0, 208.0, 12);

    // Spawn an in-flight Team 0 TankShell directly impacting next to a friendly Team 0 Infantry:
    // physical splash damage still applies full friendly fire unconditionally!
    let ally_inf = world.spawn_match_unit(UnitKind::Infantry, 0, 0, x + 10.0, z + 0.5, 0.0);
    let init_hp = world.units.hp[world.units.index_of(ally_inf).unwrap()];
    let ground_y = world.terrain.sample_height(x + 10.0, z);
    world.projectiles.spawn_ordnance(ProjectileSpawn {
        x: x + 10.2,
        y: ground_y + 0.15,
        z,
        vx: 10.0,
        vy: -12.0,
        vz: 0.0,
        kind: ProjectileKind::TankShell,
        team: 0,
        owner: 0,
        source_id: 9999,
        damage: 98.0,
        splash_radius: 2.7,
        siege_mult: 1.45,
        hits_air: false,
        max_age_sec: 0.5,
    });

    for _ in 0..5 {
        world.step();
        if world.counters.friendly_fire_hits >= 1 {
            break;
        }
    }
    assert!(
        world.counters.friendly_fire_hits >= 1,
        "physical splash detonation next to an ally must still apply full friendly fire"
    );
    let survived_damaged = world
        .units
        .index_of(ally_inf)
        .is_none_or(|idx| world.units.hp[idx] < init_hp);
    assert!(survived_damaged);
}

#[test]
fn unified_move_fires_while_moving_with_accuracy_penalty() {
    // 1. Moving spread penalty is strictly larger than stationary spread
    assert!(
        defaults().weapons.rifle.spread_angle(10.0, true)
            > defaults().weapons.rifle.spread_angle(10.0, false)
    );
    assert!(
        defaults().weapons.tank_cannon.spread_angle(14.0, true)
            > defaults().weapons.tank_cannon.spread_angle(14.0, false)
    );

    // 2. Tanks & Infantry under a normal Move order fire while continuing to advance
    let mut w = World::new_match(MatchConfig::on_proving_ground(2));
    let t0 = w.spawn_match_unit(UnitKind::Tank, 0, 0, 52.0, 200.0, 0.0);
    let i0 = w.spawn_match_unit(UnitKind::Infantry, 0, 0, 52.0, 203.0, 0.0);
    let _enemy = w.spawn_match_unit(UnitKind::Tank, 1, 1, 64.0, 201.0, std::f32::consts::PI);
    w.refresh_spatial_and_fow();

    let start_x = w.units.pos_x[w.units.index_of(t0).unwrap()];
    w.apply_player_command(PlayerCommand::Move {
        player_id: 0,
        unit_ids: vec![t0, i0],
        x: 82.0,
        z: 200.0,
        shift_queue: false,
    });

    let mut shots_while_moving = 0u32;
    for _ in 0..40 {
        w.step();
        if !w.fx.shots.is_empty() || !w.projectiles.is_empty() {
            shots_while_moving += 1;
        }
    }
    assert!(
        shots_while_moving > 0,
        "units under unified Move must fire automatically while moving"
    );
    if let Some(ti) = w.units.index_of(t0) {
        assert!(
            w.units.pos_x[ti] > start_x + 4.0,
            "Tank must keep advancing while firing on Move (start={start_x:.1}, now={:.1})",
            w.units.pos_x[ti]
        );
    }
}

#[test]
fn tank_turret_returns_forward_after_five_seconds_without_target() {
    use crate::types::wrap_angle;

    let mut w = World::new_match(MatchConfig::on_proving_ground(2));
    let tank_id = w.spawn_match_unit(UnitKind::Tank, 0, 0, 50.0, 206.0, 0.0);
    // Rotate turret 90° off-axis from hull (simulating having just finished engaging a flank enemy)
    let ti = w.units.index_of(tank_id).unwrap();
    w.units.hull_heading[ti] = 0.0;
    w.units.turret_heading[ti] = std::f32::consts::FRAC_PI_2;
    w.units.no_target_ticks[ti] = 0;

    // #4: When stopped, the turret stays pointed where it last aimed indefinitely (> 6s)!
    for _ in 0..130 {
        w.step();
    }
    let ti = w.units.index_of(tank_id).unwrap();
    assert!(
        wrap_angle(w.units.turret_heading[ti] - w.units.hull_heading[ti]).abs() > 1.2,
        "stopped Tank turret must NOT reset to forward while stationary"
    );

    // Once the Tank moves (`speed > 0.25`) for > 5.0s without a target, turret smoothly centers forward!
    w.apply_player_command(PlayerCommand::Move {
        player_id: 0,
        unit_ids: vec![tank_id],
        x: 115.0,
        z: 206.0,
        shift_queue: false,
    });
    for _ in 0..135 {
        w.step();
    }
    let ti = w.units.index_of(tank_id).unwrap();
    let err = wrap_angle(w.units.turret_heading[ti] - w.units.hull_heading[ti]).abs();
    assert!(
        err < 0.05,
        "Moving Tank turret must smoothly return to hull forward after 5 s without target (err={err:.3})"
    );
}

#[test]
fn smart_friendly_fire_avoidance_holds_fire_and_prefers_safe_target() {
    let mut w = World::new_match(MatchConfig::on_proving_ground(2));
    let (x, z) = w
        .terrain
        .find_nearest_passable(UnitKind::Tank, 48.0, 208.0, 12);

    // 1. Friendly Infantry stands right next to enemy Tank (inside Tank splash + LoF) -> Tank MUST hold fire
    let tank0 = w.spawn_match_unit(UnitKind::Tank, 0, 0, x, z, 0.0);
    let ally_inf = w.spawn_match_unit(UnitKind::Infantry, 0, 0, x + 10.0, z + 0.3, 0.0);
    let enemy_blocked = w.spawn_match_unit(UnitKind::Tank, 1, 1, x + 11.2, z, 0.0);
    // Keep ally & enemy stationary so we test pure FF discipline
    if let Some(ei) = w.units.index_of(enemy_blocked) {
        w.units.weapon_cd[ei] = 99.0;
    }
    if let Some(ai) = w.units.index_of(ally_inf) {
        w.units.weapon_cd[ai] = 99.0;
        w.units.secondary_cd[ai] = 99.0;
    }
    w.refresh_spatial_and_fow();

    for _ in 0..45 {
        w.step();
    }
    assert_eq!(
        w.counters.friendly_fire_hits, 0,
        "Tank must hold fire when friendly Infantry sits in line of fire / blast radius"
    );
    assert!(
        w.units.index_of(ally_inf).is_some(),
        "friendly Infantry must remain unharmed"
    );
    let ally_hp = w.units.hp[w.units.index_of(ally_inf).unwrap()];
    assert_eq!(ally_hp, UnitKind::Infantry.max_hp());

    // 2. Now spawn a second enemy Tank off to the flank with a SAFE firing lane -> Tank switches & fires!
    let enemy_safe = w.spawn_match_unit(UnitKind::Tank, 1, 1, x + 2.0, z - 12.0, 0.0);
    if let Some(ei) = w.units.index_of(enemy_safe) {
        w.units.weapon_cd[ei] = 99.0;
    }
    w.refresh_spatial_and_fow();
    let safe_init_hp = w.units.hp[w.units.index_of(enemy_safe).unwrap()];

    for _ in 0..60 {
        w.step();
    }
    assert_eq!(w.counters.friendly_fire_hits, 0, "still zero friendly fire");
    let safe_hp_after = w
        .units
        .index_of(enemy_safe)
        .map_or(0.0, |idx| w.units.hp[idx]);
    assert!(
        safe_hp_after < safe_init_hp,
        "Tank should engage the safe alternative enemy target (before={safe_init_hp}, after={safe_hp_after})"
    );
    let _ = tank0;
}

#[test]
fn point_blank_combat_does_not_panic_in_friendly_fire_check() {
    let mut w = World::new_match(MatchConfig::on_proving_ground(2));
    let (x, z) = w
        .terrain
        .find_nearest_passable(UnitKind::Infantry, 52.0, 206.0, 10);
    let _bldg = w.spawn_match_building(BuildingKind::Barracks, 0, 0, x - 4.0, z, 1.0);
    let inf0 = w.spawn_match_unit(UnitKind::Infantry, 0, 0, x, z, 0.0);
    let inf1 = w.spawn_match_unit(UnitKind::Infantry, 1, 1, x + 2.0, z, std::f32::consts::PI);
    // Place opposing Infantry point-blank (dist = 0.5 < 0.8) right next to a friendly Barracks
    let i0 = w.units.index_of(inf0).unwrap();
    let i1 = w.units.index_of(inf1).unwrap();
    w.units.pos_x[i1] = w.units.pos_x[i0] + 0.5;
    w.units.pos_z[i1] = w.units.pos_z[i0];
    w.refresh_spatial_and_fow();

    // Must never panic in `is_shot_safe_from_friendly_fire` clamp when dist < 0.8!
    for _ in 0..15 {
        w.step();
    }
}

#[test]
fn infantry_rifle_and_bazooka_originate_at_exact_weapon_tip() {
    use crate::combat::infantry_muzzle_world_pos;

    // 1. Rifle tracer origin vs enemy Infantry
    let mut w1 = new_open_arena();
    skip_reactions(&mut w1);
    let inf = w1.spawn_match_unit(UnitKind::Infantry, 0, 0, 120.0, 128.0, 0.0);
    let _enemy_inf =
        w1.spawn_match_unit(UnitKind::Infantry, 1, 1, 128.0, 134.0, std::f32::consts::PI);
    w1.refresh_spatial_and_fow();
    w1.step();

    let ui = w1.units.index_of(inf).unwrap();
    let expected_rifle = infantry_muzzle_world_pos(
        w1.units.pos_x[ui],
        w1.units.pos_y[ui],
        w1.units.pos_z[ui],
        w1.units.hull_heading[ui],
    );
    let shot = w1
        .fx
        .shots
        .iter()
        .find(|s| s.kind == ProjectileKind::RifleTracer && s.team == 0)
        .expect("Infantry should fire rifle tracer");
    let r_err = ((shot.origin[0] - expected_rifle[0]).powi(2)
        + (shot.origin[1] - expected_rifle[1]).powi(2)
        + (shot.origin[2] - expected_rifle[2]).powi(2))
    .sqrt();
    assert!(
        r_err < 1e-3,
        "Rifle tracer origin {:?} must match rendered weapon tip {:?} (err={r_err})",
        shot.origin,
        expected_rifle
    );

    // 2. Bazooka ordnance launch origin vs enemy Tank (skip react/aim to test muzzle geometry directly)
    let mut w2 = new_open_arena();
    skip_reactions(&mut w2);
    w2.vars.infantry.bazooka_react_min = 0.0;
    w2.vars.infantry.bazooka_react_max = 0.0;
    w2.vars.infantry.bazooka_aim_time = 0.0;
    let inf2 = w2.spawn_match_unit(UnitKind::Infantry, 0, 0, 120.0, 128.0, 0.0);
    let ui2_init = w2.units.index_of(inf2).unwrap();
    w2.units.flags[ui2_init] |= UNIT_FLAG_FORTIFIED;
    let enemy_tank = w2.spawn_match_unit(UnitKind::Tank, 1, 1, 127.0, 123.0, std::f32::consts::PI);
    let eti = w2.units.index_of(enemy_tank).unwrap();
    w2.units.weapon_cd[eti] = 10.0;
    w2.refresh_spatial_and_fow();
    w2.step();
    let baz_origin = w2
        .fx
        .ballistics
        .iter()
        .find(|b| b.kind == ProjectileKind::Bazooka && b.team == 0)
        .map(|b| b.origin)
        .expect("Fortified Infantry should fire bazooka at Tank immediately on tick 1");

    let ui2 = w2.units.index_of(inf2).unwrap();
    let expected_baz = infantry_muzzle_world_pos(
        w2.units.pos_x[ui2],
        w2.units.pos_y[ui2],
        w2.units.pos_z[ui2],
        w2.units.hull_heading[ui2],
    );
    let b_err = ((baz_origin[0] - expected_baz[0]).powi(2)
        + (baz_origin[1] - expected_baz[1]).powi(2)
        + (baz_origin[2] - expected_baz[2]).powi(2))
    .sqrt();
    assert!(
        b_err < 1e-3,
        "Bazooka launch origin {:?} must match rendered weapon tip {:?} (err={b_err})",
        baz_origin,
        expected_baz
    );
}

#[test]
fn explosive_splash_radius_and_aoe_damage_reduced_while_direct_hits_stay_strong() {
    {
        assert!(defaults().weapons.bazooka.splash_radius <= Some(1.40));
        assert!(defaults().weapons.tank_cannon.splash_radius <= Some(2.05));
        assert!(defaults().weapons.heli_rocket.splash_radius <= Some(2.10));
        assert!(defaults().weapons.splash.edge_mult <= 0.80);
    }

    let mut w = World::new_match(MatchConfig::on_proving_ground(2));
    let (cx, cz) = (128.0_f32, 128.0_f32);
    let direct_u = w.spawn_match_unit(UnitKind::Tank, 1, 1, cx, cz, 0.0);
    // Both stand beside the direct target, at legal spawn spacing: the hull of `near_u` is just
    // inside the 2.0 splash radius of the impact, and that of `far_u` is ~2.9 tiles away.
    let adjacent = 2.0 * UnitKind::Tank.radius() * 1.38 + 0.05;
    let near_u = w.spawn_match_unit(UnitKind::Tank, 1, 1, cx, cz + adjacent, 0.0);
    let far_u = w.spawn_match_unit(UnitKind::Tank, 1, 1, cx, cz - adjacent - 1.2, 0.0);

    let y = w.terrain.sample_height(cx, cz) + 0.5;
    w.projectiles.spawn_ordnance(ProjectileSpawn {
        kind: ProjectileKind::TankShell,
        owner: 0,
        team: 0,
        source_id: 0,
        x: cx - 1.5,
        y,
        z: cz,
        vx: 44.0,
        vy: 0.0,
        vz: 0.0,
        damage: 135.0,
        splash_radius: defaults().weapons.tank_cannon.splash_radius.unwrap(),
        siege_mult: 1.0,
        hits_air: false,
        max_age_sec: 1.0,
    });

    for _ in 0..6 {
        w.step();
    }

    let di = w.units.index_of(direct_u).unwrap();
    let ni = w.units.index_of(near_u).unwrap();
    let fi = w.units.index_of(far_u).unwrap();
    let direct_dmg = w.units.max_hp[di] - w.units.hp[di];
    let near_dmg = w.units.max_hp[ni] - w.units.hp[ni];
    let far_dmg = w.units.max_hp[fi] - w.units.hp[fi];

    assert!(
        direct_dmg >= 130.0,
        "direct Tank shell hit should remain full strength (~135), got {direct_dmg:.1}"
    );
    assert!(
        near_dmg > 10.0 && near_dmg < direct_dmg * 0.65,
        "nearby bystander should take reduced splash damage, got {near_dmg:.1} vs direct {direct_dmg:.1}"
    );
    assert!(
        far_dmg < 1e-3,
        "unit ~2.9 tiles from the impact should be outside reduced Tank splash radius (2.0), took {far_dmg:.1}"
    );
}

#[test]
fn unit_visibility_and_tank_cannon_range_increased_by_50_percent_with_full_flight_reach() {
    assert!((UnitKind::Engineer.vision_radius() - 21.6).abs() < 1e-3);
    assert!((UnitKind::Infantry.vision_radius() - 27.0).abs() < 1e-3);
    assert!((UnitKind::Tank.vision_radius() - 30.0).abs() < 1e-3);
    assert!((UnitKind::Helicopter.vision_radius() - 44.0).abs() < 1e-3);
    assert!((defaults().weapons.tank_cannon.range - 60.0).abs() < 1e-3);
    assert!(
        UnitKind::Tank.vision_radius() < defaults().weapons.tank_cannon.range,
        "Tank sight must stay shorter than Tank cannon range"
    );

    let mut w = new_open_arena();
    let (x0, z0) = (80.0_f32, 160.0_f32);
    let tank_id = w.spawn_match_unit(UnitKind::Tank, 0, 0, x0, z0, 0.0);
    // Forward spotter (Hold-Fire, fortified) spots enemy Tank at 58.0 tiles (> 30.0 Tank sight, < 60.0 range)
    let scout = w.spawn_match_unit(UnitKind::Infantry, 0, 0, x0 + 42.0, z0 + 18.0, 0.0);
    let si = w.units.index_of(scout).unwrap();
    w.units.flags[si] |= UNIT_FLAG_FORTIFIED | UNIT_FLAG_HOLD_FIRE;
    let enemy_id = w.spawn_match_unit(UnitKind::Tank, 1, 1, x0 + 58.0, z0, std::f32::consts::PI);
    let ei = w.units.index_of(enemy_id).unwrap();
    w.units.weapon_cd[ei] = 999.0; // keep spotter alive so we test pure 58-tile Tank shell reach!
    w.apply_player_command(PlayerCommand::AttackEntity {
        player_id: 0,
        unit_ids: vec![tank_id],
        target_id: enemy_id,
        shift_queue: false,
    });

    // Shells scatter at this distance, so allow for a few misses.
    let hp = |w: &World| w.units.hp[w.units.index_of(enemy_id).unwrap()];
    let init_hp = hp(&w);
    for _ in 0..800 {
        w.step();
        if hp(&w) < init_hp - 50.0 {
            break;
        }
    }
    let end_hp = hp(&w);
    assert!(
        end_hp < init_hp - 50.0,
        "Tank cannon at 58.0 tiles must fire and hit target (hp {init_hp} -> {end_hp})"
    );
}

// -----------------------------------------------------------------------
// 28-Item Wave Regression & Feature Tests
// -----------------------------------------------------------------------

#[test]
fn tank_shells_detonate_and_terminate_on_every_building_kind() {
    use crate::soa::ProjectileSpawn;

    let all_kinds = [
        BuildingKind::Barracks,
        BuildingKind::Factory,
        BuildingKind::Helipad,
        BuildingKind::CivilianSmall,
        BuildingKind::CivilianLarge,
        BuildingKind::OilDerrick,
    ];
    for bkind in all_kinds {
        // Test both center-line shot AND corner-grazing shot AND close-range shot!
        let (fx, fz) = bkind.footprint();
        let corner_z_off = (fz as f32) * 0.5 - 0.15;
        for (label, start_dx, z_off) in [
            ("center", -8.0_f32, 0.0_f32),
            ("corner", -8.0_f32, corner_z_off),
            ("point_blank", -(fx as f32) * 0.5 + 0.2, 0.0_f32),
        ] {
            let mut w = new_open_arena();
            let bx = 128.0_f32;
            let bz = 128.0_f32;
            let bid = w.spawn_match_building(bkind, 1, 1, bx, bz, 1.0);
            // Place a bystander unit safely behind the building (outside splash) to prove
            // the shell NEVER passes through the building and keeps flying!
            let behind_u = w.spawn_match_unit(
                UnitKind::Infantry,
                1,
                1,
                bx + (fx as f32) * 0.5 + 4.5,
                bz + z_off,
                0.0,
            );
            let init_bldg_hp = w.buildings.hp[w.buildings.index_of(bid).unwrap()];
            let init_behind_hp = w.units.hp[w.units.index_of(behind_u).unwrap()];
            w.refresh_spatial_and_fow();

            let y = w.terrain.sample_height(bx, bz) + 0.8;
            w.projectiles.spawn_ordnance(ProjectileSpawn {
                x: bx + start_dx,
                y,
                z: bz + z_off,
                vx: 44.0,
                vy: 0.4,
                vz: 0.0,
                kind: ProjectileKind::TankShell,
                team: 0,
                owner: 0,
                source_id: 99999,
                damage: 98.0,
                splash_radius: defaults().weapons.tank_cannon.splash_radius.unwrap(),
                siege_mult: 1.45,
                hits_air: false,
                max_age_sec: 1.5,
            });

            let mut impacted = false;
            let mut max_proj_x = f32::NEG_INFINITY;
            for _ in 0..12 {
                w.step();
                for &px in w.projectiles.pos_x.iter().take(w.projectiles.len()) {
                    max_proj_x = max_proj_x.max(px);
                }
                if w.fx
                    .impacts
                    .iter()
                    .any(|imp| imp.kind == ProjectileKind::TankShell)
                {
                    impacted = true;
                    assert_eq!(
                        w.projectiles.len(),
                        0,
                        "Tank shell hitting {bkind:?} ({label}) must immediately terminate on impact!"
                    );
                    break;
                }
            }
            assert!(impacted, "Tank shell must detonate on {bkind:?} ({label})");
            assert!(
                max_proj_x <= bx + (fx as f32) * 0.5 + 0.5,
                "Tank shell must NEVER fly past {bkind:?} ({label}): max_proj_x={max_proj_x:.2}"
            );
            if !bkind.is_indestructible() {
                let end_hp = w.buildings.hp[w.buildings.index_of(bid).unwrap()];
                assert!(
                    end_hp < init_bldg_hp - 50.0,
                    "Tank shell must damage {bkind:?} ({label}): {init_bldg_hp} -> {end_hp}"
                );
            }
            let behind_hp = w.units.hp[w.units.index_of(behind_u).unwrap()];
            assert!(
                (behind_hp - init_behind_hp).abs() < 1e-3,
                "Unit behind {bkind:?} ({label}) must NOT be hit by pass-through shell"
            );
        }
    }
}

#[test]
fn tank_shells_very_ineffective_against_fortified_infantry() {
    let mut w = new_open_arena();
    let unfort = w.spawn_match_unit(UnitKind::Infantry, 1, 1, 120.0, 120.0, 0.0);
    let fort = w.spawn_match_unit(UnitKind::Infantry, 1, 1, 120.0, 140.0, 0.0);
    let fi = w.units.index_of(fort).unwrap();
    w.units.flags[fi] |= UNIT_FLAG_FORTIFIED;

    let ui = w.units.index_of(unfort).unwrap();
    crate::combat::apply_ordnance_unit_damage(
        defaults(),
        &mut w.units,
        ui,
        98.0,
        ProjectileKind::TankShell,
        -1.0,
        0.0,
    );
    crate::combat::apply_ordnance_unit_damage(
        defaults(),
        &mut w.units,
        fi,
        98.0,
        ProjectileKind::TankShell,
        -1.0,
        0.0,
    );
    let unfort_dmg = 80.0 - w.units.hp[ui];
    let fort_dmg = 80.0 - w.units.hp[fi];
    assert!(
        (unfort_dmg - 80.0).abs() < 1e-3,
        "Unfortified Infantry should still be 1-shot by a direct Tank shell"
    );
    assert!(
        fort_dmg > 10.0 && fort_dmg < 13.5,
        "Fortified Infantry should take ~0.119x (~11.66) damage from a 98-dmg Tank shell, took {fort_dmg:.2}"
    );
    // Fortified Infantry survives 6 direct Tank shells in a row!
    for _ in 0..5 {
        crate::combat::apply_ordnance_unit_damage(
            defaults(),
            &mut w.units,
            fi,
            98.0,
            ProjectileKind::TankShell,
            -1.0,
            0.0,
        );
    }
    assert!(
        w.units.hp[fi] > 10.0,
        "Fortified Infantry must survive >= 7 direct Tank shells, remaining hp={:.2}",
        w.units.hp[fi]
    );
}

#[test]
fn directional_tank_armor_front_side_rear_all_ordnance() {
    use std::f32::consts::{FRAC_PI_2, PI};

    for (pkind, raw_dmg) in [
        (ProjectileKind::TankShell, 98.0_f32),
        (ProjectileKind::Bazooka, 68.0_f32),
        (ProjectileKind::HeliRocket, 90.0_f32),
    ] {
        let mut w = new_open_arena();
        // Projectile comes from WEST (`incoming_dx = -1.0, incoming_dz = 0.0`, angle = PI):
        // - Tank facing WEST (PI): Front hit (0°) -> 0.65x
        // - Tank facing NORTH (-PI/2): Side hit (90°) -> 1.15x
        // - Tank facing EAST (0.0): Rear hit (180°) -> 1.65x
        let t_front = w.spawn_match_unit(UnitKind::Tank, 1, 1, 120.0, 110.0, PI);
        let t_side = w.spawn_match_unit(UnitKind::Tank, 1, 1, 120.0, 128.0, -FRAC_PI_2);
        let t_rear = w.spawn_match_unit(UnitKind::Tank, 1, 1, 120.0, 146.0, 0.0);

        let i_f = w.units.index_of(t_front).unwrap();
        let i_s = w.units.index_of(t_side).unwrap();
        let i_r = w.units.index_of(t_rear).unwrap();

        crate::combat::apply_ordnance_unit_damage(
            defaults(),
            &mut w.units,
            i_f,
            raw_dmg,
            pkind,
            -1.0,
            0.0,
        );
        crate::combat::apply_ordnance_unit_damage(
            defaults(),
            &mut w.units,
            i_s,
            raw_dmg,
            pkind,
            -1.0,
            0.0,
        );
        crate::combat::apply_ordnance_unit_damage(
            defaults(),
            &mut w.units,
            i_r,
            raw_dmg,
            pkind,
            -1.0,
            0.0,
        );

        let d_front = 550.0 - w.units.hp[i_f];
        let d_side = 550.0 - w.units.hp[i_s];
        let d_rear = 550.0 - w.units.hp[i_r];

        assert!(
            (d_front - raw_dmg * 0.65).abs() < 0.05,
            "{pkind:?} front dmg mismatch: got {d_front:.2}, expected {:.2}",
            raw_dmg * 0.65
        );
        assert!(
            (d_side - raw_dmg * 1.15).abs() < 0.05,
            "{pkind:?} side dmg mismatch: got {d_side:.2}, expected {:.2}",
            raw_dmg * 1.15
        );
        assert!(
            (d_rear - raw_dmg * 1.65).abs() < 0.05,
            "{pkind:?} rear dmg mismatch: got {d_rear:.2}, expected {:.2}",
            raw_dmg * 1.65
        );
        assert!(d_front < d_side && d_side < d_rear);
    }
}

#[test]
fn infantry_only_shoot_helicopters_with_bazookas_zero_rifle() {
    let mut w = new_open_arena();
    let heli = w.spawn_match_unit(
        UnitKind::Helicopter,
        1,
        1,
        128.0,
        128.0,
        std::f32::consts::PI,
    );
    // Disable enemy Helicopter weapons so we cleanly isolate Infantry AA fire
    let hi = w.units.index_of(heli).unwrap();
    w.units.weapon_cd[hi] = 30.0;
    w.units.secondary_cd[hi] = 30.0;

    // 4 fortified Infantry at 10 tiles from Helicopter
    for k in 0..4 {
        let z = 122.0 + (k as f32) * 4.0;
        let uid = w.spawn_match_unit(UnitKind::Infantry, 0, 0, 118.0, z, 0.0);
        let ui = w.units.index_of(uid).unwrap();
        w.units.flags[ui] |= UNIT_FLAG_FORTIFIED;
    }
    w.refresh_spatial_and_fow();

    let mut rifle_shots = 0usize;
    let mut bazooka_shots = 0usize;
    let mut heli_killed = false;
    for _ in 0..160 {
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
            heli_killed = true;
            break;
        }
    }
    assert_eq!(
        rifle_shots, 0,
        "#24: Infantry must fire ZERO rifle shots at Helicopters"
    );
    assert!(
        bazooka_shots >= 4,
        "#24: Infantry must fire Bazookas at Helicopters"
    );
    assert!(
        heli_killed,
        "#24: Infantry Bazookas must reliably destroy Helicopters"
    );
}

#[test]
fn formation_tank_turret_recenters_forward_on_arrival_while_regular_stopped_tank_holds_aim() {
    use crate::types::wrap_angle;

    let mut w = new_open_arena();
    let form_tank = w.spawn_match_unit(UnitKind::Tank, 0, 0, 100.0, 120.0, 0.0);
    let idle_tank = w.spawn_match_unit(UnitKind::Tank, 0, 0, 100.0, 140.0, 0.0);
    // Point both turrets 90° off-axis (South) with fresh combat timer
    for tid in [form_tank, idle_tank] {
        let ti = w.units.index_of(tid).unwrap();
        w.units.turret_heading[ti] = std::f32::consts::FRAC_PI_2;
        w.units.no_target_ticks[ti] = 0;
    }

    // Order `form_tank` to a short FormationMove facing North (-PI/2)
    let (cx, cz, facing_rad, spacing) =
        crate::formation::drag_line_to_formation_params(110.0, 120.0, 110.0, 116.0);
    w.apply_player_command(PlayerCommand::FormationMove {
        player_id: 0,
        unit_ids: vec![form_tank],
        center_x: cx,
        center_z: cz,
        facing_rad,
        spacing,
        shift_queue: false,
    });

    // Drive to slot (~40 ticks), reset turret off-axis right on arrival to simulate post-combat arrival
    for _ in 0..80 {
        w.step();
    }
    let fti = w.units.index_of(form_tank).unwrap();
    assert_eq!(
        w.units.formation_arrived[fti], 1,
        "Formation Tank should record arrival"
    );
    w.units.turret_heading[fti] =
        wrap_angle(w.units.hull_heading[fti] + std::f32::consts::FRAC_PI_2);
    w.units.no_target_ticks[fti] = 0;

    // Wait 4.0s (80 ticks: 60 ticks idle + 20 ticks smooth turret turn) while completely stopped
    for _ in 0..85 {
        w.step();
    }

    let fti = w.units.index_of(form_tank).unwrap();
    let iti = w.units.index_of(idle_tank).unwrap();
    let form_turret_err = wrap_angle(w.units.turret_heading[fti] - w.units.hull_heading[fti]).abs();
    let idle_turret_err = wrap_angle(w.units.turret_heading[iti] - w.units.hull_heading[iti]).abs();
    assert!(
        form_turret_err < 0.08,
        "Stopped FormationSlot Tank must smoothly recenter turret to hull/formation forward after 3.0s (err={form_turret_err:.3})"
    );
    assert!(
        idle_turret_err > 1.2,
        "Regular non-formation stopped Tank must keep holding its last combat turret aim (err={idle_turret_err:.3})"
    );
}

#[test]
fn tank_shell_2x_speed_overhead_infantry_immunity_and_ff_garrisoned_civilian_tick11000() {
    assert!((defaults().weapons.tank_cannon.flight.unwrap().speed - 88.0).abs() < 1e-4);

    // 1. Overhead Infantry immunity: friendly Infantry mid-flight does NOT block Tank LOF
    //    and does NOT take direct-hit damage; shell flies overhead and hits enemy Tank at 22 tiles!
    let mut w = new_open_arena();
    skip_reactions(&mut w);
    let shooter = w.spawn_match_unit(UnitKind::Tank, 0, 0, 100.0, 128.0, 0.0);
    let mid_ally_inf = w.spawn_match_unit(UnitKind::Infantry, 0, 0, 110.0, 128.0, 0.0);
    let mid_enemy_inf =
        w.spawn_match_unit(UnitKind::Infantry, 1, 1, 114.0, 128.0, std::f32::consts::PI);
    let target_tank = w.spawn_match_unit(UnitKind::Tank, 1, 1, 122.0, 128.0, std::f32::consts::PI);
    for uid in [mid_ally_inf, mid_enemy_inf, target_tank] {
        let ui = w.units.index_of(uid).unwrap();
        w.units.weapon_cd[ui] = 99.0;
        w.units.secondary_cd[ui] = 99.0;
    }
    w.refresh_spatial_and_fow();
    w.apply_player_command(PlayerCommand::AttackEntity {
        player_id: 0,
        unit_ids: vec![shooter],
        target_id: target_tank,
        shift_queue: false,
    });

    w.step();
    let si = w.units.index_of(shooter).unwrap();
    assert_eq!(
        w.units.flags[si] & UNIT_FLAG_LOF_BLOCKED,
        0,
        "Friendly Infantry in mid-flight corridor must NOT block Tank firing"
    );
    assert_eq!(
        w.projectiles.len(),
        1,
        "Tank should fire immediately over overhead Infantry"
    );
    let proj_spd = w.projectiles.vel_x[0].hypot(w.projectiles.vel_z[0]);
    assert!(
        (proj_spd - 88.0).abs() < 0.5,
        "Tank shell speed must be 2x (88.0 tiles/s), got {proj_spd:.2}"
    );

    let init_target_hp = w.units.hp[w.units.index_of(target_tank).unwrap()];
    for _ in 0..10 {
        w.step();
    }
    assert_eq!(
        w.units.hp[w.units.index_of(mid_ally_inf).unwrap()],
        UnitKind::Infantry.max_hp(),
        "Overhead friendly Infantry must take 0 direct-hit damage from passing Tank shell"
    );
    assert_eq!(
        w.units.hp[w.units.index_of(mid_enemy_inf).unwrap()],
        UnitKind::Infantry.max_hp(),
        "Overhead enemy Infantry mid-flight must take 0 direct-hit damage from passing Tank shell"
    );
    assert!(
        w.units.hp[w.units.index_of(target_tank).unwrap()] < init_target_hp,
        "Tank shell passing over overhead Infantry must hit the enemy Tank beyond them"
    );

    // 2. Splash STILL damages enemy Infantry when Tank aims at them (ground impact detonation!)
    let mut ws = new_open_arena();
    skip_reactions(&mut ws);
    let t_splash = ws.spawn_match_unit(UnitKind::Tank, 0, 0, 100.0, 128.0, 0.0);
    let e_inf = ws.spawn_match_unit(UnitKind::Infantry, 1, 1, 118.0, 128.0, std::f32::consts::PI);
    let eii = ws.units.index_of(e_inf).unwrap();
    ws.units.weapon_cd[eii] = 99.0;
    ws.refresh_spatial_and_fow();
    let e_hp0 = ws.units.hp[ws.units.index_of(e_inf).unwrap()];
    for _ in 0..20 {
        ws.step();
    }
    let e_hp1 = ws.units.index_of(e_inf).map_or(0.0, |i| ws.units.hp[i]);
    assert!(
        e_hp1 < e_hp0,
        "Tank shell detonating at aimed ground impact point must splash-damage Infantry (before={e_hp0}, after={e_hp1})"
    );
    let _ = t_splash;

    // 3. Bug Report tick-11000 regression: Friendly-garrisoned neutral Civilian Building
    //    in direct firing corridor OR inside impact splash radius MUST hold fire & protect building!
    for case in ["corridor", "splash"] {
        let mut wf = new_open_arena();
        skip_reactions(&mut wf);
        let tank = wf.spawn_match_unit(UnitKind::Tank, 0, 0, 100.0, 128.0, 0.0);
        let (civ_x, enemy_x) = if case == "corridor" {
            (110.0_f32, 122.0_f32)
        } else {
            (118.0_f32, 120.5_f32)
        };
        let civ_id = wf.spawn_match_building(
            BuildingKind::CivilianSmall,
            NEUTRAL_ID,
            NEUTRAL_ID,
            civ_x,
            128.0,
            1.0,
        );
        let cbi = wf.buildings.index_of(civ_id).unwrap();
        let garr_inf = wf.spawn_match_unit(UnitKind::Infantry, 0, 0, civ_x, 128.0, 0.0);
        let gui = wf.units.index_of(garr_inf).unwrap();
        wf.units.flags[gui] |= UNIT_FLAG_GARRISONED | UNIT_FLAG_STEALTH;
        wf.units.garrison_building_id[gui] = civ_id;
        wf.units.weapon_cd[gui] = 99.0;
        wf.units.secondary_cd[gui] = 99.0;
        wf.buildings.garrison_units[cbi].push(garr_inf);
        wf.buildings.garrison_count[cbi] = 1;

        let enemy = wf.spawn_match_unit(UnitKind::Tank, 1, 1, enemy_x, 128.0, std::f32::consts::PI);
        let ei = wf.units.index_of(enemy).unwrap();
        wf.units.weapon_cd[ei] = 99.0;
        wf.refresh_spatial_and_fow();
        let civ_hp0 = wf.buildings.hp[wf.buildings.index_of(civ_id).unwrap()];

        for _ in 0..40 {
            wf.step();
        }
        let ti = wf.units.index_of(tank).unwrap();
        assert_ne!(
            wf.units.flags[ti] & UNIT_FLAG_LOF_BLOCKED,
            0,
            "tick-11000 ({case}): Tank must set UNIT_FLAG_LOF_BLOCKED when friendly-garrisoned Civilian Building is in {case}"
        );
        assert_eq!(
            wf.buildings.hp[wf.buildings.index_of(civ_id).unwrap()],
            civ_hp0,
            "tick-11000 ({case}): Tank must deal 0 friendly-fire damage to friendly-garrisoned Civilian Building"
        );
        assert_eq!(wf.counters.friendly_fire_hits, 0);
    }
}

#[test]
fn bugreport_tick16205_tank_forced_attack_hits_fortified_infantry_on_slope_and_gentle_rise() {
    // Case A: Exact tick-16205 slope — Red Tank at (216.08, 120.88, y=0.90) with explicit
    // AttackEntity order firing SW at Blue fortified Infantry at (209.34, 144.63, y=1.04).
    // Case B: Same engagement with a gentle +0.55 non-cliff convex ridge halfway between them.
    for (case_name, hump_height) in [
        ("tick16205_slope", 0.0_f32),
        ("gentle_convex_rise", 0.55_f32),
    ] {
        let mut w = new_open_arena();
        let width = w.terrain.width;
        let height = w.terrain.height;
        for iz in 0..height {
            let slope_y = (0.90 + ((iz as f32) - 120.88) * (0.14 / 23.75)).clamp(0.70, 1.30);
            let hump = if hump_height > 0.0 {
                let dz = (iz as f32) - 132.75;
                hump_height * (-dz * dz / 18.0).exp()
            } else {
                0.0
            };
            for ix in 0..width {
                w.terrain
                    .set_cell(ix, iz, TerrainCell::Open, slope_y + hump);
            }
        }

        let inf_id = w.spawn_match_unit(UnitKind::Infantry, 0, 0, 209.34, 144.63, -1.29);
        let inf_i = w.units.index_of(inf_id).unwrap();
        w.units.flags[inf_i] |= UNIT_FLAG_FORTIFIED;
        // Hold fire on Blue Infantry so it doesn't destroy the Red Tank before both shots land
        w.units.flags[inf_i] |= UNIT_FLAG_HOLD_FIRE;

        let tank_id = w.spawn_match_unit(UnitKind::Tank, 1, 1, 216.08, 120.88, 1.85);
        w.refresh_spatial_and_fow();

        w.apply_player_command(PlayerCommand::AttackEntity {
            player_id: 1,
            unit_ids: vec![tank_id],
            target_id: inf_id,
            shift_queue: false,
        });

        let mut closest_impact = f32::MAX;
        let mut shell_impacts = 0u32;
        for _ in 0..120 {
            w.step();
            for imp in &w.fx.impacts {
                if imp.kind == ProjectileKind::TankShell && imp.team == 1 {
                    shell_impacts += 1;
                    let d = (imp.pos[0] - 209.34).hypot(imp.pos[2] - 144.63);
                    closest_impact = closest_impact.min(d);
                }
            }
        }

        let inf_hp_after = w
            .units
            .index_of(inf_id)
            .map(|i| w.units.hp[i])
            .unwrap_or(0.0);
        assert!(
            shell_impacts >= 2,
            "{case_name}: Red Tank must fire at least 2 shells in 120 ticks (got {shell_impacts})"
        );
        assert!(
            closest_impact < 2.5,
            "{case_name}: Red Tank shell must land on Blue fortified Infantry instead of plowing into dirt halfway (closest_impact={closest_impact:.2})"
        );
        assert!(
            inf_hp_after < 76.0,
            "{case_name}: Blue fortified Infantry must take live splash damage from Tank shells (hp={inf_hp_after:.2})"
        );
    }
}

#[test]
fn tank_4_shell_ready_rack_reload_and_idle_refill() {
    use crate::combat::{execute_fire_actions, FireAction};
    use crate::soa::ProjectileSpawn;

    let mut w = new_open_arena();
    let tank = w.spawn_match_unit(UnitKind::Tank, 0, 0, 100.0, 128.0, 0.0);
    let ti = w.units.index_of(tank).unwrap();
    assert_eq!(w.units.ready_rack[ti], defaults().tank.ready_rack);

    let make_shell = |shooter_idx: usize| FireAction::SpawnOrdnance {
        shooter_idx,
        target_id: 0,
        consume_rocket: false,
        spawn: ProjectileSpawn {
            x: 101.2,
            y: 1.5,
            z: 128.0,
            vx: 88.0,
            vy: 1.0,
            vz: 0.0,
            kind: ProjectileKind::TankShell,
            team: 0,
            owner: 0,
            source_id: tank,
            damage: 98.0,
            splash_radius: 2.0,
            siege_mult: 1.45,
            hits_air: false,
            max_age_sec: 0.5,
        },
    };

    // Shots 1..=4 drain ready rack 4 -> 3 -> 2 -> 1 -> 0 at normal 2.4 s reload
    for expected_rem in [3u8, 2, 1, 0] {
        let idx = w.units.index_of(tank).unwrap();
        w.units.weapon_cd[idx] = 0.0;
        execute_fire_actions(
            defaults(),
            w.tick,
            &[make_shell(idx)],
            &mut w.units,
            &mut w.buildings,
            &mut w.projectiles,
            &w.terrain,
            &w.spatial,
            &mut w.fx,
            &mut w.counters,
        );
        assert_eq!(w.units.ready_rack[idx], expected_rem);
        assert!(
            is_about(
                w.units.weapon_cd[idx],
                defaults().weapons.tank_cannon.cooldown
            ),
            "Ready-rack shot must use 2.4 s reload, got {}",
            w.units.weapon_cd[idx]
        );
    }

    // Shot 5 with empty ready_rack == 0 uses 80% reload speed (2.4 / 0.80 = 3.0 s)
    let idx = w.units.index_of(tank).unwrap();
    w.units.weapon_cd[idx] = 0.0;
    execute_fire_actions(
        defaults(),
        w.tick,
        &[make_shell(idx)],
        &mut w.units,
        &mut w.buildings,
        &mut w.projectiles,
        &w.terrain,
        &w.spatial,
        &mut w.fx,
        &mut w.counters,
    );
    assert_eq!(w.units.ready_rack[idx], 0);
    assert!(
        is_about(w.units.weapon_cd[idx], 3.0),
        "Empty ready-rack shot must use 3.0 s reload (80% speed), got {}",
        w.units.weapon_cd[idx]
    );

    // Full suppression (s = 1.0) adds +25% Tank reload cooldown (3.0 * 1.25 = 3.75 s)
    w.units.weapon_cd[idx] = 0.0;
    w.units.suppression[idx] = 1.0;
    execute_fire_actions(
        defaults(),
        w.tick,
        &[make_shell(idx)],
        &mut w.units,
        &mut w.buildings,
        &mut w.projectiles,
        &w.terrain,
        &w.spatial,
        &mut w.fx,
        &mut w.counters,
    );
    assert!(
        is_about(w.units.weapon_cd[idx], 3.75),
        "Suppressed empty-rack Tank reload must be 3.75 s, got {}",
        w.units.weapon_cd[idx]
    );

    // Clear cooldown & suppression: idle Tank refills 1 shell every 3.5 s (70 ticks) up to 4
    w.units.weapon_cd[idx] = 0.0;
    w.units.suppression[idx] = 0.0;
    for _ in 0..69 {
        w.step();
    }
    assert_eq!(w.units.ready_rack[w.units.index_of(tank).unwrap()], 0);
    w.step(); // tick 70 = 3.5 s
    assert_eq!(w.units.ready_rack[w.units.index_of(tank).unwrap()], 1);
    for _ in 0..220 {
        w.step();
    }
    assert_eq!(
        w.units.ready_rack[w.units.index_of(tank).unwrap()],
        defaults().tank.ready_rack,
        "Idle Tank ready rack must refill smoothly up to max 4"
    );
}

#[test]
fn disable_hold_fire_on_taking_damage() {
    let mut w = new_open_arena();
    let inf_ray = w.spawn_match_unit(UnitKind::Infantry, 0, 0, 100.0, 128.0, 0.0);
    let inf_ord = w.spawn_match_unit(UnitKind::Infantry, 0, 0, 104.0, 128.0, 0.0);
    w.set_hold_fire(0, &[inf_ray, inf_ord], Some(true));
    let i1 = w.units.index_of(inf_ray).unwrap();
    let i2 = w.units.index_of(inf_ord).unwrap();
    assert_ne!(w.units.flags[i1] & UNIT_FLAG_HOLD_FIRE, 0);
    assert_ne!(w.units.flags[i2] & UNIT_FLAG_HOLD_FIRE, 0);

    // 0 damage keeps Hold-Fire set
    crate::combat::apply_unit_damage(defaults(), &mut w.units, i1, 0.0);
    assert_ne!(w.units.flags[i1] & UNIT_FLAG_HOLD_FIRE, 0);

    // Positive damage via apply_unit_damage clears Hold-Fire immediately
    crate::combat::apply_unit_damage(defaults(), &mut w.units, i1, 5.0);
    assert_eq!(
        w.units.flags[i1] & UNIT_FLAG_HOLD_FIRE,
        0,
        "apply_unit_damage (> 0) must immediately clear UNIT_FLAG_HOLD_FIRE"
    );

    // Positive damage via apply_ordnance_unit_damage also clears Hold-Fire immediately
    crate::combat::apply_ordnance_unit_damage(
        defaults(),
        &mut w.units,
        i2,
        10.0,
        ProjectileKind::Bazooka,
        1.0,
        0.0,
    );
    assert_eq!(
        w.units.flags[i2] & UNIT_FLAG_HOLD_FIRE,
        0,
        "apply_ordnance_unit_damage (> 0) must immediately clear UNIT_FLAG_HOLD_FIRE"
    );
}

#[test]
fn tank_shell_hits_fortified_infantry_at_the_edge_of_a_bridge() {
    use crate::types::{UNIT_FLAG_ALIVE, UNIT_FLAG_FORTIFIED};

    // From a bug report: shells aimed at infantry tucked against the railing, 0.4 tiles from the
    // drop, went through the deck into the river. The bridge runs from (121, 135) to (135, 121).
    let mut w = World::new_match(MatchConfig::on_proving_ground(2));

    // Clear starting units so only our exact regression actors interact
    for ui in 0..w.units.len() {
        w.units.flags[ui] &= !UNIT_FLAG_ALIVE;
    }
    w.step();

    let (tank_x, tank_z) = (115.0_f32, 141.0_f32);
    let (inf_x, inf_z) = (126.8_f32, 119.8_f32);
    let aim = (inf_z - tank_z).atan2(inf_x - tank_x);

    let tank_id = w.spawn_match_unit(UnitKind::Tank, 0, 0, tank_x, tank_z, aim);
    let ti = w.units.index_of(tank_id).unwrap();
    w.units.turret_heading[ti] = aim;
    w.units.hp[ti] = 550.0;

    // Non-firing spotter giving Blue vision across the bridge
    let spotter_id = w.spawn_match_unit(UnitKind::Engineer, 0, 0, 119.0, 133.0, aim);
    let si = w.units.index_of(spotter_id).unwrap();
    w.units.flags[si] |= UNIT_FLAG_HOLD_FIRE;

    let inf_id = w.spawn_match_unit(
        UnitKind::Infantry,
        1,
        1,
        inf_x,
        inf_z,
        aim + std::f32::consts::PI,
    );
    let ii = w.units.index_of(inf_id).unwrap();
    w.units.flags[ii] |= UNIT_FLAG_FORTIFIED | UNIT_FLAG_HOLD_FIRE;
    w.units.hp[ii] = 80.0;

    // Explicitly verify Infantry sits right on the flat bridge deck (y = 1.0)
    assert!(
        (w.terrain.sample_height(inf_x, inf_z) - BRIDGE_DECK_HEIGHT).abs() < 1e-3,
        "target infantry must sit on flat bridge deck"
    );

    let mut shells_fired = 0u32;
    let mut impacts_total = 0u32;
    let mut impacts_near_inf = 0u32;
    let mut impacts_overshot_river = 0u32;
    for _ in 0..200 {
        w.step();
        let fx = std::mem::take(&mut w.fx);
        for s in &fx.ballistics {
            if s.kind == ProjectileKind::TankShell {
                shells_fired += 1;
            }
        }
        for imp in &fx.impacts {
            if imp.kind == ProjectileKind::TankShell {
                impacts_total += 1;
                let d = ((imp.pos[0] - inf_x).powi(2) + (imp.pos[2] - inf_z).powi(2)).sqrt();
                if d <= 2.5 {
                    impacts_near_inf += 1;
                } else if d > 6.0 {
                    impacts_overshot_river += 1;
                }
            }
        }
    }

    let final_inf_hp = w
        .units
        .index_of(inf_id)
        .map(|idx| w.units.hp[idx])
        .unwrap_or(0.0);

    assert!(
        shells_fired >= 4 && impacts_total >= 4,
        "Blue Tank should fire and land at least 4 shells in 200 ticks (fired={shells_fired}, landed={impacts_total})"
    );
    assert_eq!(
        impacts_overshot_river, 0,
        "ZERO Tank shells may tunnel through the bridge deck into the river (got {impacts_overshot_river})"
    );
    assert_eq!(
        impacts_near_inf, impacts_total,
        "every landed Tank shell ({impacts_total}) should detonate on the bridge deck near the fortified infantry, got {impacts_near_inf}"
    );
    assert!(
        final_inf_hp < 60.0,
        "Red fortified infantry on bridge must take reliable damage from Blue Tank (hp still {final_inf_hp:.1}/80.0)"
    );
}

/// Share of `shots` by a tank at (70, 130) that directly hit a tank `dist` tiles away.
fn tank_hit_rate(dist: f32, shots: u32) -> f32 {
    let mut w = new_open_arena();
    let (sx, tx) = (70.0, 70.0 + dist);
    let shooter = w.spawn_match_unit(UnitKind::Tank, 0, 0, sx, 130.0, 0.0);
    let target = w.spawn_match_unit(UnitKind::Tank, 1, 1, tx, 130.0, std::f32::consts::PI);
    // Tanks can't see as far as they shoot; give direct sight here to test pure cannon spread.
    w.vars.units.tank.vision = 60.0;
    w.spawn_match_unit(UnitKind::Engineer, 0, 0, tx, 142.0, 0.0);
    w.refresh_spatial_and_fow();
    let direct = defaults().weapons.tank_cannon.damage * defaults().tank.armor_front;
    let mut hits = 0;
    for _ in 0..shots {
        let si = w.units.index_of(shooter).unwrap();
        w.units.weapon_cd[si] = 0.0;
        for _ in 0..17 {
            let ti = w.units.index_of(target).unwrap();
            w.units.weapon_cd[ti] = 10.0;
            w.units.hp[ti] = 550.0;
            w.step();
            let ti = w.units.index_of(target).unwrap();
            // The splash of a near miss does at most three quarters of this.
            if 550.0 - w.units.hp[ti] > direct * 0.9 {
                hits += 1;
            }
        }
        let si = w.units.index_of(shooter).unwrap();
        assert!(w.units.weapon_cd[si] > 0.0, "the tank did not fire");
    }
    hits as f32 / shots as f32
}

#[test]
fn tanks_hit_a_standing_tank_half_of_the_time_at_full_range() {
    let full = defaults().weapons.tank_cannon.range - 0.1;
    let rate = tank_hit_rate(full, 800);
    assert!(
        (0.40..=0.68).contains(&rate),
        "hit rate at full range ({full}): {rate}"
    );
    let rate = tank_hit_rate(30.0, 60);
    assert!(rate > 0.95, "hit rate at 30 tiles: {rate}");
}

#[test]
fn a_hit_for_over_a_tenth_of_current_health_suppresses_fully() {
    let mut w = new_open_arena();
    let tank = w.spawn_match_unit(UnitKind::Tank, 1, 1, 120.0, 120.0, 0.0);
    let ui = w.units.index_of(tank).unwrap();
    let hit = |w: &mut World, hp: f32, damage: f32| {
        w.units.hp[ui] = hp;
        w.units.suppression[ui] = 0.0;
        w.units.flags[ui] &= !UNIT_FLAG_SUPPRESSED;
        crate::combat::apply_unit_damage(defaults(), &mut w.units, ui, damage);
        let is_flagged = w.units.flags[ui] & UNIT_FLAG_SUPPRESSED != 0;
        (w.units.suppression[ui], is_flagged)
    };
    assert_eq!(hit(&mut w, 550.0, 54.0), (0.0, false));
    assert_eq!(hit(&mut w, 550.0, 56.0), (1.0, true));
    // It goes by the health that is left, not that of an undamaged tank.
    assert_eq!(hit(&mut w, 200.0, 21.0), (1.0, true));
}

#[test]
fn ground_units_shoot_and_see_further_from_a_hill() {
    // A unit at (100, 100) on ground of this height, and an engineer `distance` away on the plain.
    let fires = |kind: UnitKind, height: f32, distance: f32| {
        let mut w = new_open_arena();
        for z in 95..106 {
            for x in 95..106 {
                let idx = w.terrain.index(x, z);
                w.terrain.heights[idx] = height;
            }
        }
        // Give direct sight to test pure high-ground weapon range multiplier without spotting lag.
        if kind == UnitKind::Tank {
            w.vars.units.tank.vision = 80.0;
        }
        w.spawn_match_unit(kind, 0, 0, 100.0, 100.0, 0.0);
        w.spawn_match_unit(UnitKind::Engineer, 1, 1, 100.0 + distance, 100.0, 0.0);
        // It sees the target for the others, and has nothing to shoot with.
        w.spawn_match_unit(UnitKind::Engineer, 0, 0, 100.0 + distance, 110.0, 0.0);
        w.refresh_spatial_and_fow();
        (0..80).any(|_| {
            w.step();
            w.units.weapon_cd[0] > 0.0
        })
    };
    // `+19%` at height 4.8.
    for (kind, range) in [
        (UnitKind::Infantry, defaults().weapons.rifle.range),
        (UnitKind::Tank, defaults().weapons.tank_cannon.range),
    ] {
        assert!(fires(kind, 1.0, range - 0.5), "{kind:?}");
        assert!(!fires(kind, 1.0, range + 1.0), "{kind:?}");
        assert!(fires(kind, 4.8, range * 1.19 - 0.5), "{kind:?}");
        assert!(!fires(kind, 4.8, range * 1.19 + 1.0), "{kind:?}");
    }
    assert!(!fires(
        UnitKind::Helicopter,
        4.8,
        defaults().weapons.heli_gun.range + 1.0
    ));

    let sees = |height: f32, distance: f32| {
        let mut w = new_open_arena();
        w.terrain.heights.fill(height);
        w.spawn_match_unit(UnitKind::Infantry, 0, 0, 100.0, 100.0, 0.0);
        w.refresh_spatial_and_fow();
        w.fow.is_live_visible(0, 100.0 + distance, 100.0)
    };
    assert!(!sees(1.0, 32.0));
    assert!(sees(4.8, 32.0));
}

/// Whether `cooldown` is `expected`, give or take the random part.
fn is_about(cooldown: f32, expected: f32) -> bool {
    let variation = defaults().reaction.cooldown_variation;
    (cooldown + SIM_TICK_DT * 0.5 - expected).abs() <= expected * variation + 1e-4
}

/// The ticks at which each of twelve infantry of team 0 fires `kind` at a target that all of them can
/// reach from the start.
fn firing_ticks(kind: ProjectileKind, ticks: u32) -> Vec<Vec<u32>> {
    let mut w = new_open_arena();
    let ids: Vec<u32> = (0..12)
        .map(|i| {
            let z = 112.0 + 2.0 * i as f32;
            w.spawn_match_unit(UnitKind::Infantry, 0, 0, 118.0, z, 0.0)
        })
        .collect();
    let target = match kind {
        ProjectileKind::Bazooka => UnitKind::Tank,
        _ => UnitKind::Engineer,
    };
    let target = w.spawn_match_unit(target, 1, 1, 126.0, 123.0, 0.0);
    w.refresh_spatial_and_fow();
    let mut fired = vec![Vec::new(); ids.len()];
    for tick in 0..ticks {
        let ti = w.units.index_of(target).unwrap();
        w.units.hp[ti] = 1e6;
        w.units.weapon_cd[ti] = 99.0;
        let cooldown = |w: &World, id: u32| {
            let ui = w.units.index_of(id).unwrap();
            match kind {
                ProjectileKind::Bazooka => w.units.secondary_cd[ui],
                _ => w.units.weapon_cd[ui],
            }
        };
        let before: Vec<f32> = ids.iter().map(|&id| cooldown(&w, id)).collect();
        w.step();
        for (i, &id) in ids.iter().enumerate() {
            if cooldown(&w, id) > before[i] {
                fired[i].push(tick);
            }
        }
    }
    fired
}

fn most_at_once(ticks: impl Iterator<Item = u32>) -> usize {
    let mut counts = std::collections::BTreeMap::new();
    for tick in ticks {
        *counts.entry(tick).or_insert(0) += 1;
    }
    counts.into_values().max().unwrap_or(0)
}

#[test]
fn units_that_meet_an_enemy_together_do_not_fire_together() {
    for (kind, ticks) in [
        (ProjectileKind::RifleTracer, 200),
        (ProjectileKind::Bazooka, 400),
    ] {
        let fired = firing_ticks(kind, ticks);
        assert!(fired.iter().all(|f| f.len() >= 5), "{kind:?}: {fired:?}");
        let first = most_at_once(fired.iter().map(|f| f[0]));
        assert!(first <= 5, "{kind:?}: {first} first shots at once");
        let later = most_at_once(fired.iter().map(|f| f[4]));
        assert!(later <= 5, "{kind:?}: {later} fifth shots at once");
    }
    // Nobody needs longer than half a second to react.
    let rifles = firing_ticks(ProjectileKind::RifleTracer, 40);
    assert!(
        rifles.iter().all(|f| (2..=11).contains(&f[0])),
        "{rifles:?}"
    );
}

#[test]
fn random_cooldowns_keep_the_rate_of_fire() {
    let fired = firing_ticks(ProjectileKind::RifleTracer, 1000);
    let shots: usize = fired.iter().map(|f| f.len() - 1).sum();
    let span: u32 = fired.iter().map(|f| f[f.len() - 1] - f[0]).sum();
    let cooldown = span as f32 * SIM_TICK_DT / shots as f32;
    let expected = defaults().weapons.rifle.cooldown;
    assert!((cooldown / expected - 1.0).abs() < 0.03, "{cooldown}");
}

#[test]
fn tank_shells_stray_in_direction_and_distance() {
    let mut w = new_open_arena();
    // Give direct sight to measure pure cannon spread without spotting bias.
    w.vars.units.tank.vision = 60.0;
    let shooter = w.spawn_match_unit(UnitKind::Tank, 0, 0, 74.0, 130.0, 0.0);
    // Shells pass over infantry and go off where they land (46 tiles < 48.0 tank cannon range).
    let target = w.spawn_match_unit(UnitKind::Infantry, 1, 1, 120.0, 130.0, 0.0);
    w.spawn_match_unit(UnitKind::Engineer, 0, 0, 120.0, 145.0, 0.0);
    w.refresh_spatial_and_fow();
    let (mut along, mut across) = (Vec::new(), Vec::new());
    for _ in 0..1500 {
        let si = w.units.index_of(shooter).unwrap();
        w.units.weapon_cd[si] = w.units.weapon_cd[si].min(0.2);
        let ti = w.units.index_of(target).unwrap();
        w.units.hp[ti] = 1e6;
        w.units.weapon_cd[ti] = 99.0;
        w.units.secondary_cd[ti] = 99.0;
        w.step();
        for impact in &w.fx.impacts {
            along.push(impact.pos[0] - 120.0);
            across.push(impact.pos[2] - 130.0);
        }
    }
    assert!(along.len() > 200, "{} impacts", along.len());
    for errors in [along, across] {
        let n = errors.len() as f32;
        let mean = errors.iter().sum::<f32>() / n;
        let deviation = (errors.iter().map(|e| (e - mean).powi(2)).sum::<f32>() / n).sqrt();
        assert!(mean.abs() < 0.35, "mean {mean}");
        assert!((0.6..2.0).contains(&deviation), "deviation {deviation}");
    }
}

#[test]
fn shells_from_the_fog_are_reported_once_where_they_come_into_sight() {
    let mut w = new_open_arena();
    skip_reactions(&mut w);
    let shooter = w.spawn_match_unit(UnitKind::Tank, 1, 1, 165.0, 130.0, std::f32::consts::PI);
    let target = w.spawn_match_unit(UnitKind::Tank, 0, 0, 120.0, 130.0, 0.0);
    // Sees the target for the shooter (only infantry and helicopters can spot).
    let spotter = w.spawn_match_unit(UnitKind::Infantry, 1, 1, 120.0, 142.0, 0.0);
    let si = w.units.index_of(spotter).unwrap();
    w.units.flags[si] |= UNIT_FLAG_HOLD_FIRE;
    w.refresh_spatial_and_fow();
    assert!(!w.fow.is_live_visible(0, 165.0, 130.0));
    let (mut launched, mut sighted) = (0, 0);
    for _ in 0..400 {
        w.units.hp.fill(550.0);
        let ti = w.units.index_of(target).unwrap();
        w.units.weapon_cd[ti] = 99.0;
        w.step();
        launched += w.fx.ballistics.len();
        for (event, teams) in &w.fx.sighted_ballistics {
            assert_eq!((*teams, event.team), (0b01, 1));
            assert!(w.fow.is_live_visible(0, event.origin[0], event.origin[2]));
            assert!(event.velocity[0] < 0.0);
            sighted += 1;
        }
    }
    assert!(launched >= 5, "{launched}");
    assert!(launched - sighted <= 1, "{sighted} of {launched}");
    assert!(w.units.index_of(shooter).is_some());

    // Whoever sees the launch needs no second report.
    w.spawn_match_unit(UnitKind::Engineer, 0, 0, 165.0, 145.0, 0.0);
    w.refresh_spatial_and_fow();
    for _ in 0..20 {
        w.step();
    }
    let mut launched = 0;
    for _ in 0..200 {
        w.units.hp.fill(550.0);
        let ti = w.units.index_of(target).unwrap();
        w.units.weapon_cd[ti] = 99.0;
        w.step();
        launched += w.fx.ballistics.len();
        assert!(w.fx.sighted_ballistics.is_empty());
    }
    assert!(launched >= 2);
}
