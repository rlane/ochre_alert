//! Construction, repair and respawning.

use super::support::*;
use crate::*;

#[test]
fn engineer_build_on_arrival_cooperative_assist_and_queue_cancel() {
    let mut world = World::new_match(MatchConfig::on_proving_ground(4));
    let eng0 = world.units.ids[0]; // player 0 (team 0)
    let eng2 = world.units.ids[2]; // player 2 (team 0 teammate!)
    let sx = world.units.pos_x[0];
    let sz = world.units.pos_z[0];

    // Order Engineer 0 to build a Barracks at a valid Open-ground spot ~12 tiles away: credits MUST NOT be deducted yet!
    let (build_x, build_z) = (0..24)
        .find_map(|step| {
            let ang = (step as f32) * std::f32::consts::TAU / 24.0;
            let tx = sx + ang.cos() * 12.0;
            let tz = sz + ang.sin() * 12.0;
            world
                .terrain
                .can_place_building(BuildingKind::Barracks, tx, tz)
                .then_some((tx, tz))
        })
        .expect("valid off-road Barracks build site near spawn");
    world.apply_player_command(PlayerCommand::BuildOrder {
        player_id: 0,
        engineer_id: eng0,
        kind: BuildingKind::Barracks,
        x: build_x,
        z: build_z,
        shift_queue: false,
    });
    assert!((world.player_state(0).unwrap().credits - STARTING_CREDITS).abs() < 1e-3);
    let init_bldgs = world.buildings.len();

    // Step until Engineer arrives and lays foundation
    let mut barrack_id = 0;
    for _ in 0..120 {
        world.step();
        if world.buildings.len() > init_bldgs {
            barrack_id = *world.buildings.ids.last().unwrap();
            break;
        }
    }
    assert_ne!(barrack_id, 0, "Engineer should lay foundation on arrival");
    assert!(world.player_state(0).unwrap().credits < STARTING_CREDITS - 1000.0);

    // Teammate Engineer 2 assists constructing Player 0's Barracks!
    world.apply_player_command(PlayerCommand::RepairOrAssist {
        player_id: 2,
        engineer_ids: vec![eng2],
        building_id: barrack_id,
        shift_queue: false,
    });
    for _ in 0..520 {
        world.step();
        if let Some(bi) = world.buildings.index_of(barrack_id) {
            if world.buildings.build_progress[bi] >= 1.0 {
                break;
            }
        }
    }
    let bi = world.buildings.index_of(barrack_id).unwrap();
    assert_eq!(world.buildings.build_progress[bi], 1.0);
    assert!(world.counters.buildings_constructed >= 1);

    // Enqueue Infantry (80cr) then cancel -> 100% refund
    let credits_before = world.player_state(0).unwrap().credits;
    world.apply_player_command(PlayerCommand::QueueUnit {
        player_id: 0,
        building_id: barrack_id,
        kind: UnitKind::Infantry,
    });
    assert!((world.player_state(0).unwrap().credits - (credits_before - 80.0)).abs() < 1e-2);
    world.apply_player_command(PlayerCommand::CancelQueue {
        player_id: 0,
        building_id: barrack_id,
        slot: 0,
    });
    assert!((world.player_state(0).unwrap().credits - credits_before).abs() < 1e-2);
}

#[test]
fn engineer_auto_respawn_and_victory_condition() {
    // 2v2: Player 0 & Player 2 on Team 0; Player 1 & Player 3 on Team 1
    let mut world = World::new_match(MatchConfig::on_proving_ground(4));
    let (bx0, bz0) = world
        .terrain
        .find_nearest_passable(UnitKind::Tank, 44.0, 212.0, 10);
    let (bx1, bz1) = world
        .terrain
        .find_nearest_passable(UnitKind::Tank, 212.0, 44.0, 10);

    // Teammate Player 2 has a Barracks on Team 0; Player 1 has a Barracks on Team 1
    let _t0_barrack = world.spawn_match_building(BuildingKind::Barracks, 0, 2, bx0, bz0, 1.0);
    let t1_barrack = world.spawn_match_building(BuildingKind::Barracks, 1, 1, bx1, bz1, 1.0);

    // Kill Player 0's starting Engineer -> Player 0 has 0 Engineers & 0 Barracks -> auto-respawn!
    let p0_eng_idx = (0..world.units.len())
        .find(|&i| world.units.owner[i] == 0)
        .unwrap();
    world.units.hp[p0_eng_idx] = 0.0;

    // 12 seconds = 240 ticks + margin
    for _ in 0..260 {
        world.step();
    }
    assert!(world.counters.engineer_respawns >= 1);
    assert!(
        world.units.owner.contains(&0),
        "Player 0 should receive replacement Engineer at teammate Barracks"
    );

    // Destroy Team 1's only production building -> Team 0 wins!
    let bi1 = world.buildings.index_of(t1_barrack).unwrap();
    world.buildings.hp[bi1] = 0.0;
    world.step();
    assert_eq!(world.winner_team(), Some(0));
}

#[test]
fn fresh_engineer_starts_with_auto_flags_clear_and_activates_on_first_command() {
    use crate::abi::{HDR_UNIT_COUNT, UNIT_ENTITY_ID, UNIT_FLAGS, UNIT_STRIDE_WORDS};
    use crate::types::{UNIT_FLAG_AUTO_REPAIR, UNIT_FLAG_AUTO_SCRAP};

    let mut w = World::new_match(MatchConfig::on_proving_ground(2));
    let eng = w.spawn_match_unit(UnitKind::Engineer, 0, 0, 48.0, 206.0, 0.0);
    w.refresh_spatial_and_fow();

    let mut snap = RenderSnapshotBuffer::new(256, 128, 128, 256);
    let read_flags = |s: &RenderSnapshotBuffer| -> u32 {
        let count = s.header[HDR_UNIT_COUNT] as usize;
        for idx in 0..count {
            let base = idx * UNIT_STRIDE_WORDS;
            if s.units[base + UNIT_ENTITY_ID] == eng {
                return s.units[base + UNIT_FLAGS];
            }
        }
        panic!("engineer missing from snapshot");
    };

    // Newly spawned Engineer MUST have AUTO_REPAIR == 0 and AUTO_SCRAP == 0
    snap.write_from_world(&w, 0.0);
    let f0 = read_flags(&snap);
    assert_eq!(f0 & UNIT_FLAG_AUTO_REPAIR, 0);
    assert_eq!(f0 & UNIT_FLAG_AUTO_SCRAP, 0);

    // First EngineerAutoMode enabling auto_reclaim sets UNIT_FLAG_AUTO_SCRAP immediately
    w.apply_player_command(PlayerCommand::EngineerAutoMode {
        player_id: 0,
        engineer_ids: vec![eng],
        auto_repair: false,
        auto_reclaim: true,
        reclaim_center_x: 48.0,
        reclaim_center_z: 206.0,
        reclaim_radius: 24.0,
    });
    snap.write_from_world(&w, 0.0);
    let f1 = read_flags(&snap);
    assert_eq!(f1 & UNIT_FLAG_AUTO_REPAIR, 0);
    assert_ne!(f1 & UNIT_FLAG_AUTO_SCRAP, 0);
}

