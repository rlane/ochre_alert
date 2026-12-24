//! Cheats and changing game variables in the middle of a match.

use super::support::*;
use crate::vars::{default_paths, limits};
use crate::*;

fn cheat(w: &mut World, input: &str) -> String {
    w.run_console_command(input).expect(input).text
}

fn arena_with_cheats() -> World {
    let mut w = new_open_arena();
    w.cheats_allowed = true;
    w
}

#[test]
fn commands_need_permission_and_correct_arguments() {
    let mut w = new_open_arena();
    let credits = w.players[0].credits;
    assert!(w.run_console_command("credits 9").is_err());
    w.cheats_allowed = true;
    for input in [
        "",
        "fly",
        "credits",
        "credits -5",
        "credits NaN",
        "credits lots",
        "credits 1 2",
        "fow",
        "fow off",
        "get",
        "get units.tank",
        "set units.tank.speed",
        "set units.tank.speed fast",
        "list nothing_like_it",
        "import [units.tank]\nspeed = -1",
    ] {
        assert!(w.run_console_command(input).is_err(), "{input}");
    }
    assert_eq!(w.players[0].credits, credits);
    assert_eq!(&w.vars, defaults());
}

#[test]
fn credits_are_for_the_local_player_only() {
    let mut w = arena_with_cheats();
    let before = w.players[1].credits;
    cheat(&mut w, "credits 2000");
    assert_eq!(w.players[0].credits, 2000.0);
    assert_eq!(w.players[1].credits, before);
}

#[test]
fn fow_modes_change_what_the_own_team_sees() {
    let mut w = arena_with_cheats();
    w.spawn_match_unit(UnitKind::Tank, 0, 0, 70.0, 70.0, 0.0);
    let enemy = w.spawn_match_unit(UnitKind::Tank, 1, 1, 190.0, 190.0, 0.0);
    w.refresh_spatial_and_fow();
    let enemy = w.units.index_of(enemy).unwrap();
    let far = |w: &World, team| w.fow.state_at(team, 190.0, 70.0);
    let shown = |w: &World| w.terrain.fow[w.terrain.index(190, 70)];
    assert_eq!(far(&w, 0), FowState::Unexplored);

    cheat(&mut w, "fow explored");
    assert_eq!(far(&w, 0), FowState::Shroud);
    assert_eq!(shown(&w), FowState::Shroud as u8);
    assert!(!w.is_unit_visible_to_team(enemy, 0));

    cheat(&mut w, "fow visible");
    for _ in 0..3 {
        assert_eq!(far(&w, 0), FowState::Visible);
        assert_eq!(shown(&w), FowState::Visible as u8);
        assert!(w.is_unit_visible_to_team(enemy, 0));
        assert_eq!(far(&w, 1), FowState::Unexplored);
        w.step();
    }
    let restored = World::from_checkpoint_bytes(&w.to_checkpoint_bytes().unwrap()).unwrap();
    assert!(restored.cheats_allowed);
    assert_eq!(far(&restored, 0), FowState::Visible);

    cheat(&mut w, "fow normal");
    for _ in 0..3 {
        assert_eq!(far(&w, 0), FowState::Shroud);
        assert_eq!(shown(&w), FowState::Shroud as u8);
        assert_eq!(w.fow.state_at(0, 70.0, 70.0), FowState::Visible);
        w.step();
    }
}

#[test]
fn list_and_get_show_defaults_of_changed_variables() {
    let mut w = arena_with_cheats();
    cheat(&mut w, "set units.tank.speed 8");
    assert_eq!(cheat(&mut w, "list").lines().count(), default_paths().len());
    let default = defaults().get("units.tank.speed").unwrap();
    let line = format!("units.tank.speed = 8.0  (default {default})");
    assert_eq!(cheat(&mut w, "get units.tank.speed"), line);
    assert!(cheat(&mut w, "list tank").lines().any(|l| l == line));
    assert!(w
        .run_console_command("get tank.speed")
        .unwrap_err()
        .contains("units.tank.speed"));
}

