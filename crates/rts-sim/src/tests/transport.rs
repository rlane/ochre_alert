//! Helicopters that carry infantry and engineers.

use super::support::*;
use crate::types::{TerrainCell, UNIT_FLAG_DOCKED};
use crate::*;

fn spawn(w: &mut World, kind: UnitKind, player: u8, x: f32, z: f32) -> u32 {
    let id = w.spawn_match_unit(kind, player, player, x, z, 0.0);
    w.refresh_spatial_and_fow();
    id
}

fn load(w: &mut World, unit_ids: Vec<u32>, target_id: u32, shift_queue: bool) {
    w.apply_player_command(PlayerCommand::LoadTransport {
        player_id: 0,
        unit_ids,
        target_id,
        shift_queue,
    });
}

fn unload(w: &mut World, heli: u32, at: Option<(f32, f32)>, shift_queue: bool) {
    let (x, z) = at.unwrap_or((0.0, 0.0));
    w.apply_player_command(PlayerCommand::UnloadTransport {
        player_id: 0,
        unit_ids: vec![heli],
        here: at.is_none(),
        x,
        z,
        shift_queue,
    });
}

/// Steps until `done`, at most for `sec` seconds. Returns how long it took.
fn step_until(w: &mut World, sec: f32, done: impl Fn(&World) -> bool) -> f32 {
    for tick in 0..(sec * 20.0) as u32 {
        if done(w) {
            return tick as f32 * 0.05;
        }
        w.step();
    }
    panic!("not done after {sec} s");
}

fn aboard(w: &World, heli: u32) -> usize {
    w.units.passengers[w.units.index_of(heli).unwrap()].len()
}

fn landing(w: &World, heli: u32) -> f32 {
    w.units.landing[w.units.index_of(heli).unwrap()]
}

fn position(w: &World, id: u32) -> (f32, f32) {
    let i = w.units.index_of(id).unwrap();
    (w.units.pos_x[i], w.units.pos_z[i])
}

fn distance((ax, az): (f32, f32), (bx, bz): (f32, f32)) -> f32 {
    (ax - bx).hypot(az - bz)
}

/// A helicopter with `n` infantry aboard, and their IDs.
fn loaded_helicopter(w: &mut World, x: f32, z: f32, n: usize) -> (u32, Vec<u32>) {
    let heli = spawn(w, UnitKind::Helicopter, 0, x, z);
    let squad: Vec<u32> = (0..n)
        .map(|i| spawn(w, UnitKind::Infantry, 0, x + 3.0 + i as f32 * 1.6, z + 3.0))
        .collect();
    load(w, squad.clone(), heli, false);
    step_until(w, 25.0, |w| aboard(w, heli) == n);
    (heli, squad)
}

#[test]
fn a_helicopter_carries_six_units_across_the_map() {
    let mut w = new_open_arena();
    let heli = spawn(&mut w, UnitKind::Helicopter, 0, 100.0, 90.0);
    let mut squad: Vec<u32> = (0..6)
        .map(|i| spawn(&mut w, UnitKind::Infantry, 0, 80.0 + i as f32 * 2.0, 100.0))
        .collect();
    let engineer = spawn(&mut w, UnitKind::Engineer, 0, 85.0, 104.0);
    squad[5] = engineer;
    let left_out = spawn(&mut w, UnitKind::Infantry, 0, 75.0, 120.0);
    let tank = spawn(&mut w, UnitKind::Tank, 0, 90.0, 110.0);
    let supply = w.players[0].unit_count;

    // There are more units than seats: the closest get in.
    let mut ids = squad.clone();
    ids.extend([left_out, tank]);
    load(&mut w, ids, heli, false);
    let sec = step_until(&mut w, 30.0, |w| aboard(w, heli) == 6);
    assert!(
        sec > 2.0 + 5.0 * 0.5,
        "landing and boarding take time: {sec}"
    );

    unload(&mut w, heli, Some((180.0, 180.0)), false);
    step_until(&mut w, 2.0, |w| landing(w, heli) == 0.0);
    for _ in 0..20 {
        w.step();
    }
    for id in &aboard_ids(&w, heli) {
        let i = w.units.index_of(*id).unwrap();
        assert_ne!(w.units.flags[i] & UNIT_FLAG_DOCKED, 0);
        assert_eq!(position(&w, *id), position(&w, heli));
        assert!(!w.is_unit_visible_to_team(i, 1));
    }
    assert_eq!(w.players[0].unit_count, supply);

    // Passengers don't take orders.
    let passenger = aboard_ids(&w, heli)[0];
    w.apply_player_command(PlayerCommand::Move {
        player_id: 0,
        unit_ids: vec![passenger],
        x: 100.0,
        z: 100.0,
        shift_queue: false,
    });
    w.apply_player_command(PlayerCommand::Stop {
        player_id: 0,
        unit_ids: vec![passenger],
    });
    assert_eq!(aboard(&w, heli), 6);

    let passengers = aboard_ids(&w, heli);
    step_until(&mut w, 30.0, |w| aboard(w, heli) == 0);
    for id in passengers {
        let i = w.units.index_of(id).unwrap();
        assert_eq!(w.units.flags[i] & UNIT_FLAG_DOCKED, 0);
        assert!(distance(position(&w, id), (180.0, 180.0)) < 6.0);
    }
    // It takes off again by itself, and moves on when told to.
    step_until(&mut w, 3.0, |w| landing(w, heli) == 0.0);
    assert!(w.units.order_queue[w.units.index_of(heli).unwrap()].is_empty());
}

