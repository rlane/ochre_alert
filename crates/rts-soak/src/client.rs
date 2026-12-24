//! Async WebSocket client runner with two-way simulated network impairment
//! (heterogeneous RTT, jitter, delay bursts, mid-match disconnects & token reconnects),
//! live FoW-only `rts-ai` play, and live Spectator verification.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use futures_util::{SinkExt, StreamExt};
use rts_ai::{
    BotDifficulty, BotObservation, BotProfile, ManagedBot, ObservedBuilding, ObservedEconomy,
    ObservedMapPing, ObservedNoise, ObservedScrap, ObservedUnit,
};
use rts_proto::{
    dequantize_coord, quantize_coord, ClientLobbyMsg, ClientMessage, ClientViewState, NoiseFxEvent,
    ServerLobbyMsg, ServerMessage, SlotOccupant, OMNISCIENT_TEAM,
};
use rts_sim::map_layout::{self, MapLayout};
use rts_sim::types::{
    split_heli_aux, BuildingKind, MapPingKind, ProjectileKind, SmokeCloud, UnitKind,
    MAP_PING_DURATION_TICKS, MAP_PING_MAX_PER_TEAM, NEUTRAL_ID, NOISE_DURATION_TICKS,
    UNIT_FLAG_WORKING,
};
use rts_sim::vars::{defaults, DefaultStats};
use rts_sim::TerrainGrid;
use tokio::sync::oneshot;
use tokio_tungstenite::tungstenite::Message;

use crate::impairment::{ClientLinkProfile, DelayQueue, DisconnectEvent};
use crate::metrics::BandwidthTracker;
use crate::verify::{audit_client_view, ReconnectBaselineRecord};

/// Result emitted by each simulated player WebSocket client upon match end.
#[derive(Debug, Clone)]
pub struct SimulatedClientOutcome {
    pub client_idx: usize,
    pub player_id: u8,
    pub team_id: u8,
    pub bandwidth: BandwidthTracker,
    pub fow_leaks: u64,
    pub errors: Vec<String>,
    pub reconnect_records: Vec<ReconnectBaselineRecord>,
    pub highest_tick: u32,
}

/// Result emitted by the live Spectator WebSocket client.
#[derive(Debug, Clone, Default)]
pub struct SpectatorOutcome {
    pub frames_received: u64,
    pub switched_to_team_view: bool,
    pub switched_back_omniscient: bool,
    pub fow_leaks: u64,
    pub errors: Vec<String>,
}

