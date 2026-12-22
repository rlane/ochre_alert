//! Writes encoded frames, and what they mean, for the TypeScript client to check itself against.
//!
//! The browser has its own copy of the protocol (`web/src/net`). `wireGolden.test.ts` decodes the
//! server frames below and compares the result with Rust's, and compares each command the client
//! sends with Rust's encoding of it. After changing the protocol, run
//! `UPDATE_GOLDEN=1 cargo test -p rts-proto --test wire_golden`, then `npm test` in `web/`.

use rts_proto::*;
use rts_sim::{BuildingKind, UnitKind};
use rts_testkit::{assert_all_golden, check_golden};
use serde_json::{json, Value};

const MAP_W: u16 = 16;
const MAP_H: u16 = 8;

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

// --- Decoded entities, in the shape of the TypeScript interfaces ---

fn unit_json(u: &QuantizedUnit) -> Value {
    let max_hp = UnitKind::from_u8(u.kind).unwrap().max_hp();
    json!({
        "entityId": u.entity_id, "kind": u.kind, "teamId": u.team, "ownerId": u.owner,
        "x": dequantize_coord(u.pos_x), "y": dequantize_height(u.pos_y),
        "z": dequantize_coord(u.pos_z),
        "vx": dequantize_vel(u.vel_x), "vz": dequantize_vel(u.vel_z),
        "hullHeading": dequantize_angle(u.hull_heading),
        "turretHeading": dequantize_angle(u.turret_heading),
        "hp": u.hp, "maxHp": max_hp, "hpRatio": f32::from(u.hp) / max_hp,
        "rockets": u.rocket_count, "flags": u.flags,
    })
}

fn building_json(b: &QuantizedBuilding) -> Value {
    let max_hp = BuildingKind::from_u8(b.kind).unwrap().max_hp();
    json!({
        "entityId": b.entity_id, "kind": b.kind, "teamId": b.team, "ownerId": b.owner,
        "x": dequantize_coord(b.pos_x), "y": dequantize_height(b.pos_y),
        "z": dequantize_coord(b.pos_z),
        "hp": b.hp, "maxHp": max_hp, "hpRatio": f32::from(b.hp) / max_hp,
        "buildProgress": dequantize_ratio(b.build_progress),
        "garrisonCount": b.garrison_count, "flags": b.flags,
        "fpX": b.footprint_x, "fpZ": b.footprint_z,
    })
}

fn scrap_json(s: &QuantizedScrap) -> Value {
    json!({
        "entityId": s.entity_id,
        "x": dequantize_coord(s.pos_x), "y": dequantize_height(s.pos_y),
        "z": dequantize_coord(s.pos_z),
        "rotation": dequantize_angle(s.rotation),
        "credits": s.credit_value, "sourceKind": s.source_kind, "flags": s.flags,
    })
}

fn economy_json(p: &PlayerEconomyState) -> Value {
    json!({
        "credits": p.credits,
        "incomePerSec": f32::from(p.income_tenths_per_sec) / 10.0,
        "unitCapUsed": p.unit_count, "unitCapMax": p.unit_cap,
        "engineerRespawnSec": f32::from(p.engineer_respawn_ticks) / 20.0,
    })
}

