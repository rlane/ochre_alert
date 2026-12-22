//! Automatic "Worst-Moment Mining" for Playtest Loop v2.
//!
//! Continuously scores ticks during live 32-player WebSocket soak matches (`16v16`
//! and 4-team `8v8v8v8`), locates the exact world hotspot `(x, z)` of the ugliest
//! congestion/overlap/combat cluster, extracts the top-N `.oastate` checkpoints
//! directly from `.oareplay` streams, and emits `manifest.json` for `@playtester`.

use std::fs;
use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use rts_server::ReplayReader;
use rts_sim::types::{UnitKind, UNIT_FLAG_ALIVE, UNIT_FLAG_GARRISONED, UNIT_FLAG_SHOOTING};
use rts_sim::{PathingTelemetry, World};
use serde::{Deserialize, Serialize};

use crate::runner::{run_soak_scenario_full, SoakScenario};
use crate::verify::audit_authoritative_world;

/// World coordinate hotspot for camera framing in playtest slices.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct HotspotCoord {
    pub x: f32,
    pub z: f32,
}

/// Snapshot of pathing, footprint, combat density, and tick timing metrics at a mined tick.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AnomalyMetrics {
    pub unit_count: usize,
    pub moving_count: usize,
    pub stuck_moving_count: usize,
    pub heading_jitter_count: usize,
    pub ground_overlap_pairs: usize,
    pub severe_ground_overlap_pairs: usize,
    pub air_overlap_pairs: usize,
    pub severe_air_overlap_pairs: usize,
    pub worst_overlap_ratio: f32,
    pub footprint_terrain_violations: u32,
    pub footprint_building_violations: u32,
    pub avg_path_tortuosity: f32,
    pub angular_thrash_events: u32,
    pub stutter_ticks: u32,
    pub chokepoint_crossings: u32,
    pub peak_combat_unit_density: u32,
    pub hotspot_teams_present: u32,
    pub tick_ms: f64,
}

/// One scored tick sampled during a live 32-player soak match.
#[derive(Debug, Clone)]
pub struct AnomalySample {
    pub tick: u32,
    pub anomaly_score: f64,
    pub reason: String,
    pub hotspot: HotspotCoord,
    pub metrics: AnomalyMetrics,
}

/// Single entry written to `<out_dir>/manifest.json`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MinedSliceEntry {
    pub rank: usize,
    pub filename: String,
    pub path: String,
    pub match_name: String,
    pub seed: u64,
    pub team_count: usize,
    pub tick: u32,
    pub anomaly_score: f64,
    pub reason: String,
    pub hotspot: HotspotCoord,
    pub metrics: AnomalyMetrics,
}

/// Top-level manifest written to `<out_dir>/manifest.json`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorstMomentsManifest {
    pub schema_version: u32,
    pub generated_at_unix_sec: u64,
    pub matches_mined: Vec<String>,
    pub slices: Vec<MinedSliceEntry>,
}

/// Stateful incremental tracker for delta motion counters across samples within a match.
#[derive(Debug, Default)]
pub struct AnomalyTracker {
    prev_thrash: u32,
    prev_stutter: u32,
    pub samples: Vec<AnomalySample>,
}

impl AnomalyTracker {
    pub fn sample_world(&mut self, world: &World, latest_tick_ms: f64) {
        let tel = world.compute_pathing_telemetry();
        let delta_thrash = tel.angular_thrash_events.saturating_sub(self.prev_thrash);
        let delta_stutter = tel.stutter_ticks.saturating_sub(self.prev_stutter);
        self.prev_thrash = tel.angular_thrash_events;
        self.prev_stutter = tel.stutter_ticks;

        // Avoid sampling trivial early opening frames before armies collide
        if world.tick < 600 || tel.unit_count < 36 {
            return;
        }
        // Avoid duplicating the exact same tick
        if self.samples.last().is_some_and(|s| s.tick == world.tick) {
            return;
        }

        let sample = score_world_anomaly(world, &tel, delta_thrash, delta_stutter, latest_tick_ms);
        self.samples.push(sample);
    }
}

