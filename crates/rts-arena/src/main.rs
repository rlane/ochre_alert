//! `rts-arena`: Headless self-play tournament, Elo ladder, telemetry analyzer, and
//! genome evolution for Ochre Alert (`rts-ai`).

mod elo;
mod evolve;
mod policy;
mod runner;
mod telemetry;

use std::fs;
use std::path::PathBuf;
use std::time::Instant;

use clap::{ArgAction, Args, Parser, Subcommand};
use rts_ai::{BotDifficulty, BotGenome, CompetitorId};
use rts_sim::types::{MapBiome, PASSIVE_INCOME_PER_SEC, SIM_TICK_HZ};

use crate::elo::run_league;
use crate::evolve::bench::BenchConfig;
use crate::evolve::{Entrant, EvolveConfig, Preset};
use crate::policy::BotSpec;
use crate::runner::{
    evaluate_head_to_head, parse_biome, run_trace_match, EvalSuite, MatchMode, RunOptions,
};

const SPECS_HELP: &str = "Specs:\n  baseline | current | hof:prev1 | hof:prev2 | bot:<neon_high|carbon_med|helium_high|hydrogen_high|opus_med|sonnet_high>[@defaults|@<genome.json>] | arch:* | file:<path.json>";

#[derive(Debug, Parser)]
#[command(
    name = "rts-arena",
    version,
    about = "Ochre Alert headless self-play tournament, Elo ladder, and genome tuner",
    after_help = SPECS_HELP
)]
struct Cli {
    #[command(subcommand)]
    command: ArenaCommand,
}

#[derive(Debug, Clone, Args)]
struct CommonRunArgs {
    /// Team size mode (`1v1`, `2v2`, `4v4`)
    #[arg(long, default_value = "1v1", value_parser = MatchMode::parse)]
    mode: MatchMode,

    /// Map/seed evaluation suite (`check`, `mini`, `fast`, `full`, `val`, `round:<N>`, `round_fast:<N>`)
    #[arg(long, default_value = "fast", value_parser = EvalSuite::parse)]
    suite: EvalSuite,

    /// Passive credits per second per player
    #[arg(long, default_value_t = PASSIVE_INCOME_PER_SEC)]
    income: f32,

    /// Match time limit in minutes
    #[arg(long, default_value_t = 18)]
    max_mins: u32,
}

impl CommonRunArgs {
    fn to_run_options(&self) -> RunOptions {
        RunOptions {
            mode: self.mode,
            suite: self.suite,
            passive_income: self.income,
            max_ticks: self.max_mins * 60 * SIM_TICK_HZ,
            difficulty: BotDifficulty::Hard,
        }
    }
}

#[derive(Debug, Subcommand)]
enum ArenaCommand {
    /// Evaluate two bot specifications head-to-head across mirrored maps
    Eval {
        /// Side A bot spec
        #[arg(long, value_name = "SPEC", default_value = "current")]
        a: String,

        /// Side B bot spec
        #[arg(long, value_name = "SPEC", default_value = "baseline")]
        b: String,

        /// Print detailed post-mortems for up to `<N>` losses
        #[arg(long, value_name = "N", default_value_t = 0)]
        dump_losses: usize,

        /// Optional JSON output file path
        #[arg(long, value_name = "FILE")]
        json_out: Option<PathBuf>,

        #[command(flatten)]
        run: CommonRunArgs,
    },

