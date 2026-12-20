//! End-to-end WebSocket integration tests for `rts-server`.

use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use rts_proto::{
    quantize_coord, ClientMessage, ClientRole, ClientViewState, LobbyConfigData, NetCommand,
    PingKind, ServerMessage, AUTO_TEAM, OMNISCIENT_TEAM, PROTOCOL_VERSION,
};
use rts_server::{GameServer, ReplayReader, ServerConfig};
use tokio::time::timeout;
use tokio_tungstenite::{connect_async, tungstenite::Message};

type WsStream = tokio_tungstenite::WebSocketStream<
    tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>,
>;

async fn send_msg(ws: &mut WsStream, msg: &ClientMessage) {
    ws.send(Message::Binary(msg.encode().into()))
        .await
        .expect("send ws binary message");
}

async fn recv_msg(ws: &mut WsStream) -> ServerMessage {
    let frame = timeout(Duration::from_secs(5), async {
        loop {
            match ws.next().await {
                Some(Ok(Message::Binary(data))) => {
                    return ServerMessage::decode(&data).expect("decode server message");
                }
                Some(Ok(_)) => continue,
                other => panic!("unexpected ws stream item: {other:?}"),
            }
        }
    })
    .await
    .expect("timed out waiting for server message");
    frame
}

async fn recv_until_match_start_and_baseline(
    ws: &mut WsStream,
) -> (u8, u8, u64, ClientViewState) {
    let mut player_id = 255u8;
    let mut team_id = 255u8;
    let mut token = 0u64;
    let mut view = ClientViewState::default();
    let mut got_start = false;

    for _ in 0..32 {
        match recv_msg(ws).await {
            ServerMessage::LobbyState { .. } => {}
            ServerMessage::MatchStart {
                your_player_id,
                your_team_id,
                reconnect_token,
                ..
            } => {
                player_id = your_player_id;
                team_id = your_team_id;
                token = reconnect_token;
                got_start = true;
            }
            ServerMessage::FullBaselineSnapshot(base) => {
                assert!(got_start, "received baseline before MatchStart");
                view.apply_baseline(&base).expect("apply baseline");
                return (player_id, team_id, token, view);
            }
            other => panic!("unexpected message before baseline: {other:?}"),
        }
    }
    panic!("never received MatchStart + FullBaselineSnapshot");
}