/// Everything the client should hold after the frames applied so far.
fn view_json(view: &ClientViewState) -> Value {
    let queues: Vec<Value> = view
        .production_queues
        .values()
        .map(|q| {
            let items: Vec<Value> = q
                .queue
                .iter()
                .enumerate()
                .map(|(i, kind)| {
                    let progress = if i == 0 {
                        dequantize_ratio(q.progress_q8)
                    } else {
                        0.0
                    };
                    json!({ "unitKind": kind, "progress": progress })
                })
                .collect();
            json!([q.building_id, items])
        })
        .collect();
    json!({
        "tick": view.tick,
        "fow": view.fow_grid,
        "units": view.units.values().map(unit_json).collect::<Vec<_>>(),
        "buildings": view.buildings.values().map(building_json).collect::<Vec<_>>(),
        "scrap": view.scrap.values().map(scrap_json).collect::<Vec<_>>(),
        "queues": queues,
        "ballistics": view.last_ballistics.iter().map(|b| json!({
            "kind": b.kind, "teamId": b.team,
            "x": dequantize_coord(b.origin_x), "y": dequantize_height(b.origin_y),
            "z": dequantize_coord(b.origin_z),
            "vx": dequantize_ballistic_vel(b.vel_x), "vy": dequantize_ballistic_vel(b.vel_y),
            "vz": dequantize_ballistic_vel(b.vel_z),
        })).collect::<Vec<_>>(),
        "smokeClouds": view.smoke_clouds.iter().map(|c| json!([
            dequantize_coord(c.pos_x), dequantize_coord(c.pos_z),
            dequantize_scatter_radius(c.radius_q4), dequantize_smoke_remaining(c.remaining_ds),
        ])).collect::<Vec<_>>(),
    })
}

// --- Sample data. Every field gets a distinct value, so that swapping two fields is noticed. ---

fn unit(id: u32, kind: UnitKind) -> QuantizedUnit {
    let n = id as u16;
    QuantizedUnit {
        entity_id: id,
        kind: kind as u8,
        team: (id % 3) as u8,
        owner: (id % 7) as u8,
        pos_x: 6400 + n,
        pos_z: 60_000 - n,
        pos_y: -300 - n as i16,
        vel_x: -17,
        vel_z: 35,
        hull_heading: 20 + n as u8,
        turret_heading: 200 + n as u8,
        hp: 40 + n,
        flags: 0x1001 + n,
        rocket_count: 3 + n as u8,
    }
}

fn building(id: u32, kind: BuildingKind) -> QuantizedBuilding {
    let n = id as u16;
    let (footprint_x, footprint_z) = kind.footprint();
    QuantizedBuilding {
        entity_id: id,
        kind: kind as u8,
        team: (id % 3) as u8,
        owner: (id % 7) as u8,
        pos_x: 9000 + n,
        pos_z: 1234 + n,
        pos_y: 77 + n as i16,
        hp: 500 + n,
        build_progress: 90 + n as u8,
        garrison_count: 2 + n as u8,
        flags: 0x0101 + n,
        footprint_x,
        footprint_z,
    }
}

fn scrap(id: u32) -> QuantizedScrap {
    let n = id as u16;
    QuantizedScrap {
        entity_id: id,
        pos_x: 700 + n,
        pos_y: -20 - n as i16,
        pos_z: 1700 + n,
        rotation: 10 + n as u8,
        credit_value: 300 + n,
        source_kind: 2,
        flags: 1,
    }
}

fn economy(player_id: u8) -> PlayerEconomyState {
    PlayerEconomyState {
        player_id,
        team_id: player_id % 2,
        credits: 70_000 + u32::from(player_id),
        income_tenths_per_sec: 40_123, // Above `i16::MAX`, to catch a signed read.
        unit_count: 45,
        unit_cap: 120,
        engineer_respawn_ticks: 300,
        building_count: 4,
        alive: true,
    }
}

const LOCAL_PLAYER: u8 = 1;
const UNIT_KINDS: [UnitKind; 4] = [
    UnitKind::Engineer,
    UnitKind::Infantry,
    UnitKind::Tank,
    UnitKind::Helicopter,
];
const BUILDING_KINDS: [BuildingKind; 6] = [
    BuildingKind::Barracks,
    BuildingKind::Factory,
    BuildingKind::Helipad,
    BuildingKind::CivilianSmall,
    BuildingKind::CivilianLarge,
    BuildingKind::OilDerrick,
];

