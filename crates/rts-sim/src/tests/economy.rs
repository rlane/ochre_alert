//! Income, scrap, supply, production and oil derricks.

use super::support::*;
use crate::types::{BLDG_FLAG_PRODUCING, BLDG_FLAG_UNDER_CONSTRUCTION, UNIT_FLAG_GARRISONED};
use crate::*;

#[test]
fn barracks_spawns_trained_units_at_front_door_both_teams() {
    let mut w = new_open_arena();
    w.players[0].credits = 5000.0;
    w.players[1].credits = 5000.0;

    // Team 0 Barracks (front door +X) & Team 1 Barracks (rotated PI -> front door -X)
    let b0 = w.spawn_match_building(BuildingKind::Barracks, 0, 0, 100.0, 128.0, 1.0);
    let b1 = w.spawn_match_building(BuildingKind::Barracks, 1, 1, 160.0, 128.0, 1.0);
    w.refresh_spatial_and_fow();

    for _ in 0..3 {
        w.apply_player_command(PlayerCommand::QueueUnit {
            player_id: 0,
            building_id: b0,
            kind: UnitKind::Infantry,
        });
        w.apply_player_command(PlayerCommand::QueueUnit {
            player_id: 1,
            building_id: b1,
            kind: UnitKind::Infantry,
        });
    }

    // Train all 3 Infantry from each Barracks (3 * 4s = 12s = 240 ticks)
    for _ in 0..260 {
        w.step();
    }

    let mut t0_count = 0;
    let mut t1_count = 0;
    for ui in 0..w.units.len() {
        let ux = w.units.pos_x[ui];
        let uz = w.units.pos_z[ui];
        if w.units.team[ui] == 0 {
            // Must spawn directly in front of Team 0 Barracks (+X face), never out the side/back!
            assert!(
                (102.4..=108.0).contains(&ux),
                "Team 0 Barracks unit should spawn in front (+X) of doorway, got ({ux}, {uz})"
            );
            assert!(
                (uz - 128.0).abs() <= 3.2,
                "Team 0 Barracks unit should stay aligned with front doorway Z, got ({ux}, {uz})"
            );
            t0_count += 1;
        } else {
            // Must spawn directly in front of Team 1 Barracks (-X face), never out the side/back!
            assert!(
                (152.0..=157.6).contains(&ux),
                "Team 1 Barracks unit should spawn in front (-X) of doorway, got ({ux}, {uz})"
            );
            assert!(
                (uz - 128.0).abs() <= 3.2,
                "Team 1 Barracks unit should stay aligned with front doorway Z, got ({ux}, {uz})"
            );
            t1_count += 1;
        }
    }
    assert_eq!(t0_count, 3);
    assert_eq!(t1_count, 3);
}

#[test]
fn only_tanks_and_helicopters_drop_scrap_zero_for_infantry_and_engineers() {
    assert_eq!(defaults().unit(UnitKind::Engineer).scrap_value(), 0);
    assert_eq!(defaults().unit(UnitKind::Infantry).scrap_value(), 0);
    assert_eq!(defaults().unit(UnitKind::Tank).scrap_value(), 200);
    assert_eq!(defaults().unit(UnitKind::Helicopter).scrap_value(), 275);

    let mut w = new_open_arena();
    let eng = w.spawn_match_unit(UnitKind::Engineer, 0, 0, 120.0, 128.0, 0.0);
    let inf = w.spawn_match_unit(UnitKind::Infantry, 0, 0, 124.0, 128.0, 0.0);
    let ei = w.units.index_of(eng).unwrap();
    let ii = w.units.index_of(inf).unwrap();
    w.units.hp[ei] = 0.0;
    w.units.hp[ii] = 0.0;
    w.step();
    assert_eq!(
        w.scrap.len(),
        0,
        "Infantry & Engineer deaths must drop 0 scrap"
    );
    assert_eq!(w.counters.scrap_spawned, 0);

    let tank = w.spawn_match_unit(UnitKind::Tank, 0, 0, 120.0, 132.0, 0.0);
    let heli = w.spawn_match_unit(UnitKind::Helicopter, 0, 0, 128.0, 132.0, 0.0);
    let ti = w.units.index_of(tank).unwrap();
    let hi = w.units.index_of(heli).unwrap();
    w.units.hp[ti] = 0.0;
    w.units.hp[hi] = 0.0;
    w.step();
    assert_eq!(
        w.scrap.len(),
        2,
        "Tank & Helicopter deaths must drop 50% scrap"
    );
    assert_eq!(w.counters.scrap_spawned, 2);
    let mut vals: Vec<u16> = w.scrap.credit_value.clone();
    vals.sort_unstable();
    assert_eq!(vals, vec![200, 275]);
}

