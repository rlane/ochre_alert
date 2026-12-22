//! Buildings with infantry inside.

use super::support::*;
use crate::types::{UNIT_FLAG_GARRISONED, UNIT_FLAG_STEALTH};
use crate::*;

#[test]
fn civilian_garrison_stealth_and_collapse_ejection() {
    let mut world = World::new_match(MatchConfig::skirmish_1v1(13));
    // Find a civilian building
    let civ_bi = (0..world.buildings.len())
        .find(|&i| {
            BuildingKind::from_u8(world.buildings.kind[i])
                .unwrap()
                .is_civilian()
        })
        .expect("map should have civilian buildings");
    let civ_id = world.buildings.ids[civ_bi];
    let cx = world.buildings.pos_x[civ_bi];
    let cz = world.buildings.pos_z[civ_bi];

    let inf = world.spawn_match_unit(UnitKind::Infantry, 0, 0, cx + 3.0, cz, 0.0);
    world.apply_player_command(PlayerCommand::Garrison {
        player_id: 0,
        unit_ids: vec![inf],
        building_id: civ_id,
        shift_queue: false,
    });
    for _ in 0..25 {
        world.step();
    }
    let ui = world.units.index_of(inf).unwrap();
    assert_ne!(
        world.units.flags[ui] & UNIT_FLAG_GARRISONED,
        0,
        "inf at ({:.2},{:.2}) failed to garrison civ at ({:.2},{:.2}) kind={:?} orders={:?}",
        world.units.pos_x[ui],
        world.units.pos_z[ui],
        cx,
        cz,
        BuildingKind::from_u8(world.buildings.kind[civ_bi]),
        world.units.order_queue[ui]
    );
    assert_ne!(world.units.flags[ui] & UNIT_FLAG_STEALTH, 0);
    assert!(world.counters.garrisons_entered >= 1);

    // Enemy Team 1 cannot see stealthed garrisoned Infantry (anti-maphack FoW!)
    assert!(!world.is_unit_visible_to_team(ui, 1));

    // Demolish civilian building -> surviving Infantry ejected at low HP (25%)
    let bi = world.buildings.index_of(civ_id).unwrap();
    world.buildings.hp[bi] = 0.0;
    world.step();

    assert!(world.buildings.index_of(civ_id).is_none());
    assert_eq!(world.counters.civilian_collapses, 1);
    assert_eq!(world.counters.ejected_infantry, 1);
    let ui_after = world.units.index_of(inf).unwrap();
    assert_eq!(world.units.flags[ui_after] & UNIT_FLAG_GARRISONED, 0);
    assert!(world.units.hp[ui_after] <= UnitKind::Infantry.max_hp() * 0.3);
}

#[test]
fn garrison_order_clears_when_civilian_building_is_full() {
    let mut w = World::new_match(MatchConfig::skirmish_1v1(42));
    let civ_bi = (0..w.buildings.len())
        .find(|&bi| {
            BuildingKind::from_u8(w.buildings.kind[bi]) == Some(BuildingKind::CivilianSmall)
        })
        .expect("match map should have a CivilianSmall building");
    let civ_id = w.buildings.ids[civ_bi];
    let cx = w.buildings.pos_x[civ_bi];
    let cz = w.buildings.pos_z[civ_bi];
    let cap = BuildingKind::CivilianSmall.garrison_capacity() as usize;

    // Spawn cap + 6 Team 0 Infantry around the civilian house and order ALL of them to garrison
    let mut inf_ids = Vec::with_capacity(cap + 6);
    for k in 0..(cap + 6) {
        let ang = (k as f32) * std::f32::consts::TAU / ((cap + 6) as f32);
        let id = w.spawn_match_unit(
            UnitKind::Infantry,
            0,
            0,
            cx + ang.cos() * 6.0,
            cz + ang.sin() * 6.0,
            0.0,
        );
        inf_ids.push(id);
    }
    w.apply_player_command(PlayerCommand::Garrison {
        player_id: 0,
        unit_ids: inf_ids.clone(),
        building_id: civ_id,
        shift_queue: false,
    });

    for _ in 0..80 {
        w.step();
    }

    let b_idx = w.buildings.index_of(civ_id).unwrap();
    assert_eq!(
        w.buildings.garrison_count[b_idx] as usize, cap,
        "civilian building should be completely full"
    );
    // Every remaining un-garrisoned Infantry must have cleared its Garrison order & not be stuck
    let remaining_with_garrison = inf_ids
        .iter()
        .filter_map(|&uid| w.units.index_of(uid))
        .filter(|&ui| (w.units.flags[ui] & crate::types::UNIT_FLAG_GARRISONED) == 0)
        .filter(|&ui| !w.units.order_queue[ui].is_empty())
        .count();
    assert_eq!(
        remaining_with_garrison, 0,
        "excess Infantry must clear their Garrison order once building reaches capacity"
    );
    let tel = w.compute_pathing_telemetry();
    assert_eq!(tel.stuck_moving_count, 0);
    assert_eq!(tel.footprint_building_violations, 0);
}

