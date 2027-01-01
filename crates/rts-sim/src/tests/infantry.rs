//! Digging in, cover, bazookas, suppression and healing.

use super::support::*;
use crate::types::{
    UNIT_COVER_FLAGS, UNIT_FLAG_FORTIFIED, UNIT_FLAG_GARRISONED, UNIT_FLAG_MOVING,
    UNIT_FLAG_STEALTH,
};
use crate::*;

#[test]
fn fortify_crush_immunity_tank_crush_scrap_and_salvage() {
    let mut world = World::new_match(MatchConfig::on_proving_ground(2));
    let (x, z) = world
        .terrain
        .find_nearest_passable(UnitKind::Tank, 48.0, 208.0, 12);

    let inf_fort = world.spawn_match_unit(UnitKind::Infantry, 1, 1, x + 4.0, z, 0.0);

    // Fortify inf_fort and let it finish digging in (3.5s = 70 ticks) before Tank arrives
    world.apply_player_command(PlayerCommand::Fortify {
        player_id: 1,
        unit_ids: vec![inf_fort],
        enable: Some(true),
        shift_queue: false,
    });
    for _ in 0..75 {
        world.step();
    }
    assert!(world.counters.fortifies_completed >= 1);
    let fort_idx = world.units.index_of(inf_fort).unwrap();
    assert_ne!(world.units.flags[fort_idx] & UNIT_FLAG_FORTIFIED, 0);

    // Now spawn unfortified infantry + Tank and roll Tank directly over both
    let inf_open = world.spawn_match_unit(UnitKind::Infantry, 1, 1, x + 2.0, z, 0.0);
    let tank = world.spawn_match_unit(UnitKind::Tank, 0, 0, x, z, 0.0);
    // Put tank cannon on brief cooldown so we isolate pure tank crush mechanics
    let ti = world.units.index_of(tank).unwrap();
    world.units.weapon_cd[ti] = 5.0;

    world.apply_player_command(PlayerCommand::Move {
        player_id: 0,
        unit_ids: vec![tank],
        x: x + 8.0,
        z,
        shift_queue: false,
    });
    for _ in 0..35 {
        world.step();
    }
    // Unfortified infantry crushed (0 scrap dropped for infantry); fortified infantry survives crush!
    assert!(
        world.units.index_of(inf_open).is_none(),
        "unfortified infantry should be crushed"
    );
    assert!(
        world.units.index_of(inf_fort).is_some(),
        "fortified infantry is crush-immune"
    );
    assert!(world.counters.tank_crushes >= 1);
    assert_eq!(
        world.counters.scrap_spawned, 0,
        "infantry death drops 0 scrap"
    );

    // Clear enemy infantry and destroy an enemy Tank -> 50% scrap (200 credits) spawned & salvaged!
    if let Some(fi) = world.units.index_of(inf_fort) {
        world.units.hp[fi] = 0.0;
    }
    let enemy_tank = world.spawn_match_unit(UnitKind::Tank, 1, 1, x + 6.0, z + 4.0, 0.0);
    if let Some(eti) = world.units.index_of(enemy_tank) {
        world.units.hp[eti] = 0.0;
    }
    world.step();
    assert_eq!(
        world.counters.scrap_spawned, 1,
        "destroyed Tank should drop 50% scrap"
    );
    assert!(!world.scrap.is_empty());
    assert_eq!(
        world.scrap.credit_value[0],
        defaults().unit(UnitKind::Tank).scrap_value()
    );

    let scrap_id = world.scrap.ids[0];
    let sx = world.scrap.pos_x[0];
    let sz = world.scrap.pos_z[0];
    let eng0 = world.spawn_match_unit(UnitKind::Engineer, 0, 0, sx - 5.0, sz, 0.0);
    world.apply_player_command(PlayerCommand::CollectScrap {
        player_id: 0,
        engineer_ids: vec![eng0],
        scrap_id,
        x: 0.0,
        z: 0.0,
        radius: 16.0,
        shift_queue: false,
    });
    for _ in 0..160 {
        world.step();
        if world.counters.scrap_collected >= 1 {
            break;
        }
    }
    assert!(world.counters.scrap_collected >= 1);
}

#[test]
fn explicit_fortify_and_unfortify_handle_mixed_infantry_groups() {
    use crate::types::{UNIT_FLAG_FORTIFIED, UNIT_FLAG_SELECTED};

    let mut w = World::new_match(MatchConfig::on_proving_ground(2));
    let inf_a = w.spawn_match_unit(UnitKind::Infantry, 0, 0, 50.0, 205.0, 0.0);
    let inf_b = w.spawn_match_unit(UnitKind::Infantry, 0, 0, 52.0, 205.0, 0.0);
    // Pre-fortify only inf_a (creating a mixed fortified + unfortified group)
    let idx_a = w.units.index_of(inf_a).unwrap();
    let idx_b = w.units.index_of(inf_b).unwrap();
    w.units.flags[idx_a] |= UNIT_FLAG_FORTIFIED | UNIT_FLAG_SELECTED;
    w.units.flags[idx_b] |= UNIT_FLAG_SELECTED;

    // Explicit Fortify (param0 = 1) fortifies inf_b while keeping inf_a fortified
    w.apply_command(SimCommand {
        cmd_type: CommandType::ToggleFortify,
        player_id: 0,
        team_id: 0,
        flags: 0,
        target_entity_id: 0,
        param0: 1,
        arg0: 0.0,
        arg1: 0.0,
        arg2: 0.0,
        arg3: 0.0,
    });
    for _ in 0..80 {
        w.step();
    }
    assert_ne!(
        w.units.flags[w.units.index_of(inf_a).unwrap()] & UNIT_FLAG_FORTIFIED,
        0
    );
    assert_ne!(
        w.units.flags[w.units.index_of(inf_b).unwrap()] & UNIT_FLAG_FORTIFIED,
        0
    );

    // Explicit Unfortify (param0 = 2) unfortifies both cleanly
    w.apply_command(SimCommand {
        cmd_type: CommandType::ToggleFortify,
        player_id: 0,
        team_id: 0,
        flags: 0,
        target_entity_id: 0,
        param0: 2,
        arg0: 0.0,
        arg1: 0.0,
        arg2: 0.0,
        arg3: 0.0,
    });
    for _ in 0..50 {
        w.step();
    }
    assert_eq!(
        w.units.flags[w.units.index_of(inf_a).unwrap()] & UNIT_FLAG_FORTIFIED,
        0
    );
    assert_eq!(
        w.units.flags[w.units.index_of(inf_b).unwrap()] & UNIT_FLAG_FORTIFIED,
        0
    );
}

#[test]
fn infantry_faces_combat_target_while_walking_backwards_and_resets_after_cooldown() {
    let mut w = new_open_arena();
    // Team 0 Infantry at (120, 128); Team 1 Infantry east at (130, 128)
    let inf = w.spawn_match_unit(UnitKind::Infantry, 0, 0, 120.0, 128.0, 0.0);
    let enemy = w.spawn_match_unit(UnitKind::Infantry, 1, 1, 130.0, 128.0, std::f32::consts::PI);
    // Keep enemy Infantry on weapon cooldown and high HP so our retreating Infantry tracks it cleanly
    let ei = w.units.index_of(enemy).unwrap();
    w.units.weapon_cd[ei] = 30.0;
    w.units.hp[ei] = 500.0;
    w.units.max_hp[ei] = 500.0;
    w.refresh_spatial_and_fow();

    // Order Infantry to walk WEST (backwards away from east enemy!) to (80, 128)
    w.apply_player_command(PlayerCommand::Move {
        player_id: 0,
        unit_ids: vec![inf],
        x: 80.0,
        z: 128.0,
        shift_queue: false,
    });

    let start_x = w.units.pos_x[w.units.index_of(inf).unwrap()];
    for _ in 0..10 {
        w.step();
        let ui = w.units.index_of(inf).unwrap();
        // Still in range (10..12 tiles < 13 bazooka range): walking WEST (vel_x < 0)
        // while hull_heading points EAST (~0.0 rad) directly at the enemy!
        assert!(
            w.units.vel_x[ui] < -1.0,
            "Infantry should be retreating west, vel_x={}",
            w.units.vel_x[ui]
        );
        assert!(
            crate::types::wrap_angle(w.units.hull_heading[ui]).abs() < 0.15,
            "Retreating Infantry must face east target (~0 rad), got {}",
            w.units.hull_heading[ui]
        );
    }
    let after_x = w.units.pos_x[w.units.index_of(inf).unwrap()];
    assert!(
        after_x < start_x - 1.0,
        "Infantry should have moved backwards west (start_x={start_x}, after_x={after_x})"
    );

    // Remove enemy so target disappears -> after ~12 ticks (0.6s) Infantry turns back west (~PI)!
    let ei_now = w.units.index_of(enemy).unwrap();
    w.units.hp[ei_now] = 0.0;
    for _ in 0..25 {
        w.step();
    }
    let ui = w.units.index_of(inf).unwrap();
    let err_west = crate::types::wrap_angle(w.units.hull_heading[ui] - std::f32::consts::PI).abs();
    assert!(
        err_west < 0.25,
        "After >0.6s with no target, Infantry should rotate back to west movement heading (~PI), got {}",
        w.units.hull_heading[ui]
    );
}

