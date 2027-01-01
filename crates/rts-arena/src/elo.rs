//! Round-robin league & competitive tournament runner with Bradley-Terry Elo,
//! head-to-head cross-table, per-competitor telemetry, and markdown post-mortem export.

use std::cmp::Reverse;
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::fs;
use std::path::Path;

use rayon::prelude::*;
use serde::{Deserialize, Serialize};

use crate::policy::{BotSpec, PlanDraw};
use crate::runner::{run_single_match, RunOptions};
use crate::telemetry::{EvalSummary, MatchReport};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PairwiseRecord {
    pub a: String,
    pub b: String,
    pub games: usize,
    pub wins_a: usize,
    pub wins_b: usize,
    pub timeouts: usize,
    /// Mean of `league_points` for each side.
    pub mean_points_a: f32,
    pub mean_points_b: f32,
    /// Who was ahead, timeouts included. Only a diagnostic.
    pub mean_edge_a: f32,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EntrantSummary {
    pub name: String,
    pub elo: f32,
    pub games: usize,
    pub wins: usize,
    pub losses: usize,
    pub timeouts: usize,
    /// Mean of `league_points`: wins, plus a little for timeouts in which it was ahead.
    pub avg_score: f32,
    /// Who was ahead, timeouts included. Only a diagnostic.
    #[serde(default)]
    pub avg_edge: f32,
    pub mean_apm: f32,
    pub peak_apm: f32,
    pub arena_drops: u64,
    pub avg_factory_sec: Option<f32>,
    pub avg_scrap_collected: f32,
    #[serde(default)]
    pub avg_derricks_captured: f32,
    #[serde(default)]
    pub avg_derrick_bonus_cr: f32,
    #[serde(default)]
    pub avg_derrick_held_secs: f32,
    #[serde(default)]
    pub avg_territory_presence: f32,
    pub avg_units_lost: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LeagueResult {
    pub mode: String,
    pub suite: String,
    pub ratings: BTreeMap<String, f32>,
    pub standings: Vec<EntrantSummary>,
    pub pairwise: Vec<PairwiseRecord>,
}

/// Bradley-Terry / Elo fit to the decided games, centered on 1000. Timeouts say nothing about who
/// is better, so a pair weighs as much as its share of decided games.
fn fit_elo(names: &[String], pairwise: &[PairwiseRecord]) -> Vec<f64> {
    let index = |name: &str| names.iter().position(|x| x == name).unwrap();
    // (a, b, share of the decided games that a won, weight). Half a win for each side keeps the
    // ratings of undefeated bots finite.
    let pairs: Vec<(usize, usize, f64, f64)> = pairwise
        .iter()
        .map(|rec| {
            let decided = (rec.wins_a + rec.wins_b) as f64;
            (
                index(&rec.a),
                index(&rec.b),
                (rec.wins_a as f64 + 0.5) / (decided + 1.0),
                decided / rec.games.max(1) as f64,
            )
        })
        .collect();
    let mut ratings = vec![1000.0_f64; names.len()];
    for _iter in 0..2000 {
        for &(a, b, actual_a, weight) in &pairs {
            let expected_a = 1.0 / (1.0 + 10.0_f64.powf((ratings[b] - ratings[a]) / 400.0));
            let delta = 12.0 * weight * (actual_a - expected_a);
            ratings[a] += delta;
            ratings[b] -= delta;
        }
    }
    ratings
}

/// Picks the entrant that fixes the Elo scale, as `(index, elo)`.
///
/// Prefers the most recent Hall-of-Fame winner (`hof_r<N>_*` with the highest round `N`) at
/// `1900.0`.
fn elo_anchor(names: &[String]) -> Option<(usize, f64)> {
    let hof_round =
        |name: &str| -> Option<u32> { name.strip_prefix("hof_r")?.split('_').next()?.parse().ok() };
    let position = |wanted: &str| names.iter().position(|n| n == wanted);
    names
        .iter()
        .enumerate()
        .filter_map(|(i, name)| hof_round(name).map(|round| (round, i)))
        .max_by_key(|&(round, _)| round)
        .map(|(_, i)| i)
        .or_else(|| position("hof_prev1"))
        .map(|i| (i, 1900.0))
}

/// Runs a full round-robin league across `entrants`, prints standings + cross-table,
/// and optionally writes a detailed Markdown report (with worst-loss timelines per entrant).
pub fn run_league(
    entrants: &[BotSpec],
    opts: &RunOptions,
    md_out: Option<&str>,
    title: Option<&str>,
) -> LeagueResult {
    let names: Vec<String> = entrants.iter().map(|e| e.label()).collect();
    let n = entrants.len();
    let mut pairwise = Vec::new();
    let mut matrix = vec![vec![0.5_f32; n]; n];

    // Per-entrant accumulators & loss archive
    let mut ent_games = vec![0usize; n];
    let mut ent_wins = vec![0usize; n];
    let mut ent_losses = vec![0usize; n];
    let mut ent_tos = vec![0usize; n];
    let mut ent_score_sum = vec![0.0_f32; n];
    let mut ent_apm_sum = vec![0.0_f32; n];
    let mut ent_peak_apm = vec![0.0_f32; n];
    let mut ent_drops = vec![0u64; n];
    let mut ent_edge_sum = vec![0.0_f32; n];
    let mut ent_fac_sum = vec![0.0_f32; n];
    let mut ent_fac_cnt = vec![0usize; n];
    let mut ent_scrap_sum = vec![0.0_f32; n];
    let mut ent_dcap_sum = vec![0.0_f32; n];
    let mut ent_dcr_sum = vec![0.0_f32; n];
    let mut ent_held_sum = vec![0.0_f32; n];
    let mut ent_terr_sum = vec![0.0_f32; n];
    let mut ent_lost_sum = vec![0.0_f32; n];
    // (edge_of_this_entrant, opponent_name, report, this_was_side_a)
    let mut ent_losses_log: Vec<Vec<(f32, String, MatchReport, bool)>> = vec![Vec::new(); n];

    let matchups = opts.suite.matchups();
    let mut pairs: Vec<(usize, usize)> = Vec::with_capacity(n * n.saturating_sub(1) / 2);
    for i in 0..n {
        for j in (i + 1)..n {
            pairs.push((i, j));
        }
    }
    let mut jobs = Vec::with_capacity(pairs.len() * matchups.len());
    for (pair_idx, &(i, j)) in pairs.iter().enumerate() {
        for (matchup_idx, &(seed, map, map_size, swapped)) in matchups.iter().enumerate() {
            jobs.push((pair_idx, i, j, matchup_idx, seed, map, map_size, swapped));
        }
    }
    let mut exec_order: Vec<usize> = (0..jobs.len()).collect();
    exec_order.sort_by_key(|&idx| Reverse(jobs[idx].6));
    let completed: Vec<(usize, MatchReport)> = exec_order
        .into_par_iter()
        .with_max_len(1)
        .map(|idx| {
            let (_, i, j, _, seed, map, map_size, swapped) = jobs[idx];
            let pair_opts = RunOptions {
                plan_draw: PlanDraw::Random {
                    salt: (i * n + j) as u64,
                },
                ..opts.clone()
            };
            (
                idx,
                run_single_match(
                    &entrants[i],
                    &entrants[j],
                    seed,
                    map,
                    map_size,
                    swapped,
                    &pair_opts,
                ),
            )
        })
        .collect();
    let mut reports_by_pair: Vec<Vec<Option<MatchReport>>> = (0..pairs.len())
        .map(|_| (0..matchups.len()).map(|_| None).collect())
        .collect();
    for (idx, rep) in completed {
        let (pair_idx, _, _, matchup_idx, ..) = jobs[idx];
        reports_by_pair[pair_idx][matchup_idx] = Some(rep);
    }

    for (pair_idx, &(i, j)) in pairs.iter().enumerate() {
        let reports: Vec<MatchReport> = reports_by_pair[pair_idx]
            .iter_mut()
            .map(|slot| slot.take().unwrap())
            .collect();
        let summary = EvalSummary::from_reports(
            names[i].clone(),
            names[j].clone(),
            opts.mode.label().to_string(),
            opts.suite.label(),
            reports,
        );
        {
            println!(
                "  [League] {:16} vs {:16} => A={:5.1}% B={:5.1}% (W={} L={} TO={} | Elo {:+.1})",
                names[i],
                names[j],
                summary.mean_points_a * 100.0,
                summary.mean_points_b * 100.0,
                summary.wins_a,
                summary.wins_b,
                summary.timeouts,
                summary.elo_delta_a
            );

            matrix[i][j] = summary.mean_points_a;
            matrix[j][i] = summary.mean_points_b;

            for r in &summary.reports {
                // Record for i (Side A)
                ent_games[i] += 1;
                match r.side_a_won {
                    Some(true) => ent_wins[i] += 1,
                    Some(false) => ent_losses[i] += 1,
                    None => ent_tos[i] += 1,
                }
                ent_score_sum[i] += r.points_a();
                ent_edge_sum[i] += r.edge_a;
                ent_apm_sum[i] += r.team_a.mean_apm;
                ent_peak_apm[i] = ent_peak_apm[i].max(r.team_a.peak_apm);
                ent_drops[i] += r.team_a.arena_apm_dropped;
                if let Some(fs) = r.team_a.first_factory_sec {
                    ent_fac_sum[i] += fs;
                    ent_fac_cnt[i] += 1;
                }
                ent_scrap_sum[i] += r.team_a.scrap_collected as f32;
                ent_dcap_sum[i] += r.team_a.derricks_captured as f32;
                ent_dcr_sum[i] += r.team_a.derrick_bonus_credits;
                ent_held_sum[i] += r.team_a.derrick_held_secs;
                ent_terr_sum[i] += r.team_a.avg_territory_presence;
                ent_lost_sum[i] += r.team_a.total_units_lost as f32;
                if r.edge_a < 0.5 {
                    ent_losses_log[i].push((r.edge_a, names[j].clone(), r.clone(), true));
                }

                // Record for j (Side B)
                let edge_b = 1.0 - r.edge_a;
                ent_games[j] += 1;
                match r.side_a_won {
                    Some(false) => ent_wins[j] += 1,
                    Some(true) => ent_losses[j] += 1,
                    None => ent_tos[j] += 1,
                }
                ent_score_sum[j] += r.points_b();
                ent_edge_sum[j] += edge_b;
                ent_apm_sum[j] += r.team_b.mean_apm;
                ent_peak_apm[j] = ent_peak_apm[j].max(r.team_b.peak_apm);
                ent_drops[j] += r.team_b.arena_apm_dropped;
                if let Some(fs) = r.team_b.first_factory_sec {
                    ent_fac_sum[j] += fs;
                    ent_fac_cnt[j] += 1;
                }
                ent_scrap_sum[j] += r.team_b.scrap_collected as f32;
                ent_dcap_sum[j] += r.team_b.derricks_captured as f32;
                ent_dcr_sum[j] += r.team_b.derrick_bonus_credits;
                ent_held_sum[j] += r.team_b.derrick_held_secs;
                ent_terr_sum[j] += r.team_b.avg_territory_presence;
                ent_lost_sum[j] += r.team_b.total_units_lost as f32;
                if edge_b < 0.5 {
                    ent_losses_log[j].push((edge_b, names[i].clone(), r.clone(), false));
                }
            }

            pairwise.push(PairwiseRecord {
                a: names[i].clone(),
                b: names[j].clone(),
                games: summary.games,
                wins_a: summary.wins_a,
                wins_b: summary.wins_b,
                timeouts: summary.timeouts,
                mean_points_a: summary.mean_points_a,
                mean_points_b: summary.mean_points_b,
                mean_edge_a: summary.mean_edge_a,
            });
        }
    }

    let mut ratings_vec = fit_elo(&names, &pairwise);

    let (anchor_desc, shift) = match elo_anchor(&names) {
        Some((idx, elo)) => (
            format!("`{} = {elo:.1}` Elo", names[idx]),
            elo - ratings_vec[idx],
        ),
        None => (
            "mean = 1000.0 Elo".to_string(),
            1000.0 - (ratings_vec.iter().sum::<f64>() / n.max(1) as f64),
        ),
    };
    for r in &mut ratings_vec {
        *r += shift;
    }

    let mut ratings = BTreeMap::new();
    let mut standings = Vec::with_capacity(n);
    for i in 0..n {
        let g = ent_games[i].max(1) as f32;
        ratings.insert(names[i].clone(), ratings_vec[i] as f32);
        standings.push(EntrantSummary {
            name: names[i].clone(),
            elo: ratings_vec[i] as f32,
            games: ent_games[i],
            wins: ent_wins[i],
            losses: ent_losses[i],
            timeouts: ent_tos[i],
            avg_score: ent_score_sum[i] / g,
            avg_edge: ent_edge_sum[i] / g,
            mean_apm: ent_apm_sum[i] / g,
            peak_apm: ent_peak_apm[i],
            arena_drops: ent_drops[i],
            avg_factory_sec: if ent_fac_cnt[i] > 0 {
                Some(ent_fac_sum[i] / ent_fac_cnt[i] as f32)
            } else {
                None
            },
            avg_scrap_collected: ent_scrap_sum[i] / g,
            avg_derricks_captured: ent_dcap_sum[i] / g,
            avg_derrick_bonus_cr: ent_dcr_sum[i] / g,
            avg_derrick_held_secs: ent_held_sum[i] / g,
            avg_territory_presence: ent_terr_sum[i] / g,
            avg_units_lost: ent_lost_sum[i] / g,
        });
    }
    standings.sort_by(|a, b| b.elo.total_cmp(&a.elo));

    // Order indices by Elo rank for clean cross-table display
    let rank_order: Vec<usize> = standings
        .iter()
        .map(|s| names.iter().position(|x| x == &s.name).unwrap())
        .collect();

    println!("================================================================================");
    println!(
        "{} (mode={} suite={})",
        title.unwrap_or("LEAGUE ELO STANDINGS"),
        opts.mode.label(),
        opts.suite.label()
    );
    println!("--------------------------------------------------------------------------------");
    println!(
        "{:<4} {:16} {:>7} {:>6} {:>9} {:>11} {:>7} {:>7} {:>9}",
        "Rank", "Competitor", "Elo", "Score", "W-L-TO", "APM(m/p)", "Fac(s)", "Scrap", "Derr(cr)"
    );
    for (rank, s) in standings.iter().enumerate() {
        let fac = s
            .avg_factory_sec
            .map_or("   n/a".to_string(), |v| format!("{:5.1}s", v));
        println!(
            "#{:<3} {:16} {:7.1} {:5.1}% {:2}-{:2}-{:<2} {:4.1}/{:5.1} {:>7} {:6.0}cr {:3.1}/{:4.0}",
            rank + 1,
            s.name,
            s.elo,
            s.avg_score * 100.0,
            s.wins,
            s.losses,
            s.timeouts,
            s.mean_apm,
            s.peak_apm,
            fac,
            s.avg_scrap_collected,
            s.avg_derricks_captured,
            s.avg_derrick_bonus_cr
        );
    }
    println!("--------------------------------------------------------------------------------");
    println!("HEAD-TO-HEAD CROSS-TABLE (Row Score% vs Col):");
    print!("{:<15}", "");
    for &c in &rank_order {
        print!(" {:>8}", &names[c][..names[c].len().min(8)]);
    }
    println!();
    for &r in &rank_order {
        print!("{:<15}", &names[r][..names[r].len().min(15)]);
        for &c in &rank_order {
            if r == c {
                print!(" {:>8}", "   --   ");
            } else {
                print!(" {:7.1}%", matrix[r][c] * 100.0);
            }
        }
        println!();
    }
    println!("================================================================================");

    // Optional rich Markdown tournament report for all competing agents to read & counter-adapt!
    if let Some(path_str) = md_out {
        let mut md = String::new();
        let _ = writeln!(
            md,
            "# {} (`mode={}`, `suite={}`)\n",
            title.unwrap_or("Competitive RTS AI Tournament"),
            opts.mode.label(),
            opts.suite.label()
        );
        let _ = writeln!(md, "## Standings (Anchored at {anchor_desc})\n");
        let _ = writeln!(
            md,
            "A win scores 100%. A timeout scores up to 25% for the side ahead and 0 for the other. Elo counts decided games only. Ahead% shows who was ahead, timeouts included, and does not count.\n"
        );
        let _ = writeln!(
            md,
            "| Rank | Competitor | Elo | Score% | Ahead% | W-L-TO | Mean/Peak APM | Drops | Avg Factory | Avg Scrap | Derricks (Cap/Bonus) | Avg Lost |"
        );
        let _ = writeln!(md, "| :---: | :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |");
        for (rank, s) in standings.iter().enumerate() {
            let fac = s
                .avg_factory_sec
                .map_or("n/a".to_string(), |v| format!("{:.1}s", v));
            let _ = writeln!(
                md,
                "| **#{}** | `{}` | **{:.1}** | {:.1}% | {:.1}% | {}-{}-{} | {:.1} / {:.1} | {} | {} | {:.0} cr | {:.1} / {:.0} cr | {:.1} |",
                rank + 1,
                s.name,
                s.elo,
                s.avg_score * 100.0,
                s.avg_edge * 100.0,
                s.wins,
                s.losses,
                s.timeouts,
                s.mean_apm,
                s.peak_apm,
                s.arena_drops,
                fac,
                s.avg_scrap_collected,
                s.avg_derricks_captured,
                s.avg_derrick_bonus_cr,
                s.avg_units_lost
            );
        }

        let _ = writeln!(md, "\n## Head-to-Head Cross-Table (Row Score% vs Column)\n\nTimeouts score little, so two bots may add up to less than 100%.\n");
        let _ = write!(md, "| Competitor |");
        for &c in &rank_order {
            let _ = write!(md, " `{}` |", names[c]);
        }
        let _ = writeln!(md);
        let _ = write!(md, "| :--- |");
        for _ in &rank_order {
            let _ = write!(md, " :---: |");
        }
        let _ = writeln!(md);
        for &r in &rank_order {
            let _ = write!(md, "| `{}` |", names[r]);
            for &c in &rank_order {
                if r == c {
                    let _ = write!(md, " — |");
                } else {
                    let _ = write!(md, " {:.1}% |", matrix[r][c] * 100.0);
                }
            }
            let _ = writeln!(md);
        }

        let _ = writeln!(
            md,
            "\n## Per-Competitor Worst Losses (Actionable Post-Mortems)\n"
        );
        for &idx in &rank_order {
            let _ = writeln!(md, "### `{}`\n", names[idx]);
            let losses = &mut ent_losses_log[idx];
            if losses.is_empty() {
                let _ = writeln!(md, "_Undefeated in this round!_\n");
                continue;
            }
            losses.sort_by(|a, b| a.0.total_cmp(&b.0));
            for (sc, opp, rep, was_a) in losses.iter().take(2) {
                let (mine, theirs) = if *was_a {
                    (&rep.team_a, &rep.team_b)
                } else {
                    (&rep.team_b, &rep.team_a)
                };
                let _ = writeln!(
                    md,
                    "- **vs `{}`** (seed={}, map={}, size={}x{}, swapped={}, dur={:.0}s, ahead={:.1}%, my_bldg_hp={:.0} vs opp={:.0}, my_fac={:?}, opp_fac={:?}, my_scrap={} vs opp={}, my_derr={}/{:.0}cr vs opp={}/{:.0}cr)",
                    opp,
                    rep.seed,
                    rep.map,
                    rep.map_size,
                    rep.map_size,
                    rep.swapped,
                    rep.duration_sec,
                    sc * 100.0,
                    mine.final_bldg_hp,
                    theirs.final_bldg_hp,
                    mine.first_factory_sec.map(|v| format!("{v:.0}s")),
                    theirs.first_factory_sec.map(|v| format!("{v:.0}s")),
                    mine.scrap_collected,
                    theirs.scrap_collected,
                    mine.derricks_captured,
                    mine.derrick_bonus_credits,
                    theirs.derricks_captured,
                    theirs.derrick_bonus_credits
                );
                let _ = writeln!(md, "```text");
                for (pm, pt) in mine.timeline.iter().zip(theirs.timeline.iter()) {
                    let _ = writeln!(
                        md,
                        "t={:4}s | ME: cr={:5.0} b={}({:5.0}hp) E/I/T/H={}/{}/{}/{} d={} scr={:4} | OPP: cr={:5.0} b={}({:5.0}hp) E/I/T/H={}/{}/{}/{} d={} scr={:4}",
                        pm.sec,
                        pm.credits, pm.prod_bldgs, pm.prod_hp, pm.eng, pm.inf, pm.tank, pm.heli, pm.derricks, pm.scrap_collected,
                        pt.credits, pt.prod_bldgs, pt.prod_hp, pt.eng, pt.inf, pt.tank, pt.heli, pt.derricks, pt.scrap_collected,
                    );
                }
                let _ = writeln!(md, "```\n");
            }
        }

        if let Some(parent) = Path::new(path_str).parent() {
            let _ = fs::create_dir_all(parent);
        }
        let _ = fs::write(path_str, md);
    }

    LeagueResult {
        mode: opts.mode.label().to_string(),
        suite: opts.suite.label().to_string(),
        ratings,
        standings,
        pairwise,
    }
}

#[cfg(test)]
mod tests {
    use super::{elo_anchor, fit_elo, PairwiseRecord};

    fn anchor(names: &[&str]) -> Option<(usize, f64)> {
        elo_anchor(&names.iter().map(|n| n.to_string()).collect::<Vec<_>>())
    }

    #[test]
    fn elo_anchor_prefers_the_most_recent_hof_winner() {
        assert_eq!(
            anchor(&["neon_high", "hof_r10_sonnet", "hof_r11_opus"]),
            Some((2, 1900.0))
        );
        // Rounds compare as numbers, not as text.
        assert_eq!(
            anchor(&["hof_r10_sonnet", "hof_r9_neon"]),
            Some((0, 1900.0))
        );
        assert_eq!(anchor(&["neon_high", "hof_prev1"]), Some((1, 1900.0)));
        assert_eq!(anchor(&["neon_high", "carbon_med"]), None);
    }

    fn pair(a: &str, b: &str, wins_a: usize, wins_b: usize, timeouts: usize) -> PairwiseRecord {
        let games = wins_a + wins_b + timeouts;
        PairwiseRecord {
            a: a.into(),
            b: b.into(),
            games,
            wins_a,
            wins_b,
            timeouts,
            mean_points_a: wins_a as f32 / games as f32,
            mean_points_b: wins_b as f32 / games as f32,
            mean_edge_a: 0.5,
        }
    }

    #[test]
    fn elo_counts_decided_games_only() {
        let names = ["x", "y", "z"].map(String::from);
        let gap = |pairs: &[PairwiseRecord]| {
            let r = fit_elo(&names, pairs);
            r[0] - r[1]
        };
        let expected = 400.0 * (12.5_f64 / 4.5).log10();
        assert!((gap(&[pair("x", "y", 12, 4, 0)]) - expected).abs() < 1.0);
        assert!((gap(&[pair("x", "y", 12, 4, 16)]) - expected).abs() < 1.0);
        assert_eq!(gap(&[pair("x", "y", 0, 0, 16)]), 0.0, "nothing decided");

        // One lucky win in a pair full of timeouts hardly changes what the other games say.
        let level = [pair("x", "z", 8, 8, 0), pair("y", "z", 8, 8, 0)];
        let lucky = gap(&[&level[..], &[pair("x", "y", 1, 0, 15)]].concat());
        assert!(lucky > 0.0 && lucky < 40.0, "{lucky}");
        let undefeated = gap(&[pair("x", "y", 16, 0, 0)]);
        assert!(undefeated.is_finite() && undefeated > 400.0);
    }
}
