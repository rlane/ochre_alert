//! End-to-end tests for structured `event=...` telemetry logs emitted by `rts-server`.

use std::collections::BTreeMap;
use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use rts_proto::{ClientLobbyMsg, ClientMessage, ServerLobbyMsg, ServerMessage};
use rts_server::{GameServer, ServerConfig};
use rts_sim::types::MatchStatus;
use tokio::sync::mpsc;
use tokio::time::timeout;
use tokio_tungstenite::{connect_async, tungstenite::Message};

type WsStream =
    tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>;

fn parse_event(line: &str) -> BTreeMap<String, String> {
    assert!(
        line.starts_with("event="),
        "expected structured line starting with event=, got {line:?}"
    );
    let mut fields = BTreeMap::new();
    for token in line.split_whitespace() {
        let (k, v) = token
            .split_once('=')
            .unwrap_or_else(|| panic!("token {token:?} missing '=' in {line:?}"));
        assert!(!k.is_empty(), "empty key in {line:?}");
        assert!(!v.is_empty(), "empty value for {k} in {line:?}");
        fields.insert(k.to_string(), v.to_string());
    }
    fields
}

async fn send_lobby_json(ws: &mut WsStream, msg: &ClientLobbyMsg) {
    let frame = ClientMessage::lobby_json(msg).encode();
    ws.send(Message::Binary(frame.into()))
        .await
        .expect("send lobby json");
}

async fn recv_server_msg(ws: &mut WsStream) -> ServerMessage {
    timeout(Duration::from_secs(5), async {
        loop {
            match ws.next().await {
                Some(Ok(Message::Binary(data))) => {
                    return ServerMessage::decode(&data).expect("decode server message");
                }
                Some(Ok(_)) => continue,
                other => panic!("unexpected ws item: {other:?}"),
            }
        }
    })
    .await
    .expect("timed out waiting for server message")
}

async fn recv_lobby_msg(ws: &mut WsStream) -> ServerLobbyMsg {
    timeout(Duration::from_secs(5), async {
        loop {
            if let ServerMessage::LobbyJson { json } = recv_server_msg(ws).await {
                match ServerLobbyMsg::from_json(&json).expect("parse ServerLobbyMsg") {
                    ServerLobbyMsg::ServerInfo { .. } | ServerLobbyMsg::LobbyList { .. } => {
                        continue
                    }
                    other => return other,
                }
            }
        }
    })
    .await
    .expect("timed out waiting for lobby message")
}

async fn host_match(ws: &mut WsStream, map_type: &str, map_size: &str, seed: u64) -> u32 {
    send_lobby_json(
        ws,
        &ClientLobbyMsg::CreateMatch {
            match_name: "Stats Test".to_string(),
            max_players: 2,
            commander_name: "Host".to_string(),
            map_seed: Some(seed),
            team_count: Some(2),
            map_type: Some(map_type.to_string()),
            map_size: Some(map_size.to_string()),
            ai_difficulty: None,
        },
    )
    .await;
    match recv_lobby_msg(ws).await {
        ServerLobbyMsg::LobbyDetail { match_id, .. } => match_id,
        other => panic!("expected LobbyDetail, got {other:?}"),
    }
}

/// Starts the hosted lobby and returns `(match_id, reconnect_token)`.
async fn start_and_recv_session(ws: &mut WsStream) -> (u32, String) {
    send_lobby_json(ws, &ClientLobbyMsg::StartMatch).await;
    timeout(Duration::from_secs(10), async {
        loop {
            if let ServerMessage::LobbyJson { json } = recv_server_msg(ws).await {
                if let ServerLobbyMsg::MatchSession {
                    match_id,
                    reconnect_token,
                    ..
                } = ServerLobbyMsg::from_json(&json).expect("parse ServerLobbyMsg")
                {
                    return (match_id, reconnect_token);
                }
            }
        }
    })
    .await
    .expect("timed out waiting for MatchSession")
}

async fn recv_event_matching(
    rx: &mut mpsc::UnboundedReceiver<String>,
    seen: &mut Vec<BTreeMap<String, String>>,
    pred: impl Fn(&BTreeMap<String, String>) -> bool,
) -> BTreeMap<String, String> {
    if let Some(existing) = seen.iter().find(|e| pred(e)).cloned() {
        return existing;
    }
    timeout(Duration::from_secs(10), async {
        loop {
            let line = rx.recv().await.expect("log sink closed before event");
            let parsed = parse_event(&line);
            let matched = pred(&parsed);
            seen.push(parsed.clone());
            if matched {
                return parsed;
            }
        }
    })
    .await
    .expect("timed out waiting for matching log event")
}

