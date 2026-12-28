//! What the render snapshot and the command ring carry.

use super::support::*;
use crate::abi::{
    BLDG_FLAGS_SIZE, BLDG_META_PACKED, BUILDING_STRIDE_WORDS, FX_END_X, FX_END_Y, FX_END_Z,
    FX_EVENT_STRIDE_WORDS, FX_KIND_BUILDING_COLLAPSE, FX_KIND_IMPACT_EXPLOSION,
    FX_KIND_ORDNANCE_LAUNCH, FX_KIND_SHOT_TRACER, FX_KIND_UNIT_DEATH, FX_META_PACKED, FX_POS_Y,
    FX_SCALE_OR_AGE, HDR_ABI_VERSION, HDR_BUILDING_COUNT, HDR_MAP_HEIGHT, HDR_MAP_WIDTH,
    HDR_SCRAP_COUNT, HDR_TICK, HDR_UNIT_COUNT, HUD_FX_EVENT_COUNT, SCRAP_STRIDE_WORDS,
    SCRAP_VALUE_PACKED, UNIT_ENTITY_ID, UNIT_FLAGS, UNIT_HP_PACKED, UNIT_HULL_HEADING,
    UNIT_META_PACKED, UNIT_POS_X, UNIT_POS_Y, UNIT_POS_Z, UNIT_STRIDE_WORDS, UNIT_TURRET_HEADING,
};
use crate::types::{UNIT_FLAG_FORTIFIED, UNIT_FLAG_SELECTED};
use crate::*;

#[test]
fn snapshot_abi_packing_and_double_buffer_swap() {
    let mut world = World::new_battle(42, 200);
    world.local_team_id = NEUTRAL_ID; // Sees everything.
    world
        .scrap
        .spawn(9_999, 128.0, 1.0, 128.0, 0.5, UnitKind::Tank, 200);
    world.step();

    let mut snaps = DoubleBufferedSnapshots::with_default_capacities(200);
    assert_eq!(snaps.front_index(), 0);
    snaps.publish(&world, 1.25);
    assert_eq!(snaps.front_index(), 1);

    let front = snaps.front();
    assert_eq!(front.header[HDR_ABI_VERSION], ABI_VERSION);
    assert_eq!(front.header[HDR_TICK], 1);
    assert_eq!(front.header[HDR_MAP_WIDTH], 256);
    assert_eq!(front.header[HDR_MAP_HEIGHT], 256);
    assert_eq!(front.header[HDR_UNIT_COUNT], 200);
    assert_eq!(
        front.header[HDR_BUILDING_COUNT],
        world.buildings.len() as u32
    );
    assert_eq!(front.header[HDR_SCRAP_COUNT], world.scrap.len() as u32);

    let u0 = &front.units[0..UNIT_STRIDE_WORDS];
    assert_eq!(f32::from_bits(u0[UNIT_POS_X]), world.units.pos_x[0]);
    assert_eq!(f32::from_bits(u0[UNIT_POS_Y]), world.units.pos_y[0]);
    assert_eq!(f32::from_bits(u0[UNIT_POS_Z]), world.units.pos_z[0]);
    assert_eq!(
        f32::from_bits(u0[UNIT_HULL_HEADING]),
        world.units.hull_heading[0]
    );
    assert_eq!(
        f32::from_bits(u0[UNIT_TURRET_HEADING]),
        world.units.turret_heading[0]
    );
    assert_eq!(u0[UNIT_ENTITY_ID], world.units.ids[0]);
    assert_eq!(u0[UNIT_FLAGS], world.units.flags[0]);

    let meta = u0[UNIT_META_PACKED];
    assert_eq!((meta & 0xFF) as u8, world.units.kind[0]);
    assert_eq!(((meta >> 8) & 0xFF) as u8, world.units.team[0]);
    assert_eq!(((meta >> 16) & 0xFF) as u8, world.units.owner[0]);
    assert_eq!(((meta >> 24) & 0xFF) as u8, world.units.rocket_count[0]);

    let hp_packed = u0[UNIT_HP_PACKED];
    assert_eq!(hp_packed & 0xFFFF, world.units.hp[0].round() as u32);
    assert_eq!(
        (hp_packed >> 16) & 0xFFFF,
        world.units.max_hp[0].round() as u32
    );

    let b0 = &front.buildings[0..BUILDING_STRIDE_WORDS];
    assert_eq!((b0[BLDG_META_PACKED] & 0xFF) as u8, world.buildings.kind[0]);
    assert_eq!(
        ((b0[BLDG_FLAGS_SIZE] >> 16) & 0xF) as u8,
        world.buildings.footprint_x[0]
    );
    assert_eq!(
        ((b0[BLDG_FLAGS_SIZE] >> 20) & 0xF) as u8,
        world.buildings.footprint_z[0]
    );

    let s0 = &front.scrap[0..SCRAP_STRIDE_WORDS];
    assert_eq!(
        (s0[SCRAP_VALUE_PACKED] & 0xFFFF) as u16,
        world.scrap.credit_value[0]
    );
    assert_eq!(
        ((s0[SCRAP_VALUE_PACKED] >> 16) & 0xFF) as u8,
        world.scrap.source_kind[0]
    );
}

