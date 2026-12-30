//! Integration tests for `rts-server --web-dir` HTTP static asset serving + WebSocket multiplexing.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use rts_proto::{ClientLobbyMsg, ClientMessage, ServerLobbyMsg, ServerMessage};
use rts_server::{GameServer, ServerConfig, WebAssetsConfig, GIT_COMMIT};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::time::timeout;
use tokio_tungstenite::{connect_async, tungstenite::Message};

static NEXT_TMP_ID: AtomicU64 = AtomicU64::new(1);

struct TempDir {
    path: PathBuf,
}

impl TempDir {
    fn new(prefix: &str) -> Self {
        let id = NEXT_TMP_ID.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!("{prefix}-{}-{id}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).expect("create temp dir");
        Self { path }
    }

    fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

struct HttpResponse {
    status_line: String,
    headers: BTreeMap<String, String>,
    body: Vec<u8>,
}

async fn read_http_response(stream: &mut TcpStream, is_head: bool) -> HttpResponse {
    let mut buf = Vec::new();
    let mut chunk = [0u8; 4096];
    let head_end = timeout(Duration::from_secs(5), async {
        loop {
            if let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
                return pos + 4;
            }
            let n = stream.read(&mut chunk).await.expect("read http headers");
            assert!(n > 0, "unexpected EOF reading http headers");
            buf.extend_from_slice(&chunk[..n]);
        }
    })
    .await
    .expect("timeout reading http headers");

    let head_text = std::str::from_utf8(&buf[..head_end - 4]).expect("utf8 headers");
    let mut lines = head_text.split("\r\n");
    let status_line = lines.next().expect("status line").to_string();
    let mut headers = BTreeMap::new();
    for line in lines {
        let (k, v) = line.split_once(':').expect("header colon");
        headers.insert(k.trim().to_ascii_lowercase(), v.trim().to_string());
    }

    let mut body = buf[head_end..].to_vec();
    if !is_head {
        if let Some(cl) = headers.get("content-length") {
            let expected: usize = cl.parse().expect("numeric content-length");
            timeout(Duration::from_secs(5), async {
                while body.len() < expected {
                    let n = stream.read(&mut chunk).await.expect("read http body");
                    assert!(n > 0, "unexpected EOF reading http body");
                    body.extend_from_slice(&chunk[..n]);
                }
            })
            .await
            .expect("timeout reading http body");
            body.truncate(expected);
        }
    }

    HttpResponse {
        status_line,
        headers,
        body,
    }
}

async fn send_request(stream: &mut TcpStream, raw: &str, is_head: bool) -> HttpResponse {
    stream
        .write_all(raw.as_bytes())
        .await
        .expect("write http request");
    read_http_response(stream, is_head).await
}

fn assert_coi_headers(resp: &HttpResponse) {
    assert_eq!(
        resp.headers
            .get("cross-origin-opener-policy")
            .map(String::as_str),
        Some("same-origin")
    );
    assert_eq!(
        resp.headers
            .get("cross-origin-embedder-policy")
            .map(String::as_str),
        Some("require-corp")
    );
    assert_eq!(
        resp.headers
            .get("cross-origin-resource-policy")
            .map(String::as_str),
        Some("same-origin")
    );
    assert_eq!(
        resp.headers
            .get("x-content-type-options")
            .map(String::as_str),
        Some("nosniff")
    );
}

fn make_sample_web_dir() -> (TempDir, PathBuf) {
    let outer = TempDir::new("oa-web-assets");
    let web = outer.path().join("web");
    fs::create_dir_all(web.join("assets")).expect("create assets dir");
    fs::create_dir_all(web.join("wasm/snippets/rayon")).expect("create wasm snippets dir");
    fs::write(
        web.join("index.html"),
        "<!doctype html><html><head><title>Ochre Alert</title></head><body>ok</body></html>",
    )
    .expect("write index.html");
    fs::write(web.join("wasm/rts_wasm_bg.wasm"), b"\0asm\x01\0\0\0").expect("write wasm");
    fs::write(
        web.join("wasm/snippets/rayon/worker.js"),
        b"export const ok = true;\n",
    )
    .expect("write worker.js");
    fs::write(
        web.join("assets/index-abc123.js"),
        b"console.log('bundle');\n",
    )
    .expect("write bundle");
    fs::write(web.join(".hidden"), b"nope").expect("write dotfile");
    fs::write(web.join(".index.html.tmp123"), b"temp").expect("write temp file");
    fs::write(outer.path().join("secret.txt"), b"top-secret").expect("write secret");
    #[cfg(unix)]
    std::os::unix::fs::symlink(outer.path().join("secret.txt"), web.join("escape.txt"))
        .expect("create escaping symlink");
    (outer, web)
}

async fn spawn_with_web(web_dir: PathBuf, env_label: Option<&str>) -> rts_server::ServerHandle {
    GameServer::spawn(ServerConfig {
        bind_addr: "127.0.0.1:0".parse().unwrap(),
        allow_any_version: true,
        web_assets: Some(WebAssetsConfig {
            dir: web_dir,
            env_label: env_label.map(str::to_string),
        }),
        ..ServerConfig::default()
    })
    .await
    .expect("spawn server with web assets")
}

#[tokio::test]
async fn serves_static_files_with_coi_headers_and_meta_injection() {
    let (_outer, web) = make_sample_web_dir();
    let handle = spawn_with_web(web, Some("dev")).await;

    let mut stream = TcpStream::connect(handle.addr()).await.expect("connect");

    let index = send_request(
        &mut stream,
        "GET / HTTP/1.1\r\nHost: localhost\r\n\r\n",
        false,
    )
    .await;
    assert_eq!(index.status_line, "HTTP/1.1 200 OK");
    assert_coi_headers(&index);
    assert_eq!(
        index.headers.get("content-type").map(String::as_str),
        Some("text/html; charset=utf-8")
    );
    assert_eq!(
        index.headers.get("cache-control").map(String::as_str),
        Some("no-cache")
    );
    assert!(index.headers.contains_key("etag"));
    let html = String::from_utf8(index.body).expect("utf8 html");
    assert!(html.contains(r#"<meta name="ochre-server" content="same-origin" />"#));
    assert!(html.contains(r#"<meta name="ochre-env" content="dev" />"#));
    assert_eq!(
        index.headers.get("content-length").map(String::as_str),
        Some(html.len().to_string().as_str())
    );

    let wasm = send_request(
        &mut stream,
        "GET /wasm/rts_wasm_bg.wasm?v=1 HTTP/1.1\r\nHost: localhost\r\n\r\n",
        false,
    )
    .await;
    assert_eq!(wasm.status_line, "HTTP/1.1 200 OK");
    assert_coi_headers(&wasm);
    assert_eq!(
        wasm.headers.get("content-type").map(String::as_str),
        Some("application/wasm")
    );
    assert_eq!(
        wasm.headers.get("cache-control").map(String::as_str),
        Some("no-cache")
    );
    assert_eq!(wasm.body, b"\0asm\x01\0\0\0");

    let worker = send_request(
        &mut stream,
        "GET /wasm/snippets/rayon/worker.js HTTP/1.1\r\nHost: localhost\r\n\r\n",
        false,
    )
    .await;
    assert_eq!(worker.status_line, "HTTP/1.1 200 OK");
    assert_coi_headers(&worker);
    assert_eq!(
        worker.headers.get("content-type").map(String::as_str),
        Some("text/javascript; charset=utf-8")
    );

    let bundle = send_request(
        &mut stream,
        "GET /assets/index-abc123.js HTTP/1.1\r\nHost: localhost\r\n\r\n",
        false,
    )
    .await;
    assert_eq!(bundle.status_line, "HTTP/1.1 200 OK");
    assert_coi_headers(&bundle);
    assert_eq!(
        bundle.headers.get("cache-control").map(String::as_str),
        Some("public, max-age=31536000, immutable")
    );

    let head = send_request(
        &mut stream,
        "HEAD /wasm/rts_wasm_bg.wasm HTTP/1.1\r\nHost: localhost\r\n\r\n",
        true,
    )
    .await;
    assert_eq!(head.status_line, "HTTP/1.1 200 OK");
    assert_eq!(
        head.headers.get("content-length").map(String::as_str),
        Some("8")
    );
    assert!(head.body.is_empty());

    let health = send_request(
        &mut stream,
        "GET /healthz HTTP/1.1\r\nHost: localhost\r\n\r\n",
        false,
    )
    .await;
    assert_eq!(health.status_line, "HTTP/1.1 200 OK");
    assert_coi_headers(&health);
    assert_eq!(
        health.headers.get("cache-control").map(String::as_str),
        Some("no-store")
    );
    let parsed: serde_json::Value =
        serde_json::from_slice(&health.body).expect("valid healthz json");
    assert_eq!(parsed["commit"], GIT_COMMIT);
    assert_eq!(parsed["allow_any_version"], true);
    assert_eq!(parsed["env"], "dev");
    assert_eq!(parsed["web_dir"], true);

    handle.shutdown().await;
}

#[tokio::test]
async fn etag_304_and_http_keep_alive() {
    let (_outer, web) = make_sample_web_dir();
    let handle = spawn_with_web(web, Some("dev")).await;

    let mut stream = TcpStream::connect(handle.addr()).await.expect("connect");

    let first = send_request(
        &mut stream,
        "GET /wasm/rts_wasm_bg.wasm HTTP/1.1\r\nHost: localhost\r\n\r\n",
        false,
    )
    .await;
    assert_eq!(first.status_line, "HTTP/1.1 200 OK");
    let etag = first.headers.get("etag").expect("etag header").clone();

    let second = send_request(
        &mut stream,
        &format!("GET /wasm/rts_wasm_bg.wasm HTTP/1.1\r\nHost: localhost\r\nIf-None-Match: {etag}\r\n\r\n"),
        true,
    )
    .await;
    assert_eq!(second.status_line, "HTTP/1.1 304 Not Modified");
    assert_coi_headers(&second);
    assert!(!second.headers.contains_key("content-length"));
    assert_eq!(
        second.headers.get("etag").map(String::as_str),
        Some(etag.as_str())
    );

    let index_first = send_request(
        &mut stream,
        "GET / HTTP/1.1\r\nHost: localhost\r\n\r\n",
        false,
    )
    .await;
    assert_eq!(index_first.status_line, "HTTP/1.1 200 OK");
    let index_etag = index_first.headers.get("etag").expect("index etag").clone();

    let index_second = send_request(
        &mut stream,
        &format!("GET / HTTP/1.1\r\nHost: localhost\r\nIf-None-Match: W/{index_etag}\r\nConnection: close\r\n\r\n"),
        true,
    )
    .await;
    assert_eq!(index_second.status_line, "HTTP/1.1 304 Not Modified");
    assert_coi_headers(&index_second);
    assert!(!index_second.headers.contains_key("content-length"));

    handle.shutdown().await;
}

#[tokio::test]
async fn websocket_and_http_share_same_port() {
    let (_outer, web) = make_sample_web_dir();
    let handle = spawn_with_web(web, Some("dev")).await;

    for path in ["/", "/v/0123456789ab"] {
        let url = format!("{}{path}", handle.ws_url());
        let (mut ws, _resp) = connect_async(&url).await.expect("ws connect");

        let first = timeout(Duration::from_secs(5), ws.next())
            .await
            .expect("timeout waiting for ServerInfo")
            .expect("stream item")
            .expect("ws ok");
        let Message::Binary(data) = first else {
            panic!("expected binary ServerInfo");
        };
        let ServerMessage::LobbyJson { json } =
            ServerMessage::decode(&data).expect("decode ServerInfo")
        else {
            panic!("expected LobbyJson");
        };
        assert!(matches!(
            ServerLobbyMsg::from_json(&json).expect("parse ServerLobbyMsg"),
            ServerLobbyMsg::ServerInfo {
                allow_any_version: true,
                ..
            }
        ));

        let create = ClientMessage::lobby_json(&ClientLobbyMsg::CreateMatch {
            match_name: "Dev Test".to_string(),
            max_players: 2,
            commander_name: "Tester".to_string(),
            map_seed: Some(7),
            team_count: Some(2),
            map_type: None,
            map_size: Some("small".to_string()),
            ai_difficulty: None,
        });
        ws.send(Message::Binary(create.encode().into()))
            .await
            .expect("send create match");

        let got_detail = timeout(Duration::from_secs(5), async {
            loop {
                if let Some(Ok(Message::Binary(bytes))) = ws.next().await {
                    if let Ok(ServerMessage::LobbyJson { json }) = ServerMessage::decode(&bytes) {
                        if matches!(
                            ServerLobbyMsg::from_json(&json),
                            Ok(ServerLobbyMsg::LobbyDetail { .. })
                        ) {
                            return true;
                        }
                    }
                }
            }
        })
        .await
        .expect("timeout waiting for LobbyDetail");
        assert!(got_detail);
        let _ = ws.close(None).await;
    }

    // Upgrade on the same TCP connection immediately after a keep-alive HTTP request.
    let mut stream = TcpStream::connect(handle.addr()).await.expect("connect");
    let health = send_request(
        &mut stream,
        "GET /healthz HTTP/1.1\r\nHost: localhost\r\n\r\n",
        false,
    )
    .await;
    assert_eq!(health.status_line, "HTTP/1.1 200 OK");

    let upgrade = "\
GET / HTTP/1.1\r\n\
Host: localhost\r\n\
Upgrade: websocket\r\n\
Connection: Upgrade\r\n\
Sec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\n\
Sec-WebSocket-Version: 13\r\n\r\n";
    let resp = send_request(&mut stream, upgrade, true).await;
    assert_eq!(resp.status_line, "HTTP/1.1 101 Switching Protocols");

    handle.shutdown().await;
}

#[tokio::test]
async fn blocks_traversal_dotfiles_symlinks_and_non_get() {
    let (_outer, web) = make_sample_web_dir();
    let handle = spawn_with_web(web, None).await;

    let mut stream = TcpStream::connect(handle.addr()).await.expect("connect");

    for path in [
        "/../secret.txt",
        "/%2e%2e/secret.txt",
        "/.hidden",
        "/.index.html.tmp123",
        #[cfg(unix)]
        "/escape.txt",
    ] {
        let req = format!("GET {path} HTTP/1.1\r\nHost: localhost\r\n\r\n");
        let resp = send_request(&mut stream, &req, false).await;
        assert_eq!(resp.status_line, "HTTP/1.1 404 Not Found", "path={path}");
        assert_coi_headers(&resp);
    }

    let dir_redirect = send_request(
        &mut stream,
        "GET /wasm HTTP/1.1\r\nHost: localhost\r\n\r\n",
        true,
    )
    .await;
    assert_eq!(dir_redirect.status_line, "HTTP/1.1 301 Moved Permanently");
    assert_eq!(
        dir_redirect.headers.get("location").map(String::as_str),
        Some("/wasm/")
    );

    let post = send_request(
        &mut stream,
        "POST / HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n",
        false,
    )
    .await;
    assert_eq!(post.status_line, "HTTP/1.1 405 Method Not Allowed");
    assert_eq!(
        post.headers.get("allow").map(String::as_str),
        Some("GET, HEAD")
    );
    assert_coi_headers(&post);

    handle.shutdown().await;
}

#[tokio::test]
async fn without_web_dir_http_get_is_not_served() {
    let handle = GameServer::spawn(ServerConfig {
        bind_addr: "127.0.0.1:0".parse().unwrap(),
        web_assets: None,
        ..ServerConfig::default()
    })
    .await
    .expect("spawn ws-only server");

    let mut stream = TcpStream::connect(handle.addr()).await.expect("connect");
    stream
        .write_all(b"GET / HTTP/1.1\r\nHost: localhost\r\n\r\n")
        .await
        .expect("write raw get");
    let mut buf = [0u8; 256];
    let n = timeout(Duration::from_secs(5), stream.read(&mut buf))
        .await
        .expect("timeout")
        .unwrap_or(0);
    let reply = String::from_utf8_lossy(&buf[..n]);
    assert!(
        !reply.starts_with("HTTP/1.1 200"),
        "ws-only server must not serve HTTP 200, got: {reply:?}"
    );

    handle.shutdown().await;
}

#[tokio::test]
async fn spawn_fails_when_web_dir_missing() {
    let missing = std::env::temp_dir().join(format!("oa-does-not-exist-{}", std::process::id()));
    let _ = fs::remove_dir_all(&missing);
    let res = GameServer::spawn(ServerConfig {
        bind_addr: "127.0.0.1:0".parse().unwrap(),
        web_assets: Some(WebAssetsConfig {
            dir: missing,
            env_label: None,
        }),
        ..ServerConfig::default()
    })
    .await;
    assert!(res.is_err());
}
