//! Binary network protocol, quantization, Fog-of-War filtering, and delta snapshot codec
//! for **Ochre Alert** (`docs/NET_PROTOCOL.md`).

pub mod bug_report;
pub mod client_view;
pub mod codec;
pub mod command;
pub mod delta;
pub mod fow;
pub mod lobby_json;
pub mod messages;
pub mod quant;
pub mod sight;

pub use bug_report::{
    decode_base64, encode_base64, BugReportBundle, BugReportCheat, BugReportCommand,
    BugReportInitialSetup, BugReportSelectionEvent, BugReportSimCommand, BUG_REPORT_FORMAT_ID,
    BUG_REPORT_FORMAT_VERSION,
};

pub use client_view::ClientViewState;
pub use codec::{ProtoError, WireReader, WireWriter};
pub use command::{FortifyMode, HoldFireMode, NetCommand, NET_CMD_FLAG_SHIFT_QUEUE};
pub use delta::{
    pack_unit_wire_flags, pack_unit_wire_flags_for_kind, CameraViewport, ClientDeltaEncoder,
    OmniscientTickView, SIM_UNIT_FLAG_BAZOOKA_MODE, SIM_UNIT_FLAG_SUPPRESSED,
    WIRE_UNIT_FLAG_BAZOOKA_MODE, WIRE_UNIT_FLAG_SUPPRESSED,
};
pub use fow::{
    apply_fow_patch, compute_fow_patch, decode_fow_rle, encode_fow_rle, encode_fow_rle_uniform,
    FowPatchRun,
};
pub use lobby_json::{
    compute_slot_team_id, default_map_size_for_players, is_dev_only_map, map_size_dimensions,
    map_size_from_dims, map_type_to_map_id, normalize_map_size, normalize_map_type,
    normalize_map_type_for_env, ClientLobbyMsg, LobbyHumanInfo, LobbySlotView, LobbySummary,
    ServerLobbyMsg, SlotAssignTarget, SlotOccupant, DEFAULT_AI_DIFFICULTY, DEFAULT_MAP_DIM,
    DEFAULT_MAP_SIZE, DEFAULT_MAP_TYPE, MAX_LOBBY_JSON_BYTES, SUPPORTED_MAP_SIZES,
    SUPPORTED_MAP_TYPES,
};
pub use messages::{
    ArtilleryFlareFxEvent, BazookaLaserFxEvent, BuildingDelta, BuildingQueueState, ClientMessage,
    CreditPopupFxEvent, DeltaSnapshot, ErrorCode, FireBallisticEvent, FullBaselineSnapshot,
    ImpactEvent, MatchEndReason, NoiseFxEvent, PingKind, PlayerEconomyState, PlayerMatchStats,
    PlayerRosterEntry, QuantizedBuilding, QuantizedScrap, QuantizedSmokeCloud, QuantizedUnit,
    ScrapDelta, ServerMessage, ShotFxEvent, TacticalAlertFxEvent, TileRun, UnitDelta,
    BLDG_DIRTY_FLAGS, BLDG_DIRTY_GARRISON, BLDG_DIRTY_HP, BLDG_DIRTY_OWNER_TEAM,
    BLDG_DIRTY_PROGRESS, DEFAULT_TICK_HZ, IMPACT_KIND_BUILDING_COLLAPSE, IMPACT_KIND_UNIT_DEATH,
    MAX_PLAYERS, MAX_SKIRMISH_RECORDING_BYTES, NO_PLAYER, OMNISCIENT_TEAM, PROTOCOL_VERSION,
    SCRAP_DIRTY_FLAGS, SCRAP_DIRTY_VALUE, UNIT_DIRTY_FLAGS, UNIT_DIRTY_HP, UNIT_DIRTY_HULL,
    UNIT_DIRTY_POS_XZ, UNIT_DIRTY_POS_Y, UNIT_DIRTY_ROCKETS, UNIT_DIRTY_TURRET, UNIT_DIRTY_VEL_XZ,
};
pub use quant::{
    dequantize_angle, dequantize_ballistic_vel, dequantize_coord, dequantize_height,
    dequantize_radius, dequantize_ratio, dequantize_scatter_radius, dequantize_smoke_remaining,
    dequantize_vel, quantize_angle, quantize_ballistic_vel, quantize_coord, quantize_height,
    quantize_hp, quantize_radius, quantize_ratio, quantize_scatter_radius,
    quantize_smoke_remaining, quantize_vel, BALLISTIC_VEL_SCALE, COORD_SCALE, UNIT_VEL_SCALE,
};
pub use sight::TeamSight;

#[cfg(test)]
mod tests {
    use super::*;
    use rts_sim::types::MapId;
    use rts_sim::types::{
        BuildingKind, FowState, ProjectileKind, UnitKind, BLDG_FLAG_ALIVE, SCRAP_FLAG_ACTIVE,
        UNIT_FLAG_ALIVE, UNIT_FLAG_GARRISONED, UNIT_FLAG_MOVING, UNIT_FLAG_REVEALED,
        UNIT_FLAG_SELECTED, UNIT_FLAG_STEALTH,
    };

    fn make_unit(id: u32, kind: UnitKind, team: u8, x: f32, z: f32, flags: u32) -> QuantizedUnit {
        QuantizedUnit {
            entity_id: id,
            kind: kind as u8,
            team,
            owner: team,
            pos_x: quantize_coord(x),
            pos_z: quantize_coord(z),
            pos_y: quantize_height(1.5),
            vel_x: quantize_vel(2.0),
            vel_z: quantize_vel(-1.0),
            hull_heading: quantize_angle(0.75),
            turret_heading: quantize_angle(1.25),
            hp: quantize_hp(rts_sim::vars::DefaultStats::max_hp(kind)),
            flags: pack_unit_wire_flags(flags),
            rocket_count: if kind == UnitKind::Helicopter { 8 } else { 0 },
        }
    }

    #[test]
    fn quantization_roundtrip_accuracy() {
        for &val in &[0.0_f32, 0.25, 12.5, 128.75, 255.9, 511.125] {
            let back = dequantize_coord(quantize_coord(val));
            assert!((val - back).abs() <= 0.016, "coord val={val} back={back}");
        }
        for &h in &[-12.5_f32, 0.0, 4.2, 42.75] {
            let back = dequantize_height(quantize_height(h));
            assert!((h - back).abs() <= 0.016, "height h={h} back={back}");
        }
        for &v in &[-10.5_f32, -3.6, 0.0, 5.4, 10.5] {
            let back = dequantize_vel(quantize_vel(v));
            assert!((v - back).abs() <= 0.07, "vel v={v} back={back}");
        }
        for &rad in &[
            0.0_f32,
            0.5,
            std::f32::consts::FRAC_PI_2,
            std::f32::consts::PI,
            5.5,
        ] {
            let back = dequantize_angle(quantize_angle(rad));
            assert!((rad - back).abs() <= 0.025, "angle rad={rad} back={back}");
        }
        for &r in &[0.0_f32, 0.25, 0.5, 0.99, 1.0] {
            let back = dequantize_ratio(quantize_ratio(r));
            assert!((r - back).abs() <= 0.005, "ratio r={r} back={back}");
        }
    }

    #[test]
    fn client_messages_full_roundtrip() {
        let all_cmds = vec![
            NetCommand::Move {
                unit_ids: vec![1, 2, 3],
                x: 45.5,
                z: 99.25,
            },
            NetCommand::FormationMove {
                unit_ids: vec![10, 11],
                x: 120.0,
                z: 80.0,
                facing_rad: 1.5,
                spacing: 2.5,
            },
            NetCommand::AttackEntity {
                unit_ids: vec![4, 5],
                target_entity_id: 999,
            },
            NetCommand::Stop { unit_ids: vec![6] },
            NetCommand::Fortify {
                unit_ids: vec![7, 8],
                mode: FortifyMode::Fortify,
            },
            NetCommand::Fortify {
                unit_ids: vec![7, 8],
                mode: FortifyMode::Unfortify,
            },
            NetCommand::Garrison {
                unit_ids: vec![9],
                building_id: 500,
            },
            NetCommand::Ungarrison { building_id: 500 },
            NetCommand::BuildOrder {
                engineer_id: 1,
                building_kind: BuildingKind::Barracks as u8,
                x: 32.0,
                z: 40.0,
            },
            NetCommand::RepairOrAssist {
                engineer_ids: vec![1, 2],
                building_id: 501,
            },
            NetCommand::CollectScrap {
                engineer_ids: vec![1],
                scrap_id: 800,
                x: 60.0,
                z: 60.0,
            },
            NetCommand::ToggleAutoRepair {
                engineer_ids: vec![1],
                enabled: true,
            },
            NetCommand::ToggleAreaCollect {
                engineer_ids: vec![1],
                enabled: true,
                center_x: 100.0,
                center_z: 100.0,
                radius: 18.0,
            },
            NetCommand::HelipadReload {
                unit_ids: vec![30, 31],
                helipad_id: 502,
            },
            NetCommand::QueueUnit {
                building_id: 500,
                unit_kind: UnitKind::Tank as u8,
                count: 3,
            },
            NetCommand::CancelQueue {
                building_id: 500,
                slot_index: 1,
            },
            NetCommand::CancelBuilding { building_id: 503 },
            NetCommand::SetRally {
                building_id: 500,
                x: 80.0,
                z: 90.0,
                target_entity_id: 0,
            },
            NetCommand::HoldFire {
                unit_ids: vec![7, 8],
                mode: HoldFireMode::Toggle,
            },
            NetCommand::HoldFire {
                unit_ids: vec![7],
                mode: HoldFireMode::Enable,
            },
            NetCommand::HoldFire {
                unit_ids: vec![8],
                mode: HoldFireMode::Disable,
            },
            NetCommand::RepairUnit {
                engineer_ids: vec![10, 11],
                target_unit_id: 42,
            },
            NetCommand::RepairAtBuilding {
                unit_ids: vec![42, 43],
                building_id: 501,
            },
            NetCommand::RepairAtBuilding {
                unit_ids: vec![42],
                building_id: 0,
            },
            NetCommand::EjectDocked { building_id: 501 },
            NetCommand::ArtilleryCall { x: 128.5, z: 96.25 },
            NetCommand::SmokeCall {
                x: 144.25,
                z: 88.75,
            },
        ];

        let mut messages = vec![
            ClientMessage::TeamPing {
                ping_kind: PingKind::ScrapHere,
                x: quantize_coord(128.5),
                z: quantize_coord(64.25),
            },
            ClientMessage::TeamDrawStroke {
                stroke_id: 42,
                points: vec![(100, 200), (300, 400), (500, 600)],
            },
            ClientMessage::CameraInterest {
                min_x: 100,
                min_z: 200,
                max_x: 5000,
                max_z: 6000,
                zoom_level: quantize_coord(48.0),
            },
            ClientMessage::SnapshotAck { ack_tick: 1234 },
            ClientMessage::Ping {
                client_time_ms: 987654321,
            },
            ClientMessage::Pong {
                server_time_ms: 11223344,
            },
            ClientMessage::SetSpectatorView { team_id: 1 },
            ClientMessage::lobby_json(&ClientLobbyMsg::CreateMatch {
                match_name: "River Clash".to_string(),
                max_players: 8,
                commander_name: "IronBadger".to_string(),
                map_seed: Some(4242),
                team_count: Some(2),
                map_type: Some(DEFAULT_MAP_TYPE.to_string()),
                map_size: Some("large".to_string()),
                ai_difficulty: Some(2),
            }),
            ClientMessage::lobby_json(&ClientLobbyMsg::RejoinMatch {
                match_id: 7,
                reconnect_token: "18446744073709551615".to_string(),
                commander_name: Some("IronBadger".to_string()),
            }),
        ];

        for (seq, cmd) in all_cmds.into_iter().enumerate() {
            messages.push(ClientMessage::PlayerCommand {
                client_seq: seq as u32 + 1,
                flags: if seq % 2 == 0 {
                    NET_CMD_FLAG_SHIFT_QUEUE
                } else {
                    0
                },
                command: cmd,
            });
        }

        for msg in &messages {
            let encoded = msg.encode();
            let decoded = ClientMessage::decode(&encoded).expect("client message decode");
            assert_eq!(&decoded, msg);
        }
    }