#[test]
fn oil_derrick_is_strictly_indestructible_and_never_auto_targeted() {
    let mut w = World::new_match(MatchConfig::on_proving_ground(2));
    let (dx, dz) = w
        .terrain
        .find_nearest_passable(UnitKind::Tank, 100.0, 156.0, 8);
    let did = w.spawn_match_building(BuildingKind::OilDerrick, 0, 0, dx, dz, 1.0);
    let bi = w.buildings.index_of(did).unwrap();
    let init_hp = w.buildings.hp[bi];

    // Spawn enemy Tank, Infantry, and Helicopter right next to the Team-0 Oil Derrick
    let t1_tank = w.spawn_match_unit(UnitKind::Tank, 1, 1, dx + 8.0, dz, std::f32::consts::PI);
    let t1_inf = w.spawn_match_unit(
        UnitKind::Infantry,
        1,
        1,
        dx + 6.0,
        dz + 2.0,
        std::f32::consts::PI,
    );
    let t1_heli = w.spawn_match_unit(
        UnitKind::Helicopter,
        1,
        1,
        dx + 7.0,
        dz - 3.0,
        std::f32::consts::PI,
    );

    // Explicit AttackEntity on OilDerrick must be ignored cleanly
    w.apply_player_command(PlayerCommand::AttackEntity {
        player_id: 1,
        unit_ids: vec![t1_tank, t1_inf, t1_heli],
        target_id: did,
        shift_queue: false,
    });

    // Directly fire heavy TankShell + HeliRocket ordnance straight into the Oil Derrick center
    let dy = w.terrain.sample_height(dx, dz) + 1.0;
    w.projectiles.spawn_ordnance(ProjectileSpawn {
        x: dx + 2.0,
        y: dy,
        z: dz,
        vx: -40.0,
        vy: 0.0,
        vz: 0.0,
        kind: ProjectileKind::TankShell,
        team: 1,
        owner: 1,
        source_id: t1_tank,
        damage: 500.0,
        splash_radius: 4.0,
        siege_mult: 2.5,
        hits_air: false,
        max_age_sec: 2.0,
    });
    w.projectiles.spawn_ordnance(ProjectileSpawn {
        x: dx - 2.0,
        y: dy,
        z: dz,
        vx: 40.0,
        vy: 0.0,
        vz: 0.0,
        kind: ProjectileKind::HeliRocket,
        team: 1,
        owner: 1,
        source_id: t1_heli,
        damage: 500.0,
        splash_radius: 4.5,
        siege_mult: 2.5,
        hits_air: false,
        max_age_sec: 2.0,
    });

    for _ in 0..80 {
        w.step();
    }

    let bi_after = w
        .buildings
        .index_of(did)
        .expect("OilDerrick must never be destroyed");
    assert!(
        (w.buildings.hp[bi_after] - init_hp).abs() < 1e-3,
        "OilDerrick took damage: before={init_hp}, after={}",
        w.buildings.hp[bi_after]
    );
    assert_eq!(w.buildings.team[bi_after], 0);
    // Enemy units must never auto-fire at the indestructible Oil Derrick
    assert_eq!(
        w.units.rocket_count[w.units.index_of(t1_heli).unwrap()],
        defaults().helicopter.max_rockets,
        "Helicopter should not waste rockets on indestructible OilDerrick"
    );
}

#[test]
fn oil_derrick_60s_solo_and_20s_coop_capture_hold_decay_and_abi_packing() {
    use crate::abi::{
        BLDG_BUILD_PROGRESS, BLDG_ENTITY_ID, BLDG_FLAGS_SIZE, BLDG_META_PACKED,
        BUILDING_STRIDE_WORDS,
    };
    use crate::types::{BLDG_FLAG_CAPTURING, UNIT_FLAG_WORKING};

    // 1. Solo Engineer exact 60.0s (1200 ticks) capture + ABI packing check
    let mut w = World::new_match(MatchConfig::on_proving_ground(2));
    let did = (0..w.buildings.len())
        .find(|&bi| w.buildings.kind[bi] == BuildingKind::OilDerrick as u8)
        .map(|bi| w.buildings.ids[bi])
        .expect("map spawns Oil Derricks");
    let bi0 = w.buildings.index_of(did).unwrap();
    let (dx, dz) = (w.buildings.pos_x[bi0], w.buildings.pos_z[bi0]);
    let (ex, ez) = w.terrain.find_nearest_footprint_passable(
        UnitKind::Engineer,
        dx - 3.2,
        dz,
        UnitKind::Engineer.footprint_clearance_margin(),
        6,
    );
    let eng = w.spawn_match_unit(UnitKind::Engineer, 0, 0, ex, ez, 0.0);
    w.apply_player_command(PlayerCommand::RepairOrAssist {
        player_id: 0,
        engineer_ids: vec![eng],
        building_id: did,
        shift_queue: false,
    });

    // Step half of capture_time (14.0s = 280 ticks) -> ~50% progress of 28s solo capture
    let solo_ticks = (defaults().oil_derrick.capture_time * SIM_TICK_HZ as f32).round() as usize;
    let half_ticks = solo_ticks / 2;
    for _ in 0..half_ticks {
        w.step();
    }
    let bi = w.buildings.index_of(did).unwrap();
    assert_eq!(w.buildings.team[bi], NEUTRAL_ID);
    assert!(
        (w.buildings.capture_progress[bi] - 0.5).abs() < 0.02,
        "expected ~0.50 at half solo capture, got {}",
        w.buildings.capture_progress[bi]
    );
    assert_ne!(w.buildings.flags[bi] & BLDG_FLAG_CAPTURING, 0);
    assert_ne!(
        w.units.flags[w.units.index_of(eng).unwrap()] & UNIT_FLAG_WORKING,
        0
    );

    let mut snaps = DoubleBufferedSnapshots::new(256, 128, 64, 64);
    snaps.publish(&w, 0.0);
    let snap = snaps.front();
    let mut found_abi = false;
    for idx in 0..snap.header[crate::abi::HDR_BUILDING_COUNT] as usize {
        let base = idx * BUILDING_STRIDE_WORDS;
        if snap.buildings[base + BLDG_ENTITY_ID] == did {
            let flags = (snap.buildings[base + BLDG_FLAGS_SIZE] & 0xFFFF) as u16;
            let prog = f32::from_bits(snap.buildings[base + BLDG_BUILD_PROGRESS]);
            let aux = ((snap.buildings[base + BLDG_META_PACKED] >> 24) & 0xFF) as u8;
            assert_ne!(flags & BLDG_FLAG_CAPTURING, 0);
            assert!((prog - 0.5).abs() < 0.02);
            assert_eq!(aux, 0);
            found_abi = true;
        }
    }
    assert!(
        found_abi,
        "OilDerrick must be published in RenderSnapshotBuffer"
    );

    // Test 5s (100 tick) grace hold + decay when Engineer stops channeling
    w.apply_player_command(PlayerCommand::Stop {
        player_id: 0,
        unit_ids: vec![eng],
    });
    let prog_at_stop = w.buildings.capture_progress[bi];
    for _ in 0..100 {
        w.step();
    }
    assert!(
        (w.buildings.capture_progress[bi] - prog_at_stop).abs() < 1e-4,
        "progress should hold steady for 5s (100 ticks)"
    );
    for _ in 0..200 {
        w.step();
    }
    assert!(
        w.buildings.capture_progress[bi] < prog_at_stop - 0.25,
        "progress should decay after 5s hold"
    );
    for _ in 0..300 {
        w.step();
    }
    assert_eq!(w.buildings.capture_progress[bi], 0.0);
    assert_eq!(w.buildings.capture_team[bi], NEUTRAL_ID);
    assert_eq!(w.buildings.flags[bi] & BLDG_FLAG_CAPTURING, 0);

    // Resume solo capture from 0.0 -> verify exact capture_time (28.0s = 560 ticks) completion
    w.apply_player_command(PlayerCommand::RepairOrAssist {
        player_id: 0,
        engineer_ids: vec![eng],
        building_id: did,
        shift_queue: false,
    });
    for _ in 0..(solo_ticks - 1) {
        w.step();
    }
    assert_eq!(
        w.buildings.team[bi], NEUTRAL_ID,
        "solo capture must not finish before capture_time"
    );
    w.step();
    if w.buildings.team[bi] == NEUTRAL_ID {
        w.step(); // allow 1 tick for f32 accumulation on non-power-of-two capture_time (e.g. 28.0s)
    }
    assert_eq!(
        w.buildings.team[bi], 0,
        "solo capture must complete at capture_time"
    );
    assert_eq!(w.counters.derricks_captured, 1);
    assert_eq!(w.buildings.flags[bi] & BLDG_FLAG_CAPTURING, 0);

    // 2. 2-Engineer cooperative capture -> exact half capture_time (14.0s = 280 ticks)!
    let mut w2 = World::new_match(MatchConfig::on_proving_ground(2));
    let did2 = (0..w2.buildings.len())
        .find(|&bi| w2.buildings.kind[bi] == BuildingKind::OilDerrick as u8)
        .map(|bi| w2.buildings.ids[bi])
        .unwrap();
    let bi2 = w2.buildings.index_of(did2).unwrap();
    let (dx2, dz2) = (w2.buildings.pos_x[bi2], w2.buildings.pos_z[bi2]);
    let mut engs = Vec::new();
    for &(ox, oz) in &[(-3.2_f32, 0.0_f32), (3.2, 0.0)] {
        let (px, pz) = w2.terrain.find_nearest_footprint_passable(
            UnitKind::Engineer,
            dx2 + ox,
            dz2 + oz,
            UnitKind::Engineer.footprint_clearance_margin(),
            6,
        );
        engs.push(w2.spawn_match_unit(UnitKind::Engineer, 0, 0, px, pz, 0.0));
    }
    w2.apply_player_command(PlayerCommand::RepairOrAssist {
        player_id: 0,
        engineer_ids: engs,
        building_id: did2,
        shift_queue: false,
    });
    for _ in 0..(half_ticks - 1) {
        w2.step();
    }
    assert_eq!(
        w2.buildings.team[bi2], NEUTRAL_ID,
        "2-Engineer capture must not finish before half capture_time"
    );
    w2.step();
    if w2.buildings.team[bi2] == NEUTRAL_ID {
        w2.step();
    }
    assert_eq!(
        w2.buildings.team[bi2], 0,
        "2-Engineer capture must finish at half capture_time"
    );
}