fn drain_events(
    rx: &mut mpsc::UnboundedReceiver<String>,
    seen: &mut Vec<BTreeMap<String, String>>,
) {
    while let Ok(line) = rx.try_recv() {
        seen.push(parse_event(&line));
    }
}

#[tokio::test]
async fn logs_match_lifecycle_and_periodic_status_only_when_active() {
    let (tx, mut rx) = mpsc::unbounded_channel();
    let server = GameServer::spawn(ServerConfig {
        bind_addr: "127.0.0.1:0".parse().unwrap(),
        tick_interval: Duration::from_millis(5),
        tick_limit: Some(60),
        record_replay: false,
        stats_log_interval: Some(Duration::from_millis(60)),
        log_sink: Some(tx),
        ..ServerConfig::default()
    })
    .await
    .expect("spawn server");

    let mut seen = Vec::new();
    let started = recv_event_matching(&mut rx, &mut seen, |e| e["event"] == "server_started").await;
    assert_eq!(started["proto"], rts_proto::PROTOCOL_VERSION.to_string());
    assert_eq!(started["tick_hz"], rts_proto::DEFAULT_TICK_HZ.to_string());

    // Idle server must stay silent on periodic server_status.
    tokio::time::sleep(Duration::from_millis(180)).await;
    drain_events(&mut rx, &mut seen);
    assert!(
        !seen.iter().any(|e| e["event"] == "server_status"),
        "expected no server_status while idle, got {seen:?}"
    );

    let (mut ws, _) = connect_async(server.ws_url()).await.expect("connect");
    let match_id = host_match(&mut ws, "Alpine Village", "small", 1337).await;
    let lobby_created =
        recv_event_matching(&mut rx, &mut seen, |e| e["event"] == "lobby_created").await;
    assert_eq!(lobby_created["match_id"], match_id.to_string());
    assert_eq!(lobby_created["map"], "alpine_village");
    assert_eq!(lobby_created["map_size"], "small");

    start_and_recv_session(&mut ws).await;
    let match_started =
        recv_event_matching(&mut rx, &mut seen, |e| e["event"] == "match_started").await;
    assert_eq!(match_started["match_id"], match_id.to_string());
    assert_eq!(match_started["map"], "alpine_village");
    assert_eq!(match_started["map_size"], "small");
    assert_eq!(match_started["map_dims"], "192x192");
    assert_eq!(match_started["humans"], "1");
    assert_eq!(match_started["bots"], "1");
    assert_eq!(match_started["running_matches"], "1");

    let match_finished =
        recv_event_matching(&mut rx, &mut seen, |e| e["event"] == "match_finished").await;
    assert_eq!(match_finished["match_id"], match_id.to_string());
    assert_eq!(match_finished["reason"], "tick_limit");
    assert_eq!(match_finished["winner_team"], "none");
    assert_eq!(match_finished["winner_kind"], "none");
    assert_eq!(match_finished["ticks"], "60");
    assert_eq!(match_finished["running_matches"], "0");

    // Allow any single trailing partial-interval status to emit, then assert silence.
    tokio::time::sleep(Duration::from_millis(120)).await;
    drain_events(&mut rx, &mut seen);
    let statuses: Vec<&BTreeMap<String, String>> = seen
        .iter()
        .filter(|e| e["event"] == "server_status")
        .collect();
    let active_status = statuses
        .iter()
        .find(|e| e["running_matches"] == "1")
        .expect("expected at least one active server_status event");
    assert!(
        active_status["peak_running_matches"]
            .parse::<usize>()
            .unwrap()
            >= 1
    );
    assert_eq!(active_status["humans"], "1");
    assert_eq!(active_status["connected_humans"], "1");
    assert_eq!(active_status["bots"], "1");
    assert!(active_status["units"].parse::<usize>().unwrap() >= 1);
    assert!(active_status["ticks"].parse::<u64>().unwrap() >= 1);
    assert!(active_status["tick_p50_ms"].parse::<f64>().is_ok());
    assert!(active_status["tick_p95_ms"].parse::<f64>().is_ok());
    assert!(active_status["tick_max_ms"].parse::<f64>().is_ok());
    #[cfg(unix)]
    {
        let cpu: f64 = active_status["cpu_pct"].parse().expect("cpu_pct float");
        assert!(cpu.is_finite() && cpu >= 0.0);
    }
    #[cfg(target_os = "linux")]
    if let Some(sys) = active_status.get("sys_cpu_pct") {
        let sys: f64 = sys.parse().expect("sys_cpu_pct float");
        assert!(sys.is_finite() && (0.0..=100.0).contains(&sys));
    }

    let status_count_after_trailing = statuses.len();
    tokio::time::sleep(Duration::from_millis(180)).await;
    drain_events(&mut rx, &mut seen);
    let status_count_later = seen
        .iter()
        .filter(|e| e["event"] == "server_status")
        .count();
    assert_eq!(
        status_count_later, status_count_after_trailing,
        "expected server_status to stop once idle again"
    );

    server.shutdown().await;
    drain_events(&mut rx, &mut seen);
    let stopped = seen
        .iter()
        .find(|e| e["event"] == "server_stopped")
        .expect("server_stopped event");
    assert_eq!(stopped["matches_started"], "1");
    assert_eq!(stopped["matches_finished"], "1");
    assert_eq!(stopped["peak_running_matches"], "1");
}