/// Scores a single authoritative `World` snapshot and pinpoints its worst hotspot `(x, z)`.
pub fn score_world_anomaly(
    world: &World,
    tel: &PathingTelemetry,
    delta_thrash: u32,
    delta_stutter: u32,
    tick_ms: f64,
) -> AnomalySample {
    let (hotspot, peak_density, hotspot_teams) = find_hotspot(world);

    let severe_ov = (tel.severe_ground_overlap_pairs + tel.severe_air_overlap_pairs) as f64;
    let mild_ov = (tel.ground_overlap_pairs + tel.air_overlap_pairs) as f64;
    let fp_viol = (tel.footprint_terrain_violations + tel.footprint_building_violations) as f64;
    let tort_excess = (tel.avg_path_tortuosity - 1.0).max(0.0) as f64;

    let anomaly_score = severe_ov * 140.0
        + fp_viol * 120.0
        + mild_ov * 14.0
        + (tel.stuck_moving_count as f64) * 20.0
        + (delta_thrash as f64) * 8.0
        + (delta_stutter as f64) * 0.35
        + tort_excess * 18.0
        + (peak_density as f64) * 5.0
        + (hotspot_teams.saturating_sub(1) as f64) * 18.0
        + tick_ms.min(60.0) * 1.5;

    let mut reasons = Vec::new();
    if severe_ov > 0.0 {
        reasons.push(format!(
            "severe_overlaps={} (ratio={:.2})",
            tel.severe_ground_overlap_pairs + tel.severe_air_overlap_pairs,
            tel.worst_overlap_ratio
        ));
    }
    if fp_viol > 0.0 {
        reasons.push(format!(
            "footprint_viol=terrain:{}/bldg:{}",
            tel.footprint_terrain_violations, tel.footprint_building_violations
        ));
    }
    if tel.stuck_moving_count > 0 {
        reasons.push(format!(
            "stuck={}/{}",
            tel.stuck_moving_count, tel.moving_count
        ));
    }
    if delta_thrash > 0 {
        reasons.push(format!("thrash=+{delta_thrash}"));
    }
    if hotspot_teams >= 2 {
        reasons.push(format!(
            "{hotspot_teams}-team clash (density={peak_density})"
        ));
    } else {
        reasons.push(format!("high-density cluster (density={peak_density})"));
    }
    if tick_ms >= 4.0 {
        reasons.push(format!("tick={tick_ms:.1}ms"));
    }

    let metrics = AnomalyMetrics {
        unit_count: tel.unit_count,
        moving_count: tel.moving_count,
        stuck_moving_count: tel.stuck_moving_count,
        heading_jitter_count: tel.heading_jitter_count,
        ground_overlap_pairs: tel.ground_overlap_pairs,
        severe_ground_overlap_pairs: tel.severe_ground_overlap_pairs,
        air_overlap_pairs: tel.air_overlap_pairs,
        severe_air_overlap_pairs: tel.severe_air_overlap_pairs,
        worst_overlap_ratio: tel.worst_overlap_ratio,
        footprint_terrain_violations: tel.footprint_terrain_violations,
        footprint_building_violations: tel.footprint_building_violations,
        avg_path_tortuosity: tel.avg_path_tortuosity,
        angular_thrash_events: delta_thrash,
        stutter_ticks: delta_stutter,
        chokepoint_crossings: tel.chokepoint_crossings,
        peak_combat_unit_density: peak_density,
        hotspot_teams_present: hotspot_teams,
        tick_ms,
    };

    AnomalySample {
        tick: world.tick,
        anomaly_score,
        reason: reasons.join(", "),
        hotspot,
        metrics,
    }
}