fn baseline() -> FullBaselineSnapshot {
    let cells = usize::from(MAP_W) * usize::from(MAP_H);
    // Runs both shorter and longer than the 32 cells that fit in a one-byte run.
    let fow: Vec<u8> = (0..cells)
        .map(|i| if i < 50 { 2 } else { (i / 7 % 3) as u8 })
        .collect();
    FullBaselineSnapshot {
        tick: 1000,
        map_width: MAP_W,
        map_height: MAP_H,
        viewer_team: 1,
        fow_rle: encode_fow_rle(&fow),
        players: vec![economy(0), economy(LOCAL_PLAYER)],
        production_queues: vec![
            BuildingQueueState {
                building_id: 101,
                progress_q8: 128,
                queue: vec![1, 1, 0],
            },
            BuildingQueueState {
                building_id: 102,
                progress_q8: 5,
                queue: vec![2],
            },
        ],
        // One unit per dirty bit, one for all bits together, one to destroy.
        units: (1..=10)
            .map(|id| unit(id, UNIT_KINDS[id as usize % 4]))
            .collect(),
        buildings: (0..6)
            .map(|i| building(101 + i, BUILDING_KINDS[i as usize]))
            .collect(),
        scrap: (201..=204).map(scrap).collect(),
    }
}

/// Changes one field group per entity, so every bit of each dirty mask is sent on its own once.
fn delta(base: &FullBaselineSnapshot) -> DeltaSnapshot {
    let units_updated = base.units[..9]
        .iter()
        .enumerate()
        .map(|(bit, before)| {
            let all = bit == 8;
            let mut u = *before;
            if bit == 0 || all {
                (u.pos_x, u.pos_z) = (u.pos_x + 5, u.pos_z - 9);
            }
            if bit == 1 || all {
                u.pos_y += 11;
            }
            if bit == 2 || all {
                (u.vel_x, u.vel_z) = (13, -40);
            }
            if bit == 3 || all {
                u.hull_heading += 3;
            }
            if bit == 4 || all {
                u.turret_heading += 4;
            }
            if bit == 5 || all {
                u.hp -= 7;
            }
            if bit == 6 || all {
                u.flags ^= 0x0110;
            }
            if bit == 7 || all {
                u.rocket_count -= 1;
            }
            let d = u.diff_from(before).unwrap();
            assert_eq!(d.dirty_mask, if all { 0xFF } else { 1 << bit });
            d
        })
        .collect();
    let buildings_updated = base.buildings[..6]
        .iter()
        .enumerate()
        .map(|(bit, before)| {
            let all = bit == 5;
            let mut b = *before;
            if bit == 0 || all {
                b.hp -= 30;
            }
            if bit == 1 || all {
                b.build_progress += 9;
            }
            if bit == 2 || all {
                b.garrison_count -= 1;
            }
            if bit == 3 || all {
                b.flags ^= 0x0022;
            }
            if bit == 4 || all {
                (b.team, b.owner) = (5, 9);
            }
            let d = b.diff_from(before).unwrap();
            assert_eq!(d.dirty_mask, if all { 0x1F } else { 1 << bit });
            d
        })
        .collect();
    let scrap_updated = base.scrap[..3]
        .iter()
        .enumerate()
        .map(|(bit, before)| {
            let mut s = *before;
            if bit != 1 {
                s.credit_value -= 50;
            }
            if bit != 0 {
                s.flags = 3;
            }
            let d = s.diff_from(before).unwrap();
            assert_eq!(d.dirty_mask, bit as u8 + 1);
            d
        })
        .collect();
    DeltaSnapshot {
        tick: 1001,
        base_tick: 1000,
        players: vec![PlayerEconomyState {
            credits: 12,
            ..economy(LOCAL_PLAYER)
        }],
        production_queues: vec![
            BuildingQueueState {
                building_id: 101,
                progress_q8: 200,
                queue: vec![0],
            },
            BuildingQueueState {
                building_id: 102,
                progress_q8: 0,
                queue: vec![],
            },
        ],
        fow_patch: vec![
            FowPatchRun {
                start_idx: 3,
                len: 10,
                state: 1,
            },
            FowPatchRun {
                start_idx: 100,
                len: 28,
                state: 2,
            },
        ],
        units_created: vec![unit(11, UnitKind::Tank)],
        units_updated,
        units_destroyed: vec![10],
        buildings_created: vec![building(107, BuildingKind::Factory)],
        buildings_updated,
        buildings_destroyed: vec![],
        scrap_created: vec![scrap(205)],
        scrap_updated,
        scrap_destroyed: vec![204],
        shot_fx: vec![ShotFxEvent {
            kind: 1,
            team: 2,
            origin_x: 640,
            origin_y: -64,
            origin_z: 704,
            end_x: 768,
            end_y: 32,
            end_z: 832,
        }],
        ballistics: vec![FireBallisticEvent {
            kind: 2,
            team: 1,
            origin_x: 6400,
            origin_y: 128,
            origin_z: 6464,
            vel_x: -640,
            vel_y: 320,
            vel_z: 1600,
        }],
        impacts: vec![
            ImpactEvent {
                kind: 3,
                pos_x: 64,
                pos_y: -16,
                pos_z: 128,
                radius_q8: 40,
                flags: 0,
            },
            ImpactEvent {
                kind: 7,
                pos_x: 65,
                pos_y: 16,
                pos_z: 129,
                radius_q8: 80,
                flags: 11,
            },
        ],
        credit_popups: vec![CreditPopupFxEvent {
            source: 1,
            team: 0,
            player_id: 4,
            pos_x: 320,
            pos_y: -32,
            pos_z: 384,
            amount: 1250,
        }],
        tactical_alerts: vec![TacticalAlertFxEvent {
            alert_kind: 2,
            team: 1,
            player_id: 255,
            pos_x: 448,
            pos_y: 48,
            pos_z: 512,
        }],
        artillery_flares: vec![ArtilleryFlareFxEvent {
            team: 1,
            player_id: 3,
            pos_x: 576,
            pos_y: 8,
            pos_z: 640,
            scatter_radius_q4: 26,
            is_visible: 0b11,
        }],
        artillery_cooldown_sec: Some(42.5),
        smoke_cooldown_sec: Some(7.25),
        smoke_clouds: Some(vec![
            QuantizedSmokeCloud {
                pos_x: 6400,
                pos_z: 3200,
                radius_q4: 24,
                remaining_ds: 125,
                flags: 0,
            },
            QuantizedSmokeCloud {
                pos_x: 1600,
                pos_z: 800,
                radius_q4: 20,
                remaining_ds: 3,
                flags: 0,
            },
        ]),
    }
}