#[test]
fn infantry_fortify_and_unfortify_progress_ramps_smoothly_0_to_255_and_back() {
    use crate::abi::{HDR_UNIT_COUNT, UNIT_ENTITY_ID, UNIT_META_PACKED, UNIT_STRIDE_WORDS};

    let mut w = new_open_arena();
    let inf = w.spawn_match_unit(UnitKind::Infantry, 0, 0, 128.0, 128.0, 0.0);
    w.refresh_spatial_and_fow();

    let mut snap = RenderSnapshotBuffer::new(64, 32, 32, 64);
    let read_prog = |w: &World, s: &mut RenderSnapshotBuffer| -> u8 {
        s.write_from_world(w, 0.0);
        let n = s.header[HDR_UNIT_COUNT] as usize;
        for i in 0..n {
            let b = i * UNIT_STRIDE_WORDS;
            if s.units[b + UNIT_ENTITY_ID] == inf {
                return ((s.units[b + UNIT_META_PACKED] >> 24) & 0xFF) as u8;
            }
        }
        panic!("infantry missing from snapshot");
    };

    // 1. Initially unfortified -> 0
    assert_eq!(read_prog(&w, &mut snap), 0);

    // 2. Order Fortify -> smoothly ramps up 0 -> 255 across 3.5s (70 ticks)
    w.apply_player_command(PlayerCommand::Fortify {
        player_id: 0,
        unit_ids: vec![inf],
        enable: Some(true),
        shift_queue: false,
    });
    let mut prev = 0u8;
    let mut mid_sample = 0u8;
    for t in 1..=75 {
        w.step();
        let p = read_prog(&w, &mut snap);
        assert!(
            p >= prev,
            "fortify progress must be monotonically increasing: {prev} -> {p}"
        );
        if t == 35 {
            mid_sample = p;
        }
        prev = p;
    }
    assert!(
        (100..=155).contains(&mid_sample),
        "mid-fortify progress at t=1.75s should be ~127, got {mid_sample}"
    );
    assert_eq!(
        prev, 255,
        "fully fortified Infantry must publish progress 255"
    );

    // 3. Order Unfortify -> smoothly ramps down 255 -> 0 across 2.0s (40 ticks)
    w.apply_player_command(PlayerCommand::Fortify {
        player_id: 0,
        unit_ids: vec![inf],
        enable: Some(false),
        shift_queue: false,
    });
    let mut prev_down = 255u8;
    let mut mid_down = 255u8;
    for t in 1..=45 {
        w.step();
        let p = read_prog(&w, &mut snap);
        assert!(
            p <= prev_down,
            "unfortify progress must be monotonically decreasing: {prev_down} -> {p}"
        );
        if t == 20 {
            mid_down = p;
        }
        prev_down = p;
    }
    assert!(
        (100..=155).contains(&mid_down),
        "mid-unfortify progress at t=1.0s should be ~127, got {mid_down}"
    );
    assert_eq!(
        prev_down, 0,
        "fully unfortified Infantry must publish progress 0"
    );
}

#[test]
fn infantry_cover_fortify_floor_hold_fire_ambush_and_unchanged_forest_speed() {
    // 1. Forest speed MUST remain unchanged at 0.85!
    assert!((TerrainCell::Forest.speed_multiplier(UnitKind::Infantry) - 0.85).abs() < 1e-6);
    assert!((TerrainCell::Forest.speed_multiplier(UnitKind::Engineer) - 0.85).abs() < 1e-6);

    // 2. Fortify (0.34) + Forest Cover (0.60) floors at 0.28 instead of 0.204
    let mut w = new_open_arena();
    let inf = w.spawn_match_unit(UnitKind::Infantry, 0, 0, 120.0, 120.0, 0.0);
    let ii = w.units.index_of(inf).unwrap();
    w.units.flags[ii] |= UNIT_FLAG_FORTIFIED | UNIT_FLAG_STEALTH;
    crate::combat::apply_unit_damage(defaults(), &mut w.units, ii, 100.0);
    let taken = 80.0 - w.units.hp[ii];
    assert!(
        (taken - 28.0).abs() < 1e-4,
        "Fortify + Forest cover should floor damage multiplier at 0.28 (expected 28.0 dmg, got {taken:.3})"
    );

    // 3. Hold-Fire / Ambush toggle: suppresses auto-engage in forest while staying stealthed,
    //    until toggled off OR given explicit AttackEntity!
    let mut wa = new_open_arena();
    for z in 115..=125 {
        for x in 115..=125 {
            wa.terrain.set_cell(x, z, TerrainCell::Forest, 1.0);
        }
    }
    let ambush_inf = wa.spawn_match_unit(UnitKind::Infantry, 0, 0, 120.0, 120.0, 0.0);
    let enemy = wa.spawn_match_unit(UnitKind::Infantry, 1, 1, 128.0, 120.0, std::f32::consts::PI);
    wa.set_hold_fire(0, &[ambush_inf], Some(true));
    let ai = wa.units.index_of(ambush_inf).unwrap();
    assert_ne!(wa.units.flags[ai] & UNIT_FLAG_HOLD_FIRE, 0);

    let enemy_hp0 = wa.units.hp[wa.units.index_of(enemy).unwrap()];
    for _ in 0..30 {
        wa.step();
    }
    assert_eq!(
        wa.units.hp[wa.units.index_of(enemy).unwrap()],
        enemy_hp0,
        "Hold-Fire Infantry must NOT auto-engage enemy"
    );
    assert_eq!(
        wa.units.flags[wa.units.index_of(ambush_inf).unwrap()] & crate::types::UNIT_FLAG_REVEALED,
        0,
        "Hold-Fire Infantry in forest must stay stealthed"
    );

    // Explicit AttackEntity DOES fire even with Hold-Fire enabled!
    wa.apply_player_command(PlayerCommand::AttackEntity {
        player_id: 0,
        unit_ids: vec![ambush_inf],
        target_id: enemy,
        shift_queue: false,
    });
    for _ in 0..20 {
        wa.step();
    }
    assert!(
        wa.units.hp[wa.units.index_of(enemy).unwrap()] < enemy_hp0,
        "Explicit AttackEntity should allow Hold-Fire Infantry to open fire"
    );
}

#[test]
fn infantry_slow_passive_healing_ground_and_garrisoned() {
    let mut w = new_open_arena();
    let gnd_inf = w.spawn_match_unit(UnitKind::Infantry, 0, 0, 100.0, 128.0, 0.0);
    let high_inf = w.spawn_match_unit(UnitKind::Infantry, 0, 0, 104.0, 128.0, 0.0);
    let gar_inf = w.spawn_match_unit(UnitKind::Infantry, 0, 0, 114.0, 128.0, 0.0);
    let civ_id = w.spawn_match_building(
        BuildingKind::CivilianSmall,
        crate::types::NEUTRAL_ID,
        crate::types::NEUTRAL_ID,
        116.0,
        128.0,
        1.0,
    );
    let tank = w.spawn_match_unit(UnitKind::Tank, 0, 0, 90.0, 128.0, 0.0);
    w.apply_player_command(PlayerCommand::Garrison {
        player_id: 0,
        unit_ids: vec![gar_inf],
        building_id: civ_id,
        shift_queue: false,
    });
    for _ in 0..20 {
        w.step();
    }
    assert_ne!(
        w.units.flags[w.units.index_of(gar_inf).unwrap()] & UNIT_FLAG_GARRISONED,
        0
    );

    // Damage ground & garrisoned Infantry well below 65% cap (52.0 HP), keep `high_inf` at 70.0 (> 65%)
    {
        let gi = w.units.index_of(gnd_inf).unwrap();
        crate::combat::apply_unit_damage(defaults(), &mut w.units, gi, 55.0); // 80 -> 25 HP
        let hi = w.units.index_of(high_inf).unwrap();
        crate::combat::apply_unit_damage(defaults(), &mut w.units, hi, 10.0); // 80 -> 70 HP (>= 65%)
        let gai = w.units.index_of(gar_inf).unwrap();
        crate::combat::apply_unit_damage(defaults(), &mut w.units, gai, 90.0); // 90 * 0.60 = 54 -> 26 HP
        let ti = w.units.index_of(tank).unwrap();
        crate::combat::apply_unit_damage(defaults(), &mut w.units, ti, 100.0);
    }
    let gnd_after_dmg = w.units.hp[w.units.index_of(gnd_inf).unwrap()];
    let high_after_dmg = w.units.hp[w.units.index_of(high_inf).unwrap()];
    let gar_after_dmg = w.units.hp[w.units.index_of(gar_inf).unwrap()];
    let tank_after_dmg = w.units.hp[w.units.index_of(tank).unwrap()];
    let cap_hp = UnitKind::Infantry.max_hp() * defaults().infantry.regen_max; // 52.0
    assert!(gnd_after_dmg < cap_hp - 10.0 && gar_after_dmg < cap_hp - 10.0);
    assert!(high_after_dmg > cap_hp + 10.0);

    // During the 10.0 s post-damage delay (190 ticks = 9.5 s), zero passive regen occurs
    for _ in 0..190 {
        w.step();
    }
    assert!(
        (w.units.hp[w.units.index_of(gnd_inf).unwrap()] - gnd_after_dmg).abs() < 1e-3,
        "No passive heal during 10.0 s post-damage delay"
    );
    assert!(
        (w.units.hp[w.units.index_of(gar_inf).unwrap()] - gar_after_dmg).abs() < 1e-3,
        "No passive heal for garrisoned infantry during 10.0 s delay"
    );

    // Step 110 more ticks (5.5 s -> 0.5 s remaining delay + 5.0 s regen @ 1.0 HP/s ~= +5.0 HP)
    for _ in 0..110 {
        w.step();
    }
    let gnd_healed = w.units.hp[w.units.index_of(gnd_inf).unwrap()] - gnd_after_dmg;
    let gar_healed = w.units.hp[w.units.index_of(gar_inf).unwrap()] - gar_after_dmg;
    let tank_healed = w.units.hp[w.units.index_of(tank).unwrap()] - tank_after_dmg;
    assert!(
        (gnd_healed - 5.0).abs() < 0.35,
        "Ground Infantry should slowly regen 1.0 HP/s after 10.0 s, gained {gnd_healed:.2}"
    );
    assert!(
        (gar_healed - 5.0).abs() < 0.35,
        "Garrisoned Infantry should slowly regen 1.0 HP/s after 10.0 s, gained {gar_healed:.2}"
    );
    assert!(
        tank_healed.abs() < 1e-3,
        "Tanks must NOT passively regenerate HP, gained {tank_healed:.2}"
    );

    // Step another 800 ticks (40 s): both Infantry cap strictly at 65% max HP (52.0),
    // while `high_inf` (at 70.0 HP >= 65%) is NEVER lowered!
    for _ in 0..800 {
        w.step();
    }
    let gnd_final = w.units.hp[w.units.index_of(gnd_inf).unwrap()];
    let gar_final = w.units.hp[w.units.index_of(gar_inf).unwrap()];
    let high_final = w.units.hp[w.units.index_of(high_inf).unwrap()];
    assert!(
        (gnd_final - cap_hp).abs() < 0.05,
        "Ground Infantry passive regen must cap at 65% max HP ({cap_hp:.1}), got {gnd_final:.2}"
    );
    assert!(
        (gar_final - cap_hp).abs() < 0.05,
        "Garrisoned Infantry passive regen must cap at 65% max HP ({cap_hp:.1}), got {gar_final:.2}"
    );
    assert!(
        (high_final - high_after_dmg).abs() < 1e-3,
        "Infantry already >= 65% HP ({high_after_dmg:.1}) must NEVER be lowered, got {high_final:.2}"
    );
}