#[tokio::test]
async fn live_ws_match_fow_isolation_reconnect_spectator_and_zstd_replay() {
    let cfg = ServerConfig {
        bind_addr: "127.0.0.1:0".parse().unwrap(),
        tick_interval: Duration::from_millis(10),
        default_lobby: LobbyConfigData {
            map_seed: 1337,
            map_width: 256,
            map_height: 256,
            team_count: 2,
            max_players: 4,
            unit_cap_per_player: 50,
            ai_backfill: true,
            ai_difficulty: 1,
            ..LobbyConfigData::default()
        },
        record_replay: true,
        replay_keyframe_interval: 10,
        ..ServerConfig::default()
    };

    let server = GameServer::spawn(cfg).await.expect("spawn server");
    let url = server.ws_url();

    // Connect 2 human players on opposing teams
    let (mut p0, _) = connect_async(&url).await.expect("connect p0");
    send_msg(
        &mut p0,
        &ClientMessage::JoinLobby {
            protocol_version: PROTOCOL_VERSION,
            role: ClientRole::Player,
            preferred_team: 0,
            reconnect_token: 0,
            player_name: "Alpha".to_string(),
        },
    )
    .await;
    let lobby0 = recv_msg(&mut p0).await;
    assert!(matches!(
        lobby0,
        ServerMessage::LobbyState {
            your_player_id: 0,
            your_team_id: 0,
            is_host: true,
            ..
        }
    ));

    let (mut p1, _) = connect_async(&url).await.expect("connect p1");
    send_msg(
        &mut p1,
        &ClientMessage::JoinLobby {
            protocol_version: PROTOCOL_VERSION,
            role: ClientRole::Player,
            preferred_team: 1,
            reconnect_token: 0,
            player_name: "Bravo".to_string(),
        },
    )
    .await;
    let _ = recv_msg(&mut p0).await; // updated LobbyState
    let lobby1 = recv_msg(&mut p1).await;
    assert!(matches!(
        lobby1,
        ServerMessage::LobbyState {
            your_player_id: 1,
            your_team_id: 1,
            is_host: false,
            ..
        }
    ));

    // Host configures 4-slot 2v2 with AI backfill and starts the match
    send_msg(
        &mut p0,
        &ClientMessage::LobbyConfig {
            config: LobbyConfigData {
                map_seed: 1337,
                map_width: 256,
                map_height: 256,
                team_count: 2,
                max_players: 4,
                unit_cap_per_player: 50,
                ai_backfill: true,
                ai_difficulty: 1,
                ..LobbyConfigData::default()
            },
            start_match: true,
        },
    )
    .await;

    let (pid0, tid0, tok0, mut view0) = recv_until_match_start_and_baseline(&mut p0).await;
    let (pid1, tid1, _tok1, mut view1) = recv_until_match_start_and_baseline(&mut p1).await;
    assert_eq!((pid0, tid0), (0, 0));
    assert_eq!((pid1, tid1), (1, 1));
    assert_ne!(tok0, 0);

    // Zero-leakage FoW check: at match start across a 256x256 map, Team 0 MUST NOT see Team 1's units!
    assert!(
        !view0.units.is_empty(),
        "team 0 must see its own starting units"
    );
    assert!(
        view0.units.values().all(|u| u.team == 0),
        "FoW LEAK: team 0 saw enemy units at spawn: {:?}",
        view0.units
    );
    assert!(
        view1.units.values().all(|u| u.team == 1),
        "FoW LEAK: team 1 saw enemy units at spawn"
    );

    // Issue a real movement command from Player 0 and receive several deltas
    let my_unit_ids: Vec<u32> = view0
        .units
        .values()
        .filter(|u| u.owner == 0)
        .map(|u| u.entity_id)
        .collect();
    assert!(!my_unit_ids.is_empty());
    send_msg(
        &mut p0,
        &ClientMessage::PlayerCommand {
            client_seq: 1,
            flags: 0,
            command: NetCommand::Move {
                unit_ids: my_unit_ids.clone(),
                x: 64.0,
                z: 192.0,
            },
        },
    )
    .await;

    // Send a Team 0 ping; verify Team 0 receives it and Team 1 does NOT
    send_msg(
        &mut p0,
        &ClientMessage::TeamPing {
            ping_kind: PingKind::Attack,
            x: quantize_coord(128.0),
            z: quantize_coord(128.0),
        },
    )
    .await;

    let mut saw_team0_ping = false;
    let mut deltas0 = 0usize;
    while deltas0 < 12 {
        match recv_msg(&mut p0).await {
            ServerMessage::DeltaSnapshot(d) => {
                view0.apply_delta(&d).expect("apply p0 delta");
                send_msg(&mut p0, &ClientMessage::SnapshotAck { ack_tick: d.tick }).await;
                deltas0 += 1;
            }
            ServerMessage::TeamPingBroadcast {
                sender_player_id,
                team_id,
                ..
            } => {
                assert_eq!(sender_player_id, 0);
                assert_eq!(team_id, 0);
                saw_team0_ping = true;
            }
            _ => {}
        }
    }
    assert!(saw_team0_ping, "team 0 should receive its own ping");

    // Verify Team 1 never received Team 0's ping while receiving deltas
    for _ in 0..8 {
        match recv_msg(&mut p1).await {
            ServerMessage::DeltaSnapshot(d) => {
                view1.apply_delta(&d).expect("apply p1 delta");
            }
            ServerMessage::TeamPingBroadcast { team_id, .. } => {
                panic!("Team 1 leaked ping from team {team_id}");
            }
            _ => {}
        }
    }

    // Attach a live mid-match Spectator (omniscient)
    let (mut spec, _) = connect_async(&url).await.expect("connect spectator");
    send_msg(
        &mut spec,
        &ClientMessage::JoinLobby {
            protocol_version: PROTOCOL_VERSION,
            role: ClientRole::Spectator,
            preferred_team: AUTO_TEAM,
            reconnect_token: 0,
            player_name: "Observer".to_string(),
        },
    )
    .await;
    let (_spid, stid, _stok, spec_view) = recv_until_match_start_and_baseline(&mut spec).await;
    assert_eq!(stid, OMNISCIENT_TEAM);
    let has_t0 = spec_view.units.values().any(|u| u.team == 0);
    let has_t1 = spec_view.units.values().any(|u| u.team == 1);
    assert!(has_t0 && has_t1, "omniscient spectator must see both teams");

    // Switch spectator to Team 0 FoW view -> hidden Team 1 units must immediately disappear!
    send_msg(&mut spec, &ClientMessage::SetSpectatorView { team_id: 0 }).await;
    let mut switched = false;
    for _ in 0..16 {
        if let ServerMessage::FullBaselineSnapshot(base) = recv_msg(&mut spec).await {
            let mut tv = ClientViewState::default();
            tv.apply_baseline(&base).unwrap();
            assert_eq!(tv.viewer_team, 0);
            assert!(
                tv.units.values().all(|u| u.team == 0),
                "spectator switched to team 0 must not see hidden team 1 units"
            );
            switched = true;
            break;
        }
    }
    assert!(switched, "spectator should receive fresh baseline on view switch");

    // Mid-match DISCONNECT and RECONNECT Player 0 using reconnect_token!
    drop(p0);
    tokio::time::sleep(Duration::from_millis(80)).await;

    let (mut p0_re, _) = connect_async(&url).await.expect("reconnect p0");
    send_msg(
        &mut p0_re,
        &ClientMessage::JoinLobby {
            protocol_version: PROTOCOL_VERSION,
            role: ClientRole::Player,
            preferred_team: 0,
            reconnect_token: tok0,
            player_name: "Alpha".to_string(),
        },
    )
    .await;
    let (rpid, rtid, rtok, mut recon_view) = recv_until_match_start_and_baseline(&mut p0_re).await;
    assert_eq!((rpid, rtid, rtok), (0, 0, tok0));
    assert!(recon_view.tick > view0.tick, "reconnected at newer tick");
    assert!(
        recon_view.units.values().all(|u| u.team == 0),
        "reconnected client must still obey team FoW"
    );
    assert!(
        recon_view.players.contains_key(&0),
        "reconnected baseline must restore player economy"
    );

    // Continue receiving deltas cleanly after reconnect
    for _ in 0..5 {
        if let ServerMessage::DeltaSnapshot(d) = recv_msg(&mut p0_re).await {
            recon_view.apply_delta(&d).expect("apply post-reconnect delta");
        }
    }

    // Verify authoritative World inspection handle
    let world_tick = server.with_world(|w| w.tick).expect("world exists");
    assert!(world_tick >= 15);

    // Shutdown cleanly and verify recorded Zstd replay + keyframe scrubbing!
    let report = server.shutdown().await;
    assert_eq!(report.metrics.reconnects_completed, 1);
    assert!(report.metrics.ticks_executed >= 15);
    assert!(report.metrics.p99_tick_ms() < 50.0);

    let replay_bytes = report.replay_bytes.expect("replay bytes recorded");
    let reader = ReplayReader::from_zstd_bytes(&replay_bytes).expect("decode zstd replay");
    let summary = reader.verify_integrity().expect("verify replay integrity");
    assert_eq!(summary.map_seed, 1337);
    assert!(summary.keyframe_count >= 2);
    assert!(summary.checkpoint_count >= 2);
    assert!(summary.command_count >= 1);
    let mid_tick = summary.last_tick / 2;
    let scrubbed = reader.scrub_to_tick(mid_tick).expect("scrub midpoint");
    assert_eq!(scrubbed.tick, mid_tick);

    // Extract forkable WorldCheckpoint (.oastate) from live match replay and resume stepping!
    let (cp_tick, cp_bytes) = reader
        .extract_checkpoint_at(mid_tick)
        .expect("extract checkpoint at mid_tick");
    assert_eq!(cp_tick, mid_tick);
    let mut forked_world =
        rts_sim::World::from_checkpoint_bytes(&cp_bytes).expect("load extracted .oastate");
    assert_eq!(forked_world.tick, mid_tick);
    forked_world.step();
    assert_eq!(forked_world.tick, mid_tick + 1);

    // Verify CLI --verify-replay and --extract-checkpoint flags end-to-end on real files
    let tmp_dir = std::env::temp_dir().join(format!("oa_replay_cli_test_{}", std::process::id()));
    std::fs::create_dir_all(&tmp_dir).expect("create temp dir");
    let replay_file = tmp_dir.join("match.oareplay");
    let out_state = tmp_dir.join("slice.oastate");
    std::fs::write(&replay_file, &replay_bytes).expect("write temp replay");

    let bin = env!("CARGO_BIN_EXE_rts-server");
    let verify_out = std::process::Command::new(bin)
        .args(["--verify-replay", replay_file.to_str().unwrap()])
        .output()
        .expect("run --verify-replay");
    assert!(
        verify_out.status.success(),
        "--verify-replay failed: {}",
        String::from_utf8_lossy(&verify_out.stderr)
    );

    let extract_out = std::process::Command::new(bin)
        .args([
            "--extract-checkpoint",
            replay_file.to_str().unwrap(),
            "--tick",
            &mid_tick.to_string(),
            "--out",
            out_state.to_str().unwrap(),
        ])
        .output()
        .expect("run --extract-checkpoint");
    assert!(
        extract_out.status.success(),
        "--extract-checkpoint failed: {}",
        String::from_utf8_lossy(&extract_out.stderr)
    );
    let cli_bytes = std::fs::read(&out_state).expect("read extracted .oastate");
    let cli_world =
        rts_sim::World::from_checkpoint_bytes(&cli_bytes).expect("load CLI extracted .oastate");
    assert_eq!(cli_world.tick, mid_tick);

    // Verify CLI --export-bug-report and --inspect-bug-report round-trip
    let bug_file = tmp_dir.join("report.oabug.json");
    let export_out = std::process::Command::new(bin)
        .args([
            "--export-bug-report",
            replay_file.to_str().unwrap(),
            "--tick",
            &mid_tick.to_string(),
            "--out",
            bug_file.to_str().unwrap(),
        ])
        .output()
        .expect("run --export-bug-report");
    assert!(
        export_out.status.success(),
        "--export-bug-report failed: {}",
        String::from_utf8_lossy(&export_out.stderr)
    );

    let inspect_out = std::process::Command::new(bin)
        .args(["--inspect-bug-report", bug_file.to_str().unwrap()])
        .output()
        .expect("run --inspect-bug-report");
    assert!(
        inspect_out.status.success(),
        "--inspect-bug-report failed: {}",
        String::from_utf8_lossy(&inspect_out.stderr)
    );

    // Enrich bug report with description, git_commit, and PNG screenshot, then test --extract-screenshot
    let sample_png = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 9, 8, 7, 6];
    let mut enriched =
        rts_proto::BugReportBundle::from_json(&std::fs::read_to_string(&bug_file).unwrap())
            .expect("parse exported bug report");
    enriched = enriched.with_details(
        "CLI screenshot extraction test",
        Some(rts_proto::encode_base64(&sample_png)),
        Some("deadbee".to_string()),
    );
    std::fs::write(&bug_file, enriched.to_json_pretty().unwrap()).expect("write enriched");
    let png_out = tmp_dir.join("extracted.png");
    let inspect_png_out = std::process::Command::new(bin)
        .args([
            "--inspect-bug-report",
            bug_file.to_str().unwrap(),
            "--extract-screenshot",
            png_out.to_str().unwrap(),
        ])
        .output()
        .expect("run --inspect-bug-report --extract-screenshot");
    assert!(
        inspect_png_out.status.success(),
        "--inspect-bug-report --extract-screenshot failed: {}",
        String::from_utf8_lossy(&inspect_png_out.stderr)
    );
    let stdout_str = String::from_utf8_lossy(&inspect_png_out.stdout);
    assert!(stdout_str.contains("Description: CLI screenshot extraction test"));
    assert!(stdout_str.contains("commit=deadbee"));
    assert_eq!(std::fs::read(&png_out).unwrap(), sample_png);

    let _ = std::fs::remove_dir_all(&tmp_dir);
}

