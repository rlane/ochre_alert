//! Buildings with infantry inside.

use super::support::*;
use crate::types::{UNIT_FLAG_GARRISONED, UNIT_FLAG_STEALTH};
use crate::*;

#[test]
fn civilian_garrison_stealth_and_collapse_ejection() {
    let mut world = World::new_match(MatchConfig::on_proving_ground(2));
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
    assert_eq!(world.units.flags[ui] & UNIT_FLAG_STEALTH, 0);
    assert!(world.counters.garrisons_entered >= 1);

    // Individual garrisoned Infantry unit record stays culled from enemy FoW (occupancy is exposed via building view)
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
    let mut w = World::new_match(MatchConfig::on_proving_ground(2));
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
    let mut w = new_open_arena();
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

/// Flat empty ground with one civilian building at (120, 120), and no other units or buildings.
fn big_building_arena(kind: BuildingKind) -> (World, u32) {
    let mut w = new_open_arena();
    let id = w.spawn_match_building(kind, NEUTRAL_ID, NEUTRAL_ID, 120.0, 120.0, 1.0);
    w.refresh_spatial_and_fow();
    (w, id)
}

#[test]
fn building_footprints_fit_the_spatial_query_margin() {
    for kind in (0..=u8::MAX).filter_map(BuildingKind::from_u8) {
        let (fx, fz) = kind.footprint();
        assert!(
            fx.max(fz) as f32 * 0.5 <= crate::types::MAX_BUILDING_HALF_EXTENT,
            "{kind:?}"
        );
    }
}

#[test]
fn tanks_drive_around_big_civilian_buildings_without_overlap() {
    for kind in [BuildingKind::CivilianBlock, BuildingKind::CivilianTower] {
        let half = kind.footprint().0 as f32 * 0.5;
        // From every side and corner, order a Tank straight through to the opposite point
        for k in 0..8 {
            let ang = k as f32 * std::f32::consts::FRAC_PI_4;
            let (dx, dz) = (ang.cos() * 14.0, ang.sin() * 14.0);
            let (mut w, _) = big_building_arena(kind);
            let tank = w.spawn_match_unit(UnitKind::Tank, 0, 0, 120.0 + dx, 120.0 + dz, 0.0);
            w.apply_player_command(PlayerCommand::Move {
                player_id: 0,
                unit_ids: vec![tank],
                x: 120.0 - dx,
                z: 120.0 - dz,
                shift_queue: false,
            });
            let r = UnitKind::Tank.radius();
            for _ in 0..300 {
                w.step();
                let i = w.units.index_of(tank).unwrap();
                let ox = ((w.units.pos_x[i] - 120.0).abs() - half).max(0.0);
                let oz = ((w.units.pos_z[i] - 120.0).abs() - half).max(0.0);
                let gap = (ox * ox + oz * oz).sqrt();
                assert!(
                    gap > r - 0.1,
                    "{kind:?} side {k}: Tank centre only {gap:.2} from the wall"
                );
            }
            let i = w.units.index_of(tank).unwrap();
            let left = (w.units.pos_x[i] - (120.0 - dx)).hypot(w.units.pos_z[i] - (120.0 - dz));
            assert!(
                left < 2.0,
                "{kind:?} side {k}: Tank stopped {left:.1} tiles short"
            );
        }
    }
}

#[test]
fn shells_hit_the_corners_of_big_civilian_buildings() {
    for kind in [BuildingKind::CivilianBlock, BuildingKind::CivilianTower] {
        let half = kind.footprint().0 as f32 * 0.5;
        for (sx, sz) in [(1.0, 1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] {
            let (mut w, id) = big_building_arena(kind);
            let y = w.terrain.sample_height(120.0, 120.0) + 1.0;
            // Fly along x, just inside the corner's z edge
            w.projectiles.spawn_ordnance(ProjectileSpawn {
                x: 120.0 + sx * (half + 6.0),
                y,
                z: 120.0 + sz * (half - 0.2),
                vx: -sx * 40.0,
                vy: 0.0,
                vz: 0.0,
                kind: ProjectileKind::TankShell,
                team: 0,
                owner: 0,
                source_id: 9999,
                damage: 98.0,
                splash_radius: 2.7,
                siege_mult: 1.0,
                hits_air: false,
                max_age_sec: 1.0,
            });
            let mut hit_x = None;
            for _ in 0..20 {
                w.step();
                if let Some(ev) = w.fx.impacts.first() {
                    hit_x = Some(ev.pos[0]);
                    break;
                }
            }
            let hit_x = hit_x.expect("the shell should explode");
            assert!(
                (hit_x - (120.0 + sx * half)).abs() < 0.6,
                "{kind:?}: exploded at x={hit_x}"
            );
            let bi = w.buildings.index_of(id).unwrap();
            assert!(
                w.buildings.hp[bi] < kind.max_hp(),
                "{kind:?} took no damage"
            );
        }
    }
}

#[test]
fn big_civilian_buildings_garrison_from_every_side_eject_and_collapse() {
    for kind in [BuildingKind::CivilianBlock, BuildingKind::CivilianTower] {
        let cap = kind.garrison_capacity() as usize;
        let half = kind.footprint().0 as f32 * 0.5;
        let (mut w, id) = big_building_arena(kind);
        let ids: Vec<u32> = (0..cap + 2)
            .map(|k| {
                let ang = k as f32 * std::f32::consts::TAU / (cap + 2) as f32;
                let (x, z) = (120.0 + ang.cos() * 13.0, 120.0 + ang.sin() * 13.0);
                w.spawn_match_unit(UnitKind::Infantry, 0, 0, x, z, 0.0)
            })
            .collect();
        let garrison = |w: &mut World| {
            w.apply_player_command(PlayerCommand::Garrison {
                player_id: 0,
                unit_ids: ids.clone(),
                building_id: id,
                shift_queue: false,
            });
            for _ in 0..160 {
                w.step();
            }
            let bi = w.buildings.index_of(id).unwrap();
            assert_eq!(w.buildings.garrison_units[bi].len(), cap, "{kind:?}");
        };
        garrison(&mut w);

        // Ordered out: everyone stands outside the walls
        w.apply_player_command(PlayerCommand::Ungarrison {
            player_id: 0,
            building_id: id,
        });
        for &uid in &ids {
            let i = w.units.index_of(uid).unwrap();
            assert_eq!(w.units.flags[i] & UNIT_FLAG_GARRISONED, 0);
            let out = (w.units.pos_x[i] - 120.0)
                .abs()
                .max((w.units.pos_z[i] - 120.0).abs());
            assert!(out > half, "{kind:?}: left inside the walls");
        }

        // Back in; they fire at an enemy outside
        garrison(&mut w);
        let foe = w.spawn_match_unit(UnitKind::Engineer, 1, 1, 120.0 + half + 7.0, 120.0, 0.0);
        for _ in 0..80 {
            w.step();
        }
        assert!(
            w.units.index_of(foe).is_none(),
            "{kind:?}: garrison should shoot the Engineer"
        );

        // Collapse: survivors are thrown out at low health
        let bi = w.buildings.index_of(id).unwrap();
        w.buildings.hp[bi] = 0.0;
        w.step();
        assert_eq!(w.counters.civilian_collapses, 1);
        assert_eq!(w.counters.ejected_infantry as usize, cap);
        assert_eq!(
            w.terrain.building_occ.iter().filter(|&&b| b == id).count(),
            0
        );
    }
}

/// Puts `n` infantry of player 0 into building `id` at once.
fn fill_building(w: &mut World, id: u32, n: usize) -> Vec<u32> {
    let bi = w.buildings.index_of(id).unwrap();
    let (x, z) = (w.buildings.pos_x[bi], w.buildings.pos_z[bi]);
    let ids: Vec<u32> = (0..n)
        .map(|_| w.spawn_match_unit(UnitKind::Infantry, 0, 0, x, z, 0.0))
        .collect();
    for &uid in &ids {
        let ui = w.units.index_of(uid).unwrap();
        w.units.garrison_building_id[ui] = id;
        w.units.flags[ui] |= UNIT_FLAG_GARRISONED | UNIT_FLAG_STEALTH;
        w.units.pos_x[ui] = x;
        w.units.pos_z[ui] = z;
    }
    w.buildings.garrison_units[bi] = ids.clone();
    w.buildings.garrison_count[bi] = n as u8;
    w.refresh_spatial_and_fow();
    ids
}

fn heal_all(w: &mut World, building: u32) {
    let bi = w.buildings.index_of(building).unwrap();
    w.buildings.hp[bi] = w.buildings.max_hp[bi];
    for ui in 0..w.units.len() {
        w.units.hp[ui] = w.units.max_hp[ui];
    }
}

fn hurt_count(w: &World, ids: &[u32]) -> usize {
    ids.iter()
        .filter(|&&id| {
            let ui = w.units.index_of(id).expect("nobody dies from one hit");
            w.units.hp[ui] < w.units.max_hp[ui]
        })
        .count()
}

#[test]
fn explosions_hit_each_infantry_inside_a_building_with_the_set_chance() {
    let (mut w, id) = big_building_arena(BuildingKind::CivilianTower);
    let ids = fill_building(&mut w, id, 20);
    let shells = 300;
    let mut hurt = 0;
    for k in 0..shells {
        heal_all(&mut w, id);
        w.projectiles.spawn_ordnance(ProjectileSpawn {
            x: 112.0,
            y: 2.0,
            z: 120.0,
            vx: 88.0,
            vy: 0.0,
            vz: 0.0,
            kind: ProjectileKind::TankShell,
            team: 1,
            owner: 1,
            source_id: 9000 + k % 5,
            damage: 98.0,
            splash_radius: 2.0,
            siege_mult: 1.45,
            hits_air: false,
            max_age_sec: 0.5,
        });
        w.step();
        let bi = w.buildings.index_of(id).unwrap();
        assert!(w.buildings.hp[bi] < w.buildings.max_hp[bi], "a miss");
        hurt += hurt_count(&w, &ids);
        let took = |&uid: &u32| 80.0 - w.units.hp[w.units.index_of(uid).unwrap()];
        for damage in ids.iter().map(took).filter(|&d| d > 0.0) {
            assert!((damage - 98.0 * 0.6).abs() < 0.1, "took {damage}");
        }
    }
    let rate = hurt as f32 / (shells as f32 * 20.0);
    assert!((rate - 0.15).abs() < 0.02, "rate {rate}");
}

#[test]
fn a_bullet_hits_at_most_one_infantry_inside_a_building() {
    let (mut w, id) = big_building_arena(BuildingKind::CivilianSmall);
    let ids = fill_building(&mut w, id, 6);
    let foe = w.spawn_match_unit(UnitKind::Infantry, 1, 1, 112.0, 120.0, 0.0);
    w.refresh_spatial_and_fow();
    let shots = 3000;
    let mut hurt_by_slot = [0; 6];
    for tick in 0..shots {
        heal_all(&mut w, id);
        let shot = crate::combat::FireAction::SweptRay {
            shooter_idx: w.units.index_of(foe).unwrap(),
            origin: [113.0, 1.5, 120.0],
            end: [120.0, 1.5, 120.0],
            damage: 13.0,
            siege_mult: 0.5,
            kind: ProjectileKind::RifleTracer,
            team: 1,
            owner: 1,
            hits_air: false,
        };
        crate::combat::execute_fire_actions(
            defaults(),
            tick,
            &[shot],
            &mut w.units,
            &mut w.buildings,
            &mut w.projectiles,
            &w.terrain,
            &w.spatial,
            &mut w.fx,
            &mut w.counters,
        );
        assert!(hurt_count(&w, &ids) <= 1);
        for (slot, id) in ids.iter().enumerate() {
            hurt_by_slot[slot] += hurt_count(&w, &[*id]);
        }
    }
    let rate = hurt_by_slot.iter().sum::<usize>() as f32 / shots as f32;
    assert!((rate - 0.15).abs() < 0.02, "rate {rate}");
    assert!(hurt_by_slot.iter().all(|&n| n > 40), "{hurt_by_slot:?}");
}

#[test]
fn bigger_buildings_let_infantry_see_and_shoot_further() {
    let kinds = [
        (BuildingKind::CivilianSmall, 1.05),
        (BuildingKind::CivilianLarge, 1.10),
        (BuildingKind::CivilianBlock, 1.15),
        (BuildingKind::CivilianTower, 1.20),
    ];
    let baz = defaults().weapons.bazooka.range;
    for (kind, mult) in kinds {
        for (dist, reaches) in [(baz * mult - 0.3, true), (baz * mult + 0.3, false)] {
            let (mut w, id) = big_building_arena(kind);
            skip_reactions(&mut w);
            // Give direct sight to test pure garrison weapon reach without spotting delay.
            w.vars.units.infantry.vision = 50.0;
            w.vars.infantry.bazooka_react_min = 0.0;
            w.vars.infantry.bazooka_react_max = 0.0;
            w.vars.infantry.bazooka_aim_time = 0.0;
            fill_building(&mut w, id, 1);
            let foe = w.spawn_match_unit(UnitKind::Tank, 1, 1, 120.0 + dist, 120.0, 0.0);
            // Sees the tank for the infantry, but has no weapon.
            w.spawn_match_unit(UnitKind::Engineer, 0, 0, 120.0 + dist, 132.0, 0.0);
            w.refresh_spatial_and_fow();
            let fi = w.units.index_of(foe).unwrap();
            w.units.weapon_cd[fi] = 100.0;
            w.step();
            assert_eq!(!w.projectiles.is_empty(), reaches, "{kind:?} at {dist}");
        }
        let (mut w, id) = big_building_arena(kind);
        fill_building(&mut w, id, 1);
        w.step();
        let sees = |d: f32| w.fow.is_live_visible(0, 120.0 + d, 120.0);
        // Vision has a resolution of 2 tiles.
        assert!(sees(27.0 * mult - 2.0), "{kind:?}");
        assert!(!sees(27.0 * mult + 3.0), "{kind:?}");
    }
}

#[test]
fn units_cancel_attack_entity_on_civilian_building_once_occupants_die() {
    for attacker_kind in [UnitKind::Tank, UnitKind::Infantry, UnitKind::Helicopter] {
        let (mut w, civ) = big_building_arena(BuildingKind::CivilianBlock);
        let occupants = fill_building(&mut w, civ, 1);
        let attacker = w.spawn_match_unit(attacker_kind, 1, 1, 136.0, 120.0, std::f32::consts::PI);
        // Ensure attacker has live vision and steady footing (for Infantry bazooka).
        let ai = w.units.index_of(attacker).unwrap();
        w.units.stationary_sec[ai] = 5.0;
        w.refresh_spatial_and_fow();

        w.apply_player_command(PlayerCommand::AttackEntity {
            player_id: 1,
            unit_ids: vec![attacker],
            target_id: civ,
            shift_queue: false,
        });
        // Step a few ticks while enemy is inside so attacker begins attacking
        for _ in 0..10 {
            w.step();
        }
        assert!(
            matches!(
                w.units.order_queue[w.units.index_of(attacker).unwrap()].front(),
                Some(UnitOrder::AttackEntity { target_id }) if *target_id == civ
            ),
            "{attacker_kind:?} should keep AttackEntity while enemy occupant is alive"
        );

        // Kill the occupant inside the building while building still stands
        let oi = w.units.index_of(occupants[0]).unwrap();
        w.units.hp[oi] = 0.0;
        w.step(); // cleanup vacates building
        w.step(); // prepare_order_targets cancels AttackEntity on empty live-visible civilian building

        let ai_after = w.units.index_of(attacker).unwrap();
        assert!(
            w.units.order_queue[ai_after].is_empty(),
            "{attacker_kind:?} must cancel AttackEntity once civilian building occupants are dead (q={:?})",
            w.units.order_queue[ai_after]
        );
        // Wait for any in-flight shells to land, then confirm no further shots are fired
        for _ in 0..20 {
            w.step();
        }
        let hp_settled = w.buildings.hp[w.buildings.index_of(civ).unwrap()];
        let mut extra_shots = 0usize;
        for _ in 0..80 {
            w.step();
            extra_shots += w.fx.ballistics.len() + w.fx.shots.len();
        }
        assert_eq!(
            extra_shots, 0,
            "{attacker_kind:?} must stop shooting previously occupied civilian building after occupants die"
        );
        assert_eq!(
            w.buildings.hp[w.buildings.index_of(civ).unwrap()],
            hp_settled,
            "Empty civilian building must take no further damage"
        );
    }
}

#[test]
fn garrisoned_infantry_diagonal_bazooka_clears_own_tower_without_self_damage() {
    let (mut w, tower_id) = big_building_arena(BuildingKind::CivilianTower);
    let occupants = fill_building(&mut w, tower_id, 4);
    let tbi = w.buildings.index_of(tower_id).unwrap();
    let tower_hp0 = w.buildings.hp[tbi];
    let (tx, tz) = (w.buildings.pos_x[tbi], w.buildings.pos_z[tbi]);

    // Place a passive enemy tank along the exact 45-degree corner diagonal of the 8x8 tower.
    let tank = w.spawn_match_unit(UnitKind::Tank, 1, 1, tx + 16.0, tz + 16.0, 0.0);
    let ti = w.units.index_of(tank).unwrap();
    w.units.weapon_cd[ti] = 999.0;
    let tank_hp0 = w.units.hp[ti];

    let mut bazookas_fired = 0usize;
    for _ in 0..180 {
        w.step();
        bazookas_fired +=
            w.fx.ballistics
                .iter()
                .filter(|b| b.kind == ProjectileKind::Bazooka)
                .count();
    }

    assert!(
        bazookas_fired >= 4,
        "garrisoned infantry should fire bazookas diagonally at the tank (fired={bazookas_fired})"
    );
    let tower_hp1 = w.buildings.hp[w.buildings.index_of(tower_id).unwrap()];
    assert_eq!(
        tower_hp1, tower_hp0,
        "diagonal bazookas must clear the tower corner without damaging their own building"
    );
    for &uid in &occupants {
        let ui = w.units.index_of(uid).expect("occupant must survive");
        assert_eq!(
            w.units.hp[ui],
            UnitKind::Infantry.max_hp(),
            "garrisoned infantry must take zero self-damage from their own bazookas"
        );
    }
    let tank_damaged = w
        .units
        .index_of(tank)
        .is_none_or(|ti| w.units.hp[ti] < tank_hp0);
    assert!(
        tank_damaged,
        "diagonal bazookas from the tower should hit the enemy tank"
    );
}
