//! Predicts how fast `evolve` runs on this machine (`rts-arena bench-evolve`).
//!
//! First every core plays real games at once, which gives the length of a game while the cores
//! compete for cache and memory. Then the searches and gates run through the real scheduler with
//! short sleeps in place of games. That shows the time lost when cores wait for the last games of
//! a batch, which grows with the number of cores.

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{mpsc, Arc};
use std::thread;
use std::time::{Duration, Instant};

use super::*;

/// First seed of the benchmark's maps, away from those `evolve` uses.
const BENCH_SEEDS: u64 = 3_000_000;
/// Games per bot to measure at least: both modes on all four map types.
const MIN_GAMES: usize = 8;
/// Length of the rehearsal if every core stayed busy.
const REHEARSAL_SECONDS: f64 = 8.0;
/// Warn if the games got less than this share of the CPU time they could use.
const SHARED_CPU_WARNING: f64 = 0.95;

pub struct BenchConfig {
    /// Bots without genes are left out, as `evolve` skips them.
    pub entrants: Vec<Entrant>,
    pub preset: Preset,
    pub seconds: u64,
    pub threads: usize,
}

#[derive(Debug, Clone, Copy)]
struct Sample {
    bot: usize,
    case: Case,
    seconds: f64,
    /// CPU time the game got; `None` where the system does not report it.
    cpu_seconds: Option<f64>,
}

/// The benchmark's `index`-th game. Any run of games has an even mix of modes and map types.
fn bench_case(index: usize, opponents: usize) -> Case {
    let (map, cycle) = (index / 2 % 4, index / 8);
    Case {
        opponent: (map + cycle) % opponents,
        mode: MODES[index % 2],
        seed: BENCH_SEEDS + (index / 2) as u64,
        swapped: (index % 2 + cycle) % 2 == 1,
    }
}

fn thread_cpu_seconds() -> Option<f64> {
    let stat = fs::read_to_string("/proc/thread-self/schedstat").ok()?;
    let nanos: f64 = stat.split_whitespace().next()?.parse().ok()?;
    Some(nanos / 1e9)
}

/// Plays games on `threads` threads. Games started in the first `seconds` are measured; after
/// that the threads keep playing until those have finished, so that all of them see full load.
fn measure(
    entrants: &[Entrant],
    genomes: Vec<Vec<Vec<f32>>>,
    seconds: u64,
    threads: usize,
) -> Vec<Sample> {
    let bots: Arc<Vec<_>> = Arc::new(entrants.iter().cloned().zip(genomes).collect());
    let next = Arc::new(AtomicUsize::new(0));
    let stop = Arc::new(AtomicBool::new(false));
    let (sender, samples) = mpsc::channel();
    let limit = Duration::from_secs(seconds);
    let started = Instant::now();
    for _ in 0..threads {
        let (bots, next, stop) = (bots.clone(), next.clone(), stop.clone());
        let mut sender = Some(sender.clone());
        // Not joined: games cannot be cut short, and the unmeasured ones do not matter.
        thread::spawn(move || {
            while !stop.load(Ordering::Relaxed) {
                let index = next.fetch_add(1, Ordering::Relaxed);
                if index >= MIN_GAMES * bots.len() && started.elapsed() >= limit {
                    sender = None;
                }
                // Each bot in turn plays one game of every kind.
                let bot = index / MIN_GAMES % bots.len();
                let index = index / MIN_GAMES / bots.len() * MIN_GAMES + index % MIN_GAMES;
                let (entrant, genomes) = &bots[bot];
                let case = bench_case(index, entrant.opponents.len());
                let cpu_before = thread_cpu_seconds();
                let game_started = Instant::now();
                entrant.play(&genomes[index % genomes.len()], case);
                if let Some(sender) = &sender {
                    let cpu = cpu_before.and_then(|b| Some(thread_cpu_seconds()? - b));
                    let _ = sender.send(Sample {
                        bot,
                        case,
                        seconds: game_started.elapsed().as_secs_f64(),
                        cpu_seconds: cpu,
                    });
                }
            }
        });
    }
    drop(sender);
    let samples = samples.iter().collect();
    stop.store(true, Ordering::Relaxed);
    samples
}