    /// Trace a single match with chronological key events and periodic snapshots
    Trace {
        /// Side A bot spec
        #[arg(long, value_name = "SPEC", default_value = "current")]
        a: String,

        /// Side B bot spec
        #[arg(long, value_name = "SPEC", default_value = "baseline")]
        b: String,

        /// Deterministic map seed
        #[arg(long, value_name = "SEED", default_value_t = 101)]
        seed: u64,

        /// Map biome (`TemperateTown`, `DesertIndustrial`, `SnowyAlpine`, `UrbanRiver`);
        /// when omitted, auto-resolved from the seed's suite entry if known (else `TemperateTown`)
        #[arg(long, value_name = "BIOME", value_parser = parse_biome)]
        biome: Option<MapBiome>,

        /// Map side length in tiles; when omitted, auto-resolved from the seed's suite entry
        /// if known (e.g. `192` for seed `105` / `10719`, `320` for `114` / `10783`, else `256`)
        #[arg(long, value_name = "SIZE")]
        map_size: Option<u32>,

        /// Optional suite hint used to resolve `--biome` and `--map-size` for `--seed`
        #[arg(long, value_name = "SUITE", value_parser = EvalSuite::parse)]
        suite: Option<EvalSuite>,

        /// Team size mode (`1v1`, `2v2`, `4v4`)
        #[arg(long, default_value = "1v1", value_parser = MatchMode::parse)]
        mode: MatchMode,

        /// Passive credits per second per player
        #[arg(long, default_value_t = PASSIVE_INCOME_PER_SEC)]
        income: f32,

        /// Match time limit in minutes
        #[arg(long, default_value_t = 18)]
        max_mins: u32,

        /// Swap spawn sides (A spawns on team 1, B on team 0)
        #[arg(long, default_value_t = false)]
        swapped: bool,

        /// Periodic snapshot interval in seconds
        #[arg(long, value_name = "SECS", default_value_t = 30)]
        interval: u32,
    },

    /// Run a round-robin Elo league across comma-separated bot specs
    League {
        /// Comma-separated list of entrant specs
        #[arg(
            long,
            value_name = "SPEC1,SPEC2,...",
            default_value = "baseline,current,arch:inf_rush,arch:armor,arch:air,arch:turtle"
        )]
        entrants: String,

        /// Optional Markdown report output file path
        #[arg(long, value_name = "FILE")]
        md_out: Option<PathBuf>,

        /// Optional JSON output file path
        #[arg(long, value_name = "FILE")]
        json_out: Option<PathBuf>,

        #[command(flatten)]
        run: CommonRunArgs,
    },

    /// Run the official competitive model league tournament round
    Tournament {
        /// Tournament round number
        #[arg(long, value_name = "N", default_value_t = 0)]
        round: u32,

        /// Include the frozen Iteration-0 bot (`baseline_v0`)
        #[arg(long, default_value_t = false)]
        include_anchors: bool,

        /// Include the previous two winners (`hof:prev1`, `hof:prev2`; requires the `hof_anchors`
        /// feature). Disable with `--include-hof=false`
        #[arg(
            long,
            action = ArgAction::Set,
            default_value_t = true,
            num_args = 0..=1,
            require_equals = true,
            default_missing_value = "true"
        )]
        include_hof: bool,

        /// Optional Markdown report output file path (defaults to `ai_arena/tournaments/round_<N>.md`)
        #[arg(long, value_name = "FILE")]
        md_out: Option<PathBuf>,

        /// Optional JSON report output file path (defaults to `ai_arena/tournaments/round_<N>.json`)
        #[arg(long, value_name = "FILE")]
        json_out: Option<PathBuf>,

        #[command(flatten)]
        run: CommonRunArgs,
    },

    /// Evolve a competitor's genes and write its `genome.json` if a better genome is found
    Evolve {
        /// Competitors to evolve, comma-separated. They share the cores: later ones use what the
        /// earlier ones leave idle
        #[arg(
            long,
            alias = "bot",
            value_name = "BOT1,BOT2,...",
            value_delimiter = ',',
            required = true
        )]
        bots: Vec<String>,

        /// Round number; decides the maps and the random seed
        #[arg(long, value_name = "N")]
        round: u32,

        /// Games per bot: `standard` (1,120), `long` (1,920) or `overnight` (3,040), with five opponents
        #[arg(long, default_value = "standard", value_parser = Preset::parse)]
        preset: Preset,

        /// Comma-separated opponent specs; use the field of the official tournament. A bot skips
        /// itself
        #[arg(
            long,
            value_name = "SPEC1,SPEC2,...",
            value_delimiter = ',',
            required = true
        )]
        opponents: Vec<String>,

        /// Directory for checkpoints and records
        #[arg(long, value_name = "DIR", default_value = "ai_arena/evolution")]
        state_dir: PathBuf,

        /// Where to write an accepted genome (defaults to the bot's own `genome.json`); one bot only
        #[arg(long, value_name = "GENOME_JSON")]
        out: Option<PathBuf>,

        /// Continue from this round's checkpoint, if there is one
        #[arg(long)]
        resume: bool,

        /// Games to play at once (defaults to the number of cores). Does not affect the result
        #[arg(long, value_name = "N", value_parser = parse_threads)]
        threads: Option<usize>,
    },

    /// Predict how many games per minute `evolve` plays on this machine
    BenchEvolve {
        /// Competitors to evolve, as for `evolve`
        #[arg(
            long,
            alias = "bot",
            value_name = "BOT1,BOT2,...",
            value_delimiter = ',',
            required = true
        )]
        bots: Vec<String>,

        /// Preset to predict
        #[arg(long, default_value = "standard", value_parser = Preset::parse)]
        preset: Preset,

        /// Comma-separated opponent specs, as for `evolve`
        #[arg(
            long,
            value_name = "SPEC1,SPEC2,...",
            value_delimiter = ',',
            required = true
        )]
        opponents: Vec<String>,

        /// Start games for this long; the run ends when they have finished
        #[arg(long, default_value_t = 60)]
        seconds: u64,

        /// Games to play at once (defaults to the number of cores)
        #[arg(long, value_name = "N", value_parser = parse_threads)]
        threads: Option<usize>,
    },

    /// Serialize a bot spec's `BotGenome` to a JSON file
    DumpGenome {
        /// Bot spec to export
        #[arg(long, value_name = "SPEC", default_value = "current")]
        spec: String,

        /// Destination JSON file path
        #[arg(
            long,
            value_name = "GENOME_JSON",
            default_value = "ai_arena/genome.json"
        )]
        out: PathBuf,
    },
}