#[test]
fn building_repair_rate_35hps_coop_scaling_credit_cost_and_broke_half_speed() {
    // 1. Solo repair at 35 HP/s + 18% building cost per full HP bar
    let mut w = new_open_arena();
    w.players[0].passive_income_per_sec = 0.0;
    w.players[0].credits = 500.0;
    let bid = w.spawn_match_building(BuildingKind::Barracks, 0, 0, 120.0, 120.0, 1.0);
    let bi = w.buildings.index_of(bid).unwrap();
    w.buildings.hp[bi] = 1000.0; // missing 1000 / 2000 HP (50% bar)

    let eng = w.spawn_match_unit(UnitKind::Engineer, 0, 0, 124.2, 120.0, std::f32::consts::PI);
    w.apply_player_command(PlayerCommand::RepairOrAssist {
        player_id: 0,
        engineer_ids: vec![eng],
        building_id: bid,
        shift_queue: false,
    });
    // Step 20 ticks (1.0s) -> expect +35.0 HP and cost = 0.18 * 1200 * (35/2000) = 3.78 credits
    for _ in 0..20 {
        w.step();
    }
    let bi = w.buildings.index_of(bid).unwrap();
    let gained = w.buildings.hp[bi] - 1000.0;
    assert!(
        (gained - 35.0).abs() < 0.5,
        "solo building repair should be 35 HP/s, got {gained:.2}"
    );
    let expected_cost = defaults().repair.cost
        * (BuildingKind::Barracks.credit_cost() as f32)
        * (gained / BuildingKind::Barracks.max_hp());
    let spent = 500.0 - w.players[0].credits;
    assert!(
        (spent - expected_cost).abs() < 0.1,
        "expected repair cost {expected_cost:.3}, spent {spent:.3}"
    );

    // 2. Cooperative geometric diminishing returns (2 Engineers = 35 * 1.5 = 52.5 HP/s)
    let eng2 = w.spawn_match_unit(UnitKind::Engineer, 0, 0, 115.8, 120.0, 0.0);
    w.apply_player_command(PlayerCommand::RepairOrAssist {
        player_id: 0,
        engineer_ids: vec![eng2],
        building_id: bid,
        shift_queue: false,
    });
    let hp_before_coop = w.buildings.hp[bi];
    for _ in 0..20 {
        w.step();
    }
    let coop_gained = w.buildings.hp[w.buildings.index_of(bid).unwrap()] - hp_before_coop;
    assert!(
        (coop_gained - 35.0 * 1.5).abs() < 1.0,
        "2-Engineer geometric repair should be 52.5 HP/s, got {coop_gained:.2}"
    );

    // 3. Broke player (< 50 credits) repairs at 50% speed for FREE (never locked out!)
    w.players[0].credits = 20.0;
    let hp_before_broke = w.buildings.hp[w.buildings.index_of(bid).unwrap()];
    for _ in 0..20 {
        w.step();
    }
    let broke_gained = w.buildings.hp[w.buildings.index_of(bid).unwrap()] - hp_before_broke;
    assert!(
        (broke_gained - 35.0 * 1.5 * 0.5).abs() < 1.0,
        "broke player should repair at 50% speed (26.25 HP/s for 2 eng), got {broke_gained:.2}"
    );
    assert!(
        (w.players[0].credits - 20.0).abs() < 1e-4,
        "broke repair must be free, credits changed to {}",
        w.players[0].credits
    );

    // 4. Combat-repair throttle: external repair runs at 40% speed for 3.0s after taking damage,
    //    then resumes 100% speed once out of fire.
    w.players[0].credits = 500.0;
    let bi_uf = w.buildings.index_of(bid).unwrap();
    w.buildings.time_since_damaged[bi_uf] = 0.0;
    let hp_before_uf = w.buildings.hp[bi_uf];
    for _ in 0..20 {
        w.step();
    }
    let uf_gained = w.buildings.hp[w.buildings.index_of(bid).unwrap()] - hp_before_uf;
    let expected_uf = defaults().repair.building_per_sec * 1.5 * defaults().repair.under_fire_mult;
    assert!(
        (uf_gained - expected_uf).abs() < 1.0,
        "under-fire building repair should be throttled to {expected_uf:.2} HP/s, got {uf_gained:.2}"
    );
    for _ in 0..50 {
        w.step();
    }
    let hp_after_cool = w.buildings.hp[w.buildings.index_of(bid).unwrap()];
    for _ in 0..20 {
        w.step();
    }
    let recovered = w.buildings.hp[w.buildings.index_of(bid).unwrap()] - hp_after_cool;
    assert!(
        (recovered - defaults().repair.building_per_sec * 1.5).abs() < 1.0,
        "after under_fire_delay, full repair speed should resume, got {recovered:.2}"
    );
}