fn aboard_ids(w: &World, heli: u32) -> Vec<u32> {
    w.units.passengers[w.units.index_of(heli).unwrap()].clone()
}

#[test]
fn a_transport_can_be_planned_with_queued_orders() {
    let mut w = new_open_arena();
    let heli = spawn(&mut w, UnitKind::Helicopter, 0, 100.0, 100.0);
    let soldier = spawn(&mut w, UnitKind::Infantry, 0, 110.0, 100.0);
    // Both are selected, so no target is needed.
    load(&mut w, vec![heli, soldier], 0, false);
    w.apply_player_command(PlayerCommand::Move {
        player_id: 0,
        unit_ids: vec![heli],
        x: 150.0,
        z: 100.0,
        shift_queue: true,
    });
    unload(&mut w, heli, Some((150.0, 150.0)), true);
    step_until(&mut w, 15.0, |w| aboard(w, heli) == 1);
    step_until(&mut w, 25.0, |w| aboard(w, heli) == 0);
    assert!(distance(position(&w, soldier), (150.0, 150.0)) < 5.0);
}

#[test]
fn sending_the_helicopter_away_cancels_boarding() {
    let mut w = new_open_arena();
    let heli = spawn(&mut w, UnitKind::Helicopter, 0, 100.0, 100.0);
    let soldier = spawn(&mut w, UnitKind::Infantry, 0, 106.0, 100.0);
    load(&mut w, vec![soldier], heli, false);
    step_until(&mut w, 5.0, |w| landing(w, heli) > 0.5);
    w.apply_player_command(PlayerCommand::Move {
        player_id: 0,
        unit_ids: vec![heli],
        x: 160.0,
        z: 160.0,
        shift_queue: false,
    });
    for _ in 0..200 {
        w.step();
    }
    assert_eq!(aboard(&w, heli), 0);
    assert!(w.units.order_queue[w.units.index_of(soldier).unwrap()].is_empty());
    assert!(distance(position(&w, heli), (160.0, 160.0)) < 3.0);

    // And it doesn't wait for somebody who has died.
    load(&mut w, vec![soldier], heli, false);
    let i = w.units.index_of(soldier).unwrap();
    w.units.hp[i] = 0.0;
    for _ in 0..5 {
        w.step();
    }
    assert!(w.units.order_queue[w.units.index_of(heli).unwrap()].is_empty());
}

#[test]
fn passengers_survive_helicopter_crash_on_land_at_35_percent_hp_and_drown_over_water() {
    let mut w = new_open_arena();
    let (heli, squad) = loaded_helicopter(&mut w, 100.0, 100.0, 4);
    // Keep the player in the match.
    spawn(&mut w, UnitKind::Engineer, 0, 70.0, 70.0);
    let supply = w.players[0].unit_count;
    let i = w.units.index_of(heli).unwrap();
    w.units.hp[i] = 0.0;
    w.step();
    // Only the helicopter is lost; all 4 passengers survive on the ground at 35% HP.
    assert_eq!(w.players[0].unit_count, supply - 4);
    assert_eq!(w.players[0].units_lost, 1);
    for &id in &squad {
        let pi = w
            .units
            .index_of(id)
            .expect("passenger should survive crash on passable ground");
        assert_eq!(w.units.flags[pi] & UNIT_FLAG_DOCKED, 0);
        assert_eq!(w.units.transport_id[pi], 0);
        let expected_hp = w.units.max_hp[pi] * defaults().helicopter.crash_survivor_hp;
        assert!(
            (w.units.hp[pi] - expected_hp).abs() < 0.1,
            "expected survivor HP {expected_hp:.1}, got {:.1}",
            w.units.hp[pi]
        );
    }

    // Over deep water (no passable land within 8 tiles), passengers still perish with the wreck.
    let mut ww = new_open_arena();
    let (heli2, squad2) = loaded_helicopter(&mut ww, 100.0, 100.0, 2);
    spawn(&mut ww, UnitKind::Engineer, 0, 30.0, 30.0);
    for z in 140..175 {
        for x in 140..175 {
            let idx = ww.terrain.index(x, z);
            ww.terrain.cells[idx] = TerrainCell::Water as u8;
            if idx < ww.terrain.river_sdf.len() {
                ww.terrain.river_sdf[idx] = -5.0;
            }
        }
    }
    let hi2 = ww.units.index_of(heli2).unwrap();
    ww.units.pos_x[hi2] = 158.0;
    ww.units.pos_z[hi2] = 158.0;
    ww.units.hp[hi2] = 0.0;
    ww.step();
    assert!(squad2.iter().all(|&id| ww.units.index_of(id).is_none()));
}