fn parse_threads(s: &str) -> Result<usize, String> {
    s.parse()
        .ok()
        .filter(|n| (1..=4096).contains(n))
        .ok_or_else(|| "expected a number from 1 to 4096".to_string())
}

/// The bots to evolve, each with all `opponents` other than itself.
fn parse_entrants(bots: &[String], opponents: &[String]) -> Vec<Entrant> {
    let mut entrants: Vec<Entrant> = Vec::new();
    for name in bots {
        let bot = CompetitorId::parse(name.trim())
            .filter(|id| id.is_enabled())
            .unwrap_or_else(|| panic!("Competitor '{name}' is unknown or not in this build"));
        if entrants.iter().any(|e| e.bot == bot) {
            panic!("Competitor '{name}' is listed twice");
        }
        let opponents = opponents
            .iter()
            .map(|s| BotSpec::parse(s.trim()).unwrap_or_else(|e| panic!("{e}")))
            .filter(|s| !matches!(s, BotSpec::Competitor(id) if *id == bot))
            .collect();
        entrants.push(Entrant { bot, opponents });
    }
    entrants
}

fn main() {
    let cli = Cli::parse();
    let t0 = Instant::now();

    match cli.command {
        ArenaCommand::Eval {
            a,
            b,
            dump_losses,
            json_out,
            run,
        } => {
            let spec_a = BotSpec::parse(&a).unwrap_or_else(|e| panic!("{e}"));
            let spec_b = BotSpec::parse(&b).unwrap_or_else(|e| panic!("{e}"));
            let opts = run.to_run_options();

            let summary = evaluate_head_to_head(&spec_a, &spec_b, &opts);
            summary.print_detailed_report(dump_losses);
            println!("Elapsed wall time: {:.2}s", t0.elapsed().as_secs_f32());

            if let Some(out) = json_out {
                if let Some(parent) = out.parent() {
                    if !parent.as_os_str().is_empty() {
                        let _ = fs::create_dir_all(parent);
                    }
                }
                let json = serde_json::to_string_pretty(&summary).expect("serialize summary");
                fs::write(&out, json).expect("write json-out");
            }
        }
        ArenaCommand::Trace {
            a,
            b,
            seed,
            biome,
            map_size,
            suite,
            mode,
            income,
            max_mins,
            swapped,
            interval,
        } => {
            let spec_a = BotSpec::parse(&a).unwrap_or_else(|e| panic!("{e}"));
            let spec_b = BotSpec::parse(&b).unwrap_or_else(|e| panic!("{e}"));
            let (def_biome, def_size) = EvalSuite::lookup_seed_defaults(seed, suite)
                .unwrap_or((MapBiome::TemperateTown, 256));
            let eff_biome = biome.unwrap_or(def_biome);
            let eff_size = map_size.unwrap_or(def_size);
            let opts = RunOptions {
                mode,
                suite: suite.unwrap_or(EvalSuite::Mini),
                passive_income: income,
                max_ticks: max_mins * 60 * SIM_TICK_HZ,
                difficulty: BotDifficulty::Hard,
            };
            run_trace_match(
                &spec_a, &spec_b, seed, eff_biome, eff_size, swapped, interval, &opts,
            );
            println!("Elapsed wall time: {:.2}s", t0.elapsed().as_secs_f32());
        }
        ArenaCommand::League {
            entrants,
            md_out,
            json_out,
            run,
        } => {
            let entrants: Vec<BotSpec> = entrants
                .split(',')
                .filter(|s| !s.trim().is_empty())
                .map(|s| BotSpec::parse(s.trim()).unwrap_or_else(|e| panic!("{e}")))
                .collect();
            let opts = run.to_run_options();
            let md_out_str = md_out.as_ref().map(|p| p.to_string_lossy().into_owned());
            let res = run_league(&entrants, &opts, md_out_str.as_deref(), None);
            println!("Elapsed wall time: {:.2}s", t0.elapsed().as_secs_f32());

            if let Some(out) = json_out {
                if let Some(parent) = out.parent() {
                    if !parent.as_os_str().is_empty() {
                        let _ = fs::create_dir_all(parent);
                    }
                }
                let json = serde_json::to_string_pretty(&res).expect("serialize league");
                fs::write(&out, json).expect("write json-out");
            }
        }
        ArenaCommand::Tournament {
            round,
            include_anchors,
            include_hof,
            md_out,
            json_out,
            run,
        } => {
            let mut entrants: Vec<BotSpec> = rts_ai::CompetitorId::ENABLED
                .iter()
                .copied()
                .map(BotSpec::Competitor)
                .collect();
            if include_anchors {
                entrants.push(BotSpec::BaselineV0);
            }
            if include_hof {
                for spec in ["hof:prev1", "hof:prev2"] {
                    entrants.push(
                        BotSpec::parse(spec)
                            .unwrap_or_else(|e| panic!("{e} (or pass --include-hof=false)")),
                    );
                }
            }
            let opts = run.to_run_options();
            let md_path = md_out
                .unwrap_or_else(|| PathBuf::from(format!("ai_arena/tournaments/round_{round}.md")));
            let json_path = json_out.unwrap_or_else(|| {
                PathBuf::from(format!("ai_arena/tournaments/round_{round}.json"))
            });
            let md_str = md_path.to_string_lossy().into_owned();
            let title = format!("Competitive Model League — Round {round}");
            let res = run_league(&entrants, &opts, Some(&md_str), Some(&title));
            println!("Elapsed wall time: {:.2}s", t0.elapsed().as_secs_f32());

            if let Some(parent) = json_path.parent() {
                if !parent.as_os_str().is_empty() {
                    let _ = fs::create_dir_all(parent);
                }
            }
            let json = serde_json::to_string_pretty(&res).expect("serialize tournament");
            fs::write(&json_path, json).expect("write json-out");
            println!(
                "Wrote tournament report to {} and {}",
                md_path.display(),
                json_path.display()
            );
        }
        ArenaCommand::Evolve {
            bots,
            round,
            preset,
            opponents,
            state_dir,
            out,
            resume,
            threads,
        } => {
            let entrants = parse_entrants(&bots, &opponents);
            if out.is_some() && entrants.len() > 1 {
                panic!("--out takes the genome of one bot");
            }
            let results = evolve::run(&EvolveConfig {
                entrants,
                round,
                preset,
                state_dir,
                genome_path: out,
                resume,
                threads: threads.unwrap_or_else(rayon::current_num_threads),
            });
            println!("Elapsed wall time: {:.0}s", t0.elapsed().as_secs_f32());
            for report in results.iter().flatten() {
                print!("\n{report}");
            }
            let errors: Vec<_> = results.into_iter().filter_map(Result::err).collect();
            if !errors.is_empty() {
                panic!("{}", errors.join("\n"));
            }
        }
        ArenaCommand::BenchEvolve {
            bots,
            preset,
            opponents,
            seconds,
            threads,
        } => {
            let report = evolve::bench::run(BenchConfig {
                entrants: parse_entrants(&bots, &opponents),
                preset,
                seconds,
                threads: threads.unwrap_or_else(rayon::current_num_threads),
            })
            .unwrap_or_else(|e| panic!("{e}"));
            print!("{report}");
        }
        ArenaCommand::DumpGenome { spec, out } => {
            let spec = BotSpec::parse(&spec).unwrap_or_else(|e| panic!("{e}"));
            let genome = match spec {
                BotSpec::Genome(g) => g,
                BotSpec::Current
                | BotSpec::BaselineV0
                | BotSpec::Competitor(_)
                | BotSpec::Evolved { .. }
                | BotSpec::HofPrev1
                | BotSpec::HofPrev2 => BotGenome::default(),
            };
            if let Some(parent) = out.parent() {
                if !parent.as_os_str().is_empty() {
                    let _ = fs::create_dir_all(parent);
                }
            }
            let json = serde_json::to_string_pretty(&genome).expect("serialize genome");
            fs::write(&out, json).expect("write genome");
            println!("Wrote genome '{}' to {}", genome.name, out.display());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::CommandFactory;

    #[test]
    fn clap_cli_definition_is_valid() {
        Cli::command().debug_assert();
    }

    #[test]
    fn arena_subcommands_parse_cleanly() {
        assert!(matches!(
            Cli::try_parse_from([
                "rts-arena",
                "eval",
                "--a",
                "current",
                "--b",
                "baseline",
                "--mode",
                "2v2",
                "--suite",
                "mini",
                "--income",
                "12.5",
                "--max-mins",
                "15",
                "--dump-losses",
                "2",
                "--json-out",
                "out.json",
            ])
            .unwrap()
            .command,
            ArenaCommand::Eval {
                dump_losses: 2,
                run: CommonRunArgs {
                    mode: MatchMode::TwoVsTwo,
                    suite: EvalSuite::Mini,
                    max_mins: 15,
                    ..
                },
                ..
            }
        ));

        assert!(matches!(
            Cli::try_parse_from([
                "rts-arena",
                "trace",
                "--a",
                "bot:opus_med",
                "--b",
                "bot:sonnet_high",
                "--seed",
                "105",
                "--interval",
                "60",
            ])
            .unwrap()
            .command,
            ArenaCommand::Trace {
                seed: 105,
                biome: None,
                map_size: None,
                interval: 60,
                ..
            }
        ));

        assert_eq!(
            EvalSuite::lookup_seed_defaults(101, None),
            Some((MapBiome::TemperateTown, 256))
        );
        assert_eq!(
            EvalSuite::lookup_seed_defaults(105, None),
            Some((MapBiome::DesertIndustrial, 192))
        );
        assert_eq!(
            EvalSuite::lookup_seed_defaults(114, None),
            Some((MapBiome::UrbanRiver, 320))
        );
        assert_eq!(
            EvalSuite::lookup_seed_defaults(10719, None),
            Some((MapBiome::DesertIndustrial, 192))
        );
        assert_eq!(
            EvalSuite::lookup_seed_defaults(10783, None),
            Some((MapBiome::UrbanRiver, 320))
        );
        assert_eq!(
            EvalSuite::lookup_seed_defaults(105, Some(EvalSuite::Fast)),
            Some((MapBiome::SnowyAlpine, 256))
        );
        assert_eq!(EvalSuite::lookup_seed_defaults(42, None), None);

        assert!(matches!(
            Cli::try_parse_from([
                "rts-arena",
                "league",
                "--entrants",
                "baseline,current",
                "--suite",
                "val",
                "--md-out",
                "league.md",
            ])
            .unwrap()
            .command,
            ArenaCommand::League {
                run: CommonRunArgs {
                    suite: EvalSuite::Val,
                    ..
                },
                ..
            }
        ));

        assert!(matches!(
            Cli::try_parse_from([
                "rts-arena",
                "tournament",
                "--round",
                "3",
                "--include-anchors",
                "--include-hof",
                "--mode",
                "1v1",
            ])
            .unwrap()
            .command,
            ArenaCommand::Tournament {
                round: 3,
                include_anchors: true,
                include_hof: true,
                ..
            }
        ));

        assert!(matches!(
            Cli::try_parse_from(["rts-arena", "tournament", "--round", "10"])
                .unwrap()
                .command,
            ArenaCommand::Tournament {
                round: 10,
                include_anchors: false,
                include_hof: true,
                ..
            }
        ));

        assert!(matches!(
            Cli::try_parse_from(["rts-arena", "tournament", "--include-hof=false"])
                .unwrap()
                .command,
            ArenaCommand::Tournament {
                include_hof: false,
                ..
            }
        ));

        assert!(matches!(
            Cli::try_parse_from([
                "rts-arena",
                "evolve",
                "--bot",
                "sonnet_high",
                "--round",
                "11",
                "--opponents",
                "bot:neon_high,hof:prev1",
                "--threads",
                "64",
                "--resume",
            ])
            .unwrap()
            .command,
            ArenaCommand::Evolve {
                round: 11,
                preset: Preset::Standard,
                resume: true,
                threads: Some(64),
                opponents,
                ..
            } if opponents.len() == 2
        ));

        assert!(matches!(
            Cli::try_parse_from(["rts-arena", "bench-evolve", "--bots", "x", "--opponents", "a,b"])
                .unwrap()
                .command,
            ArenaCommand::BenchEvolve {
                preset: Preset::Standard,
                seconds: 60,
                opponents,
                ..
            } if opponents.len() == 2
        ));

        let names = |s: &str| s.split(',').map(String::from).collect::<Vec<_>>();
        let entrants = parse_entrants(
            &names("sonnet_high,opus_med"),
            &names("bot:opus_med,bot:sonnet_high,baseline"),
        );
        let labels = |e: &Entrant| e.opponents.iter().map(BotSpec::label).collect::<Vec<_>>();
        assert_eq!(entrants[0].bot, CompetitorId::SonnetHigh);
        assert_eq!(labels(&entrants[0]), ["opus_med", "baseline_v0"]);
        assert_eq!(labels(&entrants[1]), ["sonnet_high", "baseline_v0"]);

        // Evolution seeds must not be mistaken for round seeds.
        assert_eq!(
            EvalSuite::lookup_seed_defaults(1_110_003, None),
            Some((MapBiome::UrbanRiver, 320))
        );

        assert!(matches!(
            Cli::try_parse_from([
                "rts-arena",
                "dump-genome",
                "--spec",
                "current",
                "--out",
                "genome.json",
            ])
            .unwrap()
            .command,
            ArenaCommand::DumpGenome { .. }
        ));
    }
}
