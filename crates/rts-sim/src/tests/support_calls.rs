//! Artillery and smoke barrages.

use super::support::*;
use crate::types::UNIT_FLAG_FORTIFIED;
use crate::vars::ticks;
use crate::*;

#[test]
fn artillery_call_validation_fow_flare_scatter_damage_suppression_and_checkpoint() {
    use crate::abi::{
        FX_END_X, FX_END_Y, FX_END_Z, FX_EVENT_STRIDE_WORDS, FX_META_PACKED, FX_POS_X, FX_POS_Z,
        FX_SCALE_OR_AGE, HUD_FX_EVENT_COUNT, HUD_SMOKE_CLOUD_COUNT, HUD_SMOKE_COOLDOWN_SEC,
    };

    let mut w = new_open_arena();
    w.players[0].credits = defaults().artillery.cost - 50.0;
    w.players[1].credits = 5000.0;
    // Put a Team 0 scout at (100, 128) -> (100, 128) is Visible, (200, 200) is Unexplored
    w.spawn_match_unit(UnitKind::Infantry, 0, 0, 100.0, 128.0, 0.0);
    w.refresh_spatial_and_fow();

    // 1. Rejects insufficient credits (< artillery.cost)
    assert!(!w.call_artillery(0, 100.0, 128.0));
    w.players[0].credits = 4500.0;

    // 2. Strictly rejects Unexplored (FoW == 0)
    assert_eq!(w.fow.state_at(0, 200.0, 200.0), FowState::Unexplored);
    assert!(!w.call_artillery(0, 200.0, 200.0));
    assert!((w.players[0].credits - 4500.0).abs() < 1e-3);

    // 3. Call on Visible target (112, 128) -> succeeds, deducts $1,000, sets 60s cooldown, emits flare
    assert_eq!(w.fow.state_at(0, 112.0, 128.0), FowState::Visible);
    // Place entrenched enemy Infantry, enemy Factory, and far Infantry in suppression zone
    let enemy_fort =
        w.spawn_match_unit(UnitKind::Infantry, 1, 1, 112.0, 128.0, std::f32::consts::PI);
    let efi = w.units.index_of(enemy_fort).unwrap();
    w.units.flags[efi] |= UNIT_FLAG_FORTIFIED;
    let enemy_far =
        w.spawn_match_unit(UnitKind::Infantry, 1, 1, 119.0, 128.0, std::f32::consts::PI);
    let enemy_fac = w.spawn_match_building(BuildingKind::Factory, 1, 1, 112.0, 134.0, 1.0);
    w.refresh_spatial_and_fow();

    let call_tick = w.tick;
    assert!(w.call_artillery(0, 112.0, 128.0));
    assert!((w.players[0].credits - (4500.0 - defaults().artillery.cost)).abs() < 1e-3);
    assert!((w.players[0].artillery_cooldown_sec - defaults().artillery.cooldown).abs() < 1e-3);
    // Rejects second call while on cooldown
    assert!(!w.call_artillery(0, 112.0, 128.0));

    // Check ABI v2 PlayerHudBuffer words 16..19 & FX_KIND_ARTILLERY_FLARE visibility for BOTH teams!
    let mut snap = RenderSnapshotBuffer::new(256, 64, 64, 128);
    w.local_player_id = 0;
    w.local_team_id = 0;
    snap.write_from_world(&w, 1.0);
    assert_eq!(snap.hud.len(), PLAYER_HUD_WORDS);
    assert_eq!(PLAYER_HUD_WORDS, 20);
    assert!(
        (f32::from_bits(snap.hud[HUD_ARTILLERY_COOLDOWN_SEC]) - defaults().artillery.cooldown)
            .abs()
            < 1e-3
    );
    assert_eq!(
        snap.hud[HUD_ARTILLERY_COST],
        defaults().artillery.cost as u32
    );
    assert!((f32::from_bits(snap.hud[HUD_SMOKE_COOLDOWN_SEC]) - 0.0).abs() < 1e-6);
    assert_eq!(snap.hud[HUD_SMOKE_CLOUD_COUNT], 0);
    assert!(snap.hud[HUD_FX_EVENT_COUNT] >= 1);
    let meta = snap.fx_events[FX_META_PACKED];
    assert_eq!((meta & 0xFF) as u8, FX_KIND_ARTILLERY_FLARE);
    assert_eq!(((meta >> 8) & 0xFF) as u8, 0); // sub_kind = 0 (Artillery)
    assert_eq!(((meta >> 16) & 0xFF) as u8, 0); // team 0
    assert_eq!(((meta >> 24) & 0xFF) as u8, 0); // player 0
    assert!((f32::from_bits(snap.fx_events[FX_POS_X]) - 112.0).abs() < 1e-3);
    assert!((f32::from_bits(snap.fx_events[FX_POS_Z]) - 128.0).abs() < 1e-3);
    assert!(
        (f32::from_bits(snap.fx_events[FX_END_X]) - defaults().artillery.scatter_visible).abs()
            < 1e-3
    );
    assert!((f32::from_bits(snap.fx_events[FX_END_Y]) - defaults().artillery.delay).abs() < 1e-3);
    assert!((f32::from_bits(snap.fx_events[FX_END_Z]) - 1.0).abs() < 1e-3);
    assert!(
        (f32::from_bits(snap.fx_events[FX_SCALE_OR_AGE]) - defaults().artillery.delay).abs() < 1e-3
    );

    // Team 1 also has live vision at (112, 128) -> MUST see the warning flare too!
    w.local_player_id = 1;
    w.local_team_id = 1;
    snap.write_from_world(&w, 1.0);
    assert!(
        (0..snap.hud[HUD_FX_EVENT_COUNT] as usize).any(|k| {
            (snap.fx_events[k * FX_EVENT_STRIDE_WORDS + FX_META_PACKED] & 0xFF) as u8
                == FX_KIND_ARTILLERY_FLARE
        }),
        "Enemy team with live vision MUST see FX_KIND_ARTILLERY_FLARE"
    );
    w.local_player_id = 0;
    w.local_team_id = 0;

    // 4. Checkpoint roundtrip mid-warning preserves pending_artillery & cooldown bit-for-bit!
    for _ in 0..40 {
        w.step();
    }
    let cp = w.to_checkpoint_bytes().expect("serialize checkpoint");
    let mut w2 = World::from_checkpoint_bytes(&cp).expect("restore checkpoint");
    assert_eq!(w2.pending_artillery.len(), 1);
    assert!(
        (w2.players[0].artillery_cooldown_sec - w.players[0].artillery_cooldown_sec).abs() < 1e-5
    );

    // Step remaining warning + full 6-shell barrage and verify exact 15.0s (300-tick) first impact!
    let mut impact_ticks: Vec<u32> = Vec::new();
    let mut first_spawn_tick: Option<u32> = None;
    let mut max_dist_from_target = 0.0_f32;
    let mut saw_supp = false;
    let mut prev_proj_n = 0usize;
    for _ in 0..340 {
        w2.step();
        if w2.projectiles.len() > prev_proj_n {
            for pi in 0..w2.projectiles.len() {
                if w2.projectiles.kind[pi] == ProjectileKind::ArtilleryShell as u8 {
                    if first_spawn_tick.is_none() {
                        first_spawn_tick = Some(w2.tick);
                    }
                    assert!(w2.projectiles.pos_y[pi] <= 70.0);
                }
            }
        }
        prev_proj_n = w2.projectiles.len();
        if let Some(ei) = w2.units.index_of(enemy_far) {
            if w2.units.suppression[ei] > 0.1 {
                saw_supp = true;
            }
        }
        for imp in &w2.fx.impacts {
            if imp.kind == ProjectileKind::ArtilleryShell {
                impact_ticks.push(w2.tick);
                assert!((imp.radius - defaults().artillery.splash_radius).abs() < 1e-3);
                let d = (imp.pos[0] - 112.0).hypot(imp.pos[2] - 128.0);
                max_dist_from_target = max_dist_from_target.max(d);
            }
        }
    }
    assert_eq!(defaults().artillery.shells, 6);
    assert_eq!(
        impact_ticks.len(),
        defaults().artillery.shells as usize,
        "All 6 Artillery shells must land and emit ImpactExplosion"
    );
    let arty_delay_ticks = ticks(defaults().artillery.delay) as u32;
    let arty_spawn_ticks = ticks(defaults().artillery.delay - ARTILLERY_FLIGHT_SEC) as u32 + 1;
    assert_eq!(
        first_spawn_tick,
        Some(call_tick + arty_spawn_ticks),
        "1st Artillery shell must spawn right after pre-spawn wait"
    );
    assert_eq!(
        impact_ticks[0],
        call_tick + arty_delay_ticks,
        "1st Artillery shell must impact at exact artillery.delay"
    );
    for pair in impact_ticks.windows(2) {
        assert_eq!(
            pair[1] - pair[0],
            ticks(defaults().artillery.shell_interval) as u32,
            "Consecutive Artillery impacts must be spaced by 10 ticks (0.5s)"
        );
    }
    assert!(
        max_dist_from_target <= defaults().artillery.scatter_visible + 2.25 + 0.05,
        "Visible artillery shells must stay within bias(2.25)+scatter(11.25), max={max_dist_from_target:.2}"
    );
    assert!(
        saw_supp,
        "Artillery shells must inflict heavy suppression across 8-tile radius"
    );
    let fac_hp = w2
        .buildings
        .index_of(enemy_fac)
        .map_or(0.0, |bi| w2.buildings.hp[bi]);
    let fort_damaged_or_dead = w2
        .units
        .index_of(enemy_fort)
        .is_none_or(|ui| w2.units.hp[ui] < UnitKind::Infantry.max_hp());
    assert!(
        fac_hp < BuildingKind::Factory.max_hp() || fort_damaged_or_dead,
        "Visible artillery barrage must damage targets in impact zone (fac_hp={fac_hp:.1})"
    );

    // 5. Shroud target: move scout away so tile becomes Shroud (1), verify +50% wide scatter & enemy hidden flare!
    let mut ws = new_open_arena();
    ws.players[0].credits = 5000.0;
    let scout = ws.spawn_match_unit(UnitKind::Infantry, 0, 0, 150.0, 150.0, 0.0);
    ws.refresh_spatial_and_fow();
    assert_eq!(ws.fow.state_at(0, 150.0, 150.0), FowState::Visible);
    // Relocate scout far away so (150, 150) drops to Shroud (1)
    let si = ws.units.index_of(scout).unwrap();
    ws.units.pos_x[si] = 40.0;
    ws.units.pos_z[si] = 40.0;
    ws.refresh_spatial_and_fow();
    assert_eq!(ws.fow.state_at(0, 150.0, 150.0), FowState::Shroud);
    assert_eq!(ws.fow.state_at(1, 150.0, 150.0), FowState::Unexplored);

    assert!(ws.call_artillery(0, 150.0, 150.0));
    let strike = &ws.pending_artillery[0];
    assert!(!strike.was_visible);
    let bias = (strike.aim_center_x - 150.0).hypot(strike.aim_center_z - 150.0);
    assert!(
        (8.9..=18.1).contains(&bias),
        "Shroud aim bias (+50%) must be in 9.0..18.0 tiles, got {bias:.2}"
    );
    // Team 1 has NO vision at (150, 150) -> MUST NOT see the warning flare!
    ws.local_player_id = 1;
    ws.local_team_id = 1;
    snap.write_from_world(&ws, 1.0);
    let enemy_sees_flare = (0..snap.hud[HUD_FX_EVENT_COUNT] as usize).any(|k| {
        (snap.fx_events[k * FX_EVENT_STRIDE_WORDS + FX_META_PACKED] & 0xFF) as u8
            == FX_KIND_ARTILLERY_FLARE
    });
    assert!(
        !enemy_sees_flare,
        "Enemy without live vision must NOT see FX_KIND_ARTILLERY_FLARE"
    );
    // Calling team (Team 0) sees Shroud flare unconditionally with end_x=27.0, end_z=0.0!
    ws.local_player_id = 0;
    ws.local_team_id = 0;
    snap.write_from_world(&ws, 1.0);
    assert!(
        (f32::from_bits(snap.fx_events[FX_END_X]) - defaults().artillery.scatter_shroud).abs()
            < 1e-3
    );
    assert!((f32::from_bits(snap.fx_events[FX_END_Z]) - 0.0).abs() < 1e-3);

    // 6. Direct full friendly-fire & 0.75x vs fortified Infantry check on single ArtilleryShell impact
    let mut wf = new_open_arena();
    let ally_fort = wf.spawn_match_unit(UnitKind::Infantry, 0, 0, 120.0, 120.0, 0.0);
    let afi = wf.units.index_of(ally_fort).unwrap();
    wf.units.flags[afi] |= UNIT_FLAG_FORTIFIED;
    wf.units.hp[afi] = 300.0;
    wf.units.max_hp[afi] = 300.0;
    let edge_tank = wf.spawn_match_unit(
        UnitKind::Tank,
        1,
        1,
        127.99 + UnitKind::Tank.radius(),
        120.0,
        0.0,
    ); // hull just inside the 8.0 edge
    wf.refresh_spatial_and_fow();
    wf.projectiles.spawn_ordnance(ProjectileSpawn {
        x: 120.0,
        y: 2.0,
        z: 120.0,
        vx: 0.0,
        vy: -60.0,
        vz: 0.0,
        kind: ProjectileKind::ArtilleryShell,
        team: 0,
        owner: 0,
        source_id: 0,
        damage: defaults().artillery.damage,
        splash_radius: defaults().artillery.splash_radius,
        siege_mult: 1.0,
        hits_air: false,
        max_age_sec: 1.0,
    });
    wf.step();
    // Friendly fortified infantry at core took 260.0 * 0.75 = 195.0 damage (full FF + 0.75x vs fortified!)
    let afi2 = wf.units.index_of(ally_fort).unwrap();
    let took = 300.0 - wf.units.hp[afi2];
    assert!(
        (took - 195.0).abs() < 2.0,
        "Artillery core hit vs friendly fortified infantry should deal ~195.0 (0.75x), took {took:.2}"
    );
    assert!(wf.counters.friendly_fire_hits >= 1);
    // Tank at exact 8-tile splash edge took 30% falloff = 260 * 0.30 = 78.0
    let eti = wf.units.index_of(edge_tank).unwrap();
    let edge_took = 550.0 - wf.units.hp[eti];
    assert!(
        (edge_took - 78.0).abs() < 3.0,
        "Artillery 8-tile splash edge should deal 30% (~78.0), took {edge_took:.2}"
    );
}

