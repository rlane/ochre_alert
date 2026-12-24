//! Sight, fog of war and smoke.

use super::support::*;
use crate::types::UNIT_FLAG_FORTIFIED;
use crate::*;

// -----------------------------------------------------------------------
// Pre-Upgrade Simulation Requirements (#187)
// -----------------------------------------------------------------------

#[test]
fn sight_radii_hierarchy_and_tank_sight_shorter_than_cannon_range() {
    let eng = UnitKind::Engineer.vision_radius();
    let inf = UnitKind::Infantry.vision_radius();
    let tank = UnitKind::Tank.vision_radius();
    let heli = UnitKind::Helicopter.vision_radius();

    assert!(
        heli > tank,
        "Helicopter sight ({heli}) must exceed Tank ({tank})"
    );
    assert!(
        tank > inf,
        "Tank sight ({tank}) must exceed Infantry ({inf})"
    );
    assert!(
        inf > eng,
        "Infantry sight ({inf}) must exceed Engineer ({eng})"
    );
    assert!(
        (eng - inf * 0.8).abs() < 1e-5,
        "Engineer sight ({eng}) must be exactly 80% of Infantry ({inf})"
    );
    assert!(
        tank < defaults().weapons.tank_cannon.range,
        "Tank sight ({tank}) must be strictly shorter than Tank cannon range"
    );
}

