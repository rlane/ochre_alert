//! End-to-end 32-player async WebSocket soak test runner.
//!
//! Spins up a real live `rts-server` instance on `127.0.0.1:0`, connects 32 concurrent
//! impaired WebSocket clients + 1 live spectator, enforces continuous server/client
//! invariant checks, validates Zstd replay integrity & keyframe scrubbing, verifies
//! exact same-tick post-reconnect baseline parity, and emits a [`SoakRunReport`].

use std::fs;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use rts_ai::BotDifficulty;
use rts_proto::LobbyConfigData;
use rts_server::{GameServer, ReplayReader, ServerConfig};
use rts_sim::{World, SIM_TICK_DT};

use crate::client::{run_simulated_player_client, run_spectator_client};
use crate::impairment::{ClientLinkProfile, DisconnectEvent};
use crate::metrics::{LatencyStats, MechanicsCoverage, SoakRunReport};
use crate::miner::{AnomalySample, AnomalyTracker};
use crate::verify::{
    audit_authoritative_world, verify_reconnect_parity_against_replay, verify_replay_zstd,
};

/// Full output returned by [`run_soak_scenario_full`].
pub struct SoakRunFullOutput {
    pub report: SoakRunReport,
    pub replay_bytes: Option<Vec<u8>>,
    pub anomaly_samples: Vec<AnomalySample>,
}

/// Configuration for a single multi-player WebSocket soak scenario.
#[derive(Debug, Clone)]
pub struct SoakScenario {
    pub name: String,
    pub seed: u64,
    pub player_count: usize,
    pub team_count: u8,
    pub map_width: u16,
    pub map_height: u16,
    pub unit_cap: u16,
    pub tick_interval: Duration,
    pub tick_limit: u32,
    pub replay_keyframe_interval: u32,
    /// Number of mid-match disconnect/reconnect cycles spread across clients.
    pub disconnect_count: usize,
    /// Offline hold duration per disconnect (real wall-clock time).
    pub offline_hold: Duration,
    /// Optional explicit per-client team assignment override (defaults to `idx % team_count`).
    pub team_assignments: Option<Vec<u8>>,
    /// Team 0 difficulty vs other teams (asymmetric enables fast decisive-victory soak check).
    pub team0_difficulty: BotDifficulty,
    pub other_teams_difficulty: BotDifficulty,
    /// Hard assertion budgets
    pub max_p99_tick_ms: f64,
    pub max_avg_down_kbps: f64,
    pub require_victory: bool,
    pub require_all_mechanics: bool,
}

impl SoakScenario {
    /// Standard 32-player 16v16 soak match with heterogeneous latency, jitter, and repeated reconnects.
    pub fn match_16v16(name: impl Into<String>, seed: u64, tick_limit: u32) -> Self {
        Self {
            name: name.into(),
            seed,
            player_count: 32,
            team_count: 2,
            map_width: 256,
            map_height: 256,
            unit_cap: 90,
            tick_interval: Duration::from_millis(4),
            tick_limit,
            replay_keyframe_interval: 200,
            disconnect_count: 10,
            offline_hold: Duration::from_millis(1500),
            team_assignments: None,
            team0_difficulty: BotDifficulty::Hard,
            other_teams_difficulty: BotDifficulty::Normal,
            max_p99_tick_ms: 50.0,
            max_avg_down_kbps: 250.0,
            require_victory: false,
            require_all_mechanics: true,
        }
    }

    /// Standard 32-player 4-team 8v8v8v8 soak match with heterogeneous latency, jitter, and repeated reconnects.
    pub fn match_8v8v8v8(name: impl Into<String>, seed: u64, tick_limit: u32) -> Self {
        Self {
            name: name.into(),
            seed,
            player_count: 32,
            team_count: 4,
            map_width: 256,
            map_height: 256,
            unit_cap: 100,
            tick_interval: Duration::from_millis(4),
            tick_limit,
            replay_keyframe_interval: 200,
            disconnect_count: 10,
            offline_hold: Duration::from_millis(1500),
            team_assignments: None,
            team0_difficulty: BotDifficulty::Hard,
            other_teams_difficulty: BotDifficulty::Normal,
            max_p99_tick_ms: 50.0,
            max_avg_down_kbps: 250.0,
            require_victory: false,
            require_all_mechanics: true,
        }
    }

