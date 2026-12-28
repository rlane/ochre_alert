//! Clients upload skirmishes, real and made up, to a server that checks them with the real program.

use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use rts_proto::{BugReportSimCommand, ClientMessage, ServerLobbyMsg, ServerMessage};
use rts_server::{GameServer, ReplayReader, ReplayStorage, ServerConfig, SkirmishUploads};
use rts_sim::abi::CommandType;
use rts_sim::{BuildingKind, MapId};
use rts_skirmish::{InputQueue, Inputs, SkirmishRecording, MIN_TICKS};
use tokio::net::TcpStream;
use tokio::time::timeout;
use tokio_tungstenite::{connect_async, tungstenite::Message, MaybeTlsStream, WebSocketStream};

type Client = WebSocketStream<MaybeTlsStream<TcpStream>>;

fn command(tick: u32, cmd_type: CommandType, param0: u32, x: f32, z: f32) -> BugReportSimCommand {
    BugReportSimCommand {
        tick,
        cmd_type: cmd_type as u32,
        player_id: 0,
        team_id: 0,
        flags: 0,
        target_entity_id: 0,
        param0,
        args: [x, z, 0.0, 0.0],
    }
}

/// A match in which the player builds a Barracks and walks about.
fn play(ticks: u32) -> SkirmishRecording {
    let mut recording = SkirmishRecording {
        seed: 4711,
        map: MapId::default(),
        map_size: 192,
        player_count: 2,
        team_count: 2,
        ai_difficulty: 1,
        bots: vec!["neon_high#air".into()],
        final_tick: ticks,
        final_hash: 0,
        inputs: Inputs::default(),
    };
    let (_, mut world, mut bots) = recording.start().expect("start");
    let engineer = (0..world.units.len()).find(|&i| world.units.owner[i] == 0);
    let engineer = engineer.expect("the player has an Engineer");
    let (x, z) = (world.units.pos_x[engineer], world.units.pos_z[engineer]);
    let barracks = BuildingKind::Barracks as u32;
    recording.inputs.commands = vec![
        command(20, CommandType::BuildStructure, barracks, x + 6.0, z),
        command(600, CommandType::Move, 0, x + 9.5, z - 7.25),
        command(900, CommandType::Move, 0, x - 3.0, z + 5.0),
    ];
    let inputs = recording.inputs.clone();
    let mut inputs = InputQueue::new(&inputs);
    while world.tick < ticks {
        inputs.apply_due(&mut world, |_, _| {}).expect("inputs");
        bots.step_world(&mut world);
        world.step();
    }
    recording.final_hash = world.state_hash();
    recording
}

struct TempDir(PathBuf);

impl TempDir {
    fn new(name: &str) -> Self {
        let dir = format!("oa-uploads-{name}-{}", std::process::id());
        Self(std::env::temp_dir().join(dir))
    }