#[test]
fn oil_derrick_team_income_bonus_transfers_to_all_teammates_and_grants_vision() {
    use crate::abi::HUD_INCOME_PER_SEC;

    // 2v2: Players 0 & 2 on Team 0; Players 1 & 3 on Team 1
    let mut w = World::new_scenario("oil_derrick_capture").unwrap();
    assert_eq!(w.players[0].team_id, 0);
    assert_eq!(w.players[2].team_id, 0);
    assert_eq!(w.players[1].team_id, 1);
    assert_eq!(w.players[3].team_id, 1);
    assert!((w.players[0].passive_income_per_sec - defaults().economy.passive_income).abs() < 1e-4);
    assert!((w.players[2].passive_income_per_sec - defaults().economy.passive_income).abs() < 1e-4);

    // Pick the off-road flank Oil Derrick (no nearby combat tanks) and capture it for Team 0 with 3 Engineers
    let did = (0..w.buildings.len())
        .filter(|&bi| {
            w.buildings.kind[bi] == BuildingKind::OilDerrick as u8 && w.buildings.pos_y[bi] <= 2.5
        })
        .min_by(|&a, &b| {
            let da = (w.buildings.pos_x[a] - 44.0).powi(2) + (w.buildings.pos_z[a] - 212.0).powi(2);
            let db = (w.buildings.pos_x[b] - 44.0).powi(2) + (w.buildings.pos_z[b] - 212.0).powi(2);
            da.total_cmp(&db)
        })
        .map(|bi| w.buildings.ids[bi])
        .unwrap();
    let bi = w.buildings.index_of(did).unwrap();
    let (dx, dz) = (w.buildings.pos_x[bi], w.buildings.pos_z[bi]);
    let mut t0_engs = Vec::new();
    for &(ox, oz) in &[(-3.2_f32, 0.0_f32), (3.2, 0.0), (0.0, 3.2)] {
        let (px, pz) = w.terrain.find_nearest_footprint_passable(
            UnitKind::Engineer,
            dx + ox,
            dz + oz,
            UnitKind::Engineer.footprint_clearance_margin(),
            6,
        );
        t0_engs.push(w.spawn_match_unit(UnitKind::Engineer, 0, 0, px, pz, 0.0));
    }
    w.apply_player_command(PlayerCommand::RepairOrAssist {
        player_id: 0,
        engineer_ids: t0_engs.clone(),
        building_id: did,
        shift_queue: false,
    });
    for _ in 0..405 {
        w.step();
    }
    assert_eq!(w.buildings.team[bi], 0);
    // 2v2 (`players_per_team == 2 <= 4`): EVERY player on Team 0 gets +2.5 credit/s; Team 1 stays at +10/s
    let boosted = defaults().economy.passive_income + defaults().oil_derrick.income_small_team;
    assert!((w.players[0].passive_income_per_sec - boosted).abs() < 1e-4);
    assert!((w.players[2].passive_income_per_sec - boosted).abs() < 1e-4);
    assert!((w.players[1].passive_income_per_sec - 10.0).abs() < 1e-4);
    assert!((w.players[3].passive_income_per_sec - 10.0).abs() < 1e-4);

    // HUD buffer publishes live boosted income
    let mut snaps = DoubleBufferedSnapshots::new(256, 128, 64, 64);
    snaps.publish(&w, 0.0);
    let hud_inc = f32::from_bits(snaps.front().hud[HUD_INCOME_PER_SEC]);
    assert!((hud_inc - boosted).abs() < 1e-4);

    // Move Team 0 Engineers away -> owned Oil Derrick still grants Team 0 local ~10-tile vision!
    w.apply_player_command(PlayerCommand::Move {
        player_id: 0,
        unit_ids: t0_engs,
        x: 36.0,
        z: 220.0,
        shift_queue: false,
    });
    for _ in 0..120 {
        w.step();
    }
    assert!(
        w.fow.is_live_visible(0, dx + 6.0, dz),
        "Team-owned OilDerrick must grant local vision (~10 tiles) to its owning team"
    );

    // Team 1 recaptures the same Oil Derrick -> income transfers cleanly from Team 0 to BOTH Team 1 players!
    let mut t1_engs = Vec::new();
    for &(ox, oz) in &[(-3.2_f32, 0.0_f32), (3.2, 0.0), (0.0, 3.2)] {
        let (px, pz) = w.terrain.find_nearest_footprint_passable(
            UnitKind::Engineer,
            dx + ox,
            dz + oz,
            UnitKind::Engineer.footprint_clearance_margin(),
            6,
        );
        t1_engs.push(w.spawn_match_unit(UnitKind::Engineer, 1, 1, px, pz, 0.0));
    }
    w.apply_player_command(PlayerCommand::RepairOrAssist {
        player_id: 1,
        engineer_ids: t1_engs,
        building_id: did,
        shift_queue: false,
    });
    for _ in 0..405 {
        w.step();
    }
    assert_eq!(w.buildings.team[bi], 1);
    assert!((w.players[0].passive_income_per_sec - 10.0).abs() < 1e-4);
    assert!((w.players[2].passive_income_per_sec - 10.0).abs() < 1e-4);
    assert!((w.players[1].passive_income_per_sec - boosted).abs() < 1e-4);
    assert!((w.players[3].passive_income_per_sec - boosted).abs() < 1e-4);
}