#[test]
fn infantry_cannot_shoot_while_fortifying_or_unfortifying() {
    use crate::types::UNIT_FLAG_FORTIFYING;

    let mut w = new_open_arena();
    let inf_rifle = w.spawn_match_unit(UnitKind::Infantry, 0, 0, 100.0, 128.0, 0.0);
    let enemy_inf =
        w.spawn_match_unit(UnitKind::Infantry, 1, 1, 110.0, 128.0, std::f32::consts::PI);
    let inf_baz = w.spawn_match_unit(UnitKind::Infantry, 0, 0, 100.0, 160.0, 0.0);
    let enemy_tank = w.spawn_match_unit(UnitKind::Tank, 1, 1, 108.0, 160.0, std::f32::consts::PI);
    // Disable enemy weapons so test infantry survive cleanly
    let ei_idx = w.units.index_of(enemy_inf).unwrap();
    let et_idx = w.units.index_of(enemy_tank).unwrap();
    w.units.weapon_cd[ei_idx] = 30.0;
    w.units.weapon_cd[et_idx] = 30.0;

    // 1. Order Fortify -> during dig-in (3.5 s = 70 ticks), BOTH rifle & bazooka MUST fire 0 shots!
    w.apply_player_command(PlayerCommand::Fortify {
        player_id: 0,
        unit_ids: vec![inf_rifle, inf_baz],
        enable: Some(true),
        shift_queue: false,
    });
    // Step 1 tick to enter UNIT_FLAG_FORTIFYING, then verify 0 shots during remaining transition
    let mut shots_while_fortifying = 0usize;
    for _ in 0..68 {
        w.step();
        let f_r = w.units.flags[w.units.index_of(inf_rifle).unwrap()];
        let f_b = w.units.flags[w.units.index_of(inf_baz).unwrap()];
        if (f_r & UNIT_FLAG_FORTIFYING) != 0 {
            shots_while_fortifying += w.fx.shots.iter().filter(|s| s.team == 0).count();
        }
        if (f_b & UNIT_FLAG_FORTIFYING) != 0 {
            shots_while_fortifying += w.fx.ballistics.iter().filter(|b| b.team == 0).count();
        }
    }
    assert_eq!(
        shots_while_fortifying, 0,
        "#10: Infantry must fire 0 rifle/bazooka shots while fortifying!"
    );

    // Complete dig-in -> now fortified Infantry CAN fire!
    let mut shots_when_fortified = 0usize;
    for _ in 0..25 {
        w.step();
        shots_when_fortified += w.fx.shots.iter().filter(|s| s.team == 0).count();
        shots_when_fortified += w.fx.ballistics.iter().filter(|b| b.team == 0).count();
    }
    assert!(
        shots_when_fortified >= 2,
        "Once fully fortified, Infantry must resume firing (got {shots_when_fortified})"
    );

    // 2. Order Unfortify -> during pack-up (2.0 s = 40 ticks), MUST fire 0 shots!
    let ei_idx2 = w.units.index_of(enemy_inf).unwrap();
    let et_idx2 = w.units.index_of(enemy_tank).unwrap();
    w.units.hp[ei_idx2] = 80.0;
    w.units.hp[et_idx2] = 550.0;
    w.apply_player_command(PlayerCommand::Fortify {
        player_id: 0,
        unit_ids: vec![inf_rifle, inf_baz],
        enable: Some(false),
        shift_queue: false,
    });
    let mut shots_while_unfortifying = 0usize;
    for _ in 0..38 {
        w.step();
        let f_r = w.units.flags[w.units.index_of(inf_rifle).unwrap()];
        let f_b = w.units.flags[w.units.index_of(inf_baz).unwrap()];
        if (f_r & UNIT_FLAG_FORTIFYING) != 0 {
            shots_while_unfortifying += w.fx.shots.iter().filter(|s| s.team == 0).count();
        }
        if (f_b & UNIT_FLAG_FORTIFYING) != 0 {
            shots_while_unfortifying += w.fx.ballistics.iter().filter(|b| b.team == 0).count();
        }
    }
    assert_eq!(
        shots_while_unfortifying, 0,
        "#10: Infantry must fire 0 rifle/bazooka shots while unfortifying!"
    );
}

#[test]
fn fortified_only_bazooka_unfortified_ground_infantry_never_fire_bazookas() {
    // Until they have stood still for a while, ground Infantry must never fire Bazookas, nor
    // Rifles at Tanks and Helicopters. Buildings and enemy Infantry they do shoot with Rifles.
    for target_kind in ["tank", "building", "helicopter"] {
        let mut w = new_open_arena();
        let inf = w.spawn_match_unit(UnitKind::Infantry, 0, 0, 118.0, 128.0, 0.0);
        let target_id = match target_kind {
            "tank" => {
                let tid =
                    w.spawn_match_unit(UnitKind::Tank, 1, 1, 126.0, 128.0, std::f32::consts::PI);
                let ti = w.units.index_of(tid).unwrap();
                w.units.weapon_cd[ti] = 30.0;
                tid
            }
            "building" => w.spawn_match_building(BuildingKind::Barracks, 1, 1, 126.0, 128.0, 1.0),
            "helicopter" => {
                let hid = w.spawn_match_unit(
                    UnitKind::Helicopter,
                    1,
                    1,
                    126.0,
                    128.0,
                    std::f32::consts::PI,
                );
                let hi = w.units.index_of(hid).unwrap();
                w.units.weapon_cd[hi] = 30.0;
                w.units.secondary_cd[hi] = 30.0;
                hid
            }
            _ => unreachable!(),
        };
        w.refresh_spatial_and_fow();
        w.apply_player_command(PlayerCommand::AttackEntity {
            player_id: 0,
            unit_ids: vec![inf],
            target_id,
            shift_queue: false,
        });

        let mut baz_shots = 0usize;
        let mut rifle_shots = 0usize;
        let wait_ticks = ((defaults().infantry.bazooka_aim_time * SIM_TICK_HZ as f32) as usize)
            .saturating_sub(2);
        for _ in 0..wait_ticks {
            w.step();
            baz_shots +=
                w.fx.ballistics
                    .iter()
                    .filter(|b| b.kind == ProjectileKind::Bazooka && b.team == 0)
                    .count();
            rifle_shots +=
                w.fx.shots
                    .iter()
                    .filter(|s| s.kind == ProjectileKind::RifleTracer && s.team == 0)
                    .count();
        }
        assert_eq!(
            baz_shots, 0,
            "Unfortified ground Infantry must NOT fire Bazookas before react+laser aim at {target_kind} (fired {baz_shots})"
        );
        assert_eq!(
            rifle_shots > 0,
            target_kind == "building",
            "rifle shots at {target_kind}: {rifle_shots}"
        );
    }

    // Unfortified Infantry STILL fire Rifles at enemy Infantry (even while moving)
    let mut w_rif = new_open_arena();
    let inf = w_rif.spawn_match_unit(UnitKind::Infantry, 0, 0, 100.0, 128.0, 0.0);
    let enemy_inf =
        w_rif.spawn_match_unit(UnitKind::Infantry, 1, 1, 108.0, 132.0, std::f32::consts::PI);
    let ei = w_rif.units.index_of(enemy_inf).unwrap();
    w_rif.units.weapon_cd[ei] = 30.0;
    w_rif.apply_player_command(PlayerCommand::Move {
        player_id: 0,
        unit_ids: vec![inf],
        x: 118.0,
        z: 128.0,
        shift_queue: false,
    });
    let mut rifle_while_moving = 0usize;
    for _ in 0..25 {
        w_rif.step();
        rifle_while_moving += w_rif
            .fx
            .shots
            .iter()
            .filter(|s| s.kind == ProjectileKind::RifleTracer && s.team == 0)
            .count();
    }
    assert!(
        rifle_while_moving >= 2,
        "Unfortified Infantry must still fire Rifles while moving (got {rifle_while_moving})"
    );
}