#[test]
fn allow_building_on_roads_disallow_on_bridges_and_fallback_engineer_respawn() {
    // 1. Allow building on Road tiles, disallow on Bridge tiles
    let mut w = new_open_arena();
    assert!(w
        .terrain
        .can_place_building(BuildingKind::Barracks, 120.0, 120.0));
    w.terrain.set_cell(120, 120, TerrainCell::Road, 1.0);
    assert!(
        w.terrain
            .can_place_building(BuildingKind::Barracks, 120.0, 120.0),
        "Buildings must be placeable on Road tiles"
    );
    w.terrain.set_cell(120, 120, TerrainCell::Bridge, 1.0);
    assert!(
        !w.terrain
            .can_place_building(BuildingKind::Barracks, 120.0, 120.0),
        "Buildings must NOT be placeable on Bridge tiles"
    );

    // 2. Fallback Engineer auto-respawn in 1v1 at own surviving Factory after 18s (360 ticks)
    let mut w1 = new_open_arena();
    w1.players[0].has_built_production = true;
    w1.players[1].has_built_production = true;
    w1.spawn_match_building(BuildingKind::Factory, 0, 0, 100.0, 120.0, 1.0);
    w1.spawn_match_building(BuildingKind::Barracks, 1, 1, 160.0, 120.0, 1.0);
    // Player 0 has 0 Engineers & 0 Barracks, only a Factory!
    for _ in 0..355 {
        w1.step();
    }
    assert_eq!(
        alive_count(&w1, 0, UnitKind::Engineer),
        0,
        "Fallback Factory respawn must wait full 18.0s (not 12s)"
    );
    let mut saw_respawn_alert = false;
    for _ in 0..10 {
        w1.step();
        if w1.fx.alerts.iter().any(|a| {
            a.alert_kind == ALERT_KIND_ENGINEER_RESPAWNED && a.player_id == 0 && a.team == 0
        }) {
            saw_respawn_alert = true;
        }
    }
    assert_eq!(
        alive_count(&w1, 0, UnitKind::Engineer),
        1,
        "Player 0 must auto-respawn a free Engineer at surviving Factory after 18s"
    );
    assert!(
        saw_respawn_alert,
        "Engineer respawn must emit tactical alert"
    );
}

#[test]
fn engineer_field_tank_repair_28hps_50pct_cap_auto_repair_and_zero_vibration() {
    let mut w = new_open_arena();
    w.players[0].passive_income_per_sec = 0.0;
    w.players[0].credits = 500.0;

    let tank = w.spawn_match_unit(UnitKind::Tank, 0, 0, 120.0, 120.0, 0.0);
    let ti = w.units.index_of(tank).unwrap();
    w.units.hp[ti] = 100.0; // < 50% of 550 (= 275 HP)
    let eng = w.spawn_match_unit(UnitKind::Engineer, 0, 0, 114.0, 120.0, 0.0);

    // Enable Auto-Repair (Q) with no buildings -> should automatically repair nearby Tank < 50% HP!
    w.apply_player_command(PlayerCommand::EngineerAutoMode {
        player_id: 0,
        engineer_ids: vec![eng],
        auto_repair: true,
        auto_reclaim: false,
        reclaim_center_x: 114.0,
        reclaim_center_z: 120.0,
        reclaim_radius: 24.0,
    });

    // Walk into standoff & repair
    let mut working_ticks = 0u32;
    let mut max_work_disp = 0.0_f32;
    let mut prev_pos = (114.0_f32, 120.0_f32);
    let mut hp_after_1s_work: Option<f32> = None;
    let mut hp_at_work_start = 100.0_f32;

    for _ in 0..240 {
        w.step();
        let ei = w.units.index_of(eng).unwrap();
        let cur = (w.units.pos_x[ei], w.units.pos_z[ei]);
        if (w.units.flags[ei] & crate::types::UNIT_FLAG_WORKING) != 0 {
            if working_ticks == 0 {
                hp_at_work_start = w.units.hp[w.units.index_of(tank).unwrap()];
            }
            working_ticks += 1;
            if working_ticks >= 3 {
                let disp = (cur.0 - prev_pos.0).hypot(cur.1 - prev_pos.1);
                max_work_disp = max_work_disp.max(disp);
            }
            if working_ticks == 21 {
                hp_after_1s_work = Some(w.units.hp[w.units.index_of(tank).unwrap()]);
            }
        }
        prev_pos = cur;
    }

    let gained_1s =
        hp_after_1s_work.expect("Engineer should reach and repair Tank") - hp_at_work_start;
    assert!(
        (gained_1s - 28.0).abs() < 2.0,
        "Solo Engineer Tank repair should be 28 HP/s, got {gained_1s:.2}"
    );
    assert!(
        max_work_disp < 0.01,
        "Engineer repairing Tank must hold clean standoff with zero vibration (max_disp={max_work_disp:.4})"
    );
    let final_hp = w.units.hp[w.units.index_of(tank).unwrap()];
    assert!(
        (final_hp - 275.0).abs() < 0.25,
        "Engineer field repair MUST strictly stop at 50% Tank max_hp (275.0), got {final_hp:.2}"
    );
    assert!(
        w.players[0].credits < 500.0 && w.players[0].credits > 450.0,
        "Engineer Tank repair should deduct modest 18% proportional cost, credits={:.2}",
        w.players[0].credits
    );
}