    #[test]
    fn server_messages_full_roundtrip() {
        let fow_grid = vec![FowState::Unexplored as u8; 64 * 64];
        let baseline = FullBaselineSnapshot {
            tick: 100,
            map_width: 64,
            map_height: 64,
            viewer_team: 0,
            fow_rle: encode_fow_rle(&fow_grid),
            players: vec![PlayerEconomyState {
                player_id: 0,
                team_id: 0,
                credits: 1500,
                income_tenths_per_sec: 100,
                unit_count: 5,
                unit_cap: 50,
                engineer_respawn_ticks: 0,
                building_count: 2,
                alive: true,
            }],
            production_queues: vec![BuildingQueueState {
                building_id: 50,
                progress_q8: 128,
                queue: vec![UnitKind::Infantry as u8, UnitKind::Engineer as u8],
            }],
            units: vec![make_unit(1, UnitKind::Tank, 0, 12.0, 24.0, UNIT_FLAG_ALIVE)],
            buildings: vec![QuantizedBuilding {
                entity_id: 50,
                kind: BuildingKind::Barracks as u8,
                team: 0,
                owner: 0,
                pos_x: quantize_coord(10.0),
                pos_z: quantize_coord(10.0),
                pos_y: quantize_height(1.0),
                hp: 4000,
                build_progress: 255,
                garrison_count: 0,
                flags: BLDG_FLAG_ALIVE,
                footprint_x: 4,
                footprint_z: 4,
                look: 0,
            }],
            scrap: vec![QuantizedScrap {
                entity_id: 90,
                pos_x: quantize_coord(20.0),
                pos_y: quantize_height(0.5),
                pos_z: quantize_coord(20.0),
                rotation: 64,
                credit_value: 200,
                source_kind: UnitKind::Tank as u8,
                flags: SCRAP_FLAG_ACTIVE,
            }],
            flattened_crops: TileRun::cover(&[70, 71, 3]),
        };

        let delta = DeltaSnapshot {
            tick: 101,
            base_tick: 100,
            players: baseline.players.clone(),
            production_queues: baseline.production_queues.clone(),
            fow_patch: vec![FowPatchRun {
                start_idx: 10,
                len: 5,
                state: FowState::Visible as u8,
            }],
            units_created: vec![],
            units_updated: vec![UnitDelta {
                entity_id: 1,
                dirty_mask: UNIT_DIRTY_POS_XZ | UNIT_DIRTY_HULL,
                pos_x: quantize_coord(12.2),
                pos_z: quantize_coord(24.1),
                pos_y: 0,
                vel_x: 0,
                vel_z: 0,
                hull_heading: 90,
                turret_heading: 0,
                hp: 0,
                flags: 0,
                rocket_count: 0,
            }],
            units_destroyed: vec![99],
            buildings_created: vec![],
            buildings_updated: vec![BuildingDelta {
                entity_id: 50,
                dirty_mask: BLDG_DIRTY_HP,
                hp: 3900,
                build_progress: 0,
                garrison_count: 0,
                flags: 0,
                team: 0,
                owner: 0,
            }],
            buildings_destroyed: vec![],
            scrap_created: vec![],
            scrap_updated: vec![ScrapDelta {
                entity_id: 90,
                dirty_mask: SCRAP_DIRTY_FLAGS,
                credit_value: 0,
                flags: 3,
            }],
            scrap_destroyed: vec![],
            shot_fx: vec![ShotFxEvent {
                kind: ProjectileKind::RifleTracer as u8,
                team: 0,
                origin_x: 100,
                origin_y: 64,
                origin_z: 100,
                end_x: 200,
                end_y: 64,
                end_z: 200,
            }],
            ballistics: vec![FireBallisticEvent {
                kind: ProjectileKind::TankShell as u8,
                team: 0,
                origin_x: 100,
                origin_y: 64,
                origin_z: 100,
                vel_x: 1200,
                vel_y: 20,
                vel_z: -500,
            }],
            flattened_crops: TileRun::cover(&[72]),
            impacts: vec![ImpactEvent {
                kind: ProjectileKind::TankShell as u8,
                pos_x: 400,
                pos_y: 64,
                pos_z: 400,
                radius_q8: quantize_radius(2.5),
                flags: 1,
            }],
            credit_popups: vec![CreditPopupFxEvent {
                source: rts_sim::types::CREDIT_SOURCE_SCRAP,
                team: 0,
                player_id: 0,
                pos_x: quantize_coord(40.0),
                pos_y: quantize_height(2.0),
                pos_z: quantize_coord(45.0),
                amount: 325,
            }],
            tactical_alerts: vec![TacticalAlertFxEvent {
                alert_kind: rts_sim::types::ALERT_KIND_DERRICK_CAPTURED,
                team: 0,
                player_id: rts_sim::types::NEUTRAL_ID,
                pos_x: quantize_coord(128.0),
                pos_y: quantize_height(1.5),
                pos_z: quantize_coord(128.0),
            }],
            artillery_flares: vec![
                ArtilleryFlareFxEvent {
                    team: 0,
                    player_id: 0,
                    pos_x: quantize_coord(112.0),
                    pos_y: quantize_height(2.0),
                    pos_z: quantize_coord(128.0),
                    scatter_radius_q4: quantize_scatter_radius(7.5),
                    is_visible: ArtilleryFlareFxEvent::pack_flags(true, false),
                },
                ArtilleryFlareFxEvent {
                    team: 0,
                    player_id: 0,
                    pos_x: quantize_coord(120.0),
                    pos_y: quantize_height(2.0),
                    pos_z: quantize_coord(128.0),
                    scatter_radius_q4: quantize_scatter_radius(11.25),
                    is_visible: ArtilleryFlareFxEvent::pack_flags(true, true),
                },
            ],
            artillery_cooldown_sec: Some(59.95),
            smoke_cooldown_sec: Some(29.5),
            smoke_clouds: Some(vec![QuantizedSmokeCloud {
                pos_x: quantize_coord(120.0),
                pos_z: quantize_coord(128.0),
                radius_q4: quantize_scatter_radius(7.0),
                remaining_ds: quantize_smoke_remaining(24.3),
                flags: 0,
            }]),
            noises: vec![NoiseFxEvent {
                kind: 3,
                pos_x: 700,
                pos_z: 800,
            }],
            bazooka_lasers: vec![BazookaLaserFxEvent {
                team: 0,
                progress: 128,
                origin_x: 640,
                origin_y: 64,
                origin_z: 640,
                end_x: 1280,
                end_y: 64,
                end_z: 640,
            }],
        };

        let messages = vec![
            ServerMessage::MatchStart {
                map_seed: 42,
                map_width: 256,
                map_height: 256,
                tick_hz: DEFAULT_TICK_HZ,
                your_player_id: 0,
                your_team_id: 0,
                is_spectator: false,
                reconnect_token: 123456789,
                unit_cap: 50,
                roster: vec![PlayerRosterEntry {
                    player_id: 0,
                    team_id: 0,
                    is_ai: false,
                    name: "Host".to_string(),
                }],
                team_count: 4,
                map: MapId::AlpineVillage,
                layout: vec![1, 2, 3],
                tile_hash: 99,
            },
            ServerMessage::FullBaselineSnapshot(Box::new(baseline)),
            ServerMessage::DeltaSnapshot(Box::new(delta)),
            ServerMessage::TeamPingBroadcast {
                sender_player_id: 1,
                team_id: 0,
                ping_kind: PingKind::Defend,
                x: 500,
                z: 600,
                tick: 105,
            },
            ServerMessage::TeamDrawBroadcast {
                sender_player_id: 1,
                team_id: 0,
                stroke_id: 7,
                tick: 106,
                points: vec![(10, 20), (30, 40)],
            },
            ServerMessage::MatchEnded {
                tick: 5000,
                winning_team: 0,
                reason: MatchEndReason::Elimination,
                stats: vec![PlayerMatchStats {
                    player_id: 0,
                    team_id: 0,
                    units_produced: 40,
                    units_lost: 12,
                    buildings_destroyed: 3,
                    scrap_collected: 1600,
                }],
            },
            ServerMessage::Pong {
                client_time_ms: 4200,
                server_tick: 107,
            },
            ServerMessage::Ping {
                server_time_ms: 8400,
            },
            ServerMessage::lobby_json(&ServerLobbyMsg::LobbyList {
                max_matches: 8,
                active_matches: 1,
                lobbies: vec![LobbySummary {
                    match_id: 1,
                    match_name: "River Clash".to_string(),
                    host_name: "IronBadger".to_string(),
                    human_count: 1,
                    disconnected_humans: 1,
                    max_players: 8,
                    team_count: 2,
                    map_type: DEFAULT_MAP_TYPE.to_string(),
                    map_size: "medium".to_string(),
                    map_width: 256,
                    map_height: 256,
                    in_progress: true,
                }],
            }),
            ServerMessage::lobby_json(&ServerLobbyMsg::MatchSession {
                match_id: 1,
                match_name: "River Clash".to_string(),
                player_id: 0,
                team_id: 0,
                is_spectator: false,
                map_seed: 4242,
                map_type: DEFAULT_MAP_TYPE.to_string(),
                map_size: "medium".to_string(),
                map_width: 256,
                map_height: 256,
                reconnect_token: "18446744073709551615".to_string(),
            }),
            ServerMessage::Error {
                code: ErrorCode::InvalidCommand,
                message: "unknown reconnect token".to_string(),
            },
        ];

        for msg in &messages {
            let encoded = msg.encode();
            let decoded = ServerMessage::decode(&encoded).expect("server message decode");
            assert_eq!(&decoded, msg);
        }
    }

    #[test]
    fn fow_rle_compression_and_patch_roundtrip() {
        let mut grid = vec![FowState::Unexplored as u8; 256 * 256];
        // Mark a 32x32 visible base region and surrounding shroud
        for z in 10..50 {
            for x in 10..50 {
                grid[z * 256 + x] = FowState::Shroud as u8;
            }
        }
        for z in 18..42 {
            for x in 18..42 {
                grid[z * 256 + x] = FowState::Visible as u8;
            }
        }
        let rle = encode_fow_rle(&grid);
        assert!(
            rle.len() < 512,
            "expected massive RLE savings on 65536-tile FoW, got {} bytes",
            rle.len()
        );
        let decoded = decode_fow_rle(&rle, grid.len()).expect("decode RLE");
        assert_eq!(decoded, grid);

        // Mutate a scout trail and verify incremental patch matches exact grid
        let mut next = grid.clone();
        for x in 42..70 {
            next[30 * 256 + x] = FowState::Visible as u8;
        }
        let patch = compute_fow_patch(&grid, &next);
        assert_eq!(patch.len(), 1);
        let mut patched = grid.clone();
        apply_fow_patch(&mut patched, &patch).expect("apply patch");
        assert_eq!(patched, next);
    }

    #[test]
    fn delta_compression_savings_400_moving_units() {
        let w = 256u16;
        let h = 256u16;
        let fow = vec![FowState::Visible as u8; (w as usize) * (h as usize)];
        let mut world = OmniscientTickView {
            tick: 1,
            map_width: w,
            map_height: h,
            ..Default::default()
        };
        for i in 0..400u32 {
            world.units.push(make_unit(
                i + 1,
                UnitKind::Infantry,
                0,
                20.0 + (i % 40) as f32 * 2.0,
                20.0 + (i / 40) as f32 * 2.0,
                UNIT_FLAG_ALIVE | UNIT_FLAG_MOVING,
            ));
        }

        let mut enc = ClientDeltaEncoder::new(0, 0);
        let base_msg =
            ServerMessage::FullBaselineSnapshot(Box::new(enc.build_baseline(&world, &fow)));
        let base_bytes = base_msg.encode();

        let mut client = ClientViewState::default();
        if let ServerMessage::FullBaselineSnapshot(ref b) = base_msg {
            client.apply_baseline(b).unwrap();
        }

        // Tick 2: all 400 units move slightly in X/Z and adjust heading
        world.tick = 2;
        for u in &mut world.units {
            u.pos_x = u.pos_x.saturating_add(12);
            u.hull_heading = u.hull_heading.wrapping_add(1);
        }
        let delta_msg = ServerMessage::DeltaSnapshot(Box::new(enc.build_delta(&world, &fow)));
        let delta_bytes = delta_msg.encode();

        if let ServerMessage::DeltaSnapshot(ref d) = delta_msg {
            client.apply_delta(d).unwrap();
        }

        // Verify exact parity after delta
        assert_eq!(client.units.len(), 400);
        for u in &world.units {
            assert_eq!(client.units[&u.entity_id], *u);
        }

        // Moving infantry delta is 10 bytes per unit -> ~4040 bytes vs ~8900 bytes baseline (>50% savings)
        let bytes_per_unit = (delta_bytes.len() as f32) / 400.0;
        assert!(
            bytes_per_unit <= 12.0,
            "expected <=12 bytes/unit in delta, got {:.2} B/unit (total={} vs base={})",
            bytes_per_unit,
            delta_bytes.len(),
            base_bytes.len()
        );
        assert!(delta_bytes.len() * 2 < base_bytes.len());
    }