#[test]
fn fortified_and_garrisoned_infantry_aim_laser_and_fire_bazookas() {
    // 1. Fortified ground Infantry use the exact same reaction + laser aim sequence
    //    before firing Bazookas at Tanks, Helicopters, AND Buildings (zero rifle shots).
    for target_kind in ["tank", "helicopter", "building"] {
        let mut w = new_open_arena();
        skip_reactions(&mut w);
        w.vars.infantry.bazooka_react_min = 0.0;
        w.vars.infantry.bazooka_react_max = 0.0;
        let inf = w.spawn_match_unit(UnitKind::Infantry, 0, 0, 118.0, 128.0, 0.0);
        let ui = w.units.index_of(inf).unwrap();
        w.units.flags[ui] |= UNIT_FLAG_FORTIFIED;
        match target_kind {
            "tank" => {
                let tid =
                    w.spawn_match_unit(UnitKind::Tank, 1, 1, 127.0, 128.0, std::f32::consts::PI);
                let ti = w.units.index_of(tid).unwrap();
                w.units.weapon_cd[ti] = 30.0;
            }
            "helicopter" => {
                let hid = w.spawn_match_unit(
                    UnitKind::Helicopter,
                    1,
                    1,
                    127.0,
                    128.0,
                    std::f32::consts::PI,
                );
                let hi = w.units.index_of(hid).unwrap();
                w.units.weapon_cd[hi] = 30.0;
                w.units.secondary_cd[hi] = 30.0;
            }
            "building" => {
                w.spawn_match_building(BuildingKind::Barracks, 1, 1, 127.0, 128.0, 1.0);
            }
            _ => unreachable!(),
        }
        w.refresh_spatial_and_fow();
        w.step();

        let baz_tick1 =
            w.fx.ballistics
                .iter()
                .filter(|b| b.kind == ProjectileKind::Bazooka && b.team == 0)
                .count();
        assert_eq!(
            baz_tick1, 0,
            "Fortified Infantry must NOT fire Bazooka on tick 1 before laser aim vs {target_kind}"
        );
        let mut saw_laser = !w.fx.bazooka_lasers.is_empty();
        let mut rifle_shots =
            w.fx.shots
                .iter()
                .filter(|s| s.kind == ProjectileKind::RifleTracer && s.team == 0)
                .count();
        let mut baz_launches = baz_tick1;
        for _ in 0..34 {
            w.step();
            if !w.fx.bazooka_lasers.is_empty() {
                let ui = w.units.index_of(inf).unwrap();
                assert_ne!(
                    w.units.flags[ui] & UNIT_FLAG_BAZOOKA_MODE,
                    0,
                    "Fortified Infantry must hold UNIT_FLAG_BAZOOKA_MODE while laser aiming vs {target_kind}"
                );
                saw_laser = true;
            }
            rifle_shots +=
                w.fx.shots
                    .iter()
                    .filter(|s| s.kind == ProjectileKind::RifleTracer && s.team == 0)
                    .count();
            baz_launches +=
                w.fx.ballistics
                    .iter()
                    .filter(|b| b.kind == ProjectileKind::Bazooka && b.team == 0)
                    .count();
        }
        assert!(
            saw_laser,
            "Fortified Infantry must emit bazooka laser beam while aiming vs {target_kind}"
        );
        assert!(
            baz_launches >= 1,
            "Fortified Infantry must fire Bazooka after laser aim vs {target_kind} (got {baz_launches})"
        );
        assert_eq!(
            rifle_shots, 0,
            "Fortified Infantry must NOT fire Rifle vs {target_kind}"
        );
    }

    // 2. Garrisoned Infantry inside a Civilian Building also aim laser from perimeter & fire Bazookas.
    for target_kind in ["tank", "helicopter", "building"] {
        let mut w = new_open_arena();
        skip_reactions(&mut w);
        w.vars.infantry.bazooka_react_min = 0.0;
        w.vars.infantry.bazooka_react_max = 0.0;
        let civ_id = w.spawn_match_building(
            BuildingKind::CivilianSmall,
            NEUTRAL_ID,
            NEUTRAL_ID,
            118.0,
            128.0,
            1.0,
        );
        let cbi = w.buildings.index_of(civ_id).unwrap();
        let inf = w.spawn_match_unit(UnitKind::Infantry, 0, 0, 118.0, 128.0, 0.0);
        let ui = w.units.index_of(inf).unwrap();
        w.units.flags[ui] |= UNIT_FLAG_GARRISONED | UNIT_FLAG_STEALTH;
        w.units.garrison_building_id[ui] = civ_id;
        w.buildings.garrison_units[cbi].push(inf);
        w.buildings.garrison_count[cbi] = 1;

        match target_kind {
            "tank" => {
                let tid =
                    w.spawn_match_unit(UnitKind::Tank, 1, 1, 127.0, 128.0, std::f32::consts::PI);
                let ti = w.units.index_of(tid).unwrap();
                w.units.weapon_cd[ti] = 30.0;
            }
            "helicopter" => {
                let hid = w.spawn_match_unit(
                    UnitKind::Helicopter,
                    1,
                    1,
                    127.0,
                    128.0,
                    std::f32::consts::PI,
                );
                let hi = w.units.index_of(hid).unwrap();
                w.units.weapon_cd[hi] = 30.0;
                w.units.secondary_cd[hi] = 30.0;
            }
            "building" => {
                w.spawn_match_building(BuildingKind::Barracks, 1, 1, 127.0, 128.0, 1.0);
            }
            _ => unreachable!(),
        }
        w.refresh_spatial_and_fow();
        w.step();

        let baz_tick1 =
            w.fx.ballistics
                .iter()
                .filter(|b| b.kind == ProjectileKind::Bazooka && b.team == 0)
                .count();
        assert_eq!(
            baz_tick1, 0,
            "Garrisoned Infantry must NOT fire Bazooka on tick 1 before laser aim vs {target_kind}"
        );
        let mut saw_laser = false;
        let mut saw_perimeter_origin = false;
        for ev in &w.fx.bazooka_lasers {
            saw_laser = true;
            if ev.origin[0] > 118.5 {
                saw_perimeter_origin = true;
            }
        }
        let mut rifle_shots =
            w.fx.shots
                .iter()
                .filter(|s| s.kind == ProjectileKind::RifleTracer && s.team == 0)
                .count();
        let mut baz_launches = baz_tick1;
        for _ in 0..34 {
            w.step();
            for ev in &w.fx.bazooka_lasers {
                saw_laser = true;
                if ev.origin[0] > 118.5 {
                    saw_perimeter_origin = true;
                }
            }
            rifle_shots +=
                w.fx.shots
                    .iter()
                    .filter(|s| s.kind == ProjectileKind::RifleTracer && s.team == 0)
                    .count();
            baz_launches +=
                w.fx.ballistics
                    .iter()
                    .filter(|b| b.kind == ProjectileKind::Bazooka && b.team == 0)
                    .count();
        }
        assert!(
            saw_laser,
            "Garrisoned Infantry must emit bazooka laser beam while aiming vs {target_kind}"
        );
        assert!(
            saw_perimeter_origin,
            "Garrisoned Infantry laser beam must originate near building perimeter (x > 118.5) vs {target_kind}"
        );
        assert!(
            baz_launches >= 1,
            "Garrisoned Infantry must fire Bazooka after laser aim vs {target_kind} (got {baz_launches})"
        );
        assert_eq!(
            rifle_shots, 0,
            "Garrisoned Infantry must NOT fire Rifle vs {target_kind}"
        );
    }
}

#[test]
fn unfortified_infantry_attack_entity_walks_into_bazooka_range_of_building_tank_and_helicopter() {
    // Test BOTH single Infantry and an 8-Infantry squad ordered AttackEntity on a distant
    // Building, Tank, and Helicopter (~36 tiles away): EVERY Infantry must walk all the way
    // inside Bazooka engagement range (<= 13.0 tiles), never stalling 20-30 tiles away!
    for target_kind in ["building", "tank", "helicopter"] {
        let mut w = new_open_arena();
        let mut squad = Vec::new();
        for k in 0..8 {
            let row = (k / 4) as f32;
            let col = (k % 4) as f32;
            let uid = w.spawn_match_unit(
                UnitKind::Infantry,
                0,
                0,
                88.0 - row * 2.0,
                125.0 + col * 2.0,
                0.0,
            );
            squad.push(uid);
        }

        let (tx, tz) = (126.0_f32, 128.0_f32);
        let target_id = match target_kind {
            "building" => w.spawn_match_building(BuildingKind::Factory, 1, 1, tx, tz, 1.0),
            "tank" => {
                let tid = w.spawn_match_unit(UnitKind::Tank, 1, 1, tx, tz, std::f32::consts::PI);
                let ti = w.units.index_of(tid).unwrap();
                w.units.weapon_cd[ti] = 60.0;
                tid
            }
            "helicopter" => {
                let hid =
                    w.spawn_match_unit(UnitKind::Helicopter, 1, 1, tx, tz, std::f32::consts::PI);
                let hi = w.units.index_of(hid).unwrap();
                w.units.weapon_cd[hi] = 60.0;
                w.units.secondary_cd[hi] = 60.0;
                hid
            }
            _ => unreachable!(),
        };
        w.refresh_spatial_and_fow();

        w.apply_player_command(PlayerCommand::AttackEntity {
            player_id: 0,
            unit_ids: squad.clone(),
            target_id,
            shift_queue: false,
        });

        // 36 tiles / 4.2 tiles/s ≈ 8.6 s = 172 ticks; allow 260 ticks for full squad walk-in + 3.0s stationary wait + automatic Bazooka fire!
        let mut auto_bazookas = 0usize;
        for _ in 0..260 {
            w.step();
            auto_bazookas +=
                w.fx.ballistics
                    .iter()
                    .filter(|b| b.kind == ProjectileKind::Bazooka && b.team == 0)
                    .count();
        }

        let max_stop = defaults().weapons.bazooka.range - 1.5;
        for (idx, &uid) in squad.iter().enumerate() {
            let ui = w.units.index_of(uid).expect("squad Infantry alive");
            let d = ((w.units.pos_x[ui] - tx).powi(2) + (w.units.pos_z[ui] - tz).powi(2)).sqrt();
            assert!(
                d <= max_stop,
                "Infantry #{idx} ordered AttackEntity on distant {target_kind} must walk inside Bazooka range (<= {max_stop:.1}, ended at {d:.2} tiles, pos=({:.1},{:.1}))",
                w.units.pos_x[ui],
                w.units.pos_z[ui]
            );
        }
        assert!(
            auto_bazookas >= 4,
            "Unfortified squad ordered AttackEntity on distant {target_kind} must stop cleanly, wait 3.0s, and automatically fire Bazookas (got {auto_bazookas})"
        );
    }
}

#[test]
fn infantry_shoot_rifles_at_buildings_until_their_bazookas_are_ready() {
    let mut w = new_open_arena();
    let inf = w.spawn_match_unit(UnitKind::Infantry, 0, 0, 118.0, 118.0, 0.0);
    let target = w.spawn_match_building(BuildingKind::Barracks, 1, 1, 126.0, 128.0, 1.0);
    w.refresh_spatial_and_fow();
    let count = |w: &mut World, ticks: usize| {
        let (mut rifle, mut bazooka) = (0, 0);
        for _ in 0..ticks {
            w.step();
            rifle += w.fx.shots.len();
            bazooka += w.fx.ballistics.len();
        }
        (rifle, bazooka)
    };
    let hp = |w: &World| w.buildings.hp[w.buildings.index_of(target).unwrap()];

    move_unit(&mut w, inf, 118.0, 138.0, false);
    let before = hp(&w);
    let (rifle, bazooka) = count(&mut w, 60);
    let ui = w.units.index_of(inf).unwrap();
    assert_ne!(w.units.flags[ui] & UNIT_FLAG_MOVING, 0, "arrived too early");
    assert!(
        rifle >= 3 && bazooka == 0,
        "{rifle} and {bazooka} on the move"
    );
    assert!(hp(&w) < before);

    // Once it has stood still for long enough, it uses nothing but the bazooka.
    count(&mut w, 200);
    let (rifle, bazooka) = count(&mut w, 100);
    assert!(rifle == 0 && bazooka >= 2, "{rifle} and {bazooka} at rest");
}

