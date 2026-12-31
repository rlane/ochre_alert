//! Selection and player commands.

use super::support::*;
use crate::types::UNIT_FLAG_GARRISONED;
use crate::*;

#[test]
fn entity_id_selection_survives_swap_remove_compaction_cleanly() {
    use crate::types::UNIT_FLAG_SELECTED;

    let mut w = World::new_match(MatchConfig::on_proving_ground(2));
    let u1 = w.spawn_match_unit(UnitKind::Infantry, 0, 0, 48.0, 206.0, 0.0);
    let u2 = w.spawn_match_unit(UnitKind::Infantry, 0, 0, 50.0, 206.0, 0.0);
    let u3 = w.spawn_match_unit(UnitKind::Tank, 0, 0, 53.0, 206.0, 0.0);
    let u4 = w.spawn_match_unit(UnitKind::Tank, 0, 0, 56.0, 206.0, 0.0);

    // Kill u1 & u2 so swap_remove shuffles u3 & u4 into lower SoA array slots!
    for dead_id in [u1, u2] {
        if let Some(idx) = w.units.index_of(dead_id) {
            w.units.hp[idx] = 0.0;
        }
    }
    w.step();

    // Recall control group [u2 (dead), u3 (alive), u4 (alive)] -> selects EXACTLY u3 & u4
    let count = w.select_entity_ids(0, &[u2, u3, u4]);
    assert_eq!(count, 2);
    let mut selected: Vec<u32> = (0..w.units.len())
        .filter(|&i| (w.units.flags[i] & UNIT_FLAG_SELECTED) != 0)
        .map(|i| w.units.ids[i])
        .collect();
    selected.sort_unstable();
    assert_eq!(selected, vec![u3, u4]);
}

#[test]
fn multi_building_selection_and_shift_toggle() {
    use crate::abi::CMD_FLAG_SHIFT_QUEUE;
    use crate::types::BLDG_FLAG_SELECTED;

    let mut w = World::new_match(MatchConfig::on_proving_ground(2));
    let b1 = w.spawn_match_building(BuildingKind::Barracks, 0, 0, 44.5, 212.5, 1.0);
    let b2 = w.spawn_match_building(BuildingKind::Barracks, 0, 0, 52.5, 212.5, 1.0);
    let b3 = w.spawn_match_building(BuildingKind::Factory, 0, 0, 60.5, 212.5, 1.0);

    // 1. Atomic multi-building selection (control group / double-click same type)
    let n = w.select_building_ids(0, &[b1, b2]);
    assert_eq!(n, 2);
    assert_ne!(
        w.buildings.flags[w.buildings.index_of(b1).unwrap()] & BLDG_FLAG_SELECTED,
        0
    );
    assert_ne!(
        w.buildings.flags[w.buildings.index_of(b2).unwrap()] & BLDG_FLAG_SELECTED,
        0
    );
    assert_eq!(
        w.buildings.flags[w.buildings.index_of(b3).unwrap()] & BLDG_FLAG_SELECTED,
        0
    );

    // 2. Shift+SelectBuilding adds b3 and toggles b1 off
    w.apply_command(SimCommand {
        cmd_type: CommandType::SelectBuilding,
        player_id: 0,
        team_id: 0,
        flags: CMD_FLAG_SHIFT_QUEUE,
        target_entity_id: b3,
        param0: 0,
        arg0: 0.0,
        arg1: 0.0,
        arg2: 0.0,
        arg3: 0.0,
    });
    assert_ne!(
        w.buildings.flags[w.buildings.index_of(b3).unwrap()] & BLDG_FLAG_SELECTED,
        0
    );
    w.apply_command(SimCommand {
        cmd_type: CommandType::SelectBuilding,
        player_id: 0,
        team_id: 0,
        flags: CMD_FLAG_SHIFT_QUEUE,
        target_entity_id: b1,
        param0: 0,
        arg0: 0.0,
        arg1: 0.0,
        arg2: 0.0,
        arg3: 0.0,
    });
    assert_eq!(
        w.buildings.flags[w.buildings.index_of(b1).unwrap()] & BLDG_FLAG_SELECTED,
        0
    );
    assert_ne!(
        w.buildings.flags[w.buildings.index_of(b2).unwrap()] & BLDG_FLAG_SELECTED,
        0
    );
    assert_ne!(
        w.buildings.flags[w.buildings.index_of(b3).unwrap()] & BLDG_FLAG_SELECTED,
        0
    );
}