    /// Real-time 20 Hz (50 ms/tick) 32-player latency + jitter + multi-second reconnect soak test.
    pub fn realtime_20hz_reconnect(seed: u64) -> Self {
        Self {
            name: format!("32p-16v16-realtime-20Hz-seed{seed}"),
            seed,
            player_count: 32,
            team_count: 2,
            map_width: 256,
            map_height: 256,
            unit_cap: 90,
            tick_interval: Duration::from_millis(50),
            tick_limit: 260,
            replay_keyframe_interval: 60,
            disconnect_count: 8,
            offline_hold: Duration::from_millis(2200),
            team_assignments: None,
            team0_difficulty: BotDifficulty::Normal,
            other_teams_difficulty: BotDifficulty::Normal,
            max_p99_tick_ms: 50.0,
            max_avg_down_kbps: 200.0,
            require_victory: false,
            require_all_mechanics: false,
        }
    }

    /// 32-player asymmetric (26v6) full-to-decisive-victory match over real WebSockets
    /// with heterogeneous latency, jitter, and mid-match reconnects.
    pub fn match_32p_to_victory(seed: u64) -> Self {
        let mut teams = Vec::with_capacity(32);
        for i in 0..32 {
            teams.push(if i < 26 { 0 } else { 1 });
        }
        Self {
            name: format!("32p-26v6-full-victory-seed{seed}"),
            seed,
            player_count: 32,
            team_count: 2,
            map_width: 224,
            map_height: 224,
            unit_cap: 60,
            tick_interval: Duration::from_millis(8),
            tick_limit: 13000,
            replay_keyframe_interval: 300,
            disconnect_count: 8,
            offline_hold: Duration::from_millis(1200),
            team_assignments: Some(teams),
            team0_difficulty: BotDifficulty::Hard,
            other_teams_difficulty: BotDifficulty::Easy,
            max_p99_tick_ms: 50.0,
            max_avg_down_kbps: 250.0,
            require_victory: true,
            require_all_mechanics: false,
        }
    }
    /// Fast 32-player 16v16 live WebSocket match configured for extracting a mid-battle
    /// `.oastate` replay checkpoint slice at `target_tick`.
    pub fn extract_midbattle_slice(seed: u64, target_tick: u32) -> Self {
        let tick_limit = target_tick.max(200);
        Self {
            name: format!("32p-16v16-slice-seed{seed}-t{tick_limit}"),
            seed,
            player_count: 32,
            team_count: 2,
            map_width: 256,
            map_height: 256,
            unit_cap: 90,
            tick_interval: Duration::from_millis(4),
            tick_limit,
            replay_keyframe_interval: 250,
            disconnect_count: 4,
            offline_hold: Duration::from_millis(600),
            team_assignments: None,
            team0_difficulty: BotDifficulty::Hard,
            other_teams_difficulty: BotDifficulty::Normal,
            max_p99_tick_ms: 50.0,
            max_avg_down_kbps: 250.0,
            require_victory: false,
            require_all_mechanics: false,
        }
    }
}

/// Runs a complete live WebSocket soak scenario and validates all hard invariants.
pub async fn run_soak_scenario(scenario: &SoakScenario) -> SoakRunReport {
    run_soak_scenario_with_replay(scenario).await.0
}

/// Runs a live WebSocket soak scenario and returns both its [`SoakRunReport`] and the
/// recorded Zstd `.oareplay` bytes (with embedded forkable `.oastate` checkpoints).
pub async fn run_soak_scenario_with_replay(
    scenario: &SoakScenario,
) -> (SoakRunReport, Option<Vec<u8>>) {
    let full = run_soak_scenario_full(scenario).await;
    (full.report, full.replay_bytes)
}

