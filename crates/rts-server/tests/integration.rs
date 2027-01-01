//! End-to-end WebSocket integration tests for `rts-server`.

use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use rts_ai::BotProfile;
use rts_proto::{
    quantize_coord, ClientLobbyMsg, ClientMessage, ClientViewState, NetCommand, PingKind,
    ServerLobbyMsg, ServerMessage, SlotAssignTarget, SlotOccupant, NO_PLAYER, OMNISCIENT_TEAM,
    SUPPORTED_MAP_TYPES,
};
use rts_server::{
    GameServer, ReplayReader, ReplayStorage, ServerConfig, TlsConfig, WebAssetsConfig,
    DEFAULT_EMPTY_MATCH_GRACE_SECS,
};
use rts_sim::map_layout::MapLayout;
use rts_sim::types::MAP_TEAM_COUNTS;
use tokio::time::timeout;
use tokio_tungstenite::{connect_async, tungstenite::Message};

type WsStream =
    tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>;

async fn send_msg(ws: &mut WsStream, msg: &ClientMessage) {
    ws.send(Message::Binary(msg.encode().into()))
        .await
        .expect("send ws binary message");
}

async fn recv_raw_msg(ws: &mut WsStream) -> ServerMessage {
    timeout(Duration::from_secs(5), async {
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
    .expect("timed out waiting for server message")
}

async fn recv_msg(ws: &mut WsStream) -> ServerMessage {
    timeout(Duration::from_secs(5), async {
        loop {
            match recv_raw_msg(ws).await {
                ServerMessage::LobbyJson { .. } => continue,
                other => return other,
            }
        }
    })
    .await
    .expect("timed out waiting for non-lobby-json server message")
}

/// The next tick's snapshot, skipping anything else such as bot thoughts.
async fn recv_delta(ws: &mut WsStream) -> Box<rts_proto::DeltaSnapshot> {
    loop {
        if let ServerMessage::DeltaSnapshot(delta) = recv_msg(ws).await {
            return delta;
        }
    }
}

async fn send_lobby_json(ws: &mut WsStream, msg: &ClientLobbyMsg) {
    send_msg(ws, &ClientMessage::lobby_json(msg)).await;
}

async fn recv_lobby_json(ws: &mut WsStream) -> ServerLobbyMsg {
    timeout(Duration::from_secs(5), async {
        loop {
            if let ServerMessage::LobbyJson { json } = recv_raw_msg(ws).await {
                match ServerLobbyMsg::from_json(&json).expect("parse ServerLobbyMsg") {
                    ServerLobbyMsg::ServerInfo { .. } => continue,
                    other => return other,
                }
            }
        }
    })
    .await
    .expect("timed out waiting for ServerLobbyMsg")
}

async fn recv_lobby_detail(ws: &mut WsStream) -> ServerLobbyMsg {
    timeout(Duration::from_secs(5), async {
        loop {
            let msg = recv_lobby_json(ws).await;
            if matches!(msg, ServerLobbyMsg::LobbyDetail { .. }) {
                return msg;
            }
        }
    })
    .await
    .expect("timed out waiting for LobbyDetail")
}

/// Hosts a match, and returns its ID once the server has confirmed the lobby.
async fn host_match(ws: &mut WsStream, max_players: u8, team_count: u8, map_seed: u64) -> u32 {
    send_lobby_json(
        ws,
        &ClientLobbyMsg::CreateMatch {
            match_name: "Test Match".to_string(),
            max_players,
            commander_name: "Host".to_string(),
            map_seed: Some(map_seed),
            team_count: Some(team_count),
            map_type: None,
            map_size: Some("medium".to_string()),
            ai_difficulty: None,
        },
    )
    .await;
    match recv_lobby_detail(ws).await {
        ServerLobbyMsg::LobbyDetail { match_id, .. } => match_id,
        other => panic!("expected LobbyDetail, got {other:?}"),
    }
}

/// Joins an open lobby and moves to `slot_index`, or to the spectators if that is `None`.
async fn join_lobby_slot(ws: &mut WsStream, match_id: u32, name: &str, slot_index: Option<u8>) {
    send_lobby_json(
        ws,
        &ClientLobbyMsg::JoinLobby {
            match_id,
            commander_name: name.to_string(),
        },
    )
    .await;
    let seat = match slot_index {
        Some(slot_index) => ClientLobbyMsg::TakeSlot { slot_index },
        None => ClientLobbyMsg::Spectate,
    };
    send_lobby_json(ws, &seat).await;
    for _ in 0..8 {
        let ServerLobbyMsg::LobbyDetail {
            your_client_id,
            slots,
            spectators,
            ..
        } = recv_lobby_detail(ws).await
        else {
            unreachable!()
        };
        let seated = match slot_index {
            Some(i) => matches!(
                slots[i as usize].occupant,
                SlotOccupant::Human { client_id, .. } if client_id == your_client_id
            ),
            None => spectators.iter().any(|s| s.client_id == your_client_id),
        };
        if seated {
            return;
        }
    }
    panic!("{name} never reached slot {slot_index:?}");
}

async fn recv_until_match_start_and_baseline(ws: &mut WsStream) -> (u8, u8, u64, ClientViewState) {
    let mut player_id = 255u8;
    let mut team_id = 255u8;
    let mut token = 0u64;
    let mut view = ClientViewState::default();
    let mut got_start = false;

    for _ in 0..32 {
        match recv_msg(ws).await {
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
        unit_cap_per_player: 50,
        record_replay: true,
        replay_keyframe_interval: 10,
        ..ServerConfig::default()
    };

    let server = GameServer::spawn(cfg).await.expect("spawn server");
    let url = server.ws_url();

    // Two humans on opposing teams of a 2v2, an omniscient spectator, and bots in the other slots
    let (mut p0, _) = connect_async(&url).await.expect("connect p0");
    let (mut p1, _) = connect_async(&url).await.expect("connect p1");
    let (mut spec, _) = connect_async(&url).await.expect("connect spectator");
    let match_id = host_match(&mut p0, 4, 2, 1337).await;
    join_lobby_slot(&mut p1, match_id, "Bravo", Some(2)).await;
    join_lobby_slot(&mut spec, match_id, "Observer", None).await;
    let refill_spectators_slot = ClientLobbyMsg::AssignSlot {
        slot_index: 1,
        occupant: SlotAssignTarget::Bot {
            profile: "neon_high".to_string(),
        },
    };
    send_lobby_json(&mut p0, &refill_spectators_slot).await;
    send_lobby_json(&mut p0, &ClientLobbyMsg::StartMatch).await;

    let (pid0, tid0, tok0, mut view0) = recv_until_match_start_and_baseline(&mut p0).await;
    let (pid1, tid1, _tok1, mut view1) = recv_until_match_start_and_baseline(&mut p1).await;
    assert_eq!((pid0, tid0), (0, 0));
    assert_eq!((pid1, tid1), (2, 1));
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

    let (_spid, stid, _stok, spec_view) = recv_until_match_start_and_baseline(&mut spec).await;
    assert_eq!(stid, OMNISCIENT_TEAM);
    let has_t0 = spec_view.units.values().any(|u| u.team == 0);
    let has_t1 = spec_view.units.values().any(|u| u.team == 1);
    assert!(has_t0 && has_t1, "omniscient spectator must see both teams");

    // Switch spectator to Team 0 FoW view -> hidden Team 1 units must immediately disappear!
    // Drain any pre-switch DeltaSnapshots queued while we were reading from p0/p1.
    send_msg(&mut spec, &ClientMessage::SetSpectatorView { team_id: 0 }).await;
    let base = timeout(Duration::from_secs(5), async {
        loop {
            if let ServerMessage::FullBaselineSnapshot(base) = recv_msg(&mut spec).await {
                return base;
            }
        }
    })
    .await
    .expect("spectator should receive fresh baseline on view switch");
    let mut tv = ClientViewState::default();
    tv.apply_baseline(&base).unwrap();
    assert_eq!(tv.viewer_team, 0);
    assert!(
        tv.units.values().all(|u| u.team == 0),
        "spectator switched to team 0 must not see hidden team 1 units"
    );

    // Mid-match DISCONNECT and RECONNECT Player 0 using reconnect_token!
    drop(p0);
    tokio::time::sleep(Duration::from_millis(80)).await;

    let (mut p0_re, _) = connect_async(&url).await.expect("reconnect p0");
    send_lobby_json(
        &mut p0_re,
        &ClientLobbyMsg::RejoinMatch {
            match_id,
            reconnect_token: tok0.to_string(),
            commander_name: None,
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
            recon_view
                .apply_delta(&d)
                .expect("apply post-reconnect delta");
        }
    }

    // Verify authoritative World inspection handle
    let world_tick = server
        .with_match_world(match_id, |w| w.tick)
        .expect("world exists");
    assert!(world_tick >= 15);

    // Shutdown cleanly and verify recorded Zstd replay + keyframe scrubbing!
    let report = server.shutdown().await;
    assert_eq!(report.metrics.reconnects_completed, 1);
    assert!(report.metrics.ticks_executed >= 15);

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

    // Verify CLI replay and bugreport subcommands end-to-end on real files
    let tmp_dir = std::env::temp_dir().join(format!("oa_replay_cli_test_{}", std::process::id()));
    std::fs::create_dir_all(&tmp_dir).expect("create temp dir");
    let replay_file = tmp_dir.join("match.oareplay");
    let out_state = tmp_dir.join("slice.oastate");
    std::fs::write(&replay_file, &replay_bytes).expect("write temp replay");

    let bin = env!("CARGO_BIN_EXE_rts-server");
    let verify_out = std::process::Command::new(bin)
        .args(["replay", "verify", replay_file.to_str().unwrap()])
        .output()
        .expect("run replay verify");
    assert!(
        verify_out.status.success(),
        "replay verify failed: {}",
        String::from_utf8_lossy(&verify_out.stderr)
    );

    let scrub_out = std::process::Command::new(bin)
        .args([
            "replay",
            "scrub",
            replay_file.to_str().unwrap(),
            "--tick",
            &mid_tick.to_string(),
        ])
        .output()
        .expect("run replay scrub");
    assert!(
        scrub_out.status.success(),
        "replay scrub failed: {}",
        String::from_utf8_lossy(&scrub_out.stderr)
    );

    let extract_out = std::process::Command::new(bin)
        .args([
            "replay",
            "extract-checkpoint",
            replay_file.to_str().unwrap(),
            "--tick",
            &mid_tick.to_string(),
            "--out",
            out_state.to_str().unwrap(),
        ])
        .output()
        .expect("run replay extract-checkpoint");
    assert!(
        extract_out.status.success(),
        "replay extract-checkpoint failed: {}",
        String::from_utf8_lossy(&extract_out.stderr)
    );
    let cli_bytes = std::fs::read(&out_state).expect("read extracted .oastate");
    let cli_world =
        rts_sim::World::from_checkpoint_bytes(&cli_bytes).expect("load CLI extracted .oastate");
    assert_eq!(cli_world.tick, mid_tick);

    // Verify CLI bugreport export and inspect round-trip
    let bug_file = tmp_dir.join("report.oabug.json");
    let export_out = std::process::Command::new(bin)
        .args([
            "bugreport",
            "export",
            replay_file.to_str().unwrap(),
            "--tick",
            &mid_tick.to_string(),
            "--out",
            bug_file.to_str().unwrap(),
        ])
        .output()
        .expect("run bugreport export");
    assert!(
        export_out.status.success(),
        "bugreport export failed: {}",
        String::from_utf8_lossy(&export_out.stderr)
    );

    let inspect_out = std::process::Command::new(bin)
        .args(["bugreport", "inspect", bug_file.to_str().unwrap()])
        .output()
        .expect("run bugreport inspect");
    assert!(
        inspect_out.status.success(),
        "bugreport inspect failed: {}",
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
            "bugreport",
            "inspect",
            bug_file.to_str().unwrap(),
            "--extract-screenshot",
            png_out.to_str().unwrap(),
        ])
        .output()
        .expect("run bugreport inspect --extract-screenshot");
    assert!(
        inspect_png_out.status.success(),
        "bugreport inspect --extract-screenshot failed: {}",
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
        unit_cap_per_player: 45,
        record_replay: false,
        ..ServerConfig::default()
    };

    let server = GameServer::spawn(cfg).await.expect("spawn 32p server");
    let url = server.ws_url();

    // 4 humans (1 per team) and bots in the other 28 slots = 32 players (8v8v8v8)!
    let mut clients = Vec::new();
    for _ in 0..4 {
        clients.push(connect_async(&url).await.expect("connect").0);
    }
    let match_id = host_match(&mut clients[0], 32, 4, 2026).await;
    for i in 1..4u8 {
        let name = format!("Cmdr{i}");
        join_lobby_slot(&mut clients[i as usize], match_id, &name, Some(8 * i)).await;
    }
    send_lobby_json(&mut clients[0], &ClientLobbyMsg::StartMatch).await;

    for (idx, ws) in clients.iter_mut().enumerate() {
        let (pid, tid, _tok, view) = recv_until_match_start_and_baseline(ws).await;
        assert_eq!(pid, 8 * idx as u8);
        assert_eq!(tid, idx as u8);
        assert!(
            view.units.values().all(|u| u.team == tid),
            "team {tid} saw enemy units at spawn"
        );
    }

    let (player_count, team_counts) = server
        .with_match_world(match_id, |w| {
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
async fn host_selects_a_specific_ai_profile_for_a_slot() {
    let cfg = ServerConfig {
        bind_addr: "127.0.0.1:0".parse().unwrap(),
        tick_interval: Duration::from_millis(10),
        record_replay: false,
        ..ServerConfig::default()
    };

    let server = GameServer::spawn(cfg).await.expect("spawn server");
    let url = server.ws_url();

    let (mut host, _) = connect_async(&url).await.expect("connect host");
    host_match(&mut host, 2, 2, 909).await;
    send_lobby_json(
        &mut host,
        &ClientLobbyMsg::AssignSlot {
            slot_index: 1,
            occupant: SlotAssignTarget::Bot {
                profile: "sonnet_high".to_string(),
            },
        },
    )
    .await;
    send_lobby_json(&mut host, &ClientLobbyMsg::StartMatch).await;

    let ServerMessage::MatchStart { roster, .. } = recv_msg(&mut host).await else {
        panic!("expected MatchStart");
    };
    assert_eq!(roster.len(), 2);
    assert!(roster[1].is_ai);
    assert!(
        roster[1].name.contains("Sonnet High"),
        "expected AI roster name to reflect Sonnet High, got {}",
        roster[1].name
    );
    let mut view = ClientViewState::default();
    let ServerMessage::FullBaselineSnapshot(base) = recv_msg(&mut host).await else {
        panic!("expected baseline");
    };
    view.apply_baseline(&base).expect("apply baseline");

    // Step a few ticks and verify server instantiated BotProfile::SonnetHigh
    for _ in 0..5 {
        let d = recv_delta(&mut host).await;
        view.apply_delta(&d).expect("apply delta");
    }

    let report = server.shutdown().await;
    assert_eq!(
        report.metrics.active_bot_profiles,
        vec![(1, 1, "sonnet_high".to_string())]
    );
    assert!(report.metrics.ticks_executed >= 5);
}

#[tokio::test]
async fn server_says_which_commit_it_was_built_from_before_anything_else() {
    for allow_any in [false, true] {
        let server = GameServer::spawn(ServerConfig {
            bind_addr: "127.0.0.1:0".parse().unwrap(),
            allow_any_version: allow_any,
            ..ServerConfig::default()
        })
        .await
        .expect("spawn server");
        let (mut ws, _) = connect_async(&server.ws_url()).await.expect("connect");
        let ServerMessage::LobbyJson { json } = recv_raw_msg(&mut ws).await else {
            panic!("the first message is not about the lobby");
        };
        let ServerLobbyMsg::ServerInfo {
            git_commit,
            allow_any_version,
        } = ServerLobbyMsg::from_json(&json).expect("parse ServerLobbyMsg")
        else {
            panic!("the first message is not server_info: {json}");
        };
        assert_eq!(git_commit, rts_server::GIT_COMMIT);
        assert_eq!(allow_any_version, allow_any);
    }
}

#[tokio::test]
async fn multi_match_concurrent_lobbies_max_matches_and_slot_reclamation() {
    let cfg = ServerConfig {
        bind_addr: "127.0.0.1:0".parse().unwrap(),
        tick_interval: Duration::from_millis(10),
        max_matches: 2,
        empty_match_grace: Duration::from_millis(60),
        record_replay: false,
        ..ServerConfig::default()
    };

    let server = GameServer::spawn(cfg).await.expect("spawn server");
    let url = server.ws_url();

    // Connect 3 clients; every client immediately receives `lobby_list` on connect
    let (mut c1, _) = connect_async(&url).await.expect("connect c1");
    let (mut c2, _) = connect_async(&url).await.expect("connect c2");
    let (mut c3, _) = connect_async(&url).await.expect("connect c3");

    match recv_lobby_json(&mut c1).await {
        ServerLobbyMsg::LobbyList {
            max_matches,
            active_matches,
            lobbies,
        } => {
            assert_eq!(max_matches, 2);
            assert_eq!(active_matches, 0);
            assert!(lobbies.is_empty());
        }
        other => panic!("expected initial LobbyList, got {other:?}"),
    }
    let _ = recv_lobby_json(&mut c2).await;
    let _ = recv_lobby_json(&mut c3).await;

    // Client 1 creates Match 1 (4 players, seed 101)
    send_lobby_json(
        &mut c1,
        &ClientLobbyMsg::CreateMatch {
            match_name: "Match One".to_string(),
            max_players: 4,
            commander_name: "IronBadger".to_string(),
            map_seed: Some(101),
            team_count: Some(2),
            map_type: Some("Farmland".to_string()),
            map_size: None,
            ai_difficulty: None,
        },
    )
    .await;

    let match1_id = match recv_lobby_detail(&mut c1).await {
        ServerLobbyMsg::LobbyDetail {
            match_id,
            match_name,
            map_seed,
            slots,
            ..
        } => {
            assert_eq!(match_name, "Match One");
            assert_eq!(map_seed, 101);
            assert_eq!(slots.len(), 4);
            assert_eq!(slots[0].team_id, 0);
            assert_eq!(slots[1].team_id, 0);
            assert_eq!(slots[2].team_id, 1);
            assert_eq!(slots[3].team_id, 1);
            match_id
        }
        other => panic!("expected LobbyDetail, got {other:?}"),
    };

    // Client 2 creates Match 2 (4 players, seed 202)
    send_lobby_json(
        &mut c2,
        &ClientLobbyMsg::CreateMatch {
            match_name: "Match Two".to_string(),
            max_players: 4,
            commander_name: "AmberFalcon".to_string(),
            map_seed: Some(202),
            team_count: Some(2),
            map_type: Some("Urban Desert".to_string()),
            map_size: None,
            ai_difficulty: None,
        },
    )
    .await;

    let match2_id = match recv_lobby_detail(&mut c2).await {
        ServerLobbyMsg::LobbyDetail {
            match_id, map_seed, ..
        } => {
            assert_ne!(match_id, match1_id);
            assert_eq!(map_seed, 202);
            match_id
        }
        other => panic!("expected LobbyDetail for match 2, got {other:?}"),
    };

    // Client 3 tries to create Match 3 while max_matches=2 -> cleanly rejected!
    send_lobby_json(
        &mut c3,
        &ClientLobbyMsg::CreateMatch {
            match_name: "Match Three".to_string(),
            max_players: 2,
            commander_name: "SwiftOtter".to_string(),
            map_seed: Some(303),
            team_count: Some(2),
            map_type: None,
            map_size: None,
            ai_difficulty: None,
        },
    )
    .await;

    loop {
        match recv_lobby_json(&mut c3).await {
            ServerLobbyMsg::LobbyList { .. } => continue,
            ServerLobbyMsg::LobbyError { code, .. } => {
                assert_eq!(code, "server_full");
                break;
            }
            other => panic!("expected server_full error, got {other:?}"),
        }
    }

    // Start BOTH matches concurrently and verify both tick independently!
    send_lobby_json(&mut c1, &ClientLobbyMsg::StartMatch).await;
    send_lobby_json(&mut c2, &ClientLobbyMsg::StartMatch).await;

    let (pid1, tid1, _tok1, mut view1) = recv_until_match_start_and_baseline(&mut c1).await;
    let (pid2, tid2, _tok2, mut view2) = recv_until_match_start_and_baseline(&mut c2).await;
    assert_eq!((pid1, tid1), (0, 0));
    assert_eq!((pid2, tid2), (0, 0));

    for _ in 0..6 {
        let d = recv_delta(&mut c1).await;
        view1.apply_delta(&d).expect("apply m1 delta");
        let d = recv_delta(&mut c2).await;
        view2.apply_delta(&d).expect("apply m2 delta");
    }
    assert!(view1.tick >= 4);
    assert!(view2.tick >= 4);
    assert_eq!(server.active_match_count(), 2);

    // Disconnect all humans from Match 1 -> slot must be cleanly reclaimed!
    drop(c1);
    for _ in 0..40 {
        if server.active_match_count() == 1 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    assert_eq!(
        server.active_match_count(),
        1,
        "match 1 should be reclaimed once all human clients disconnect"
    );

    // Now Client 3 CAN create Match 3 cleanly!
    send_lobby_json(
        &mut c3,
        &ClientLobbyMsg::CreateMatch {
            match_name: "Match Three Reclaimed".to_string(),
            max_players: 2,
            commander_name: "SwiftOtter".to_string(),
            map_seed: Some(303),
            team_count: Some(2),
            map_type: None,
            map_size: None,
            ai_difficulty: None,
        },
    )
    .await;
    match recv_lobby_detail(&mut c3).await {
        ServerLobbyMsg::LobbyDetail {
            match_name,
            map_seed,
            ..
        } => {
            assert_eq!(match_name, "Match Three Reclaimed");
            assert_eq!(map_seed, 303);
        }
        other => panic!("expected LobbyDetail after slot reclamation, got {other:?}"),
    }

    // Verify Match 2 is still alive and independent
    let m2_tick = server
        .with_match_world(match2_id, |w| w.tick)
        .expect("match 2 world still alive");
    assert!(m2_tick >= 4);

    let _ = server.shutdown().await;
}

#[tokio::test]
async fn lobby_slot_swap_take_slot_spectate_unoccupied_omit_and_host_transfer() {
    let cfg = ServerConfig {
        bind_addr: "127.0.0.1:0".parse().unwrap(),
        tick_interval: Duration::from_millis(10),
        max_matches: 4,
        record_replay: false,
        ..ServerConfig::default()
    };

    let server = GameServer::spawn(cfg).await.expect("spawn server");
    let url = server.ws_url();

    let (mut host, _) = connect_async(&url).await.expect("connect host");
    let (mut j1, _) = connect_async(&url).await.expect("connect j1");
    let (mut j2, _) = connect_async(&url).await.expect("connect j2");
    let _ = recv_lobby_json(&mut host).await;
    let _ = recv_lobby_json(&mut j1).await;
    let _ = recv_lobby_json(&mut j2).await;

    // 1. Host creates a 6-player lobby
    send_lobby_json(
        &mut host,
        &ClientLobbyMsg::CreateMatch {
            match_name: "Tactical Room".to_string(),
            max_players: 6,
            commander_name: "HostAlpha".to_string(),
            map_seed: Some(777),
            team_count: Some(2),
            map_type: None,
            map_size: None,
            ai_difficulty: None,
        },
    )
    .await;

    let (match_id, host_cid) = match recv_lobby_detail(&mut host).await {
        ServerLobbyMsg::LobbyDetail {
            match_id,
            host_client_id,
            your_client_id,
            slots,
            ..
        } => {
            assert_eq!(host_client_id, your_client_id);
            let teams: Vec<u8> = slots.iter().map(|s| s.team_id).collect();
            assert_eq!(teams, vec![0, 0, 0, 1, 1, 1]);
            (match_id, host_client_id)
        }
        other => panic!("expected LobbyDetail, got {other:?}"),
    };

    // 2. Host updates team_count -> 4 and verifies contiguous balanced blocks [0,0,1,1,2,3], then back to 2
    send_lobby_json(
        &mut host,
        &ClientLobbyMsg::UpdateLobbySettings {
            map_seed: Some(888),
            team_count: Some(4),
            map_type: None,
            map_size: None,
            match_name: None,
            ai_difficulty: None,
        },
    )
    .await;
    match recv_lobby_detail(&mut host).await {
        ServerLobbyMsg::LobbyDetail {
            map_seed,
            team_count,
            slots,
            ..
        } => {
            assert_eq!(map_seed, 888);
            assert_eq!(team_count, 4);
            let teams: Vec<u8> = slots.iter().map(|s| s.team_id).collect();
            assert_eq!(teams, vec![0, 0, 1, 1, 2, 3]);
        }
        other => panic!("expected LobbyDetail, got {other:?}"),
    }

    send_lobby_json(
        &mut host,
        &ClientLobbyMsg::UpdateLobbySettings {
            map_seed: None,
            team_count: Some(2),
            map_type: None,
            map_size: None,
            match_name: None,
            ai_difficulty: None,
        },
    )
    .await;
    let _ = recv_lobby_detail(&mut host).await;

    // 3. Joiner 1 joins -> auto-assigned to first bot slot (slot 1)
    send_lobby_json(
        &mut j1,
        &ClientLobbyMsg::JoinLobby {
            match_id,
            commander_name: "JoinerOne".to_string(),
        },
    )
    .await;
    let j1_cid = match recv_lobby_detail(&mut j1).await {
        ServerLobbyMsg::LobbyDetail {
            your_client_id,
            slots,
            ..
        } => {
            assert_eq!(
                slots[1].occupant,
                SlotOccupant::Human {
                    client_id: your_client_id,
                    name: "JoinerOne".to_string()
                }
            );
            your_client_id
        }
        other => panic!("expected LobbyDetail for j1, got {other:?}"),
    };
    let _ = recv_lobby_detail(&mut host).await;

    // 4. Host marks slots 2 and 4 Unoccupied, slot 3 = opus_med, slot 5 = sonnet_high
    for (idx, occ) in [
        (2, SlotAssignTarget::Unoccupied),
        (
            3,
            SlotAssignTarget::Bot {
                profile: "opus_med".to_string(),
            },
        ),
        (4, SlotAssignTarget::Unoccupied),
        (
            5,
            SlotAssignTarget::Bot {
                profile: "sonnet_high".to_string(),
            },
        ),
    ] {
        send_lobby_json(
            &mut host,
            &ClientLobbyMsg::AssignSlot {
                slot_index: idx,
                occupant: occ,
            },
        )
        .await;
        let _ = recv_lobby_detail(&mut host).await;
        let _ = recv_lobby_detail(&mut j1).await;
    }

    // 5. Joiner 2 joins -> auto-assigned to first UNOCCUPIED slot (slot 2)
    send_lobby_json(
        &mut j2,
        &ClientLobbyMsg::JoinLobby {
            match_id,
            commander_name: "JoinerTwo".to_string(),
        },
    )
    .await;
    let j2_cid = match recv_lobby_detail(&mut j2).await {
        ServerLobbyMsg::LobbyDetail {
            your_client_id,
            slots,
            ..
        } => {
            assert_eq!(
                slots[2].occupant,
                SlotOccupant::Human {
                    client_id: your_client_id,
                    name: "JoinerTwo".to_string()
                }
            );
            your_client_id
        }
        other => panic!("expected LobbyDetail for j2, got {other:?}"),
    };
    let _ = recv_lobby_detail(&mut host).await;
    let _ = recv_lobby_detail(&mut j1).await;

    // 6. CRITICAL: Host assigns Joiner 1 (in slot 1) to slot 2 (currently Joiner 2) -> SWAP!
    send_lobby_json(
        &mut host,
        &ClientLobbyMsg::AssignSlot {
            slot_index: 2,
            occupant: SlotAssignTarget::Human { client_id: j1_cid },
        },
    )
    .await;
    match recv_lobby_detail(&mut host).await {
        ServerLobbyMsg::LobbyDetail { slots, .. } => {
            assert_eq!(
                slots[1].occupant,
                SlotOccupant::Human {
                    client_id: j2_cid,
                    name: "JoinerTwo".to_string()
                }
            );
            assert_eq!(
                slots[2].occupant,
                SlotOccupant::Human {
                    client_id: j1_cid,
                    name: "JoinerOne".to_string()
                }
            );
        }
        other => panic!("expected LobbyDetail after swap, got {other:?}"),
    }
    let _ = recv_lobby_detail(&mut j1).await;
    let _ = recv_lobby_detail(&mut j2).await;

    // 7. Non-host Joiner 1 tries `take_slot(0)` (host's human slot) -> MUST fail (`slot_taken`)
    send_lobby_json(&mut j1, &ClientLobbyMsg::TakeSlot { slot_index: 0 }).await;
    match recv_lobby_json(&mut j1).await {
        ServerLobbyMsg::LobbyError { code, .. } => assert_eq!(code, "slot_taken"),
        other => panic!("expected slot_taken error, got {other:?}"),
    }

    // 8. Non-host Joiner 1 calls `take_slot(3)` (`opus_med` bot slot) -> swaps cleanly!
    send_lobby_json(&mut j1, &ClientLobbyMsg::TakeSlot { slot_index: 3 }).await;
    match recv_lobby_detail(&mut j1).await {
        ServerLobbyMsg::LobbyDetail { slots, .. } => {
            assert_eq!(
                slots[2].occupant,
                SlotOccupant::Bot {
                    profile: "opus_med".to_string()
                }
            );
            assert_eq!(
                slots[3].occupant,
                SlotOccupant::Human {
                    client_id: j1_cid,
                    name: "JoinerOne".to_string()
                }
            );
        }
        other => panic!("expected LobbyDetail after take_slot, got {other:?}"),
    }
    let _ = recv_lobby_detail(&mut host).await;
    let _ = recv_lobby_detail(&mut j2).await;

    // 9. Joiner 2 clicks `spectate` -> old slot 1 becomes Unoccupied, Joiner 2 moves to spectators
    send_lobby_json(&mut j2, &ClientLobbyMsg::Spectate).await;
    match recv_lobby_detail(&mut j2).await {
        ServerLobbyMsg::LobbyDetail {
            slots, spectators, ..
        } => {
            assert_eq!(slots[1].occupant, SlotOccupant::Unoccupied);
            assert_eq!(spectators.len(), 1);
            assert_eq!(spectators[0].client_id, j2_cid);
        }
        other => panic!("expected LobbyDetail after spectate, got {other:?}"),
    }
    let _ = recv_lobby_detail(&mut host).await;
    let _ = recv_lobby_detail(&mut j1).await;

    // 10. Host disconnects -> host automatically transfers to Joiner 1 (lowest occupied human slot)!
    assert_ne!(host_cid, j1_cid);
    drop(host);
    match recv_lobby_detail(&mut j1).await {
        ServerLobbyMsg::LobbyDetail {
            host_client_id,
            slots,
            ..
        } => {
            assert_eq!(host_client_id, j1_cid, "host must transfer to Joiner 1");
            assert_eq!(slots[0].occupant, SlotOccupant::Unoccupied);
        }
        other => panic!("expected LobbyDetail after host transfer, got {other:?}"),
    }
    let _ = recv_lobby_detail(&mut j2).await;

    // 11. New host (Joiner 1) sets slot 0 to `carbon_med` and starts match!
    // Occupied slots: 0 (T0, carbon_med), 2 (T0, opus_med), 3 (T1, JoinerOne), 5 (T1, sonnet_high)
    // Unoccupied slots: 1, 4 -> MUST be omitted from World!
    send_lobby_json(
        &mut j1,
        &ClientLobbyMsg::AssignSlot {
            slot_index: 0,
            occupant: SlotAssignTarget::Bot {
                profile: "carbon_med".to_string(),
            },
        },
    )
    .await;
    let _ = recv_lobby_detail(&mut j1).await;
    let _ = recv_lobby_detail(&mut j2).await;

    send_lobby_json(&mut j1, &ClientLobbyMsg::StartMatch).await;

    // Joiner 1 receives player MatchStart + Baseline (player_id = 2, team_id = 1)
    let (j1_pid, j1_tid, _tok, j1_view) = recv_until_match_start_and_baseline(&mut j1).await;
    assert_eq!((j1_pid, j1_tid), (2, 1));
    assert!(j1_view.units.values().all(|u| u.team == 1));

    // Joiner 2 (spectator) receives spectator MatchStart + omniscient Baseline!
    let (j2_pid, j2_tid, _tok2, j2_view) = recv_until_match_start_and_baseline(&mut j2).await;
    assert_eq!((j2_pid, j2_tid), (NO_PLAYER, OMNISCIENT_TEAM));
    assert!(j2_view.units.values().any(|u| u.team == 0));
    assert!(j2_view.units.values().any(|u| u.team == 1));

    // Verify authoritative World omitted the 2 Unoccupied slots (only 4 players spawned!)
    let player_teams: Vec<(u8, u8)> = server
        .with_match_world(match_id, |w| {
            w.players.iter().map(|p| (p.player_id, p.team_id)).collect()
        })
        .expect("match world running");
    assert_eq!(player_teams, vec![(0, 0), (1, 0), (2, 1), (3, 1)]);

    let report = server.shutdown().await;
    assert_eq!(
        report.metrics.active_bot_profiles,
        vec![
            (0, 0, "carbon_med".to_string()),
            (1, 0, "opus_med".to_string()),
            (3, 1, "sonnet_high".to_string()),
        ]
    );
}

#[allow(dead_code)]
struct MatchSessionInfo {
    match_id: u32,
    match_name: String,
    player_id: u8,
    team_id: u8,
    is_spectator: bool,
    map_seed: u64,
    map_type: String,
    map_size: String,
    map_width: u16,
    map_height: u16,
    reconnect_token: String,
}

async fn recv_match_session_start_and_baseline(
    ws: &mut WsStream,
) -> (MatchSessionInfo, u64, ClientViewState) {
    let mut session: Option<MatchSessionInfo> = None;
    let mut start_tok = 0u64;
    let mut got_start = false;
    let mut view = ClientViewState::default();

    for _ in 0..32 {
        match recv_raw_msg(ws).await {
            ServerMessage::LobbyJson { json } => {
                let parsed = ServerLobbyMsg::from_json(&json).expect("parse ServerLobbyMsg");
                match parsed {
                    ServerLobbyMsg::MatchSession {
                        match_id,
                        match_name,
                        player_id,
                        team_id,
                        is_spectator,
                        map_seed,
                        map_type,
                        map_size,
                        map_width,
                        map_height,
                        reconnect_token,
                    } => {
                        assert!(
                            !got_start,
                            "match_session must be delivered before MatchStart"
                        );
                        session = Some(MatchSessionInfo {
                            match_id,
                            match_name,
                            player_id,
                            team_id,
                            is_spectator,
                            map_seed,
                            map_type,
                            map_size,
                            map_width,
                            map_height,
                            reconnect_token,
                        });
                    }
                    ServerLobbyMsg::ServerInfo { .. }
                    | ServerLobbyMsg::LobbyList { .. }
                    | ServerLobbyMsg::LobbyDetail { .. } => {}
                    other => panic!("unexpected LobbyJson before baseline: {other:?}"),
                }
            }
            ServerMessage::MatchStart {
                map_width,
                map_height,
                your_player_id,
                your_team_id,
                is_spectator,
                reconnect_token,
                ..
            } => {
                let s = session
                    .as_ref()
                    .expect("expected match_session before MatchStart");
                assert_eq!(s.player_id, your_player_id);
                assert_eq!(s.team_id, your_team_id);
                assert_eq!(s.is_spectator, is_spectator);
                assert_eq!(s.map_width, map_width);
                assert_eq!(s.map_height, map_height);
                assert_eq!(s.reconnect_token, reconnect_token.to_string());
                start_tok = reconnect_token;
                got_start = true;
            }
            ServerMessage::FullBaselineSnapshot(base) => {
                assert!(got_start, "expected MatchStart before FullBaselineSnapshot");
                view.apply_baseline(&base).expect("apply baseline");
                return (session.expect("match_session"), start_tok, view);
            }
            other => panic!("unexpected message before baseline: {other:?}"),
        }
    }
    panic!("never received match_session + MatchStart + FullBaselineSnapshot");
}

#[tokio::test]
async fn rejoin_mid_match_units_hold_without_ai_takeover_and_live_commands_work() {
    assert_eq!(DEFAULT_EMPTY_MATCH_GRACE_SECS, 300);
    assert_eq!(
        ServerConfig::default().empty_match_grace,
        Duration::from_secs(300)
    );

    let cfg = ServerConfig {
        bind_addr: "127.0.0.1:0".parse().unwrap(),
        tick_interval: Duration::from_millis(10),
        max_matches: 4,
        empty_match_grace: Duration::from_secs(300),
        record_replay: false,
        ..ServerConfig::default()
    };

    let server = GameServer::spawn(cfg).await.expect("spawn server");
    let url = server.ws_url();

    let (mut host, _) = connect_async(&url).await.expect("connect host");
    let (mut p1, _) = connect_async(&url).await.expect("connect p1");
    let (mut dir_obs, _) = connect_async(&url).await.expect("connect observer");
    let _ = recv_lobby_json(&mut host).await;
    let _ = recv_lobby_json(&mut p1).await;
    let _ = recv_lobby_json(&mut dir_obs).await;

    // Host creates a 4-player match and Joiner 1 joins
    send_lobby_json(
        &mut host,
        &ClientLobbyMsg::CreateMatch {
            match_name: "Rejoin Test".to_string(),
            max_players: 4,
            commander_name: "HostAlpha".to_string(),
            map_seed: Some(9090),
            team_count: Some(2),
            map_type: Some("Farmland".to_string()),
            map_size: None,
            ai_difficulty: None,
        },
    )
    .await;
    let match_id = match recv_lobby_detail(&mut host).await {
        ServerLobbyMsg::LobbyDetail { match_id, .. } => match_id,
        other => panic!("expected LobbyDetail, got {other:?}"),
    };

    send_lobby_json(
        &mut p1,
        &ClientLobbyMsg::JoinLobby {
            match_id,
            commander_name: "BravoHuman".to_string(),
        },
    )
    .await;
    let _ = recv_lobby_detail(&mut p1).await;
    let _ = recv_lobby_detail(&mut host).await;

    // Start match -> both humans get match_session + MatchStart + FullBaselineSnapshot
    send_lobby_json(&mut host, &ClientLobbyMsg::StartMatch).await;

    let (host_sess, _host_tok, mut _host_view) =
        recv_match_session_start_and_baseline(&mut host).await;
    let (p1_sess, p1_tok, p1_view) = recv_match_session_start_and_baseline(&mut p1).await;
    assert_eq!(host_sess.match_id, match_id);
    assert_eq!(host_sess.match_name, "Rejoin Test");
    assert_eq!(host_sess.map_seed, 9090);
    assert_eq!(host_sess.map_type, "Farmland");
    assert_eq!(p1_sess.match_id, match_id);
    assert_eq!(p1_sess.player_id, 1);
    assert_eq!(p1_sess.team_id, 0);
    assert!(!p1_sess.is_spectator);
    assert_ne!(p1_tok, 0);

    // Record p1's unit positions before disconnect
    let p1_units_before: Vec<(u32, f32, f32)> = server
        .with_match_world(match_id, |w| {
            (0..w.units.len())
                .filter(|&i| w.units.owner[i] == p1_sess.player_id)
                .map(|i| (w.units.ids[i], w.units.pos_x[i], w.units.pos_z[i]))
                .collect()
        })
        .expect("match world active");
    assert!(!p1_units_before.is_empty());
    let first_p1_unit = p1_units_before[0].0;
    let _ = p1_view;

    // Player 1 disconnects mid-match!
    drop(p1);

    // Directory observer should see `in_progress: true`, `human_count: 1`, `disconnected_humans: 1`
    let mut saw_disconnected_summary = false;
    for _ in 0..16 {
        send_lobby_json(&mut dir_obs, &ClientLobbyMsg::ListLobbies).await;
        if let ServerLobbyMsg::LobbyList { lobbies, .. } = recv_lobby_json(&mut dir_obs).await {
            if let Some(entry) = lobbies.iter().find(|l| l.match_id == match_id) {
                if entry.in_progress && entry.human_count == 1 && entry.disconnected_humans == 1 {
                    saw_disconnected_summary = true;
                    break;
                }
            }
        }
        tokio::time::sleep(Duration::from_millis(15)).await;
    }
    assert!(
        saw_disconnected_summary,
        "directory lobby_list must report in_progress=true, human_count=1, disconnected_humans=1"
    );

    // Let 25 ticks elapse while Player 1 is disconnected: units MUST stay alive & hold with NO AI takeover!
    for _ in 0..25 {
        let _ = recv_msg(&mut host).await;
    }

    let (p1_units_after, p1_orders_after) = server
        .with_match_world(match_id, |w| {
            let positions: Vec<(u32, f32, f32)> = (0..w.units.len())
                .filter(|&i| w.units.owner[i] == p1_sess.player_id)
                .map(|i| (w.units.ids[i], w.units.pos_x[i], w.units.pos_z[i]))
                .collect();
            let order_count: usize = (0..w.units.len())
                .filter(|&i| w.units.owner[i] == p1_sess.player_id)
                .map(|i| w.units.order_queue[i].len())
                .sum();
            (positions, order_count)
        })
        .expect("match world still running");
    assert_eq!(
        p1_units_after.len(),
        p1_units_before.len(),
        "disconnected human units must remain alive"
    );
    assert_eq!(
        p1_orders_after, 0,
        "NO AI takeover: disconnected human units must receive zero autonomous AI orders"
    );
    for (before, after) in p1_units_before.iter().zip(p1_units_after.iter()) {
        let dist = (before.1 - after.1).hypot(before.2 - after.2);
        assert!(
            dist < 1.5,
            "disconnected human unit {} drifted {:.2} tiles while holding",
            before.0,
            dist
        );
    }

    // Player 1 rejoins on a brand-new WebSocket using `0x0B rejoin_match`!
    let (mut p1_rejoin, _) = connect_async(&url).await.expect("connect p1_rejoin");
    let _ = recv_lobby_json(&mut p1_rejoin).await; // initial lobby_list
    send_lobby_json(
        &mut p1_rejoin,
        &ClientLobbyMsg::RejoinMatch {
            match_id,
            reconnect_token: p1_sess.reconnect_token.clone(),
            commander_name: Some("BravoHuman".to_string()),
        },
    )
    .await;

    let (rj_sess, rj_tok, mut rj_view) =
        recv_match_session_start_and_baseline(&mut p1_rejoin).await;
    assert_eq!(rj_sess.match_id, match_id);
    assert_eq!(rj_sess.player_id, p1_sess.player_id);
    assert_eq!(rj_sess.team_id, p1_sess.team_id);
    assert_eq!(rj_tok, p1_tok);
    assert!(
        rj_view.units.contains_key(&first_p1_unit),
        "rejoined baseline must include player 1's own units"
    );
    assert!(
        rj_view.units.values().all(|u| u.team == p1_sess.team_id),
        "rejoined baseline must preserve strict FoW isolation"
    );

    // Issue a live Move command after rejoin and verify the unit moves!
    let (start_x, start_z) = (p1_units_after[0].1, p1_units_after[0].2);
    let target_x = (start_x + 12.0).clamp(8.0, 248.0);
    let target_z = (start_z + 12.0).clamp(8.0, 248.0);
    send_msg(
        &mut p1_rejoin,
        &ClientMessage::PlayerCommand {
            client_seq: 1,
            flags: 0,
            command: NetCommand::Move {
                unit_ids: vec![first_p1_unit],
                x: target_x,
                z: target_z,
            },
        },
    )
    .await;

    // Receive deltas and confirm movement
    for _ in 0..25 {
        let d = recv_delta(&mut p1_rejoin).await;
        rj_view.apply_delta(&d).expect("apply post-rejoin delta");
    }

    let moved_dist = server
        .with_match_world(match_id, |w| {
            let idx = w.units.index_of(first_p1_unit).expect("unit alive");
            (w.units.pos_x[idx] - start_x).hypot(w.units.pos_z[idx] - start_z)
        })
        .expect("world running");
    assert!(
        moved_dist > 0.5,
        "rejoined player must be able to command units live (moved {:.2} tiles)",
        moved_dist
    );

    let report = server.shutdown().await;
    assert_eq!(report.metrics.reconnects_completed, 1);
}

#[tokio::test]
async fn solo_human_disconnect_survives_grace_window_rejoins_and_supersedes_half_open_socket() {
    let cfg = ServerConfig {
        bind_addr: "127.0.0.1:0".parse().unwrap(),
        tick_interval: Duration::from_millis(10),
        max_matches: 2,
        empty_match_grace: Duration::from_secs(5),
        record_replay: false,
        ..ServerConfig::default()
    };

    let server = GameServer::spawn(cfg).await.expect("spawn server");
    let url = server.ws_url();

    let (mut host, _) = connect_async(&url).await.expect("connect host");
    let (mut dir_obs, _) = connect_async(&url).await.expect("connect dir_obs");
    let _ = recv_lobby_json(&mut host).await;
    let _ = recv_lobby_json(&mut dir_obs).await;

    // Solo human creates a 2-player match (1 human + 1 bot) and starts it
    send_lobby_json(
        &mut host,
        &ClientLobbyMsg::CreateMatch {
            match_name: "Solo Grace Test".to_string(),
            max_players: 2,
            commander_name: "SoloCmdr".to_string(),
            map_seed: Some(4242),
            team_count: Some(2),
            map_type: None,
            map_size: None,
            ai_difficulty: None,
        },
    )
    .await;
    let match_id = match recv_lobby_detail(&mut host).await {
        ServerLobbyMsg::LobbyDetail { match_id, .. } => match_id,
        other => panic!("expected LobbyDetail, got {other:?}"),
    };
    send_lobby_json(&mut host, &ClientLobbyMsg::StartMatch).await;

    let (sess, tok, _view) = recv_match_session_start_and_baseline(&mut host).await;
    let _ = recv_msg(&mut host).await; // at least one delta

    // Solo human disconnects -> 0 connected humans, but match MUST survive grace window!
    drop(host);
    tokio::time::sleep(Duration::from_millis(200)).await;

    assert_eq!(
        server.active_match_count(),
        1,
        "solo match must remain alive during empty-match grace window"
    );

    // Directory should list it as in_progress=true, human_count=0, disconnected_humans=1
    send_lobby_json(&mut dir_obs, &ClientLobbyMsg::ListLobbies).await;
    let mut found_empty_in_progress = false;
    for _ in 0..8 {
        if let ServerLobbyMsg::LobbyList { lobbies, .. } = recv_lobby_json(&mut dir_obs).await {
            if let Some(entry) = lobbies.iter().find(|l| l.match_id == match_id) {
                if entry.in_progress && entry.human_count == 0 && entry.disconnected_humans == 1 {
                    found_empty_in_progress = true;
                    break;
                }
            }
        }
    }
    assert!(
        found_empty_in_progress,
        "empty active match must stay visible in lobby_list with human_count=0, disconnected_humans=1"
    );

    // Solo human rejoins cleanly before grace expires!
    let (mut ws2, _) = connect_async(&url).await.expect("connect ws2");
    let _ = recv_lobby_json(&mut ws2).await;
    send_lobby_json(
        &mut ws2,
        &ClientLobbyMsg::RejoinMatch {
            match_id,
            reconnect_token: sess.reconnect_token.clone(),
            commander_name: Some("SoloCmdr".to_string()),
        },
    )
    .await;
    let (sess2, tok2, mut view2) = recv_match_session_start_and_baseline(&mut ws2).await;
    assert_eq!(sess2.match_id, match_id);
    assert_eq!(tok2, tok);
    let d = recv_delta(&mut ws2).await;
    view2.apply_delta(&d).expect("apply ws2 delta");

    // Now simulate lingering half-open socket: keep ws2 open, connect ws3 with same reconnect_token!
    let (mut ws3, _) = connect_async(&url).await.expect("connect ws3");
    let _ = recv_lobby_json(&mut ws3).await;
    send_lobby_json(
        &mut ws3,
        &ClientLobbyMsg::RejoinMatch {
            match_id,
            reconnect_token: sess.reconnect_token.clone(),
            commander_name: None,
        },
    )
    .await;
    let (sess3, tok3, mut view3) = recv_match_session_start_and_baseline(&mut ws3).await;
    assert_eq!(sess3.match_id, match_id);
    assert_eq!(tok3, tok);
    let d = recv_delta(&mut ws3).await;
    view3.apply_delta(&d).expect("apply ws3 delta");

    // Old socket ws2 MUST be cleanly closed by the server!
    let ws2_closed = timeout(Duration::from_secs(2), async {
        while let Some(item) = ws2.next().await {
            match item {
                Ok(Message::Close(_)) | Err(_) => return true,
                _ => continue,
            }
        }
        true
    })
    .await
    .expect("ws2 should close promptly when superseded");
    assert!(ws2_closed);

    let report = server.shutdown().await;
    assert_eq!(report.metrics.reconnects_completed, 2);
}

#[tokio::test]
async fn empty_match_expires_after_grace_window_and_reclaims_max_matches_slot() {
    let cfg = ServerConfig {
        bind_addr: "127.0.0.1:0".parse().unwrap(),
        tick_interval: Duration::from_millis(10),
        max_matches: 1,
        empty_match_grace: Duration::from_millis(220),
        record_replay: false,
        ..ServerConfig::default()
    };

    let server = GameServer::spawn(cfg).await.expect("spawn server");
    let url = server.ws_url();

    let (mut host, _) = connect_async(&url).await.expect("connect host");
    let (mut waiter, _) = connect_async(&url).await.expect("connect waiter");
    let _ = recv_lobby_json(&mut host).await;
    let _ = recv_lobby_json(&mut waiter).await;

    send_lobby_json(
        &mut host,
        &ClientLobbyMsg::CreateMatch {
            match_name: "Grace Expiry Test".to_string(),
            max_players: 2,
            commander_name: "HostOne".to_string(),
            map_seed: Some(5050),
            team_count: Some(2),
            map_type: None,
            map_size: None,
            ai_difficulty: None,
        },
    )
    .await;
    let match_id = match recv_lobby_detail(&mut host).await {
        ServerLobbyMsg::LobbyDetail { match_id, .. } => match_id,
        other => panic!("expected LobbyDetail, got {other:?}"),
    };
    send_lobby_json(&mut host, &ClientLobbyMsg::StartMatch).await;
    let (sess, _tok, _view) = recv_match_session_start_and_baseline(&mut host).await;

    // Disconnect the only human!
    drop(host);

    // Wait briefly (< grace window): match must STILL occupy the max_matches=1 slot!
    tokio::time::sleep(Duration::from_millis(60)).await;
    assert_eq!(
        server.active_match_count(),
        1,
        "match must stay alive before empty_match_grace elapses"
    );
    send_lobby_json(
        &mut waiter,
        &ClientLobbyMsg::CreateMatch {
            match_name: "Too Early".to_string(),
            max_players: 2,
            commander_name: "Waiter".to_string(),
            map_seed: Some(6060),
            team_count: Some(2),
            map_type: None,
            map_size: None,
            ai_difficulty: None,
        },
    )
    .await;
    loop {
        match recv_lobby_json(&mut waiter).await {
            ServerLobbyMsg::LobbyList { .. } => continue,
            ServerLobbyMsg::LobbyError { code, .. } => {
                assert_eq!(code, "server_full");
                break;
            }
            other => panic!("expected server_full during grace window, got {other:?}"),
        }
    }

    // Wait past the 220ms grace window -> match expires & slot is reclaimed!
    for _ in 0..40 {
        if server.active_match_count() == 0 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    assert_eq!(
        server.active_match_count(),
        0,
        "empty match must be destroyed once empty_match_grace expires"
    );

    // Rejoining the expired match must cleanly fail with `rejoin_failed`!
    let (mut late, _) = connect_async(&url).await.expect("connect late");
    let _ = recv_lobby_json(&mut late).await;
    send_lobby_json(
        &mut late,
        &ClientLobbyMsg::RejoinMatch {
            match_id,
            reconnect_token: sess.reconnect_token,
            commander_name: None,
        },
    )
    .await;
    loop {
        match recv_lobby_json(&mut late).await {
            ServerLobbyMsg::LobbyList { .. } => continue,
            ServerLobbyMsg::LobbyError { code, .. } => {
                assert_eq!(code, "rejoin_failed");
                break;
            }
            other => panic!("expected rejoin_failed for expired match, got {other:?}"),
        }
    }

    // Waiter can now create a brand-new match in the reclaimed slot!
    send_lobby_json(
        &mut waiter,
        &ClientLobbyMsg::CreateMatch {
            match_name: "Fresh Match After Grace".to_string(),
            max_players: 2,
            commander_name: "Waiter".to_string(),
            map_seed: Some(7070),
            team_count: Some(2),
            map_type: None,
            map_size: None,
            ai_difficulty: None,
        },
    )
    .await;
    match recv_lobby_detail(&mut waiter).await {
        ServerLobbyMsg::LobbyDetail {
            match_name,
            map_seed,
            ..
        } => {
            assert_eq!(match_name, "Fresh Match After Grace");
            assert_eq!(map_seed, 7070);
        }
        other => panic!("expected LobbyDetail after grace expiry, got {other:?}"),
    }

    let _ = server.shutdown().await;
}

#[tokio::test]
async fn rejoin_match_error_cases_and_spectator_rejoin() {
    let cfg = ServerConfig {
        bind_addr: "127.0.0.1:0".parse().unwrap(),
        tick_interval: Duration::from_millis(10),
        max_matches: 4,
        empty_match_grace: Duration::from_secs(60),
        tick_limit: Some(40),
        record_replay: false,
        ..ServerConfig::default()
    };

    let server = GameServer::spawn(cfg).await.expect("spawn server");
    let url = server.ws_url();

    let (mut host, _) = connect_async(&url).await.expect("connect host");
    let (mut spec, _) = connect_async(&url).await.expect("connect spec");
    let (mut probe, _) = connect_async(&url).await.expect("connect probe");
    let _ = recv_lobby_json(&mut host).await;
    let _ = recv_lobby_json(&mut spec).await;
    let _ = recv_lobby_json(&mut probe).await;

    // 1. Invalid token format / zero token / nonexistent match -> rejoin_failed
    for (mid, tok) in [(1, "not-a-u64"), (1, "0"), (9999, "123456789")] {
        send_lobby_json(
            &mut probe,
            &ClientLobbyMsg::RejoinMatch {
                match_id: mid,
                reconnect_token: tok.to_string(),
                commander_name: None,
            },
        )
        .await;
        loop {
            match recv_lobby_json(&mut probe).await {
                ServerLobbyMsg::LobbyList { .. } => continue,
                ServerLobbyMsg::LobbyError { code, .. } => {
                    assert_eq!(code, "rejoin_failed");
                    break;
                }
                other => panic!("expected rejoin_failed for ({mid}, {tok}), got {other:?}"),
            }
        }
    }

    // Create a lobby, join spec and move spec to spectators
    send_lobby_json(
        &mut host,
        &ClientLobbyMsg::CreateMatch {
            match_name: "Spec & Error Test".to_string(),
            max_players: 2,
            commander_name: "HostTwo".to_string(),
            map_seed: Some(8080),
            team_count: Some(2),
            map_type: None,
            map_size: None,
            ai_difficulty: None,
        },
    )
    .await;
    let match_id = match recv_lobby_detail(&mut host).await {
        ServerLobbyMsg::LobbyDetail { match_id, .. } => match_id,
        other => panic!("expected LobbyDetail, got {other:?}"),
    };
    send_lobby_json(
        &mut spec,
        &ClientLobbyMsg::JoinLobby {
            match_id,
            commander_name: "ObsOne".to_string(),
        },
    )
    .await;
    let _ = recv_lobby_detail(&mut spec).await;
    let _ = recv_lobby_detail(&mut host).await;
    send_lobby_json(&mut spec, &ClientLobbyMsg::Spectate).await;
    let _ = recv_lobby_detail(&mut spec).await;
    let _ = recv_lobby_detail(&mut host).await;
    // Restore bot in slot 1 so we have 2 occupied teams
    send_lobby_json(
        &mut host,
        &ClientLobbyMsg::AssignSlot {
            slot_index: 1,
            occupant: SlotAssignTarget::Bot {
                profile: "opus_med".to_string(),
            },
        },
    )
    .await;
    let _ = recv_lobby_detail(&mut host).await;
    let _ = recv_lobby_detail(&mut spec).await;

    // Rejoin before match starts -> rejoin_failed
    send_lobby_json(
        &mut probe,
        &ClientLobbyMsg::RejoinMatch {
            match_id,
            reconnect_token: "123456789".to_string(),
            commander_name: None,
        },
    )
    .await;
    loop {
        match recv_lobby_json(&mut probe).await {
            ServerLobbyMsg::LobbyList { .. } => continue,
            ServerLobbyMsg::LobbyError { code, .. } => {
                assert_eq!(code, "rejoin_failed");
                break;
            }
            other => panic!("expected rejoin_failed before start, got {other:?}"),
        }
    }

    // Start match!
    send_lobby_json(&mut host, &ClientLobbyMsg::StartMatch).await;
    let (host_sess, _htok, _hview) = recv_match_session_start_and_baseline(&mut host).await;
    let (spec_sess, stok, _sview) = recv_match_session_start_and_baseline(&mut spec).await;
    assert!(spec_sess.is_spectator);
    assert_eq!(spec_sess.player_id, NO_PLAYER);
    assert_eq!(spec_sess.team_id, OMNISCIENT_TEAM);
    assert_ne!(stok, 0);

    // Wrong token for active match -> rejoin_failed
    send_lobby_json(
        &mut probe,
        &ClientLobbyMsg::RejoinMatch {
            match_id,
            reconnect_token: "4242424242".to_string(),
            commander_name: None,
        },
    )
    .await;
    loop {
        match recv_lobby_json(&mut probe).await {
            ServerLobbyMsg::LobbyList { .. } => continue,
            ServerLobbyMsg::LobbyError { code, .. } => {
                assert_eq!(code, "rejoin_failed");
                break;
            }
            other => panic!("expected rejoin_failed for wrong token, got {other:?}"),
        }
    }

    // Spectator disconnects and rejoins cleanly via `rejoin_match`!
    drop(spec);
    let (mut spec2, _) = connect_async(&url).await.expect("connect spec2");
    let _ = recv_lobby_json(&mut spec2).await;
    send_lobby_json(
        &mut spec2,
        &ClientLobbyMsg::RejoinMatch {
            match_id,
            reconnect_token: spec_sess.reconnect_token.clone(),
            commander_name: Some("ObsOne".to_string()),
        },
    )
    .await;
    let (spec2_sess, s2tok, spec2_view) = recv_match_session_start_and_baseline(&mut spec2).await;
    assert!(spec2_sess.is_spectator);
    assert_eq!(s2tok, stok);
    assert!(spec2_view.units.values().any(|u| u.team == 0));
    assert!(spec2_view.units.values().any(|u| u.team == 1));

    // Wait for match to end at tick_limit (40 ticks) -> MatchEnded delivered & match removed
    loop {
        if matches!(recv_msg(&mut host).await, ServerMessage::MatchEnded { .. }) {
            break;
        }
    }

    // Rejoining an ended match must cleanly return `rejoin_failed`!
    send_lobby_json(
        &mut probe,
        &ClientLobbyMsg::RejoinMatch {
            match_id,
            reconnect_token: host_sess.reconnect_token,
            commander_name: None,
        },
    )
    .await;
    loop {
        match recv_lobby_json(&mut probe).await {
            ServerLobbyMsg::LobbyList { .. } => continue,
            ServerLobbyMsg::LobbyError { code, .. } => {
                assert_eq!(code, "rejoin_failed");
                break;
            }
            other => panic!("expected rejoin_failed after match ended, got {other:?}"),
        }
    }

    let _ = server.shutdown().await;
}

#[tokio::test]
async fn lobby_map_size_defaults_by_player_count_host_override_and_launch_small_and_large() {
    let cfg = ServerConfig {
        bind_addr: "127.0.0.1:0".parse().unwrap(),
        tick_interval: Duration::from_millis(10),
        max_matches: 6,
        record_replay: false,
        ..ServerConfig::default()
    };

    let server = GameServer::spawn(cfg).await.expect("spawn server");
    let url = server.ws_url();

    let (mut dir, _) = connect_async(&url).await.expect("connect dir");
    let _ = recv_lobby_json(&mut dir).await;

    // 1. Verify auto-default map_size across all 4 player-count brackets:
    //    <=2 -> small (192), 3..=8 -> medium (256), 9..=16 -> large (320), 17..=32 -> huge (384)
    let cases = [
        (2u8, "small", 192u16),
        (4u8, "medium", 256u16),
        (12u8, "large", 320u16),
        (20u8, "huge", 384u16),
    ];
    let mut host_streams = Vec::new();
    let mut match_ids = Vec::new();
    for (players, expected_size, expected_dim) in cases {
        let (mut ws, _) = connect_async(&url).await.expect("connect host");
        let _ = recv_lobby_json(&mut ws).await;
        send_lobby_json(
            &mut ws,
            &ClientLobbyMsg::CreateMatch {
                match_name: format!("Auto {players}p"),
                max_players: players,
                commander_name: format!("Host{players}"),
                map_seed: Some(1000 + players as u64),
                team_count: Some(2),
                map_type: None,
                map_size: None,
                ai_difficulty: None,
            },
        )
        .await;
        match recv_lobby_detail(&mut ws).await {
            ServerLobbyMsg::LobbyDetail {
                match_id,
                map_size,
                map_width,
                map_height,
                ..
            } => {
                assert_eq!(map_size, expected_size, "auto default for {players}p");
                assert_eq!((map_width, map_height), (expected_dim, expected_dim));
                match_ids.push(match_id);
            }
            other => panic!("expected LobbyDetail for {players}p, got {other:?}"),
        }
        host_streams.push(ws);
    }

    // Confirm lobby_list directory reports exact map_size/map_width/map_height for all 4 lobbies
    send_lobby_json(&mut dir, &ClientLobbyMsg::ListLobbies).await;
    let lobbies = loop {
        if let ServerLobbyMsg::LobbyList { lobbies, .. } = recv_lobby_json(&mut dir).await {
            if lobbies.len() == 4 {
                break lobbies;
            }
        }
    };
    for (idx, (_, expected_size, expected_dim)) in cases.iter().enumerate() {
        let entry = lobbies
            .iter()
            .find(|l| l.match_id == match_ids[idx])
            .expect("lobby entry present");
        assert_eq!(entry.map_size, *expected_size);
        assert_eq!(
            (entry.map_width, entry.map_height),
            (*expected_dim, *expected_dim)
        );
    }

    // 2. Host of the 4p lobby overrides map_size: "medium" -> "large" (320x320) via update_lobby_settings
    send_lobby_json(
        &mut host_streams[1],
        &ClientLobbyMsg::UpdateLobbySettings {
            map_seed: None,
            team_count: None,
            map_type: None,
            map_size: Some("large".to_string()),
            match_name: None,
            ai_difficulty: None,
        },
    )
    .await;
    match recv_lobby_detail(&mut host_streams[1]).await {
        ServerLobbyMsg::LobbyDetail {
            map_size,
            map_width,
            map_height,
            ..
        } => {
            assert_eq!(map_size, "large");
            assert_eq!((map_width, map_height), (320, 320));
        }
        other => panic!("expected updated LobbyDetail, got {other:?}"),
    }

    // 3. Launch BOTH the Small (192x192) match (host_streams[0]) AND the overridden Large (320x320) match (host_streams[1])!
    send_lobby_json(&mut host_streams[0], &ClientLobbyMsg::StartMatch).await;
    send_lobby_json(&mut host_streams[1], &ClientLobbyMsg::StartMatch).await;

    let (sess_small, _tok_s, mut view_small) =
        recv_match_session_start_and_baseline(&mut host_streams[0]).await;
    assert_eq!(sess_small.map_size, "small");
    assert_eq!((sess_small.map_width, sess_small.map_height), (192, 192));
    assert_eq!((view_small.map_width, view_small.map_height), (192, 192));
    assert_eq!(view_small.fow_grid.len(), 192 * 192);
    let world_small_dims = server
        .with_match_world(match_ids[0], |w| (w.terrain.width, w.terrain.height))
        .expect("small match world exists");
    assert_eq!(world_small_dims, (192, 192));

    let (sess_large, _tok_l, mut view_large) =
        recv_match_session_start_and_baseline(&mut host_streams[1]).await;
    assert_eq!(sess_large.map_size, "large");
    assert_eq!((sess_large.map_width, sess_large.map_height), (320, 320));
    assert_eq!((view_large.map_width, view_large.map_height), (320, 320));
    assert_eq!(view_large.fow_grid.len(), 320 * 320);
    let world_large_dims = server
        .with_match_world(match_ids[1], |w| (w.terrain.width, w.terrain.height))
        .expect("large match world exists");
    assert_eq!(world_large_dims, (320, 320));

    // Tick several live deltas on both sized matches cleanly
    for _ in 0..5 {
        let d = recv_delta(&mut host_streams[0]).await;
        view_small.apply_delta(&d).expect("apply small delta");
        let d = recv_delta(&mut host_streams[1]).await;
        view_large.apply_delta(&d).expect("apply large delta");
    }
    assert!(view_small.tick >= 4);
    assert!(view_large.tick >= 4);

    let _ = server.shutdown().await;
}

/// Every map with layouts starts on the one that its seed stands for, sends it to the players, and corrects
/// the lobby to the team counts it supports. Starting right after the lobby opens waits for the layout.
#[tokio::test]
async fn maps_launch_on_the_layout_of_their_seed_with_corrected_settings() {
    let server = GameServer::spawn(ServerConfig {
        bind_addr: "127.0.0.1:0".parse().unwrap(),
        web_assets: Some(WebAssetsConfig {
            dir: std::env::temp_dir(),
            env_label: Some("dev".to_string()),
        }),
        tick_interval: Duration::from_millis(10),
        max_matches: SUPPORTED_MAP_TYPES.len() as u32,
        record_replay: false,
        ..ServerConfig::default()
    })
    .await
    .expect("spawn server");

    for &(label, map) in SUPPORTED_MAP_TYPES {
        let (mut ws, _) = connect_async(&server.ws_url()).await.expect("connect");
        let _ = recv_lobby_json(&mut ws).await;
        send_lobby_json(
            &mut ws,
            &ClientLobbyMsg::CreateMatch {
                match_name: label.to_string(),
                max_players: 8,
                commander_name: "Host".to_string(),
                map_seed: Some(5),
                team_count: Some(8),
                map_type: Some(label.to_string()),
                map_size: Some("huge".to_string()),
                ai_difficulty: None,
            },
        )
        .await;
        let ServerLobbyMsg::LobbyDetail {
            match_id,
            map_type,
            map_width,
            team_count,
            slots,
            ..
        } = recv_lobby_detail(&mut ws).await
        else {
            panic!("{label}: expected LobbyDetail");
        };
        let most_teams = *MAP_TEAM_COUNTS.end();
        assert_eq!(
            (map_type.as_str(), map_width, team_count),
            (label, 384, most_teams)
        );
        assert_eq!(slots.iter().map(|s| s.team_id).max(), Some(most_teams - 1));

        send_lobby_json(&mut ws, &ClientLobbyMsg::StartMatch).await;
        let (layout, tile_hash) = timeout(Duration::from_secs(30), async {
            loop {
                if let ServerMessage::MatchStart {
                    layout,
                    tile_hash,
                    map: started,
                    ..
                } = recv_raw_msg(&mut ws).await
                {
                    assert_eq!(started, map);
                    break (
                        MapLayout::decode(&layout).expect("layout decodes"),
                        tile_hash,
                    );
                }
            }
        })
        .await
        .expect("match starts");
        assert_eq!(
            (layout.map, layout.seed, layout.teams, layout.size),
            (map, 5, most_teams, 384)
        );
        assert!(!layout.is_standard(), "{label}");
        let (grid, _, _) = rts_sim::map_layout::build(&layout);
        assert_eq!(MapLayout::tile_hash(&grid.cells), tile_hash, "{label}");
        let same = server
            .with_match_world(match_id, |w| {
                assert_eq!(w.map_metadata.as_ref().map(|m| m.map), Some(map), "{label}");
                w.terrain.cells == grid.cells
            })
            .expect("match world exists");
        assert!(
            same,
            "{label}: the server plays on other terrain than it sent"
        );
    }
    let _ = server.shutdown().await;
}

/// Dev-only maps (Timberline, High-Rim Basin, Industrial Canals, Red-Rock Mesa, Great Lake,
/// Pacific Atoll) are only selectable when the server is running as a dev server
/// (`--web-dir` with `--env-label dev`). Non-dev servers normalize them back to the default map.
#[tokio::test]
async fn dev_only_maps_are_rejected_unless_running_as_dev_server() {
    for (name, web_assets, allow_dev) in [
        ("prod-default", None, false),
        (
            "staging-label",
            Some(WebAssetsConfig {
                dir: std::env::temp_dir(),
                env_label: Some("staging".to_string()),
            }),
            false,
        ),
        (
            "dev-server",
            Some(WebAssetsConfig {
                dir: std::env::temp_dir(),
                env_label: Some("dev".to_string()),
            }),
            true,
        ),
    ] {
        let server = GameServer::spawn(ServerConfig {
            bind_addr: "127.0.0.1:0".parse().unwrap(),
            web_assets,
            tick_interval: Duration::from_millis(10),
            record_replay: false,
            ..ServerConfig::default()
        })
        .await
        .expect("spawn server");

        let (mut ws, _) = connect_async(&server.ws_url()).await.expect("connect");
        let _ = recv_lobby_json(&mut ws).await;

        send_lobby_json(
            &mut ws,
            &ClientLobbyMsg::CreateMatch {
                match_name: format!("Check {name}"),
                max_players: 4,
                commander_name: "Host".to_string(),
                map_seed: Some(0),
                team_count: Some(2),
                map_type: Some("Timberline".to_string()),
                map_size: Some("medium".to_string()),
                ai_difficulty: None,
            },
        )
        .await;
        let ServerLobbyMsg::LobbyDetail { map_type, .. } = recv_lobby_detail(&mut ws).await else {
            panic!("{name}: expected LobbyDetail on CreateMatch");
        };
        assert_eq!(
            map_type,
            if allow_dev {
                "Timberline"
            } else {
                "Alpine Village"
            },
            "{name}: CreateMatch Timberline"
        );

        send_lobby_json(
            &mut ws,
            &ClientLobbyMsg::UpdateLobbySettings {
                map_seed: None,
                team_count: None,
                map_type: Some("Farmland".to_string()),
                map_size: None,
                match_name: None,
                ai_difficulty: None,
            },
        )
        .await;
        let ServerLobbyMsg::LobbyDetail { map_type, .. } = recv_lobby_detail(&mut ws).await else {
            panic!("{name}: expected LobbyDetail on Farmland update");
        };
        assert_eq!(map_type, "Farmland", "{name}: UpdateLobbySettings Farmland");

        send_lobby_json(
            &mut ws,
            &ClientLobbyMsg::UpdateLobbySettings {
                map_seed: None,
                team_count: None,
                map_type: Some("Pacific Atoll".to_string()),
                map_size: None,
                match_name: None,
                ai_difficulty: None,
            },
        )
        .await;
        let ServerLobbyMsg::LobbyDetail { map_type, .. } = recv_lobby_detail(&mut ws).await else {
            panic!("{name}: expected LobbyDetail on Pacific Atoll update");
        };
        assert_eq!(
            map_type,
            if allow_dev {
                "Pacific Atoll"
            } else {
                "Alpine Village"
            },
            "{name}: UpdateLobbySettings Pacific Atoll"
        );

        let _ = server.shutdown().await;
    }
}

/// Helper to generate an ephemeral self-signed PEM certificate + key for `localhost` / `127.0.0.1`
/// and write them to a fresh temporary directory.
fn generate_temp_tls_fixture(
    tag: &str,
) -> (
    std::path::PathBuf,
    std::path::PathBuf,
    std::path::PathBuf,
    String,
) {
    let certified =
        rcgen::generate_simple_self_signed(vec!["localhost".to_string(), "127.0.0.1".to_string()])
            .expect("generate self-signed test cert");
    let cert_pem = certified.cert.pem();
    let key_pem = certified.key_pair.serialize_pem();

    let dir = std::env::temp_dir().join(format!("oa_tls_test_{tag}_{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("create temp tls dir");
    let cert_path = dir.join("cert.pem");
    let key_path = dir.join("key.pem");
    std::fs::write(&cert_path, &cert_pem).expect("write cert.pem");
    std::fs::write(&key_path, &key_pem).expect("write key.pem");
    (dir, cert_path, key_path, cert_pem)
}

/// Connects a real TLS-encrypted `wss://` WebSocket client verifying the server against `cert_pem`.
async fn connect_wss_with_pem(
    addr: std::net::SocketAddr,
    cert_pem: &str,
) -> tokio_tungstenite::WebSocketStream<tokio_rustls::client::TlsStream<tokio::net::TcpStream>> {
    let mut root_store = rustls::RootCertStore::empty();
    let mut reader = std::io::BufReader::new(cert_pem.as_bytes());
    for cert in rustls_pemfile::certs(&mut reader) {
        root_store
            .add(cert.expect("parse fixture cert"))
            .expect("add fixture cert to root store");
    }
    #[allow(deprecated)]
    let provider = std::sync::Arc::new(rustls::crypto::ring::default_provider());
    let client_cfg = rustls::ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .expect("valid tls protocol versions")
        .with_root_certificates(root_store)
        .with_no_client_auth();
    let connector = tokio_rustls::TlsConnector::from(std::sync::Arc::new(client_cfg));

    let tcp = tokio::net::TcpStream::connect(addr)
        .await
        .expect("tcp connect to tls server");
    let server_name = rustls::pki_types::ServerName::try_from("localhost").unwrap();
    let tls_stream = connector
        .connect(server_name, tcp)
        .await
        .expect("tls handshake with wss server");

    let (ws, _) =
        tokio_tungstenite::client_async(format!("wss://localhost:{}", addr.port()), tls_stream)
            .await
            .expect("websocket upgrade over tls");
    ws
}

#[tokio::test]
async fn tls_wss_end_to_end_lobby_list_create_match_and_rejects_plain_ws() {
    let (tmp_dir, cert_path, key_path, cert_pem) = generate_temp_tls_fixture("e2e");

    let cfg = ServerConfig {
        bind_addr: "127.0.0.1:0".parse().unwrap(),
        tls: Some(TlsConfig {
            cert_path,
            key_path,
        }),
        tick_interval: Duration::from_millis(10),
        max_matches: 4,
        record_replay: false,
        ..ServerConfig::default()
    };

    let server = GameServer::spawn(cfg).await.expect("spawn TLS server");
    assert!(server.is_tls());
    assert!(
        server.ws_url().starts_with("wss://"),
        "expected wss:// url, got {}",
        server.ws_url()
    );

    // 1. Plain unencrypted ws:// MUST NOT succeed against a TLS server
    let plain_url = format!("ws://{}", server.addr());
    assert!(
        connect_async(&plain_url).await.is_err(),
        "plain ws:// connection should fail against wss:// TLS server"
    );

    // 2. Real TLS wss:// client connects, receives lobby_list, creates a match, and receives lobby_detail
    let mut wss = connect_wss_with_pem(server.addr(), &cert_pem).await;

    let initial = timeout(Duration::from_secs(5), async {
        loop {
            if let Some(Ok(Message::Binary(data))) = wss.next().await {
                if let Ok(ServerMessage::LobbyJson { json }) = ServerMessage::decode(&data) {
                    match ServerLobbyMsg::from_json(&json).expect("parse LobbyList") {
                        ServerLobbyMsg::ServerInfo { .. } => continue,
                        other => return other,
                    }
                }
            }
        }
    })
    .await
    .expect("timed out waiting for initial lobby_list over TLS");

    match initial {
        ServerLobbyMsg::LobbyList {
            max_matches,
            active_matches,
            lobbies,
        } => {
            assert_eq!(max_matches, 4);
            assert_eq!(active_matches, 0);
            assert!(lobbies.is_empty());
        }
        other => panic!("expected LobbyList over TLS, got {other:?}"),
    }

    let create_frame = ClientMessage::lobby_json(&ClientLobbyMsg::CreateMatch {
        match_name: "TLS Encrypted Match".to_string(),
        max_players: 4,
        commander_name: "TlsCommander".to_string(),
        map_seed: Some(777),
        team_count: Some(2),
        map_type: Some("Farmland".to_string()),
        map_size: Some("small".to_string()),
        ai_difficulty: None,
    })
    .encode();
    wss.send(Message::Binary(create_frame.into()))
        .await
        .expect("send create_match over TLS");

    let detail = timeout(Duration::from_secs(5), async {
        loop {
            if let Some(Ok(Message::Binary(data))) = wss.next().await {
                if let Ok(ServerMessage::LobbyJson { json }) = ServerMessage::decode(&data) {
                    let msg = ServerLobbyMsg::from_json(&json).expect("parse ServerLobbyMsg");
                    if matches!(msg, ServerLobbyMsg::LobbyDetail { .. }) {
                        return msg;
                    }
                }
            }
        }
    })
    .await
    .expect("timed out waiting for lobby_detail over TLS");

    match detail {
        ServerLobbyMsg::LobbyDetail {
            match_name,
            map_seed,
            max_players,
            map_size,
            slots,
            ..
        } => {
            assert_eq!(match_name, "TLS Encrypted Match");
            assert_eq!(map_seed, 777);
            assert_eq!(max_players, 4);
            assert_eq!(map_size, "small");
            assert_eq!(slots.len(), 4);
        }
        other => panic!("expected LobbyDetail over TLS, got {other:?}"),
    }

    let _ = server.shutdown().await;
    let _ = std::fs::remove_dir_all(&tmp_dir);
}

#[tokio::test]
async fn cli_requires_tls_by_default_and_serves_plain_ws_with_no_tls() {
    let bin = env!("CARGO_BIN_EXE_rts-server");

    // 1. All --help invocations succeed cleanly
    for help_args in [
        vec!["--help"],
        vec!["serve", "--help"],
        vec!["replay", "--help"],
        vec!["bugreport", "--help"],
        vec!["benchmark", "--help"],
    ] {
        let out = std::process::Command::new(bin)
            .args(&help_args)
            .output()
            .expect("run --help");
        assert!(
            out.status.success(),
            "rts-server {:?} failed: {}",
            help_args,
            String::from_utf8_lossy(&out.stderr)
        );
    }

    // 2. Running without --tls-cert/--tls-key and without --no-tls exits with a clear friendly error
    let missing_tls = std::process::Command::new(bin)
        .args(["serve", "--bind", "127.0.0.1", "--port", "0"])
        .output()
        .expect("run without tls");
    assert!(
        !missing_tls.status.success(),
        "serve without TLS or --no-tls must fail cleanly"
    );
    let stderr = String::from_utf8_lossy(&missing_tls.stderr);
    assert!(
        stderr.contains("--tls-cert")
            && stderr.contains("--tls-key")
            && stderr.contains("--no-tls"),
        "expected friendly TLS guidance in stderr, got: {stderr}"
    );

    // 3. Running with --no-tls serves plain ws:// cleanly
    let probe = std::net::TcpListener::bind("127.0.0.1:0").expect("pick free port");
    let port = probe.local_addr().unwrap().port();
    drop(probe);

    let mut child = std::process::Command::new(bin)
        .args([
            "serve",
            "--no-tls",
            "--bind",
            "127.0.0.1",
            "--port",
            &port.to_string(),
            "--max-matches",
            "2",
        ])
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .expect("spawn rts-server --no-tls");

    let url = format!("ws://127.0.0.1:{port}");
    let mut ws_opt = None;
    for _ in 0..40 {
        if let Ok((ws, _)) = connect_async(&url).await {
            ws_opt = Some(ws);
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    let mut ws = ws_opt.expect("connect to rts-server --no-tls over plain ws://");

    match recv_lobby_json(&mut ws).await {
        ServerLobbyMsg::LobbyList {
            max_matches,
            active_matches,
            ..
        } => {
            assert_eq!(max_matches, 2);
            assert_eq!(active_matches, 0);
        }
        other => panic!("expected LobbyList from --no-tls CLI server, got {other:?}"),
    }

    send_lobby_json(
        &mut ws,
        &ClientLobbyMsg::CreateMatch {
            match_name: "Plain WS Dev Match".to_string(),
            max_players: 2,
            commander_name: "LocalDev".to_string(),
            map_seed: Some(123),
            team_count: Some(2),
            map_type: None,
            map_size: None,
            ai_difficulty: None,
        },
    )
    .await;
    match recv_lobby_detail(&mut ws).await {
        ServerLobbyMsg::LobbyDetail {
            match_name,
            map_seed,
            ..
        } => {
            assert_eq!(match_name, "Plain WS Dev Match");
            assert_eq!(map_seed, 123);
        }
        other => panic!("expected LobbyDetail from --no-tls CLI server, got {other:?}"),
    }

    let _ = child.kill();
    let _ = child.wait();

    // 4. benchmark subcommand runs cleanly
    let bench_out = std::process::Command::new(bin)
        .args(["benchmark", "--ticks", "2", "--units", "20"])
        .output()
        .expect("run benchmark");
    assert!(
        bench_out.status.success(),
        "benchmark failed: {}",
        String::from_utf8_lossy(&bench_out.stderr)
    );
}

#[tokio::test]
async fn lobby_ai_difficulty_host_only_clamping_default_bot_and_income_scaling() {
    let cfg = ServerConfig {
        bind_addr: "127.0.0.1:0".parse().unwrap(),
        tick_interval: Duration::from_millis(10),
        max_matches: 6,
        record_replay: false,
        ..ServerConfig::default()
    };

    let server = GameServer::spawn(cfg).await.expect("spawn server");
    let url = server.ws_url();

    // 1. Create a lobby omitting ai_difficulty -> defaults to 1 (Normal) and bot slots get the default bot
    let (mut host0, _) = connect_async(&url).await.expect("connect host0");
    let (mut guest, _) = connect_async(&url).await.expect("connect guest");
    let _ = recv_lobby_json(&mut host0).await;
    let _ = recv_lobby_json(&mut guest).await;

    send_lobby_json(
        &mut host0,
        &ClientLobbyMsg::CreateMatch {
            match_name: "Diff Test".to_string(),
            max_players: 4,
            commander_name: "Host0".to_string(),
            map_seed: Some(3100),
            team_count: Some(2),
            map_type: None,
            map_size: Some("small".to_string()),
            ai_difficulty: None,
        },
    )
    .await;
    let lobby0_id = match recv_lobby_detail(&mut host0).await {
        ServerLobbyMsg::LobbyDetail {
            match_id,
            ai_difficulty,
            slots,
            ..
        } => {
            assert_eq!(
                ai_difficulty, 1,
                "default MP ai_difficulty must be 1 (Normal)"
            );
            assert_eq!(slots.len(), 4);
            for slot in &slots[1..] {
                assert_eq!(
                    slot.occupant,
                    SlotOccupant::Bot {
                        profile: BotProfile::default().id().to_string()
                    },
                    "default MP bot slots must use the default bot"
                );
            }
            match_id
        }
        other => panic!("expected LobbyDetail, got {other:?}"),
    };

    // 2. Non-host joins lobby and attempts to update ai_difficulty -> rejected with not_host!
    send_lobby_json(
        &mut guest,
        &ClientLobbyMsg::JoinLobby {
            match_id: lobby0_id,
            commander_name: "Guest".to_string(),
        },
    )
    .await;
    let _ = recv_lobby_detail(&mut guest).await;
    let _ = recv_lobby_detail(&mut host0).await;

    send_lobby_json(
        &mut guest,
        &ClientLobbyMsg::UpdateLobbySettings {
            map_seed: None,
            team_count: None,
            map_type: None,
            map_size: None,
            match_name: None,
            ai_difficulty: Some(3),
        },
    )
    .await;
    loop {
        match recv_lobby_json(&mut guest).await {
            ServerLobbyMsg::LobbyList { .. } => continue,
            ServerLobbyMsg::LobbyError { code, .. } => {
                assert_eq!(code, "not_host");
                break;
            }
            other => {
                panic!("expected not_host error for non-host ai_difficulty update, got {other:?}")
            }
        }
    }

    // 3. Host updates ai_difficulty to out-of-range 99 -> clamped to 3 (Brutal), then sets to 0 (Easy)
    send_lobby_json(
        &mut host0,
        &ClientLobbyMsg::UpdateLobbySettings {
            map_seed: None,
            team_count: None,
            map_type: None,
            map_size: None,
            match_name: None,
            ai_difficulty: Some(99),
        },
    )
    .await;
    match recv_lobby_detail(&mut host0).await {
        ServerLobbyMsg::LobbyDetail { ai_difficulty, .. } => {
            assert_eq!(ai_difficulty, 3, "ai_difficulty must clamp to 0..=3");
        }
        other => panic!("expected LobbyDetail after clamping, got {other:?}"),
    }
    let _ = recv_lobby_detail(&mut guest).await;

    // Guest leaves lobby0 so lobby0 has 1 human + 3 bots cleanly, and host sets Easy (0)
    send_lobby_json(&mut guest, &ClientLobbyMsg::LeaveLobby).await;
    let _ = recv_lobby_detail(&mut host0).await;
    send_lobby_json(
        &mut host0,
        &ClientLobbyMsg::UpdateLobbySettings {
            map_seed: None,
            team_count: None,
            map_type: None,
            map_size: None,
            match_name: None,
            ai_difficulty: Some(0),
        },
    )
    .await;
    match recv_lobby_detail(&mut host0).await {
        ServerLobbyMsg::LobbyDetail { ai_difficulty, .. } => assert_eq!(ai_difficulty, 0),
        other => panic!("expected LobbyDetail(Easy), got {other:?}"),
    }

    // 4. Spawn 3 more 2-player lobbies for Normal(1), Hard(2), Brutal(3) and start all 4!
    let mut hosts = vec![(host0, lobby0_id, 0u8, 7.0_f32)];
    for (diff, expected_ai_income) in [(1u8, 10.0_f32), (2u8, 13.0_f32), (3u8, 16.0_f32)] {
        let (mut ws, _) = connect_async(&url).await.expect("connect host");
        let _ = recv_lobby_json(&mut ws).await;
        send_lobby_json(
            &mut ws,
            &ClientLobbyMsg::CreateMatch {
                match_name: format!("Diff {diff}"),
                max_players: 2,
                commander_name: format!("Host{diff}"),
                map_seed: Some(3100 + diff as u64),
                team_count: Some(2),
                map_type: None,
                map_size: Some("small".to_string()),
                ai_difficulty: Some(diff),
            },
        )
        .await;
        let mid = match recv_lobby_detail(&mut ws).await {
            ServerLobbyMsg::LobbyDetail {
                match_id,
                ai_difficulty,
                slots,
                ..
            } => {
                assert_eq!(ai_difficulty, diff);
                assert_eq!(
                    slots[1].occupant,
                    SlotOccupant::Bot {
                        profile: BotProfile::default().id().to_string()
                    }
                );
                match_id
            }
            other => panic!("expected LobbyDetail for diff={diff}, got {other:?}"),
        };
        hosts.push((ws, mid, diff, expected_ai_income));
    }

    for (ws, mid, diff, expected_ai_income) in &mut hosts {
        send_lobby_json(ws, &ClientLobbyMsg::StartMatch).await;
        let _ = recv_match_session_start_and_baseline(ws).await;
        let incomes: Vec<(u8, bool, f32, f32)> = server
            .with_match_world(*mid, |w| {
                w.players
                    .iter()
                    .map(|ps| {
                        (
                            ps.player_id,
                            ps.player_id != 0,
                            ps.base_passive_income_per_sec,
                            ps.passive_income_per_sec,
                        )
                    })
                    .collect()
            })
            .expect("match world running");

        for (pid, is_ai, base_inc, live_inc) in incomes {
            if is_ai {
                assert!(
                    (base_inc - *expected_ai_income).abs() < 1e-4,
                    "diff={diff} AI player {pid}: expected base income {}, got {base_inc} (live={live_inc})",
                    *expected_ai_income
                );
            } else {
                assert!(
                    (base_inc - 10.0).abs() < 1e-4,
                    "diff={diff} human player {pid}: expected base income 10.0, got {base_inc}"
                );
            }
        }
    }

    let report = server.shutdown().await;
    assert!(
        report
            .metrics
            .active_bot_profiles
            .iter()
            .all(|(_, _, prof)| prof == BotProfile::default().id()),
        "all default MP bots should be the default bot, got {:?}",
        report.metrics.active_bot_profiles
    );
}

#[tokio::test]
async fn multiplayer_bidirectional_map_pings_between_humans_and_allied_bots() {
    use rts_proto::{dequantize_coord, quantize_coord, PingKind};
    use rts_sim::types::{MapPingKind, PlayerCommand};

    let cfg = ServerConfig {
        bind_addr: "127.0.0.1:0".parse().unwrap(),
        tick_interval: Duration::from_millis(15),
        max_matches: 2,
        record_replay: false,
        ..ServerConfig::default()
    };

    let server = GameServer::spawn(cfg).await.expect("spawn server");
    let url = server.ws_url();

    let (mut team0_human, _) = connect_async(&url).await.expect("connect team0_human");
    let (mut team1_human, _) = connect_async(&url).await.expect("connect team1_human");
    let (mut spectator, _) = connect_async(&url).await.expect("connect spectator");
    let _ = recv_lobby_json(&mut team0_human).await;
    let _ = recv_lobby_json(&mut team1_human).await;
    let _ = recv_lobby_json(&mut spectator).await;

    // Create 4-player 2-team match: slots [0,1]=Team 0, [2,3]=Team 1.
    // Slot 0 = team0_human, Slot 1 = AI Bot (Team 0), Slot 2 = team1_human, Slot 3 = AI Bot (Team 1).
    send_lobby_json(
        &mut team0_human,
        &ClientLobbyMsg::CreateMatch {
            match_name: "Ping Parity".to_string(),
            max_players: 4,
            commander_name: "AlphaHuman".to_string(),
            map_seed: Some(9876),
            team_count: Some(2),
            map_type: None,
            map_size: Some("small".to_string()),
            ai_difficulty: Some(1),
        },
    )
    .await;
    let match_id = match recv_lobby_detail(&mut team0_human).await {
        ServerLobbyMsg::LobbyDetail { match_id, .. } => match_id,
        other => panic!("expected LobbyDetail, got {other:?}"),
    };

    // team1_human joins (auto-takes slot 1) then moves to slot 2 (Team 1) so slot 1 becomes a Bot again!
    send_lobby_json(
        &mut team1_human,
        &ClientLobbyMsg::JoinLobby {
            match_id,
            commander_name: "BravoHuman".to_string(),
        },
    )
    .await;
    let _ = recv_lobby_detail(&mut team1_human).await;
    let _ = recv_lobby_detail(&mut team0_human).await;

    send_lobby_json(
        &mut team1_human,
        &ClientLobbyMsg::TakeSlot { slot_index: 2 },
    )
    .await;
    let _ = recv_lobby_detail(&mut team1_human).await;
    let _ = recv_lobby_detail(&mut team0_human).await;

    // Spectator joins and moves to spectate (frees slot 3 -> host restores bot in slot 3)
    send_lobby_json(
        &mut spectator,
        &ClientLobbyMsg::JoinLobby {
            match_id,
            commander_name: "SpecObs".to_string(),
        },
    )
    .await;
    let _ = recv_lobby_detail(&mut spectator).await;
    let _ = recv_lobby_detail(&mut team0_human).await;
    let _ = recv_lobby_detail(&mut team1_human).await;

    send_lobby_json(&mut spectator, &ClientLobbyMsg::Spectate).await;
    let _ = recv_lobby_detail(&mut spectator).await;
    let _ = recv_lobby_detail(&mut team0_human).await;
    let _ = recv_lobby_detail(&mut team1_human).await;

    // Ensure slot 1 (Team 0) and slot 3 (Team 1) are bots
    for slot_idx in [1u8, 3u8] {
        send_lobby_json(
            &mut team0_human,
            &ClientLobbyMsg::AssignSlot {
                slot_index: slot_idx,
                occupant: SlotAssignTarget::Bot {
                    profile: "neon_high".to_string(),
                },
            },
        )
        .await;
        let _ = recv_lobby_detail(&mut team0_human).await;
        let _ = recv_lobby_detail(&mut team1_human).await;
        let _ = recv_lobby_detail(&mut spectator).await;
    }

    // Start match!
    send_lobby_json(&mut team0_human, &ClientLobbyMsg::StartMatch).await;
    let (t0_sess, _, _) = recv_match_session_start_and_baseline(&mut team0_human).await;
    let (t1_sess, _, _) = recv_match_session_start_and_baseline(&mut team1_human).await;
    let (sp_sess, _, _) = recv_match_session_start_and_baseline(&mut spectator).await;
    assert_eq!((t0_sess.player_id, t0_sess.team_id), (0, 0));
    assert_eq!((t1_sess.player_id, t1_sess.team_id), (2, 1));
    assert!(sp_sess.is_spectator);

    // 1. Human -> Allied Bot: team0_human sends TeamPing(Attack, 96.0, 112.0)
    send_msg(
        &mut team0_human,
        &ClientMessage::TeamPing {
            ping_kind: PingKind::Attack,
            x: quantize_coord(96.0),
            z: quantize_coord(112.0),
        },
    )
    .await;

    // Wait for team0_human & spectator to receive the broadcast
    let mut t0_saw_human_ping = 0usize;
    let mut sp_saw_human_ping = 0usize;
    for _ in 0..20 {
        if let ServerMessage::TeamPingBroadcast {
            sender_player_id,
            team_id,
            ping_kind,
            x,
            z,
            ..
        } = recv_msg(&mut team0_human).await
        {
            if sender_player_id == 0 {
                assert_eq!(team_id, 0);
                assert_eq!(ping_kind, PingKind::Attack);
                assert!((dequantize_coord(x) - 96.0).abs() < 0.1);
                assert!((dequantize_coord(z) - 112.0).abs() < 0.1);
                t0_saw_human_ping += 1;
                break;
            }
        }
    }
    for _ in 0..20 {
        if let ServerMessage::TeamPingBroadcast {
            sender_player_id,
            team_id,
            ping_kind,
            ..
        } = recv_msg(&mut spectator).await
        {
            if sender_player_id == 0 {
                assert_eq!(team_id, 0);
                assert_eq!(ping_kind, PingKind::Attack);
                sp_saw_human_ping += 1;
                break;
            }
        }
    }
    assert_eq!(t0_saw_human_ping, 1);
    assert_eq!(sp_saw_human_ping, 1);

    // Confirm human ping landed inside authoritative World.map_pings for allied bots on Team 0!
    let has_human_world_ping = server
        .with_match_world(match_id, |w| {
            w.map_pings.iter().any(|p| {
                p.player_id == 0
                    && p.team_id == 0
                    && p.kind == MapPingKind::Attack
                    && (p.x - 96.0).abs() < 0.2
                    && (p.z - 112.0).abs() < 0.2
            })
        })
        .expect("world exists");
    assert!(
        has_human_world_ping,
        "human TeamPing must be injected into World::map_pings so allied AI bots observe it"
    );

    // 2. Allied Bot -> Human teammates: Team 0 AI bot (player_id = 1) emits PlayerCommand::MapPing
    server
        .with_match_world_mut(match_id, |w| {
            w.apply_player_command(PlayerCommand::MapPing {
                player_id: 1,
                kind: MapPingKind::Defend,
                x: 48.0,
                z: 64.0,
            });
        })
        .expect("inject bot MapPing");

    // Collect several ticks on team0_human, spectator, and team1_human:
    // - team0_human & spectator MUST receive player 1's Defend ping (and NEVER a duplicate of player 0's human ping!)
    // - team1_human MUST NEVER receive any Team 0 ping (neither player 0 nor bot player 1)!
    let mut t0_saw_bot_ping = 0usize;
    let mut t0_dup_human_ping = 0usize;
    let mut sp_saw_bot_ping = 0usize;
    let mut t1_leaked_team0_pings = 0usize;

    for _ in 0..25 {
        match recv_msg(&mut team0_human).await {
            ServerMessage::TeamPingBroadcast {
                sender_player_id,
                team_id,
                ping_kind,
                x,
                z,
                ..
            } => {
                if sender_player_id == 1 {
                    assert_eq!(team_id, 0);
                    assert_eq!(ping_kind, PingKind::Defend);
                    assert!((dequantize_coord(x) - 48.0).abs() < 0.1);
                    assert!((dequantize_coord(z) - 64.0).abs() < 0.1);
                    t0_saw_bot_ping += 1;
                    break;
                } else if sender_player_id == 0 {
                    t0_dup_human_ping += 1;
                }
            }
            _ => continue,
        }
    }

    for _ in 0..25 {
        match recv_msg(&mut spectator).await {
            ServerMessage::TeamPingBroadcast {
                sender_player_id,
                team_id,
                ping_kind,
                ..
            } => {
                if sender_player_id == 1 {
                    assert_eq!(team_id, 0);
                    assert_eq!(ping_kind, PingKind::Defend);
                    sp_saw_bot_ping += 1;
                    break;
                }
            }
            _ => continue,
        }
    }

    // Drain messages on team1_human across several ticks to prove strict team isolation
    for _ in 0..10 {
        if let ServerMessage::TeamPingBroadcast { team_id: 0, .. } =
            recv_msg(&mut team1_human).await
        {
            t1_leaked_team0_pings += 1;
        }
    }

    assert_eq!(
        t0_saw_bot_ping, 1,
        "Team 0 human must receive Team 0 bot's MapPing broadcast"
    );
    assert_eq!(
        t0_dup_human_ping, 0,
        "server must not re-broadcast human pings from World::fx_map_pings"
    );
    assert_eq!(
        sp_saw_bot_ping, 1,
        "omniscient spectator must receive bot MapPing broadcast"
    );
    assert_eq!(
        t1_leaked_team0_pings, 0,
        "opposing Team 1 human must NEVER receive Team 0 human or bot pings"
    );

    let _ = server.shutdown().await;
}

/// Plays two matches of 100 ticks, shuts the server down during a third, and returns the names
/// and contents of the files that are left.
async fn replays_of_three_matches(storage: ReplayStorage) -> Vec<(String, Vec<u8>)> {
    let dir = storage.dir.clone();
    let server = GameServer::spawn(ServerConfig {
        bind_addr: "127.0.0.1:0".parse().unwrap(),
        tick_interval: Duration::from_millis(5),
        record_replay: false,
        replay_keyframe_interval: 20,
        tick_limit: Some(100),
        replay_storage: Some(storage),
        ..ServerConfig::default()
    })
    .await
    .expect("spawn server");
    let (mut ws, _) = connect_async(server.ws_url()).await.expect("connect");
    for i in 0..3 {
        host_match(&mut ws, 2, 2, 1337).await;
        send_lobby_json(&mut ws, &ClientLobbyMsg::StartMatch).await;
        recv_until_match_start_and_baseline(&mut ws).await;
        if i == 2 {
            break;
        }
        let ended = loop {
            if let ServerMessage::MatchEnded { tick, .. } = recv_msg(&mut ws).await {
                break tick;
            }
        };
        assert_eq!(ended, 100, "the match itself is complete");
    }
    for _ in 0..5 {
        recv_msg(&mut ws).await;
    }
    let report = server.shutdown().await;
    assert!(report.replay_bytes.is_none(), "nothing is kept in memory");

    let mut files: Vec<_> = std::fs::read_dir(&dir)
        .expect("the server made the directory")
        .map(|e| e.unwrap().path())
        .map(|path| {
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            (name, std::fs::read(&path).unwrap())
        })
        .collect();
    files.sort();
    std::fs::remove_dir_all(dir.parent().unwrap()).unwrap();
    files
}

fn replay_storage(name: &str) -> ReplayStorage {
    let dir = format!("oa-integration-{name}-{}/replays", std::process::id());
    ReplayStorage {
        dir: std::env::temp_dir().join(dir),
        max_file_bytes: 10 << 20,
        max_total_bytes: u64::MAX,
        min_free_bytes: 0,
    }
}

#[tokio::test]
async fn every_match_leaves_a_replay_even_one_cut_short() {
    let files = replays_of_three_matches(replay_storage("saved")).await;
    assert_eq!(files.len(), 3);
    for (i, (name, bytes)) in files.iter().enumerate() {
        assert!(name.ends_with(&format!("-{}.oareplay", i + 1)), "{name}");
        let reader = ReplayReader::from_zstd_bytes(bytes).expect("readable");
        let summary = reader.verify_integrity().expect("intact");
        assert_eq!(summary.first_tick, 0);
        assert_eq!(summary.match_ended, i < 2);
        if i < 2 {
            assert_eq!(summary.last_tick, 100);
        }
    }
}

#[tokio::test]
async fn a_replay_at_its_maximum_size_ends_early_but_stays_readable() {
    let whole = replays_of_three_matches(replay_storage("whole")).await;
    let max_file_bytes = whole[0].1.len() as u64 * 3 / 4;
    let files = replays_of_three_matches(ReplayStorage {
        max_file_bytes,
        ..replay_storage("limited")
    })
    .await;
    assert_eq!(files.len(), 3);
    for (_, bytes) in &files[..2] {
        assert!(bytes.len() as u64 <= max_file_bytes);
        let reader = ReplayReader::from_zstd_bytes(bytes).expect("readable");
        let summary = reader.verify_integrity().expect("intact");
        assert!((1..100).contains(&summary.last_tick), "{summary:?}");
        assert!(!summary.match_ended);
    }
}

#[tokio::test]
async fn old_replays_are_deleted_when_all_together_get_too_large() {
    let all = replays_of_three_matches(replay_storage("all")).await;
    // Room for the short third one and one of the others.
    let sizes: Vec<u64> = all.iter().map(|(_, bytes)| bytes.len() as u64).collect();
    let files = replays_of_three_matches(ReplayStorage {
        max_total_bytes: sizes[2] + sizes[1] * 3 / 2,
        ..replay_storage("total")
    })
    .await;
    let names: Vec<&str> = files.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(names.len(), 2, "{names:?}");
    assert!(names[0].ends_with("-2.oareplay") && names[1].ends_with("-3.oareplay"));
}

#[tokio::test]
async fn matches_are_not_recorded_while_the_disk_is_nearly_full() {
    let files = replays_of_three_matches(ReplayStorage {
        min_free_bytes: u64::MAX,
        ..replay_storage("full")
    })
    .await;
    assert!(files.is_empty(), "{:?}", files.first().map(|f| &f.0));
}