#[test]
fn bazooka_range_28_and_unfortified_3s_wait_vs_fortified_0s() {
    {
        assert!(defaults().weapons.bazooka.range > defaults().weapons.heli_rocket.range);
        assert!(defaults().weapons.bazooka.range < defaults().weapons.tank_cannon.range);
        assert!(defaults().weapons.bazooka.range > UnitKind::Infantry.vision_radius());
    }
    assert!((defaults().weapons.bazooka.range - 31.0).abs() < 1e-4);

    // 1. Unfortified ground Infantry at 25 tiles: 0 Bazookas before react + laser aim,
    //    then automatically fires Bazookas and hits the Tank at 25 tiles!
    let mut w = new_open_arena();
    skip_reactions(&mut w);
    let inf = w.spawn_match_unit(UnitKind::Infantry, 0, 0, 100.0, 128.0, 0.0);
    let tank = w.spawn_match_unit(UnitKind::Tank, 1, 1, 125.0, 128.0, std::f32::consts::PI);
    let ti = w.units.index_of(tank).unwrap();
    w.units.weapon_cd[ti] = 99.0;
    let init_tank_hp = w.units.hp[ti];
    w.refresh_spatial_and_fow();

    let mut early_baz = 0usize;
    let wait_ticks =
        ((defaults().infantry.bazooka_aim_time * SIM_TICK_HZ as f32) as usize).saturating_sub(2);
    for _ in 0..wait_ticks {
        w.step();
        early_baz +=
            w.fx.ballistics
                .iter()
                .filter(|b| b.kind == ProjectileKind::Bazooka && b.team == 0)
                .count();
    }
    assert_eq!(
        early_baz, 0,
        "unfortified Infantry must wait for react + laser aim before firing Bazookas"
    );

    // Moving packs the bazooka (0.45s), then moves and resets stationary_sec to 0.0
    w.apply_player_command(PlayerCommand::Move {
        player_id: 0,
        unit_ids: vec![inf],
        x: 100.0,
        z: 126.0,
        shift_queue: false,
    });
    for _ in 0..14 {
        w.step();
    }
    let ui = w.units.index_of(inf).unwrap();
    assert!(
        w.units.stationary_sec[ui] < 0.25,
        "moving must reset stationary_sec, got {}",
        w.units.stationary_sec[ui]
    );

    // Stop and wait for react + laser lock + sustained Bazooka fire -> hits Tank at 25 tiles!
    w.apply_player_command(PlayerCommand::Stop {
        player_id: 0,
        unit_ids: vec![inf],
    });
    let mut post_wait_baz = 0usize;
    for _ in 0..220 {
        w.step();
        post_wait_baz +=
            w.fx.ballistics
                .iter()
                .filter(|b| b.kind == ProjectileKind::Bazooka && b.team == 0)
                .count();
    }
    assert!(
        post_wait_baz >= 3,
        "unfortified Infantry must fire Bazookas after stationary react + laser aim at 25 tiles (got {post_wait_baz})"
    );
    let ti = w.units.index_of(tank).unwrap();
    assert!(
        w.units.hp[ti] < init_tank_hp,
        "25-tile Bazooka projectile must reach and damage enemy Tank"
    );

    // 2. Fortified Infantry at 27.5 tiles (given direct vision since only Tanks use spotting)
    //    still goes through react + laser aim, and projectile max lifetime comfortably covers >= 34.0 tiles!
    let mut w2 = new_open_arena();
    skip_reactions(&mut w2);
    w2.vars.units.infantry.vision = 31.0;
    w2.vars.infantry.bazooka_react_min = 0.0;
    w2.vars.infantry.bazooka_react_max = 0.0;
    let fort_inf = w2.spawn_match_unit(UnitKind::Infantry, 0, 0, 100.0, 128.0, 0.0);
    let fui = w2.units.index_of(fort_inf).unwrap();
    w2.units.flags[fui] |= UNIT_FLAG_FORTIFIED;
    let far_tank = w2.spawn_match_unit(UnitKind::Tank, 1, 1, 127.5, 128.0, std::f32::consts::PI);
    let fti = w2.units.index_of(far_tank).unwrap();
    w2.units.weapon_cd[fti] = 99.0;
    w2.refresh_spatial_and_fow();

    let mut fired = false;
    let mut saw_laser = false;
    for _ in 0..80 {
        w2.step();
        if !w2.fx.bazooka_lasers.is_empty() {
            saw_laser = true;
        }
        if !w2.projectiles.is_empty() {
            fired = true;
            break;
        }
    }
    assert!(
        saw_laser,
        "Fortified Infantry must paint laser before firing"
    );
    assert!(
        fired,
        "Fortified Infantry must fire Bazooka after laser aim at 27.5 tiles"
    );
    let speed = w2.projectiles.vel_x[0].hypot(w2.projectiles.vel_z[0]);
    let max_reach = speed * w2.projectiles.max_age_sec[0];
    assert!(
        max_reach >= 34.0,
        "Bazooka projectile max reach ({max_reach:.1}) must comfortably cover >= 34.0 tiles"
    );
}

#[test]
fn suppression_buildup_cover_decay_penalties_and_abi_flag() {
    use crate::abi::{
        RenderSnapshotBuffer, HDR_UNIT_COUNT, UNIT_ENTITY_ID, UNIT_FLAGS, UNIT_STRIDE_WORDS,
    };
    use crate::combat::{apply_suppression_pulse, execute_fire_actions, FireAction};

    // 1. Nearby enemy bullet miss suppresses open, fortified (50% less), and garrisoned (50% less) Infantry
    let mut w = new_open_arena();
    let open_inf = w.spawn_match_unit(UnitKind::Infantry, 0, 0, 110.0, 128.0, 0.0);
    let fort_inf = w.spawn_match_unit(UnitKind::Infantry, 0, 0, 110.0, 130.0, 0.0);
    let gar_inf = w.spawn_match_unit(UnitKind::Infantry, 0, 0, 118.0, 128.0, 0.0);
    let civ_id = w.spawn_match_building(
        BuildingKind::CivilianSmall,
        crate::types::NEUTRAL_ID,
        crate::types::NEUTRAL_ID,
        118.0,
        128.0,
        1.0,
    );
    let shooter = w.spawn_match_unit(UnitKind::Infantry, 1, 1, 124.0, 126.0, std::f32::consts::PI);
    let fort_idx = w.units.index_of(fort_inf).unwrap();
    w.units.flags[fort_idx] |= UNIT_FLAG_FORTIFIED;
    w.apply_player_command(PlayerCommand::Garrison {
        player_id: 0,
        unit_ids: vec![gar_inf],
        building_id: civ_id,
        shift_queue: false,
    });
    for _ in 0..10 {
        w.step();
    }
    w.refresh_spatial_and_fow();

    // Fire a sweeping enemy bullet that MISSES open_inf & fort_inf by ~1.5-2.0 tiles (zero damage!)
    let open_hp0 = w.units.hp[w.units.index_of(open_inf).unwrap()];
    let fort_hp0 = w.units.hp[w.units.index_of(fort_inf).unwrap()];
    let shooter_idx = w.units.index_of(shooter).unwrap();
    let miss_shot = FireAction::SweptRay {
        shooter_idx,
        origin: [124.0, 1.5, 126.0],
        end: [104.0, 1.5, 126.0],
        damage: 13.0,
        siege_mult: 0.5,
        kind: ProjectileKind::RifleTracer,
        team: 1,
        owner: 1,
        hits_air: false,
    };
    execute_fire_actions(
        defaults(),
        w.tick,
        &[miss_shot],
        &mut w.units,
        &mut w.buildings,
        &mut w.projectiles,
        &w.terrain,
        &w.spatial,
        &mut w.fx,
        &mut w.counters,
    );

    let s_open = w.units.suppression[w.units.index_of(open_inf).unwrap()];
    let s_fort = w.units.suppression[w.units.index_of(fort_inf).unwrap()];
    let s_gar = w.units.suppression[w.units.index_of(gar_inf).unwrap()];
    assert_eq!(w.units.hp[w.units.index_of(open_inf).unwrap()], open_hp0);
    assert_eq!(w.units.hp[w.units.index_of(fort_inf).unwrap()], fort_hp0);
    assert!(
        s_open > 0.05,
        "Nearby enemy miss must suppress open Infantry (got {s_open:.3})"
    );
    assert!(
        s_fort > 0.01 && s_fort < s_open * 0.65,
        "Fortified Infantry must receive 50% less suppression (fort={s_fort:.3}, open={s_open:.3})"
    );
    assert!(s_gar > 0.01, "Garrisoned Infantry must also receive reduced suppression from nearby enemy shots (gar={s_gar:.3})");

    // Exact 50% cover check at identical distance
    let mut wc = new_open_arena();
    let u_open = wc.spawn_match_unit(UnitKind::Infantry, 0, 0, 100.0, 128.0, 0.0);
    let u_fort = wc.spawn_match_unit(UnitKind::Infantry, 0, 0, 105.0, 128.0, 0.0);
    let u_gar = wc.spawn_match_unit(UnitKind::Infantry, 0, 0, 110.0, 128.0, 0.0);
    let u_open_i = wc.units.index_of(u_open).unwrap();
    let u_fort_i = wc.units.index_of(u_fort).unwrap();
    let u_gar_i = wc.units.index_of(u_gar).unwrap();
    wc.units.flags[u_fort_i] |= UNIT_FLAG_FORTIFIED;
    wc.units.flags[u_gar_i] |= UNIT_FLAG_GARRISONED;
    apply_suppression_pulse(
        &defaults().suppression,
        &mut wc.units,
        u_open_i,
        1,
        defaults().suppression.tank_shell,
        1.0,
        defaults().suppression.radius,
    );
    apply_suppression_pulse(
        &defaults().suppression,
        &mut wc.units,
        u_fort_i,
        1,
        defaults().suppression.tank_shell,
        1.0,
        defaults().suppression.radius,
    );
    apply_suppression_pulse(
        &defaults().suppression,
        &mut wc.units,
        u_gar_i,
        1,
        defaults().suppression.tank_shell,
        1.0,
        defaults().suppression.radius,
    );
    let so = wc.units.suppression[wc.units.index_of(u_open).unwrap()];
    let sf = wc.units.suppression[wc.units.index_of(u_fort).unwrap()];
    let sg = wc.units.suppression[wc.units.index_of(u_gar).unwrap()];
    assert!(
        (sf - so * 0.5).abs() < 1e-5,
        "Fortified suppression must be exact 50% ({sf} vs {so})"
    );
    assert!(
        (sg - so * 0.5).abs() < 1e-5,
        "Garrisoned suppression must be exact 50% ({sg} vs {so})"
    );

    // 2. UNIT_FLAG_SUPPRESSED threshold (0.45), ABI exposure, hold (0.5s), and decay (4.5s)
    let u_flag_idx = wc.units.index_of(u_open).unwrap();
    wc.units.suppression[u_flag_idx] = 1.0;
    wc.units.suppression_hold_sec[u_flag_idx] = defaults().suppression.hold_time;
    wc.units.flags[u_flag_idx] |= UNIT_FLAG_SUPPRESSED;
    wc.refresh_spatial_and_fow();
    let mut snap = RenderSnapshotBuffer::new(64, 32, 32, 64);
    snap.write_from_world(&wc, 0.0);
    let mut saw_suppressed_abi = false;
    for k in 0..(snap.header[HDR_UNIT_COUNT] as usize) {
        let base = k * UNIT_STRIDE_WORDS;
        if snap.units[base + UNIT_ENTITY_ID] == u_open {
            saw_suppressed_abi = (snap.units[base + UNIT_FLAGS] & UNIT_FLAG_SUPPRESSED) != 0;
        }
    }
    assert!(
        saw_suppressed_abi,
        "UNIT_FLAG_SUPPRESSED (0x0001_0000) must be published in RenderSnapshotBuffer"
    );

    // During 0.5s hold (10 ticks), suppression stays 1.0
    for _ in 0..10 {
        wc.step();
    }
    assert!(
        (wc.units.suppression[wc.units.index_of(u_open).unwrap()] - 1.0).abs() < 1e-4,
        "Suppression must hold for 0.5 s before decaying"
    );
    // After 3.0s more (60 ticks), suppression ~ 1.0 - 3.0/4.5 = 0.333 (< 0.45 -> flag cleared!)
    for _ in 0..60 {
        wc.step();
    }
    let ui_mid = wc.units.index_of(u_open).unwrap();
    assert!(wc.units.suppression[ui_mid] < defaults().suppression.threshold);
    assert_eq!(wc.units.flags[ui_mid] & UNIT_FLAG_SUPPRESSED, 0);
    // After 2.0s more (40 ticks), suppression reaches 0.0 cleanly
    for _ in 0..40 {
        wc.step();
    }
    assert_eq!(
        wc.units.suppression[wc.units.index_of(u_open).unwrap()],
        0.0
    );

    // 3. Movement speed penalty: suppressed Infantry & Engineers move ~20% slower; Tanks & Helicopters unaffected
    let mut wm = new_open_arena();
    let inf_norm = wm.spawn_match_unit(UnitKind::Infantry, 0, 0, 80.0, 100.0, 0.0);
    let inf_supp = wm.spawn_match_unit(UnitKind::Infantry, 0, 0, 80.0, 116.0, 0.0);
    let eng_norm = wm.spawn_match_unit(UnitKind::Engineer, 0, 0, 80.0, 132.0, 0.0);
    let eng_supp = wm.spawn_match_unit(UnitKind::Engineer, 0, 0, 80.0, 148.0, 0.0);
    let tank_norm = wm.spawn_match_unit(UnitKind::Tank, 0, 0, 80.0, 164.0, 0.0);
    let tank_supp = wm.spawn_match_unit(UnitKind::Tank, 0, 0, 80.0, 180.0, 0.0);
    for &(uid, z) in &[
        (inf_norm, 100.0),
        (inf_supp, 116.0),
        (eng_norm, 132.0),
        (eng_supp, 148.0),
        (tank_norm, 164.0),
        (tank_supp, 180.0),
    ] {
        wm.apply_player_command(PlayerCommand::Move {
            player_id: 0,
            unit_ids: vec![uid],
            x: 150.0,
            z,
            shift_queue: false,
        });
    }
    for _ in 0..20 {
        for uid in [inf_supp, eng_supp, tank_supp] {
            let ui = wm.units.index_of(uid).unwrap();
            wm.units.suppression[ui] = 1.0;
            wm.units.suppression_hold_sec[ui] = 1.0;
        }
        wm.step();
    }
    let travel = |uid: u32, z0: f32| {
        let ui = wm.units.index_of(uid).unwrap();
        (wm.units.pos_x[ui] - 80.0).hypot(wm.units.pos_z[ui] - z0)
    };
    let d_inf_n = travel(inf_norm, 100.0);
    let d_inf_s = travel(inf_supp, 116.0);
    let d_eng_n = travel(eng_norm, 132.0);
    let d_eng_s = travel(eng_supp, 148.0);
    let d_tank_n = travel(tank_norm, 164.0);
    let d_tank_s = travel(tank_supp, 180.0);
    assert!(
        ((d_inf_s / d_inf_n) - 0.80).abs() < 0.04,
        "Suppressed Infantry speed ratio must be ~0.80, got {:.3}",
        d_inf_s / d_inf_n
    );
    assert!(
        ((d_eng_s / d_eng_n) - 0.80).abs() < 0.04,
        "Suppressed Engineer speed ratio must be ~0.80, got {:.3}",
        d_eng_s / d_eng_n
    );
    assert!(
        (d_tank_s - d_tank_n).abs() < 0.05,
        "Suppressed Tank speed must remain unchanged ({d_tank_s:.2} vs {d_tank_n:.2})"
    );
}