#[test]
fn all_seven_new_player_commands_apply_cleanly_with_full_parity() {
    use crate::abi::{
        CommandType, FX_EVENT_STRIDE_WORDS, FX_KIND_MAP_PING, FX_META_PACKED, FX_POS_X, FX_POS_Z,
        HUD_FX_EVENT_COUNT,
    };

    // 1. HoldFire (direct Infantry, garrisoned Infantry, and Civilian Building ID)
    let mut w = new_open_arena();
    let inf1 = w.spawn_match_unit(UnitKind::Infantry, 0, 0, 100.0, 100.0, 0.0);
    let civ_id = w.spawn_match_building(
        BuildingKind::CivilianSmall,
        NEUTRAL_ID,
        NEUTRAL_ID,
        115.0,
        100.0,
        1.0,
    );
    let inf_g = w.spawn_match_unit(UnitKind::Infantry, 0, 0, 117.0, 100.0, 0.0);
    w.apply_player_command(PlayerCommand::Garrison {
        player_id: 0,
        unit_ids: vec![inf_g],
        building_id: civ_id,
        shift_queue: false,
    });
    for _ in 0..30 {
        w.step();
    }
    assert_ne!(
        w.units.flags[w.units.index_of(inf_g).unwrap()] & UNIT_FLAG_GARRISONED,
        0
    );
    // Enable HoldFire via direct ID + Civilian Building ID
    w.apply_player_command(PlayerCommand::HoldFire {
        player_id: 0,
        unit_ids: vec![inf1, civ_id],
        enable: Some(true),
    });
    assert_ne!(
        w.units.flags[w.units.index_of(inf1).unwrap()] & UNIT_FLAG_HOLD_FIRE,
        0
    );
    assert_ne!(
        w.units.flags[w.units.index_of(inf_g).unwrap()] & UNIT_FLAG_HOLD_FIRE,
        0
    );
    // Toggle OFF via direct garrisoned Infantry ID
    w.apply_player_command(PlayerCommand::HoldFire {
        player_id: 0,
        unit_ids: vec![inf1, inf_g],
        enable: None,
    });
    assert_eq!(
        w.units.flags[w.units.index_of(inf1).unwrap()] & UNIT_FLAG_HOLD_FIRE,
        0
    );
    assert_eq!(
        w.units.flags[w.units.index_of(inf_g).unwrap()] & UNIT_FLAG_HOLD_FIRE,
        0
    );

    // 2. RepairUnit (Engineer field-repairs damaged Tank up to 50% HP)
    let tank = w.spawn_match_unit(UnitKind::Tank, 0, 0, 130.0, 130.0, 0.0);
    let ti = w.units.index_of(tank).unwrap();
    w.units.hp[ti] = 120.0;
    let eng = w.spawn_match_unit(UnitKind::Engineer, 0, 0, 127.0, 130.0, 0.0);
    w.apply_player_command(PlayerCommand::RepairUnit {
        player_id: 0,
        engineer_ids: vec![eng],
        unit_id: tank,
        shift_queue: false,
    });
    for _ in 0..140 {
        w.step();
    }
    let hp_after_field = w.units.hp[w.units.index_of(tank).unwrap()];
    assert!(
        hp_after_field >= UnitKind::Tank.max_hp() * 0.49
            && hp_after_field <= UnitKind::Tank.max_hp() * 0.50 + 0.5,
        "RepairUnit must field-repair Tank up to 50% cap, got {hp_after_field}"
    );

    // 3. RepairAtBuilding (building_id = 0 auto-picks nearest Factory) + EjectDocked
    let fac_id = w.spawn_match_building(BuildingKind::Factory, 0, 0, 142.0, 130.0, 1.0);
    w.apply_player_command(PlayerCommand::RepairAtBuilding {
        player_id: 0,
        unit_ids: vec![tank],
        building_id: 0,
        shift_queue: false,
    });
    let mut docked = false;
    for _ in 0..100 {
        w.step();
        if let Some(idx) = w.units.index_of(tank) {
            if (w.units.flags[idx] & UNIT_FLAG_DOCKED) != 0 {
                docked = true;
                break;
            }
        }
    }
    assert!(
        docked,
        "RepairAtBuilding must dock Tank inside nearest free Factory"
    );
    let hp_before_eject = w.units.hp[w.units.index_of(tank).unwrap()];
    w.apply_player_command(PlayerCommand::EjectDocked {
        player_id: 0,
        building_id: fac_id,
    });
    let idx_after_eject = w.units.index_of(tank).unwrap();
    assert_eq!(
        w.units.flags[idx_after_eject] & UNIT_FLAG_DOCKED,
        0,
        "EjectDocked must immediately eject docked vehicle"
    );
    assert!(w.units.hp[idx_after_eject] >= hp_before_eject);

    // 4. ArtilleryCall & SmokeCall via PlayerCommand
    w.players[0].credits = 3000.0;
    w.refresh_spatial_and_fow();
    w.apply_player_command(PlayerCommand::ArtilleryCall {
        player_id: 0,
        x: 130.0,
        z: 130.0,
    });
    assert!(w.players[0].artillery_cooldown_sec > defaults().artillery.cooldown - 1.0);
    assert_eq!(w.pending_artillery.len(), 1);
    assert!(!w.pending_artillery[0].is_smoke);

    w.apply_player_command(PlayerCommand::SmokeCall {
        player_id: 0,
        x: 135.0,
        z: 130.0,
    });
    assert!(w.players[0].smoke_cooldown_sec > defaults().smoke.cooldown - 1.0);
    assert_eq!(w.pending_artillery.len(), 2);
    assert!(w.pending_artillery[1].is_smoke);

    // 5. MapPing: rate limit, clamping, cross-team FX isolation, 32/team cap, 300-tick expiry, checkpoint roundtrip
    let mut wp = World::new_match(MatchConfig::on_proving_ground(4));
    // Player 0 (Team 0) pings out-of-bounds -> clamped cleanly
    wp.apply_player_command(PlayerCommand::MapPing {
        player_id: 0,
        kind: MapPingKind::Attack,
        x: -50.0,
        z: 999.0,
    });
    assert_eq!(wp.map_pings.len(), 1);
    assert!((wp.map_pings[0].x - 1.0).abs() < 1e-3);
    assert!((wp.map_pings[0].z - (wp.terrain.height as f32 - 1.0)).abs() < 1e-3);

    // Rate-limited within 40 ticks for same player
    assert!(!wp.push_map_ping(0, MapPingKind::Defend, 50.0, 50.0));
    // Enemy player 1 (Team 1) can ping independently on the same tick
    assert!(wp.push_map_ping(1, MapPingKind::Scrap, 120.0, 120.0));
    assert_eq!(wp.map_pings.len(), 2);

    // CommandType::MapPing = 30 via SimCommand ring path (player 2 on Team 0)
    wp.apply_command(SimCommand {
        cmd_type: CommandType::MapPing,
        player_id: 2,
        team_id: 0,
        flags: 0,
        target_entity_id: 0,
        param0: MapPingKind::Repair as u32,
        arg0: 88.0,
        arg1: 99.0,
        arg2: 0.0,
        arg3: 0.0,
    });
    assert_eq!(wp.map_pings.len(), 3);

    // Step once and serialize RenderSnapshotBuffer for Team 0 (local_team_id = 0):
    // MUST include Team 0 pings (p0 Attack + p2 Repair) and NEVER leak Team 1's ping!
    wp.step();
    let mut snap = RenderSnapshotBuffer::new(256, 128, 128, 128);
    snap.write_from_world(&wp, 0.0);
    let fx_cnt = snap.hud[HUD_FX_EVENT_COUNT] as usize;
    let mut team0_pings_seen = Vec::new();
    for k in 0..fx_cnt {
        let base = k * FX_EVENT_STRIDE_WORDS;
        let meta = snap.fx_events[base + FX_META_PACKED];
        if (meta & 0xFF) as u8 == FX_KIND_MAP_PING {
            let kind = ((meta >> 8) & 0xFF) as u8;
            let team = ((meta >> 16) & 0xFF) as u8;
            let pid = ((meta >> 24) & 0xFF) as u8;
            assert_eq!(
                team, 0,
                "Enemy Team 1 map ping MUST NEVER leak into Team 0 FX buffer"
            );
            team0_pings_seen.push((
                pid,
                kind,
                f32::from_bits(snap.fx_events[base + FX_POS_X]),
                f32::from_bits(snap.fx_events[base + FX_POS_Z]),
            ));
        }
    }
    assert_eq!(team0_pings_seen.len(), 2);
    assert!(team0_pings_seen
        .iter()
        .any(|&(pid, k, _, _)| pid == 0 && k == MapPingKind::Attack as u8));
    assert!(team0_pings_seen.iter().any(|&(pid, k, x, z)| {
        pid == 2
            && k == MapPingKind::Repair as u8
            && (x - 88.0).abs() < 0.1
            && (z - 99.0).abs() < 0.1
    }));

    // Checkpoint roundtrip preserves map_pings
    let cp = wp.to_checkpoint_bytes().unwrap();
    let mut restored = World::from_checkpoint_bytes(&cp).unwrap();
    assert_eq!(restored.map_pings, wp.map_pings);
    // Rate limit persists across checkpoint restore
    assert!(!restored.push_map_ping(0, MapPingKind::Defend, 40.0, 40.0));

    // After 40 ticks, player 0 can ping again; after 301 ticks, tick-0 pings expire automatically
    for _ in 0..40 {
        restored.step();
    }
    assert!(restored.push_map_ping(0, MapPingKind::Defend, 60.0, 70.0));
    for _ in 0..265 {
        restored.step();
    }
    // Only the tick-41 ping (age 265 <= 300) remains; all tick-0 pings (age 306 > 300) expired!
    assert_eq!(restored.map_pings.len(), 1);
    assert_eq!(restored.map_pings[0].kind, MapPingKind::Defend);

    // Max 32 pings per team cap check
    let mut wcap = World::new_match(MatchConfig::on_proving_ground(32));
    for round in 0..4 {
        for p in (0..32u8).step_by(2) {
            wcap.push_map_ping(p, MapPingKind::Attack, 20.0 + p as f32, 20.0 + round as f32);
        }
        for _ in 0..MAP_PING_RATE_LIMIT_TICKS {
            wcap.step();
        }
    }
    let team0_count = wcap.map_pings.iter().filter(|p| p.team_id == 0).count();
    assert_eq!(
        team0_count, MAP_PING_MAX_PER_TEAM,
        "Active pings per team must be capped at {MAP_PING_MAX_PER_TEAM}"
    );
}