/// Converts a client's wire-replicated [`ClientViewState`] + recent team pings into a strictly
/// FoW-compliant [`BotObservation`].
pub fn client_view_to_observation_with_pings<'a>(
    view: &'a ClientViewState,
    terrain: &'a TerrainGrid,
    player_id: u8,
    team_id: u8,
    team_count: u8,
    recent_team_pings: &[ObservedMapPing],
) -> BotObservation<'a> {
    let economy = view
        .players
        .get(&player_id)
        .map(|p| ObservedEconomy {
            credits: p.credits as f32,
            unit_count: p.unit_count,
            unit_cap: p.unit_cap,
            engineer_respawn_timer: (p.engineer_respawn_ticks as f32) * rts_sim::SIM_TICK_DT,
            artillery_cooldown_sec: view.artillery_cooldown_sec.unwrap_or(0.0),
            smoke_cooldown_sec: view.smoke_cooldown_sec.unwrap_or(0.0),
            passive_income_per_sec: (p.income_tenths_per_sec as f32) * 0.1,
        })
        .unwrap_or_default();

    let mut my_units = Vec::new();
    let mut ally_units = Vec::new();
    let mut enemy_units = Vec::new();

    for u in view.units.values() {
        let Some(kind) = UnitKind::from_u8(u.kind) else {
            continue;
        };
        let flags = u.flags as u32;
        let (rocket_count, passengers) = if kind == UnitKind::Helicopter {
            split_heli_aux(u.rocket_count)
        } else {
            (0, 0)
        };
        let obs = ObservedUnit {
            id: u.entity_id,
            kind,
            team: u.team,
            owner: u.owner,
            x: dequantize_coord(u.pos_x),
            z: dequantize_coord(u.pos_z),
            hp: u.hp as f32,
            max_hp: kind.max_hp(),
            flags,
            rocket_count,
            passengers,
            is_busy: (flags
                & (rts_sim::types::UNIT_FLAG_MOVING
                    | UNIT_FLAG_WORKING
                    | rts_sim::types::UNIT_FLAG_SHOOTING))
                != 0,
            auto_mode_enabled: (flags
                & (rts_sim::types::UNIT_FLAG_AUTO_REPAIR | rts_sim::types::UNIT_FLAG_AUTO_SCRAP))
                != 0,
        };
        if u.owner == player_id {
            my_units.push(obs);
        } else if u.team == team_id {
            ally_units.push(obs);
        } else {
            enemy_units.push(obs);
        }
    }

    let mut my_buildings = Vec::new();
    let mut ally_buildings = Vec::new();
    let mut enemy_buildings = Vec::new();
    let mut civilian_buildings = Vec::new();
    let mut oil_derricks = Vec::new();

    for b in view.buildings.values() {
        let Some(kind) = BuildingKind::from_u8(b.kind) else {
            continue;
        };
        let queue_len = view
            .production_queues
            .get(&b.entity_id)
            .map_or(0, |q| q.queue.len());
        let obs = ObservedBuilding {
            id: b.entity_id,
            kind,
            team: b.team,
            owner: b.owner,
            x: dequantize_coord(b.pos_x),
            z: dequantize_coord(b.pos_z),
            hp: b.hp as f32,
            max_hp: kind.max_hp(),
            build_progress: (b.build_progress as f32) / 255.0,
            garrison_count: b.garrison_count,
            flags: b.flags,
            footprint_x: b.footprint_x,
            footprint_z: b.footprint_z,
            queue_len,
        };
        if kind == BuildingKind::OilDerrick {
            oil_derricks.push(obs);
        } else if kind.is_civilian() {
            civilian_buildings.push(obs);
        } else if b.owner == player_id {
            my_buildings.push(obs);
        } else if b.team == team_id {
            ally_buildings.push(obs);
        } else if b.team != NEUTRAL_ID {
            enemy_buildings.push(obs);
        }
    }

    let visible_scrap: Vec<ObservedScrap> = view
        .scrap
        .values()
        .map(|s| ObservedScrap {
            id: s.entity_id,
            x: dequantize_coord(s.pos_x),
            z: dequantize_coord(s.pos_z),
            credit_value: s.credit_value,
        })
        .collect();

    let smoke_clouds: Vec<SmokeCloud> = view
        .smoke_clouds
        .iter()
        .map(|c| SmokeCloud {
            x: dequantize_coord(c.pos_x),
            z: dequantize_coord(c.pos_z),
            radius: (c.radius_q4 as f32) * 0.25,
            remaining_sec: (c.remaining_ds as f32) * 0.1,
            max_duration_sec: defaults().smoke.cloud_time,
        })
        .collect();

    let team_pings: Vec<ObservedMapPing> = recent_team_pings
        .iter()
        .filter(|p| view.tick.saturating_sub(p.tick) <= MAP_PING_DURATION_TICKS)
        .map(|p| ObservedMapPing {
            age_ticks: view.tick.saturating_sub(p.tick),
            ..*p
        })
        .collect();

    BotObservation {
        tick: view.tick,
        player_id,
        team_id,
        team_count,
        map_width: view.map_width as u32,
        map_height: view.map_height as u32,
        terrain,
        fow_grid: &view.fow_grid,
        fow_w: view.map_width as usize,
        fow_h: view.map_height as usize,
        economy,
        my_units,
        ally_units,
        enemy_units,
        my_buildings,
        ally_buildings,
        enemy_buildings,
        civilian_buildings,
        oil_derricks,
        visible_scrap,
        smoke_clouds,
        team_pings,
    }
}