#[test]
fn factory_tank_dock_repair_to_100pct_single_slot_abort_eject_destroy_and_abi_progress() {
    use crate::abi::{BLDG_BUILD_PROGRESS, BLDG_ENTITY_ID, BLDG_FLAGS_SIZE, BUILDING_STRIDE_WORDS};

    let mut w = new_open_arena();
    w.players[0].passive_income_per_sec = 0.0;
    w.players[0].credits = 1000.0;

    let fac = w.spawn_match_building(BuildingKind::Factory, 0, 0, 120.0, 120.0, 1.0);
    let t1 = w.spawn_match_unit(UnitKind::Tank, 0, 0, 126.0, 120.0, std::f32::consts::PI);
    let t2 = w.spawn_match_unit(UnitKind::Tank, 0, 0, 129.0, 120.0, std::f32::consts::PI);
    let t1_i0 = w.units.index_of(t1).unwrap();
    let t2_i0 = w.units.index_of(t2).unwrap();
    w.units.hp[t1_i0] = 200.0;
    w.units.hp[t2_i0] = 200.0;

    // Order both damaged Tanks to repair at the same Factory -> one at a time!
    w.order_repair_at_building(0, &[t1, t2], fac, false);
    for _ in 0..15 {
        w.step();
    }

    let fi = w.buildings.index_of(fac).unwrap();
    let t1i = w.units.index_of(t1).unwrap();
    let t2i = w.units.index_of(t2).unwrap();
    assert_eq!(
        w.buildings.reloading_heli_id[fi], t1,
        "t1 should claim single Factory repair slot"
    );
    assert_ne!(
        w.units.flags[t1i] & UNIT_FLAG_DOCKED,
        0,
        "t1 should enter Factory (UNIT_FLAG_DOCKED)"
    );
    assert_eq!(
        w.units.flags[t2i] & UNIT_FLAG_DOCKED,
        0,
        "t2 must wait outside while Factory is occupied"
    );
    assert!(
        !w.fow.is_unit_visible_to_team(&w.units, t1i, 1),
        "Docked Tank must be hidden/untargetable to enemy team"
    );

    // ABI publishes BLDG_FLAG_REPAIRING_UNIT and live HP ratio in BLDG_BUILD_PROGRESS
    let mut snaps = DoubleBufferedSnapshots::new(64, 32, 16, 16);
    snaps.publish(&w, 0.0);
    let front = snaps.front();
    let mut saw_repair_abi = false;
    for k in 0..front.header[crate::abi::HDR_BUILDING_COUNT] as usize {
        let base = k * BUILDING_STRIDE_WORDS;
        if front.buildings[base + BLDG_ENTITY_ID] == fac {
            let bflags = (front.buildings[base + BLDG_FLAGS_SIZE] & 0xFFFF) as u16;
            let prog = f32::from_bits(front.buildings[base + BLDG_BUILD_PROGRESS]);
            assert_ne!(bflags & BLDG_FLAG_REPAIRING_UNIT, 0);
            assert!(
                prog > 0.35 && prog < 0.99,
                "repair progress should be in (0.35, 0.99), got {prog}"
            );
            saw_repair_abi = true;
        }
    }
    assert!(saw_repair_abi);

    // Control-group selection still preserves docked Tank & Move order immediately aborts/ejects it!
    assert_eq!(
        w.select_entity_ids(0, &[t1]),
        1,
        "Control group recall must preserve docked Tank"
    );
    let hp_before_abort = w.units.hp[w.units.index_of(t1).unwrap()];
    w.apply_player_command(PlayerCommand::Move {
        player_id: 0,
        unit_ids: vec![t1],
        x: 140.0,
        z: 120.0,
        shift_queue: false,
    });
    assert_eq!(
        w.units.flags[w.units.index_of(t1).unwrap()] & UNIT_FLAG_DOCKED,
        0
    );
    assert_eq!(
        w.buildings.reloading_heli_id[w.buildings.index_of(fac).unwrap()],
        0
    );
    assert!((w.units.hp[w.units.index_of(t1).unwrap()] - hp_before_abort).abs() < 1e-3);

    // Now t2 enters Factory and repairs to 100% HP (550.0) and auto-exits!
    for _ in 0..160 {
        w.step();
    }
    let t2i_done = w.units.index_of(t2).unwrap();
    assert!(
        (w.units.hp[t2i_done] - 550.0).abs() < 0.1,
        "t2 should repair to 100% HP"
    );
    assert_eq!(
        w.units.flags[t2i_done] & UNIT_FLAG_DOCKED,
        0,
        "t2 should auto-exit when full HP"
    );
    assert_eq!(
        w.buildings.reloading_heli_id[w.buildings.index_of(fac).unwrap()],
        0
    );

    // Destroy Factory while t1 is docked inside -> t1 MUST be safely ejected at current HP!
    let t1_idx = w.units.index_of(t1).unwrap();
    w.units.pos_x[t1_idx] = 124.5;
    w.units.pos_z[t1_idx] = 120.0;
    w.units.hp[t1_idx] = 220.0;
    w.order_repair_at_building(0, &[t1], fac, false);
    for _ in 0..5 {
        w.step();
    }
    assert_ne!(
        w.units.flags[w.units.index_of(t1).unwrap()] & UNIT_FLAG_DOCKED,
        0
    );
    let hp_at_destroy = w.units.hp[w.units.index_of(t1).unwrap()];
    let fac_i_destroy = w.buildings.index_of(fac).unwrap();
    w.buildings.hp[fac_i_destroy] = 0.0;
    w.step();
    assert!(
        w.buildings.index_of(fac).is_none(),
        "Factory should be destroyed"
    );
    let t1_ejected = w
        .units
        .index_of(t1)
        .expect("Docked Tank must NEVER be deleted on Factory death");
    assert_eq!(w.units.flags[t1_ejected] & UNIT_FLAG_DOCKED, 0);
    assert!((w.units.hp[t1_ejected] - hp_at_destroy).abs() < 10.0);
}

#[test]
fn tank_repair_hotkey_finds_nearest_free_factory_and_skips_full_hp() {
    let mut w = new_open_arena();
    w.players[0].credits = 2000.0;
    // 1 under-construction Factory (closest — MUST be skipped!), 2 completed friendly Factories, 1 enemy Factory
    let _fac_inc = w.spawn_match_building(BuildingKind::Factory, 0, 0, 108.0, 110.0, 0.4);
    let fac_near = w.spawn_match_building(BuildingKind::Factory, 0, 0, 118.0, 120.0, 1.0);
    let fac_far = w.spawn_match_building(BuildingKind::Factory, 0, 0, 132.0, 120.0, 1.0);
    let _fac_enemy = w.spawn_match_building(BuildingKind::Factory, 1, 1, 106.0, 136.0, 1.0);

    let t_dmg1 = w.spawn_match_unit(UnitKind::Tank, 0, 0, 100.0, 120.0, 0.0);
    let t_dmg2 = w.spawn_match_unit(UnitKind::Tank, 0, 0, 100.0, 126.0, 0.0);
    let t_full = w.spawn_match_unit(UnitKind::Tank, 0, 0, 100.0, 114.0, 0.0);
    let d1_idx = w.units.index_of(t_dmg1).unwrap();
    let d2_idx = w.units.index_of(t_dmg2).unwrap();
    w.units.hp[d1_idx] = 200.0;
    w.units.hp[d2_idx] = 240.0;

    // Hotkey `R` (`target = 0`)
    w.order_repair_at_building(0, &[t_dmg1, t_dmg2, t_full], 0, false);

    // Full-HP Tank MUST be skipped!
    assert!(
        w.units.order_queue[w.units.index_of(t_full).unwrap()].is_empty(),
        "Full-HP Tank must be skipped when RepairAtBuilding target == 0"
    );
    // Damaged Tanks distribute cleanly across the 2 distinct completed friendly Factories!
    let o1 = w.units.order_queue[w.units.index_of(t_dmg1).unwrap()]
        .front()
        .copied();
    let o2 = w.units.order_queue[w.units.index_of(t_dmg2).unwrap()]
        .front()
        .copied();
    assert_eq!(
        o1,
        Some(UnitOrder::RepairAtBuilding {
            building_id: fac_near
        })
    );
    assert_eq!(
        o2,
        Some(UnitOrder::RepairAtBuilding {
            building_id: fac_far
        })
    );

    for _ in 0..300 {
        w.step();
    }
    assert!((w.units.hp[w.units.index_of(t_dmg1).unwrap()] - 550.0).abs() < 0.5);
    assert!((w.units.hp[w.units.index_of(t_dmg2).unwrap()] - 550.0).abs() < 0.5);
}