#[tokio::test]
async fn logs_concurrent_matches_rejection_rejoin_abandon_and_shutdown() {
    let (tx, mut rx) = mpsc::unbounded_channel();
    let server = GameServer::spawn(ServerConfig {
        bind_addr: "127.0.0.1:0".parse().unwrap(),
        max_matches: 2,
        empty_match_grace: Duration::from_millis(80),
        tick_interval: Duration::from_millis(10),
        record_replay: false,
        stats_log_interval: Some(Duration::from_millis(60)),
        log_sink: Some(tx),
        ..ServerConfig::default()
    })
    .await
    .expect("spawn server");

    let mut seen = Vec::new();
    let (mut ws1, _) = connect_async(server.ws_url()).await.expect("connect 1");
    let (mut ws2, _) = connect_async(server.ws_url()).await.expect("connect 2");
    host_match(&mut ws1, "Alpine Village", "small", 11).await;
    let (_m1, _) = start_and_recv_session(&mut ws1).await;
    host_match(&mut ws2, "Urban Desert", "small", 22).await;
    let (m2, m2_token) = start_and_recv_session(&mut ws2).await;
    assert_eq!(m2, 2);

    // 3rd lobby must be rejected with reason=server_full.
    let (mut ws3, _) = connect_async(server.ws_url()).await.expect("connect 3");
    send_lobby_json(
        &mut ws3,
        &ClientLobbyMsg::CreateMatch {
            match_name: "Overflow".to_string(),
            max_players: 2,
            commander_name: "Late".to_string(),
            map_seed: Some(33),
            team_count: Some(2),
            map_type: None,
            map_size: Some("small".to_string()),
            ai_difficulty: None,
        },
    )
    .await;
    match recv_lobby_msg(&mut ws3).await {
        ServerLobbyMsg::LobbyError { code, .. } => assert_eq!(code, "server_full"),
        other => panic!("expected server_full error, got {other:?}"),
    }
    let rejected =
        recv_event_matching(&mut rx, &mut seen, |e| e["event"] == "lobby_rejected").await;
    assert_eq!(rejected["reason"], "server_full");

    // Wait for a periodic status snapshot observing both matches concurrently.
    let both = recv_event_matching(&mut rx, &mut seen, |e| {
        e["event"] == "server_status" && e["running_matches"] == "2"
    })
    .await;
    assert_eq!(both["peak_running_matches"], "2");

    // Disconnect and rejoin human 2.
    drop(ws2);
    let (mut ws2b, _) = connect_async(server.ws_url()).await.expect("reconnect 2");
    send_lobby_json(
        &mut ws2b,
        &ClientLobbyMsg::RejoinMatch {
            match_id: m2,
            reconnect_token: m2_token,
            commander_name: Some("Host".to_string()),
        },
    )
    .await;
    let rejoined =
        recv_event_matching(&mut rx, &mut seen, |e| e["event"] == "match_rejoined").await;
    assert_eq!(rejoined["match_id"], "2");
    assert_eq!(rejoined["spectator"], "false");
    assert_eq!(rejoined["match_reconnects"], "1");

    // Disconnect human 1 and let empty_match_grace expire.
    drop(ws1);
    let abandoned = recv_event_matching(&mut rx, &mut seen, |e| {
        e["event"] == "match_finished" && e["match_id"] == "1"
    })
    .await;
    assert_eq!(abandoned["reason"], "abandoned");
    assert_eq!(abandoned["connected_humans"], "0");
    assert_eq!(abandoned["running_matches"], "1");

    // Shut down while match 2 is still running.
    server.shutdown().await;
    drain_events(&mut rx, &mut seen);
    let shutdown_finish = seen
        .iter()
        .find(|e| e["event"] == "match_finished" && e["match_id"] == "2")
        .expect("match 2 shutdown match_finished");
    assert_eq!(shutdown_finish["reason"], "shutdown");
    assert_eq!(shutdown_finish["reconnects"], "1");
    assert_eq!(shutdown_finish["running_matches"], "0");

    let stopped = seen
        .iter()
        .find(|e| e["event"] == "server_stopped")
        .expect("server_stopped");
    assert_eq!(stopped["matches_started"], "2");
    assert_eq!(stopped["matches_finished"], "2");
    assert_eq!(stopped["peak_running_matches"], "2");
}