#[test]
fn smoke_barrage_cost_cooldown_fow_scatter_timing_zero_damage_duration_and_cap() {
    use crate::abi::{
        FX_END_X, FX_END_Y, FX_END_Z, FX_META_PACKED, FX_SCALE_OR_AGE, HUD_FX_EVENT_COUNT,
        HUD_SMOKE_CLOUD_COUNT, HUD_SMOKE_COOLDOWN_SEC, SMOKE_CLOUD_STRIDE_WORDS, SMOKE_POS_X,
        SMOKE_POS_Z, SMOKE_RADIUS, SMOKE_REMAINING_SEC,
    };

    let mut w = new_open_arena();
    w.players[0].credits = defaults().smoke.cost - 50.0;
    let scout = w.spawn_match_unit(UnitKind::Infantry, 0, 0, 100.0, 128.0, 0.0);
    let victim_inf =
        w.spawn_match_unit(UnitKind::Infantry, 1, 1, 112.0, 128.0, std::f32::consts::PI);
    let victim_fac = w.spawn_match_building(BuildingKind::Factory, 1, 1, 112.0, 134.0, 1.0);
    // Set HoldFire on scout & victim so they don't shoot each other while we verify 0 smoke damage!
    let si = w.units.index_of(scout).unwrap();
    w.units.flags[si] |= UNIT_FLAG_HOLD_FIRE;
    let vi = w.units.index_of(victim_inf).unwrap();
    w.units.flags[vi] |= UNIT_FLAG_HOLD_FIRE;
    w.refresh_spatial_and_fow();

    // 1. Rejects insufficient credits (< $500)
    assert!(!w.call_smoke(0, 112.0, 128.0));
    w.players[0].credits = 1500.0;

    // 2. Strictly rejects Unexplored (FoW == 0)
    assert_eq!(w.fow.state_at(0, 210.0, 210.0), FowState::Unexplored);
    assert!(!w.call_smoke(0, 210.0, 210.0));
    assert!((w.players[0].credits - 1500.0).abs() < 1e-3);

    // 3. Call smoke on Visible target (112, 128) -> deducts smoke.cost, sets smoke.cooldown, emits sub_kind=1 flare
    let call_tick = w.tick;
    assert!(w.call_smoke(0, 112.0, 128.0));
    assert!((w.players[0].credits - (1500.0 - defaults().smoke.cost)).abs() < 1e-3);
    assert!((w.players[0].smoke_cooldown_sec - defaults().smoke.cooldown).abs() < 1e-3);
    // Rejects second smoke call while on cooldown
    assert!(!w.call_smoke(0, 112.0, 128.0));

    // Verify ABI HUD words 18..19 and flare sub_kind=1, end_y=smoke.delay
    let mut snap = RenderSnapshotBuffer::new(256, 64, 64, 128);
    w.local_player_id = 0;
    w.local_team_id = 0;
    snap.write_from_world(&w, 1.0);
    assert!(
        (f32::from_bits(snap.hud[HUD_SMOKE_COOLDOWN_SEC]) - defaults().smoke.cooldown).abs() < 1e-3
    );
    assert_eq!(snap.hud[HUD_SMOKE_CLOUD_COUNT], 0);
    assert!(snap.hud[HUD_FX_EVENT_COUNT] >= 1);
    let meta = snap.fx_events[FX_META_PACKED];
    assert_eq!((meta & 0xFF) as u8, FX_KIND_ARTILLERY_FLARE);
    assert_eq!(((meta >> 8) & 0xFF) as u8, 1); // sub_kind = 1 (Smoke)
    assert!(
        (f32::from_bits(snap.fx_events[FX_END_X]) - defaults().smoke.scatter_visible).abs() < 1e-3
    );
    assert!((f32::from_bits(snap.fx_events[FX_END_Y]) - defaults().smoke.delay).abs() < 1e-3);
    assert!((f32::from_bits(snap.fx_events[FX_END_Z]) - 1.0).abs() < 1e-3);
    assert!(
        (f32::from_bits(snap.fx_events[FX_SCALE_OR_AGE]) - defaults().smoke.delay).abs() < 1e-3
    );

    // 4. Step through 6.0s first impact + 4 smoke shells every 0.5s
    let mut impact_ticks = Vec::new();
    let mut first_spawn_tick = None;
    let mut max_dist = 0.0_f32;
    for _ in 0..170 {
        w.step();
        for pi in 0..w.projectiles.len() {
            if w.projectiles.kind[pi] == ProjectileKind::SmokeShell as u8
                && first_spawn_tick.is_none()
            {
                first_spawn_tick = Some(w.tick);
            }
        }
        for imp in &w.fx.impacts {
            if imp.kind == ProjectileKind::SmokeShell {
                impact_ticks.push(w.tick);
                assert!((imp.radius - defaults().smoke.cloud_radius).abs() < 1e-3);
                assert!(!imp.is_building_collapse);
                max_dist = max_dist.max((imp.pos[0] - 112.0).hypot(imp.pos[2] - 128.0));
            }
        }
    }
    assert_eq!(impact_ticks.len(), defaults().smoke.shells as usize);
    let smoke_delay_ticks = ticks(defaults().smoke.delay) as u32;
    let smoke_spawn_ticks = ticks(defaults().smoke.delay - ARTILLERY_FLIGHT_SEC) as u32 + 1;
    assert_eq!(
        first_spawn_tick,
        Some(call_tick + smoke_spawn_ticks),
        "1st smoke shell spawns right after pre-spawn wait"
    );
    assert_eq!(
        impact_ticks[0],
        call_tick + smoke_delay_ticks,
        "1st smoke shell impacts at exact smoke.delay"
    );
    for pair in impact_ticks.windows(2) {
        assert_eq!(
            pair[1] - pair[0],
            ticks(defaults().smoke.shell_interval) as u32
        );
    }
    assert!(
        max_dist <= defaults().smoke.scatter_visible + 2.25 + 0.05,
        "Visible smoke scatter must stay within bounds, got {max_dist:.2}"
    );
    assert_eq!(w.active_smoke_clouds().len(), 4);

    // Verify 0 damage and 0 suppression to units & buildings!
    let vi2 = w.units.index_of(victim_inf).unwrap();
    assert!((w.units.hp[vi2] - UnitKind::Infantry.max_hp()).abs() < 1e-3);
    assert!(w.units.suppression[vi2] < 1e-3);
    let fi2 = w.buildings.index_of(victim_fac).unwrap();
    assert!((w.buildings.hp[fi2] - BuildingKind::Factory.max_hp()).abs() < 1e-3);

    // Verify live smoke buffer ABI & checkpoint serialization roundtrip
    snap.write_from_world(&w, 1.0);
    assert_eq!(snap.hud[HUD_SMOKE_CLOUD_COUNT], 4);
    for (c, cloud) in w.smoke_clouds.iter().enumerate().take(4) {
        let base = c * SMOKE_CLOUD_STRIDE_WORDS;
        assert!((f32::from_bits(snap.smoke_clouds[base + SMOKE_POS_X]) - cloud.x).abs() < 1e-4);
        assert!((f32::from_bits(snap.smoke_clouds[base + SMOKE_POS_Z]) - cloud.z).abs() < 1e-4);
        assert!(
            (f32::from_bits(snap.smoke_clouds[base + SMOKE_RADIUS])
                - defaults().smoke.cloud_radius)
                .abs()
                < 1e-4
        );
        assert!(
            (f32::from_bits(snap.smoke_clouds[base + SMOKE_REMAINING_SEC]) - cloud.remaining_sec)
                .abs()
                < 1e-4
        );
    }

    let cp = w.to_checkpoint_bytes().expect("checkpoint smoke world");
    let mut w_cp = World::from_checkpoint_bytes(&cp).expect("restore smoke world");
    assert_eq!(w_cp.smoke_clouds.len(), 4);
    assert!((w_cp.players[0].smoke_cooldown_sec - w.players[0].smoke_cooldown_sec).abs() < 1e-4);

    // Step past 25.0s cloud lifetime -> all 4 clouds expire cleanly!
    for _ in 0..520 {
        w_cp.step();
    }
    assert!(
        w_cp.smoke_clouds.is_empty(),
        "All smoke clouds must expire after 25s"
    );

    // 5. Shroud smoke call: identical Shroud bias (9.0..18.0) & scatter (27.0)
    let mut ws = new_open_arena();
    ws.players[0].credits = 2000.0;
    let sc = ws.spawn_match_unit(UnitKind::Infantry, 0, 0, 150.0, 150.0, 0.0);
    ws.refresh_spatial_and_fow();
    let sci = ws.units.index_of(sc).unwrap();
    ws.units.pos_x[sci] = 40.0;
    ws.units.pos_z[sci] = 40.0;
    ws.refresh_spatial_and_fow();
    assert_eq!(ws.fow.state_at(0, 150.0, 150.0), FowState::Shroud);
    assert!(ws.call_smoke(0, 150.0, 150.0));
    let st = &ws.pending_artillery[0];
    assert!(st.is_smoke && !st.was_visible);
    let bias = (st.aim_center_x - 150.0).hypot(st.aim_center_z - 150.0);
    assert!(
        (8.9..=18.1).contains(&bias),
        "Smoke Shroud bias expected 9..18, got {bias:.2}"
    );

    // 6. Cap at MAX_SMOKE_CLOUDS (64) evicting oldest cleanly
    let mut wc = new_open_arena();
    for k in 0..MAX_SMOKE_CLOUDS {
        wc.smoke_clouds.push(SmokeCloud {
            x: 80.0 + (k as f32),
            z: 120.0,
            radius: defaults().smoke.cloud_radius,
            remaining_sec: 5.0 + (k as f32) * 0.2,
            max_duration_sec: defaults().smoke.cloud_time,
        });
    }
    wc.projectiles.spawn_ordnance(ProjectileSpawn {
        x: 150.0,
        y: 1.5,
        z: 150.0,
        vx: 0.0,
        vy: -60.0,
        vz: 0.0,
        kind: ProjectileKind::SmokeShell,
        team: 0,
        owner: 0,
        source_id: 0,
        damage: 0.0,
        splash_radius: defaults().smoke.cloud_radius,
        siege_mult: 1.0,
        hits_air: false,
        max_age_sec: 1.0,
    });
    wc.step();
    assert_eq!(wc.smoke_clouds.len(), MAX_SMOKE_CLOUDS);
    // Oldest cloud (x = 80.0, remaining_sec = 5.0) was evicted; newest cloud at (150, 150) is present!
    assert!(!wc.smoke_clouds.iter().any(|c| (c.x - 80.0).abs() < 0.1));
    assert!(wc
        .smoke_clouds
        .iter()
        .any(|c| (c.x - 150.0).abs() < 0.5 && (c.z - 150.0).abs() < 0.5));
}