#[test]
fn building_keepout_zones_6tile_same_team_and_4tile_forest() {
    let mut w = new_open_arena();
    // Barracks at (120, 120) occupies [118..122) x [118..122), footprint cells 118..=121
    assert!(w.can_place_building_for_team(120, 120, BuildingKind::Barracks, 0));

    // 1. Forest clearance: forest tile at ix=125 is Chebyshev distance 4 from cell 121 (gap=3 < 4) -> BLOCKED!
    w.terrain.set_cell(125, 120, TerrainCell::Forest, 1.0);
    assert_eq!(
        w.placement_problem(BuildingKind::Barracks, 120.0, 120.0, 0),
        Some(PlacementProblem::Forest),
        "Forest at Chebyshev distance 4 (gap=3) from footprint must block placement"
    );

    // Move forest tile to ix=126 (Chebyshev distance 5 from cell 121 -> 4 open tiles gap) -> ALLOWED!
    w.terrain.set_cell(125, 120, TerrainCell::Open, 1.0);
    w.terrain.set_cell(126, 120, TerrainCell::Forest, 1.0);
    assert_eq!(
        w.placement_problem(BuildingKind::Barracks, 120.0, 120.0, 0),
        None,
        "Forest at Chebyshev distance 5 (4 full clear tiles edge-to-edge) must be allowed"
    );

    // 2. Same-team 6-tile edge-to-edge building keep-out:
    //    Place Team 0 Barracks (4x4, half=2.0) at (100, 120).
    w.spawn_match_building(BuildingKind::Barracks, 0, 0, 100.0, 120.0, 1.0);
    // Another Team 0 Barracks at (109, 120): gap = 9 - (2 + 2) = 5.0 < 6.0 -> BLOCKED!
    assert!(
        !w.can_place_building_for_team(109, 120, BuildingKind::Barracks, 0),
        "Same-team building with 5-tile edge gap (< 6) must be rejected"
    );
    // At (110, 120): gap = 10 - (2 + 2) = 6.0 >= 6.0 -> ALLOWED!
    assert!(
        w.can_place_building_for_team(110, 120, BuildingKind::Barracks, 0),
        "Same-team building with exact 6-tile edge gap must be allowed"
    );
    // Factory (5x5, half=2.5) at (110, 120): gap = 10 - (2 + 2.5) = 5.5 < 6.0 -> BLOCKED; at (111, 120): gap = 6.5 -> ALLOWED!
    assert!(!w.can_place_building_for_team(110, 120, BuildingKind::Factory, 0));
    assert!(w.can_place_building_for_team(111, 120, BuildingKind::Factory, 0));
    // Enemy Team 1 Barracks at (106, 120): gap = 2.0 (non-overlapping) -> ALLOWED!
    assert!(
        w.can_place_building_for_team(106, 120, BuildingKind::Barracks, 1),
        "Keep-out applies to same-team structures only; enemy non-overlapping placement stays allowed"
    );
}