#[test]
fn move_order_cancels_an_unfinished_dig_in() {
    let mut w = new_open_arena();
    let uid = w.spawn_match_unit(UnitKind::Infantry, 0, 0, 120.0, 120.0, 0.0);
    dig_in(&mut w, uid, 20);
    move_unit(&mut w, uid, 135.0, 120.0, false);
    for _ in 0..160 {
        w.step();
    }
    let ui = w.units.index_of(uid).unwrap();
    assert_eq!(w.units.flags[ui] & UNIT_FLAG_FORTIFIED, 0);
    assert!(
        w.units.pos_x[ui] > 130.0,
        "stayed at x={}",
        w.units.pos_x[ui]
    );
}

#[test]
fn move_queued_behind_fortify_is_carried_out() {
    let mut w = new_open_arena();
    let uid = w.spawn_match_unit(UnitKind::Infantry, 0, 0, 120.0, 120.0, 0.0);
    dig_in(&mut w, uid, 0);
    move_unit(&mut w, uid, 135.0, 120.0, true);
    for _ in 0..200 {
        w.step();
    }
    let ui = w.units.index_of(uid).unwrap();
    assert!(
        w.units.pos_x[ui] > 130.0,
        "stayed at x={}",
        w.units.pos_x[ui]
    );
}

#[test]
fn repeated_move_orders_do_not_restart_pack_up() {
    let mut w = new_open_arena();
    let uid = w.spawn_match_unit(UnitKind::Infantry, 0, 0, 120.0, 120.0, 0.0);
    dig_in(&mut w, uid, 80);
    // Pack-up takes 2 s (40 ticks); re-issue the order every 5 ticks throughout.
    for t in 0..45 {
        if t % 5 == 0 {
            move_unit(&mut w, uid, 135.0, 120.0, false);
        }
        w.step();
    }
    let ui = w.units.index_of(uid).unwrap();
    assert_eq!(w.units.flags[ui] & UNIT_FLAG_FORTIFIED, 0);
    assert!(w.units.pos_x[ui] > 120.2, "never left");
}

#[test]
fn fortified_infantry_pack_up_to_garrison() {
    let mut w = new_open_arena();
    let civ = w.spawn_match_building(
        BuildingKind::CivilianSmall,
        NEUTRAL_ID,
        NEUTRAL_ID,
        135.0,
        120.0,
        1.0,
    );
    let uid = w.spawn_match_unit(UnitKind::Infantry, 0, 0, 120.0, 120.0, 0.0);
    dig_in(&mut w, uid, 80);
    w.apply_player_command(PlayerCommand::Garrison {
        player_id: 0,
        unit_ids: vec![uid],
        building_id: civ,
        shift_queue: false,
    });
    for _ in 0..200 {
        w.step();
    }
    let ui = w.units.index_of(uid).unwrap();
    assert_ne!(
        w.units.flags[ui] & UNIT_FLAG_GARRISONED,
        0,
        "x={}",
        w.units.pos_x[ui]
    );
}

fn crop_arena() -> World {
    let mut w = new_open_arena();
    for z in 100..=140 {
        for x in 100..=140 {
            w.terrain.set_cell(x, z, TerrainCell::Crops, 1.0);
        }
    }
    w
}

#[test]
fn crops_leave_vehicles_alone_and_give_infantry_light_cover() {
    for kind in [UnitKind::Tank, UnitKind::Infantry, UnitKind::Engineer] {
        assert!(TerrainCell::Crops.is_passable(kind));
        assert_eq!(
            TerrainCell::Crops.speed_multiplier(kind),
            TerrainCell::Open.speed_multiplier(kind)
        );
    }

    let mut w = crop_arena();
    assert!(w
        .terrain
        .can_place_building(BuildingKind::Factory, 120.0, 120.0));
    let ids: Vec<u32> = [UnitKind::Infantry, UnitKind::Tank, UnitKind::Engineer]
        .into_iter()
        .enumerate()
        .map(|(i, kind)| w.spawn_match_unit(kind, 0, 0, 115.0 + 5.0 * i as f32, 120.0, 0.0))
        .collect();
    w.step();
    let hidden: Vec<bool> = ids
        .iter()
        .map(|&id| w.units.flags[w.units.index_of(id).unwrap()] & UNIT_FLAG_STEALTH != 0)
        .collect();
    assert_eq!(hidden, [true, false, false], "only Infantry hide in crops");

    let inf = w.units.index_of(ids[0]).unwrap();
    let taken = |w: &mut World| {
        let before = w.units.hp[inf];
        crate::combat::apply_unit_damage(defaults(), &mut w.units, inf, 10.0);
        before - w.units.hp[inf]
    };
    assert!(
        (taken(&mut w) - 8.0).abs() < 1e-4,
        "crops take 0.80x damage"
    );
    // A house beside the field still gives full garrison cover
    w.units.flags[inf] |= UNIT_FLAG_GARRISONED;
    assert!(
        (taken(&mut w) - 6.0).abs() < 1e-4,
        "garrison takes 0.60x damage"
    );
    w.units.flags[inf] &= !UNIT_FLAG_GARRISONED;
    w.units.flags[inf] |= UNIT_FLAG_FORTIFIED;
    assert!(
        (taken(&mut w) - 2.8).abs() < 1e-4,
        "Fortify stacks down to the 0.28x floor"
    );
}