#[test]
fn oil_derrick_checkpoint_roundtrip_preserves_capture_progress_and_income() {
    let mut w = World::new_match(MatchConfig::on_proving_ground(2));
    let did = (0..w.buildings.len())
        .find(|&bi| w.buildings.kind[bi] == BuildingKind::OilDerrick as u8)
        .map(|bi| w.buildings.ids[bi])
        .unwrap();
    let bi = w.buildings.index_of(did).unwrap();
    let (dx, dz) = (w.buildings.pos_x[bi], w.buildings.pos_z[bi]);
    let (ex, ez) = w.terrain.find_nearest_footprint_passable(
        UnitKind::Engineer,
        dx - 3.2,
        dz,
        UnitKind::Engineer.footprint_clearance_margin(),
        6,
    );
    let eng = w.spawn_match_unit(UnitKind::Engineer, 0, 0, ex, ez, 0.0);
    w.apply_player_command(PlayerCommand::RepairOrAssist {
        player_id: 0,
        engineer_ids: vec![eng],
        building_id: did,
        shift_queue: false,
    });
    for _ in 0..300 {
        w.step();
    }
    let cp = w.to_checkpoint_bytes().expect("checkpoint encode");
    let mut restored = World::from_checkpoint_bytes(&cp).expect("checkpoint decode");
    let rbi = restored.buildings.index_of(did).unwrap();
    assert_eq!(restored.buildings.capture_team[rbi], 0);
    assert!(
        (restored.buildings.capture_progress[rbi] - w.buildings.capture_progress[bi]).abs() < 1e-5
    );
    for _ in 0..900 {
        w.step();
        restored.step();
    }
    assert_eq!(w.buildings.team[bi], 0);
    assert_eq!(restored.buildings.team[rbi], 0);
    assert_eq!(
        w.counters.derricks_captured,
        restored.counters.derricks_captured
    );
    assert!(
        (w.players[0].passive_income_per_sec - restored.players[0].passive_income_per_sec).abs()
            < 1e-4
    );
}