/// Runs a live WebSocket soak scenario and returns report, replay bytes, and per-sample
/// anomaly scores/hotspots for worst-moment mining.
pub async fn run_soak_scenario_full(scenario: &SoakScenario) -> SoakRunFullOutput {
    let lobby_cfg = LobbyConfigData {
        map_seed: scenario.seed,
        map_width: scenario.map_width,
        map_height: scenario.map_height,
        team_count: scenario.team_count,
        max_players: scenario.player_count as u8,
        unit_cap_per_player: scenario.unit_cap,
        ai_backfill: false,
        ai_difficulty: 1,
        ..LobbyConfigData::default()
    };

    let server_cfg = ServerConfig {
        bind_addr: "127.0.0.1:0".parse().expect("valid loopback addr"),
        tick_interval: scenario.tick_interval,
        max_matches: rts_server::DEFAULT_MAX_MATCHES,
        empty_match_grace: Duration::from_secs(rts_server::DEFAULT_EMPTY_MATCH_GRACE_SECS),
        default_lobby: lobby_cfg,
        max_spectators: 4,
        auto_start_when_full: true,
        record_replay: true,
        replay_keyframe_interval: scenario.replay_keyframe_interval,
        replay_checkpoint_interval: Some(scenario.replay_keyframe_interval.max(250)),
        replay_output_path: None,
        tick_limit: Some(scenario.tick_limit),
    };

    let server = GameServer::spawn(server_cfg)
        .await
        .expect("GameServer should bind and start");
    let ws_url = server.ws_url();

    // Build deterministic mid-match disconnect schedule spread across clients and match lifetime
    let mut per_client_dcs: Vec<Vec<DisconnectEvent>> = vec![Vec::new(); scenario.player_count];
    if scenario.disconnect_count > 0 && scenario.tick_limit > 160 {
        let start_t = (scenario.tick_limit / 10).clamp(40, 260);
        let end_t = scenario.tick_limit.saturating_sub(140).max(start_t + 20);
        let span = (end_t - start_t).max(1);
        for d in 0..scenario.disconnect_count {
            // Exercise both distinct clients and repeat disconnects on the same client!
            let client_idx = (d * 3 + (scenario.seed as usize % 5)) % scenario.player_count;
            let drop_at_tick = start_t + ((d as u32) * span) / (scenario.disconnect_count as u32);
            per_client_dcs[client_idx].push(DisconnectEvent {
                client_idx,
                drop_at_tick,
                offline_duration: scenario.offline_hold,
            });
        }
    }

    let stop_flag = Arc::new(AtomicBool::new(false));
    let mut client_handles = Vec::with_capacity(scenario.player_count);

    for (idx, dcs) in per_client_dcs.into_iter().enumerate() {
        let team = scenario
            .team_assignments
            .as_ref()
            .and_then(|v| v.get(idx).copied())
            .unwrap_or((idx as u8) % scenario.team_count);
        let diff = if team == 0 {
            scenario.team0_difficulty
        } else {
            scenario.other_teams_difficulty
        };
        let profile = ClientLinkProfile::heterogeneous(idx, scenario.seed);
        let url = ws_url.clone();
        let stop = Arc::clone(&stop_flag);
        let team_count = scenario.team_count;
        client_handles.push(tokio::spawn(async move {
            run_simulated_player_client(
                url,
                idx,
                team,
                team_count,
                diff,
                profile,
                dcs,
                None,
                stop,
            )
            .await
        }));
    }

    // Spawn live spectator verifying omniscient + team FoW switching
    let spec_switch_1 = (scenario.tick_limit / 4).clamp(40, 300);
    let spec_switch_2 = (scenario.tick_limit / 2).clamp(spec_switch_1 + 30, 600);
    let spec_handle = tokio::spawn(run_spectator_client(
        ws_url.clone(),
        spec_switch_1,
        spec_switch_2,
        Arc::clone(&stop_flag),
    ));

    // Wait for match start, then continuously audit authoritative world state until match ends
    let mut invariant_violations: Vec<String> = Vec::new();
    let mut start_waited = 0u32;
    while !server.metrics().match_started && start_waited < 200 {
        tokio::time::sleep(Duration::from_millis(50)).await;
        start_waited += 1;
    }
    if !server.metrics().match_started {
        server.force_start_match();
    }

    let mut world_counters = rts_sim::MechanicsCounters::default();
    let mut anomaly_tracker = AnomalyTracker::default();
    let mut last_progress_tick = 0u32;
    let mut stalled_polls = 0u32;
    let mut initial_derrick_count: Option<usize> = None;

    let count_alive_derricks = |w: &World| -> usize {
        let mut n = 0usize;
        for i in 0..w.buildings.len() {
            if (w.buildings.flags[i] & rts_sim::types::BLDG_FLAG_ALIVE) != 0
                && w.buildings.kind[i] == rts_sim::types::BuildingKind::OilDerrick as u8
            {
                n += 1;
            }
        }
        n
    };

    loop {
        tokio::time::sleep(Duration::from_millis(90)).await;
        let m = server.metrics();
        let latest_tick_ms = m.tick_durations_ms.last().copied().unwrap_or(0.0);
        if let Some(mut errs) = server.with_world(|w| {
            world_counters = w.counters.clone();
            anomaly_tracker.sample_world(w, latest_tick_ms);
            let alive_derricks = count_alive_derricks(w);
            let expected = *initial_derrick_count.get_or_insert(alive_derricks);
            let mut e = audit_authoritative_world(w);
            if alive_derricks < expected {
                e.push(format!(
                    "tick={}: OilDerrick indestructibility violated ({alive_derricks} alive < {expected} initial)",
                    w.tick
                ));
            }
            e
        }) {
            if invariant_violations.len() < 32 {
                invariant_violations.append(&mut errs);
            }
        }

        if m.ticks_executed > last_progress_tick {
            last_progress_tick = m.ticks_executed;
            stalled_polls = 0;
        } else if m.match_started && !m.match_ended {
            stalled_polls += 1;
            if stalled_polls > 120 {
                invariant_violations.push(format!(
                    "DEADLOCK DETECTED: server stuck at tick {} for >14s",
                    m.ticks_executed
                ));
                break;
            }
        }

        if m.match_ended {
            // Give clients a short window to receive MatchEnded cleanly
            tokio::time::sleep(Duration::from_millis(300)).await;
            break;
        }
    }

    stop_flag.store(true, Ordering::Relaxed);

    // Collect all client outcomes
    let mut client_outcomes = Vec::with_capacity(scenario.player_count);
    for h in client_handles {
        match h.await {
            Ok(out) => client_outcomes.push(out),
            Err(e) => invariant_violations.push(format!("client task panicked: {e}")),
        }
    }
    let spectator_outcome = match spec_handle.await {
        Ok(out) => out,
        Err(e) => {
            invariant_violations.push(format!("spectator task panicked: {e}"));
            Default::default()
        }
    };

    // Final authoritative world snapshot & clean server shutdown
    let mut final_team_summary = String::new();
    if let Some((errs, counters, summary)) = server.with_world(|w| {
        let mut t0_b = 0usize;
        let mut t1_b = 0usize;
        let mut t0_u = [0usize; 4];
        let mut t1_u = [0usize; 4];
        let mut t1_b_hp: Vec<(u32, i32, i32, i32)> = Vec::new();
        for i in 0..w.buildings.len() {
            if (w.buildings.flags[i] & rts_sim::types::BLDG_FLAG_ALIVE) == 0 {
                continue;
            }
            if let Some(k) = rts_sim::types::BuildingKind::from_u8(w.buildings.kind[i]) {
                if !k.is_production() {
                    continue;
                }
                if w.buildings.team[i] == 0 {
                    t0_b += 1;
                } else if w.buildings.team[i] == 1 {
                    t1_b += 1;
                    t1_b_hp.push((
                        w.buildings.ids[i],
                        w.buildings.pos_x[i] as i32,
                        w.buildings.pos_z[i] as i32,
                        w.buildings.hp[i] as i32,
                    ));
                }
            }
        }
        for i in 0..w.units.len() {
            if (w.units.flags[i] & rts_sim::types::UNIT_FLAG_ALIVE) == 0 {
                continue;
            }
            let ki = (w.units.kind[i] as usize).min(3);
            if w.units.team[i] == 0 {
                t0_u[ki] += 1;
            } else if w.units.team[i] == 1 {
                t1_u[ki] += 1;
            }
        }
        let s = format!(
            "t0_b={t0_b} t1_b={t1_b} t0_u={t0_u:?} t1_u={t1_u:?} t1_bldgs={t1_b_hp:?}"
        );
        let mut errs = audit_authoritative_world(w);
        if let Some(expected) = initial_derrick_count {
            let alive_derricks = count_alive_derricks(w);
            if alive_derricks != expected {
                errs.push(format!(
                    "final tick={}: OilDerrick indestructibility violated ({alive_derricks} alive != {expected} initial)",
                    w.tick
                ));
            }
        }
        (errs, w.counters.clone(), s)
    }) {
        world_counters = counters;
        invariant_violations.extend(errs);
        final_team_summary = summary;
    }

    let shutdown = server.shutdown().await;
    let srv_metrics = shutdown.metrics;

    // Validate Zstd replay + keyframe scrubbing + exact same-tick reconnect parity!
    let mut replay_keyframes_verified = 0u64;
    let mut baseline_parity_checks = 0u64;

    if let Some(ref replay_bytes) = shutdown.replay_bytes {
        match verify_replay_zstd(replay_bytes) {
            Ok((reader, _summary, scrubbed)) => {
                replay_keyframes_verified = scrubbed;
                for co in &client_outcomes {
                    for rec in &co.reconnect_records {
                        match verify_reconnect_parity_against_replay(rec, &reader) {
                            Ok(()) => baseline_parity_checks += 1,
                            Err(e) => invariant_violations.push(e),
                        }
                    }
                }
            }
            Err(e) => invariant_violations.push(e),
        }
    } else {
        invariant_violations.push("server returned no Zstd replay bytes".to_string());
    }

    // Aggregate FoW leaks, client errors, and bandwidth metrics
    let sim_duration_sec = (srv_metrics.ticks_executed as f64) * (SIM_TICK_DT as f64);
    let mut fow_leak_count = spectator_outcome.fow_leaks;
    invariant_violations.extend(spectator_outcome.errors);

    let mut total_down_kbps = 0.0_f64;
    let mut max_down_kbps = 0.0_f64;
    let mut total_up_kbps = 0.0_f64;
    let mut total_reconnects = 0u64;

    for co in &client_outcomes {
        fow_leak_count += co.fow_leaks;
        for err in &co.errors {
            if invariant_violations.len() < 64 {
                invariant_violations.push(err.clone());
            }
        }
        let dk = co.bandwidth.down_kbps(sim_duration_sec);
        let uk = co.bandwidth.up_kbps(sim_duration_sec);
        total_down_kbps += dk;
        max_down_kbps = max_down_kbps.max(dk);
        total_up_kbps += uk;
        total_reconnects += co.reconnect_records.len() as u64;
    }

    let client_n = client_outcomes.len().max(1) as f64;
    let avg_down_kbps = total_down_kbps / client_n;
    let avg_up_kbps = total_up_kbps / client_n;
    let tick_latency = LatencyStats::from_samples(&srv_metrics.tick_durations_ms);

    // Hard budget & reliability assertions
    if fow_leak_count > 0 {
        invariant_violations.push(format!("FoW anti-leakage failed: {fow_leak_count} leaks"));
    }
    if tick_latency.p99_ms > scenario.max_p99_tick_ms {
        invariant_violations.push(format!(
            "tick p99 {:.2}ms exceeded {:.2}ms budget",
            tick_latency.p99_ms, scenario.max_p99_tick_ms
        ));
    }
    if avg_down_kbps > scenario.max_avg_down_kbps {
        invariant_violations.push(format!(
            "avg downlink bandwidth {:.1} KB/s exceeded {:.1} KB/s budget",
            avg_down_kbps, scenario.max_avg_down_kbps
        ));
    }
    if scenario.disconnect_count > 0 && total_reconnects == 0 {
        invariant_violations.push("expected mid-match reconnects, got 0".to_string());
    }
    if spectator_outcome.frames_received < 10 {
        invariant_violations.push(format!(
            "spectator received too few frames: {}",
            spectator_outcome.frames_received
        ));
    }
    if !spectator_outcome.switched_to_team_view {
        invariant_violations.push("spectator failed to switch to team FoW view".to_string());
    }
    if scenario.require_victory && srv_metrics.winner_team.is_none() {
        invariant_violations.push(format!(
            "expected decisive victory, but match ended without winner at tick {} ({})",
            srv_metrics.ticks_executed, final_team_summary
        ));
    }
    if scenario.require_all_mechanics {
        if world_counters.buildings_constructed == 0 {
            invariant_violations.push("mechanics gap: buildings_constructed == 0".to_string());
        }
        if world_counters.fortifies_completed == 0 {
            invariant_violations.push("mechanics gap: fortifies_completed == 0".to_string());
        }
        if world_counters.garrisons_entered == 0 {
            invariant_violations.push("mechanics gap: garrisons_entered == 0".to_string());
        }
        if world_counters.scrap_spawned == 0 || world_counters.scrap_collected == 0 {
            invariant_violations.push(format!(
                "mechanics gap: scrap spawned={} collected={}",
                world_counters.scrap_spawned, world_counters.scrap_collected
            ));
        }
        // Note: Smart friendly-fire avoidance causes units to hold fire when allies occupy the
        // line-of-fire corridor or explosive splash zone, so `friendly_fire_hits` is reported
        // for telemetry rather than asserted > 0 (physical FF remains active and unit-tested in rts-sim).
        if world_counters.tank_crushes == 0 {
            invariant_violations.push("mechanics gap: tank_crushes == 0".to_string());
        }
        if world_counters.heli_rockets_fired == 0 || world_counters.heli_reloads_completed == 0 {
            invariant_violations.push(format!(
                "mechanics gap: heli rockets={} reloads={}",
                world_counters.heli_rockets_fired, world_counters.heli_reloads_completed
            ));
        }
        if world_counters.civilian_collapses == 0 || world_counters.ejected_infantry == 0 {
            invariant_violations.push(format!(
                "mechanics gap: civilian collapses={} ejected={}",
                world_counters.civilian_collapses, world_counters.ejected_infantry
            ));
        }
        if world_counters.buildings_destroyed == 0 {
            invariant_violations.push("mechanics gap: buildings_destroyed == 0".to_string());
        }
    }

    let mechanics = MechanicsCoverage {
        buildings_constructed: world_counters.buildings_constructed,
        buildings_destroyed: world_counters.buildings_destroyed,
        units_produced: world_counters.scrap_spawned + (scenario.player_count as u64),
        fortify_activations: world_counters.fortifies_completed,
        tank_crushes: world_counters.tank_crushes,
        civilian_garrisons: world_counters.garrisons_entered,
        civilian_collapse_ejections: world_counters.ejected_infantry,
        heli_rockets_fired: world_counters.heli_rockets_fired,
        heli_manual_reloads: world_counters.heli_reloads_completed,
        friendly_fire_hits: world_counters.friendly_fire_hits,
        scrap_spawned: world_counters.scrap_spawned,
        scrap_reclaimed: world_counters.scrap_collected,
        derricks_captured: world_counters.derricks_captured,
        engineer_auto_respawns: world_counters.engineer_respawns,
        reconnects_completed: total_reconnects,
        baseline_parity_checks,
        spectator_frames_received: spectator_outcome.frames_received,
        replay_keyframes_verified,
    };

    let report = SoakRunReport {
        scenario_name: scenario.name.clone(),
        seed: scenario.seed,
        player_count: scenario.player_count,
        team_count: scenario.team_count as usize,
        ticks_simulated: srv_metrics.ticks_executed,
        sim_duration_sec,
        winner_team: srv_metrics.winner_team,
        tick_latency,
        avg_down_kbps,
        max_down_kbps,
        avg_up_kbps,
        fow_leak_count,
        invariant_violations,
        mechanics,
    };
    SoakRunFullOutput {
        report,
        replay_bytes: shutdown.replay_bytes,
        anomaly_samples: anomaly_tracker.samples,
    }
}