#[test]
fn export_and_import_carry_variables_to_another_match() {
    let mut w = arena_with_cheats();
    cheat(&mut w, "set units.tank.speed = 8");
    cheat(&mut w, "set economy.passive_income 0");
    let file = cheat(&mut w, "export");
    let mut other = arena_with_cheats();
    cheat(&mut other, &format!("import {file}"));
    assert_eq!(other.vars, w.vars);
}

#[test]
fn changes_apply_to_what_exists_already() {
    let mut w = arena_with_cheats();
    let hurt = w.spawn_match_unit(UnitKind::Tank, 0, 0, 70.0, 70.0, 0.0);
    let whole = w.spawn_match_unit(UnitKind::Tank, 0, 0, 80.0, 70.0, 0.0);
    let factory = w.spawn_match_building(BuildingKind::Factory, 0, 0, 100.0, 100.0, 1.0);
    let hurt = w.units.index_of(hurt).unwrap();
    let whole = w.units.index_of(whole).unwrap();
    let factory = w.buildings.index_of(factory).unwrap();
    w.units.hp[hurt] = w.units.max_hp[hurt] * 0.25;

    cheat(&mut w, "set units.tank.max_hp 1000");
    cheat(&mut w, "set buildings.factory.max_hp 77");
    cheat(&mut w, "set economy.unit_cap 5");
    cheat(&mut w, "set tank.ready_rack 1");
    assert_eq!(w.units.hp[hurt], 250.0);
    assert_eq!(w.units.max_hp[hurt], 1000.0);
    assert_eq!(w.units.hp[whole], 1000.0);
    assert_eq!(w.buildings.hp[factory], 77.0);
    assert_eq!(w.units.ready_rack[whole], 1);
    assert!(w.players.iter().all(|p| p.unit_cap == 5));

    let restored = World::from_checkpoint_bytes(&w.to_checkpoint_bytes().unwrap()).unwrap();
    assert_eq!(restored.vars, w.vars);
}

#[test]
fn passive_income_follows_the_variable_and_keeps_the_ai_multiplier() {
    let mut w = arena_with_cheats();
    w.players[1].base_passive_income_per_sec *= 1.6;
    let normal = defaults().economy.passive_income;
    cheat(
        &mut w,
        &format!("set economy.passive_income {}", normal * 3.0),
    );
    let income = |w: &World, p: usize| w.players[p].passive_income_per_sec;
    assert!((income(&w, 0) - normal * 3.0).abs() < 1e-3);
    assert!((income(&w, 1) - normal * 4.8).abs() < 1e-3);
    // Without income, the players are still in the match.
    cheat(&mut w, "set economy.passive_income 0");
    w.step();
    let before = w.players[0].credits;
    w.step();
    assert_eq!(w.players[0].credits, before);
    cheat(&mut w, &format!("set economy.passive_income {normal}"));
    assert_eq!(income(&w, 0), normal);
}

/// Whatever a player sets, nothing may crash or turn into NaN.
#[test]
fn every_variable_can_be_changed_to_its_limits_in_the_middle_of_a_battle() {
    let mut start = World::new_scenario("combat_ui_stress").unwrap();
    start.cheats_allowed = true;
    for player in &mut start.players {
        player.credits = 10_000.0;
    }
    start.fow.explore_all(0);
    start.fow.explore_all(1);
    assert!(start.call_artillery(0, 128.0, 128.0));
    assert!(start.call_smoke(1, 128.0, 128.0));
    for _ in 0..290 {
        start.step();
    }
    for (is_max, ticks) in [(false, 6), (true, 6)] {
        let mut together = start.clone();
        for path in default_paths() {
            let (min, max) = limits(&path);
            let input = format!("set {path} {}", if is_max { max } else { min });
            let mut alone = start.clone();
            cheat(&mut alone, &input);
            cheat(&mut together, &input);
            for w in [&mut alone, &mut together] {
                for _ in 0..ticks {
                    w.step();
                }
                for i in 0..w.units.len() {
                    let u = &w.units;
                    let sum = u.pos_x[i] + u.pos_z[i] + u.hp[i] + u.hull_heading[i];
                    assert!(sum.is_finite(), "{input}");
                }
                assert!(w.players.iter().all(|p| p.credits.is_finite()), "{input}");
            }
        }
    }
}