/// Mean game length over an even mix of bots and of `modes`, and its standard error.
fn mean_seconds(samples: &[Sample], bots: usize, modes: &[MatchMode]) -> (f64, f64) {
    let groups = (bots * modes.len()) as f64;
    let (mut mean, mut variance) = (0.0, 0.0);
    for bot in 0..bots {
        for &mode in modes {
            let times: Vec<f64> = samples
                .iter()
                .filter(|s| s.bot == bot && s.case.mode == mode)
                .map(|s| s.seconds)
                .collect();
            let n = times.len() as f64;
            let average = times.iter().sum::<f64>() / n;
            let squares: f64 = times.iter().map(|t| (t - average).powi(2)).sum();
            mean += average / groups;
            variance += squares / (n - 1.0) / n / groups.powi(2);
        }
    }
    (mean, variance.sqrt())
}

/// Runs all searches and gates with sleeps, `1 / speedup` as long as the measured games. Returns
/// each bot's number of games and the minutes after which it is done.
fn rehearse(cfg: &BenchConfig, samples: &[Sample], speedup: f64) -> Vec<(usize, f64)> {
    let play = |bot: usize, genome: &[f32], case: Case| {
        // A measured game of the same bot, mode and map type; which one depends on the job alone.
        let similar: Vec<&Sample> = samples
            .iter()
            .filter(|s| (s.bot, s.case.mode, s.case.seed % 4) == (bot, case.mode, case.seed % 4))
            .collect();
        let mut hasher = DefaultHasher::new();
        genome.iter().for_each(|v| v.to_bits().hash(&mut hasher));
        (case.seed, case.swapped).hash(&mut hasher);
        let sample = similar[Rng(hasher.finish()).below(similar.len())];
        thread::sleep(Duration::from_secs_f64(sample.seconds / speedup));
        0.5
    };
    let (generations, gate_seeds) = cfg.preset.budget();
    let started = Instant::now();
    share_cores(cfg.threads, cfg.entrants.len(), &play, |i, play| {
        let Entrant { bot, opponents } = &cfg.entrants[i];
        let games = AtomicUsize::new(0);
        let play = |jobs: &[(&[f32], Case)]| {
            games.fetch_add(jobs.len(), Ordering::Relaxed);
            play(jobs)
        };
        let mut search = first_generation(*bot);
        for generation in 0..generations {
            let block = search_block(0, generation, opponents.len());
            search.run_generation(bot.genes(), generations, &block, &play);
        }
        let cases = gate_cases(0, gate_seeds, opponents.len());
        let genome = |i: usize| search.population[i].genome.as_slice();
        play(&gate_jobs(genome(0), genome(1), &cases));
        let minutes = started.elapsed().as_secs_f64() * speedup / 60.0;
        (games.into_inner(), minutes)
    })
}

fn first_generation(bot: CompetitorId) -> Search {
    let seeds = vec![bot.shipped_genome(), bot.default_genome()];
    Search::new(bot.genes(), seeds, 1)
}

/// Benchmarks this machine and returns the report.
pub fn run(mut cfg: BenchConfig) -> Result<String, String> {
    cfg.entrants.retain(|e| !e.bot.genes().is_empty());
    if cfg.entrants.is_empty() {
        return Err("None of the bots has genes to evolve".to_string());
    }
    if cfg
        .entrants
        .iter()
        .any(|e| e.opponents.is_empty() || e.opponents.len() > 16)
    {
        return Err("Expected 1 to 16 opponents".to_string());
    }
    let names: Vec<&str> = cfg.entrants.iter().map(|e| e.bot.as_str()).collect();
    println!(
        "Playing games of {} on {} threads for {} s, then until they finish...",
        names.join(", "),
        cfg.threads,
        cfg.seconds
    );
    let genomes = cfg
        .entrants
        .iter()
        .map(|e| {
            let population = first_generation(e.bot).population;
            population.into_iter().map(|c| c.genome).collect()
        })
        .collect();
    let samples = measure(&cfg.entrants, genomes, cfg.seconds, cfg.threads);
    let (mean, _) = mean_seconds(&samples, cfg.entrants.len(), &MODES);
    let (generations, gate_seeds) = cfg.preset.budget();
    let games_per_opponent =
        MODES.len() * (generations * (POPULATION + SURVIVORS) + gate_seeds * 4);
    let opponents: usize = cfg.entrants.iter().map(|e| e.opponents.len()).sum();
    let ideal_seconds = (opponents * games_per_opponent) as f64 * mean / cfg.threads as f64;
    // At least 1, so that sleeps are never longer than the games they stand for.
    let speedup = (ideal_seconds / REHEARSAL_SECONDS).max(1.0);
    let runs = rehearse(&cfg, &samples, speedup);
    Ok(report(&cfg, &samples, &runs))
}