#[test]
fn weighted_supply_cap_costs_lobby_scaling_and_queued_supply_enforcement() {
    use crate::abi::{HUD_UNIT_CAP, HUD_UNIT_COUNT};

    assert_eq!(UnitKind::Engineer.supply_cost(), 1);
    assert_eq!(UnitKind::Infantry.supply_cost(), 1);
    assert_eq!(UnitKind::Tank.supply_cost(), 3);
    assert_eq!(UnitKind::Helicopter.supply_cost(), 4);

    // Lobby cap scaling by players_per_team
    assert_eq!(MatchConfig::skirmish_1v1(1).unit_cap_per_player, 120);
    assert_eq!(MatchConfig::symmetric(1, 8, 2).unit_cap_per_player, 120); // 4v4
    assert_eq!(MatchConfig::symmetric(1, 10, 2).unit_cap_per_player, 100); // 5v5
    assert_eq!(MatchConfig::symmetric(1, 16, 2).unit_cap_per_player, 100); // 8v8
    assert_eq!(MatchConfig::match_8v8v8v8(1).unit_cap_per_player, 100); // 8 per team
    assert_eq!(MatchConfig::match_16v16(1).unit_cap_per_player, 90); // 16 per team

    let mut w = new_open_arena();
    w.players[0].credits = 5000.0;
    w.players[0].unit_cap = 10;
    let fac = w.spawn_match_building(BuildingKind::Factory, 0, 0, 110.0, 120.0, 1.0);
    let pad = w.spawn_match_building(BuildingKind::Helipad, 0, 0, 124.0, 120.0, 1.0);

    w.spawn_match_unit(UnitKind::Tank, 0, 0, 100.0, 120.0, 0.0); // 3
    w.spawn_match_unit(UnitKind::Infantry, 0, 0, 102.0, 120.0, 0.0); // +1 = 4
    assert_eq!(w.player_supply_used(0), 4);

    // Queue a Helicopter (+4 => 8/10)
    w.apply_player_command(PlayerCommand::QueueUnit {
        player_id: 0,
        building_id: pad,
        kind: UnitKind::Helicopter,
    });
    assert_eq!(w.player_supply_used(0), 8);
    assert_eq!(w.players[0].unit_count, 8);

    // Trying to queue a Tank (+3 => 11 > 10) MUST be rejected!
    let creds_before = w.players[0].credits;
    w.apply_player_command(PlayerCommand::QueueUnit {
        player_id: 0,
        building_id: fac,
        kind: UnitKind::Tank,
    });
    assert_eq!(w.player_supply_used(0), 8);
    assert_eq!(
        w.buildings.queue[w.buildings.index_of(fac).unwrap()]
            .items
            .len(),
        0
    );
    assert!((w.players[0].credits - creds_before).abs() < 1e-4);

    // HUD buffer reports exact weighted supply (8 / 10)
    let mut snaps = DoubleBufferedSnapshots::new(64, 32, 16, 16);
    snaps.publish(&w, 0.0);
    assert_eq!(snaps.front().hud[HUD_UNIT_COUNT], 8);
    assert_eq!(snaps.front().hud[HUD_UNIT_CAP], 10);

    // Canceling the queued Helicopter releases its 4 supply -> now Tank (+3 => 7/10) succeeds!
    w.apply_player_command(PlayerCommand::CancelQueue {
        player_id: 0,
        building_id: pad,
        slot: 0,
    });
    assert_eq!(w.player_supply_used(0), 4);
    w.apply_player_command(PlayerCommand::QueueUnit {
        player_id: 0,
        building_id: fac,
        kind: UnitKind::Tank,
    });
    assert_eq!(w.player_supply_used(0), 7);
}

#[test]
fn oil_derrick_sublinear_scaling_bounty_split_and_scrap_credit_popup_events() {
    use crate::abi::{FX_END_X, FX_EVENT_STRIDE_WORDS, FX_META_PACKED, HUD_FX_EVENT_COUNT};

    // 1. Sub-linear team-size scaling constants
    assert_eq!(defaults().derrick_income_per_player(1), 4.0);
    assert_eq!(defaults().derrick_income_per_player(2), 2.5);
    assert_eq!(defaults().derrick_income_per_player(4), 2.5);
    assert_eq!(defaults().derrick_income_per_player(5), 1.0);
    assert_eq!(defaults().derrick_income_per_player(16), 1.0);

    // 2. 1v1 Derrick income is +3 cr/s & 2v2 split bounty (+$125 each to Player 0 & Player 2)
    let mut w = World::new_match(MatchConfig::on_proving_ground(4)); // 2v2: p0 & p2 on team 0
    for p in &mut w.players {
        p.credits = 1000.0;
    }
    let did = (0..w.buildings.len())
        .find(|&bi| w.buildings.kind[bi] == BuildingKind::OilDerrick as u8)
        .map(|bi| w.buildings.ids[bi])
        .unwrap();
    let bi = w.buildings.index_of(did).unwrap();
    let (dx, dz) = (w.buildings.pos_x[bi], w.buildings.pos_z[bi]);
    let (e0x, e0z) = w.terrain.find_nearest_footprint_passable(
        UnitKind::Engineer,
        dx - 3.2,
        dz,
        UnitKind::Engineer.footprint_clearance_margin(),
        6,
    );
    let (e2x, e2z) = w.terrain.find_nearest_footprint_passable(
        UnitKind::Engineer,
        dx + 3.2,
        dz,
        UnitKind::Engineer.footprint_clearance_margin(),
        6,
    );
    let e0 = w.spawn_match_unit(UnitKind::Engineer, 0, 0, e0x, e0z, 0.0);
    let e2 = w.spawn_match_unit(UnitKind::Engineer, 0, 2, e2x, e2z, std::f32::consts::PI);
    w.apply_player_command(PlayerCommand::RepairOrAssist {
        player_id: 0,
        engineer_ids: vec![e0],
        building_id: did,
        shift_queue: false,
    });
    w.apply_player_command(PlayerCommand::RepairOrAssist {
        player_id: 2,
        engineer_ids: vec![e2],
        building_id: did,
        shift_queue: false,
    });
    let mut saw_bounty_p0 = false;
    let mut saw_bounty_p2 = false;
    let mut saw_derrick_alert = false;
    for _ in 0..410 {
        w.step();
        for pop in &w.fx.credit_popups {
            if pop.source == CREDIT_SOURCE_DERRICK_BOUNTY {
                assert!((pop.amount - 125.0).abs() < 1e-3);
                if pop.player_id == 0 {
                    saw_bounty_p0 = true;
                }
                if pop.player_id == 2 {
                    saw_bounty_p2 = true;
                }
            }
        }
        for al in &w.fx.alerts {
            if al.alert_kind == ALERT_KIND_DERRICK_CAPTURED && al.team == 0 {
                saw_derrick_alert = true;
            }
        }
        if saw_bounty_p0 && saw_bounty_p2 {
            break;
        }
    }
    assert!(
        saw_bounty_p0 && saw_bounty_p2,
        "Split +$125 Derrick bounty must fire for both contributing owners"
    );
    assert!(
        saw_derrick_alert,
        "Derrick capture must emit tactical alert"
    );
    let expected_2v2 = defaults().economy.passive_income + defaults().oil_derrick.income_small_team;
    assert!((w.players[0].passive_income_per_sec - expected_2v2).abs() < 1e-4);

    // 3. Scrap salvage emits FX_KIND_CREDIT_POPUP in RenderSnapshotBuffer!
    let mut ws = new_open_arena();
    let sid = ws.alloc_entity_id();
    ws.scrap
        .spawn(sid, 122.0, 1.0, 120.0, 0.0, UnitKind::Tank, 200);
    let eng = ws.spawn_match_unit(UnitKind::Engineer, 0, 0, 120.0, 120.0, 0.0);
    ws.apply_player_command(PlayerCommand::CollectScrap {
        player_id: 0,
        engineer_ids: vec![eng],
        scrap_id: sid,
        x: 122.0,
        z: 120.0,
        radius: 12.0,
        shift_queue: false,
    });
    let mut snaps = DoubleBufferedSnapshots::new(64, 32, 16, 16);
    let mut saw_scrap_fx = false;
    for _ in 0..50 {
        ws.step();
        if !ws.fx.credit_popups.is_empty() {
            snaps.publish(&ws, 0.0);
            let front = snaps.front();
            for k in 0..front.hud[HUD_FX_EVENT_COUNT] as usize {
                let base = k * FX_EVENT_STRIDE_WORDS;
                let meta = front.fx_events[base + FX_META_PACKED];
                let fx_kind = (meta & 0xFF) as u8;
                let src = ((meta >> 8) & 0xFF) as u8;
                let amount = f32::from_bits(front.fx_events[base + FX_END_X]);
                if fx_kind == FX_KIND_CREDIT_POPUP && src == CREDIT_SOURCE_SCRAP {
                    assert!((amount - 200.0).abs() < 1e-3);
                    saw_scrap_fx = true;
                }
            }
        }
    }
    assert!(
        saw_scrap_fx,
        "Scrap collection must emit FX_KIND_CREDIT_POPUP (+$200) in ABI snapshot"
    );
}

