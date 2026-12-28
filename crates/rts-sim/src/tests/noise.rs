//! Gunfire that is heard, but not seen.

use super::support::*;
use crate::abi::{
    FX_EVENT_STRIDE_WORDS, FX_KIND_NOISE, FX_META_PACKED, FX_POS_X, FX_POS_Z, HUD_FX_EVENT_COUNT,
};
use crate::types::{ProjectileKind, NOISE_DURATION_TICKS};
use crate::*;

const GUN: (f32, f32) = (120.0, 120.0);

/// A unit of team 1 at [`GUN`] that shoots at an enemy factory beyond its vision, once ready.
fn shooter_at_a_house(kind: UnitKind) -> (World, u32) {
    let mut w = new_open_arena();
    // Place the Team 0 Factory 22 tiles away: beyond its 18-tile vision (so Team 0 cannot see
    // the shooter), but well inside Infantry (27t) / Tank (30t) vision and Bazooka/Cannon range.
    let house = w.spawn_match_building(BuildingKind::Factory, 0, 0, GUN.0 + 22.0, GUN.1, 1.0);
    let shooter = w.spawn_match_unit(kind, 1, 1, GUN.0, GUN.1, 0.0);
    w.apply_player_command(PlayerCommand::AttackEntity {
        player_id: 1,
        unit_ids: vec![shooter],
        target_id: house,
        shift_queue: false,
    });
    (w, shooter)
}

fn step_until_heard(w: &mut World, team: u8) -> bool {
    (0..160).any(|_| {
        w.step();
        w.noises_heard_by(team).next().is_some()
    })
}

#[test]
fn louder_weapons_are_heard_from_further_away() {
    for (kind, weapon, radius) in [
        (UnitKind::Infantry, ProjectileKind::Bazooka, 40.0),
        (UnitKind::Tank, ProjectileKind::TankShell, 65.0),
    ] {
        for (distance, expected) in [(radius - 1.0, true), (radius + 1.0, false)] {
            let (mut w, shooter) = shooter_at_a_house(kind);
            w.spawn_match_unit(UnitKind::Engineer, 0, 0, GUN.0, GUN.1 + distance, 0.0);
            // Aircraft hear nothing over their own rotors.
            w.spawn_match_unit(UnitKind::Helicopter, 0, 0, GUN.0, GUN.1 + 45.0, 0.0);
            let heard = step_until_heard(&mut w, 0);
            assert_eq!(heard, expected, "{kind:?} at {distance}");
            if let Some(noise) = w.noises_heard_by(0).next() {
                let ui = w.units.index_of(shooter).unwrap();
                assert_eq!(noise.kind, weapon);
                assert_eq!((noise.x, noise.z), (w.units.pos_x[ui], w.units.pos_z[ui]));
            }
            assert_eq!(
                w.noises_heard_by(1).count(),
                0,
                "it is no news to the shooter"
            );
        }
    }
}

#[test]
fn a_noise_is_refreshed_forgotten_and_not_reported_when_the_shooter_is_seen() {
    let (mut w, shooter) = shooter_at_a_house(UnitKind::Tank);
    w.spawn_match_unit(UnitKind::Engineer, 0, 0, GUN.0, GUN.1 + 45.0, 0.0);
    assert!(step_until_heard(&mut w, 0));

    // It is in the snapshot of the tick of the shot, without saying whose it is.
    w.local_team_id = 0;
    let events = |w: &World| {
        let mut snap = RenderSnapshotBuffer::new(256, 128, 128, 256);
        snap.write_from_world(w, 0.0);
        (0..snap.hud[HUD_FX_EVENT_COUNT] as usize)
            .map(|i| snap.fx_events[i * FX_EVENT_STRIDE_WORDS..][..FX_EVENT_STRIDE_WORDS].to_vec())
            .filter(|e| e[FX_META_PACKED] & 0xFF == u32::from(FX_KIND_NOISE))
            .collect::<Vec<_>>()
    };
    let heard = events(&w);
    assert_eq!(heard.len(), 1);
    assert_eq!(heard[0][FX_META_PACKED], 0xFFFF_0209);
    assert!((f32::from_bits(heard[0][FX_POS_X]) - GUN.0).abs() < 0.5);
    assert!((f32::from_bits(heard[0][FX_POS_Z]) - GUN.1).abs() < 0.5);
    w.step();
    assert!(events(&w).is_empty());

    // A checkpoint remembers it.
    let copy = World::from_checkpoint_bytes(&w.to_checkpoint_bytes().unwrap()).unwrap();
    assert_eq!(copy.noises, w.noises);

    // However often it fires, there is one noise.
    let first = w.noises[0].tick;
    for _ in 0..200 {
        w.step();
        assert!(w.noises.len() <= 1);
    }
    let ui = w.units.index_of(shooter).unwrap();
    w.units.weapon_cd[ui] = 0.0;
    assert!(step_until_heard(&mut w, 0));
    assert!(w.noises[0].tick > first);

    w.apply_player_command(PlayerCommand::Stop {
        player_id: 1,
        unit_ids: vec![shooter],
    });
    let ui = w.units.index_of(shooter).unwrap();
    w.units.weapon_cd[ui] = 1000.0;
    for _ in 0..NOISE_DURATION_TICKS {
        w.step();
    }
    assert!(w.noises.is_empty());

    // Whoever sees the shooter needs no noise.
    let ui = w.units.index_of(shooter).unwrap();
    w.units.weapon_cd[ui] = 0.0;
    w.spawn_match_unit(UnitKind::Helicopter, 0, 0, GUN.0, GUN.1 + 30.0, 0.0);
    let house = w.buildings.ids[w.buildings.len() - 1];
    w.apply_player_command(PlayerCommand::AttackEntity {
        player_id: 1,
        unit_ids: vec![shooter],
        target_id: house,
        shift_queue: false,
    });
    assert!(!step_until_heard(&mut w, 0));
}