#[test]
fn repair_at_building_auto_picks_only_tank_reachable_factory() {
    use crate::map_features::BridgeSpan;
    use crate::types::{TerrainCell, BLDG_FLAG_ALIVE};

    let mut w = World::new_match(MatchConfig::symmetric(11, 2, 2));
    // Carve an impassable river splitting the map vertically around x=120..136
    let (w_len, h_len) = (w.terrain.width, w.terrain.height);
    for z in 0..h_len {
        for x in 120..=136 {
            w.terrain.set_cell(x, z, TerrainCell::Water, -1.0);
        }
    }
    // Clear existing buildings so only our test factories exist
    for bi in 0..w.buildings.len() {
        w.buildings.flags[bi] &= !BLDG_FLAG_ALIVE;
    }
    w.terrain.building_occ.fill(0);
    w.terrain.terrain_version = w.terrain.terrain_version.wrapping_add(1);
    w.terrain.obstacle_version = w.terrain.obstacle_version.wrapping_add(1);

    // Add a broken destructible bridge across the river at z = 128
    w.terrain.bridges = vec![BridgeSpan {
        x0: 116.0,
        z0: 128.0,
        x1: 140.0,
        z1: 128.0,
        width: 8.0,
        deck_height: 1.5,
        ramp_len: 3.0,
        screen_angle_deg: 0,
        infantry_only: false,
        destructible: true,
        destroyed: true,
    }];
    w.terrain.river_sdf.fill(10.0);
    for z in 0..h_len {
        for x in 120..=136 {
            let idx = w.terrain.index(x, z);
            w.terrain.river_sdf[idx] = -2.0;
        }
    }

    // Spawn damaged tank on west bank at (110, 128)
    let tank = w.spawn_match_unit(UnitKind::Tank, 0, 0, 110.0, 128.0, 0.0);
    let ti = w.units.index_of(tank).unwrap();
    w.units.hp[ti] = w.units.max_hp[ti] * 0.4;

    // 1. Closer factory on east bank (146, 128) is unreachable across water/broken bridge -> no order
    let close_east = w.spawn_match_building(BuildingKind::Factory, 0, 0, 146.0, 128.0, 1.0);
    w.apply_player_command(PlayerCommand::RepairAtBuilding {
        player_id: 0,
        unit_ids: vec![tank],
        building_id: 0,
        shift_queue: false,
    });
    assert_eq!(
        w.units.order_queue[w.units.index_of(tank).unwrap()].front(),
        None,
        "unreachable factory must not be auto-selected for repair"
    );

    // 2. Farther factory on west bank (60, 128) is reachable -> chosen over closer east factory
    let far_west = w.spawn_match_building(BuildingKind::Factory, 0, 0, 60.0, 128.0, 1.0);
    w.apply_player_command(PlayerCommand::RepairAtBuilding {
        player_id: 0,
        unit_ids: vec![tank],
        building_id: 0,
        shift_queue: false,
    });
    assert_eq!(
        w.units.order_queue[w.units.index_of(tank).unwrap()].front(),
        Some(&UnitOrder::RepairAtBuilding {
            building_id: far_west
        }),
        "must pick farther tank-reachable factory over closer unreachable factory"
    );

    // 3. Repair the bridge -> closer east factory is now reachable and wins!
    w.terrain.set_bridge_destroyed(0, false);
    w.apply_player_command(PlayerCommand::RepairAtBuilding {
        player_id: 0,
        unit_ids: vec![tank],
        building_id: 0,
        shift_queue: false,
    });
    assert_eq!(
        w.units.order_queue[w.units.index_of(tank).unwrap()].front(),
        Some(&UnitOrder::RepairAtBuilding {
            building_id: close_east
        }),
        "after bridge repair, closer east factory must be auto-selected"
    );

    // 4. Factory with a blocked door side but open opposite perimeter remains reachable
    let door_blocker = w.spawn_match_building(BuildingKind::Barracks, 0, 0, 64.5, 128.0, 1.0);
    w.terrain.set_bridge_destroyed(0, true);
    w.apply_player_command(PlayerCommand::RepairAtBuilding {
        player_id: 0,
        unit_ids: vec![tank],
        building_id: 0,
        shift_queue: false,
    });
    assert_eq!(
        w.units.order_queue[w.units.index_of(tank).unwrap()].front(),
        Some(&UnitOrder::RepairAtBuilding {
            building_id: far_west
        }),
        "factory with blocked front door but open rear/side perimeter must stay reachable"
    );
    let _ = door_blocker;

    // 5. A tank already docked in a factory re-receiving RepairAtBuilding(0) keeps its factory
    let ti = w.units.index_of(tank).unwrap();
    let fwi = w.buildings.index_of(far_west).unwrap();
    w.units.pos_x[ti] = w.buildings.pos_x[fwi];
    w.units.pos_z[ti] = w.buildings.pos_z[fwi];
    w.units.flags[ti] |= UNIT_FLAG_DOCKED;
    w.units.docked_building_id[ti] = far_west;
    w.buildings.reloading_heli_id[fwi] = tank;
    w.units.order_queue[ti].clear();
    w.apply_player_command(PlayerCommand::RepairAtBuilding {
        player_id: 0,
        unit_ids: vec![tank],
        building_id: 0,
        shift_queue: false,
    });
    assert_eq!(
        w.units.order_queue[w.units.index_of(tank).unwrap()].front(),
        Some(&UnitOrder::RepairAtBuilding {
            building_id: far_west
        }),
        "tank already docked in a factory must keep selecting its own factory"
    );
    let _ = w_len;
}
