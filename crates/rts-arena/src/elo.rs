//! Round-robin league runner and Bradley-Terry / iterative Elo rating computation.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::policy::BotSpec;
use crate::runner::{evaluate_head_to_head, RunOptions};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PairwiseRecord {
    pub a: String,
    pub b: String,
    pub games: usize,
    pub wins_a: usize,
    pub wins_b: usize,
    pub timeouts: usize,
    pub mean_score_a: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LeagueResult {
    pub mode: String,
    pub suite: String,
    pub ratings: BTreeMap<String, f32>,
    pub pairwise: Vec<PairwiseRecord>,
}

/// Runs a full round-robin league across `entrants` and computes anchored Elo ratings
/// (`baseline_v0` anchored at `1000.0` if present, else mean = `1000.0`).
pub fn run_league(entrants: &[BotSpec], opts: &RunOptions) -> LeagueResult {
    let names: Vec<String> = entrants.iter().map(|e| e.label()).collect();
    let n = entrants.len();
    let mut pairwise = Vec::new();

    for i in 0..n {
        for j in (i + 1)..n {
            let summary = evaluate_head_to_head(&entrants[i], &entrants[j], opts);
            println!(
                "  [League] {:16} vs {:16} => Score A={:5.1}% (W={} L={} TO={} | Elo {:+.1})",
                names[i],
                names[j],
                summary.mean_score_a * 100.0,
                summary.wins_a,
                summary.wins_b,
                summary.timeouts,
                summary.elo_delta_a
            );
            pairwise.push(PairwiseRecord {
                a: names[i].clone(),
                b: names[j].clone(),
                games: summary.games,
                wins_a: summary.wins_a,
                wins_b: summary.wins_b,
                timeouts: summary.timeouts,
                mean_score_a: summary.mean_score_a,
            });
        }
    }

    // Iterative Elo / Bradley-Terry MLE fit
    let mut ratings_vec = vec![1000.0_f64; n];
    for _iter in 0..200 {
        for rec in &pairwise {
            let ia = names.iter().position(|x| x == &rec.a).unwrap();
            let ib = names.iter().position(|x| x == &rec.b).unwrap();
            let ra = ratings_vec[ia];
            let rb = ratings_vec[ib];
            let expected_a = 1.0 / (1.0 + 10.0_f64.powf((rb - ra) / 400.0));
            let actual_a = rec.mean_score_a as f64;
            let k = 16.0;
            let delta = k * (actual_a - expected_a);
            ratings_vec[ia] += delta;
            ratings_vec[ib] -= delta;
        }
    }

    // Anchor baseline_v0 at 1000.0 if present, otherwise center mean at 1000.0
    let shift = if let Some(bi) = names.iter().position(|x| x == "baseline_v0") {
        1000.0 - ratings_vec[bi]
    } else {
        1000.0 - (ratings_vec.iter().sum::<f64>() / n.max(1) as f64)
    };
    for r in &mut ratings_vec {
        *r += shift;
    }

    let mut ratings = BTreeMap::new();
    for (name, r) in names.iter().zip(ratings_vec.iter()) {
        ratings.insert(name.clone(), *r as f32);
    }

    let mut sorted: Vec<(String, f32)> = ratings.iter().map(|(k, &v)| (k.clone(), v)).collect();
    sorted.sort_by(|a, b| b.1.total_cmp(&a.1));

    println!("================================================================================");
    println!("LEAGUE ELO STANDINGS (mode={} suite={}):", opts.mode.label(), opts.suite.label());
    for (rank, (name, elo)) in sorted.iter().enumerate() {
        println!("  #{:<2} {:22} Elo: {:7.1}", rank + 1, name, elo);
    }
    println!("================================================================================");

    LeagueResult {
        mode: opts.mode.label().to_string(),
        suite: opts.suite.label().to_string(),
        ratings,
        pairwise,
    }
}