    #[test]
    fn zero_leakage_fow_and_stealth_filtering() {
        let w = 64u16;
        let h = 64u16;
        let mut fow = vec![FowState::Unexplored as u8; (w as usize) * (h as usize)];
        // Team 0 has live vision in x=0..20, z=0..20 and shroud in x=20..30, z=0..20
        for z in 0..20 {
            for x in 0..20 {
                fow[z * (w as usize) + x] = FowState::Visible as u8;
            }
            for x in 20..30 {
                fow[z * (w as usize) + x] = FowState::Shroud as u8;
            }
        }

        let world = OmniscientTickView {
            tick: 10,
            map_width: w,
            map_height: h,
            units: vec![
                // Friendly unit (always visible, selection flag stripped)
                make_unit(
                    1,
                    UnitKind::Infantry,
                    0,
                    5.0,
                    5.0,
                    UNIT_FLAG_ALIVE | UNIT_FLAG_SELECTED,
                ),
                // Visible enemy tank inside live vision
                make_unit(2, UnitKind::Tank, 1, 10.0, 10.0, UNIT_FLAG_ALIVE),
                // Hidden enemy tank in unexplored fog -> MUST NOT LEAK
                make_unit(3, UnitKind::Tank, 1, 50.0, 50.0, UNIT_FLAG_ALIVE),
                // Hidden enemy tank in shroud -> MUST NOT LEAK
                make_unit(4, UnitKind::Tank, 1, 25.0, 10.0, UNIT_FLAG_ALIVE),
                // Unrevealed stealthed enemy infantry in forest inside live vision -> MUST NOT LEAK
                make_unit(
                    5,
                    UnitKind::Infantry,
                    1,
                    12.0,
                    12.0,
                    UNIT_FLAG_ALIVE | UNIT_FLAG_STEALTH,
                ),
                // Revealed stealthed enemy infantry (fired weapon) inside live vision -> visible
                make_unit(
                    6,
                    UnitKind::Infantry,
                    1,
                    13.0,
                    12.0,
                    UNIT_FLAG_ALIVE | UNIT_FLAG_STEALTH | UNIT_FLAG_REVEALED,
                ),
                // Garrisoned enemy infantry inside live vision -> MUST NOT LEAK
                make_unit(
                    7,
                    UnitKind::Infantry,
                    1,
                    14.0,
                    14.0,
                    UNIT_FLAG_ALIVE | UNIT_FLAG_STEALTH | UNIT_FLAG_GARRISONED,
                ),
            ],
            buildings: vec![
                // Civilian building in live vision occupied by enemy -> #27 exposes live team & garrison_count
                QuantizedBuilding {
                    entity_id: 100,
                    kind: BuildingKind::CivilianSmall as u8,
                    team: 1,
                    owner: 1,
                    pos_x: quantize_coord(14.0),
                    pos_z: quantize_coord(14.0),
                    pos_y: 0,
                    hp: 900,
                    build_progress: 255,
                    garrison_count: 4,
                    flags: BLDG_FLAG_ALIVE,
                    footprint_x: 3,
                    footprint_z: 3,
                    look: 0,
                },
                // Enemy barracks in unexplored fog -> MUST NOT LEAK
                QuantizedBuilding {
                    entity_id: 101,
                    kind: BuildingKind::Barracks as u8,
                    team: 1,
                    owner: 1,
                    pos_x: quantize_coord(55.0),
                    pos_z: quantize_coord(55.0),
                    pos_y: 0,
                    hp: 4000,
                    build_progress: 255,
                    garrison_count: 0,
                    flags: BLDG_FLAG_ALIVE,
                    footprint_x: 4,
                    footprint_z: 4,
                    look: 0,
                },
                // Enemy-garrisoned civilian building in unexplored fog -> MUST NOT LEAK
                QuantizedBuilding {
                    entity_id: 102,
                    kind: BuildingKind::CivilianLarge as u8,
                    team: 1,
                    owner: 1,
                    pos_x: quantize_coord(50.0),
                    pos_z: quantize_coord(50.0),
                    pos_y: 0,
                    hp: 1500,
                    build_progress: 255,
                    garrison_count: 6,
                    flags: BLDG_FLAG_ALIVE,
                    footprint_x: 4,
                    footprint_z: 4,
                    look: 0,
                },
            ],
            scrap: vec![
                // Visible scrap inside live vision
                QuantizedScrap {
                    entity_id: 200,
                    pos_x: quantize_coord(11.0),
                    pos_y: 0,
                    pos_z: quantize_coord(11.0),
                    rotation: 0,
                    credit_value: 200,
                    source_kind: UnitKind::Tank as u8,
                    flags: SCRAP_FLAG_ACTIVE,
                },
                // Hidden scrap in shroud -> MUST NOT LEAK
                QuantizedScrap {
                    entity_id: 201,
                    pos_x: quantize_coord(25.0),
                    pos_y: 0,
                    pos_z: quantize_coord(10.0),
                    rotation: 0,
                    credit_value: 325,
                    source_kind: UnitKind::Helicopter as u8,
                    flags: SCRAP_FLAG_ACTIVE,
                },
            ],
            shot_fx: vec![
                // Enemy shot completely in unexplored fog -> MUST NOT LEAK
                ShotFxEvent {
                    kind: ProjectileKind::RifleTracer as u8,
                    team: 1,
                    origin_x: quantize_coord(50.0),
                    origin_y: 0,
                    origin_z: quantize_coord(50.0),
                    end_x: quantize_coord(52.0),
                    end_y: 0,
                    end_z: quantize_coord(52.0),
                },
            ],
            ..Default::default()
        };

        let mut enc = ClientDeltaEncoder::new(0, 0);
        let snap = enc.build_baseline(&world, &fow);

        let unit_ids: Vec<u32> = snap.units.iter().map(|u| u.entity_id).collect();
        assert_eq!(unit_ids, vec![1, 2, 6]);
        // Selection flag stripped on wire
        assert_eq!(snap.units[0].flags & (UNIT_FLAG_SELECTED as u16), 0);

        let bldg_ids: Vec<u32> = snap.buildings.iter().map(|b| b.entity_id).collect();
        assert_eq!(bldg_ids, vec![100]);
        // #27: Visible civilian building exposes live occupant team & count, while garrisoned
        // individual enemy units (id=7) remain strictly hidden and unexplored building 102 is omitted.
        assert_eq!(snap.buildings[0].garrison_count, 4);
        assert_eq!(snap.buildings[0].team, 1);
        assert_eq!(snap.buildings[0].owner, 1);
        // Unrevealed / unexplored sanitization masks civilian garrison to neutral / 0
        let masked_unexplored = sight::mask_enemy_building(
            world.buildings[2],
            rts_sim::view::BuildingSight::Remembered(None),
        );
        assert_eq!(masked_unexplored.team, rts_sim::types::NEUTRAL_ID);
        assert_eq!(masked_unexplored.owner, rts_sim::types::NEUTRAL_ID);
        assert_eq!(masked_unexplored.garrison_count, 0);

        let scrap_ids: Vec<u32> = snap.scrap.iter().map(|s| s.entity_id).collect();
        assert_eq!(scrap_ids, vec![200]);

        // Also check delta FX culling
        let mut world2 = world.clone();
        world2.tick = 11;
        let delta = enc.build_delta(&world2, &fow);
        assert!(delta.shot_fx.is_empty(), "hidden enemy shot_fx leaked");
    }

    #[test]
    fn each_team_gets_the_gunfire_that_it_hears() {
        let noise = |pos_x| NoiseFxEvent {
            kind: 2,
            pos_x,
            pos_z: 64,
        };
        let world = OmniscientTickView {
            tick: 11,
            noises: vec![(noise(1), 0b01), (noise(2), 0b10), (noise(3), 0b11)],
            bazooka_lasers: Vec::new(),
            ..Default::default()
        };
        for (team, expected) in [
            (0, vec![noise(1), noise(3)]),
            (1, vec![noise(2), noise(3)]),
            (2, vec![]),
            (OMNISCIENT_TEAM, vec![]),
        ] {
            let delta = ClientDeltaEncoder::new(0, team).build_delta(&world, &[]);
            let mut w = WireWriter::default();
            delta.encode(&mut w);
            let decoded = DeltaSnapshot::decode(&mut WireReader::new(&w.into_bytes())).unwrap();
            assert_eq!(decoded.noises, expected, "team {team}");
        }
    }

    #[test]
    fn each_team_gets_the_shells_that_come_into_its_sight() {
        let shell = |origin_x| FireBallisticEvent {
            kind: ProjectileKind::TankShell as u8,
            team: 1,
            origin_x,
            origin_y: 64,
            origin_z: 64,
            vel_x: 100,
            vel_y: 0,
            vel_z: 0,
        };
        // Nobody sees where the first was launched.
        let world = OmniscientTickView {
            tick: 11,
            map_width: 8,
            map_height: 8,
            ballistics: vec![shell(1)],
            sighted_ballistics: vec![(shell(2), 0b001), (shell(3), 0b100)],
            ..Default::default()
        };
        let fow = [FowState::Shroud as u8; 64];
        for (team, expected) in [
            (0, vec![shell(2)]),
            (1, vec![shell(1)]),
            (2, vec![shell(3)]),
            (OMNISCIENT_TEAM, vec![shell(1)]),
        ] {
            let delta = ClientDeltaEncoder::new(0, team).build_delta(&world, &fow);
            assert_eq!(delta.ballistics, expected, "team {team}");
        }
    }

    #[test]
    fn interest_tiering_throttles_offscreen_friendly_and_flushes_cleanly() {
        let w = 128u16;
        let h = 128u16;
        let fow = vec![FowState::Visible as u8; (w as usize) * (h as usize)];
        let mut world = OmniscientTickView {
            tick: 1,
            map_width: w,
            map_height: h,
            units: vec![
                // On-screen friendly unit
                make_unit(1, UnitKind::Tank, 0, 15.0, 15.0, UNIT_FLAG_ALIVE),
                // Off-screen friendly unit (far from viewport 0..30)
                make_unit(2, UnitKind::Tank, 0, 100.0, 100.0, UNIT_FLAG_ALIVE),
            ],
            ..Default::default()
        };

        let mut enc = ClientDeltaEncoder::new(0, 0);
        enc.camera = CameraViewport {
            min_x: quantize_coord(0.0),
            min_z: quantize_coord(0.0),
            max_x: quantize_coord(30.0),
            max_z: quantize_coord(30.0),
            zoom_level: quantize_coord(32.0),
        };
        enc.offscreen_stride_ticks = 3;

        let base = enc.build_baseline(&world, &fow);
        let mut client = ClientViewState::default();
        client.apply_baseline(&base).unwrap();

        // Tick 2 (not multiple of 3): both move, only on-screen unit 1 updates!
        world.tick = 2;
        world.units[0].pos_x += 16;
        world.units[1].pos_x += 16;
        let d2 = enc.build_delta(&world, &fow);
        assert_eq!(d2.units_updated.len(), 1);
        assert_eq!(d2.units_updated[0].entity_id, 1);
        client.apply_delta(&d2).unwrap();

        // Tick 3 (multiple of 3): off-screen unit 2 flushes cleanly with exact parity!
        world.tick = 3;
        world.units[0].pos_x += 16;
        world.units[1].pos_x += 16;
        let d3 = enc.build_delta(&world, &fow);
        assert_eq!(d3.units_updated.len(), 2);
        client.apply_delta(&d3).unwrap();
        assert_eq!(client.units[&1].pos_x, world.units[0].pos_x);
        assert_eq!(client.units[&2].pos_x, world.units[1].pos_x);
    }

    #[test]
    fn map_pings_have_their_own_message() {
        let ping_cmd = rts_sim::PlayerCommand::MapPing {
            player_id: 0,
            kind: rts_sim::types::MapPingKind::Defend,
            x: 120.25,
            z: 84.5,
        };
        assert!(NetCommand::from_player_command(&ping_cmd).is_empty());
        let mut seq = 99u32;
        let ping_msgs = ClientMessage::from_player_command(&mut seq, &ping_cmd);
        assert_eq!(
            seq, 99,
            "TeamPing does not consume a PlayerCommand client_seq"
        );
        assert_eq!(
            ping_msgs,
            vec![ClientMessage::TeamPing {
                ping_kind: PingKind::Defend,
                x: quantize_coord(120.25),
                z: quantize_coord(84.5),
            }]
        );
        let decoded_ping = ClientMessage::decode(&ping_msgs[0].encode()).expect("decode TeamPing");
        assert_eq!(decoded_ping, ping_msgs[0]);
    }

