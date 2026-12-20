//! Automated `(1 + lambda)` evolutionary hill-climber for `BotGenome` tuning.
//!
//! Evaluates mutated candidate genomes against a diverse opponent pool (current champion +
//! `BaselineV0` + archetypes) on mirrored multi-biome suites, then validates any winner
//! on the strictly disjoint `EvalSuite::Val` held-out seeds to prevent overfitting.

use std::fs;
use std::path::Path;

use rts_ai::BotGenome;

use crate::policy::BotSpec;
use crate::runner::{evaluate_head_to_head, EvalSuite, RunOptions};

pub struct TuneConfig {
    pub generations: usize,
    pub children_per_gen: usize,
    pub mutation_scale: f32,
    pub seed: u64,
    pub out_path: String,
    pub run_opts: RunOptions,
}

type PoolEvalDetails = Vec<(String, f32, usize, usize)>;
type GenCandidate = (BotGenome, f32, f32, PoolEvalDetails);

/// Evaluates `candidate` against every opponent in `pool` and returns `(avg_score, min_score, details)`.
fn score_against_pool(
    candidate: &BotSpec,
    pool: &[BotSpec],
    opts: &RunOptions,
) -> (f32, f32, PoolEvalDetails) {
    let mut sum = 0.0_f32;
    let mut min_s = 1.0_f32;
    let mut details = Vec::new();
    for opp in pool {
        let res = evaluate_head_to_head(candidate, opp, opts);
        sum += res.mean_score_a;
        min_s = min_s.min(res.mean_score_a);
        details.push((opp.label(), res.mean_score_a, res.wins_a, res.wins_b));
    }
    let avg = sum / pool.len().max(1) as f32;
    (avg, min_s, details)
}

pub fn run_genome_hillclimb(
    initial: BotGenome,
    opponents: &[BotSpec],
    cfg: &TuneConfig,
) -> BotGenome {
    let mut best = initial;
    let best_spec = BotSpec::Genome(best.clone());
    let (mut best_avg, mut best_min, base_det) =
        score_against_pool(&best_spec, opponents, &cfg.run_opts);

    println!("================================================================================");
    println!(
        "GENOME HILL-CLIMB START: base='{}' avg={:5.1}% min={:5.1}% | gens={} pop={} mode={} suite={}",
        best.name,
        best_avg * 100.0,
        best_min * 100.0,
        cfg.generations,
        cfg.children_per_gen,
        cfg.run_opts.mode.label(),
        cfg.run_opts.suite.label()
    );
    for (o, s, wa, wb) in &base_det {
        println!("    vs {:18}: {:5.1}% (W={} L={})", o, s * 100.0, wa, wb);
    }

    let mut scale = cfg.mutation_scale;
    for gen in 1..=cfg.generations {
        let mut gen_best: Option<GenCandidate> = None;

        for c in 0..cfg.children_per_gen {
            let mseed = cfg
                .seed
                .wrapping_add((gen as u64) * 1009)
                .wrapping_add((c as u64) * 97);
            let child = best.mutated(mseed, scale, format!("{}_g{}_c{}", best.name, gen, c));
            let cspec = BotSpec::Genome(child.clone());
            // Also include current `best` in head-to-head check so child must beat parent too!
            let mut full_pool = opponents.to_vec();
            full_pool.push(BotSpec::Genome(best.clone()));

            let (avg, min_s, det) = score_against_pool(&cspec, &full_pool, &cfg.run_opts);
            let parent_score = det.last().map_or(0.5, |d| d.1);
            // Composite objective: pool avg + 0.25 * min_score + 0.35 * head_to_head_vs_parent
            let obj = avg * 0.55 + min_s * 0.15 + parent_score * 0.30;
            println!(
                "  [Gen {gen} Child {c}] obj={:5.1}% avg={:5.1}% min={:5.1}% vs_parent={:5.1}%",
                obj * 100.0,
                avg * 100.0,
                min_s * 100.0,
                parent_score * 100.0
            );

            // Must beat parent (> 52%) AND not collapse on any opponent
            let pool_only_avg = det[..opponents.len()]
                .iter()
                .map(|d| d.1)
                .sum::<f32>()
                / opponents.len().max(1) as f32;
            if parent_score >= 0.53 && pool_only_avg >= best_avg - 0.01 {
                let better = gen_best.as_ref().is_none_or(|gb| obj > gb.1);
                if better {
                    gen_best = Some((child, obj, pool_only_avg, det));
                }
            }
        }

        if let Some((winner, _obj, pool_avg, det)) = gen_best {
            // Held-out validation check vs current best before accepting!
            let mut val_opts = cfg.run_opts.clone();
            val_opts.suite = EvalSuite::Val;
            let val_res = evaluate_head_to_head(
                &BotSpec::Genome(winner.clone()),
                &BotSpec::Genome(best.clone()),
                &val_opts,
            );
            println!(
                "  >>> [Gen {gen} VAL GATE] candidate vs parent on unseen Val seeds: {:5.1}% (W={} L={} TO={})",
                val_res.mean_score_a * 100.0,
                val_res.wins_a,
                val_res.wins_b,
                val_res.timeouts
            );
            if val_res.mean_score_a >= 0.52 {
                best = winner;
                best_avg = pool_avg;
                let _ = best_min;
                best_min = det[..opponents.len()]
                    .iter()
                    .map(|d| d.1)
                    .fold(1.0_f32, f32::min);
                println!(
                    "  *** PROMOTED Gen {gen} -> '{}' (pool_avg={:5.1}%, pool_min={:5.1}%, val_vs_parent={:5.1}%)",
                    best.name,
                    best_avg * 100.0,
                    best_min * 100.0,
                    val_res.mean_score_a * 100.0
                );
                if let Some(parent_dir) = Path::new(&cfg.out_path).parent() {
                    let _ = fs::create_dir_all(parent_dir);
                }
                if let Ok(json) = serde_json::to_string_pretty(&best) {
                    let _ = fs::write(&cfg.out_path, json);
                }
            } else {
                println!("  --- Rejected Gen {gen} candidate on Val gate (overfit protection)");
                scale = (scale * 0.85).max(0.20);
            }
        } else {
            scale = (scale * 0.85).max(0.20);
            println!("  --- Gen {gen}: no improving child; cooling mutation scale -> {:.2}", scale);
        }
    }

    println!("================================================================================");
    best
}
