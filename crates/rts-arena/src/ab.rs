//! Paired same-seed A/B evaluation (`rts-arena ab`) with paired standard error and z-score.
//!
//! Runs candidate vs baseline on identical `(mode, opponent, seed, map, size, swapped)` cases,
//! either in-process (`--a` vs `--b`) or across git revisions via saved `--baseline` JSON snapshots.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use rayon::prelude::*;
use rts_sim::types::MapId;
use serde::{Deserialize, Serialize};

use crate::policy::BotSpec;
use crate::runner::{run_single_match, EvalSuite, MatchMode, RunOptions};

/// Match mode selector for paired A/B runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AbMode {
    OneVsOne,
    TwoVsTwo,
    Both,
}

impl AbMode {
    pub fn parse(s: &str) -> Result<Self, String> {
        match s {
            "1v1" => Ok(Self::OneVsOne),
            "2v2" => Ok(Self::TwoVsTwo),
            "both" => Ok(Self::Both),
            _ => Err(format!("Unknown A/B mode '{s}'. Expected: 1v1, 2v2, both")),
        }
    }

    pub fn modes(self) -> &'static [MatchMode] {
        match self {
            Self::OneVsOne => &[MatchMode::OneVsOne],
            Self::TwoVsTwo => &[MatchMode::TwoVsTwo],
            Self::Both => &[MatchMode::OneVsOne, MatchMode::TwoVsTwo],
        }
    }
}

/// One deterministic case in a paired A/B schedule.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AbCaseKey {
    pub mode: String,
    pub opponent: String,
    pub seed: u64,
    pub map: String,
    pub map_size: u32,
    pub swapped: bool,
}

/// Saved per-case scores for one bot build, enabling cross-revision paired comparisons.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AbSnapshot {
    pub label: String,
    pub suite: String,
    pub results: Vec<AbCaseScore>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AbCaseScore {
    pub key: AbCaseKey,
    pub score: f32,
    pub won: Option<bool>,
    pub duration_sec: f32,
}

/// Paired statistics over aligned `(baseline, candidate)` scores on identical cases.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub struct PairedStats {
    pub games: usize,
    pub mean_base: f32,
    pub mean_cand: f32,
    pub delta: f32,
    pub standard_error: f32,
    pub z_score: f32,
    pub wins_delta: i32,
}

impl PairedStats {
    pub fn from_pairs(base: &[f32], cand: &[f32], wins_base: i32, wins_cand: i32) -> Self {
        let n = base.len().min(cand.len());
        if n == 0 {
            return Self::default();
        }
        let nf = n as f32;
        let mean_base = base[..n].iter().sum::<f32>() / nf;
        let mean_cand = cand[..n].iter().sum::<f32>() / nf;
        let delta = mean_cand - mean_base;
        let se = if n > 1 {
            let ss: f32 = base[..n]
                .iter()
                .zip(&cand[..n])
                .map(|(b, c)| (c - b - delta).powi(2))
                .sum();
            (ss / (nf - 1.0) / nf).sqrt()
        } else {
            0.0
        };
        let z_score = if se > 1e-6 { delta / se } else { 0.0 };
        Self {
            games: n,
            mean_base,
            mean_cand,
            delta,
            standard_error: se,
            z_score,
            wins_delta: wins_cand - wins_base,
        }
    }

    pub fn verdict(self, z_threshold: f32) -> &'static str {
        if self.games == 0 {
            "EMPTY"
        } else if self.delta > 0.0 && self.z_score >= z_threshold {
            "IMPROVED"
        } else if self.delta < 0.0 && self.z_score <= -z_threshold {
            "REGRESSED"
        } else {
            "INCONCLUSIVE"
        }
    }
}

/// Runs `spec` across every `(mode, opponent, matchup)` in parallel and returns a deterministic snapshot.
pub fn run_snapshot(
    spec: &BotSpec,
    opponents: &[BotSpec],
    ab_mode: AbMode,
    suite: EvalSuite,
    base_opts: &RunOptions,
) -> AbSnapshot {
    let matchups = suite.matchups();
    let mut jobs: Vec<(MatchMode, usize, u64, MapId, u32, bool)> =
        Vec::with_capacity(ab_mode.modes().len() * opponents.len() * matchups.len());
    for &mode in ab_mode.modes() {
        for opp_idx in 0..opponents.len() {
            for &(seed, map, map_size, swapped) in &matchups {
                jobs.push((mode, opp_idx, seed, map, map_size, swapped));
            }
        }
    }

    let results: Vec<AbCaseScore> = jobs
        .par_iter()
        .map(|&(mode, opp_idx, seed, map, map_size, swapped)| {
            let mut opts = base_opts.clone();
            opts.mode = mode;
            opts.suite = suite;
            let opp = &opponents[opp_idx];
            let rep = run_single_match(spec, opp, seed, map, map_size, swapped, &opts);
            AbCaseScore {
                key: AbCaseKey {
                    mode: mode.label().to_string(),
                    opponent: opp.label(),
                    seed,
                    map: map.id().to_string(),
                    map_size,
                    swapped,
                },
                score: rep.score_a,
                won: rep.side_a_won,
                duration_sec: rep.duration_sec,
            }
        })
        .collect();

    AbSnapshot {
        label: spec.label(),
        suite: suite.label(),
        results,
    }
}