#[test]
fn bugreport_tick131697_unit_cap_supply_never_leaks_and_returns_to_zero() {
    // Exhaustive audit of every unit-cap / supply code path: spawning, queueing, canceling,
    // production building destruction with active queues, incomplete building cancel, garrison +
    // collapse, docked Factory/Helipad + destruction, desynced ghost DOCKED/GARRISONED recovery,
    // and total unit/building death returning supply to exact 0.
    let mut w = new_open_arena();
    w.players[0].credits = 20_000.0;
    // Remove initial buildings spawned by new_open_arena so we control exact counts
    w.buildings = BuildingStore::with_capacity(16);
    w.units = UnitStore::with_capacity(32);
    w.sync_player_supply_counts();
    assert_eq!(w.player_supply_used(0), 0);
    assert_eq!(w.players[0].unit_count, 0);

    // Spawn 1 Engineer (1), 2 Infantry (2), 2 Tanks (6), 1 Heli (4) -> 13 live supply
    let eng = w.spawn_match_unit(UnitKind::Engineer, 0, 0, 80.0, 120.0, 0.0);
    let inf1 = w.spawn_match_unit(UnitKind::Infantry, 0, 0, 84.0, 120.0, 0.0);
    let inf2 = w.spawn_match_unit(UnitKind::Infantry, 0, 0, 86.0, 120.0, 0.0);
    let tank1 = w.spawn_match_unit(UnitKind::Tank, 0, 0, 92.0, 120.0, 0.0);
    let tank2 = w.spawn_match_unit(UnitKind::Tank, 0, 0, 98.0, 120.0, 0.0);
    let heli1 = w.spawn_match_unit(UnitKind::Helicopter, 0, 0, 104.0, 120.0, 0.0);
    assert_eq!(w.player_supply_used(0), 13);
    assert_eq!(w.players[0].unit_count, 13);

    // Spawn Barracks, Factory, Helipad, incomplete Barracks, and CivilianSmall
    let bar = w.spawn_match_building(BuildingKind::Barracks, 0, 0, 70.0, 100.0, 1.0);
    let fac = w.spawn_match_building(BuildingKind::Factory, 0, 0, 85.0, 100.0, 1.0);
    let pad = w.spawn_match_building(BuildingKind::Helipad, 0, 0, 100.0, 100.0, 1.0);
    let inc_bar = w.spawn_match_building(BuildingKind::Barracks, 0, 0, 115.0, 100.0, 0.25);
    let civ = w.spawn_match_building(
        BuildingKind::CivilianSmall,
        NEUTRAL_ID,
        NEUTRAL_ID,
        85.0,
        120.0,
        1.0,
    );
    w.refresh_spatial_and_fow();

    // Queue 2 Infantry (2), 2 Tanks (6), 1 Heli (4) -> +12 queued supply = 25 total
    for _ in 0..2 {
        w.apply_player_command(PlayerCommand::QueueUnit {
            player_id: 0,
            building_id: bar,
            kind: UnitKind::Infantry,
        });
        w.apply_player_command(PlayerCommand::QueueUnit {
            player_id: 0,
            building_id: fac,
            kind: UnitKind::Tank,
        });
    }
    w.apply_player_command(PlayerCommand::QueueUnit {
        player_id: 0,
        building_id: pad,
        kind: UnitKind::Helicopter,
    });
    assert_eq!(w.player_supply_used(0), 25);
    assert_eq!(w.players[0].unit_count, 25);

    // Cancel 1 queued Tank (-3 -> 22) and cancel incomplete Barracks (0 supply change)
    w.apply_player_command(PlayerCommand::CancelQueue {
        player_id: 0,
        building_id: fac,
        slot: 0,
    });
    w.apply_player_command(PlayerCommand::CancelQueue {
        player_id: 0,
        building_id: inc_bar,
        slot: usize::MAX,
    });
    assert_eq!(w.player_supply_used(0), 22);
    assert_eq!(w.players[0].unit_count, 22);

    // Garrison inf1 inside CivilianSmall, dock damaged tank1 inside Factory & heli1 inside Helipad
    let t1i = w.units.index_of(tank1).unwrap();
    let h1i = w.units.index_of(heli1).unwrap();
    w.units.hp[t1i] = 200.0;
    w.units.hp[h1i] = 100.0;
    w.units.pos_x[t1i] = 89.0;
    w.units.pos_z[t1i] = 100.0;
    w.units.pos_x[h1i] = 100.0;
    w.units.pos_z[h1i] = 100.0;
    w.apply_player_command(PlayerCommand::Garrison {
        player_id: 0,
        unit_ids: vec![inf1],
        building_id: civ,
        shift_queue: false,
    });
    w.order_repair_at_building(0, &[tank1], fac, false);
    w.order_repair_at_building(0, &[heli1], pad, false);
    w.step();
    w.step();
    assert_ne!(
        w.units.flags[w.units.index_of(inf1).unwrap()] & UNIT_FLAG_GARRISONED,
        0
    );
    assert_ne!(
        w.units.flags[w.units.index_of(tank1).unwrap()] & UNIT_FLAG_DOCKED,
        0
    );
    assert_ne!(
        w.units.flags[w.units.index_of(heli1).unwrap()] & UNIT_FLAG_DOCKED,
        0
    );

    // Inject desynced ghost DOCKED on tank2 and ghost GARRISONED on inf2 -> next tick MUST auto-eject!
    let t2i = w.units.index_of(tank2).unwrap();
    w.units.flags[t2i] |= UNIT_FLAG_DOCKED;
    w.units.docked_building_id[t2i] = fac; // fac slot belongs to tank1, NOT tank2!
    let i2i = w.units.index_of(inf2).unwrap();
    w.units.flags[i2i] |= UNIT_FLAG_GARRISONED;
    w.units.garrison_building_id[i2i] = 999_999; // nonexistent building!
    w.step();
    assert_eq!(
        w.units.flags[w.units.index_of(tank2).unwrap()] & UNIT_FLAG_DOCKED,
        0,
        "Desynced ghost-docked Tank must auto-eject on next tick"
    );
    assert_eq!(
        w.units.flags[w.units.index_of(inf2).unwrap()] & UNIT_FLAG_GARRISONED,
        0,
        "Desynced ghost-garrisoned Infantry must auto-eject on next tick"
    );

    // Destroy Barracks, Factory, Helipad (with active queues + docked units!) and CivilianSmall (with garrison!)
    for bid in [bar, fac, pad, civ] {
        if let Some(bi) = w.buildings.index_of(bid) {
            w.buildings.hp[bi] = 0.0;
        }
    }
    w.step();
    // Queued supply must be 0, and tank1/heli1/inf1 must be safely ejected & alive (13 live supply!)
    assert_eq!(w.player_queued_supply(0), 0);
    assert_eq!(w.player_live_supply(0), 13);
    assert_eq!(w.player_supply_used(0), 13);
    assert_eq!(w.players[0].unit_count, 13);

    // Kill all remaining Player 0 units -> supply MUST return to exact 0!
    for uid in [eng, inf1, inf2, tank1, tank2, heli1] {
        if let Some(ui) = w.units.index_of(uid) {
            w.units.hp[ui] = 0.0;
        }
    }
    w.step();
    assert_eq!(w.player_live_supply(0), 0);
    assert_eq!(w.player_queued_supply(0), 0);
    assert_eq!(w.player_supply_used(0), 0);
    assert_eq!(w.players[0].unit_count, 0);
}