/// Finds the `(x, z)` hotspot of the densest multi-team combat / congestion / footprint-violation cluster.
fn find_hotspot(world: &World) -> (HotspotCoord, u32, u32) {
    let cell_size = 18.0_f32;
    let gw = ((world.terrain.width as f32) / cell_size).ceil().max(1.0) as usize;
    let gh = ((world.terrain.height as f32) / cell_size).ceil().max(1.0) as usize;
    let n_cells = gw * gh;

    let mut counts = vec![0u32; n_cells];
    let mut weights = vec![0.0_f32; n_cells];
    let mut sum_x = vec![0.0_f32; n_cells];
    let mut sum_z = vec![0.0_f32; n_cells];
    let mut team_masks = vec![0u32; n_cells];

    let u = &world.units;
    for i in 0..u.len() {
        let flags = u.flags[i];
        if (flags & UNIT_FLAG_ALIVE) == 0 || (flags & UNIT_FLAG_GARRISONED) != 0 {
            continue;
        }
        let x = u.pos_x[i];
        let z = u.pos_z[i];
        let cx = ((x / cell_size).floor() as isize).clamp(0, gw as isize - 1) as usize;
        let cz = ((z / cell_size).floor() as isize).clamp(0, gh as isize - 1) as usize;
        let idx = cz * gw + cx;

        let kind = UnitKind::from_u8(u.kind[i]).unwrap_or(UnitKind::Infantry);
        let mut w = match kind {
            UnitKind::Tank => 2.2,
            UnitKind::Helicopter => 2.0,
            UnitKind::Infantry => 1.2,
            UnitKind::Engineer => 0.7,
        };
        if (flags & UNIT_FLAG_SHOOTING) != 0 {
            w += 2.5;
        }
        // Strongly prioritize any cell containing an actual footprint legality violation
        if !kind.is_air() && !world.terrain.is_unit_footprint_passable(kind, x, z, 0.0) {
            w += 25.0;
        }

        counts[idx] += 1;
        weights[idx] += w;
        sum_x[idx] += x;
        sum_z[idx] += z;
        let t = u.team[i];
        if t < 32 {
            team_masks[idx] |= 1u32 << t;
        }
    }

    let mut best_idx = 0usize;
    let mut best_score = -1.0_f32;
    for idx in 0..n_cells {
        if counts[idx] == 0 {
            continue;
        }
        let teams = team_masks[idx].count_ones();
        // Multi-team combat clusters get a strong bonus over peaceful base staging
        let team_mult = match teams {
            0 | 1 => 1.0,
            2 => 2.6,
            3 => 3.5,
            _ => 4.2,
        };
        let s = weights[idx] * team_mult;
        if s > best_score {
            best_score = s;
            best_idx = idx;
        }
    }

    if counts[best_idx] == 0 {
        return (
            HotspotCoord {
                x: world.terrain.width as f32 * 0.5,
                z: world.terrain.height as f32 * 0.5,
            },
            0,
            0,
        );
    }

    let c = counts[best_idx] as f32;
    (
        HotspotCoord {
            x: (sum_x[best_idx] / c).clamp(8.0, world.terrain.width as f32 - 8.0),
            z: (sum_z[best_idx] / c).clamp(8.0, world.terrain.height as f32 - 8.0),
        },
        counts[best_idx],
        team_masks[best_idx].count_ones(),
    )
}

/// Candidate mined sample tagged with its source match index.
#[derive(Debug, Clone)]
pub struct MatchCandidate {
    pub match_idx: usize,
    pub sample: AnomalySample,
}

/// Selects the top `top_n` highest-scoring moments while guaranteeing match diversity
/// (at least 1 from each match when `top_n >= match_count`) and temporal separation
/// (`>= min_tick_gap` ticks between slices from the same match).
pub fn select_diverse_top_samples(
    per_match_samples: &[Vec<AnomalySample>],
    top_n: usize,
    min_tick_gap: u32,
) -> Vec<MatchCandidate> {
    if top_n == 0 {
        return Vec::new();
    }

    let mut chosen: Vec<MatchCandidate> = Vec::with_capacity(top_n);

    // 1. Guarantee representation of every match (e.g., both 16v16 and 8v8v8v8 4-team chaos!)
    for (match_idx, samples) in per_match_samples.iter().enumerate() {
        if chosen.len() >= top_n {
            break;
        }
        if let Some(best) = samples
            .iter()
            .max_by(|a, b| a.anomaly_score.total_cmp(&b.anomaly_score))
        {
            chosen.push(MatchCandidate {
                match_idx,
                sample: best.clone(),
            });
        }
    }

    // 2. Fill remaining slots with highest-scoring globally separated ticks
    let mut pool: Vec<MatchCandidate> = Vec::new();
    for (match_idx, samples) in per_match_samples.iter().enumerate() {
        for s in samples {
            pool.push(MatchCandidate {
                match_idx,
                sample: s.clone(),
            });
        }
    }
    pool.sort_by(|a, b| b.sample.anomaly_score.total_cmp(&a.sample.anomaly_score));

    for cand in pool {
        if chosen.len() >= top_n {
            break;
        }
        let too_close = chosen.iter().any(|c| {
            c.match_idx == cand.match_idx && c.sample.tick.abs_diff(cand.sample.tick) < min_tick_gap
        });
        if !too_close {
            chosen.push(cand);
        }
    }

    chosen.sort_by(|a, b| b.sample.anomaly_score.total_cmp(&a.sample.anomaly_score));
    chosen.truncate(top_n);
    chosen
}