#[test]
fn smoke_fow_los_blocking_close_vision_combat_rules_and_expiration_restore() {
    use crate::combat::acquire_and_plan_fire_detailed;

    // (a) Unit behind smoke cloud is hidden in FoW
    let mut w = new_open_arena();
    let obs = w.spawn_match_unit(UnitKind::Infantry, 0, 0, 90.0, 128.0, 0.0);
    let behind = w.spawn_match_unit(UnitKind::Infantry, 1, 1, 110.0, 128.0, std::f32::consts::PI);
    w.refresh_spatial_and_fow();
    let bi = w.units.index_of(behind).unwrap();
    assert_eq!(w.fow.state_at(0, 110.0, 128.0), FowState::Visible);
    assert!(
        w.is_unit_visible_to_team(bi, 0),
        "Without smoke, unit 20 tiles away is visible"
    );

    // Place a 7-tile smoke cloud directly between obs (90, 128) and behind (110, 128)
    w.smoke_clouds.push(SmokeCloud {
        x: 100.0,
        z: 128.0,
        radius: defaults().smoke.cloud_radius,
        remaining_sec: defaults().smoke.cloud_time,
        max_duration_sec: defaults().smoke.cloud_time,
    });
    w.refresh_spatial_and_fow();
    assert_ne!(
        w.fow.state_at(0, 110.0, 128.0),
        FowState::Visible,
        "(a) Tile behind smoke cloud must be blocked in FoW"
    );
    assert!(
        !w.is_unit_visible_to_team(bi, 0),
        "(a) Unit behind smoke cloud must be hidden from observer team"
    );
    // Side tile NOT behind smoke remains visible
    assert_eq!(
        w.fow.state_at(0, 90.0, 144.0),
        FowState::Visible,
        "(a) Unobstructed flank tile remains visible"
    );
    let oi = w.units.index_of(obs).unwrap();
    assert!(
        acquire_and_plan_fire_detailed(
            defaults(),
            oi,
            w.tick,
            &w.units,
            &w.buildings,
            &w.spatial,
            &w.fow,
            Some(&w.terrain),
            &w.smoke_clouds,
            0,
        )
        .is_none(),
        "(a) Observer cannot auto-acquire enemy behind smoke"
    );

    // (b) Unit inside smoke only reveals <= 3.5 tiles
    let mut wb = new_open_arena();
    let _in_smoke = wb.spawn_match_unit(UnitKind::Infantry, 0, 0, 120.0, 120.0, 0.0);
    wb.smoke_clouds.push(SmokeCloud {
        x: 120.0,
        z: 120.0,
        radius: defaults().smoke.cloud_radius,
        remaining_sec: defaults().smoke.cloud_time,
        max_duration_sec: defaults().smoke.cloud_time,
    });
    wb.refresh_spatial_and_fow();
    assert_eq!(wb.fow.state_at(0, 120.0, 120.0), FowState::Visible);
    assert_eq!(wb.fow.state_at(0, 122.5, 120.0), FowState::Visible);
    assert_ne!(
        wb.fow.state_at(0, 126.0, 120.0),
        FowState::Visible,
        "(b) Unit inside smoke must NOT reveal tiles > 3.5 tiles away"
    );
    assert_ne!(
        wb.fow.state_at(0, 132.0, 120.0),
        FowState::Visible,
        "(b) Unit inside smoke must NOT reveal tiles outside smoke > 3.5 tiles away"
    );

    // (c) Enemy outside smoke cannot see/shoot unit inside smoke from > 3.5 tiles
    //     (even if a friendly scout IS within <= 3.5 tiles AND even with forced AttackEntity!)
    let mut wc = new_open_arena();
    let tank_far = wc.spawn_match_unit(UnitKind::Tank, 0, 0, 108.0, 120.0, 0.0); // 12 tiles away
    let enemy_in_smoke =
        wc.spawn_match_unit(UnitKind::Infantry, 1, 1, 120.0, 120.0, std::f32::consts::PI);
    wc.smoke_clouds.push(SmokeCloud {
        x: 120.0,
        z: 120.0,
        radius: defaults().smoke.cloud_radius,
        remaining_sec: defaults().smoke.cloud_time,
        max_duration_sec: defaults().smoke.cloud_time,
    });
    wc.refresh_spatial_and_fow();
    let eisi = wc.units.index_of(enemy_in_smoke).unwrap();
    let tfi = wc.units.index_of(tank_far).unwrap();
    assert!(
        !wc.is_unit_visible_to_team(eisi, 0),
        "(c) Enemy inside smoke must be hidden from Tank 12 tiles away"
    );
    assert!(
        acquire_and_plan_fire_detailed(
            defaults(),
            tfi,
            wc.tick,
            &wc.units,
            &wc.buildings,
            &wc.spatial,
            &wc.fow,
            Some(&wc.terrain),
            &wc.smoke_clouds,
            enemy_in_smoke,
        )
        .is_none(),
        "(c) Tank 12 tiles away must NOT shoot unit in smoke (even with forced AttackEntity)"
    );
    // Add a friendly scout within 2.5 tiles (<= 3.5) -> Team 0 sees target via scout,
    // scout CAN shoot target, but Tank 12 tiles away STILL CANNOT snipe target inside smoke!
    let close_scout = wc.spawn_match_unit(UnitKind::Infantry, 0, 0, 117.5, 120.0, 0.0);
    wc.refresh_spatial_and_fow();
    let eisi = wc.units.index_of(enemy_in_smoke).unwrap();
    let tfi = wc.units.index_of(tank_far).unwrap();
    let csi = wc.units.index_of(close_scout).unwrap();
    assert!(
        wc.is_unit_visible_to_team(eisi, 0),
        "(e) Friendly scout within 2.5 tiles (<= 3.5) CAN see enemy in smoke"
    );
    assert!(
        acquire_and_plan_fire_detailed(
            defaults(),
            csi,
            wc.tick,
            &wc.units,
            &wc.buildings,
            &wc.spatial,
            &wc.fow,
            Some(&wc.terrain),
            &wc.smoke_clouds,
            0,
        )
        .is_some(),
        "(e) Scout within <= 3.5 tiles CAN engage enemy in smoke"
    );
    assert!(
        acquire_and_plan_fire_detailed(
            defaults(),
            tfi,
            wc.tick,
            &wc.units,
            &wc.buildings,
            &wc.spatial,
            &wc.fow,
            Some(&wc.terrain),
            &wc.smoke_clouds,
            enemy_in_smoke,
        )
        .is_none(),
        "(c) Tank 12 tiles away STILL cannot snipe enemy in smoke even when scout is close!"
    );

    // (d) Unit inside smoke cannot shoot enemy > 3.5 tiles away even if teammate outside smoke spots them!
    let mut wd = new_open_arena();
    let smoker_tank = wd.spawn_match_unit(UnitKind::Tank, 0, 0, 120.0, 120.0, 0.0);
    let _spotter = wd.spawn_match_unit(UnitKind::Infantry, 0, 0, 132.0, 130.0, 0.0);
    let distant_enemy =
        wd.spawn_match_unit(UnitKind::Tank, 1, 1, 132.0, 120.0, std::f32::consts::PI); // 12 tiles away
    wd.smoke_clouds.push(SmokeCloud {
        x: 120.0,
        z: 120.0,
        radius: defaults().smoke.cloud_radius,
        remaining_sec: defaults().smoke.cloud_time,
        max_duration_sec: defaults().smoke.cloud_time,
    });
    wd.refresh_spatial_and_fow();
    let dei = wd.units.index_of(distant_enemy).unwrap();
    let sti = wd.units.index_of(smoker_tank).unwrap();
    assert!(
        wd.is_unit_visible_to_team(dei, 0),
        "Teammate spotter outside smoke sees distant enemy"
    );
    assert!(
        acquire_and_plan_fire_detailed(
defaults(),
            sti,
            wd.tick,
            &wd.units,
            &wd.buildings,
            &wd.spatial,
            &wd.fow,
            Some(&wd.terrain),
            &wd.smoke_clouds,
            0,
        )
        .is_none(),
        "(d) Unit inside smoke must NOT auto-acquire enemy 12 tiles away even if teammate spots them"
    );
    assert!(
        acquire_and_plan_fire_detailed(
            defaults(),
            sti,
            wd.tick,
            &wd.units,
            &wd.buildings,
            &wd.spatial,
            &wd.fow,
            Some(&wd.terrain),
            &wd.smoke_clouds,
            distant_enemy,
        )
        .is_none(),
        "(d) Unit inside smoke must NOT fire at forced enemy 12 tiles away"
    );

    // (e) Enemy walking within <= 3.5 tiles of unit inside smoke CAN be engaged by unit inside smoke!
    let close_enemy =
        wd.spawn_match_unit(UnitKind::Infantry, 1, 1, 123.0, 120.0, std::f32::consts::PI); // 3.0 tiles away
    let cei_init = wd.units.index_of(close_enemy).unwrap();
    // Fortify close_enemy so its AT Bazooka can immediately engage the Tank inside smoke (no 3s unfortified wait)
    wd.units.flags[cei_init] |= UNIT_FLAG_FORTIFIED;
    wd.refresh_spatial_and_fow();
    let sti = wd.units.index_of(smoker_tank).unwrap();
    let cei = wd.units.index_of(close_enemy).unwrap();
    assert!(
        acquire_and_plan_fire_detailed(
            defaults(),
            sti,
            wd.tick,
            &wd.units,
            &wd.buildings,
            &wd.spatial,
            &wd.fow,
            Some(&wd.terrain),
            &wd.smoke_clouds,
            0,
        )
        .is_some(),
        "(e) Unit inside smoke CAN engage enemy 3.0 tiles (<= 3.5) away"
    );
    assert!(
        acquire_and_plan_fire_detailed(
            defaults(),
            cei,
            wd.tick,
            &wd.units,
            &wd.buildings,
            &wd.spatial,
            &wd.fow,
            Some(&wd.terrain),
            &wd.smoke_clouds,
            0,
        )
        .is_some(),
        "(e) Enemy 3.0 tiles (<= 3.5) away CAN engage unit inside smoke"
    );

    // (f) Vision & engagement restore cleanly when smoke expires after 25.0s (500 ticks)
    let mut wf = new_open_arena();
    let obs_f = wf.spawn_match_unit(UnitKind::Infantry, 0, 0, 90.0, 128.0, 0.0);
    let tgt_f = wf.spawn_match_unit(UnitKind::Infantry, 1, 1, 108.0, 128.0, std::f32::consts::PI);
    let ofi = wf.units.index_of(obs_f).unwrap();
    let tgi = wf.units.index_of(tgt_f).unwrap();
    wf.units.flags[ofi] |= UNIT_FLAG_HOLD_FIRE;
    wf.units.flags[tgi] |= UNIT_FLAG_HOLD_FIRE;
    wf.smoke_clouds.push(SmokeCloud {
        x: 99.0,
        z: 128.0,
        radius: defaults().smoke.cloud_radius,
        remaining_sec: defaults().smoke.cloud_time,
        max_duration_sec: defaults().smoke.cloud_time,
    });
    wf.refresh_spatial_and_fow();
    assert!(!wf.is_unit_visible_to_team(wf.units.index_of(tgt_f).unwrap(), 0));

    // After 499 ticks (24.95s): smoke is still active -> target still hidden!
    for _ in 0..499 {
        wf.step();
    }
    assert_eq!(wf.smoke_clouds.len(), 1);
    assert!(!wf.is_unit_visible_to_team(wf.units.index_of(tgt_f).unwrap(), 0));

    // On tick 500 (exact 25.00s): smoke expires and vision restores cleanly!
    wf.step();
    assert!(wf.smoke_clouds.is_empty());
    assert_eq!(wf.fow.state_at(0, 108.0, 128.0), FowState::Visible);
    assert!(wf.is_unit_visible_to_team(wf.units.index_of(tgt_f).unwrap(), 0));
}