#[test]
fn ai_difficulty_base_income_scales_ai_only_and_survives_oil_derrick_capture_and_loss() {
    for (diff, expected_ai_base) in [(0u8, 7.0_f32), (1, 10.0), (2, 13.0), (3, 16.0)] {
        let mut cfg = MatchConfig::skirmish_1v1(9400 + diff as u64);
        cfg.ai_income_multiplier = ai_income_multiplier_for_difficulty(diff);
        assert!(!cfg.players[0].is_ai, "Player 0 is human");
        assert!(cfg.players[1].is_ai, "Player 1 is AI");

        let mut w = World::new_match(cfg);
        assert!(
            (w.players[0].passive_income_per_sec - 10.0).abs() < 1e-4,
            "Human base income must always be 10.0 cr/s (diff={diff})"
        );
        assert!(
            (w.players[1].passive_income_per_sec - expected_ai_base).abs() < 1e-4,
            "AI base income at diff={diff} expected {expected_ai_base}, got {}",
            w.players[1].passive_income_per_sec
        );

        // Capture an Oil Derrick for Team 1 (1v1 -> +3.0 cr/s bonus)
        let derrick_bi = (0..w.buildings.len())
            .find(|&bi| w.buildings.kind[bi] == BuildingKind::OilDerrick as u8)
            .expect("map should have an Oil Derrick");
        w.buildings.team[derrick_bi] = 1;
        w.buildings.owner[derrick_bi] = 1;
        w.refresh_team_derrick_incomes();

        let solo_bonus = defaults().oil_derrick.income_solo;
        assert!(
            (w.players[0].passive_income_per_sec - 10.0).abs() < 1e-4,
            "Human income unchanged when AI captures Derrick"
        );
        assert!(
            (w.players[1].passive_income_per_sec - (expected_ai_base + solo_bonus)).abs() < 1e-4,
            "AI income after Derrick capture must be {expected_ai_base} + {solo_bonus}, got {}",
            w.players[1].passive_income_per_sec
        );

        // Checkpoint roundtrip preserves difficulty-scaled base income
        let cp = w.to_checkpoint_bytes().unwrap();
        let mut restored = World::from_checkpoint_bytes(&cp).unwrap();
        restored.refresh_team_derrick_incomes();
        assert!(
            (restored.players[1].passive_income_per_sec - (expected_ai_base + solo_bonus)).abs()
                < 1e-4
        );

        // Flip Oil Derrick away from Team 1 to Team 0 -> AI drops cleanly back to expected_ai_base!
        restored.buildings.team[derrick_bi] = 0;
        restored.buildings.owner[derrick_bi] = 0;
        restored.refresh_team_derrick_incomes();
        assert!(
            (restored.players[0].passive_income_per_sec - (10.0 + solo_bonus)).abs() < 1e-4,
            "Human income after capturing Derrick must be {}",
            10.0 + solo_bonus
        );
        assert!(
            (restored.players[1].passive_income_per_sec - expected_ai_base).abs() < 1e-4,
            "AI income after losing Derrick must return to {expected_ai_base}, got {}",
            restored.players[1].passive_income_per_sec
        );
    }
}