pub fn save_snapshot(path: &Path, snap: &AbSnapshot) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("Failed to create {}: {e}", parent.display()))?;
        }
    }
    let json = serde_json::to_string_pretty(snap).map_err(|e| format!("Serialize error: {e}"))?;
    fs::write(path, json).map_err(|e| format!("Failed to write {}: {e}", path.display()))
}

pub fn load_snapshot(path: &Path) -> Result<AbSnapshot, String> {
    let raw = fs::read_to_string(path)
        .map_err(|e| format!("Failed to read baseline {}: {e}", path.display()))?;
    serde_json::from_str(&raw).map_err(|e| format!("Invalid baseline {}: {e}", path.display()))
}

/// Compares `cand` against `base` on identical matched cases and prints a concise paired report.
pub fn compare_and_print(base: &AbSnapshot, cand: &AbSnapshot, z_threshold: f32) -> PairedStats {
    let mut base_map: BTreeMap<(String, String, u64, String, u32, bool), &AbCaseScore> =
        BTreeMap::new();
    for r in &base.results {
        let k = &r.key;
        base_map.insert(
            (
                k.mode.clone(),
                k.opponent.clone(),
                k.seed,
                k.map.clone(),
                k.map_size,
                k.swapped,
            ),
            r,
        );
    }

    let mut all_b = Vec::new();
    let mut all_c = Vec::new();
    let mut wb_all = 0i32;
    let mut wc_all = 0i32;

    let mut by_mode: BTreeMap<String, (Vec<f32>, Vec<f32>, i32, i32)> = BTreeMap::new();
    let mut by_opp: BTreeMap<(String, String), (Vec<f32>, Vec<f32>, i32, i32)> = BTreeMap::new();

    for c in &cand.results {
        let k = &c.key;
        let lookup = (
            k.mode.clone(),
            k.opponent.clone(),
            k.seed,
            k.map.clone(),
            k.map_size,
            k.swapped,
        );
        let Some(b) = base_map.get(&lookup) else {
            continue;
        };
        let bw = i32::from(b.won == Some(true));
        let cw = i32::from(c.won == Some(true));
        all_b.push(b.score);
        all_c.push(c.score);
        wb_all += bw;
        wc_all += cw;

        let me = by_mode.entry(k.mode.clone()).or_default();
        me.0.push(b.score);
        me.1.push(c.score);
        me.2 += bw;
        me.3 += cw;

        let oe = by_opp
            .entry((k.mode.clone(), k.opponent.clone()))
            .or_default();
        oe.0.push(b.score);
        oe.1.push(c.score);
        oe.2 += bw;
        oe.3 += cw;
    }

    let overall = PairedStats::from_pairs(&all_b, &all_c, wb_all, wc_all);
    println!("================================================================================");
    println!(
        "PAIRED A/B: {} (cand) vs {} (base) | suite={} paired_games={}",
        cand.label, base.label, cand.suite, overall.games
    );
    println!("--------------------------------------------------------------------------------");
    println!(
        "OVERALL: {:5.1}% -> {:5.1}% ({:+5.1}% +/- {:4.1}%, z={:+.2}, wins {:+})  [{}]",
        overall.mean_base * 100.0,
        overall.mean_cand * 100.0,
        overall.delta * 100.0,
        overall.standard_error * 100.0,
        overall.z_score,
        overall.wins_delta,
        overall.verdict(z_threshold)
    );
    if by_mode.len() > 1 {
        for (mode, (vb, vc, wb, wc)) in &by_mode {
            let st = PairedStats::from_pairs(vb, vc, *wb, *wc);
            println!(
                "  Mode {:4} ({:3}g): {:5.1}% -> {:5.1}% ({:+5.1}% +/- {:4.1}%, z={:+.2}, wins {:+})",
                mode,
                st.games,
                st.mean_base * 100.0,
                st.mean_cand * 100.0,
                st.delta * 100.0,
                st.standard_error * 100.0,
                st.z_score,
                st.wins_delta
            );
        }
    }
    println!("--------------------------------------------------------------------------------");
    for ((mode, opp), (vb, vc, wb, wc)) in &by_opp {
        let st = PairedStats::from_pairs(vb, vc, *wb, *wc);
        println!(
            "  {:4} vs {:14} ({:3}g): {:5.1}% -> {:5.1}% ({:+5.1}% +/- {:4.1}%, z={:+.2}, wins {:+})",
            mode,
            opp,
            st.games,
            st.mean_base * 100.0,
            st.mean_cand * 100.0,
            st.delta * 100.0,
            st.standard_error * 100.0,
            st.z_score,
            st.wins_delta
        );
    }
    println!("================================================================================");
    overall
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paired_stats_compute_exact_delta_se_and_verdict() {
        let base = [0.0, 0.0, 1.0, 0.0, 0.5, 0.0];
        let cand = [1.0, 1.0, 1.0, 1.0, 0.5, 1.0];
        let st = PairedStats::from_pairs(&base, &cand, 1, 5);
        assert_eq!(st.games, 6);
        assert!((st.delta - 4.0 / 6.0).abs() < 1e-5);
        assert!(st.z_score > 2.5);
        assert_eq!(st.verdict(1.25), "IMPROVED");

        let reg = PairedStats::from_pairs(&cand, &base, 5, 1);
        assert_eq!(reg.verdict(1.25), "REGRESSED");

        let flat = PairedStats::from_pairs(&[0.0, 1.0, 0.0, 1.0], &[1.0, 0.0, 0.0, 1.0], 2, 2);
        assert_eq!(flat.verdict(1.25), "INCONCLUSIVE");
    }
}