    fn files(&self) -> Vec<PathBuf> {
        let entries = std::fs::read_dir(&self.0).expect("the server made it");
        entries.map(|e| e.expect("entry").path()).collect()
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn config(dir: &Path) -> ServerConfig {
    ServerConfig {
        bind_addr: "127.0.0.1:0".parse().expect("address"),
        record_replay: false,
        skirmish_uploads: Some(SkirmishUploads {
            program: env!("CARGO_BIN_EXE_rts-server").into(),
            storage: ReplayStorage {
                dir: dir.to_path_buf(),
                max_file_bytes: 64 << 20,
                max_total_bytes: 1 << 30,
                min_free_bytes: 0,
            },
        }),
        ..ServerConfig::default()
    }
}

async fn connect(addr: SocketAddr) -> Client {
    let url = format!("ws://{addr}");
    connect_async(url).await.expect("connect").0
}

async fn send(ws: &mut Client, recording: Vec<u8>) {
    let frame = ClientMessage::SkirmishReplay { recording }.encode();
    ws.send(Message::Binary(frame.into())).await.expect("send");
}

async fn result(ws: &mut Client) -> (bool, String) {
    let search = async {
        loop {
            let Message::Binary(data) = ws.next().await.expect("open").expect("frame") else {
                continue;
            };
            let Ok(ServerMessage::LobbyJson { json }) = ServerMessage::decode(&data) else {
                continue;
            };
            if let ServerLobbyMsg::SkirmishReplayResult { accepted, reason } =
                ServerLobbyMsg::from_json(&json).expect("json")
            {
                return (accepted, reason);
            }
        }
    };
    let result = timeout(Duration::from_secs(120), search).await;
    result.expect("no answer in time")
}

async fn upload(ws: &mut Client, recording: Vec<u8>) -> (bool, String) {
    send(ws, recording).await;
    result(ws).await
}

#[tokio::test]
async fn only_real_skirmishes_are_saved() {
    let dir = TempDir::new("check");
    let server = GameServer::spawn(config(&dir.0)).await.expect("spawn");
    let mut ws = connect(server.addr()).await;

    let real = play(MIN_TICKS + 300);
    let bytes = real.encode().expect("encode");
    assert_eq!(upload(&mut ws, bytes.clone()).await, (true, "".into()));

    let files = dir.files();
    let [file] = &files[..] else {
        panic!("expected one replay, got {files:?}");
    };
    let replay = ReplayReader::from_file(file).expect("read");
    let summary = replay.verify_integrity().expect("intact");
    assert_eq!(
        (summary.first_tick, summary.last_tick),
        (0, real.final_tick)
    );
    let names: Vec<_> = replay.header.roster.iter().map(|p| &p.name[..]).collect();
    assert_eq!(names, ["Player 1", "Neon High (2)"]);
    let mine = replay.commands.iter().filter(|c| c.player_id == 0);
    assert_eq!(mine.map(|c| c.tick).collect::<Vec<_>>(), [20, 600, 900]);
    assert!(replay.commands.iter().any(|c| c.player_id == 1));

    let (accepted, reason) = upload(&mut ws, bytes).await;
    assert!(!accepted && reason.contains("already"), "{reason}");

    let mut other_order = real.clone();
    other_order.inputs.commands[1].args[0] += 1.0;
    let mut other_plan = real.clone();
    other_plan.bots[0] = "neon_high#rush".into();
    let mut no_such_plan = real.clone();
    no_such_plan.bots[0] = "neon_high#win".into();
    let mut other_end = real.clone();
    other_end.final_tick += 1;
    let differs = "goes differently";
    for (changed, want) in [
        (other_order, differs),
        (other_plan, differs),
        (other_end, differs),
        (no_such_plan, "unknown plan"),
    ] {
        let bytes = changed.encode().expect("plausible");
        let (accepted, reason) = upload(&mut ws, bytes).await;
        assert!(!accepted && reason.contains(want), "{reason:?}, not {want}");
    }
    let (accepted, reason) = upload(&mut ws, b"something else".to_vec()).await;
    assert!(!accepted && reason.contains("not a skirmish"), "{reason}");

    assert_eq!(dir.files(), files, "nothing else is left behind");
    let metrics = server.metrics();
    assert_eq!(metrics.skirmish_replays_saved, 1);
    assert_eq!(metrics.skirmish_replays_refused, 5);
    server.shutdown().await;
}

#[tokio::test]
async fn uploads_queue_up_and_too_many_are_turned_away() {
    let dir = TempDir::new("queue");
    let server = GameServer::spawn(config(&dir.0)).await.expect("spawn");
    let mut clients = Vec::new();
    for _ in 0..12 {
        clients.push(connect(server.addr()).await);
    }
    // The same impossible end each time, but no two are equal.
    let mut recording = play(MIN_TICKS);
    for (i, ws) in clients.iter_mut().enumerate() {
        recording.final_hash = i as u64;
        send(ws, recording.encode().expect("encode")).await;
    }
    let (mut checked, mut busy) = (0, 0);
    for ws in &mut clients {
        let (accepted, reason) = result(ws).await;
        assert!(!accepted);
        checked += u32::from(reason.contains("goes differently"));
        busy += u32::from(reason.contains("busy"));
    }
    // One is being checked and 8 wait. If the machine is slow, more may fit in.
    assert_eq!(checked + busy, 12);
    assert!(checked >= 9, "{checked} checked");
    server.shutdown().await;
}

#[tokio::test]
async fn a_crashing_checker_does_no_harm() {
    let dir = TempDir::new("crash");
    let mut config = config(&dir.0);
    // Exits at once, with a status that is not a verdict.
    config.skirmish_uploads.as_mut().unwrap().program = "/bin/false".into();
    let server = GameServer::spawn(config).await.expect("spawn");
    let mut ws = connect(server.addr()).await;
    for i in 0..2 {
        let (accepted, reason) = upload(&mut ws, vec![i; 3 << 20]).await;
        assert!(!accepted && reason.contains("could not check"), "{reason}");
    }
    server.shutdown().await;
}

#[tokio::test]
async fn servers_without_storage_refuse() {
    let config = ServerConfig {
        bind_addr: "127.0.0.1:0".parse().expect("address"),
        ..ServerConfig::default()
    };
    let server = GameServer::spawn(config).await.expect("spawn");
    let mut ws = connect(server.addr()).await;
    let (accepted, reason) = upload(&mut ws, vec![1, 2, 3]).await;
    assert!(!accepted && reason.contains("takes no replays"), "{reason}");
    server.shutdown().await;
}