#[tokio::test]
async fn lobby_supports_32_players_4_teams_8v8v8v8() {
    let cfg = ServerConfig {
        bind_addr: "127.0.0.1:0".parse().unwrap(),
        tick_interval: Duration::from_millis(10),
        default_lobby: LobbyConfigData {
            map_seed: 2026,
            map_width: 256,
            map_height: 256,
            team_count: 4,
            max_players: 32,
            unit_cap_per_player: 45,
            ai_backfill: true,
            ai_difficulty: 1,
            ..LobbyConfigData::default()
        },
        record_replay: false,
        ..ServerConfig::default()
    };

    let server = GameServer::spawn(cfg).await.expect("spawn 32p server");
    let url = server.ws_url();

    // Join 4 humans (1 per team) and backfill remaining 28 slots with AI = 32 players (8v8v8v8)!
    let mut clients = Vec::new();
    for i in 0..4u8 {
        let (mut ws, _) = connect_async(&url).await.expect("connect");
        send_msg(
            &mut ws,
            &ClientMessage::JoinLobby {
                protocol_version: PROTOCOL_VERSION,
                role: ClientRole::Player,
                preferred_team: i,
                reconnect_token: 0,
                player_name: format!("Cmdr{i}"),
            },
        )
        .await;
        clients.push(ws);
    }

    // Host starts the 32-player 8v8v8v8 match
    send_msg(
        &mut clients[0],
        &ClientMessage::LobbyConfig {
            config: LobbyConfigData {
                map_seed: 2026,
                map_width: 256,
                map_height: 256,
                team_count: 4,
                max_players: 32,
                unit_cap_per_player: 45,
                ai_backfill: true,
                ai_difficulty: 1,
                ..LobbyConfigData::default()
            },
            start_match: true,
        },
    )
    .await;

    for (idx, ws) in clients.iter_mut().enumerate() {
        let (pid, tid, _tok, view) = recv_until_match_start_and_baseline(ws).await;
        assert_eq!(pid, idx as u8);
        assert_eq!(tid, idx as u8);
        assert!(
            view.units.values().all(|u| u.team == tid),
            "team {tid} saw enemy units at spawn"
        );
    }

    let (player_count, team_counts) = server
        .with_world(|w| {
            let mut tc = [0usize; 4];
            for p in &w.players {
                tc[p.team_id as usize] += 1;
            }
            (w.players.len(), tc)
        })
        .expect("world running");
    assert_eq!(player_count, 32);
    assert_eq!(team_counts, [8, 8, 8, 8]);

    let report = server.shutdown().await;
    assert!(report.metrics.match_started);
}