#[test]
fn engineer_repairs_garrisoned_civilian_building_up_to_two_thirds_and_stops_when_ungarrisoned() {
    use crate::types::{BLDG_FLAG_RUINED, UNIT_FLAG_GARRISONED, UNIT_FLAG_STEALTH};

    let mut w = new_open_arena();
    w.players[0].passive_income_per_sec = 0.0;
    w.players[0].credits = 500.0;

    // 1. Ungarrisoned CivilianSmall (900 max HP, 2/3 cap = 600.0) cannot be repaired
    let civ_s = w.spawn_match_building(
        BuildingKind::CivilianSmall,
        NEUTRAL_ID,
        NEUTRAL_ID,
        120.0,
        120.0,
        1.0,
    );
    let csi = w.buildings.index_of(civ_s).unwrap();
    w.buildings.hp[csi] = 300.0;

    let eng = w.spawn_match_unit(UnitKind::Engineer, 0, 0, 123.5, 120.0, std::f32::consts::PI);
    w.apply_player_command(PlayerCommand::RepairOrAssist {
        player_id: 0,
        engineer_ids: vec![eng],
        building_id: civ_s,
        shift_queue: false,
    });
    for _ in 0..10 {
        w.step();
    }
    assert!(
        (w.buildings.hp[w.buildings.index_of(civ_s).unwrap()] - 300.0).abs() < 1e-3,
        "ungarrisoned CivilianSmall must NOT be repaired"
    );
    assert!(
        w.units.order_queue[w.units.index_of(eng).unwrap()].is_empty(),
        "order on ungarrisoned CivilianSmall should pop cleanly"
    );

    // 2. Garrison friendly Infantry inside CivilianSmall -> repairs at 35 HP/s strictly up to 2/3 (600.0 HP)
    let inf = w.spawn_match_unit(UnitKind::Infantry, 0, 0, 120.0, 120.0, 0.0);
    let ii = w.units.index_of(inf).unwrap();
    let csi = w.buildings.index_of(civ_s).unwrap();
    w.buildings.garrison_units[csi].push(inf);
    w.buildings.garrison_count[csi] = 1;
    w.units.garrison_building_id[ii] = civ_s;
    w.units.flags[ii] |= UNIT_FLAG_GARRISONED | UNIT_FLAG_STEALTH;

    w.apply_player_command(PlayerCommand::RepairOrAssist {
        player_id: 0,
        engineer_ids: vec![eng],
        building_id: civ_s,
        shift_queue: false,
    });
    // Step 20 ticks (1.0s) -> expect +35.0 HP
    for _ in 0..20 {
        w.step();
    }
    let gained_1s = w.buildings.hp[w.buildings.index_of(civ_s).unwrap()] - 300.0;
    assert!(
        (gained_1s - 35.0).abs() < 0.5,
        "garrisoned CivilianSmall repair should run at 35 HP/s, got {gained_1s:.2}"
    );

    // Step 220 more ticks (11.0s) -> must reach and stop STRICTLY at 2/3 max_hp (600.0)
    for _ in 0..220 {
        w.step();
    }
    let cap_s = BuildingKind::CivilianSmall.max_hp() * defaults().repair.garrison_max;
    let final_hp_s = w.buildings.hp[w.buildings.index_of(civ_s).unwrap()];
    assert!(
        (final_hp_s - cap_s).abs() < 0.1,
        "garrisoned CivilianSmall repair must stop strictly at 2/3 max_hp ({cap_s:.1}), got {final_hp_s:.2}"
    );
    assert!(
        w.units.order_queue[w.units.index_of(eng).unwrap()].is_empty(),
        "Engineer should cleanly finish RepairOrAssist once 2/3 HP cap is reached"
    );

    // 3. Garrisoned CivilianLarge (1800 max HP, 2/3 cap = 1200.0) stops immediately when Infantry leave!
    let civ_l = w.spawn_match_building(
        BuildingKind::CivilianLarge,
        NEUTRAL_ID,
        NEUTRAL_ID,
        140.0,
        120.0,
        1.0,
    );
    let cli = w.buildings.index_of(civ_l).unwrap();
    w.buildings.hp[cli] = 700.0;
    let inf2 = w.spawn_match_unit(UnitKind::Infantry, 0, 0, 140.0, 120.0, 0.0);
    let ii2 = w.units.index_of(inf2).unwrap();
    w.buildings.garrison_units[cli].push(inf2);
    w.buildings.garrison_count[cli] = 1;
    w.units.garrison_building_id[ii2] = civ_l;
    w.units.flags[ii2] |= UNIT_FLAG_GARRISONED | UNIT_FLAG_STEALTH;

    let eng2 = w.spawn_match_unit(UnitKind::Engineer, 0, 0, 144.2, 120.0, std::f32::consts::PI);
    w.apply_player_command(PlayerCommand::RepairOrAssist {
        player_id: 0,
        engineer_ids: vec![eng2],
        building_id: civ_l,
        shift_queue: false,
    });
    for _ in 0..20 {
        w.step();
    }
    let hp_mid = w.buildings.hp[w.buildings.index_of(civ_l).unwrap()];
    assert!(
        hp_mid > 730.0 && hp_mid < 740.0,
        "expected ~735 HP mid-repair, got {hp_mid:.2}"
    );

    // Eject garrisoned Infantry -> Engineer must immediately halt repair!
    w.apply_player_command(PlayerCommand::Ungarrison {
        player_id: 0,
        building_id: civ_l,
    });
    for _ in 0..20 {
        w.step();
    }
    let hp_after_eject = w.buildings.hp[w.buildings.index_of(civ_l).unwrap()];
    assert!(
        (hp_after_eject - hp_mid).abs() < 0.05,
        "repair must stop immediately when friendly infantry ungarrison (was {hp_mid:.2}, now {hp_after_eject:.2})"
    );
    assert!(
        w.units.order_queue[w.units.index_of(eng2).unwrap()].is_empty(),
        "Engineer order should pop cleanly after building is ungarrisoned"
    );

    // 4. Ruined Civilian Building cannot be repaired even if somehow marked occupied
    let cli = w.buildings.index_of(civ_l).unwrap();
    w.buildings.flags[cli] |= BLDG_FLAG_RUINED;
    let inf3 = w.spawn_match_unit(UnitKind::Infantry, 0, 0, 140.0, 120.0, 0.0);
    let ii3 = w.units.index_of(inf3).unwrap();
    w.buildings.garrison_units[cli].push(inf3);
    w.buildings.garrison_count[cli] = 1;
    w.units.garrison_building_id[ii3] = civ_l;
    w.units.flags[ii3] |= UNIT_FLAG_GARRISONED | UNIT_FLAG_STEALTH;
    w.apply_player_command(PlayerCommand::RepairOrAssist {
        player_id: 0,
        engineer_ids: vec![eng2],
        building_id: civ_l,
        shift_queue: false,
    });
    for _ in 0..10 {
        w.step();
    }
    assert!(
        (w.buildings.hp[w.buildings.index_of(civ_l).unwrap()] - hp_after_eject).abs() < 0.05,
        "ruined Civilian Building must never be repaired"
    );
}

#[test]
fn engineer_auto_repair_prioritizes_production_then_garrisoned_civilian_then_tank() {
    use crate::types::{UNIT_FLAG_GARRISONED, UNIT_FLAG_STEALTH};

    let mut w = new_open_arena();
    w.players[0].passive_income_per_sec = 0.0;
    w.players[0].credits = 1000.0;

    // Place damaged Barracks (only missing 20 HP so it finishes quickly), damaged garrisoned
    // CivilianSmall (missing 25 HP below 2/3 cap = 600), and damaged Tank (< 50% cap = 275).
    let rax = w.spawn_match_building(BuildingKind::Barracks, 0, 0, 114.0, 120.0, 1.0);
    let ri = w.buildings.index_of(rax).unwrap();
    w.buildings.hp[ri] = BuildingKind::Barracks.max_hp() - 20.0;

    let civ = w.spawn_match_building(
        BuildingKind::CivilianSmall,
        NEUTRAL_ID,
        NEUTRAL_ID,
        126.0,
        120.0,
        1.0,
    );
    let ci = w.buildings.index_of(civ).unwrap();
    w.buildings.hp[ci] = 575.0; // cap is 600.0
    let inf = w.spawn_match_unit(UnitKind::Infantry, 0, 0, 126.0, 120.0, 0.0);
    let ii = w.units.index_of(inf).unwrap();
    w.buildings.garrison_units[ci].push(inf);
    w.buildings.garrison_count[ci] = 1;
    w.units.garrison_building_id[ii] = civ;
    w.units.flags[ii] |= UNIT_FLAG_GARRISONED | UNIT_FLAG_STEALTH;

    let tank = w.spawn_match_unit(UnitKind::Tank, 0, 0, 120.0, 127.0, 0.0);
    let ti = w.units.index_of(tank).unwrap();
    w.units.hp[ti] = 240.0; // cap is 275.0

    // Engineer starts closer to Tank & Civilian building than Barracks to prove strict priority!
    let eng = w.spawn_match_unit(UnitKind::Engineer, 0, 0, 121.0, 123.0, 0.0);
    w.apply_player_command(PlayerCommand::EngineerAutoMode {
        player_id: 0,
        engineer_ids: vec![eng],
        auto_repair: true,
        auto_reclaim: false,
        reclaim_center_x: 121.0,
        reclaim_center_z: 123.0,
        reclaim_radius: 16.0,
    });

    // Step 1 tick -> Engineer must pick Priority 1 (Barracks)!
    w.step();
    let ei = w.units.index_of(eng).unwrap();
    assert_eq!(
        w.units.order_queue[ei].front().copied(),
        Some(UnitOrder::RepairOrAssist { building_id: rax }),
        "Auto-Repair (Q) must prioritize damaged friendly production building first"
    );

    // Step until Barracks reaches full HP -> next target must be Priority 2 (garrisoned CivilianSmall)!
    let mut selected_civ = false;
    for _ in 0..160 {
        w.step();
        let ei = w.units.index_of(eng).unwrap();
        if w.units.order_queue[ei].front().copied()
            == Some(UnitOrder::RepairOrAssist { building_id: civ })
        {
            selected_civ = true;
            break;
        }
    }
    assert!(
        selected_civ,
        "Auto-Repair (Q) must select damaged friendly-garrisoned Civilian Building after production buildings"
    );

    // Step until CivilianSmall reaches 600.0 (2/3 cap) -> next target must be Priority 3 (Tank)!
    let mut selected_tank = false;
    for _ in 0..200 {
        w.step();
        let ei = w.units.index_of(eng).unwrap();
        if w.units.order_queue[ei].front().copied() == Some(UnitOrder::RepairUnit { unit_id: tank })
        {
            selected_tank = true;
            break;
        }
    }
    assert!(
        selected_tank,
        "Auto-Repair (Q) must move on to damaged friendly Tank (< 50% HP) after garrisoned Civilian Building reaches 2/3 HP"
    );
    let civ_hp = w.buildings.hp[w.buildings.index_of(civ).unwrap()];
    assert!(
        (civ_hp - 600.0).abs() < 0.2,
        "garrisoned CivilianSmall should stop cleanly at 600.0 (2/3 max_hp), got {civ_hp:.2}"
    );
}