    #[test]
    fn subtile_boundary_quantization_never_leaks_fow() {
        // 1. Tile-boundary preservation: 143.996 must stay in tile 143, never rounding into 144.
        let q = quantize_coord(143.996);
        let dq = dequantize_coord(q);
        assert_eq!(
            dq.floor() as u32,
            143,
            "143.996 rounded across tile edge to {dq}"
        );
        assert!((143.996 - dq).abs() <= 0.016);

        // 2. Defense-in-depth intersection: even if an upstream vis mask bit is set for a unit or
        // scrap whose quantized coordinate sits in Shroud (tile 144), ClientDeltaEncoder MUST NOT leak it.
        let w = 256u16;
        let h = 256u16;
        let mut fow = vec![FowState::Shroud as u8; (w as usize) * (h as usize)];
        // Tile (143, 115) is Visible; tile (144, 115) is Shroud
        fow[115 * (w as usize) + 143] = FowState::Visible as u8;

        let world = OmniscientTickView {
            tick: 2798,
            map_width: w,
            map_height: h,
            units: vec![
                // Enemy at 143.996 -> quantizes into tile 143 (Visible) -> allowed
                make_unit(10, UnitKind::Tank, 1, 143.996, 115.1, UNIT_FLAG_ALIVE),
                // Enemy explicitly quantized to 144.0 (Shroud), even with stale vis mask bit set -> MUST NOT leak
                QuantizedUnit {
                    pos_x: quantize_coord(144.0),
                    ..make_unit(23, UnitKind::Tank, 1, 144.0, 115.1, UNIT_FLAG_ALIVE)
                },
            ],
            unit_team_vis_mask: vec![0b11, 0b11],
            scrap: vec![
                // Scrap at 143.996 -> quantizes into tile 143 (Visible) -> allowed
                QuantizedScrap {
                    entity_id: 491,
                    pos_x: quantize_coord(143.996),
                    pos_y: 0,
                    pos_z: quantize_coord(115.1),
                    rotation: 0,
                    credit_value: 200,
                    source_kind: UnitKind::Tank as u8,
                    flags: SCRAP_FLAG_ACTIVE,
                },
                // Scrap at 144.0 (Shroud) with vis mask bit set -> MUST NOT leak
                QuantizedScrap {
                    entity_id: 492,
                    pos_x: quantize_coord(144.0),
                    pos_y: 0,
                    pos_z: quantize_coord(115.1),
                    rotation: 0,
                    credit_value: 200,
                    source_kind: UnitKind::Tank as u8,
                    flags: SCRAP_FLAG_ACTIVE,
                },
            ],
            scrap_team_vis_mask: vec![0b11, 0b11],
            ..Default::default()
        };

        let mut enc = ClientDeltaEncoder::new(0, 0);
        let snap = enc.build_baseline(&world, &fow);
        let unit_ids: Vec<u32> = snap.units.iter().map(|u| u.entity_id).collect();
        let scrap_ids: Vec<u32> = snap.scrap.iter().map(|s| s.entity_id).collect();
        assert_eq!(unit_ids, vec![10], "unit 23 in Shroud must never leak");
        assert_eq!(scrap_ids, vec![491], "scrap 492 in Shroud must never leak");
    }

    #[test]
    fn legacy_attack_move_wire_opcode_aliases_to_unified_move() {
        let mut w = WireWriter::with_capacity(32);
        w.write_u8(0x03); // OP_C_PLAYER_COMMAND
        w.write_u32(77); // client_seq
        w.write_u8(NET_CMD_FLAG_SHIFT_QUEUE);
        w.write_u8(0x03); // legacy AttackMove sub-opcode
        w.write_u32_vec(&[4, 9]);
        w.write_f32(120.5);
        w.write_f32(84.25);

        let decoded = ClientMessage::decode(w.as_slice()).expect("decode legacy 0x03");
        assert_eq!(
            decoded,
            ClientMessage::PlayerCommand {
                client_seq: 77,
                flags: NET_CMD_FLAG_SHIFT_QUEUE,
                command: NetCommand::Move {
                    unit_ids: vec![4, 9],
                    x: 120.5,
                    z: 84.25,
                },
            }
        );
    }

    #[test]
    fn oil_derrick_replication_and_shroud_capture_masking() {
        use rts_sim::types::{BLDG_FLAG_CAPTURING, NEUTRAL_ID};

        let w = 64u16;
        let h = 64u16;
        let mut fow = vec![FowState::Unexplored as u8; (w as usize) * (h as usize)];
        // Live vision around (16, 16)
        for z in 10..22 {
            for x in 10..22 {
                fow[z * (w as usize) + x] = FowState::Visible as u8;
            }
        }

        let derrick_capturing = QuantizedBuilding {
            entity_id: 700,
            kind: BuildingKind::OilDerrick as u8,
            team: NEUTRAL_ID,
            owner: NEUTRAL_ID,
            pos_x: quantize_coord(16.0),
            pos_z: quantize_coord(16.0),
            pos_y: quantize_height(2.0),
            hp: 10000,
            build_progress: quantize_ratio(0.45),
            garrison_count: 1, // Team 1 actively capturing
            flags: BLDG_FLAG_ALIVE | BLDG_FLAG_CAPTURING,
            footprint_x: 4,
            footprint_z: 4,
            look: 0,
        };

        let mut world = OmniscientTickView {
            tick: 1,
            map_width: w,
            map_height: h,
            buildings: vec![derrick_capturing],
            ..Default::default()
        };

        // 1. In Live Vision, Team 0 sees OilDerrick capture_team=1, capture_progress=0.45, BLDG_FLAG_CAPTURING
        let mut enc = ClientDeltaEncoder::new(0, 0);
        let base = enc.build_baseline(&world, &fow);
        assert_eq!(base.buildings.len(), 1);
        let b0 = base.buildings[0];
        assert_eq!(b0.kind, BuildingKind::OilDerrick as u8);
        assert_eq!(b0.team, NEUTRAL_ID);
        assert_eq!(
            b0.garrison_count, 1,
            "capture_team must be preserved in live vision"
        );
        assert_eq!(b0.build_progress, quantize_ratio(0.45));
        assert_ne!(b0.flags & BLDG_FLAG_CAPTURING, 0);

        // Apply baseline to ClientViewState
        let mut client = ClientViewState::default();
        client.apply_baseline(&base).unwrap();

        // 2. When Derrick transitions into Shroud, active capture progress & team are masked cleanly
        for z in 10..22 {
            for x in 10..22 {
                fow[z * (w as usize) + x] = FowState::Shroud as u8;
            }
        }
        world.tick = 2;
        world.buildings[0].build_progress = quantize_ratio(0.75);
        world.buildings[0].team = 1; // Captured while in Shroud -> must NOT leak yet!
        let d2 = enc.build_delta(&world, &fow);
        client.apply_delta(&d2).unwrap();
        let b_shroud = client.buildings[&700];
        assert_eq!(
            b_shroud.team, NEUTRAL_ID,
            "shroud must not leak unseen capture"
        );
        assert_eq!(b_shroud.flags & BLDG_FLAG_CAPTURING, 0);
        assert_eq!(b_shroud.build_progress, 255);
        assert_eq!(b_shroud.garrison_count, NEUTRAL_ID);

        // 3. When Team 0 re-enters live vision, ownership flip to Team 1 replicates cleanly via delta
        for z in 10..22 {
            for x in 10..22 {
                fow[z * (w as usize) + x] = FowState::Visible as u8;
            }
        }
        world.tick = 3;
        world.buildings[0].flags = BLDG_FLAG_ALIVE;
        world.buildings[0].build_progress = 255;
        world.buildings[0].garrison_count = NEUTRAL_ID;
        let d3 = enc.build_delta(&world, &fow);
        client.apply_delta(&d3).unwrap();
        let b_live = client.buildings[&700];
        assert_eq!(b_live.team, 1);
        assert_eq!(b_live.flags & BLDG_FLAG_CAPTURING, 0);
        assert_eq!(b_live.garrison_count, NEUTRAL_ID);
    }

    #[test]
    fn production_progress_replicates_to_allies_and_masks_from_enemies() {
        use rts_sim::types::BLDG_FLAG_PRODUCING;

        let w = 64u16;
        let h = 64u16;
        let fow = vec![FowState::Visible as u8; (w as usize) * (h as usize)];

        let barracks = QuantizedBuilding {
            entity_id: 500,
            kind: BuildingKind::Barracks as u8,
            team: 0,
            owner: 0,
            pos_x: quantize_coord(12.0),
            pos_z: quantize_coord(12.0),
            pos_y: 0,
            hp: 4000,
            build_progress: 255,
            garrison_count: quantize_ratio(0.6), // active production progress
            flags: BLDG_FLAG_ALIVE | BLDG_FLAG_PRODUCING,
            footprint_x: 4,
            footprint_z: 4,
            look: 0,
        };

        let mut world = OmniscientTickView {
            tick: 10,
            map_width: w,
            map_height: h,
            buildings: vec![barracks],
            ..Default::default()
        };

        // Friendly / teammate viewer (player 2 on team 0) sees live production progress + flag
        let mut ally_enc = ClientDeltaEncoder::new(2, 0);
        let ally_base = ally_enc.build_baseline(&world, &fow);
        let mut ally_view = ClientViewState::default();
        ally_view.apply_baseline(&ally_base).unwrap();
        let ab = ally_view.buildings[&500];
        assert_ne!(ab.flags & BLDG_FLAG_PRODUCING, 0);
        assert_eq!(ab.garrison_count, quantize_ratio(0.6));

        // Enemy viewer (player 1 on team 1) with live vision MUST NOT see enemy production progress or flag
        let mut enemy_enc = ClientDeltaEncoder::new(1, 1);
        let enemy_base = enemy_enc.build_baseline(&world, &fow);
        let mut enemy_view = ClientViewState::default();
        enemy_view.apply_baseline(&enemy_base).unwrap();
        let eb = enemy_view.buildings[&500];
        assert_eq!(eb.flags & BLDG_FLAG_PRODUCING, 0);
        assert_eq!(eb.garrison_count, 0);

        // Delta update as production advances to 90%: ally sees updated byte, enemy stays masked at 0
        world.tick = 11;
        world.buildings[0].garrison_count = quantize_ratio(0.9);
        let ally_delta = ally_enc.build_delta(&world, &fow);
        ally_view.apply_delta(&ally_delta).unwrap();
        assert_eq!(
            ally_view.buildings[&500].garrison_count,
            quantize_ratio(0.9)
        );

        let enemy_delta = enemy_enc.build_delta(&world, &fow);
        enemy_view.apply_delta(&enemy_delta).unwrap();
        assert_eq!(enemy_view.buildings[&500].garrison_count, 0);
        assert_eq!(enemy_view.buildings[&500].flags & BLDG_FLAG_PRODUCING, 0);
    }

    #[test]
    fn bug_report_bundle_and_base64_roundtrip() {
        for len in [0usize, 1, 2, 3, 4, 5, 63, 64, 65, 255] {
            let raw: Vec<u8> = (0..len)
                .map(|i| (i.wrapping_mul(37) ^ 0x5A) as u8)
                .collect();
            let b64 = encode_base64(&raw);
            let back = decode_base64(&b64).expect("decode base64");
            assert_eq!(back, raw, "base64 mismatch for len={len}");
        }

        let init_state = b"OAST-init-state-bytes";
        let cur_state = b"OAST-current-state-bytes-12345";
        let srv_replay = b"OAR1-zstd-blob";
        let fake_png: Vec<u8> = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0, 0, 0, 13];

        let mut bundle = BugReportBundle::new(
            "skirmish",
            240,
            1337,
            256,
            256,
            0,
            0,
            BugReportInitialSetup {
                kind: "skirmish".to_string(),
                scenario_name: None,
                player_count: 2,
                team_count: 2,
                bot_profiles: vec!["opus_med".to_string()],
                ai_difficulty: 3,
                map: MapId::Farmland,
                allow_cheats: false,
            },
            vec![BugReportCommand {
                tick: 12,
                player_id: 0,
                flags: 0,
                command: NetCommand::Move {
                    unit_ids: vec![1, 2],
                    x: 42.5,
                    z: 88.25,
                },
            }],
            Some(init_state),
            cur_state,
            Some(srv_replay),
            serde_json::json!({ "camera": [128.0, 128.0], "fps": 60 }),
        )
        .with_details(
            "Heli 86 stuck hovering above helipad",
            Some(encode_base64(&fake_png)),
            Some("2edc906".to_string()),
        );
        bundle.replay_sim_commands.push(BugReportSimCommand {
            tick: 12,
            cmd_type: 1,
            player_id: 0,
            team_id: 0,
            flags: 0,
            target_entity_id: 0,
            param0: 0,
            args: [42.5, 88.25, 0.0, 0.0],
        });
        bundle.selection_events.push(BugReportSelectionEvent {
            tick: 10,
            is_building: false,
            ids: vec![1, 2],
        });

        let json = bundle.to_json_pretty().expect("serialize bug report");
        let parsed = BugReportBundle::from_json(&json).expect("parse bug report");
        assert_eq!(parsed, bundle);
        assert_eq!(parsed.description, "Heli 86 stuck hovering above helipad");
        assert_eq!(parsed.git_commit.as_deref(), Some("2edc906"));
        assert_eq!(
            parsed.decode_screenshot_png_bytes().unwrap().as_deref(),
            Some(&fake_png[..])
        );
        assert_eq!(
            parsed.decode_initial_state_bytes().unwrap().as_deref(),
            Some(&init_state[..])
        );
        assert_eq!(parsed.decode_current_state_bytes().unwrap(), cur_state);
        assert_eq!(
            parsed.decode_server_replay_bytes().unwrap().as_deref(),
            Some(&srv_replay[..])
        );