#[test]
fn command_ring_spsc_roundtrip_and_selection_move() {
    let ring = CommandRingBuffer::new(16);
    let cmd = SimCommand {
        cmd_type: CommandType::SelectBox,
        player_id: 0,
        team_id: 0,
        flags: 0,
        target_entity_id: 0,
        param0: 0,
        arg0: 0.0,
        arg1: 0.0,
        arg2: 256.0,
        arg3: 256.0,
    };
    assert!(ring.push(&cmd));
    let popped = ring.pop().expect("command should pop");
    assert_eq!(popped, cmd);
    assert!(ring.pop().is_none());

    let mut world = World::new_battle(42, 64);
    world.apply_command(popped);
    for (flags, owner) in world.units.flags.iter().zip(&world.units.owner) {
        assert_eq!((flags & UNIT_FLAG_SELECTED) != 0, *owner == 0);
    }

    world.apply_command(SimCommand {
        cmd_type: CommandType::SetSimPaused,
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
    world.step();
    assert_eq!(world.tick, 0);
}

#[test]
fn garrisoned_civilian_building_publishes_occupant_team_without_fow_leak() {
    use crate::abi::{BLDG_ENTITY_ID, BLDG_META_PACKED, BUILDING_STRIDE_WORDS, HDR_BUILDING_COUNT};
    use crate::types::NEUTRAL_ID;

    let mut w = World::new_scenario("forest_garrison_ambush").unwrap();
    // Step enough ticks for Team 0's 4 Infantry to garrison the civilian building
    for _ in 0..45 {
        w.step();
    }
    let civ_bi = (0..w.buildings.len())
        .find(|&bi| w.buildings.garrison_count[bi] > 0)
        .expect("forest_garrison_ambush should have a garrisoned civilian building");
    let civ_id = w.buildings.ids[civ_bi];
    assert_eq!(w.building_garrison_occupant(civ_bi), Some((0, 0)));

    let mut snap = RenderSnapshotBuffer::new(256, 128, 128, 256);
    let find_bldg_meta = |s: &RenderSnapshotBuffer| -> (u8, u8, u8) {
        let count = s.header[HDR_BUILDING_COUNT] as usize;
        for idx in 0..count {
            let base = idx * BUILDING_STRIDE_WORDS;
            if s.buildings[base + BLDG_ENTITY_ID] == civ_id {
                let meta = s.buildings[base + BLDG_META_PACKED];
                let team = ((meta >> 8) & 0xFF) as u8;
                let owner = ((meta >> 16) & 0xFF) as u8;
                let garr = ((meta >> 24) & 0xFF) as u8;
                return (team, owner, garr);
            }
        }
        panic!("civilian building {civ_id} missing from snapshot");
    };

    // 1. Friendly viewer (Team 0) sees Team 0 ownership & exact garrison count
    w.local_team_id = 0;
    snap.write_from_world(&w, 0.0);
    let (t0, o0, g0) = find_bldg_meta(&snap);
    assert_eq!(
        t0, 0,
        "friendly viewer must see occupant team 0 on garrisoned civilian building"
    );
    assert_eq!(o0, 0);
    assert!(g0 > 0);

    // 2. #27: Opposing viewer (Team 1) sees live occupant team & count whenever the
    //    civilian building is inside Team 1's live Visible (non-FoW) vision, and retains
    //    sticky last-seen state once it drops into Explored Shroud (zero live leaks!).
    w.local_team_id = 1;
    let cx = w.buildings.pos_x[civ_bi];
    let cz = w.buildings.pos_z[civ_bi];
    // Clear any pre-existing Team 1 units near the building so we control visibility cleanly
    for ui in 0..w.units.len() {
        if w.units.team[ui] == 1 {
            w.units.pos_x[ui] = 240.0;
            w.units.pos_z[ui] = 16.0;
        }
    }
    let scout = w.spawn_match_unit(UnitKind::Helicopter, 1, 1, cx + 6.0, cz, 0.0);
    w.refresh_spatial_and_fow();
    assert!(w.fow.is_live_visible(1, cx, cz));
    snap.write_from_world(&w, 0.0);
    let (t1_vis, _o1_vis, g1_vis) = find_bldg_meta(&snap);
    assert_eq!(
        t1_vis, 0,
        "Visible civilian building must expose live occupant team 0"
    );
    assert_eq!(
        g1_vis, g0,
        "Visible civilian building must expose live garrison count"
    );

    // 3. Move scout away so building enters Explored (Shroud) FoW, then ungarrison Team 0 ->
    //    Team 1 MUST still see the sticky last-seen (team=0, count=g0) with zero live leak!
    let si = w.units.index_of(scout).unwrap();
    w.units.pos_x[si] = 240.0;
    w.units.pos_z[si] = 16.0;
    w.refresh_spatial_and_fow();
    assert_eq!(w.fow.state_at(1, cx, cz), crate::types::FowState::Shroud);
    w.apply_player_command(PlayerCommand::Ungarrison {
        player_id: 0,
        building_id: civ_id,
    });
    w.refresh_spatial_and_fow();
    snap.write_from_world(&w, 0.0);
    let (t1_fow, _o1_fow, g1_fow) = find_bldg_meta(&snap);
    assert_eq!(
        t1_fow, 0,
        "Shroud civilian building must retain sticky last-seen team"
    );
    assert_eq!(
        g1_fow, g0,
        "Shroud civilian building must retain sticky last-seen garrison count"
    );

    // 4. Re-scout -> snapshot updates immediately to neutral / 0!
    let si = w.units.index_of(scout).unwrap();
    w.units.pos_x[si] = cx + 6.0;
    w.units.pos_z[si] = cz;
    w.refresh_spatial_and_fow();
    snap.write_from_world(&w, 0.0);
    let (t1_rescout, o1_rescout, g1_rescout) = find_bldg_meta(&snap);
    assert_eq!(
        t1_rescout, NEUTRAL_ID,
        "Re-scouted empty building must update to NEUTRAL"
    );
    assert_eq!(o1_rescout, NEUTRAL_ID);
    assert_eq!(g1_rescout, 0);

    // 5. Friendly viewer also sees NEUTRAL (255) & count 0 after ungarrison
    w.local_team_id = 0;
    snap.write_from_world(&w, 0.0);
    let (t_empty, o_empty, g_empty) = find_bldg_meta(&snap);
    assert_eq!(t_empty, NEUTRAL_ID);
    assert_eq!(o_empty, NEUTRAL_ID);
    assert_eq!(g_empty, 0);
}

#[test]
fn phase4_fx_events_complete_and_fow_culled() {
    let mut w = new_open_arena();
    // Team 0 observer + Tank + fortified Infantry at center; Team 1 Helicopter + Civilian building nearby
    let inf0 = w.spawn_match_unit(UnitKind::Infantry, 0, 0, 120.0, 128.0, 0.0);
    let inf0_i = w.units.index_of(inf0).unwrap();
    w.units.flags[inf0_i] |= UNIT_FLAG_FORTIFIED;
    let _tank0 = w.spawn_match_unit(UnitKind::Tank, 0, 0, 118.0, 124.0, 0.0);
    // Aim Helicopter nose directly at _tank0 (118, 124) so it is within the ±9° rocket cone on tick 1
    let heli_to_tank_heading = (124.0_f32 - 128.0).atan2(118.0 - 128.0);
    let heli1 = w.spawn_match_unit(
        UnitKind::Helicopter,
        1,
        1,
        128.0,
        128.0,
        heli_to_tank_heading,
    );
    let civ = w.spawn_match_building(
        BuildingKind::CivilianLarge,
        NEUTRAL_ID,
        NEUTRAL_ID,
        128.0,
        122.0,
        1.0,
    );
    // Also place a far-away enemy unit outside Team 0's live FoW
    let hidden_inf = w.spawn_match_unit(UnitKind::Infantry, 1, 1, 190.0, 190.0, 0.0);
    w.refresh_spatial_and_fow();

    // Trigger all 5 FX event kinds in visible area + 1 hidden death outside FoW
    let hi = w.units.index_of(heli1).unwrap();
    w.units.hp[hi] = 1.0; // dies on first rifle hit
    let ci = w.buildings.index_of(civ).unwrap();
    w.buildings.hp[ci] = 0.0; // collapses on next cleanup
    let hidden_i = w.units.index_of(hidden_inf).unwrap();
    w.units.hp[hidden_i] = 0.0; // hidden death outside Team 0 FoW

    // Run a couple ticks and collect emitted FX kinds from RenderSnapshotBuffer
    let mut snap = RenderSnapshotBuffer::new(256, 128, 128, 256);
    let mut saw_shot = false;
    let mut saw_launch = false;
    let mut saw_impact = false;
    let mut saw_collapse = false;
    let mut saw_heli_death = false;
    let mut saw_hidden_death = false;

    for _ in 0..20 {
        w.step();
        snap.write_from_world(&w, 0.0);
        let n = snap.hud[HUD_FX_EVENT_COUNT] as usize;
        for i in 0..n {
            let b = i * FX_EVENT_STRIDE_WORDS;
            let meta = snap.fx_events[b + FX_META_PACKED];
            let fx_kind = (meta & 0xFF) as u8;
            let sub_kind = ((meta >> 8) & 0xFF) as u8;
            let extra = ((meta >> 24) & 0xFF) as u8;
            match fx_kind {
                FX_KIND_SHOT_TRACER => saw_shot = true,
                FX_KIND_IMPACT_EXPLOSION => saw_impact = true,
                FX_KIND_BUILDING_COLLAPSE => {
                    saw_collapse = true;
                    assert_eq!(extra, BuildingKind::CivilianLarge as u8);
                    assert_eq!(f32::from_bits(snap.fx_events[b + FX_END_Y]), 5.0);
                    assert_eq!(f32::from_bits(snap.fx_events[b + FX_END_Z]), 4.0);
                }
                FX_KIND_ORDNANCE_LAUNCH => {
                    saw_launch = true;
                    assert!(matches!(sub_kind, 2..=4));
                }
                FX_KIND_UNIT_DEATH => {
                    if sub_kind == UnitKind::Helicopter as u8 {
                        saw_heli_death = true;
                        assert!(
                            f32::from_bits(snap.fx_events[b + FX_POS_Y]) > 3.0,
                            "Helicopter death FX should preserve air altitude"
                        );
                        assert_eq!(
                            f32::from_bits(snap.fx_events[b + FX_SCALE_OR_AGE]),
                            UnitKind::Helicopter.radius()
                        );
                        let _ = f32::from_bits(snap.fx_events[b + FX_END_X]);
                    } else if sub_kind == UnitKind::Infantry as u8 {
                        saw_hidden_death = true;
                    }
                }
                _ => {}
            }
        }
    }

    assert!(saw_shot, "expected FX_KIND_SHOT_TRACER");
    assert!(saw_launch, "expected FX_KIND_ORDNANCE_LAUNCH");
    assert!(saw_impact, "expected FX_KIND_IMPACT_EXPLOSION");
    assert!(
        saw_collapse,
        "expected FX_KIND_BUILDING_COLLAPSE with footprint/kind"
    );
    assert!(
        saw_heli_death,
        "expected FX_KIND_UNIT_DEATH for mid-air Helicopter"
    );
    assert!(
        !saw_hidden_death,
        "UnitDeath FX outside Team 0 live FoW MUST be culled!"
    );
}

#[test]
fn production_progress_abi_packs_ratio_for_allies_and_masks_enemies() {
    use crate::abi::{
        DoubleBufferedSnapshots, BLDG_ENTITY_ID, BLDG_FLAGS_SIZE, BLDG_META_PACKED,
        BUILDING_STRIDE_WORDS, HDR_BUILDING_COUNT,
    };
    use crate::types::BLDG_FLAG_PRODUCING;

    let mut w = World::new_match(MatchConfig::on_proving_ground(2));
    let b0 = w.spawn_match_building(BuildingKind::Barracks, 0, 0, 90.0, 130.0, 1.0);
    let b1 = w.spawn_match_building(BuildingKind::Barracks, 1, 1, 110.0, 130.0, 1.0);
    // Reveal Team 1 Barracks under Team 0's live FoW
    let _scout = w.spawn_match_unit(UnitKind::Infantry, 0, 0, 102.0, 130.0, 0.0);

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

    // Advance 40 ticks = 2.0s out of 4.0s Infantry build time (50% => ~127/255)
    for _ in 0..40 {
        w.step();
    }

    let mut snaps = DoubleBufferedSnapshots::with_default_capacities(64);
    snaps.publish(&w, 0.0);
    let snap = snaps.front();
    let count = snap.header[HDR_BUILDING_COUNT] as usize;
    let mut found_ally = None;
    let mut found_enemy = None;
    for i in 0..count {
        let base = i * BUILDING_STRIDE_WORDS;
        let id = snap.buildings[base + BLDG_ENTITY_ID];
        let meta = snap.buildings[base + BLDG_META_PACKED];
        let flags = (snap.buildings[base + BLDG_FLAGS_SIZE] & 0xFFFF) as u16;
        let aux = (meta >> 24) as u8;
        if id == b0 {
            found_ally = Some((flags, aux));
        } else if id == b1 {
            found_enemy = Some((flags, aux));
        }
    }

    let (ally_flags, ally_aux) = found_ally.expect("friendly Barracks in snapshot");
    assert_ne!(
        ally_flags & BLDG_FLAG_PRODUCING,
        0,
        "friendly producing Barracks must have BLDG_FLAG_PRODUCING set"
    );
    assert!(
        (115..=140).contains(&ally_aux),
        "friendly Barracks aux byte should encode ~50% progress (~127), got {ally_aux}"
    );

    let (enemy_flags, enemy_aux) = found_enemy.expect("visible enemy Barracks in snapshot");
    assert_eq!(
        enemy_flags & BLDG_FLAG_PRODUCING,
        0,
        "enemy Barracks must mask BLDG_FLAG_PRODUCING under FoW"
    );
    assert_eq!(
        enemy_aux, 0,
        "enemy Barracks must mask production progress aux byte to 0"
    );
}

#[test]
fn lof_blocked_flag_and_tactical_alert_events_abi_exposure() {
    use crate::abi::{UNIT_ENTITY_ID, UNIT_FLAGS, UNIT_STRIDE_WORDS};

    let mut w = new_open_arena();
    let shooter = w.spawn_match_unit(UnitKind::Tank, 0, 0, 100.0, 120.0, 0.0);
    // Friendly Tank directly in the firing corridor between Tank and enemy Tank
    let _ally = w.spawn_match_unit(UnitKind::Tank, 0, 0, 108.0, 120.0, 0.0);
    let _enemy = w.spawn_match_unit(UnitKind::Tank, 1, 1, 122.0, 120.0, std::f32::consts::PI);

    w.step();
    let si = w.units.index_of(shooter).unwrap();
    assert_ne!(
        w.units.flags[si] & UNIT_FLAG_LOF_BLOCKED,
        0,
        "Tank holding fire strictly due to ally in corridor must set UNIT_FLAG_LOF_BLOCKED"
    );

    let mut snaps = DoubleBufferedSnapshots::new(64, 32, 16, 16);
    snaps.publish(&w, 0.0);
    let front = snaps.front();
    let mut found_flag = false;
    for k in 0..front.header[crate::abi::HDR_UNIT_COUNT] as usize {
        let base = k * UNIT_STRIDE_WORDS;
        if front.units[base + UNIT_ENTITY_ID] == shooter {
            assert_ne!(front.units[base + UNIT_FLAGS] & UNIT_FLAG_LOF_BLOCKED, 0);
            found_flag = true;
        }
    }
    assert!(
        found_flag,
        "UNIT_FLAG_LOF_BLOCKED must be published in UnitRenderRecord.flags"
    );
}

#[test]
fn red_team_buildings_always_pack_team_1_in_render_snapshot() {
    use crate::abi::{
        RenderSnapshotBuffer, BLDG_ENTITY_ID, BLDG_META_PACKED, BUILDING_STRIDE_WORDS,
        HDR_BUILDING_COUNT,
    };

    let mut w = new_open_arena();
    let b_bar = w.spawn_match_building(BuildingKind::Barracks, 1, 1, 130.0, 120.0, 1.0);
    let b_fac = w.spawn_match_building(BuildingKind::Factory, 1, 1, 140.0, 120.0, 0.35);
    let b_pad = w.spawn_match_building(BuildingKind::Helipad, 1, 1, 150.0, 120.0, 1.0);
    // Scout reveals all 3 Team 1 buildings to local Team 0
    let scout = w.spawn_match_unit(UnitKind::Helicopter, 0, 0, 140.0, 126.0, 0.0);
    w.local_player_id = 0;
    w.local_team_id = 0;
    w.refresh_spatial_and_fow();

    let mut snap = RenderSnapshotBuffer::new(128, 64, 32, 32);
    for phase in ["visible", "shroud"] {
        if phase == "shroud" {
            let si = w.units.index_of(scout).unwrap();
            w.units.pos_x[si] = 20.0;
            w.units.pos_z[si] = 230.0;
            w.refresh_spatial_and_fow();
        }
        snap.write_from_world(&w, 0.0);
        let count = snap.header[HDR_BUILDING_COUNT] as usize;
        for bid in [b_bar, b_fac, b_pad] {
            let mut found = false;
            for k in 0..count {
                let base = k * BUILDING_STRIDE_WORDS;
                if snap.buildings[base + BLDG_ENTITY_ID] == bid {
                    let meta = snap.buildings[base + BLDG_META_PACKED];
                    let team = ((meta >> 8) & 0xFF) as u8;
                    let owner = ((meta >> 16) & 0xFF) as u8;
                    assert_eq!(team, 1, "Team 1 building {bid} in {phase} must pack team=1");
                    assert_eq!(
                        owner, 1,
                        "Team 1 building {bid} in {phase} must pack owner=1"
                    );
                    found = true;
                }
            }
            assert!(found, "Team 1 building {bid} missing in {phase} snapshot");
        }
    }
}

#[test]
fn lost_friendly_occupied_building_in_fow_shows_unoccupied_without_leaking_new_occupant() {
    use crate::abi::{BLDG_ENTITY_ID, BLDG_META_PACKED, BUILDING_STRIDE_WORDS, HDR_BUILDING_COUNT};
    use crate::types::{FowState, NEUTRAL_ID};

    let mut w = new_open_arena();
    // Move starting units far away so only the garrisoned infantry sees the civilian building
    for ui in 0..w.units.len() {
        w.units.pos_x[ui] = 16.0;
        w.units.pos_z[ui] = 16.0;
    }
    let civ = w.spawn_match_building(
        BuildingKind::CivilianSmall,
        NEUTRAL_ID,
        NEUTRAL_ID,
        128.0,
        128.0,
        1.0,
    );
    let inf = w.spawn_match_unit(UnitKind::Infantry, 0, 0, 125.0, 128.0, 0.0);
    w.apply_player_command(PlayerCommand::Garrison {
        player_id: 0,
        unit_ids: vec![inf],
        building_id: civ,
        shift_queue: false,
    });
    for _ in 0..25 {
        w.step();
    }
    let bi = w.buildings.index_of(civ).unwrap();
    assert_eq!(w.buildings.garrison_count[bi], 1);
    assert_eq!(w.fow.state_at(0, 128.0, 128.0), FowState::Visible);

    // Kill Team 0's garrisoned infantry so the building is lost and immediately drops into Shroud!
    let ui = w.units.index_of(inf).unwrap();
    w.units.hp[ui] = 0.0;
    w.step(); // cleanup vacates garrison
    w.step(); // FoW updates -> building is now Shroud for Team 0
    assert_eq!(w.fow.state_at(0, 128.0, 128.0), FowState::Shroud);

    let read_civ = |w: &World| -> (u8, u8, u8) {
        let mut snap = RenderSnapshotBuffer::new(128, 64, 32, 32);
        snap.write_from_world(w, 0.0);
        let count = snap.header[HDR_BUILDING_COUNT] as usize;
        for k in 0..count {
            let base = k * BUILDING_STRIDE_WORDS;
            if snap.buildings[base + BLDG_ENTITY_ID] == civ {
                let meta = snap.buildings[base + BLDG_META_PACKED];
                return (
                    ((meta >> 8) & 0xFF) as u8,
                    ((meta >> 16) & 0xFF) as u8,
                    ((meta >> 24) & 0xFF) as u8,
                );
            }
        }
        panic!("civilian building missing from snapshot");
    };

    w.local_team_id = 0;
    assert_eq!(
        read_civ(&w),
        (NEUTRAL_ID, NEUTRAL_ID, 0),
        "Lost friendly occupied building in FoW must show as unoccupied (NEUTRAL, 0)"
    );

    // Even if Team 1 subsequently occupies it out of Team 0's sight, Team 0 still sees unoccupied (no leak!)
    let enemy = w.spawn_match_unit(UnitKind::Infantry, 1, 1, 125.0, 128.0, 0.0);
    w.apply_player_command(PlayerCommand::Garrison {
        player_id: 1,
        unit_ids: vec![enemy],
        building_id: civ,
        shift_queue: false,
    });
    for _ in 0..25 {
        w.step();
    }
    assert_eq!(
        w.buildings.garrison_count[w.buildings.index_of(civ).unwrap()],
        1
    );
    assert_eq!(w.fow.state_at(0, 128.0, 128.0), FowState::Shroud);
    assert_eq!(
        read_civ(&w),
        (NEUTRAL_ID, NEUTRAL_ID, 0),
        "Enemy occupying a lost building in Team 0's FoW must not leak enemy team colors"
    );
}