#[test]
fn a_landed_helicopter_can_be_hit_like_a_ground_unit_and_does_not_shoot() {
    // Tanks can't shoot at helicopters in the air, nor infantry on the move.
    for kind in [UnitKind::Tank, UnitKind::Infantry] {
        let mut w = new_open_arena();
        let heli = spawn(&mut w, UnitKind::Helicopter, 0, 100.0, 100.0);
        let engineer = spawn(&mut w, UnitKind::Engineer, 0, 60.0 + 4.0, 100.0);
        let enemy = spawn(&mut w, kind, 1, 114.0, 100.0);
        // So far away that the helicopter has to wait for a while.
        w.units.order_queue[0].push_back(UnitOrder::PickUp { x: 100.0, z: 100.0 });
        w.units.order_queue[1].push_back(UnitOrder::Board { transport_id: heli });
        let ei = w.units.index_of(enemy).unwrap();
        w.units.max_hp[0] = 1e6;
        w.units.hp[0] = 1e6;
        for _ in 0..200 {
            w.units.pos_x[1] = 64.0;
            // Never still for long enough to use the bazooka.
            w.units.stationary_sec[ei] = 0.0;
            let was_down = w.units.landing[0] >= 1.0;
            let hp = w.units.hp[0];
            w.step();
            if w.units.landing[0] == 0.0 {
                w.units.hp[ei] = w.units.max_hp[ei];
            }
            assert!(
                was_down || w.units.hp[0] == hp,
                "{kind:?} hit it in the air"
            );
        }
        assert!(landing(&w, heli) >= 1.0);
        assert!(w.units.hp[0] < 1e6, "{kind:?} can hit it on the ground");
        assert_eq!(
            w.units.hp[ei], w.units.max_hp[ei],
            "it doesn't shoot from the ground"
        );
        assert!(w.units.index_of(engineer).is_some());
    }
}

#[test]
fn a_loaded_helicopter_shoots() {
    let mut w = new_open_arena();
    let (heli, _) = loaded_helicopter(&mut w, 100.0, 100.0, 2);
    step_until(&mut w, 3.0, |w| landing(w, heli) == 0.0);
    let enemy = spawn(&mut w, UnitKind::Tank, 1, 114.0, 100.0);
    let hp = w.units.hp[w.units.index_of(enemy).unwrap()];
    step_until(&mut w, 6.0, |w| {
        w.units.index_of(enemy).is_none_or(|i| w.units.hp[i] < hp)
    });
}

#[test]
fn helicopters_find_places_to_land() {
    let mut w = new_open_arena();
    for z in 110..130 {
        for x in 110..130 {
            let idx = w.terrain.index(x, z);
            w.terrain.cells[idx] = TerrainCell::Forest as u8;
        }
    }
    let (first, _) = loaded_helicopter(&mut w, 100.0, 100.0, 1);
    let (second, _) = loaded_helicopter(&mut w, 100.0, 140.0, 1);
    // To the middle of a forest: they land beside it, and not on top of each other.
    w.apply_player_command(PlayerCommand::UnloadTransport {
        player_id: 0,
        unit_ids: vec![first, second],
        here: false,
        x: 120.0,
        z: 120.0,
        shift_queue: false,
    });
    step_until(&mut w, 25.0, |w| {
        landing(w, first) >= 1.0 || aboard(w, first) == 0
    });
    let spots: Vec<_> = [first, second]
        .map(|id| {
            w.units.order_queue[w.units.index_of(id).unwrap()]
                .front()
                .copied()
        })
        .into_iter()
        .flatten()
        .collect();
    for spot in &spots {
        let UnitOrder::Unload { x, z } = *spot else {
            panic!("{spot:?}");
        };
        assert_eq!(w.terrain.cell_at_world(x, z), TerrainCell::Open);
    }
    if let [UnitOrder::Unload { x, z }, UnitOrder::Unload { x: x2, z: z2 }] = spots[..] {
        assert!(distance((x, z), (x2, z2)) > 4.0);
    }
    step_until(&mut w, 25.0, |w| aboard(w, first) + aboard(w, second) == 0);
}

#[test]
fn a_checkpoint_keeps_passengers_aboard() {
    let mut w = new_open_arena();
    let (heli, squad) = loaded_helicopter(&mut w, 100.0, 100.0, 3);
    let bytes = w.to_checkpoint_bytes().expect("saves");
    let mut restored = World::from_checkpoint_bytes(&bytes).expect("loads");
    assert_eq!(aboard_ids(&restored, heli).len(), squad.len());
    unload(&mut restored, heli, None, false);
    step_until(&mut restored, 10.0, |w| aboard(w, heli) == 0);
    assert!(squad
        .iter()
        .all(|&id| restored.units.index_of(id).is_some()));
}