/// The player is told what is wrong with a site.
#[test]
fn placement_problems_are_told_apart() {
    let kind = BuildingKind::Barracks;
    let mut w = new_open_arena();
    let problem = |w: &World, x: f32| w.placement_problem(kind, x, 120.0, 0);
    assert_eq!(problem(&w, 120.0), None);
    assert_eq!(problem(&w, 4.0), Some(PlacementProblem::MapEdge));

    w.terrain.set_cell(121, 121, TerrainCell::Road, 1.0);
    assert_eq!(problem(&w, 120.0), None, "Road should be buildable");
    for (cell, expected) in [
        (TerrainCell::Bridge, PlacementProblem::Bridge),
        (TerrainCell::Forest, PlacementProblem::Forest),
        (TerrainCell::Cliff, PlacementProblem::BlockedTerrain),
    ] {
        w.terrain.set_cell(121, 121, cell, 1.0);
        assert_eq!(problem(&w, 120.0), Some(expected), "{cell:?}");
    }
    w.terrain.set_cell(121, 121, TerrainCell::Open, 1.0);

    let shore = w.terrain.index(121, 121);
    let sdf = std::mem::replace(&mut w.terrain.river_sdf[shore], 0.5);
    assert_eq!(problem(&w, 120.0), Some(PlacementProblem::RiverBank));
    w.terrain.river_sdf[shore] = sdf;

    w.spawn_match_building(kind, 0, 0, 120.0, 120.0, 1.0);
    assert_eq!(problem(&w, 125.0), Some(PlacementProblem::FriendlyBuilding));
    let enemy = |x: f32| w.placement_problem(kind, x, 120.0, 1);
    assert_eq!(enemy(123.0), Some(PlacementProblem::Structure));
    assert_eq!(enemy(124.0), None);
}

/// Placement looks at the buildings and movement at the tiles they occupy, so these must agree.
#[test]
fn occupied_tiles_are_those_of_standing_buildings() {
    let mut w = World::new_match(MatchConfig::on_proving_ground(4));
    w.spawn_match_building(BuildingKind::Factory, 0, 0, 100.0, 100.5, 1.0);
    let doomed = w.spawn_match_building(BuildingKind::Helipad, 1, 1, 120.0, 100.0, 1.0);
    let bi = w.buildings.index_of(doomed).unwrap();
    w.buildings.hp[bi] = 0.0;
    w.step();
    assert_eq!(w.buildings.index_of(doomed), None);

    let mut from_buildings = w.terrain.clone();
    from_buildings.building_occ.fill(0);
    let b = &w.buildings;
    for bi in 0..b.len() {
        let (fx, fz) = BuildingKind::from_u8(b.kind[bi]).unwrap().footprint();
        from_buildings.set_building_footprint(b.ids[bi], b.pos_x[bi], b.pos_z[bi], fx, fz, true);
    }
    assert!(w.terrain.building_occ == from_buildings.building_occ);
}

/// Every tile a building occupies must have been checked, at whole-number and half-tile centers.
#[test]
fn placement_checks_every_tile_the_building_will_occupy() {
    for kind in [
        BuildingKind::Barracks,
        BuildingKind::Factory,
        BuildingKind::Helipad,
    ] {
        for center in [120.0_f32, 120.5] {
            let w = new_open_arena();
            assert!(w.can_place_building_at_for_team(kind, center, center, 0));
            let (fx, fz) = kind.footprint();
            let mut stamped = w.terrain.clone();
            stamped.set_building_footprint(7, center, center, fx, fz, true);
            for z in 110..131_u32 {
                for x in 110..131_u32 {
                    let mut t = w.terrain.clone();
                    t.set_cell(x, z, TerrainCell::Bridge, 1.0);
                    let occupied = stamped.building_occ[stamped.index(x, z)] == 7;
                    assert_eq!(
                        !t.can_place_building(kind, center, center),
                        occupied,
                        "{kind:?} at {center}: bridge tile ({x}, {z}), occupied={occupied}"
                    );
                }
            }
        }
    }
}

/// Covers HP values that land just under full after a repair tick.
#[test]
fn docked_repair_always_finishes_and_uses_rally_point() {
    for (bkind, ukind) in [
        (BuildingKind::Factory, UnitKind::Tank),
        (BuildingKind::Helipad, UnitKind::Helicopter),
    ] {
        for step in 0..20 {
            let mut w = new_open_arena();
            w.players[0].credits = 5000.0;
            let bid = w.spawn_match_building(bkind, 0, 0, 120.0, 120.0, 1.0);
            let bi = w.buildings.index_of(bid).unwrap();
            w.buildings.queue[bi].rally_x = 150.0;
            w.buildings.queue[bi].rally_z = 120.0;
            let uid = w.spawn_match_unit(ukind, 0, 0, 124.5, 120.0, 0.0);
            let ui = w.units.index_of(uid).unwrap();
            w.units.hp[ui] = w.units.max_hp[ui] - 10.0 - step as f32 * 0.25;
            w.order_repair_at_building(0, &[uid], bid, false);
            let mut docked = false;
            for _ in 0..80 {
                w.step();
                let ui = w.units.index_of(uid).unwrap();
                let now = (w.units.flags[ui] & UNIT_FLAG_DOCKED) != 0;
                if docked && !now {
                    break;
                }
                docked = now;
            }
            let ui = w.units.index_of(uid).unwrap();
            assert_eq!(w.units.hp[ui], w.units.max_hp[ui], "{ukind:?} step {step}");
            assert!(
                !w.units.order_queue[ui].is_empty(),
                "{ukind:?} step {step}: no rally order"
            );
        }
    }
}