/// `events` lists the `NetClientCallbacks` calls the frame must cause, in order.
fn frame(name: &str, msg: &ServerMessage, events: Value, view: Option<&ClientViewState>) -> Value {
    let bytes = msg.encode();
    let decoded = ServerMessage::decode(&bytes).unwrap();
    assert_eq!(
        hex(&decoded.encode()),
        hex(&bytes),
        "{name} must survive a round trip"
    );
    json!({ "name": name, "hex": hex(&bytes), "events": events, "view": view.map(view_json) })
}

fn server_frames() -> Vec<Value> {
    let config = LobbyConfigData {
        map_seed: 0x1234_5678_9ABC_DEF0,
        map_width: MAP_W,
        map_height: MAP_H,
        team_count: 4,
        max_players: 8,
        unit_cap_per_player: 100,
        ai_backfill: true,
        ai_difficulty: 2,
        ai_profile: "neon_high".into(),
    };
    let names = ["Ada", "Bot Ünit"];
    let lobby = ServerMessage::LobbyState {
        protocol_version: PROTOCOL_VERSION,
        your_player_id: LOCAL_PLAYER,
        your_team_id: 1,
        is_host: true,
        match_started: false,
        config: config.clone(),
        slots: (0..2u8)
            .map(|i| LobbySlotInfo {
                player_id: i,
                team_id: i,
                is_ai: i == 1,
                is_connected: i == 0,
                is_spectator: i == 1,
                name: names[usize::from(i)].into(),
            })
            .collect(),
    };
    let lobby_events = json!([["onLobbyState", {
        "protocolVersion": PROTOCOL_VERSION, "yourPlayerId": LOCAL_PLAYER, "yourTeamId": 1,
        "isHost": true, "matchStarted": false,
        "mapSeed": config.map_seed.to_string(), "mapWidth": MAP_W, "mapHeight": MAP_H,
        "teamCount": 4, "maxPlayers": 8, "unitCapPerPlayer": 100, "aiBackfill": true,
        "aiDifficulty": 2, "aiProfile": "neon_high",
        "players": [
            { "playerId": 0, "teamId": 0, "isAi": false, "isConnected": true,
              "isSpectator": false, "name": names[0] },
            { "playerId": 1, "teamId": 1, "isAi": true, "isConnected": false,
              "isSpectator": true, "name": names[1] },
        ],
    }]]);

    let start = ServerMessage::MatchStart {
        map_seed: 99,
        map_width: MAP_W,
        map_height: MAP_H,
        tick_hz: 20,
        your_player_id: LOCAL_PLAYER,
        your_team_id: 1,
        is_spectator: false,
        reconnect_token: u64::MAX - 5,
        unit_cap: 90,
        roster: vec![
            PlayerRosterEntry {
                player_id: 0,
                team_id: 0,
                is_ai: false,
                name: names[0].into(),
            },
            PlayerRosterEntry {
                player_id: 1,
                team_id: 1,
                is_ai: true,
                name: names[1].into(),
            },
        ],
        team_count: 3,
    };
    let start_events = json!([["onMatchStart", {
        "mapSeed": "99", "mapWidth": MAP_W, "mapHeight": MAP_H, "teamCount": 3, "tickHz": 20,
        "localPlayerId": LOCAL_PLAYER, "localTeamId": 1, "isSpectator": false,
        "reconnectToken": (u64::MAX - 5).to_string(), "unitCap": 90, "aiProfile": "neon_high",
        "players": [
            { "playerId": 0, "teamId": 0, "isAi": false, "isConnected": true,
              "isSpectator": false, "name": names[0] },
            { "playerId": 1, "teamId": 1, "isAi": true, "isConnected": true,
              "isSpectator": false, "name": names[1] },
        ],
    }]]);

    let mut view = ClientViewState::default();
    let base = baseline();
    view.apply_baseline(&base).unwrap();
    let base_events = json!([
        ["onEconomy", economy_json(&economy(LOCAL_PLAYER))],
        ["onBaseline"]
    ]);
    let base_frame = frame(
        "FullBaselineSnapshot",
        &ServerMessage::FullBaselineSnapshot(Box::new(base.clone())),
        base_events,
        Some(&view),
    );

    let d = delta(&base);
    view.apply_delta(&d).unwrap();
    let pos = |x: u16, y: i16, z: u16| {
        (
            dequantize_coord(x),
            dequantize_height(y),
            dequantize_coord(z),
        )
    };
    let mut events = vec![json!(["onEconomy", economy_json(&d.players[0])])];
    for s in &d.shot_fx {
        let (x0, y0, z0) = pos(s.origin_x, s.origin_y, s.origin_z);
        let (x1, y1, z1) = pos(s.end_x, s.end_y, s.end_z);
        events.push(json!(["onShotFx", {
            "kind": s.kind, "teamId": s.team,
            "x0": x0, "y0": y0, "z0": z0, "x1": x1, "y1": y1, "z1": z1,
        }]));
    }
    for i in &d.impacts {
        let (x, y, z) = pos(i.pos_x, i.pos_y, i.pos_z);
        events.push(json!(["onImpact", {
            "kind": i.kind, "x": x, "y": y, "z": z,
            "radius": dequantize_radius(i.radius_q8), "flags": i.flags,
        }]));
    }
    for p in &d.credit_popups {
        let (x, y, z) = pos(p.pos_x, p.pos_y, p.pos_z);
        events.push(json!(["onCreditPopup", {
            "source": p.source, "teamId": p.team, "playerId": p.player_id,
            "x": x, "y": y, "z": z, "amount": p.amount,
        }]));
    }
    for a in &d.tactical_alerts {
        let (x, y, z) = pos(a.pos_x, a.pos_y, a.pos_z);
        events.push(json!(["onTacticalAlert", {
            "alertKind": a.alert_kind, "teamId": a.team, "playerId": a.player_id,
            "x": x, "y": y, "z": z,
        }]));
    }
    for f in &d.artillery_flares {
        let (x, y, z) = pos(f.pos_x, f.pos_y, f.pos_z);
        events.push(json!(["onArtilleryFlare", {
            "teamId": f.team, "playerId": f.player_id, "x": x, "y": y, "z": z,
            "scatterRadius": dequantize_scatter_radius(f.scatter_radius_q4),
            "isVisible": f.is_visible & 1 != 0, "strikeKind": f.is_visible >> 1,
        }]));
    }
    events.push(json!(["onEconomy", { "artilleryCooldownSec": d.artillery_cooldown_sec }]));
    events.push(json!(["onEconomy", { "smokeCooldownSec": d.smoke_cooldown_sec }]));
    events.push(json!(["onEconomy", { "smokeCloudCount": 2 }]));
    let delta_frame = frame(
        "DeltaSnapshot",
        &ServerMessage::DeltaSnapshot(Box::new(d)),
        json!(events),
        Some(&view),
    );

    // Most ticks carry none of the optional trailing sections. Smoke must persist through them.
    let quiet = DeltaSnapshot {
        tick: 1002,
        base_tick: 1001,
        ..Default::default()
    };
    view.apply_delta(&quiet).unwrap();
    // The client simulates shells itself between snapshots, so it still has the earlier one.
    let mut quiet_view = view.clone();
    quiet_view.last_ballistics = delta(&base).ballistics;
    let quiet_frame = frame(
        "DeltaSnapshot without optional sections",
        &ServerMessage::DeltaSnapshot(Box::new(quiet)),
        json!([]),
        Some(&quiet_view),
    );

    let lobby_json =
        json!({ "type": "lobby_list", "max_matches": 4, "active_matches": 0, "lobbies": [] });
    vec![
        frame("LobbyState", &lobby, lobby_events, None),
        frame("MatchStart", &start, start_events, None),
        base_frame,
        delta_frame,
        quiet_frame,
        frame(
            "TeamPingBroadcast",
            &ServerMessage::TeamPingBroadcast {
                sender_player_id: 3,
                team_id: 1,
                ping_kind: PingKind::NeedRepair,
                x: 640,
                z: 1280,
                tick: 77,
            },
            json!([["onTeamPing", {
                "playerId": 3, "teamId": 1, "kind": "repair", "x": 10, "z": 20, "tick": 77,
            }]]),
            None,
        ),
        frame(
            "TeamDrawBroadcast",
            &ServerMessage::TeamDrawBroadcast {
                sender_player_id: 3,
                team_id: 1,
                stroke_id: 70_000,
                tick: 78,
                points: vec![(64, 128), (192, 256)],
            },
            json!([["onTeamDraw", {
                "playerId": 3, "teamId": 1, "strokeId": 70_000, "tick": 78, "coords": [1, 2, 3, 4],
            }]]),
            None,
        ),
        frame(
            "MatchEnded",
            &ServerMessage::MatchEnded {
                tick: 5000,
                winning_team: 1,
                reason: MatchEndReason::Elimination,
                stats: vec![],
            },
            json!([["onMatchEnded", 1]]),
            None,
        ),
        frame(
            "LobbyJson",
            &ServerMessage::LobbyJson {
                json: lobby_json.to_string(),
            },
            json!([["onLobbyList", lobby_json]]),
            None,
        ),
        frame(
            "Error",
            &ServerMessage::Error {
                code: ErrorCode::LobbyFull,
                message: "füll".into(),
            },
            json!([["onError", "Server Error #1: füll"]]),
            None,
        ),
    ]
}