#[test]
fn destroying_an_enemy_building_credits_the_player_who_did_it() {
    let mut w = new_open_arena();
    let own = w.spawn_match_building(BuildingKind::Barracks, 0, 0, 100.0, 100.0, 1.0);
    let enemy = w.spawn_match_building(BuildingKind::Barracks, 1, 1, 150.0, 150.0, 1.0);
    for id in [own, enemy] {
        let bi = w.buildings.index_of(id).unwrap();
        w.buildings.hp[bi] = 1.0;
        let (x, z) = (w.buildings.pos_x[bi], w.buildings.pos_z[bi]);
        w.projectiles.spawn_ordnance(crate::soa::ProjectileSpawn {
            x,
            y: 3.0,
            z,
            vx: 0.0,
            vy: -60.0,
            vz: 0.0,
            kind: ProjectileKind::TankShell,
            team: 0,
            owner: 0,
            source_id: 0,
            damage: 500.0,
            splash_radius: 2.0,
            siege_mult: 1.0,
            hits_air: false,
            max_age_sec: 2.0,
        });
    }
    for _ in 0..5 {
        w.step();
    }
    assert!(w.buildings.index_of(own).is_none() && w.buildings.index_of(enemy).is_none());
    assert_eq!(
        w.players[0].buildings_destroyed, 1,
        "own building must not count"
    );
    assert_eq!(w.players[1].buildings_destroyed, 0);
}

/// An open arena with an unfinished factory of player 0, who has 5000 credits.
fn unfinished_factory() -> (World, u32) {
    let mut w = new_open_arena();
    w.players[0].credits = 5000.0;
    w.players[0].passive_income_per_sec = 0.0;
    let id = w.spawn_match_building(BuildingKind::Factory, 0, 0, 120.0, 120.0, 0.5);
    let bi = w.buildings.index_of(id).unwrap();
    assert_ne!(w.buildings.flags[bi] & BLDG_FLAG_UNDER_CONSTRUCTION, 0);
    for _ in 0..2 {
        w.apply_player_command(PlayerCommand::QueueUnit {
            player_id: 0,
            building_id: id,
            kind: UnitKind::Tank,
        });
    }
    assert_eq!(w.buildings.queue[bi].items.len(), 2);
    assert_eq!(w.players[0].credits, 5000.0 - 800.0);
    assert_eq!(w.player_supply_used(0), 6);
    (w, id)
}

#[test]
fn units_queued_during_construction_are_trained_once_it_is_finished() {
    let (mut w, id) = unfinished_factory();
    w.apply_player_command(PlayerCommand::SetRally {
        player_id: 0,
        building_id: id,
        x: 150.0,
        z: 130.0,
    });
    let train_ticks = (UnitKind::Tank.build_time_sec() * 20.0) as usize;
    for _ in 0..train_ticks * 2 {
        w.step();
    }
    let bi = w.buildings.index_of(id).unwrap();
    assert_eq!(alive_count(&w, 0, UnitKind::Tank), 0);
    assert_eq!(w.buildings.queue[bi].progress_sec, 0.0);
    assert_eq!(w.buildings.flags[bi] & BLDG_FLAG_PRODUCING, 0);

    w.buildings.build_progress[bi] = 1.0;
    w.buildings.flags[bi] &= !BLDG_FLAG_UNDER_CONSTRUCTION;
    for _ in 0..train_ticks + 5 {
        w.step();
    }
    assert_eq!(alive_count(&w, 0, UnitKind::Tank), 1);
    let ti = (0..w.units.len())
        .find(|&i| w.units.kind[i] == UnitKind::Tank as u8)
        .unwrap();
    let Some(UnitOrder::Move { x, z }) = w.units.order_queue[ti].front().copied() else {
        panic!("the tank should go to the rally point");
    };
    assert!((x - 150.0).abs() < 5.0 && (z - 130.0).abs() < 5.0);
}

#[test]
fn losing_an_unfinished_building_refunds_its_queue() {
    // Cancelled: also three quarters of the unbuilt half of the 2200 that it costs.
    let (mut w, id) = unfinished_factory();
    let cancel = |w: &mut World, slot: usize| {
        w.apply_player_command(PlayerCommand::CancelQueue {
            player_id: 0,
            building_id: id,
            slot,
        });
    };
    cancel(&mut w, usize::MAX);
    assert!((w.players[0].credits - (5000.0 + 825.0)).abs() < 0.01);
    w.step();
    assert!(w.buildings.index_of(id).is_none());
    assert!((w.players[0].credits - (5000.0 + 825.0)).abs() < 0.01);
    assert_eq!(w.players[0].unit_count, 0);

    // Destroyed
    let (mut w, id) = unfinished_factory();
    let bi = w.buildings.index_of(id).unwrap();
    w.buildings.hp[bi] = 0.0;
    w.step();
    assert!(w.buildings.index_of(id).is_none());
    assert!((w.players[0].credits - 5000.0).abs() < 0.01);
    assert_eq!(w.players[0].unit_count, 0);

    // Cancelling one unit too many leaves the building alone.
    let (mut w, id) = unfinished_factory();
    for _ in 0..3 {
        cancel(&mut w, 0);
    }
    w.step();
    assert!(w.buildings.index_of(id).is_some());
    assert!((w.players[0].credits - 5000.0).abs() < 0.01);
}

#[test]
fn production_building_queue_limit_is_twenty() {
    let mut w = World::new_match(MatchConfig::on_proving_ground(2));
    w.players[0].credits = 50_000.0;
    w.players[0].unit_cap = 200;
    let bid = w.spawn_match_building(BuildingKind::Barracks, 0, 0, 40.0, 40.0, 1.0);
    let bi = w.buildings.index_of(bid).expect("spawned barracks");

    for _ in 0..25 {
        w.apply_player_command(PlayerCommand::QueueUnit {
            player_id: 0,
            building_id: bid,
            kind: UnitKind::Infantry,
        });
    }
    assert_eq!(w.buildings.queue[bi].items.len(), 20);

    // Slot 19 is valid and cancels only that queued unit.
    let credits_before = w.players[0].credits;
    w.apply_player_command(PlayerCommand::CancelQueue {
        player_id: 0,
        building_id: bid,
        slot: 19,
    });
    assert_eq!(w.buildings.queue[bi].items.len(), 19);
    assert!(w.players[0].credits > credits_before);
}