/// Runs live 32-player `16v16` + 4-team `8v8v8v8` WebSocket matches, mines the top `top_n`
/// ugliest/highest-stress ticks, extracts verified `.oastate` checkpoints directly from the
/// recorded `.oareplay` streams, and writes `<out_dir>/manifest.json`.
pub async fn mine_worst_moments(
    out_dir: &Path,
    top_n: usize,
) -> Result<WorstMomentsManifest, String> {
    let top_n = top_n.clamp(1, 10);
    fs::create_dir_all(out_dir)
        .map_err(|e| format!("failed to create out_dir {}: {e}", out_dir.display()))?;

    // Run one 32p 16v16 match AND one 32p 4-team 8v8v8v8 match with fast 7ms tick cadence
    let mut s_16v16 = SoakScenario::match_16v16("mine-32p-16v16-seed42", 42, 3600);
    s_16v16.tick_interval = Duration::from_millis(7);
    s_16v16.disconnect_count = 4;
    s_16v16.offline_hold = Duration::from_millis(700);
    s_16v16.require_all_mechanics = false;

    let mut s_8v8 = SoakScenario::match_8v8v8v8("mine-32p-8v8v8v8-seed77", 77, 3600);
    s_8v8.tick_interval = Duration::from_millis(7);
    s_8v8.disconnect_count = 4;
    s_8v8.offline_hold = Duration::from_millis(700);
    s_8v8.require_all_mechanics = false;

    let scenarios = vec![s_16v16, s_8v8];
    let mut match_replays: Vec<(SoakScenario, Vec<u8>)> = Vec::with_capacity(scenarios.len());
    let mut per_match_samples: Vec<Vec<AnomalySample>> = Vec::with_capacity(scenarios.len());
    let mut matches_mined: Vec<String> = Vec::with_capacity(scenarios.len());

    for sc in scenarios {
        println!(
            "Mining live 32-player match '{}' (seed={}, {} teams, {} ticks)...",
            sc.name, sc.seed, sc.team_count, sc.tick_limit
        );
        let run = run_soak_scenario_full(&sc).await;
        print!("{}", run.report);
        if run.report.fow_leak_count > 0 {
            return Err(format!(
                "match '{}' had {} FoW leaks",
                sc.name, run.report.fow_leak_count
            ));
        }
        if !run.report.invariant_violations.is_empty() {
            return Err(format!(
                "match '{}' had invariant violations: {:?}",
                sc.name, run.report.invariant_violations
            ));
        }
        let replay_bytes = run
            .replay_bytes
            .ok_or_else(|| format!("match '{}' produced no replay bytes", sc.name))?;
        matches_mined.push(sc.name.clone());
        match_replays.push((sc, replay_bytes));
        per_match_samples.push(run.anomaly_samples);
    }

    let selected = select_diverse_top_samples(&per_match_samples, top_n, 400);
    if selected.is_empty() {
        return Err("no anomaly samples collected during mining matches".to_string());
    }

    // Decode ReplayReaders once per match
    let mut readers: Vec<ReplayReader> = Vec::with_capacity(match_replays.len());
    for (sc, bytes) in &match_replays {
        let reader = ReplayReader::from_zstd_bytes(bytes)
            .map_err(|e| format!("failed to decode replay for '{}': {e}", sc.name))?;
        readers.push(reader);
    }

    let mut slices: Vec<MinedSliceEntry> = Vec::with_capacity(selected.len());
    for (i, cand) in selected.into_iter().enumerate() {
        let rank = i + 1;
        let (sc, _) = &match_replays[cand.match_idx];
        let reader = &readers[cand.match_idx];

        let (actual_tick, oastate_bytes) =
            reader
                .extract_checkpoint_at(cand.sample.tick)
                .map_err(|e| {
                    format!(
                        "extract_checkpoint_at({}) failed for '{}': {e}",
                        cand.sample.tick, sc.name
                    )
                })?;

        // Verify the extracted .oastate loads cleanly & steps 5 ticks with zero violations
        let mut restored = World::from_checkpoint_bytes(&oastate_bytes)
            .map_err(|e| format!("checkpoint validation failed for rank {rank}: {e}"))?;
        for _ in 0..5 {
            restored.step();
        }
        let errs = audit_authoritative_world(&restored);
        if !errs.is_empty() {
            return Err(format!(
                "mined slice rank {rank} failed post-step audit: {errs:?}"
            ));
        }

        let mode_tag = if sc.team_count == 4 {
            "8v8v8v8"
        } else {
            "16v16"
        };
        let filename = format!(
            "worst_{rank}_{mode_tag}_seed{}_t{actual_tick}.oastate",
            sc.seed
        );
        let full_path = out_dir.join(&filename);
        fs::write(&full_path, &oastate_bytes)
            .map_err(|e| format!("failed to write {}: {e}", full_path.display()))?;

        slices.push(MinedSliceEntry {
            rank,
            filename,
            path: full_path.to_string_lossy().into_owned(),
            match_name: sc.name.clone(),
            seed: sc.seed,
            team_count: sc.team_count as usize,
            tick: actual_tick,
            anomaly_score: (cand.sample.anomaly_score * 100.0).round() / 100.0,
            reason: cand.sample.reason,
            hotspot: cand.sample.hotspot,
            metrics: cand.sample.metrics,
        });
    }

    let now_sec = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());

    let manifest = WorstMomentsManifest {
        schema_version: 1,
        generated_at_unix_sec: now_sec,
        matches_mined,
        slices,
    };

    let manifest_path = out_dir.join("manifest.json");
    let json = serde_json::to_string_pretty(&manifest)
        .map_err(|e| format!("failed to serialize manifest.json: {e}"))?;
    fs::write(&manifest_path, json)
        .map_err(|e| format!("failed to write {}: {e}", manifest_path.display()))?;

    Ok(manifest)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dummy_sample(tick: u32, score: f64) -> AnomalySample {
        AnomalySample {
            tick,
            anomaly_score: score,
            reason: format!("test score {score}"),
            hotspot: HotspotCoord { x: 128.0, z: 128.0 },
            metrics: AnomalyMetrics {
                unit_count: 100,
                moving_count: 60,
                stuck_moving_count: 1,
                heading_jitter_count: 0,
                ground_overlap_pairs: 2,
                severe_ground_overlap_pairs: 0,
                air_overlap_pairs: 0,
                severe_air_overlap_pairs: 0,
                worst_overlap_ratio: 0.85,
                footprint_terrain_violations: 0,
                footprint_building_violations: 0,
                avg_path_tortuosity: 1.15,
                angular_thrash_events: 1,
                stutter_ticks: 4,
                chokepoint_crossings: 2,
                peak_combat_unit_density: 12,
                hotspot_teams_present: 2,
                tick_ms: 2.5,
            },
        }
    }

    #[test]
    fn diverse_selector_covers_both_matches_and_enforces_tick_gap() {
        let m0 = vec![
            dummy_sample(1000, 90.0),
            dummy_sample(1050, 88.0), // too close to 1000
            dummy_sample(2200, 75.0),
        ];
        let m1 = vec![dummy_sample(1500, 60.0), dummy_sample(2800, 50.0)];

        let picked = select_diverse_top_samples(&[m0, m1], 3, 400);
        assert_eq!(picked.len(), 3);
        // Must include m0@1000, m0@2200, and m1@1500 (skipping m0@1050 due to gap < 400)
        assert!(picked
            .iter()
            .any(|c| c.match_idx == 0 && c.sample.tick == 1000));
        assert!(picked
            .iter()
            .any(|c| c.match_idx == 0 && c.sample.tick == 2200));
        assert!(picked
            .iter()
            .any(|c| c.match_idx == 1 && c.sample.tick == 1500));
    }

    #[test]
    fn score_world_anomaly_pinpoints_multi_team_hotspot() {
        let world = World::new_scenario("strategic_zoom_32p").expect("scenario exists");
        let tel = world.compute_pathing_telemetry();
        let sample = score_world_anomaly(&world, &tel, 0, 0, 1.5);
        assert!(sample.anomaly_score > 0.0);
        assert!(sample.hotspot.x > 0.0 && sample.hotspot.x < world.terrain.width as f32);
        assert!(sample.hotspot.z > 0.0 && sample.hotspot.z < world.terrain.height as f32);
        assert!(sample.metrics.peak_combat_unit_density > 0);
    }
}
