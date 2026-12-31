//! Integration tests for HTTP `POST /api/bug-reports` multiplexed with WebSocket game traffic
//! on `GameServer`, including gzip uploads, multiplayer world-state enrichment, validation,
//! rate limiting, disk quota, TLS, disabled mode, and `list_bug_reports`.

use std::io::Write;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use flate2::write::GzEncoder;
use flate2::Compression;
use futures_util::{SinkExt, StreamExt};
use rts_proto::{
    BugReportBundle, BugReportInitialSetup, ClientLobbyMsg, ClientMessage, ServerLobbyMsg,
    ServerMessage,
};
use rts_server::{
    list_bug_reports, verify_bug_report_bundle, BugReportConfig, GameServer, ServerConfig,
    TlsConfig, WebAssetsConfig,
};
use rts_sim::World;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio_tungstenite::tungstenite::Message;

struct TempDir(PathBuf);

impl TempDir {
    fn new(prefix: &str) -> Self {
        let id = rand::random::<u64>();
        let path = std::env::temp_dir().join(format!("{prefix}-{id:016x}"));
        Self(path)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn make_valid_skirmish_bundle(tick: u32, desc: &str) -> BugReportBundle {
    let mut world = World::new_battle(1234, 16);
    for _ in 0..tick {
        world.step();
    }
    let cp = world.to_checkpoint_bytes().expect("checkpoint");
    BugReportBundle::new(
        "skirmish",
        world.tick,
        1234,
        world.terrain.width as u16,
        world.terrain.height as u16,
        0,
        0,
        BugReportInitialSetup::default(),
        Vec::new(),
        None,
        &cp,
        None,
        serde_json::json!({ "source": "integration-test" }),
    )
    .with_details(desc, None, Some("deadbeef".to_string()))
}

fn make_multiplayer_bundle_without_state(tick: u32, desc: &str) -> String {
    serde_json::json!({
        "format": "ochre-alert-bug-report",
        "version": 1,
        "protocol_version": 1,
        "description": desc,
        "git_commit": "cafebabe",
        "mode": "multiplayer",
        "tick": tick,
        "map_seed": 0,
        "map_width": 0,
        "map_height": 0,
        "local_player_id": 0,
        "local_team_id": 0,
        "initial_setup": {
            "kind": "multiplayer",
            "player_count": 0,
            "team_count": 0,
            "bot_profiles": [],
            "map": "alpine_village"
        },
        "replay_commands": [],
        "current_state_b64": "",
        "client_meta": { "source": "mp-client-test" }
    })
    .to_string()
}

struct HttpResp {
    status: u16,
    headers: Vec<(String, String)>,
    body: String,
}

impl HttpResp {
    fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }
}

async fn send_http(
    addr: std::net::SocketAddr,
    method: &str,
    path: &str,
    headers: &[(&str, &str)],
    body: &[u8],
) -> HttpResp {
    let mut stream = TcpStream::connect(addr).await.expect("connect");
    let mut req = format!("{method} {path} HTTP/1.1\r\nHost: {addr}\r\nConnection: close\r\n");
    for (k, v) in headers {
        req.push_str(&format!("{k}: {v}\r\n"));
    }
    req.push_str(&format!("Content-Length: {}\r\n\r\n", body.len()));
    stream.write_all(req.as_bytes()).await.expect("write head");
    if !body.is_empty() {
        stream.write_all(body).await.expect("write body");
    }
    stream.flush().await.expect("flush");

    let mut raw = Vec::new();
    stream.read_to_end(&mut raw).await.expect("read resp");
    parse_http_resp(&raw)
}

fn parse_http_resp(raw: &[u8]) -> HttpResp {
    let sep = raw
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .expect("http header separator");
    let head = std::str::from_utf8(&raw[..sep]).expect("utf8 headers");
    let body = std::str::from_utf8(&raw[sep + 4..])
        .expect("utf8 body")
        .to_string();
    let mut lines = head.split("\r\n");
    let status_line = lines.next().expect("status line");
    let status: u16 = status_line
        .split_whitespace()
        .nth(1)
        .expect("status code")
        .parse()
        .expect("numeric status");
    let mut headers = Vec::new();
    for line in lines {
        if let Some((k, v)) = line.split_once(':') {
            headers.push((k.trim().to_string(), v.trim().to_string()));
        }
    }
    HttpResp {
        status,
        headers,
        body,
    }
}

fn gzip_bytes(input: &[u8]) -> Vec<u8> {
    let mut enc = GzEncoder::new(Vec::new(), Compression::default());
    enc.write_all(input).expect("gzip write");
    enc.finish().expect("gzip finish")
}

#[tokio::test]
async fn http_bug_report_upload_cors_gzip_and_list() {
    let tmp = TempDir::new("oa-br-basic");
    let cfg = ServerConfig {
        bind_addr: "127.0.0.1:0".parse().unwrap(),
        bug_reports: Some(BugReportConfig::new(&tmp.0)),
        record_replay: false,
        ..ServerConfig::default()
    };
    let server = GameServer::spawn(cfg).await.expect("spawn server");

    // Empty TCP readiness probe must not crash or disturb the server.
    {
        let probe = TcpStream::connect(server.addr()).await.expect("probe");
        drop(probe);
    }

    // /healthz
    let health = send_http(server.addr(), "GET", "/healthz", &[], &[]).await;
    assert_eq!(health.status, 200);
    assert!(health.body.contains("\"ok\":true"));

    // CORS preflight OPTIONS
    let opts = send_http(server.addr(), "OPTIONS", "/api/bug-reports", &[], &[]).await;
    assert_eq!(opts.status, 204);
    assert_eq!(opts.header("access-control-allow-origin"), Some("*"));
    assert_eq!(
        opts.header("cross-origin-resource-policy"),
        Some("cross-origin")
    );
    assert!(opts
        .header("access-control-allow-headers")
        .unwrap_or("")
        .contains("X-OA-Reconnect-Token"));

    // Wrong method
    let get_resp = send_http(server.addr(), "GET", "/api/bug-reports", &[], &[]).await;
    assert_eq!(get_resp.status, 405);
    assert_eq!(
        get_resp.header("cross-origin-resource-policy"),
        Some("cross-origin")
    );

    // Valid plain JSON skirmish upload
    let bundle = make_valid_skirmish_bundle(5, "Units stall near ramp");
    let json = bundle.to_json_pretty().unwrap();
    let resp = send_http(
        server.addr(),
        "POST",
        "/api/bug-reports",
        &[("Content-Type", "application/json")],
        json.as_bytes(),
    )
    .await;
    assert_eq!(resp.status, 201, "body={}", resp.body);
    assert_eq!(
        resp.header("cross-origin-resource-policy"),
        Some("cross-origin")
    );
    let body_json: serde_json::Value = serde_json::from_str(&resp.body).unwrap();
    assert_eq!(body_json["enriched_server_state"], false);
    let filename = body_json["filename"].as_str().unwrap();
    let saved_json = std::fs::read_to_string(tmp.0.join(filename)).unwrap();
    let saved_bundle = BugReportBundle::from_json(&saved_json).unwrap();
    let verified = verify_bug_report_bundle(&saved_bundle).expect("saved bundle verifies");
    assert_eq!(verified.tick, 5);
    assert_eq!(verified.description, "Units stall near ramp");

    // Valid gzip-encoded upload
    let bundle2 = make_valid_skirmish_bundle(2, "Compressed report");
    let gz = gzip_bytes(bundle2.to_json_pretty().unwrap().as_bytes());
    let resp2 = send_http(
        server.addr(),
        "POST",
        "/api/bug-reports",
        &[
            ("Content-Type", "application/json"),
            ("Content-Encoding", "gzip"),
        ],
        &gz,
    )
    .await;
    assert_eq!(resp2.status, 201, "body={}", resp2.body);

    // list_bug_reports returns both entries
    let listed = list_bug_reports(&tmp.0).expect("list");
    assert_eq!(listed.len(), 2);

    server.shutdown().await;
}

#[tokio::test]
async fn multiplayer_upload_enriches_authoritative_state_over_shared_port() {
    let tmp = TempDir::new("oa-br-mp");
    let cfg = ServerConfig {
        bind_addr: "127.0.0.1:0".parse().unwrap(),
        tick_interval: Duration::from_millis(10),
        bug_reports: Some(BugReportConfig::new(&tmp.0)),
        record_replay: false,
        ..ServerConfig::default()
    };
    let server = GameServer::spawn(cfg).await.expect("spawn server");

    // Connect a real WebSocket client on the same port and start a match.
    let (mut ws, _) = tokio_tungstenite::connect_async(server.ws_url())
        .await
        .expect("ws connect");

    let create = ClientMessage::lobby_json(&ClientLobbyMsg::CreateMatch {
        match_name: "Enrich Test".to_string(),
        max_players: 2,
        commander_name: "Tester".to_string(),
        map_seed: Some(777),
        team_count: Some(2),
        map_type: None,
        map_size: Some("small".to_string()),
        ai_difficulty: None,
    });
    ws.send(Message::Binary(create.encode().into()))
        .await
        .unwrap();
    let start = ClientMessage::lobby_json(&ClientLobbyMsg::StartMatch);
    ws.send(Message::Binary(start.encode().into()))
        .await
        .unwrap();

    let mut match_id = 0u32;
    let mut reconnect_token = String::new();
    let deadline = Instant::now() + Duration::from_secs(5);
    while Instant::now() < deadline {
        let Some(Ok(Message::Binary(data))) =
            tokio::time::timeout(Duration::from_secs(2), ws.next())
                .await
                .ok()
                .flatten()
        else {
            break;
        };
        if let Ok(ServerMessage::LobbyJson { json }) = ServerMessage::decode(&data) {
            if let Ok(ServerLobbyMsg::MatchSession {
                match_id: mid,
                reconnect_token: tok,
                ..
            }) = ServerLobbyMsg::from_json(&json)
            {
                match_id = mid;
                reconnect_token = tok;
                break;
            }
        }
    }
    assert!(match_id > 0 && !reconnect_token.is_empty());

    // Wait for a few simulation ticks so authoritative tick > 0.
    tokio::time::sleep(Duration::from_millis(80)).await;

    // Upload with valid match id + token -> server enriches with live World checkpoint.
    let mp_json = make_multiplayer_bundle_without_state(0, "MP desync check");
    let mid_str = match_id.to_string();
    let enriched_resp = send_http(
        server.addr(),
        "POST",
        "/api/bug-reports",
        &[
            ("Content-Type", "application/json"),
            ("X-OA-Match-Id", &mid_str),
            ("X-OA-Reconnect-Token", &reconnect_token),
        ],
        mp_json.as_bytes(),
    )
    .await;
    assert_eq!(enriched_resp.status, 201, "body={}", enriched_resp.body);
    let body_json: serde_json::Value = serde_json::from_str(&enriched_resp.body).unwrap();
    assert_eq!(body_json["enriched_server_state"], true);

    let filename = body_json["filename"].as_str().unwrap();
    let saved_json = std::fs::read_to_string(tmp.0.join(filename)).unwrap();
    let saved_bundle = BugReportBundle::from_json(&saved_json).unwrap();
    assert!(!saved_bundle.current_state_b64.is_empty());
    assert_eq!(saved_bundle.map_seed, 777);
    assert_eq!(saved_bundle.client_meta["serverEnriched"], true);
    assert_eq!(saved_bundle.client_meta["clientReportedTick"], 0);
    let verified = verify_bug_report_bundle(&saved_bundle).expect("enriched MP bundle verifies");
    assert!(verified.tick > 0);

    // Upload with wrong token -> still accepted as unenriched client-only MP report.
    let unenriched_resp = send_http(
        server.addr(),
        "POST",
        "/api/bug-reports",
        &[
            ("Content-Type", "application/json"),
            ("X-OA-Match-Id", &mid_str),
            ("X-OA-Reconnect-Token", "999999999999"),
        ],
        mp_json.as_bytes(),
    )
    .await;
    assert_eq!(unenriched_resp.status, 201, "body={}", unenriched_resp.body);
    let body2: serde_json::Value = serde_json::from_str(&unenriched_resp.body).unwrap();
    assert_eq!(body2["enriched_server_state"], false);

    // WebSocket connection must still be alive and responsive.
    let ping = ClientMessage::Ping { client_time_ms: 42 };
    ws.send(Message::Binary(ping.encode().into()))
        .await
        .unwrap();
    let mut got_pong = false;
    for _ in 0..32 {
        if let Ok(Some(Ok(Message::Binary(data)))) =
            tokio::time::timeout(Duration::from_secs(2), ws.next()).await
        {
            if matches!(
                ServerMessage::decode(&data),
                Ok(ServerMessage::Pong {
                    client_time_ms: 42,
                    ..
                })
            ) {
                got_pong = true;
                break;
            }
        }
    }
    assert!(got_pong, "WebSocket ping/pong should stay alive");

    let _ = ws.close(None).await;
    server.shutdown().await;
}

#[tokio::test]
async fn validation_limits_quota_and_disabled_endpoint() {
    let tmp = TempDir::new("oa-br-limits");
    let mut br_cfg = BugReportConfig::new(&tmp.0);
    br_cfg.max_bytes = 4 * 1024 * 1024;
    br_cfg.per_ip_limit = 2;
    br_cfg.per_ip_window = Duration::from_secs(60);

    let cfg = ServerConfig {
        bind_addr: "127.0.0.1:0".parse().unwrap(),
        bug_reports: Some(br_cfg),
        record_replay: false,
        ..ServerConfig::default()
    };
    let server = GameServer::spawn(cfg).await.expect("spawn");

    // 1. Invalid JSON -> 400 (consumes 1 rate limit slot)
    let bad = send_http(
        server.addr(),
        "POST",
        "/api/bug-reports",
        &[("Content-Type", "application/json")],
        b"{not json",
    )
    .await;
    assert_eq!(bad.status, 400);

    // 2. Bad PNG magic -> 400 (consumes 2nd rate limit slot)
    let mut bad_png = make_valid_skirmish_bundle(0, "bad png");
    bad_png.screenshot_png_b64 = Some(rts_proto::encode_base64(b"not-a-png-file"));
    let bad_png_resp = send_http(
        server.addr(),
        "POST",
        "/api/bug-reports",
        &[("Content-Type", "application/json")],
        bad_png.to_json_pretty().unwrap().as_bytes(),
    )
    .await;
    assert_eq!(bad_png_resp.status, 400, "body={}", bad_png_resp.body);

    // 3. Rate limit exceeded -> 429 with Retry-After
    let rl = send_http(
        server.addr(),
        "POST",
        "/api/bug-reports",
        &[("Content-Type", "application/json")],
        b"{}",
    )
    .await;
    assert_eq!(rl.status, 429);
    assert!(rl.header("retry-after").is_some());
    server.shutdown().await;

    // 4. Oversized body & gzip bomb -> 413
    let tmp_bomb = TempDir::new("oa-br-bomb");
    let mut br_bomb = BugReportConfig::new(&tmp_bomb.0);
    br_bomb.max_bytes = 2048;
    let server_bomb = GameServer::spawn(ServerConfig {
        bind_addr: "127.0.0.1:0".parse().unwrap(),
        bug_reports: Some(br_bomb),
        record_replay: false,
        ..ServerConfig::default()
    })
    .await
    .unwrap();

    let big_plain = vec![b'x'; 4096];
    let resp_big = send_http(
        server_bomb.addr(),
        "POST",
        "/api/bug-reports",
        &[("Content-Type", "application/json")],
        &big_plain,
    )
    .await;
    assert_eq!(resp_big.status, 413);

    // Small compressed gzip that expands beyond 2048 bytes.
    let bomb_gz = gzip_bytes(&vec![b' '; 16 * 1024]);
    assert!(bomb_gz.len() < 2048);
    let resp_bomb = send_http(
        server_bomb.addr(),
        "POST",
        "/api/bug-reports",
        &[
            ("Content-Type", "application/json"),
            ("Content-Encoding", "gzip"),
        ],
        &bomb_gz,
    )
    .await;
    assert_eq!(resp_bomb.status, 413);
    server_bomb.shutdown().await;

    // 5. Disk quota -> 507
    let tmp_quota = TempDir::new("oa-br-quota");
    let mut br_quota = BugReportConfig::new(&tmp_quota.0);
    br_quota.max_disk_bytes = 128;
    let server_quota = GameServer::spawn(ServerConfig {
        bind_addr: "127.0.0.1:0".parse().unwrap(),
        bug_reports: Some(br_quota),
        record_replay: false,
        ..ServerConfig::default()
    })
    .await
    .unwrap();
    let mp_json = make_multiplayer_bundle_without_state(0, "quota check");
    let resp_quota = send_http(
        server_quota.addr(),
        "POST",
        "/api/bug-reports",
        &[("Content-Type", "application/json")],
        mp_json.as_bytes(),
    )
    .await;
    assert_eq!(resp_quota.status, 507, "body={}", resp_quota.body);
    server_quota.shutdown().await;

    // 6a. Disabled endpoint with `web_assets: Some(...)` -> 404 disabled JSON
    let tmp_web_off = TempDir::new("oa-br-web-off");
    std::fs::create_dir_all(&tmp_web_off.0).unwrap();
    let server_web_off = GameServer::spawn(ServerConfig {
        bind_addr: "127.0.0.1:0".parse().unwrap(),
        web_assets: Some(WebAssetsConfig {
            dir: tmp_web_off.0.clone(),
            env_label: None,
        }),
        bug_reports: None,
        record_replay: false,
        ..ServerConfig::default()
    })
    .await
    .unwrap();
    let resp_web_off = send_http(
        server_web_off.addr(),
        "POST",
        "/api/bug-reports",
        &[("Content-Type", "application/json")],
        mp_json.as_bytes(),
    )
    .await;
    assert_eq!(resp_web_off.status, 404, "body={}", resp_web_off.body);
    assert!(resp_web_off.body.contains("disabled"));
    server_web_off.shutdown().await;

    // 6b. WS-only mode (`web_assets: None, bug_reports: None`) does not serve HTTP uploads
    let server_off = GameServer::spawn(ServerConfig {
        bind_addr: "127.0.0.1:0".parse().unwrap(),
        web_assets: None,
        bug_reports: None,
        record_replay: false,
        ..ServerConfig::default()
    })
    .await
    .unwrap();
    let mut raw_stream = TcpStream::connect(server_off.addr()).await.unwrap();
    let req = format!(
        "POST /api/bug-reports HTTP/1.1\r\nHost: {}\r\nContent-Type: application/json\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{mp_json}",
        server_off.addr(),
        mp_json.len()
    );
    raw_stream.write_all(req.as_bytes()).await.unwrap();
    let mut raw_buf = [0u8; 256];
    let n = tokio::time::timeout(Duration::from_secs(2), raw_stream.read(&mut raw_buf))
        .await
        .expect("timeout")
        .unwrap_or(0);
    let reply = String::from_utf8_lossy(&raw_buf[..n]);
    assert!(
        !reply.starts_with("HTTP/1.1 200") && !reply.starts_with("HTTP/1.1 201"),
        "ws-only server must not accept HTTP bug report uploads, got: {reply:?}"
    );
    server_off.shutdown().await;
}

#[tokio::test]
#[allow(deprecated)]
async fn tls_server_serves_https_bug_report_upload() {
    let tmp = TempDir::new("oa-br-tls");
    let cert_dir = TempDir::new("oa-br-cert");
    std::fs::create_dir_all(&cert_dir.0).unwrap();

    let certified = rcgen::generate_simple_self_signed(vec!["localhost".to_string()]).unwrap();
    let cert_path = cert_dir.0.join("cert.pem");
    let key_path = cert_dir.0.join("key.pem");
    std::fs::write(&cert_path, certified.cert.pem()).unwrap();
    std::fs::write(&key_path, certified.key_pair.serialize_pem()).unwrap();

    let server = GameServer::spawn(ServerConfig {
        bind_addr: "127.0.0.1:0".parse().unwrap(),
        tls: Some(TlsConfig {
            cert_path: cert_path.clone(),
            key_path,
        }),
        bug_reports: Some(BugReportConfig::new(&tmp.0)),
        record_replay: false,
        ..ServerConfig::default()
    })
    .await
    .expect("spawn tls server");
    assert!(server.http_url().starts_with("https://"));

    // Build a rustls client trusting the self-signed test cert.
    let mut root_store = rustls::RootCertStore::empty();
    let cert_der = rustls::pki_types::CertificateDer::from(certified.cert.der().to_vec());
    root_store.add(cert_der).unwrap();
    let client_cfg = rustls::ClientConfig::builder_with_provider(Arc::new(
        rustls::crypto::ring::default_provider(),
    ))
    .with_safe_default_protocol_versions()
    .unwrap()
    .with_root_certificates(root_store)
    .with_no_client_auth();
    let connector = tokio_rustls::TlsConnector::from(Arc::new(client_cfg));

    let tcp = TcpStream::connect(server.addr()).await.unwrap();
    let server_name = rustls::pki_types::ServerName::try_from("localhost").unwrap();
    let mut tls = connector.connect(server_name, tcp).await.unwrap();

    let body = make_multiplayer_bundle_without_state(12, "TLS upload");
    let req = format!(
        "POST /api/bug-reports HTTP/1.1\r\nHost: localhost\r\nContent-Type: application/json\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{body}",
        body.len()
    );
    tls.write_all(req.as_bytes()).await.unwrap();
    tls.flush().await.unwrap();

    let mut raw = Vec::new();
    tls.read_to_end(&mut raw).await.unwrap();
    let resp = parse_http_resp(&raw);
    assert_eq!(resp.status, 201, "body={}", resp.body);
    assert_eq!(list_bug_reports(&tmp.0).unwrap().len(), 1);

    server.shutdown().await;
}

#[tokio::test]
async fn web_dir_and_bug_reports_work_together_including_keep_alive() {
    let tmp_reports = TempDir::new("oa-br-webdir-reports");
    let tmp_web = TempDir::new("oa-br-webdir-assets");
    std::fs::create_dir_all(&tmp_web.0).unwrap();
    std::fs::write(
        tmp_web.0.join("index.html"),
        "<!doctype html><html><head><title>Ochre Alert</title></head><body>ok</body></html>",
    )
    .unwrap();

    let server = GameServer::spawn(ServerConfig {
        bind_addr: "127.0.0.1:0".parse().unwrap(),
        web_assets: Some(WebAssetsConfig {
            dir: tmp_web.0.clone(),
            env_label: Some("dev".to_string()),
        }),
        bug_reports: Some(BugReportConfig::new(&tmp_reports.0)),
        allow_any_version: true,
        record_replay: false,
        ..ServerConfig::default()
    })
    .await
    .expect("spawn server with web_dir + bug_reports");

    // Reuse a SINGLE TCP keep-alive connection: GET / then POST /api/bug-reports.
    let mut stream = TcpStream::connect(server.addr()).await.expect("connect");
    let get_index = format!(
        "GET / HTTP/1.1\r\nHost: {}\r\nConnection: keep-alive\r\n\r\n",
        server.addr()
    );
    stream.write_all(get_index.as_bytes()).await.unwrap();
    stream.flush().await.unwrap();

    let mut index_raw = Vec::new();
    let mut chunk = [0u8; 4096];
    let index_resp = loop {
        let n = stream.read(&mut chunk).await.expect("read index");
        assert!(n > 0, "unexpected EOF reading index.html");
        index_raw.extend_from_slice(&chunk[..n]);
        if let Some(sep) = index_raw.windows(4).position(|w| w == b"\r\n\r\n") {
            let head = std::str::from_utf8(&index_raw[..sep]).unwrap();
            let content_len: usize = head
                .lines()
                .find_map(|l| {
                    let (k, v) = l.split_once(':')?;
                    k.eq_ignore_ascii_case("content-length")
                        .then(|| v.trim().parse().ok())
                        .flatten()
                })
                .expect("content-length on index.html");
            if index_raw.len() >= sep + 4 + content_len {
                break parse_http_resp(&index_raw[..sep + 4 + content_len]);
            }
        }
    };
    assert_eq!(index_resp.status, 200);
    assert_eq!(
        index_resp.header("cross-origin-opener-policy"),
        Some("same-origin")
    );
    assert_eq!(
        index_resp.header("cross-origin-embedder-policy"),
        Some("require-corp")
    );
    assert!(index_resp
        .body
        .contains(r#"<meta name="ochre-server" content="same-origin" />"#));

    // Now send POST /api/bug-reports on that exact same keep-alive socket!
    let mp_body = make_multiplayer_bundle_without_state(9, "Keep-alive web_dir upload");
    let post_req = format!(
        "POST /api/bug-reports HTTP/1.1\r\nHost: {}\r\nContent-Type: application/json\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{mp_body}",
        server.addr(),
        mp_body.len()
    );
    stream.write_all(post_req.as_bytes()).await.unwrap();
    stream.flush().await.unwrap();

    let mut post_raw = Vec::new();
    stream.read_to_end(&mut post_raw).await.unwrap();
    let post_resp = parse_http_resp(&post_raw);
    assert_eq!(post_resp.status, 201, "body={}", post_resp.body);
    assert_eq!(
        post_resp.header("cross-origin-resource-policy"),
        Some("cross-origin")
    );
    assert_eq!(list_bug_reports(&tmp_reports.0).unwrap().len(), 1);

    // /healthz still reports web_dir: true
    let health = send_http(server.addr(), "GET", "/healthz", &[], &[]).await;
    assert_eq!(health.status, 200);
    let health_json: serde_json::Value = serde_json::from_str(&health.body).unwrap();
    assert_eq!(health_json["web_dir"], true);

    // WebSocket still connects on the same port
    let (mut ws, _) = tokio_tungstenite::connect_async(server.ws_url())
        .await
        .expect("ws connect with web_dir + bug_reports");
    let _ = ws.close(None).await;

    server.shutdown().await;
}