        // Backwards compatibility: legacy v1 .oabug.json lacking description/screenshot_png_b64/git_commit
        let legacy_json = serde_json::json!({
            "format": BUG_REPORT_FORMAT_ID,
            "version": BUG_REPORT_FORMAT_VERSION,
            "protocol_version": PROTOCOL_VERSION,
            "mode": "skirmish",
            "tick": 2897,
            "map_seed": 1337,
            "map_width": 256,
            "map_height": 256,
            "local_player_id": 0,
            "local_team_id": 0,
            "initial_setup": {
                "kind": "skirmish",
                "player_count": 2,
                "team_count": 2,
                "map": "farmland"
            },
            "replay_commands": [],
            "current_state_b64": encode_base64(cur_state),
            "client_meta": { "fps": 60 }
        })
        .to_string();
        // Reports from the time of the classic maps cannot be replayed: the maps are gone.
        for (old_map, problem) in [
            (r#""map":"classic""#, "unknown variant `classic`"),
            (r#""no_map":0"#, "missing field `map`"),
        ] {
            let old = legacy_json.replace(r#""map":"farmland""#, old_map);
            let error = BugReportBundle::from_json(&old).unwrap_err();
            assert!(error.contains(problem), "{error}");
        }
        let legacy = BugReportBundle::from_json(&legacy_json).expect("parse legacy .oabug.json");
        assert!(legacy.description.is_empty());
        assert_eq!(legacy.git_commit, None);
        assert_eq!(legacy.screenshot_png_b64, None);
        assert_eq!(legacy.decode_screenshot_png_bytes().unwrap(), None);
        assert_eq!(legacy.decode_current_state_bytes().unwrap(), cur_state);
    }

    #[test]
    fn delta_snapshot_backwards_compatible_without_trailing_fx() {
        // Routine delta with empty credit_popups & tactical_alerts emits 0 trailing bytes
        let routine = DeltaSnapshot {
            tick: 12,
            base_tick: 11,
            ..Default::default()
        };
        let encoded = ServerMessage::DeltaSnapshot(Box::new(routine.clone())).encode();
        let decoded = ServerMessage::decode(&encoded).expect("decode routine delta");
        assert_eq!(decoded, ServerMessage::DeltaSnapshot(Box::new(routine)));

        // Delta carrying only tactical_alerts (with empty credit_popups) roundtrips cleanly
        let alert_only = DeltaSnapshot {
            tick: 13,
            base_tick: 12,
            tactical_alerts: vec![TacticalAlertFxEvent {
                alert_kind: rts_sim::types::ALERT_KIND_BUILDING_UNDER_ATTACK,
                team: 1,
                player_id: 2,
                pos_x: quantize_coord(60.0),
                pos_y: quantize_height(1.0),
                pos_z: quantize_coord(70.0),
            }],
            ..Default::default()
        };
        let encoded_a = ServerMessage::DeltaSnapshot(Box::new(alert_only.clone())).encode();
        let decoded_a = ServerMessage::decode(&encoded_a).expect("decode alert-only delta");
        assert_eq!(
            decoded_a,
            ServerMessage::DeltaSnapshot(Box::new(alert_only))
        );
    }

    #[test]
    fn enemies_do_not_learn_who_is_aboard_a_helicopter() {
        use rts_sim::types::HELI_AUX_PASSENGERS_SHIFT;

        let mut heli = make_unit(10, UnitKind::Helicopter, 0, 20.0, 20.0, UNIT_FLAG_ALIVE);
        heli.rocket_count = 5 | (4 << HELI_AUX_PASSENGERS_SHIFT);
        let world = OmniscientTickView {
            tick: 20,
            map_width: 64,
            map_height: 64,
            units: vec![heli],
            ..Default::default()
        };
        let fow = vec![FowState::Visible as u8; 64 * 64];
        let aux_seen_by = |team: u8| {
            let mut view = ClientViewState::default();
            let baseline = ClientDeltaEncoder::new(team, team).build_baseline(&world, &fow);
            view.apply_baseline(&baseline).unwrap();
            view.units[&10].rocket_count
        };
        assert_eq!(aux_seen_by(0), heli.rocket_count);
        assert_eq!(aux_seen_by(1), 5);
    }

    #[test]
    fn fow_masks_hold_fire_lof_blocked_docked_repair_and_credit_alert_fx() {
        use rts_sim::types::{
            ALERT_KIND_BUILDING_UNDER_ATTACK, ALERT_KIND_DERRICK_CAPTURED,
            BLDG_FLAG_RELOADING_HELI, BLDG_FLAG_REPAIRING_UNIT, CREDIT_SOURCE_DERRICK_BOUNTY,
            CREDIT_SOURCE_SCRAP, NEUTRAL_ID, UNIT_FLAG_DOCKED, UNIT_FLAG_HOLD_FIRE,
            UNIT_FLAG_LOF_BLOCKED,
        };

        let (w, h) = (64u16, 64u16);
        // Full live vision for both teams over the test area
        let fow = vec![FowState::Visible as u8; (w as usize) * (h as usize)];

        let world = OmniscientTickView {
            tick: 20,
            map_width: w,
            map_height: h,
            units: vec![
                // Team 0 Infantry with Hold-Fire + LOF-Blocked active
                make_unit(
                    10,
                    UnitKind::Infantry,
                    0,
                    20.0,
                    20.0,
                    UNIT_FLAG_ALIVE | UNIT_FLAG_HOLD_FIRE | UNIT_FLAG_LOF_BLOCKED,
                ),
                // Team 0 Tank docked inside Factory (hidden from enemies, visible with DOCKED to Team 0)
                make_unit(
                    11,
                    UnitKind::Tank,
                    0,
                    24.0,
                    20.0,
                    UNIT_FLAG_ALIVE | UNIT_FLAG_DOCKED,
                ),
            ],
            buildings: vec![QuantizedBuilding {
                entity_id: 600,
                kind: BuildingKind::Factory as u8,
                team: 0,
                owner: 0,
                pos_x: quantize_coord(24.0),
                pos_z: quantize_coord(20.0),
                pos_y: 0,
                hp: 3600,
                build_progress: quantize_ratio(0.45),
                garrison_count: quantize_ratio(0.70),
                flags: BLDG_FLAG_ALIVE | BLDG_FLAG_REPAIRING_UNIT | BLDG_FLAG_RELOADING_HELI,
                footprint_x: 5,
                footprint_z: 5,
                look: 0,
            }],
            credit_popups: vec![
                CreditPopupFxEvent {
                    source: CREDIT_SOURCE_SCRAP,
                    team: 0,
                    player_id: 0,
                    pos_x: quantize_coord(22.0),
                    pos_y: 64,
                    pos_z: quantize_coord(22.0),
                    amount: 200,
                },
                CreditPopupFxEvent {
                    source: CREDIT_SOURCE_DERRICK_BOUNTY,
                    team: 0,
                    player_id: 2, // Teammate on Team 0
                    pos_x: quantize_coord(30.0),
                    pos_y: 64,
                    pos_z: quantize_coord(30.0),
                    amount: 125,
                },
            ],
            tactical_alerts: vec![
                TacticalAlertFxEvent {
                    alert_kind: ALERT_KIND_BUILDING_UNDER_ATTACK,
                    team: 0,
                    player_id: 0,
                    pos_x: quantize_coord(24.0),
                    pos_y: 0,
                    pos_z: quantize_coord(20.0),
                },
                TacticalAlertFxEvent {
                    alert_kind: ALERT_KIND_DERRICK_CAPTURED,
                    team: 0,
                    player_id: NEUTRAL_ID, // Team-wide alert for Team 0
                    pos_x: quantize_coord(30.0),
                    pos_y: 0,
                    pos_z: quantize_coord(30.0),
                },
            ],
            ..Default::default()
        };

        // 1. Friendly owner (Player 0, Team 0) sees own flags, docked Tank, repair progress, own credit popup, and own + team alerts
        let mut own_enc = ClientDeltaEncoder::new(0, 0);
        let own_base = own_enc.build_baseline(&world, &fow);
        let mut own_view = ClientViewState::default();
        own_view.apply_baseline(&own_base).unwrap();
        assert_ne!(own_view.units[&10].flags & (UNIT_FLAG_HOLD_FIRE as u16), 0);
        assert_ne!(
            own_view.units[&10].flags & (UNIT_FLAG_LOF_BLOCKED as u16),
            0
        );
        assert!(own_view.units.contains_key(&11));
        assert_ne!(own_view.units[&11].flags & (UNIT_FLAG_DOCKED as u16), 0);
        assert_ne!(own_view.buildings[&600].flags & BLDG_FLAG_REPAIRING_UNIT, 0);
        assert_eq!(
            own_view.buildings[&600].build_progress,
            quantize_ratio(0.45)
        );

        let mut world2 = world.clone();
        world2.tick = 21;
        let own_delta = own_enc.build_delta(&world2, &fow);
        assert_eq!(own_delta.credit_popups.len(), 1);
        assert_eq!(own_delta.credit_popups[0].player_id, 0);
        assert_eq!(own_delta.tactical_alerts.len(), 2);

        // 2. Enemy (Player 1, Team 1) even with full live vision MUST NOT see docked Tank,
        //    Hold-Fire / LOF-Blocked flags, repairing/reloading flags, repair progress, or Team 0 credit/alert FX!
        let mut enemy_enc = ClientDeltaEncoder::new(1, 1);
        let enemy_base = enemy_enc.build_baseline(&world, &fow);
        let mut enemy_view = ClientViewState::default();
        enemy_view.apply_baseline(&enemy_base).unwrap();
        assert!(enemy_view.units.contains_key(&10));
        assert_eq!(
            enemy_view.units[&10].flags & (UNIT_FLAG_HOLD_FIRE as u16),
            0
        );
        assert_eq!(
            enemy_view.units[&10].flags & (UNIT_FLAG_LOF_BLOCKED as u16),
            0
        );
        assert!(
            !enemy_view.units.contains_key(&11),
            "docked enemy Tank must NEVER be visible to opposing team"
        );
        let eb = enemy_view.buildings[&600];
        assert_eq!(eb.flags & BLDG_FLAG_REPAIRING_UNIT, 0);
        assert_eq!(eb.flags & BLDG_FLAG_RELOADING_HELI, 0);
        assert_eq!(eb.garrison_count, 0);
        assert_eq!(eb.build_progress, 255);

        let enemy_delta = enemy_enc.build_delta(&world2, &fow);
        assert!(enemy_delta.credit_popups.is_empty());
        assert!(enemy_delta.tactical_alerts.is_empty());

        // 3. Omniscient spectator sees all credit popups & alerts
        let mut spec_enc = ClientDeltaEncoder::new(NO_PLAYER, OMNISCIENT_TEAM);
        let _ = spec_enc.build_baseline(&world, &fow);
        let spec_delta = spec_enc.build_delta(&world2, &fow);
        assert_eq!(spec_delta.credit_popups.len(), 2);
        assert_eq!(spec_delta.tactical_alerts.len(), 2);
    }

    #[test]
    fn civilian_garrison_sticky_last_seen_fow_rescout_and_red_building_team_ids() {
        check_civilian_garrison_sticky_last_seen_fow_rescout_and_red_building_team_ids(
            BuildingKind::CivilianSmall,
            BuildingKind::CivilianLarge,
        );
        check_civilian_garrison_sticky_last_seen_fow_rescout_and_red_building_team_ids(
            BuildingKind::CivilianBlock,
            BuildingKind::CivilianTower,
        );
    }

    fn check_civilian_garrison_sticky_last_seen_fow_rescout_and_red_building_team_ids(
        visible_kind: BuildingKind,
        unexplored_kind: BuildingKind,
    ) {
        use rts_sim::sim::LastSeenCivState;
        use rts_sim::types::{BLDG_FLAG_RUINED, NEUTRAL_ID};
        use std::collections::BTreeMap;

        let (w, h) = (64u16, 64u16);
        let mut fow = vec![FowState::Unexplored as u8; (w as usize) * (h as usize)];
        for z in 10..24 {
            for x in 10..24 {
                fow[z * (w as usize) + x] = FowState::Visible as u8;
            }
        }

        let civ_visible = QuantizedBuilding {
            entity_id: 900,
            kind: visible_kind as u8,
            team: 1,
            owner: 1,
            pos_x: quantize_coord(16.0),
            pos_z: quantize_coord(16.0),
            pos_y: 0,
            hp: 900,
            build_progress: 255,
            garrison_count: 3,
            flags: BLDG_FLAG_ALIVE,
            footprint_x: 3,
            footprint_z: 3,
            look: 0,
        };
        let civ_unexplored = QuantizedBuilding {
            entity_id: 901,
            kind: unexplored_kind as u8,
            team: 1,
            owner: 1,
            pos_x: quantize_coord(52.0),
            pos_z: quantize_coord(52.0),
            pos_y: 0,
            hp: 1500,
            build_progress: 255,
            garrison_count: 5,
            flags: BLDG_FLAG_ALIVE,
            footprint_x: 4,
            footprint_z: 4,
            look: 0,
        };
        // #6 Audit: Red Team 1 production buildings & captured OilDerrick in Visible tiles
        let red_barracks = QuantizedBuilding {
            entity_id: 902,
            kind: BuildingKind::Barracks as u8,
            team: 1,
            owner: 1,
            pos_x: quantize_coord(12.0),
            pos_z: quantize_coord(12.0),
            pos_y: 0,
            hp: 4000,
            build_progress: 255,
            garrison_count: 120, // production progress -> masked to 0, team stays 1
            flags: BLDG_FLAG_ALIVE | rts_sim::types::BLDG_FLAG_PRODUCING,
            footprint_x: 4,
            footprint_z: 4,
            look: 0,
        };
        let red_derrick = QuantizedBuilding {
            entity_id: 903,
            kind: BuildingKind::OilDerrick as u8,
            team: 1,
            owner: 1,
            pos_x: quantize_coord(20.0),
            pos_z: quantize_coord(20.0),
            pos_y: 0,
            hp: 10000,
            build_progress: 255,
            garrison_count: NEUTRAL_ID,
            flags: BLDG_FLAG_ALIVE,
            footprint_x: 4,
            footprint_z: 4,
            look: 0,
        };

        let mut last_seen_t0 = BTreeMap::new();
        last_seen_t0.insert(
            900,
            LastSeenCivState {
                team: 1,
                owner: 1,
                garrison_count: 3,
                ruined: false,
            },
        );
        let mut team_last_seen_civ = BTreeMap::new();
        team_last_seen_civ.insert(0u8, last_seen_t0);

        let mut world = OmniscientTickView {
            tick: 1,
            map_width: w,
            map_height: h,
            buildings: vec![civ_visible, civ_unexplored, red_barracks, red_derrick],
            team_last_seen_civ,
            ..Default::default()
        };

        // 1. Visible: exposes live team=1/garrison=3 on 900, omits unexplored 901,
        //    and preserves team=1 on enemy Barracks (902) and OilDerrick (903).
        let mut enc = ClientDeltaEncoder::new(0, 0);
        let mut client = ClientViewState::default();
        client
            .apply_baseline(&enc.build_baseline(&world, &fow))
            .unwrap();
        assert!(!client.buildings.contains_key(&901));
        assert_eq!(client.buildings[&900].team, 1);
        assert_eq!(client.buildings[&900].owner, 1);
        assert_eq!(client.buildings[&900].garrison_count, 3);
        assert_eq!(
            client.buildings[&902].team, 1,
            "enemy Barracks must stay team 1"
        );
        assert_eq!(client.buildings[&902].garrison_count, 0);
        assert_eq!(
            client.buildings[&903].team, 1,
            "enemy OilDerrick must stay team 1"
        );

        // 2. Drop 900 into Explored Shroud AND mutate live building to empty+ruined:
        //    Client MUST retain sticky last-seen (team=1, garrison_count=3, !ruined) with zero leak!
        for z in 10..24 {
            for x in 10..24 {
                fow[z * (w as usize) + x] = FowState::Shroud as u8;
            }
        }
        world.tick = 2;
        world.buildings[0].team = NEUTRAL_ID;
        world.buildings[0].owner = NEUTRAL_ID;
        world.buildings[0].garrison_count = 0;
        world.buildings[0].flags |= BLDG_FLAG_RUINED;
        client.apply_delta(&enc.build_delta(&world, &fow)).unwrap();
        let b_fow = client.buildings[&900];
        assert_eq!(b_fow.team, 1, "Shroud must retain sticky last-seen team");
        assert_eq!(
            b_fow.garrison_count, 3,
            "Shroud must retain sticky last-seen garrison count"
        );
        assert_eq!(
            b_fow.flags & BLDG_FLAG_RUINED,
            0,
            "Shroud must not leak unseen collapse"
        );

        // 2b. Fresh encoder (mid-match reconnect / spectator view switch) hydrated via team_last_seen_civ
        //     also receives sticky last-seen state in Shroud without leaking live mutation!
        let mut fresh_enc = ClientDeltaEncoder::new(NO_PLAYER, 0);
        let mut fresh_view = ClientViewState::default();
        fresh_view
            .apply_baseline(&fresh_enc.build_baseline(&world, &fow))
            .unwrap();
        let b_fresh = fresh_view.buildings[&900];
        assert_eq!(b_fresh.team, 1);
        assert_eq!(b_fresh.garrison_count, 3);
        assert_eq!(b_fresh.flags & BLDG_FLAG_RUINED, 0);

        // 3. Re-scout 900 (back to Visible): immediately updates to live neutral / 0 / ruined!
        for z in 10..24 {
            for x in 10..24 {
                fow[z * (w as usize) + x] = FowState::Visible as u8;
            }
        }
        world.tick = 3;
        world.team_last_seen_civ.get_mut(&0).unwrap().insert(
            900,
            LastSeenCivState {
                team: NEUTRAL_ID,
                owner: NEUTRAL_ID,
                garrison_count: 0,
                ruined: true,
            },
        );
        client.apply_delta(&enc.build_delta(&world, &fow)).unwrap();
        let b_rescout = client.buildings[&900];
        assert_eq!(b_rescout.team, NEUTRAL_ID);
        assert_eq!(b_rescout.owner, NEUTRAL_ID);
        assert_eq!(b_rescout.garrison_count, 0);
        assert_ne!(b_rescout.flags & BLDG_FLAG_RUINED, 0);
    }

    #[test]
    fn lost_friendly_civilian_building_in_shroud_shows_unoccupied_in_delta_encoder() {
        use rts_sim::types::NEUTRAL_ID;

        let (w, h) = (32u16, 32u16);
        let mut fow = vec![FowState::Unexplored as u8; (w * h) as usize];
        // Team 0 occupies civilian building 901 while visible
        for z in 10..24 {
            for x in 10..24 {
                fow[z * (w as usize) + x] = FowState::Visible as u8;
            }
        }
        let civ_own = QuantizedBuilding {
            entity_id: 901,
            kind: BuildingKind::CivilianSmall as u8,
            team: 0,
            owner: 0,
            pos_x: 32 * 16,
            pos_y: 0,
            pos_z: 32 * 16,
            hp: 900,
            build_progress: 255,
            garrison_count: 2,
            flags: BLDG_FLAG_ALIVE,
            footprint_x: 4,
            footprint_z: 4,
            look: 0,
        };
        let mut world = OmniscientTickView {
            tick: 1,
            map_width: w,
            map_height: h,
            buildings: vec![civ_own],
            ..Default::default()
        };

        let mut enc = ClientDeltaEncoder::new(0, 0);
        let mut client = ClientViewState::default();
        client
            .apply_baseline(&enc.build_baseline(&world, &fow))
            .unwrap();
        assert_eq!(client.buildings[&901].team, 0);
        assert_eq!(client.buildings[&901].garrison_count, 2);

        // Team 0 loses the building and it drops into Shroud (even if Team 1 moves in out of sight)
        for z in 10..24 {
            for x in 10..24 {
                fow[z * (w as usize) + x] = FowState::Shroud as u8;
            }
        }
        world.tick = 2;
        world.buildings[0].team = 1;
        world.buildings[0].owner = 1;
        world.buildings[0].garrison_count = 3;
        client.apply_delta(&enc.build_delta(&world, &fow)).unwrap();
        let b_lost = client.buildings[&901];
        assert_eq!(b_lost.team, NEUTRAL_ID);
        assert_eq!(b_lost.owner, NEUTRAL_ID);
        assert_eq!(b_lost.garrison_count, 0);
    }

    #[test]
    fn bridge_remembers_ruined_and_intact_state_in_fow_delta_encoder() {
        use rts_sim::sim::LastSeenCivState;
        use rts_sim::types::{BLDG_FLAG_RUINED, NEUTRAL_ID};
        use std::collections::BTreeMap;

        let (w, h) = (32u16, 32u16);
        let mut fow = vec![FowState::Unexplored as u8; (w * h) as usize];
        for z in 12..20 {
            for x in 12..20 {
                fow[z * (w as usize) + x] = FowState::Visible as u8;
            }
        }
        let bridge = QuantizedBuilding {
            entity_id: 950,
            kind: BuildingKind::Bridge as u8,
            team: NEUTRAL_ID,
            owner: NEUTRAL_ID,
            pos_x: 16 * 64,
            pos_y: 64,
            pos_z: 16 * 64,
            hp: 0,
            build_progress: 0,
            garrison_count: 0,
            flags: BLDG_FLAG_ALIVE | BLDG_FLAG_RUINED,
            footprint_x: 1,
            footprint_z: 1,
            look: 0,
        };
        let mut last_seen_t0 = BTreeMap::new();
        last_seen_t0.insert(
            950,
            LastSeenCivState {
                team: NEUTRAL_ID,
                owner: NEUTRAL_ID,
                garrison_count: 0,
                ruined: true,
            },
        );
        let mut team_last_seen_civ = BTreeMap::new();
        team_last_seen_civ.insert(0u8, last_seen_t0);

        let mut world = OmniscientTickView {
            tick: 1,
            map_width: w,
            map_height: h,
            buildings: vec![bridge],
            team_last_seen_civ,
            ..Default::default()
        };

        // 1. Live visible ruined bridge
        let mut enc = ClientDeltaEncoder::new(0, 0);
        let mut client = ClientViewState::default();
        client
            .apply_baseline(&enc.build_baseline(&world, &fow))
            .unwrap();
        assert_ne!(client.buildings[&950].flags & BLDG_FLAG_RUINED, 0);
        assert_eq!(client.buildings[&950].build_progress, 0);

        // 2. Drop into Shroud and repair live bridge out of sight: must STAY ruined in FoW!
        for z in 12..20 {
            for x in 12..20 {
                fow[z * (w as usize) + x] = FowState::Shroud as u8;
            }
        }
        world.tick = 2;
        world.buildings[0].flags = BLDG_FLAG_ALIVE;
        world.buildings[0].hp = 2200;
        world.buildings[0].build_progress = 255;
        client.apply_delta(&enc.build_delta(&world, &fow)).unwrap();
        let b_shroud = client.buildings[&950];
        assert_ne!(
            b_shroud.flags & BLDG_FLAG_RUINED,
            0,
            "broken bridge must stay ruined in FoW instead of resetting to non-broken"
        );
        assert_eq!(b_shroud.build_progress, 0);
        assert_eq!(b_shroud.hp, 0);

        // 3. Reconnect while in Shroud also retains ruined state.
        let mut fresh_enc = ClientDeltaEncoder::new(NO_PLAYER, 0);
        let mut fresh_view = ClientViewState::default();
        fresh_view
            .apply_baseline(&fresh_enc.build_baseline(&world, &fow))
            .unwrap();
        assert_ne!(fresh_view.buildings[&950].flags & BLDG_FLAG_RUINED, 0);
        assert_eq!(fresh_view.buildings[&950].hp, 0);
        assert_eq!(fresh_view.buildings[&950].build_progress, 0);

        // 4. Midpoint Unexplored, but abutment seen -> last_seen still surfaces the bridge!
        for cell in &mut fow {
            *cell = FowState::Unexplored as u8;
        }
        world.tick = 3;
        world.team_last_seen_civ.get_mut(&0).unwrap().insert(
            950,
            LastSeenCivState {
                team: NEUTRAL_ID,
                owner: NEUTRAL_ID,
                garrison_count: 0,
                ruined: false,
            },
        );
        world.buildings[0].flags = BLDG_FLAG_ALIVE | BLDG_FLAG_RUINED;
        world.buildings[0].hp = 0;
        world.buildings[0].build_progress = 0;
        let mut recon_enc = ClientDeltaEncoder::new(0, 0);
        let mut recon_view = ClientViewState::default();
        recon_view
            .apply_baseline(&recon_enc.build_baseline(&world, &fow))
            .unwrap();
        let b_abut = recon_view.buildings[&950];
        assert_eq!(b_abut.flags & BLDG_FLAG_RUINED, 0);
        assert_eq!(b_abut.build_progress, 255);

        // 5. Re-scout midpoint -> updates live to ruined.
        for z in 12..20 {
            for x in 12..20 {
                fow[z * (w as usize) + x] = FowState::Visible as u8;
            }
        }
        world.tick = 4;
        world.team_last_seen_civ.get_mut(&0).unwrap().insert(
            950,
            LastSeenCivState {
                team: NEUTRAL_ID,
                owner: NEUTRAL_ID,
                garrison_count: 0,
                ruined: true,
            },
        );
        client.apply_delta(&enc.build_delta(&world, &fow)).unwrap();
        assert_ne!(client.buildings[&950].flags & BLDG_FLAG_RUINED, 0);
        assert_eq!(client.buildings[&950].build_progress, 0);
    }

    #[test]
    fn match_start_carries_the_map_layout() {
        let msg = ServerMessage::MatchStart {
            map_seed: 346977,
            map_width: 256,
            map_height: 256,
            tick_hz: DEFAULT_TICK_HZ,
            your_player_id: 0,
            your_team_id: 0,
            is_spectator: false,
            reconnect_token: 0xDEAD_BEEF,
            unit_cap: 100,
            roster: vec![
                PlayerRosterEntry {
                    player_id: 0,
                    team_id: 0,
                    is_ai: false,
                    name: "Host".to_string(),
                },
                PlayerRosterEntry {
                    player_id: 1,
                    team_id: 1,
                    is_ai: true,
                    name: "Bot 2".to_string(),
                },
                PlayerRosterEntry {
                    player_id: 2,
                    team_id: 2,
                    is_ai: true,
                    name: "Bot 3".to_string(),
                },
                PlayerRosterEntry {
                    player_id: 3,
                    team_id: 3,
                    is_ai: true,
                    name: "Bot 4".to_string(),
                },
            ],
            team_count: 4,
            map: MapId::Farmland,
            layout: vec![7; 20_000],
            tile_hash: u64::MAX - 1,
        };
        let encoded = msg.encode();
        let decoded = ServerMessage::decode(&encoded).expect("decode MatchStart");
        assert_eq!(decoded, msg);
        assert!(
            ServerMessage::decode(&encoded[..encoded.len() - 8]).is_err(),
            "cut off frame"
        );
    }

    #[test]
    fn lobby_json_map_size_helpers_and_legacy_backwards_compat() {
        assert_eq!(default_map_size_for_players(2), "small");
        assert_eq!(default_map_size_for_players(3), "medium");
        assert_eq!(default_map_size_for_players(8), "medium");
        assert_eq!(default_map_size_for_players(9), "large");
        assert_eq!(default_map_size_for_players(16), "large");
        assert_eq!(default_map_size_for_players(17), "huge");
        assert_eq!(default_map_size_for_players(32), "huge");

        assert_eq!(map_size_dimensions("small"), (192, 192));
        assert_eq!(map_size_dimensions("medium"), (256, 256));
        assert_eq!(map_size_dimensions("large"), (320, 320));
        assert_eq!(map_size_dimensions("huge"), (384, 384));
        assert_eq!(map_size_dimensions("unknown"), (256, 256));

        assert_eq!(normalize_map_size(Some(" LARGE "), "small"), "large");
        assert_eq!(normalize_map_size(None, "small"), "small");
        assert_eq!(normalize_map_size(Some("bogus"), "huge"), "huge");

        assert_eq!(map_size_from_dims(192, 192), "small");
        assert_eq!(map_size_from_dims(256, 256), "medium");
        assert_eq!(map_size_from_dims(320, 320), "large");
        assert_eq!(map_size_from_dims(384, 384), "huge");

        // Legacy JSON payloads omitting map_size/map_width/map_height/ai_difficulty must deserialize cleanly!
        let legacy_create =
            r#"{"type":"create_match","match_name":"Old","max_players":4,"commander_name":"A"}"#;
        let parsed_create = ClientLobbyMsg::from_json(legacy_create).expect("legacy create_match");
        assert!(matches!(
            parsed_create,
            ClientLobbyMsg::CreateMatch {
                map_size: None,
                ai_difficulty: None,
                ..
            }
        ));

        let legacy_update = r#"{"type":"update_lobby_settings","team_count":2}"#;
        let parsed_update =
            ClientLobbyMsg::from_json(legacy_update).expect("legacy update_lobby_settings");
        assert!(matches!(
            parsed_update,
            ClientLobbyMsg::UpdateLobbySettings {
                map_size: None,
                ai_difficulty: None,
                ..
            }
        ));

        let brutal_update = r#"{"type":"update_lobby_settings","ai_difficulty":3}"#;
        let parsed_brutal =
            ClientLobbyMsg::from_json(brutal_update).expect("brutal update_lobby_settings");
        assert!(matches!(
            parsed_brutal,
            ClientLobbyMsg::UpdateLobbySettings {
                ai_difficulty: Some(3),
                ..
            }
        ));

        let legacy_detail = r#"{"type":"lobby_detail","match_id":1,"match_name":"Old","host_client_id":1,"your_client_id":1,"map_seed":42,"team_count":2,"map_type":"Farmland","max_players":4,"slots":[],"spectators":[],"connected_humans":[]}"#;
        let parsed_detail = ServerLobbyMsg::from_json(legacy_detail).expect("legacy lobby_detail");
        assert!(matches!(
            parsed_detail,
            ServerLobbyMsg::LobbyDetail {
                ai_difficulty: 1,
                ..
            }
        ));

        let legacy_session = r#"{"type":"match_session","match_id":1,"match_name":"Old","player_id":0,"team_id":0,"map_seed":42,"reconnect_token":"99"}"#;
        let parsed_session =
            ServerLobbyMsg::from_json(legacy_session).expect("legacy match_session");
        match parsed_session {
            ServerLobbyMsg::MatchSession {
                map_size,
                map_width,
                map_height,
                ..
            } => {
                assert_eq!(map_size, "medium");
                assert_eq!((map_width, map_height), (256, 256));
            }
            other => panic!("unexpected: {other:?}"),
        }
    }

    #[test]
    fn suppression_flag_packs_and_replicates_for_friendly_and_visible_enemy() {
        use rts_sim::types::{UNIT_FLAG_HOLD_FIRE, UNIT_FLAG_LOF_BLOCKED};

        // pack_unit_wire_flags strips client-local SELECTED and packs SUPPRESSED -> 0x0100
        let packed_sel_only = pack_unit_wire_flags(UNIT_FLAG_ALIVE | UNIT_FLAG_SELECTED);
        assert_eq!(packed_sel_only & WIRE_UNIT_FLAG_SUPPRESSED, 0);

        let packed_sup =
            pack_unit_wire_flags(UNIT_FLAG_ALIVE | UNIT_FLAG_SELECTED | SIM_UNIT_FLAG_SUPPRESSED);
        assert_ne!(packed_sup & WIRE_UNIT_FLAG_SUPPRESSED, 0);

        let (w, h) = (64u16, 64u16);
        let fow = vec![FowState::Visible as u8; (w as usize) * (h as usize)];
        let mut world = OmniscientTickView {
            tick: 10,
            map_width: w,
            map_height: h,
            units: vec![
                make_unit(
                    1,
                    UnitKind::Infantry,
                    0,
                    20.0,
                    20.0,
                    UNIT_FLAG_ALIVE
                        | UNIT_FLAG_HOLD_FIRE
                        | UNIT_FLAG_LOF_BLOCKED
                        | SIM_UNIT_FLAG_SUPPRESSED,
                ),
                make_unit(2, UnitKind::Tank, 1, 24.0, 20.0, UNIT_FLAG_ALIVE),
            ],
            ..Default::default()
        };

        // Baseline: Team 0 sees own unit suppressed; Team 1 sees visible Team 0 unit suppressed
        // while Team 0's private HOLD_FIRE / LOF_BLOCKED flags remain strictly masked!
        let mut enc0 = ClientDeltaEncoder::new(0, 0);
        let mut enc1 = ClientDeltaEncoder::new(1, 1);
        let mut view0 = ClientViewState::default();
        let mut view1 = ClientViewState::default();
        view0
            .apply_baseline(&enc0.build_baseline(&world, &fow))
            .unwrap();
        view1
            .apply_baseline(&enc1.build_baseline(&world, &fow))
            .unwrap();

        assert_ne!(view0.units[&1].flags & WIRE_UNIT_FLAG_SUPPRESSED, 0);
        assert_eq!(view0.units[&2].flags & WIRE_UNIT_FLAG_SUPPRESSED, 0);
        assert_ne!(view1.units[&1].flags & WIRE_UNIT_FLAG_SUPPRESSED, 0);
        assert_eq!(view1.units[&1].flags & (UNIT_FLAG_HOLD_FIRE as u16), 0);
        assert_eq!(view1.units[&1].flags & (UNIT_FLAG_LOF_BLOCKED as u16), 0);

        // Delta: Unit 2 becomes suppressed and Unit 1 clears suppression
        world.tick = 11;
        world.units[0].flags = pack_unit_wire_flags(UNIT_FLAG_ALIVE | UNIT_FLAG_HOLD_FIRE);
        world.units[1].flags = pack_unit_wire_flags(UNIT_FLAG_ALIVE | SIM_UNIT_FLAG_SUPPRESSED);

        let d0 = enc0.build_delta(&world, &fow);
        let d1 = enc1.build_delta(&world, &fow);
        view0.apply_delta(&d0).unwrap();
        view1.apply_delta(&d1).unwrap();

        assert_eq!(view0.units[&1].flags & WIRE_UNIT_FLAG_SUPPRESSED, 0);
        assert_ne!(view0.units[&2].flags & WIRE_UNIT_FLAG_SUPPRESSED, 0);
        assert_eq!(view1.units[&1].flags & WIRE_UNIT_FLAG_SUPPRESSED, 0);
        assert_ne!(view1.units[&2].flags & WIRE_UNIT_FLAG_SUPPRESSED, 0);
    }

    #[test]
    fn artillery_wire_command_flare_fow_routing_and_cooldown_roundtrip() {
        // 1. Exact wire layout check for NetCommand::ArtilleryCall (0x17, f32 x, f32 z)
        let cmd_msg = ClientMessage::PlayerCommand {
            client_seq: 42,
            flags: 0,
            command: NetCommand::ArtilleryCall {
                x: 112.5,
                z: 196.25,
            },
        };
        let cmd_bytes = cmd_msg.encode();
        // 1 (OP_C_PLAYER_COMMAND=0x03) + 4 (seq) + 1 (flags) + 1 (0x17) + 4 (x) + 4 (z) = 15 bytes
        assert_eq!(cmd_bytes.len(), 15);
        assert_eq!(cmd_bytes[0], 0x03);
        assert_eq!(cmd_bytes[6], 0x17);
        assert_eq!(ClientMessage::decode(&cmd_bytes).unwrap(), cmd_msg);

        // 2. Exact scatter radius quantization (quarter-tile precision matching netClient.ts)
        assert_eq!(quantize_scatter_radius(7.5), 30);
        assert!((dequantize_scatter_radius(30) - 7.5).abs() < 1e-6);
        assert_eq!(quantize_scatter_radius(18.0), 72);
        assert!((dequantize_scatter_radius(72) - 18.0).abs() < 1e-6);

        // 3. Flare FoW routing: calling team sees flare unconditionally (even in Shroud),
        //    enemy team sees flare ONLY when tile is FowState::Visible!
        let (w, h) = (64u16, 64u16);
        let mut fow_t0 = vec![FowState::Shroud as u8; (w as usize) * (h as usize)];
        let mut fow_t1 = vec![FowState::Shroud as u8; (w as usize) * (h as usize)];
        // Team 1 has live vision ONLY on (12, 12), NOT on (40, 40)
        fow_t1[12 * (w as usize) + 12] = FowState::Visible as u8;
        fow_t0[12 * (w as usize) + 12] = FowState::Visible as u8;

        let mut world = OmniscientTickView {
            tick: 10,
            map_width: w,
            map_height: h,
            ..Default::default()
        };
        let mut enc0 = ClientDeltaEncoder::new(0, 0);
        let mut enc1 = ClientDeltaEncoder::new(1, 1);
        let mut view0 = ClientViewState::default();
        let mut view1 = ClientViewState::default();
        view0
            .apply_baseline(&enc0.build_baseline(&world, &fow_t0))
            .unwrap();
        view1
            .apply_baseline(&enc1.build_baseline(&world, &fow_t1))
            .unwrap();

        world.tick = 11;
        world.artillery_flares = vec![
            // Visible flare at (12, 12) -> BOTH Team 0 (caller) and Team 1 (live vision) must receive it
            ArtilleryFlareFxEvent {
                team: 0,
                player_id: 0,
                pos_x: quantize_coord(12.5),
                pos_y: quantize_height(1.0),
                pos_z: quantize_coord(12.5),
                scatter_radius_q4: quantize_scatter_radius(7.5),
                is_visible: 1,
            },
            // Shroud flare at (40, 40) -> Team 0 (caller) receives it, Team 1 (in shroud) MUST NOT
            ArtilleryFlareFxEvent {
                team: 0,
                player_id: 0,
                pos_x: quantize_coord(40.5),
                pos_y: quantize_height(1.0),
                pos_z: quantize_coord(40.5),
                scatter_radius_q4: quantize_scatter_radius(18.0),
                is_visible: 0,
            },
        ];
        world.player_artillery_cooldowns = vec![(0, 60.0)];

        let d0 = enc0.build_delta(&world, &fow_t0);
        let d1 = enc1.build_delta(&world, &fow_t1);

        // Wire roundtrip both deltas
        let d0_rt = match ServerMessage::decode(
            &ServerMessage::DeltaSnapshot(Box::new(d0.clone())).encode(),
        )
        .unwrap()
        {
            ServerMessage::DeltaSnapshot(d) => *d,
            other => panic!("unexpected: {other:?}"),
        };
        assert_eq!(d0_rt, d0);
        assert_eq!(d0_rt.artillery_flares.len(), 2);
        assert_eq!(d0_rt.artillery_cooldown_sec, Some(60.0));

        assert_eq!(d1.artillery_flares.len(), 1);
        assert_eq!(d1.artillery_flares[0].pos_x, quantize_coord(12.5));
        assert_eq!(d1.artillery_cooldown_sec, None);

        view0.apply_delta(&d0_rt).unwrap();
        view1.apply_delta(&d1).unwrap();
        assert_eq!(view0.artillery_cooldown_sec, Some(60.0));
        assert_eq!(view1.last_artillery_flares.len(), 1);

        // Cooldown expires back to 0.0 -> emits Some(0.0) once, then None on subsequent ticks!
        world.tick = 12;
        world.artillery_flares.clear();
        world.player_artillery_cooldowns.clear();
        let d0_done = enc0.build_delta(&world, &fow_t0);
        assert_eq!(d0_done.artillery_cooldown_sec, Some(0.0));
        view0.apply_delta(&d0_done).unwrap();
        assert_eq!(view0.artillery_cooldown_sec, Some(0.0));

        world.tick = 13;
        let d0_idle = enc0.build_delta(&world, &fow_t0);
        assert_eq!(d0_idle.artillery_cooldown_sec, None);
    }

    #[test]
    fn smoke_wire_command_flare_cooldown_and_clouds_roundtrip() {
        // 1. Exact wire layout check for NetCommand::SmokeCall (0x18, f32 x, f32 z)
        let cmd_msg = ClientMessage::PlayerCommand {
            client_seq: 99,
            flags: 0,
            command: NetCommand::SmokeCall { x: 84.5, z: 132.25 },
        };
        let cmd_bytes = cmd_msg.encode();
        // 1 (OP_C_PLAYER_COMMAND=0x03) + 4 (seq) + 1 (flags) + 1 (0x18) + 4 (x) + 4 (z) = 15 bytes
        assert_eq!(cmd_bytes.len(), 15);
        assert_eq!(cmd_bytes[0], 0x03);
        assert_eq!(cmd_bytes[6], 0x18);
        assert_eq!(ClientMessage::decode(&cmd_bytes).unwrap(), cmd_msg);

        // 2. ArtilleryFlareFxEvent packed byte layout: bit 0 = isVisible, bit 1 = strikeKind (1=smoke)
        assert_eq!(ArtilleryFlareFxEvent::pack_flags(false, false), 0x00);
        assert_eq!(ArtilleryFlareFxEvent::pack_flags(true, false), 0x01);
        assert_eq!(ArtilleryFlareFxEvent::pack_flags(false, true), 0x02);
        assert_eq!(ArtilleryFlareFxEvent::pack_flags(true, true), 0x03);
        let smoke_flare = ArtilleryFlareFxEvent {
            team: 0,
            player_id: 0,
            pos_x: quantize_coord(12.5),
            pos_y: quantize_height(1.0),
            pos_z: quantize_coord(12.5),
            scatter_radius_q4: quantize_scatter_radius(11.25),
            is_visible: ArtilleryFlareFxEvent::pack_flags(true, true),
        };
        assert!(smoke_flare.target_was_visible());
        assert!(smoke_flare.is_smoke_strike());
        let mut w_fl = WireWriter::default();
        smoke_flare.encode(&mut w_fl);
        assert_eq!(w_fl.as_slice().len(), 10);
        assert_eq!(w_fl.as_slice()[9], 0x03);

        // 3. QuantizedSmokeCloud exact 8-byte layout matching netClient.ts
        let cloud_vis = QuantizedSmokeCloud {
            pos_x: quantize_coord(12.5),
            pos_z: quantize_coord(14.0),
            radius_q4: quantize_scatter_radius(7.0),
            remaining_ds: quantize_smoke_remaining(24.7),
            flags: 0,
        };
        assert_eq!(cloud_vis.radius_q4, 28);
        assert_eq!(cloud_vis.remaining_ds, 247);
        assert!((dequantize_smoke_remaining(cloud_vis.remaining_ds) - 24.7).abs() < 1e-4);
        let mut w_sc = WireWriter::default();
        cloud_vis.encode(&mut w_sc);
        assert_eq!(w_sc.as_slice().len(), 8);

        // 4. FoW filtering for smoke clouds + cooldown & expiry transitions
        let (w, h) = (64u16, 64u16);
        let mut fow_t0 = vec![FowState::Unexplored as u8; (w as usize) * (h as usize)];
        let mut fow_t1 = vec![FowState::Unexplored as u8; (w as usize) * (h as usize)];
        // Team 0 explores [0..20, 0..20] (Shroud/Visible); Team 1 only explores [0..16, 0..16]
        for z in 0..20 {
            for x in 0..20 {
                fow_t0[z * (w as usize) + x] = FowState::Visible as u8;
            }
        }
        for z in 0..16 {
            for x in 0..16 {
                fow_t1[z * (w as usize) + x] = FowState::Shroud as u8;
            }
        }
        // Cloud 1 at (12.5, 14.0) r=7 -> visible to both Team 0 (Visible) and Team 1 (Shroud)
        // Cloud 2 at (22.0, 14.0) r=7 -> center is Unexplored for Team 1, but edge (x=15.0) touches Team 1 Shroud!
        // Cloud 3 at (50.0, 50.0) r=7 -> completely in Unexplored for both -> MUST be culled!
        let cloud_edge = QuantizedSmokeCloud {
            pos_x: quantize_coord(22.0),
            pos_z: quantize_coord(14.0),
            radius_q4: quantize_scatter_radius(7.0),
            remaining_ds: quantize_smoke_remaining(20.0),
            flags: 0,
        };
        let cloud_hidden = QuantizedSmokeCloud {
            pos_x: quantize_coord(50.0),
            pos_z: quantize_coord(50.0),
            radius_q4: quantize_scatter_radius(7.0),
            remaining_ds: quantize_smoke_remaining(20.0),
            flags: 0,
        };

        let mut world = OmniscientTickView {
            tick: 10,
            map_width: w,
            map_height: h,
            ..Default::default()
        };
        let mut enc0 = ClientDeltaEncoder::new(0, 0);
        let mut enc1 = ClientDeltaEncoder::new(1, 1);
        let mut view0 = ClientViewState::default();
        let mut view1 = ClientViewState::default();
        view0
            .apply_baseline(&enc0.build_baseline(&world, &fow_t0))
            .unwrap();
        view1
            .apply_baseline(&enc1.build_baseline(&world, &fow_t1))
            .unwrap();

        // Tick 11: smoke cooldown active + clouds active
        world.tick = 11;
        world.artillery_flares = vec![smoke_flare];
        world.player_smoke_cooldowns = vec![(0, 30.0)];
        world.smoke_clouds = vec![cloud_vis, cloud_edge, cloud_hidden];

        let d0 = enc0.build_delta(&world, &fow_t0);
        let d1 = enc1.build_delta(&world, &fow_t1);

        // Full wire round-trip
        let d0_rt = match ServerMessage::decode(
            &ServerMessage::DeltaSnapshot(Box::new(d0.clone())).encode(),
        )
        .unwrap()
        {
            ServerMessage::DeltaSnapshot(d) => *d,
            other => panic!("unexpected: {other:?}"),
        };
        assert_eq!(d0_rt, d0);
        assert_eq!(d0_rt.artillery_cooldown_sec, Some(0.0));
        assert_eq!(d0_rt.smoke_cooldown_sec, Some(30.0));
        assert_eq!(d0_rt.smoke_clouds.as_ref().unwrap().len(), 2);
        // Team 1 also sees both cloud_vis (center in shroud) and cloud_edge (edge overlaps shroud), NOT cloud_hidden
        assert_eq!(d1.smoke_clouds.as_ref().unwrap().len(), 2);
        assert_eq!(d1.smoke_cooldown_sec, Some(0.0));

        view0.apply_delta(&d0_rt).unwrap();
        view1.apply_delta(&d1).unwrap();
        assert_eq!(view0.smoke_cooldown_sec, Some(30.0));
        assert_eq!(view0.smoke_clouds.len(), 2);
        assert_eq!(view1.smoke_clouds.len(), 2);

        // Tick 12: smoke clouds expire + cooldown expires -> emits Some(vec![]) once so client clears SmokeCloudCount!
        world.tick = 12;
        world.artillery_flares.clear();
        world.player_smoke_cooldowns.clear();
        world.smoke_clouds.clear();
        let d0_clear = enc0.build_delta(&world, &fow_t0);
        assert_eq!(d0_clear.smoke_cooldown_sec, Some(0.0));
        assert_eq!(d0_clear.smoke_clouds, Some(Vec::new()));
        let d0_clear_rt = match ServerMessage::decode(
            &ServerMessage::DeltaSnapshot(Box::new(d0_clear.clone())).encode(),
        )
        .unwrap()
        {
            ServerMessage::DeltaSnapshot(d) => *d,
            other => panic!("unexpected: {other:?}"),
        };
        assert_eq!(d0_clear_rt, d0_clear);
        view0.apply_delta(&d0_clear_rt).unwrap();
        assert_eq!(view0.smoke_cooldown_sec, Some(0.0));
        assert!(view0.smoke_clouds.is_empty());

        // Tick 13: routine idle tick -> all trailing fields omitted (None)
        world.tick = 13;
        let d0_idle = enc0.build_delta(&world, &fow_t0);
        assert_eq!(d0_idle.artillery_cooldown_sec, None);
        assert_eq!(d0_idle.smoke_cooldown_sec, None);
        assert_eq!(d0_idle.smoke_clouds, None);
    }

    #[test]
    fn fortify_progress_reaches_clients() {
        let mut u = make_unit(1, UnitKind::Infantry, 0, 10.0, 10.0, UNIT_FLAG_ALIVE);
        u.rocket_count = 128;
        let sight = TeamSight::new(1, &[], 0, 0);
        assert_eq!(sight.mask_unit(u).rocket_count, 128);
        u.kind = UnitKind::Tank as u8;
        assert_eq!(sight.mask_unit(u).rocket_count, 0);
    }

    #[test]
    fn flattened_crops_are_sent_once_to_those_who_know_them() {
        let mut world = OmniscientTickView {
            tick: 1,
            map_width: 16,
            map_height: 16,
            ..Default::default()
        };
        let fow = vec![FowState::Visible as u8; 256];
        world.team_flattened_crops = [
            (0, vec![20, 4, 5]),
            (1, vec![]),
            (OMNISCIENT_TEAM, vec![4, 5, 20]),
        ]
        .into();
        let mut clients: Vec<_> = [0, 1, OMNISCIENT_TEAM]
            .map(|team| (ClientDeltaEncoder::new(0, team), ClientViewState::default()))
            .into();
        for (encoder, view) in &mut clients {
            view.apply_baseline(&encoder.build_baseline(&world, &fow))
                .unwrap();
        }
        let known =
            |view: &ClientViewState| view.flattened_crops.iter().copied().collect::<Vec<_>>();
        assert_eq!(known(&clients[0].1), [4, 5, 20]);
        assert!(known(&clients[1].1).is_empty());
        assert_eq!(known(&clients[2].1), [4, 5, 20]);

        world.tick = 2;
        world.team_flattened_crops.get_mut(&1).unwrap().push(5);
        let sent: Vec<_> = clients
            .iter_mut()
            .map(|(encoder, view)| {
                let delta = encoder.build_delta(&world, &fow);
                view.apply_delta(&delta).unwrap();
                delta.flattened_crops
            })
            .collect();
        assert_eq!(sent, [vec![], TileRun::cover(&[5]), vec![]]);
        assert_eq!(known(&clients[1].1), [5]);

        // A spectator who switches teams forgets what the first one knew.
        let (encoder, view) = &mut clients[2];
        encoder.set_viewer_team(1);
        view.apply_baseline(&encoder.build_baseline(&world, &fow))
            .unwrap();
        assert_eq!(known(view), [5]);
    }
}