/// Engineers inside a building count as its garrison, and repair it slowly and for free while
/// nobody shoots at it. They keep other orders for when they are out again.
#[test]
fn engineers_repair_the_building_they_are_in() {
    use crate::types::{UNIT_FLAG_GARRISONED, UNIT_FLAG_WORKING};

    let mut w = new_open_arena();
    w.players[0].passive_income_per_sec = 0.0;
    w.players[0].credits = 500.0;
    let civ = w.spawn_match_building(
        BuildingKind::CivilianSmall,
        NEUTRAL_ID,
        NEUTRAL_ID,
        120.0,
        120.0,
        1.0,
    );
    let hp = |w: &World| w.buildings.hp[w.buildings.index_of(civ).unwrap()];
    let bi = w.buildings.index_of(civ).unwrap();
    w.buildings.hp[bi] = 300.0;
    let engineers: Vec<u32> = [118.0, 120.0, 122.0]
        .map(|z| w.spawn_match_unit(UnitKind::Engineer, 0, 0, 124.0, z, 0.0))
        .to_vec();
    let tank = w.spawn_match_unit(UnitKind::Tank, 0, 0, 124.0, 124.0, 0.0);
    let garrison = |w: &mut World, unit_ids: Vec<u32>| {
        w.apply_player_command(PlayerCommand::Garrison {
            player_id: 0,
            unit_ids,
            building_id: civ,
            shift_queue: false,
        });
        for _ in 0..20 {
            w.step();
        }
    };

    garrison(&mut w, vec![engineers[0], tank]);
    let bi = w.buildings.index_of(civ).unwrap();
    assert_eq!(
        w.buildings.garrison_units[bi],
        [engineers[0]],
        "tanks don't fit"
    );
    assert_eq!(w.building_garrison_occupant(bi), Some((0, 0)));
    let ui = w.units.index_of(engineers[0]).unwrap();
    assert!(!w.is_unit_visible_to_team(ui, 1));

    let gain_per_sec = |w: &mut World| {
        let before = hp(w);
        for _ in 0..20 {
            w.step();
        }
        hp(w) - before
    };
    let one = gain_per_sec(&mut w);
    assert!((one - 8.0).abs() < 0.1, "one engineer: {one}");
    garrison(&mut w, engineers.clone());
    let three = gain_per_sec(&mut w);
    assert!((three - 14.0).abs() < 0.1, "three engineers: {three}");
    assert_eq!(w.players[0].credits, 500.0, "it is free");

    // A hit stops the work for a while.
    let bi = w.buildings.index_of(civ).unwrap();
    w.buildings.time_since_damaged[bi] = 0.0;
    assert_eq!(gain_per_sec(&mut w), 0.0);
    let ui = w.units.index_of(engineers[0]).unwrap();
    assert_eq!(w.units.flags[ui] & UNIT_FLAG_WORKING, 0);
    for _ in 0..80 {
        w.step();
    }
    assert!(gain_per_sec(&mut w) > 13.0);

    // Orders to repair from outside, or to go elsewhere, wait until the engineers leave.
    w.apply_player_command(PlayerCommand::RepairOrAssist {
        player_id: 0,
        engineer_ids: vec![engineers[0]],
        building_id: civ,
        shift_queue: false,
    });
    assert!((gain_per_sec(&mut w) - 14.0).abs() < 0.1);
    assert_eq!(w.players[0].credits, 500.0);

    // Two thirds of full health is all that anyone can restore.
    let bi = w.buildings.index_of(civ).unwrap();
    let cap = w.buildings.max_hp[bi] * w.vars.repair.garrison_max;
    w.buildings.hp[bi] = cap - 5.0;
    gain_per_sec(&mut w);
    assert_eq!(hp(&w), cap);
    let bi = w.buildings.index_of(civ).unwrap();
    w.buildings.hp[bi] = cap + 50.0;
    gain_per_sec(&mut w);
    assert_eq!(hp(&w), cap + 50.0);

    w.apply_player_command(PlayerCommand::Ungarrison {
        player_id: 0,
        building_id: civ,
    });
    w.step();
    for id in engineers {
        let ui = w.units.index_of(id).unwrap();
        assert_eq!(w.units.flags[ui] & UNIT_FLAG_GARRISONED, 0);
    }
}

#[test]
fn shots_at_a_building_interrupt_the_engineers_inside() {
    let mut w = new_open_arena();
    let civ = w.spawn_match_building(
        BuildingKind::CivilianLarge,
        NEUTRAL_ID,
        NEUTRAL_ID,
        120.0,
        120.0,
        1.0,
    );
    let engineer = w.spawn_match_unit(UnitKind::Engineer, 0, 0, 124.5, 120.0, 0.0);
    w.apply_player_command(PlayerCommand::Garrison {
        player_id: 0,
        unit_ids: vec![engineer],
        building_id: civ,
        shift_queue: false,
    });
    let tank = w.spawn_match_unit(UnitKind::Tank, 1, 1, 145.0, 120.0, std::f32::consts::PI);
    w.apply_player_command(PlayerCommand::AttackEntity {
        player_id: 1,
        unit_ids: vec![tank],
        target_id: civ,
        shift_queue: false,
    });
    let bi = w.buildings.index_of(civ).unwrap();
    w.buildings.hp[bi] = 1100.0;
    w.buildings.time_since_damaged[bi] = 0.0;
    let mut last = 1100.0;
    for _ in 0..200 {
        w.step();
        let hp = w.buildings.hp[w.buildings.index_of(civ).unwrap()];
        assert!(hp <= last, "no repair between shots");
        last = hp;
    }
    assert!(last < 600.0, "the tank hit it: {last}");
}
