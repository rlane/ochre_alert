//! `rts-arena`: Headless self-play tournament, Elo ladder, telemetry analyzer, and
//! automated genome hill-climber for Ochre Alert (`rts-ai`).

mod elo;
mod optimizer;
mod policy;
mod runner;
mod telemetry;

use std::env;
use std::fs;
use std::process;
use std::time::Instant;

use rts_ai::{BotDifficulty, BotGenome};
use rts_sim::types::{PASSIVE_INCOME_PER_SEC, SIM_TICK_HZ};

use crate::elo::run_league;
use crate::optimizer::{run_genome_hillclimb, TuneConfig};
use crate::policy::BotSpec;
use crate::runner::{
    evaluate_head_to_head, parse_biome, run_trace_match, EvalSuite, MatchMode, RunOptions,
};

fn usage() -> ! {
    eprintln!(
        "Usage:
  rts-arena eval --a <spec> --b <spec> [--mode 1v1|2v2|4v4] [--suite check|mini|fast|full|val|round:<N>]
                 [--income 10.0] [--max-mins 18] [--dump-losses 2] [--json-out <file>]
  rts-arena trace --a <spec> --b <spec> [--seed 101] [--biome TemperateTown] [--map-size 256]
                  [--mode 1v1|2v2] [--swapped] [--interval 30] [--max-mins 18]
  rts-arena league --entrants <spec1,spec2,...> [--mode 1v1|2v2] [--suite mini|fast|full|val|round:<N>]
                   [--income 10.0] [--max-mins 18] [--json-out <file>] [--md-out <file>]
  rts-arena tournament [--round <N>] [--mode 1v1|2v2] [--suite mini|fast|full|val|round:<N>]
                       [--include-anchors] [--include-hof] [--json-out <file>] [--md-out <file>]
  rts-arena tune --base <spec> --opponents <spec1,spec2,...> --out <genome.json>
                 [--gens 4] [--pop 4] [--scale 0.65] [--seed 42] [--mode 1v1] [--suite mini|fast]
  rts-arena dump-genome --spec <spec> --out <genome.json>

Specs:
  baseline | current | hof:r5_opus | bot:<neon_high|carbon_med|helium_high|hydrogen_high|opus_med|sonnet_high> | arch:* | file:<path.json>"
    );
    process::exit(1);
}

fn arg_val<'a>(args: &'a [String], flag: &str) -> Option<&'a str> {
    args.iter()
        .position(|a| a == flag)
        .and_then(|i| args.get(i + 1))
        .map(String::as_str)
}