#[tokio::test]
async fn logs_lobby_closed_without_starting() {
    let (tx, mut rx) = mpsc::unbounded_channel();
    let server = GameServer::spawn(ServerConfig {
        bind_addr: "127.0.0.1:0".parse().unwrap(),
        record_replay: false,
        stats_log_interval: None,
        log_sink: Some(tx),
        ..ServerConfig::default()
    })
    .await
    .expect("spawn server");

    let mut seen = Vec::new();
    let (mut ws, _) = connect_async(server.ws_url()).await.expect("connect");
    let match_id = host_match(&mut ws, "Farmland", "small", 77).await;
    drop(ws);

    let closed = recv_event_matching(&mut rx, &mut seen, |e| e["event"] == "lobby_closed").await;
    assert_eq!(closed["match_id"], match_id.to_string());
    assert_eq!(closed["reason"], "empty");

    server.shutdown().await;
    drain_events(&mut rx, &mut seen);
    assert!(!seen.iter().any(|e| e["event"] == "match_started"));
    assert!(!seen.iter().any(|e| e["event"] == "match_finished"));
}

#[tokio::test]
async fn logs_elimination_victory_and_draw() {
    let (tx, mut rx) = mpsc::unbounded_channel();
    let server = GameServer::spawn(ServerConfig {
        bind_addr: "127.0.0.1:0".parse().unwrap(),
        tick_interval: Duration::from_millis(5),
        record_replay: false,
        stats_log_interval: None,
        log_sink: Some(tx),
        ..ServerConfig::default()
    })
    .await
    .expect("spawn server");

    let mut seen = Vec::new();
    let (mut ws, _) = connect_async(server.ws_url()).await.expect("connect");

    let m1 = host_match(&mut ws, "Alpine Village", "small", 101).await;
    start_and_recv_session(&mut ws).await;
    server
        .with_match_world_mut(m1, |w| {
            w.match_status = MatchStatus::Victory { winning_team: 0 };
        })
        .expect("match 1 world exists");
    let win = recv_event_matching(&mut rx, &mut seen, |e| {
        e["event"] == "match_finished" && e["match_id"] == m1.to_string()
    })
    .await;
    assert_eq!(win["reason"], "elimination");
    assert_eq!(win["winner_team"], "0");
    assert_eq!(win["winner_kind"], "human");

    let m2 = host_match(&mut ws, "Urban Desert", "small", 102).await;
    start_and_recv_session(&mut ws).await;
    server
        .with_match_world_mut(m2, |w| {
            w.match_status = MatchStatus::Draw;
        })
        .expect("match 2 world exists");
    let draw = recv_event_matching(&mut rx, &mut seen, |e| {
        e["event"] == "match_finished" && e["match_id"] == m2.to_string()
    })
    .await;
    assert_eq!(draw["reason"], "draw");
    assert_eq!(draw["winner_team"], "none");
    assert_eq!(draw["winner_kind"], "none");

    server.shutdown().await;
}