#[test]
fn garrison_ungarrison_and_collapse_preserve_exact_entity_id() {
    let mut w = new_open_arena(202);
    let civ = w.spawn_match_building(
        BuildingKind::CivilianSmall,
        NEUTRAL_ID,
        NEUTRAL_ID,
        128.0,
        128.0,
        1.0,
    );
    let inf_a = w.spawn_match_unit(UnitKind::Infantry, 0, 0, 124.5, 128.0, 0.0);
    let inf_b = w.spawn_match_unit(UnitKind::Infantry, 0, 0, 124.5, 129.5, 0.0);
    w.refresh_spatial_and_fow();

    // Garrison both Infantry
    w.apply_player_command(PlayerCommand::Garrison {
        player_id: 0,
        unit_ids: vec![inf_a, inf_b],
        building_id: civ,
        shift_queue: false,
    });
    for _ in 0..40 {
        w.step();
    }
    assert_ne!(
        w.units.flags[w.units.index_of(inf_a).unwrap()] & UNIT_FLAG_GARRISONED,
        0
    );
    assert_ne!(
        w.units.flags[w.units.index_of(inf_b).unwrap()] & UNIT_FLAG_GARRISONED,
        0
    );

    // Ungarrison -> exact same entity_ids must survive and be selectable by entity_id!
    w.apply_player_command(PlayerCommand::Ungarrison {
        player_id: 0,
        building_id: civ,
    });
    let ia = w
        .units
        .index_of(inf_a)
        .expect("inf_a entity_id must survive ungarrison");
    let ib = w
        .units
        .index_of(inf_b)
        .expect("inf_b entity_id must survive ungarrison");
    assert_eq!(w.units.ids[ia], inf_a);
    assert_eq!(w.units.ids[ib], inf_b);
    assert_eq!(w.units.flags[ia] & UNIT_FLAG_GARRISONED, 0);
    assert_eq!(w.units.flags[ib] & UNIT_FLAG_GARRISONED, 0);
    assert_eq!(w.select_entity_ids(0, &[inf_a, inf_b]), 2);

    // Re-garrison and demolish building -> collapse ejection must ALSO preserve exact entity_ids!
    w.apply_player_command(PlayerCommand::Garrison {
        player_id: 0,
        unit_ids: vec![inf_a, inf_b],
        building_id: civ,
        shift_queue: false,
    });
    for _ in 0..40 {
        w.step();
    }
    let ci = w.buildings.index_of(civ).unwrap();
    w.buildings.hp[ci] = 0.0;
    w.step();

    let ia2 = w
        .units
        .index_of(inf_a)
        .expect("inf_a entity_id must survive collapse");
    let ib2 = w
        .units
        .index_of(inf_b)
        .expect("inf_b entity_id must survive collapse");
    assert_eq!(w.units.ids[ia2], inf_a);
    assert_eq!(w.units.ids[ib2], inf_b);
    assert_eq!(w.units.flags[ia2] & UNIT_FLAG_GARRISONED, 0);
    assert_eq!(w.select_entity_ids(0, &[inf_a, inf_b]), 2);
}