#[test]
fn crops_hide_infantry_until_an_enemy_is_near_or_they_fire() {
    // Enemy Engineer: sees the field but never shoots back
    for (gap, visible) in [(13.0, false), (11.0, true)] {
        let mut w = crop_arena();
        let inf = w.spawn_match_unit(UnitKind::Infantry, 0, 0, 120.0, 120.0, 0.0);
        w.set_hold_fire(0, &[inf], Some(true));
        w.spawn_match_unit(UnitKind::Engineer, 1, 1, 120.0 + gap, 120.0, 0.0);
        for _ in 0..10 {
            w.step();
        }
        let i = w.units.index_of(inf).unwrap();
        assert_eq!(
            w.is_unit_visible_to_team(i, 1),
            visible,
            "enemy {gap} tiles away"
        );
    }

    let mut w = crop_arena();
    let inf = w.spawn_match_unit(UnitKind::Infantry, 0, 0, 135.0, 120.0, 0.0);
    w.spawn_match_unit(UnitKind::Engineer, 1, 1, 135.0 + 16.0, 120.0, 0.0);
    let mut seen = false;
    for _ in 0..40 {
        w.step();
        let i = w.units.index_of(inf).unwrap();
        seen |= w.is_unit_visible_to_team(i, 1);
    }
    assert!(seen, "Infantry that open fire from crops are revealed");
}

#[test]
fn tanks_flatten_crops_and_take_away_the_cover() {
    assert_eq!(TerrainCell::from_u8(7), TerrainCell::FlattenedCrops);
    for kind in [UnitKind::Tank, UnitKind::Infantry, UnitKind::Engineer] {
        assert!(TerrainCell::FlattenedCrops.is_passable(kind));
        assert_eq!(TerrainCell::FlattenedCrops.speed_multiplier(kind), 1.0);
        assert_eq!(TerrainCell::FlattenedCrops.cover_flags(kind), 0);
    }

    let mut w = crop_arena();
    let heights = w.terrain.heights.clone();
    let walker = w.spawn_match_unit(UnitKind::Engineer, 0, 0, 105.0, 135.5, 0.0);
    let tank = w.spawn_match_unit(UnitKind::Tank, 0, 0, 105.0, 115.5, 0.0);
    move_unit(&mut w, walker, 135.0, 135.5, false);
    move_unit(&mut w, tank, 135.0, 115.5, false);
    let place = |w: &World, id: u32| {
        let i = w.units.index_of(id).unwrap();
        (w.units.pos_x[i], w.units.pos_z[i])
    };
    let mut path = vec![place(&w, tank)];
    for _ in 0..400 {
        w.step();
        path.push(place(&w, tank));
    }
    assert!(path.last().unwrap().0 > 130.0 && place(&w, walker).0 > 130.0);
    for z in 100..=140 {
        for x in 100..=140 {
            let (cx, cz) = (x as f32 + 0.5, z as f32 + 0.5);
            let distance = path
                .iter()
                .map(|&(px, pz)| (px - cx).hypot(pz - cz))
                .fold(f32::MAX, f32::min);
            // The Engineer leaves everything standing.
            let expected = if distance <= UnitKind::Tank.radius() {
                TerrainCell::FlattenedCrops
            } else {
                TerrainCell::Crops
            };
            assert_eq!(w.terrain.cell_at(x, z), expected, "at {x}, {z}");
        }
    }
    assert_eq!(w.terrain.heights, heights);
    assert!(w
        .terrain
        .can_place_building(BuildingKind::Factory, path[60].0, path[60].1));

    // Infantry are hidden beside the tracks, but not on them.
    let (x, z) = path[60];
    for (dz, expected) in [(4.0, UNIT_COVER_FLAGS), (0.0, 0)] {
        let id = w.spawn_match_unit(UnitKind::Infantry, 0, 0, x, z + dz, 0.0);
        w.step();
        let flags = w.units.flags[w.units.index_of(id).unwrap()];
        assert_eq!(flags & UNIT_COVER_FLAGS, expected);
    }
}

#[test]
fn teams_learn_of_flattened_crops_only_by_seeing_them() {
    let known = |w: &World, team: u8| {
        let mut cells = Vec::new();
        w.write_known_cells(team, &mut cells);
        let flat = |&i: &usize| cells[i] == TerrainCell::FlattenedCrops as u8;
        let tiles: Vec<u32> = (0..cells.len()).filter(flat).map(|i| i as u32).collect();
        let mut listed = w.flattened_crops.known_to(team).to_vec();
        listed.sort_unstable();
        assert_eq!(tiles, listed, "both ways to ask agree");
        tiles
    };
    let mut w = crop_arena();
    let tank = w.spawn_match_unit(UnitKind::Tank, 0, 0, 105.0, 120.5, 0.0);
    let scout = w.spawn_match_unit(UnitKind::Engineer, 1, 1, 20.0, 20.0, 0.0);
    move_unit(&mut w, tank, 118.0, 120.5, false);
    for _ in 0..200 {
        w.step();
    }
    let all = known(&w, NEUTRAL_ID);
    assert!(all.len() > 10);
    assert_eq!(known(&w, 0), all);
    assert!(known(&w, 1).is_empty());

    let mut w = World::from_checkpoint_bytes(&w.to_checkpoint_bytes().unwrap()).unwrap();
    assert!(known(&w, 1).is_empty(), "checkpoints keep the secret");
    let i = w.units.index_of(scout).unwrap();
    (w.units.pos_x[i], w.units.pos_z[i]) = (110.0, 125.0);
    (w.units.target_x[i], w.units.target_z[i]) = (110.0, 125.0);
    w.step();
    assert_eq!(known(&w, 1), all);

    // It remembers them after it left.
    (w.units.pos_x[i], w.units.pos_z[i]) = (20.0, 20.0);
    (w.units.target_x[i], w.units.target_z[i]) = (20.0, 20.0);
    w.step();
    assert_eq!(known(&w, 1), all);
}

#[test]
fn bazooka_state_requires_stationary_sight_reaction_and_laser_aim() {
    let mut w = new_open_arena();
    w.vars.infantry.bazooka_react_min = 0.4;
    w.vars.infantry.bazooka_react_max = 0.4;
    w.vars.infantry.bazooka_aim_time = 1.0;
    let inf = w.spawn_match_unit(UnitKind::Infantry, 0, 0, 100.0, 128.0, 0.0);
    let tank = w.spawn_match_unit(UnitKind::Tank, 1, 1, 124.0, 128.0, std::f32::consts::PI);
    let ti = w.units.index_of(tank).unwrap();
    w.units.weapon_cd[ti] = 99.0;
    w.refresh_spatial_and_fow();

    let mut progress_samples = Vec::new();
    let mut launch_tick = None;
    for t in 1..=50 {
        w.step();
        for l in &w.fx.bazooka_lasers {
            if l.team == 0 {
                progress_samples.push((t, l.progress));
            }
        }
        if w.fx
            .ballistics
            .iter()
            .any(|b| b.kind == ProjectileKind::Bazooka && b.team == 0)
        {
            launch_tick = Some(t);
            break;
        }
    }
    let ui = w.units.index_of(inf).unwrap();
    assert!((w.units.flags[ui] & UNIT_FLAG_BAZOOKA_MODE) != 0);
    assert!(
        progress_samples.len() >= 18,
        "expected continuous laser ticks during lock, got {}",
        progress_samples.len()
    );
    assert!(progress_samples.first().unwrap().1 < progress_samples.last().unwrap().1);
    let lt = launch_tick.expect("expected bazooka launch after react + laser lock");
    assert!(
        (26..=32).contains(&lt),
        "expected launch around tick 28 (0.4s react + 1.0s aim), got tick {lt}"
    );
}

#[test]
fn bazooka_probabilistic_split_matches_weighted_target_fraction() {
    let mut w = new_open_arena();
    w.vars.infantry.bazooka_react_min = 0.0;
    w.vars.infantry.bazooka_react_max = 0.0;
    w.vars.infantry.bazooka_aim_time = 0.5;
    let mut inf_ids = Vec::new();
    for i in 0..40 {
        let row = (i / 10) as f32;
        let col = (i % 10) as f32;
        let id = w.spawn_match_unit(
            UnitKind::Infantry,
            0,
            0,
            100.0 + col * 1.1,
            122.0 + row * 1.6,
            0.0,
        );
        let ui = w.units.index_of(id).unwrap();
        w.units.hp[ui] = 5000.0;
        w.units.max_hp[ui] = 5000.0;
        inf_ids.push(id);
    }
    // 1 Tank (weight 3) + 9 enemy Infantry (weight 9) => p = 3/12 = 0.25
    let tank = w.spawn_match_unit(UnitKind::Tank, 1, 1, 118.0, 124.0, std::f32::consts::PI);
    let ti = w.units.index_of(tank).unwrap();
    w.units.weapon_cd[ti] = 99.0;
    w.units.hp[ti] = 50_000.0;
    w.units.max_hp[ti] = 50_000.0;
    for i in 0..9 {
        let eid = w.spawn_match_unit(
            UnitKind::Infantry,
            1,
            1,
            114.0,
            118.0 + i as f32 * 1.5,
            std::f32::consts::PI,
        );
        let ei = w.units.index_of(eid).unwrap();
        w.units.weapon_cd[ei] = 99.0;
        w.units.hp[ei] = 5000.0;
        w.units.max_hp[ei] = 5000.0;
    }
    w.refresh_spatial_and_fow();
    for _ in 0..5 {
        w.step();
    }
    let baz_count = inf_ids
        .iter()
        .filter(|&&id| {
            let ui = w.units.index_of(id).unwrap();
            (w.units.flags[ui] & UNIT_FLAG_BAZOOKA_MODE) != 0
        })
        .count();
    assert!(
        (4..=18).contains(&baz_count),
        "expected ~10/40 (p=0.25) infantry in bazooka mode, got {baz_count}/40"
    );
}