/// Remembers a noise and when it was heard. The server does not say who fires, so a noise of the
/// same weapon from the same place counts as the same shooter.
fn hear_again(recent: &mut Vec<(ObservedNoise, u32)>, noise: &NoiseFxEvent, tick: u32) {
    let kind = ProjectileKind::from_u8(noise.kind);
    let (x, z) = (dequantize_coord(noise.pos_x), dequantize_coord(noise.pos_z));
    recent.retain(|(n, _)| n.kind != kind || (n.x - x).hypot(n.z - z) > 1.0);
    let age_ticks = 0;
    recent.push((
        ObservedNoise {
            kind,
            x,
            z,
            age_ticks,
        },
        tick,
    ));
}

/// Runs one real WebSocket player client with two-way simulated latency/jitter/delay bursts,
/// scheduled mid-match disconnects + token reconnects, FoW anti-leakage audits, and live `rts-ai` play.
///
/// Takes any free slot of the open lobby `match_id`. `difficulties` are those of team 0 and of
/// every other team.
#[allow(clippy::too_many_arguments)]
pub async fn run_simulated_player_client(
    ws_url: String,
    match_id: u32,
    client_idx: usize,
    team_count: u8,
    difficulties: [BotDifficulty; 2],
    link_profile: ClientLinkProfile,
    mut disconnects: Vec<DisconnectEvent>,
    stop_flag: Arc<AtomicBool>,
) -> SimulatedClientOutcome {
    disconnects.sort_by_key(|d| d.drop_at_tick);
    let mut next_dc_idx = 0usize;

    let mut outcome = SimulatedClientOutcome {
        client_idx,
        player_id: 255,
        team_id: 255,
        bandwidth: BandwidthTracker::default(),
        fow_leaks: 0,
        errors: Vec::new(),
        reconnect_records: Vec::new(),
        highest_tick: 0,
    };

    let mut rng = rts_sim::types::Rng::new(
        0x50A4_u64
            ^ ((client_idx as u64 + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15))
            ^ link_profile.base_up_ms,
    );

    let mut reconnect_token: u64 = 0;
    let mut client_seq: u32 = 1;
    let mut bot: Option<ManagedBot> = None;
    let mut terrain: Option<TerrainGrid> = None;
    let mut view = ClientViewState::default();
    let mut recent_team_pings: Vec<ObservedMapPing> = Vec::new();
    let mut recent_noises: Vec<(ObservedNoise, u32)> = Vec::new();
    let mut last_camera_tick: u32 = 0;
    let mut last_ack_tick: u32 = 0;
    let mut pending_reconnect_drop: Option<(u32, Vec<u8>)> = None;

    'reconnect_loop: loop {
        if stop_flag.load(Ordering::Relaxed) {
            break;
        }

        let (ws_stream, _) = match tokio_tungstenite::connect_async(&ws_url).await {
            Ok(pair) => pair,
            Err(e) => {
                outcome
                    .errors
                    .push(format!("client {client_idx} connect failed: {e}"));
                break;
            }
        };
        let (mut ws_sink, mut ws_read) = ws_stream.split();

        let join = if reconnect_token == 0 {
            ClientLobbyMsg::JoinLobby {
                match_id,
                commander_name: format!("SoakBot-{client_idx:02}"),
            }
        } else {
            ClientLobbyMsg::RejoinMatch {
                match_id,
                reconnect_token: reconnect_token.to_string(),
                commander_name: None,
            }
        };
        let join_bytes = ClientMessage::lobby_json(&join).encode();
        outcome.bandwidth.bytes_up += join_bytes.len() as u64;
        if let Err(e) = ws_sink.send(Message::Binary(join_bytes.into())).await {
            outcome
                .errors
                .push(format!("client {client_idx} join send failed: {e}"));
            break;
        }

        let mut uplink: DelayQueue<Vec<u8>> = DelayQueue::new();
        let mut downlink: DelayQueue<ServerMessage> = DelayQueue::new();
        let mut awaiting_reconnect_baseline = pending_reconnect_drop.is_some();

        loop {
            if stop_flag.load(Ordering::Relaxed) {
                break 'reconnect_loop;
            }

            // Determine next timer wakeup from uplink & downlink delay queues
            let now = Instant::now();
            let next_deadline = match (uplink.next_deadline(), downlink.next_deadline()) {
                (Some(a), Some(b)) => Some(a.min(b)),
                (a, b) => a.or(b),
            };
            let sleep_dur = next_deadline
                .map(|d| d.saturating_duration_since(now))
                .unwrap_or_else(|| Duration::from_millis(25));

            tokio::select! {
                maybe_msg = ws_read.next() => {
                    match maybe_msg {
                        Some(Ok(Message::Binary(bin))) => {
                            outcome.bandwidth.bytes_down += bin.len() as u64;
                            match ServerMessage::decode(&bin) {
                                Ok(smsg) => {
                                    // Control/handshake messages arrive after downlink latency too!
                                    let delay = link_profile.sample_down_delay(&mut rng);
                                    downlink.push(Instant::now(), delay, smsg);
                                }
                                Err(e) => {
                                    outcome.errors.push(format!("client {client_idx} decode error: {e}"));
                                    break 'reconnect_loop;
                                }
                            }
                        }
                        Some(Ok(Message::Ping(p))) => {
                            let _ = ws_sink.send(Message::Pong(p)).await;
                        }
                        Some(Ok(Message::Close(_))) | None => {
                            // Server closed connection (match ended or shutdown)
                            break 'reconnect_loop;
                        }
                        Some(Err(e)) => {
                            if !stop_flag.load(Ordering::Relaxed) {
                                outcome.errors.push(format!("client {client_idx} ws read error: {e}"));
                            }
                            break 'reconnect_loop;
                        }
                        _ => {}
                    }
                }
                _ = tokio::time::sleep(sleep_dur) => {}
            }

            let now = Instant::now();

            // 1. Flush ready uplink packets over real WebSocket
            while let Some(frame) = uplink.pop_ready(now) {
                outcome.bandwidth.bytes_up += frame.len() as u64;
                if let Err(e) = ws_sink.send(Message::Binary(frame.into())).await {
                    if !stop_flag.load(Ordering::Relaxed) {
                        outcome
                            .errors
                            .push(format!("client {client_idx} uplink send error: {e}"));
                    }
                    break 'reconnect_loop;
                }
            }

            // 2. Process ready downlink messages (after simulated downlink RTT + jitter + bursts!)
            let mut trigger_disconnect: Option<DisconnectEvent> = None;
            while let Some(smsg) = downlink.pop_ready(now) {
                match smsg {
                    ServerMessage::LobbyJson { json } => {
                        if let Ok(ServerLobbyMsg::LobbyError { code, message }) =
                            ServerLobbyMsg::from_json(&json)
                        {
                            outcome
                                .errors
                                .push(format!("client {client_idx} lobby error {code}: {message}"));
                            break 'reconnect_loop;
                        }
                    }
                    ServerMessage::MatchStart {
                        your_player_id,
                        your_team_id,
                        reconnect_token: tok,
                        layout,
                        tile_hash,
                        ..
                    } => {
                        outcome.player_id = your_player_id;
                        outcome.team_id = your_team_id;
                        reconnect_token = tok;
                        if bot.is_none() {
                            let difficulty = difficulties[usize::from(your_team_id != 0)];
                            bot = Some(BotProfile::default().instantiate(
                                your_player_id,
                                your_team_id,
                                difficulty,
                            ));
                        }
                        if terrain.is_none() {
                            match MapLayout::decode(&layout).map(|l| map_layout::build(&l)) {
                                Ok((grid, _, _)) => {
                                    if MapLayout::tile_hash(&grid.cells) != tile_hash {
                                        outcome
                                            .errors
                                            .push(format!("client {client_idx} built another map"));
                                    }
                                    terrain = Some(grid);
                                }
                                Err(e) => outcome.errors.push(format!("client {client_idx}: {e}")),
                            }
                        }
                    }
                    ServerMessage::FullBaselineSnapshot(snap) => {
                        outcome.bandwidth.baseline_frames += 1;
                        if let Err(e) = view.apply_baseline(&snap) {
                            outcome
                                .errors
                                .push(format!("client {client_idx} apply_baseline error: {e}"));
                            break 'reconnect_loop;
                        }
                        outcome.highest_tick = outcome.highest_tick.max(view.tick);
                        let (leaks, mut errs) =
                            audit_client_view(&view, outcome.player_id, outcome.team_id);
                        outcome.fow_leaks += leaks;
                        outcome.errors.append(&mut errs);

                        if awaiting_reconnect_baseline {
                            awaiting_reconnect_baseline = false;
                            if let Some((drop_tick, pre_drop_fow)) = pending_reconnect_drop.take() {
                                outcome.reconnect_records.push(ReconnectBaselineRecord {
                                    player_id: outcome.player_id,
                                    team_id: outcome.team_id,
                                    drop_tick,
                                    baseline_tick: view.tick,
                                    pre_drop_fow,
                                    restored_view: view.clone(),
                                });
                            }
                        }
                    }
                    ServerMessage::DeltaSnapshot(delta) => {
                        outcome.bandwidth.delta_frames += 1;
                        if let Err(e) = view.apply_delta(&delta) {
                            outcome
                                .errors
                                .push(format!("client {client_idx} apply_delta error: {e}"));
                            break 'reconnect_loop;
                        }
                        outcome.highest_tick = outcome.highest_tick.max(view.tick);
                        let (leaks, mut errs) =
                            audit_client_view(&view, outcome.player_id, outcome.team_id);
                        outcome.fow_leaks += leaks;
                        outcome.errors.append(&mut errs);

                        // Send SnapshotAck every few ticks
                        if view.tick.saturating_sub(last_ack_tick) >= 4 {
                            last_ack_tick = view.tick;
                            let ack = ClientMessage::SnapshotAck {
                                ack_tick: view.tick,
                            }
                            .encode();
                            uplink.push(now, link_profile.sample_up_delay(&mut rng), ack);
                        }

                        // Send periodic CameraInterest around our own units so interest tiering is exercised
                        if view.tick.saturating_sub(last_camera_tick) >= 20 {
                            last_camera_tick = view.tick;
                            let (cx, cz) = view
                                .units
                                .values()
                                .find(|u| u.owner == outcome.player_id)
                                .map(|u| (dequantize_coord(u.pos_x), dequantize_coord(u.pos_z)))
                                .unwrap_or((
                                    view.map_width as f32 * 0.5,
                                    view.map_height as f32 * 0.5,
                                ));
                            let w = view.map_width as f32;
                            let h = view.map_height as f32;
                            let cam = ClientMessage::CameraInterest {
                                min_x: quantize_coord((cx - 45.0).clamp(0.0, w)),
                                min_z: quantize_coord((cz - 45.0).clamp(0.0, h)),
                                max_x: quantize_coord((cx + 45.0).clamp(0.0, w)),
                                max_z: quantize_coord((cz + 45.0).clamp(0.0, h)),
                                zoom_level: quantize_coord(45.0),
                            }
                            .encode();
                            uplink.push(now, link_profile.sample_up_delay(&mut rng), cam);
                        }

                        // Run tactical AI strictly from network-replicated ClientViewState!
                        if let (Some(b), Some(terr)) = (bot.as_mut(), terrain.as_ref()) {
                            recent_team_pings.retain(|p| {
                                view.tick.saturating_sub(p.tick) <= MAP_PING_DURATION_TICKS
                            });
                            let obs = client_view_to_observation_with_pings(
                                &view,
                                terr,
                                outcome.player_id,
                                outcome.team_id,
                                team_count,
                                &recent_team_pings,
                            );
                            for noise in &view.last_noises {
                                hear_again(&mut recent_noises, noise, view.tick);
                            }
                            recent_noises.retain_mut(|(noise, tick)| {
                                noise.age_ticks = view.tick.saturating_sub(*tick);
                                noise.age_ticks < NOISE_DURATION_TICKS
                            });
                            let noises: Vec<_> = recent_noises.iter().map(|n| n.0).collect();
                            b.hear(&noises);
                            let cmds = b.think_observation(&obs);
                            for pcmd in cmds {
                                for cmsg in
                                    ClientMessage::from_player_command(&mut client_seq, &pcmd)
                                {
                                    let frame = cmsg.encode();
                                    outcome.bandwidth.command_frames += 1;
                                    uplink.push(now, link_profile.sample_up_delay(&mut rng), frame);
                                }
                            }
                        }

                        // Check scheduled mid-match disconnect!
                        if !awaiting_reconnect_baseline && next_dc_idx < disconnects.len() {
                            let dc = disconnects[next_dc_idx];
                            if view.tick >= dc.drop_at_tick && reconnect_token != 0 {
                                next_dc_idx += 1;
                                trigger_disconnect = Some(dc);
                                break;
                            }
                        }
                    }
                    ServerMessage::Ping { server_time_ms } => {
                        let pong = ClientMessage::Pong { server_time_ms }.encode();
                        uplink.push(now, link_profile.sample_up_delay(&mut rng), pong);
                    }
                    ServerMessage::MatchEnded { .. } => {
                        break 'reconnect_loop;
                    }
                    ServerMessage::Error { code, message } => {
                        outcome.errors.push(format!(
                            "client {client_idx} server error {code:?}: {message}"
                        ));
                        break 'reconnect_loop;
                    }
                    ServerMessage::TeamPingBroadcast {
                        sender_player_id,
                        team_id,
                        ping_kind,
                        x,
                        z,
                        tick,
                    } => {
                        if team_id == outcome.team_id {
                            if let Some(kind) = MapPingKind::from_u8(ping_kind as u8) {
                                if recent_team_pings.len() >= MAP_PING_MAX_PER_TEAM {
                                    recent_team_pings.remove(0);
                                }
                                recent_team_pings.push(ObservedMapPing {
                                    player_id: sender_player_id,
                                    kind,
                                    x: dequantize_coord(x),
                                    z: dequantize_coord(z),
                                    tick,
                                    age_ticks: 0,
                                });
                            }
                        }
                    }
                    ServerMessage::TeamDrawBroadcast { .. }
                    | ServerMessage::BotThought { .. }
                    | ServerMessage::Pong { .. } => {}
                }
            }

            // Execute abrupt mid-match disconnect + offline hold + token reconnect!
            if let Some(dc) = trigger_disconnect {
                pending_reconnect_drop = Some((view.tick, view.fow_grid.clone()));
                uplink.clear();
                downlink.clear();
                drop(ws_sink);
                drop(ws_read);
                tokio::time::sleep(dc.offline_duration).await;
                continue 'reconnect_loop;
            }
        }
    }

    outcome
}