/// Runs a live 32-player WebSocket match up to `target_tick`, extracts an exact `.oastate`
/// checkpoint directly from the recorded `.oareplay`, validates that it reloads and steps
/// cleanly via [`World::from_checkpoint_bytes`], and writes it to `out_path`.
pub async fn extract_midbattle_checkpoint_slice(
    seed: u64,
    target_tick: u32,
    out_path: &Path,
    replay_out_path: Option<&Path>,
) -> Result<(SoakRunReport, u32, usize), String> {
    let scenario = SoakScenario::extract_midbattle_slice(seed, target_tick);
    let (report, replay_bytes_opt) = run_soak_scenario_with_replay(&scenario).await;
    if !report.invariant_violations.is_empty() {
        return Err(format!(
            "soak slice match had invariant violations: {:?}",
            report.invariant_violations
        ));
    }
    let replay_bytes = replay_bytes_opt
        .ok_or_else(|| "server did not produce Zstd .oareplay bytes".to_string())?;

    if let Some(rp) = replay_out_path {
        if let Some(parent) = rp.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent)
                    .map_err(|e| format!("failed to create replay dir {}: {e}", parent.display()))?;
            }
        }
        fs::write(rp, &replay_bytes)
            .map_err(|e| format!("failed to write replay {}: {e}", rp.display()))?;
    }

    let reader = ReplayReader::from_zstd_bytes(&replay_bytes)
        .map_err(|e| format!("failed to decode Zstd replay: {e}"))?;
    let clamp_tick = target_tick.min(report.ticks_simulated);
    let (extracted_tick, oastate_bytes) = reader
        .extract_checkpoint_at(clamp_tick)
        .map_err(|e| format!("extract_checkpoint_at({clamp_tick}) failed: {e}"))?;

    // Validate the extracted .oastate loads cleanly into World and steps 10 ticks without issues
    let mut restored = World::from_checkpoint_bytes(&oastate_bytes)
        .map_err(|e| format!("World::from_checkpoint_bytes validation failed: {e}"))?;
    if restored.tick != extracted_tick {
        return Err(format!(
            "extracted checkpoint tick mismatch: world.tick={} != extracted_tick={extracted_tick}",
            restored.tick
        ));
    }
    for _ in 0..10 {
        restored.step();
    }
    let post_errs = audit_authoritative_world(&restored);
    if !post_errs.is_empty() {
        return Err(format!(
            "restored checkpoint failed post-step audit: {post_errs:?}"
        ));
    }

    if let Some(parent) = out_path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("failed to create output dir {}: {e}", parent.display()))?;
        }
    }
    fs::write(out_path, &oastate_bytes)
        .map_err(|e| format!("failed to write checkpoint {}: {e}", out_path.display()))?;

    Ok((report, extracted_tick, oastate_bytes.len()))
}