#[test]
fn bazooka_pack_up_on_move_and_parallel_with_unfortify() {
    let mut w = new_open_arena();
    w.vars.infantry.bazooka_react_min = 0.0;
    w.vars.infantry.bazooka_react_max = 0.0;
    let inf = w.spawn_match_unit(UnitKind::Infantry, 0, 0, 100.0, 128.0, 0.0);
    let tank = w.spawn_match_unit(UnitKind::Tank, 1, 1, 120.0, 128.0, std::f32::consts::PI);
    let ti = w.units.index_of(tank).unwrap();
    w.units.weapon_cd[ti] = 99.0;
    w.refresh_spatial_and_fow();
    for _ in 0..3 {
        w.step();
    }
    let ui = w.units.index_of(inf).unwrap();
    assert_eq!(w.units.bazooka_state[ui], crate::soa::BAZOOKA_STATE_BAZOOKA);
    let start_x = w.units.pos_x[ui];

    move_unit(&mut w, inf, 90.0, 128.0, false);
    for _ in 0..6 {
        w.step();
    }
    let ui = w.units.index_of(inf).unwrap();
    assert_eq!(w.units.bazooka_state[ui], crate::soa::BAZOOKA_STATE_PACKING);
    assert!((w.units.pos_x[ui] - start_x).abs() < 0.05);
    for _ in 0..6 {
        w.step();
    }
    let ui = w.units.index_of(inf).unwrap();
    assert_eq!(w.units.bazooka_state[ui], crate::soa::BAZOOKA_STATE_RIFLE);
    assert!(w.units.pos_x[ui] < start_x - 0.1);

    // Fortified + Bazooka packs in parallel with unfortify_time (2.0s), NOT 2.45s
    let mut w2 = new_open_arena();
    w2.vars.infantry.bazooka_react_min = 0.0;
    w2.vars.infantry.bazooka_react_max = 0.0;
    let inf2 = w2.spawn_match_unit(UnitKind::Infantry, 0, 0, 100.0, 128.0, 0.0);
    let ui2 = w2.units.index_of(inf2).unwrap();
    w2.units.flags[ui2] |= UNIT_FLAG_FORTIFIED;
    let t2 = w2.spawn_match_unit(UnitKind::Tank, 1, 1, 120.0, 128.0, std::f32::consts::PI);
    let ti2 = w2.units.index_of(t2).unwrap();
    w2.units.weapon_cd[ti2] = 99.0;
    w2.refresh_spatial_and_fow();
    for _ in 0..3 {
        w2.step();
    }
    assert_eq!(
        w2.units.bazooka_state[w2.units.index_of(inf2).unwrap()],
        crate::soa::BAZOOKA_STATE_BAZOOKA
    );
    move_unit(&mut w2, inf2, 90.0, 128.0, false);
    for _ in 0..42 {
        w2.step();
    }
    let ui2 = w2.units.index_of(inf2).unwrap();
    assert_eq!(w2.units.bazooka_state[ui2], crate::soa::BAZOOKA_STATE_RIFLE);
    assert_eq!(
        w2.units.flags[ui2] & (UNIT_FLAG_FORTIFIED | crate::types::UNIT_FLAG_FORTIFYING),
        0
    );
    assert!(w2.units.pos_x[ui2] < 99.9);
}

#[test]
fn bazooka_auto_stow_waits_long_randomized_time() {
    let mut w = new_open_arena();
    w.vars.infantry.bazooka_react_min = 0.0;
    w.vars.infantry.bazooka_react_max = 0.0;
    w.vars.infantry.bazooka_stow_min = 6.0;
    w.vars.infantry.bazooka_stow_max = 8.0;
    let inf = w.spawn_match_unit(UnitKind::Infantry, 0, 0, 100.0, 128.0, 0.0);
    let tank = w.spawn_match_unit(UnitKind::Tank, 1, 1, 120.0, 128.0, std::f32::consts::PI);
    let ti = w.units.index_of(tank).unwrap();
    w.units.weapon_cd[ti] = 99.0;
    w.refresh_spatial_and_fow();
    for _ in 0..3 {
        w.step();
    }
    assert_eq!(
        w.units.bazooka_state[w.units.index_of(inf).unwrap()],
        crate::soa::BAZOOKA_STATE_BAZOOKA
    );
    // Move tank far out of sight/range
    let ti = w.units.index_of(tank).unwrap();
    w.units.pos_x[ti] = 200.0;
    w.units.target_x[ti] = 200.0;
    w.refresh_spatial_and_fow();
    // Still in Bazooka after 5.5s
    for _ in 0..110 {
        w.step();
    }
    assert_eq!(
        w.units.bazooka_state[w.units.index_of(inf).unwrap()],
        crate::soa::BAZOOKA_STATE_BAZOOKA
    );
    // Auto-stowed to Rifle after 9.0s total (max 8.0 + pack 0.45)
    for _ in 0..70 {
        w.step();
    }
    assert_eq!(
        w.units.bazooka_state[w.units.index_of(inf).unwrap()],
        crate::soa::BAZOOKA_STATE_RIFLE
    );
}

#[test]
fn bazooka_laser_visible_to_enemy_without_breaking_stealth() {
    let mut w = new_open_arena();
    w.vars.infantry.bazooka_react_min = 0.0;
    w.vars.infantry.bazooka_react_max = 0.0;
    w.vars.infantry.bazooka_aim_time = 1.5;
    let cell = w.terrain.index(100, 128);
    w.terrain.cells[cell] = TerrainCell::Forest as u8;
    let inf = w.spawn_match_unit(UnitKind::Infantry, 0, 0, 100.5, 128.5, 0.0);
    let tank = w.spawn_match_unit(UnitKind::Tank, 1, 1, 122.0, 128.5, std::f32::consts::PI);
    let ti = w.units.index_of(tank).unwrap();
    w.units.weapon_cd[ti] = 99.0;
    w.refresh_spatial_and_fow();
    for _ in 0..6 {
        w.step();
    }
    let ui = w.units.index_of(inf).unwrap();
    assert!((w.units.flags[ui] & UNIT_FLAG_STEALTH) != 0);
    assert_eq!(w.units.flags[ui] & crate::types::UNIT_FLAG_REVEALED, 0);
    assert!(!w.fx.bazooka_lasers.is_empty());

    // Enemy ABI snapshot must include the laser FX event (target tank is visible to team 1)
    w.local_team_id = 1;
    let mut snap = RenderSnapshotBuffer::new(64, 16, 16, 64);
    snap.write_from_world(&w, 0.0);
    let fx_count = snap.hud[abi::HUD_FX_EVENT_COUNT] as usize;
    let saw_laser_in_enemy_snap = (0..fx_count).any(|k| {
        let meta = snap.fx_events[k * abi::FX_EVENT_STRIDE_WORDS + abi::FX_META_PACKED];
        (meta & 0xFF) as u8 == FX_KIND_BAZOOKA_LASER
    });
    assert!(
        saw_laser_in_enemy_snap,
        "enemy snapshot must receive FX_KIND_BAZOOKA_LASER while target is visible"
    );
}

#[test]
fn hold_fire_suppresses_bazooka_switch_and_laser() {
    let mut w = new_open_arena();
    w.vars.infantry.bazooka_react_min = 0.0;
    w.vars.infantry.bazooka_react_max = 0.0;
    let inf = w.spawn_match_unit(UnitKind::Infantry, 0, 0, 100.0, 128.0, 0.0);
    let tank = w.spawn_match_unit(UnitKind::Tank, 1, 1, 120.0, 128.0, std::f32::consts::PI);
    let ti = w.units.index_of(tank).unwrap();
    w.units.weapon_cd[ti] = 99.0;
    w.apply_player_command(PlayerCommand::HoldFire {
        player_id: 0,
        unit_ids: vec![inf],
        enable: Some(true),
    });
    w.refresh_spatial_and_fow();
    for _ in 0..40 {
        w.step();
        assert!(w.fx.bazooka_lasers.is_empty());
    }
    assert_eq!(
        w.units.bazooka_state[w.units.index_of(inf).unwrap()],
        crate::soa::BAZOOKA_STATE_RIFLE
    );
}

#[test]
fn elevated_infantry_does_not_fire_bazookas_through_plateau_ground() {
    let build_mesa = || {
        let mut w = new_open_arena();
        w.vars.infantry.bazooka_react_min = 0.0;
        w.vars.infantry.bazooka_react_max = 0.0;
        // Flat elevated plateau for x <= 104 (y = 6.0), cliff band at x = 105..106, lowlands at x >= 107 (y = 1.0)
        for z in 112..144 {
            for x in 80..105 {
                w.terrain.set_cell(x, z, TerrainCell::Open, 6.0);
            }
            w.terrain.set_cell(105, z, TerrainCell::Cliff, 3.5);
            w.terrain.set_cell(106, z, TerrainCell::Cliff, 1.5);
        }
        w
    };

    // Case 1: Infantry standing 5 tiles back from the mesa rim cannot clear the plateau lip
    // with a straight-line bazooka shot -> must not shine a laser or fire into the dirt.
    {
        let mut w = build_mesa();
        let inf = w.spawn_match_unit(UnitKind::Infantry, 0, 0, 99.5, 128.5, 0.0);
        let ii = w.units.index_of(inf).unwrap();
        w.units.flags[ii] |= UNIT_FLAG_FORTIFIED;
        let tank = w.spawn_match_unit(UnitKind::Tank, 1, 1, 122.0, 128.5, std::f32::consts::PI);
        let ti = w.units.index_of(tank).unwrap();
        w.units.weapon_cd[ti] = 999.0;
        w.refresh_spatial_and_fow();

        let mut bazookas = 0usize;
        let mut lasers = 0usize;
        for _ in 0..80 {
            w.step();
            bazookas +=
                w.fx.ballistics
                    .iter()
                    .filter(|b| b.kind == ProjectileKind::Bazooka)
                    .count();
            lasers += w.fx.bazooka_lasers.len();
        }
        assert_eq!(
            lasers, 0,
            "infantry set back on plateau must not aim bazooka laser through the ground"
        );
        assert_eq!(
            bazookas, 0,
            "infantry set back on plateau must not fire bazookas into the plateau ground"
        );
    }

    // Case 2: Infantry right at the mesa rim has a clear straight-line shot downhill -> hits tank.
    {
        let mut w = build_mesa();
        let inf = w.spawn_match_unit(UnitKind::Infantry, 0, 0, 104.2, 128.5, 0.0);
        let ii = w.units.index_of(inf).unwrap();
        w.units.flags[ii] |= UNIT_FLAG_FORTIFIED;
        let tank = w.spawn_match_unit(UnitKind::Tank, 1, 1, 122.0, 128.5, std::f32::consts::PI);
        let ti = w.units.index_of(tank).unwrap();
        w.units.weapon_cd[ti] = 999.0;
        let tank_hp0 = w.units.hp[ti];
        w.refresh_spatial_and_fow();

        let mut bazookas = 0usize;
        for _ in 0..120 {
            w.step();
            bazookas +=
                w.fx.ballistics
                    .iter()
                    .filter(|b| b.kind == ProjectileKind::Bazooka)
                    .count();
        }
        assert!(
            bazookas >= 2,
            "infantry at mesa rim should fire bazookas cleanly downhill (fired={bazookas})"
        );
        let tank_damaged = w
            .units
            .index_of(tank)
            .is_none_or(|ti| w.units.hp[ti] < tank_hp0);
        assert!(
            tank_damaged,
            "bazookas fired from the mesa rim must clear the cliff and damage the tank below"
        );
    }
}