// --- Client -> server ---

/// The exhaustive match makes a new command a compile error here, as a reminder to add it to
/// [`client_frames`] and to `wireGolden.test.ts`.
fn command_name(cmd: &NetCommand) -> &'static str {
    match cmd {
        NetCommand::Move { .. } => "Move",
        NetCommand::FormationMove { .. } => "FormationMove",
        NetCommand::AttackEntity { .. } => "AttackEntity",
        NetCommand::Stop { .. } => "Stop",
        NetCommand::Fortify { .. } => "Fortify",
        NetCommand::Garrison { .. } => "Garrison",
        NetCommand::Ungarrison { .. } => "Ungarrison",
        NetCommand::BuildOrder { .. } => "BuildOrder",
        NetCommand::RepairOrAssist { .. } => "RepairOrAssist",
        NetCommand::CollectScrap { .. } => "CollectScrap",
        NetCommand::ToggleAutoRepair { .. } => "EngineerAutoMode",
        NetCommand::ToggleAreaCollect { .. } => "EngineerAutoMode",
        NetCommand::QueueUnit { .. } => "QueueUnit",
        NetCommand::CancelQueue { .. } => "CancelQueue",
        // The client does not send these two.
        NetCommand::HelipadReload { .. } => "HelipadReload",
        NetCommand::CancelBuilding { .. } => "CancelBuilding",
        NetCommand::SetRally { .. } => "SetRally",
        NetCommand::HoldFire { .. } => "HoldFire",
        NetCommand::RepairUnit { .. } => "RepairUnit",
        NetCommand::RepairAtBuilding { .. } => "RepairAtBuilding",
        NetCommand::EjectDocked { .. } => "EjectDocked",
        NetCommand::ArtilleryCall { .. } => "ArtilleryCall",
        NetCommand::SmokeCall { .. } => "SmokeCall",
    }
}