fn parse_common_opts(args: &[String]) -> RunOptions {
    let mode = arg_val(args, "--mode")
        .map(|s| MatchMode::parse(s).unwrap_or_else(|e| panic!("{e}")))
        .unwrap_or(MatchMode::OneVsOne);
    let suite = arg_val(args, "--suite")
        .map(|s| EvalSuite::parse(s).unwrap_or_else(|e| panic!("{e}")))
        .unwrap_or(EvalSuite::Fast);
    let passive_income: f32 = arg_val(args, "--income")
        .and_then(|s| s.parse().ok())
        .unwrap_or(PASSIVE_INCOME_PER_SEC);
    let max_mins: u32 = arg_val(args, "--max-mins")
        .and_then(|s| s.parse().ok())
        .unwrap_or(18);
    RunOptions {
        mode,
        suite,
        passive_income,
        max_ticks: max_mins * 60 * SIM_TICK_HZ,
        difficulty: BotDifficulty::Hard,
    }
}

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() < 2 {
        usage();
    }
    let cmd = args[1].as_str();
    let t0 = Instant::now();

    match cmd {
        "eval" => {
            let a_str = arg_val(&args, "--a").unwrap_or("current");
            let b_str = arg_val(&args, "--b").unwrap_or("baseline");
            let dump_losses: usize = arg_val(&args, "--dump-losses")
                .and_then(|s| s.parse().ok())
                .unwrap_or(0);
            let spec_a = BotSpec::parse(a_str).unwrap_or_else(|e| panic!("{e}"));
            let spec_b = BotSpec::parse(b_str).unwrap_or_else(|e| panic!("{e}"));
            let opts = parse_common_opts(&args);

            let summary = evaluate_head_to_head(&spec_a, &spec_b, &opts);
            summary.print_detailed_report(dump_losses);
            println!("Elapsed wall time: {:.2}s", t0.elapsed().as_secs_f32());

            if let Some(out) = arg_val(&args, "--json-out") {
                if let Some(parent) = std::path::Path::new(out).parent() {
                    let _ = fs::create_dir_all(parent);
                }
                let json = serde_json::to_string_pretty(&summary).expect("serialize summary");
                fs::write(out, json).expect("write json-out");
            }
        }
        "trace" => {
            let a_str = arg_val(&args, "--a").unwrap_or("current");
            let b_str = arg_val(&args, "--b").unwrap_or("baseline");
            let seed: u64 = arg_val(&args, "--seed")
                .and_then(|s| s.parse().ok())
                .unwrap_or(101);
            let biome = arg_val(&args, "--biome")
                .map(|s| parse_biome(s).unwrap_or_else(|e| panic!("{e}")))
                .unwrap_or(rts_sim::types::MapBiome::TemperateTown);
            let map_size: u32 = arg_val(&args, "--map-size")
                .and_then(|s| s.parse().ok())
                .unwrap_or(256);
            let swapped = args.iter().any(|a| a == "--swapped");
            let interval_sec: u32 = arg_val(&args, "--interval")
                .and_then(|s| s.parse().ok())
                .unwrap_or(30);
            let spec_a = BotSpec::parse(a_str).unwrap_or_else(|e| panic!("{e}"));
            let spec_b = BotSpec::parse(b_str).unwrap_or_else(|e| panic!("{e}"));
            let opts = parse_common_opts(&args);
            run_trace_match(&spec_a, &spec_b, seed, biome, map_size, swapped, interval_sec, &opts);
            println!("Elapsed wall time: {:.2}s", t0.elapsed().as_secs_f32());
        }
        "league" => {
            let entrants_str = arg_val(&args, "--entrants")
                .unwrap_or("baseline,current,arch:inf_rush,arch:armor,arch:air,arch:turtle");
            let entrants: Vec<BotSpec> = entrants_str
                .split(',')
                .filter(|s| !s.trim().is_empty())
                .map(|s| BotSpec::parse(s.trim()).unwrap_or_else(|e| panic!("{e}")))
                .collect();
            let opts = parse_common_opts(&args);
            let md_out = arg_val(&args, "--md-out");
            let res = run_league(&entrants, &opts, md_out, None);
            println!("Elapsed wall time: {:.2}s", t0.elapsed().as_secs_f32());

            if let Some(out) = arg_val(&args, "--json-out") {
                if let Some(parent) = std::path::Path::new(out).parent() {
                    let _ = fs::create_dir_all(parent);
                }
                let json = serde_json::to_string_pretty(&res).expect("serialize league");
                fs::write(out, json).expect("write json-out");
            }
        }
        "tournament" => {
            let round_num: u32 = arg_val(&args, "--round")
                .and_then(|s| s.parse().ok())
                .unwrap_or(0);
            let include_anchors = args.iter().any(|a| a == "--include-anchors") || true;
            let mut entrants: Vec<BotSpec> = rts_ai::CompetitorId::ENABLED
                .iter()
                .copied()
                .map(BotSpec::Competitor)
                .collect();
            if include_anchors {
                entrants.push(BotSpec::BaselineV0);
                let v3_path = std::path::Path::new("ai_arena/hall_of_fame/champ_v3.json");
                if v3_path.exists() {
                    if let Ok(v3) = BotSpec::from_file(v3_path) {
                        entrants.push(v3);
                    }
                }
            }
            if args.iter().any(|a| a == "--include-hof") {
                if let Ok(hof) = BotSpec::parse("hof:r5_opus") {
                    entrants.push(hof);
                }
            }
            let opts = parse_common_opts(&args);
            let default_md = format!("ai_arena/tournaments/round_{round_num}.md");
            let default_json = format!("ai_arena/tournaments/round_{round_num}.json");
            let md_out = arg_val(&args, "--md-out").unwrap_or(&default_md);
            let json_out = arg_val(&args, "--json-out").unwrap_or(&default_json);
            let title = format!("Competitive Model League — Round {round_num}");
            let res = run_league(&entrants, &opts, Some(md_out), Some(&title));
            println!("Elapsed wall time: {:.2}s", t0.elapsed().as_secs_f32());

            if let Some(parent) = std::path::Path::new(json_out).parent() {
                let _ = fs::create_dir_all(parent);
            }
            let json = serde_json::to_string_pretty(&res).expect("serialize tournament");
            fs::write(json_out, json).expect("write json-out");
            println!("Wrote tournament report to {md_out} and {json_out}");
        }
        "tune" => {
            let base_str = arg_val(&args, "--base").unwrap_or("current");
            let opps_str = arg_val(&args, "--opponents").unwrap_or("baseline,arch:inf_rush,arch:armor");
            let out_path = arg_val(&args, "--out").unwrap_or("ai_arena/tuned_genome.json").to_string();
            let gens: usize = arg_val(&args, "--gens").and_then(|s| s.parse().ok()).unwrap_or(3);
            let pop: usize = arg_val(&args, "--pop").and_then(|s| s.parse().ok()).unwrap_or(4);
            let scale: f32 = arg_val(&args, "--scale").and_then(|s| s.parse().ok()).unwrap_or(0.65);
            let seed: u64 = arg_val(&args, "--seed").and_then(|s| s.parse().ok()).unwrap_or(42);

            let base_spec = BotSpec::parse(base_str).unwrap_or_else(|e| panic!("{e}"));
            let initial = match base_spec {
                BotSpec::Genome(g) => g,
                BotSpec::Current | BotSpec::BaselineV0 | BotSpec::Competitor(_) | BotSpec::HofR5Opus => {
                    BotGenome::default()
                }
            };
            let opponents: Vec<BotSpec> = opps_str
                .split(',')
                .filter(|s| !s.trim().is_empty())
                .map(|s| BotSpec::parse(s.trim()).unwrap_or_else(|e| panic!("{e}")))
                .collect();

            let cfg = TuneConfig {
                generations: gens,
                children_per_gen: pop,
                mutation_scale: scale,
                seed,
                out_path,
                run_opts: parse_common_opts(&args),
            };
            let _winner = run_genome_hillclimb(initial, &opponents, &cfg);
            println!("Elapsed wall time: {:.2}s", t0.elapsed().as_secs_f32());
        }
        "dump-genome" => {
            let spec_str = arg_val(&args, "--spec").unwrap_or("current");
            let out_path = arg_val(&args, "--out").unwrap_or("ai_arena/genome.json");
            let spec = BotSpec::parse(spec_str).unwrap_or_else(|e| panic!("{e}"));
            let genome = match spec {
                BotSpec::Genome(g) => g,
                BotSpec::Current | BotSpec::BaselineV0 | BotSpec::Competitor(_) | BotSpec::HofR5Opus => {
                    BotGenome::default()
                }
            };
            if let Some(parent) = std::path::Path::new(out_path).parent() {
                let _ = fs::create_dir_all(parent);
            }
            let json = serde_json::to_string_pretty(&genome).expect("serialize genome");
            fs::write(out_path, json).expect("write genome");
            println!("Wrote genome '{}' to {out_path}", genome.name);
        }
        _ => usage(),
    }
}
