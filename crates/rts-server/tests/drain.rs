//! A server that drains, on a unix socket as in production.
#![cfg(unix)]

use std::path::PathBuf;
use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use rts_proto::{ClientLobbyMsg, ClientMessage, ServerLobbyMsg, ServerMessage};
use rts_server::{GameServer, ServerConfig, ServerHandle};
use tokio::net::UnixStream;
use tokio::time::timeout;
use tokio_tungstenite::{client_async, tungstenite::Message, WebSocketStream};

type Client = WebSocketStream<UnixStream>;

const LONG: Duration = Duration::from_secs(10);
const SHORT: Duration = Duration::from_millis(300);

async fn spawn(name: &str) -> (ServerHandle, PathBuf) {
    let path = std::env::temp_dir().join(format!("oa-{name}-{}.sock", std::process::id()));
    let config = ServerConfig {
        unix_socket: Some(path.clone()),
        tick_interval: Duration::from_millis(5),
        drain_linger: Duration::from_millis(50),
        record_replay: false,
        ..ServerConfig::default()
    };
    (GameServer::spawn(config).await.expect("spawn"), path)
}

async fn connect(path: &PathBuf) -> Client {
    let stream = UnixStream::connect(path).await.expect("connect");
    let url = "ws://localhost/v/0123456789ab";
    client_async(url, stream).await.expect("handshake").0
}

async fn send(ws: &mut Client, msg: &ClientLobbyMsg) {
    let frame = ClientMessage::lobby_json(msg).encode();
    ws.send(Message::Binary(frame.into())).await.expect("send");
}

/// The next lobby message that `pick` wants.
async fn receive<T>(ws: &mut Client, pick: impl Fn(ServerLobbyMsg) -> Option<T>) -> T {
    let search = async {
        loop {
            let Message::Binary(data) = ws.next().await.expect("open").expect("frame") else {
                continue;
            };
            let msg = ServerMessage::decode(&data).expect("decode");
            if let ServerMessage::LobbyJson { json } = msg {
                if let Some(found) = pick(ServerLobbyMsg::from_json(&json).expect("json")) {
                    return found;
                }
            }
        }
    };
    timeout(LONG, search).await.expect("timed out")
}

async fn host(ws: &mut Client) -> Result<u32, String> {
    let request = ClientLobbyMsg::CreateMatch {
        match_name: "Drain".into(),
        max_players: 2,
        commander_name: "Host".into(),
        map_seed: Some(1),
        team_count: Some(2),
        map_type: None,
        map_size: Some("small".into()),
        ai_difficulty: None,
    };
    send(ws, &request).await;
    receive(ws, |msg| match msg {
        ServerLobbyMsg::LobbyDetail { match_id, .. } => Some(Ok(match_id)),
        ServerLobbyMsg::LobbyError { code, .. } => Some(Err(code)),
        _ => None,
    })
    .await
}

#[tokio::test]
async fn open_lobbies_survive_draining_but_new_ones_are_refused() {
    let (server, path) = spawn("lobbies").await;
    let mut early = connect(&path).await;
    let match_id = host(&mut early).await.expect("not draining yet");

    server.set_draining(true);
    let mut late = connect(&path).await;
    assert_eq!(host(&mut late).await, Err("draining".to_string()));
    let join = ClientLobbyMsg::JoinLobby {
        match_id,
        commander_name: "Late".into(),
    };
    send(&mut late, &join).await;
    let joined = receive(&mut late, |msg| match msg {
        ServerLobbyMsg::LobbyDetail { match_id, .. } => Some(match_id),
        _ => None,
    });
    assert_eq!(joined.await, match_id);

    assert!(timeout(SHORT, server.drained()).await.is_err());
    drop(early);
    assert!(timeout(SHORT, server.drained()).await.is_err());
    drop(late);
    timeout(LONG, server.drained()).await.expect("drained");
    server.shutdown().await;
    let _ = std::fs::remove_file(path);
}

#[tokio::test]
async fn draining_can_be_taken_back() {
    let (server, path) = spawn("resume").await;
    assert!(timeout(SHORT, server.drained()).await.is_err());
    let mut ws = connect(&path).await;
    let mut other = connect(&path).await;
    host(&mut other).await.expect("keeps the server busy");
    server.set_draining(true);
    assert!(host(&mut ws).await.is_err());
    server.set_draining(false);
    host(&mut ws).await.expect("accepts matches again");
    server.shutdown().await;

    // The file of the last server is still there, as after a crash.
    assert!(path.exists());
    let (server, path) = spawn("resume").await;
    connect(&path).await;
    server.shutdown().await;
    let _ = std::fs::remove_file(path);
}