/// Runs a live Spectator WebSocket client that verifies omniscient streaming AND
/// mid-match view switching (`OMNISCIENT_TEAM -> Team 0 FoW -> OMNISCIENT_TEAM`).
///
/// It must be the first to join the lobby `match_id`, which makes it the host. It reports on
/// `seated` once it has left its slot to the players, and starts the match when they fill all slots.
pub async fn run_spectator_client(
    ws_url: String,
    match_id: u32,
    seated: oneshot::Sender<()>,
    switch_to_team_tick: u32,
    switch_back_tick: u32,
    stop_flag: Arc<AtomicBool>,
) -> SpectatorOutcome {
    let mut out = SpectatorOutcome::default();

    let (ws_stream, _) = match tokio_tungstenite::connect_async(&ws_url).await {
        Ok(pair) => pair,
        Err(e) => {
            out.errors.push(format!("spectator connect failed: {e}"));
            return out;
        }
    };
    let (mut ws_sink, mut ws_read) = ws_stream.split();

    let join = ClientLobbyMsg::JoinLobby {
        match_id,
        commander_name: "SoakSpectator".to_string(),
    };
    for msg in [join, ClientLobbyMsg::Spectate] {
        let frame = ClientMessage::lobby_json(&msg).encode();
        if let Err(e) = ws_sink.send(Message::Binary(frame.into())).await {
            out.errors.push(format!("spectator join failed: {e}"));
            return out;
        }
    }
    let mut seated = Some(seated);
    let mut sent_start = false;

    let mut view = ClientViewState::default();
    let mut current_team_view = OMNISCIENT_TEAM;
    let mut sent_switch_team = false;
    let mut sent_switch_back = false;

    loop {
        if stop_flag.load(Ordering::Relaxed) {
            break;
        }
        let next = tokio::time::timeout(Duration::from_millis(250), ws_read.next()).await;
        let msg = match next {
            Ok(Some(Ok(Message::Binary(bin)))) => bin,
            Ok(Some(Ok(Message::Close(_)))) | Ok(None) => break,
            Ok(Some(Err(e))) => {
                if !stop_flag.load(Ordering::Relaxed) {
                    out.errors.push(format!("spectator ws error: {e}"));
                }
                break;
            }
            Err(_) => continue,
            _ => continue,
        };

        let smsg = match ServerMessage::decode(&msg) {
            Ok(m) => m,
            Err(e) => {
                out.errors.push(format!("spectator decode error: {e}"));
                break;
            }
        };

        match smsg {
            ServerMessage::LobbyJson { json } => match ServerLobbyMsg::from_json(&json) {
                Ok(ServerLobbyMsg::LobbyDetail {
                    slots, spectators, ..
                }) => {
                    if !spectators.is_empty() {
                        if let Some(seated) = seated.take() {
                            let _ = seated.send(());
                        }
                    }
                    let all_joined = slots
                        .iter()
                        .all(|s| matches!(s.occupant, SlotOccupant::Human { .. }));
                    if all_joined && !sent_start {
                        sent_start = true;
                        let start = ClientMessage::lobby_json(&ClientLobbyMsg::StartMatch).encode();
                        let _ = ws_sink.send(Message::Binary(start.into())).await;
                    }
                }
                Ok(ServerLobbyMsg::LobbyError { code, message }) => {
                    out.errors
                        .push(format!("spectator lobby error {code}: {message}"));
                    break;
                }
                _ => {}
            },
            ServerMessage::FullBaselineSnapshot(snap) => {
                current_team_view = snap.viewer_team;
                if let Err(e) = view.apply_baseline(&snap) {
                    out.errors.push(format!("spectator baseline error: {e}"));
                    break;
                }
                out.frames_received += 1;
                if current_team_view == 0 {
                    out.switched_to_team_view = true;
                } else if sent_switch_back && current_team_view == OMNISCIENT_TEAM {
                    out.switched_back_omniscient = true;
                }
                let (leaks, mut errs) = audit_client_view(&view, 255, current_team_view);
                out.fow_leaks += leaks;
                out.errors.append(&mut errs);
            }
            ServerMessage::DeltaSnapshot(delta) => {
                if let Err(e) = view.apply_delta(&delta) {
                    out.errors.push(format!("spectator delta error: {e}"));
                    break;
                }
                out.frames_received += 1;
                let (leaks, mut errs) = audit_client_view(&view, 255, current_team_view);
                out.fow_leaks += leaks;
                out.errors.append(&mut errs);

                if !sent_switch_team && view.tick >= switch_to_team_tick {
                    sent_switch_team = true;
                    let req = ClientMessage::SetSpectatorView { team_id: 0 }.encode();
                    let _ = ws_sink.send(Message::Binary(req.into())).await;
                } else if !sent_switch_back && view.tick >= switch_back_tick {
                    sent_switch_back = true;
                    let req = ClientMessage::SetSpectatorView {
                        team_id: OMNISCIENT_TEAM,
                    }
                    .encode();
                    let _ = ws_sink.send(Message::Binary(req.into())).await;
                }
            }
            ServerMessage::MatchEnded { .. } => break,
            ServerMessage::Error { code, message } => {
                out.errors
                    .push(format!("spectator server error {code:?}: {message}"));
                break;
            }
            _ => {}
        }
    }

    out
}