fn client_frames() -> Vec<Value> {
    let ids = || vec![7u32, 70_000];
    let (x, z) = (12.5f32, 200.25f32);
    // (shift-queued, command). The test sends them in this order, so sequence numbers match.
    let commands = [
        (
            true,
            NetCommand::Move {
                unit_ids: ids(),
                x,
                z,
            },
        ),
        (
            false,
            NetCommand::FormationMove {
                unit_ids: ids(),
                x,
                z,
                facing_rad: std::f32::consts::FRAC_PI_2,
                spacing: -4.0,
            },
        ),
        (
            true,
            NetCommand::AttackEntity {
                unit_ids: ids(),
                target_entity_id: 80_000,
            },
        ),
        (false, NetCommand::Stop { unit_ids: ids() }),
        (
            false,
            NetCommand::Fortify {
                unit_ids: ids(),
                mode: FortifyMode::Unfortify,
            },
        ),
        (
            true,
            NetCommand::Garrison {
                unit_ids: ids(),
                building_id: 501,
            },
        ),
        (false, NetCommand::Ungarrison { building_id: 502 }),
        (
            true,
            NetCommand::BuildOrder {
                engineer_id: 7,
                building_kind: BuildingKind::Helipad as u8,
                x,
                z,
            },
        ),
        (
            true,
            NetCommand::RepairOrAssist {
                engineer_ids: ids(),
                building_id: 503,
            },
        ),
        (
            true,
            NetCommand::CollectScrap {
                engineer_ids: ids(),
                scrap_id: 504,
                x,
                z,
            },
        ),
        (
            false,
            NetCommand::ToggleAutoRepair {
                engineer_ids: ids(),
                enabled: true,
            },
        ),
        (
            false,
            NetCommand::ToggleAreaCollect {
                engineer_ids: ids(),
                enabled: false,
                center_x: x,
                center_z: z,
                radius: 28.0,
            },
        ),
        (
            false,
            NetCommand::QueueUnit {
                building_id: 506,
                unit_kind: UnitKind::Tank as u8,
                count: 1,
            },
        ),
        (
            false,
            NetCommand::CancelQueue {
                building_id: 507,
                slot_index: 2,
            },
        ),
        (
            false,
            NetCommand::SetRally {
                building_id: 508,
                x,
                z,
                target_entity_id: 0,
            },
        ),
        (
            false,
            NetCommand::HoldFire {
                unit_ids: ids(),
                mode: HoldFireMode::Disable,
            },
        ),
        (
            true,
            NetCommand::RepairUnit {
                engineer_ids: ids(),
                target_unit_id: 509,
            },
        ),
        (
            true,
            NetCommand::RepairAtBuilding {
                unit_ids: ids(),
                building_id: 510,
            },
        ),
        (false, NetCommand::EjectDocked { building_id: 511 }),
        (false, NetCommand::ArtilleryCall { x, z }),
        (false, NetCommand::SmokeCall { x, z }),
    ];
    let mut frames: Vec<(&str, ClientMessage)> = commands
        .into_iter()
        .zip(1..)
        .map(|((shift, command), client_seq)| {
            let flags = if shift { NET_CMD_FLAG_SHIFT_QUEUE } else { 0 };
            let name = command_name(&command);
            (
                name,
                ClientMessage::PlayerCommand {
                    client_seq,
                    flags,
                    command,
                },
            )
        })
        .collect();
    let q = |tiles: u16| tiles * 64;
    frames.extend([
        (
            "JoinLobby",
            ClientMessage::JoinLobby {
                protocol_version: PROTOCOL_VERSION,
                role: ClientRole::Spectator,
                preferred_team: 2,
                reconnect_token: u64::MAX - 5,
                player_name: "Ünit".into(),
            },
        ),
        (
            "LobbyConfig",
            ClientMessage::LobbyConfig {
                config: LobbyConfigData {
                    map_seed: 4_000_000_000,
                    map_width: 192,
                    map_height: 320,
                    team_count: 4,
                    max_players: 8,
                    unit_cap_per_player: 0,
                    ai_backfill: true,
                    ai_difficulty: 3,
                    ai_profile: "standard".into(),
                },
                start_match: true,
            },
        ),
        (
            "TeamPing",
            ClientMessage::TeamPing {
                ping_kind: PingKind::ScrapHere,
                x: q(10),
                z: q(20),
            },
        ),
        (
            "TeamDrawStroke",
            ClientMessage::TeamDrawStroke {
                stroke_id: 1,
                points: vec![(q(1), q(2)), (q(3), q(4))],
            },
        ),
        (
            "CameraInterest",
            ClientMessage::CameraInterest {
                min_x: q(1),
                min_z: q(2),
                max_x: q(3),
                max_z: q(4),
                zoom_level: q(5),
            },
        ),
        (
            "SnapshotAck",
            ClientMessage::SnapshotAck { ack_tick: 123_456 },
        ),
        (
            "SetSpectatorView",
            ClientMessage::SetSpectatorView { team_id: 255 },
        ),
    ]);

    // Consecutive frames with one name come from a single call in the client.
    let mut out: Vec<(&str, Vec<String>)> = Vec::new();
    for (name, msg) in frames {
        let bytes = msg.encode();
        assert_eq!(
            ClientMessage::decode(&bytes).unwrap(),
            msg,
            "{name} must survive a round trip"
        );
        match out.last_mut() {
            Some((last, frames)) if *last == name => frames.push(hex(&bytes)),
            _ => out.push((name, vec![hex(&bytes)])),
        }
    }
    out.into_iter()
        .map(|(name, frames)| json!({ "name": name, "frames": frames }))
        .collect()
}

#[test]
fn golden_wire_frames() {
    let doc = json!({ "server": server_frames(), "client": client_frames() });
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../web/src/net/testdata/wireGolden.json"
    );
    let text = serde_json::to_string_pretty(&doc).unwrap() + "\n";
    assert_all_golden([check_golden(path, &text)]);
}