#[tokio::test]
async fn lobby_config_selects_specific_ai_backfill_profile() {
    let cfg = ServerConfig {
        bind_addr: "127.0.0.1:0".parse().unwrap(),
        tick_interval: Duration::from_millis(10),
        default_lobby: LobbyConfigData {
            map_seed: 909,
            team_count: 2,
            max_players: 2,
            ai_backfill: true,
            ai_profile: "opus_med".to_string(),
            ..LobbyConfigData::default()
        },
        record_replay: false,
        ..ServerConfig::default()
    };

    let server = GameServer::spawn(cfg).await.expect("spawn server");
    let url = server.ws_url();

    let (mut host, _) = connect_async(&url).await.expect("connect host");
    send_msg(
        &mut host,
        &ClientMessage::JoinLobby {
            protocol_version: PROTOCOL_VERSION,
            role: ClientRole::Player,
            preferred_team: 0,
            reconnect_token: 0,
            player_name: "Host".to_string(),
        },
    )
    .await;

    match recv_msg(&mut host).await {
        ServerMessage::LobbyState { config, .. } => {
            assert_eq!(config.ai_profile, "opus_med");
        }
        other => panic!("expected LobbyState, got {other:?}"),
    }

    // Host switches backfill AI to "sonnet_high" and starts the match
    send_msg(
        &mut host,
        &ClientMessage::LobbyConfig {
            config: LobbyConfigData {
                map_seed: 909,
                team_count: 2,
                max_players: 2,
                ai_backfill: true,
                ai_profile: "sonnet_high".to_string(),
                ..LobbyConfigData::default()
            },
            start_match: true,
        },
    )
    .await;

    let mut saw_updated_lobby = false;
    let mut view = ClientViewState::default();
    for _ in 0..16 {
        match recv_msg(&mut host).await {
            ServerMessage::LobbyState { config, .. } => {
                assert_eq!(config.ai_profile, "sonnet_high");
                saw_updated_lobby = true;
            }
            ServerMessage::MatchStart { roster, .. } => {
                assert_eq!(roster.len(), 2);
                assert!(roster[1].is_ai);
                assert!(
                    roster[1].name.contains("Sonnet High"),
                    "expected AI roster name to reflect Sonnet High, got {}",
                    roster[1].name
                );
            }
            ServerMessage::FullBaselineSnapshot(base) => {
                view.apply_baseline(&base).expect("apply baseline");
                break;
            }
            other => panic!("unexpected msg: {other:?}"),
        }
    }
    assert!(saw_updated_lobby);

    // Step a few ticks and verify server instantiated BotProfile::SonnetHigh
    for _ in 0..5 {
        if let ServerMessage::DeltaSnapshot(d) = recv_msg(&mut host).await {
            view.apply_delta(&d).expect("apply delta");
        }
    }

    let report = server.shutdown().await;
    assert_eq!(
        report.metrics.active_bot_profiles,
        vec![(1, 1, "sonnet_high".to_string())]
    );
    assert!(report.metrics.ticks_executed >= 5);
}