fn report(cfg: &BenchConfig, samples: &[Sample], runs: &[(usize, f64)]) -> String {
    let bots = cfg.entrants.len();
    let (mean, error) = mean_seconds(samples, bots, &MODES);
    let full_speed = cfg.threads as f64 * 60.0 / mean;
    let games: usize = runs.iter().map(|r| r.0).sum();
    let minutes = runs.iter().map(|r| r.1).fold(0.0, f64::max);
    let rate = games as f64 / minutes;
    let mut out = format!("\nMeasured {} games:", samples.len());
    for mode in MODES {
        let seconds = mean_seconds(samples, bots, &[mode]).0;
        let _ = write!(out, " {} {seconds:.1} s,", mode.label());
    }
    let _ = writeln!(out, " average {mean:.1} s per game");
    let _ = writeln!(out, "With every core busy: {full_speed:.1} games/min");
    let _ = writeln!(out, "\nPredicted `evolve` run:");
    for (entrant, (games, minutes)) in cfg.entrants.iter().zip(runs) {
        let bot = entrant.bot.as_str();
        let _ = writeln!(
            out,
            "  {bot:<14} {games:>5} games, done after {minutes:>6.1} min"
        );
    }
    let _ = writeln!(
        out,
        "\nPREDICTION: {rate:.1} games/min (+/- {:.0}%), {minutes:.0} min in all, cores {:.0}% busy",
        error / mean * 100.0,
        (rate / full_speed * 100.0).min(100.0)
    );
    let cpu: Option<f64> = samples.iter().map(|s| s.cpu_seconds).sum();
    let share = cpu.map(|cpu| cpu / samples.iter().map(|s| s.seconds).sum::<f64>());
    if let Some(share) = share.filter(|&s| s < SHARED_CPU_WARNING) {
        let _ = writeln!(
            out,
            "Warning: the games got only {:.0}% of the CPU time; other programs or a CPU limit \
             slowed them down",
            share * 100.0
        );
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn every_start_of_the_game_list_is_balanced() {
        for opponents in 1..=6 {
            let cases: Vec<Case> = (0..8 * opponents)
                .map(|i| bench_case(i, opponents))
                .collect();
            for block in cases.chunks(MIN_GAMES) {
                let kinds: BTreeSet<_> =
                    block.iter().map(|c| (c.mode.label(), c.seed % 4)).collect();
                assert_eq!(kinds.len(), 8);
            }
            // Every opponent meets every mode and map type.
            let all: BTreeSet<_> = cases
                .iter()
                .map(|c| (c.mode.label(), c.seed % 4, c.opponent))
                .collect();
            assert_eq!(all.len(), 8 * opponents);
        }
    }

    #[test]
    fn rehearsal_shows_cores_waiting_for_the_end_of_a_batch() {
        let entrant = Entrant {
            bot: CompetitorId::SonnetHigh,
            opponents: vec![BotSpec::BaselineV0; 5],
        };
        let cfg = BenchConfig {
            entrants: vec![entrant; 2],
            preset: Preset::Standard,
            seconds: 0,
            threads: 64,
        };
        let samples: Vec<Sample> = (0..2 * MIN_GAMES)
            .map(|i| Sample {
                bot: i / MIN_GAMES,
                case: bench_case(i % MIN_GAMES, 5),
                seconds: 6.0,
                cpu_seconds: None,
            })
            .collect();
        for (games, minutes) in rehearse(&cfg, &samples, 600.0) {
            assert_eq!(games, 1120);
            // On 64 threads, 160 games take the time of three and 40 more take that of one,
            // although 200 / 64 is only 3.1. The gate's 320 games take five.
            assert!(minutes >= (4.0 * 4.0 + 5.0) * 0.1, "{minutes}");
        }
    }
}
