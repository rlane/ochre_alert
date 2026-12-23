//! Predicts how fast `evolve` runs on this machine (`rts-arena bench-evolve`).
//!
//! First every core plays real games at once, which gives the length of a game while the cores
//! compete for cache and memory. Then the search and gate run through the real scheduler with
//! short sleeps in place of games. That shows the time lost when cores wait for the last games of
//! a batch, which grows with the number of cores.

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{mpsc, Arc};
use std::thread;
use std::time::{Duration, Instant};

use super::*;

/// First seed of the benchmark's maps, away from those `evolve` uses.
const BENCH_SEEDS: u64 = 3_000_000;
/// Both modes on all four map types.
const MIN_GAMES: usize = 8;
/// Length of the rehearsal if every core stayed busy.
const REHEARSAL_SECONDS: f64 = 8.0;
/// Warn if the games got less than this share of the CPU time they could use.
const SHARED_CPU_WARNING: f64 = 0.95;

pub struct BenchConfig {
    pub bot: CompetitorId,
    pub preset: Preset,
    pub opponents: Vec<BotSpec>,
    pub seconds: u64,
}

#[derive(Debug, Clone, Copy)]
struct Sample {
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

/// Plays games on `threads` threads. Games started in the first `cfg.seconds` are measured; after
/// that the threads keep playing until those have finished, so that all of them see full load.
fn measure(cfg: &BenchConfig, genomes: Vec<Vec<f32>>, threads: usize) -> Vec<Sample> {
    let shared = Arc::new((genomes, cfg.opponents.clone()));
    let next = Arc::new(AtomicUsize::new(0));
    let stop = Arc::new(AtomicBool::new(false));
    let (sender, samples) = mpsc::channel();
    let (bot, limit) = (cfg.bot, Duration::from_secs(cfg.seconds));
    let started = Instant::now();
    for _ in 0..threads {
        let (shared, next, stop) = (shared.clone(), next.clone(), stop.clone());
        let mut sender = Some(sender.clone());
        // Not joined: games cannot be cut short, and the unmeasured ones do not matter.
        thread::spawn(move || {
            let (genomes, opponents) = &*shared;
            while !stop.load(Ordering::Relaxed) {
                let index = next.fetch_add(1, Ordering::Relaxed);
                if index >= MIN_GAMES && started.elapsed() >= limit {
                    sender = None;
                }
                let case = bench_case(index, opponents.len());
                let cpu_before = thread_cpu_seconds();
                let game_started = Instant::now();
                play_game(bot, opponents, &genomes[index % genomes.len()], case);
                if let Some(sender) = &sender {
                    let cpu = cpu_before.and_then(|b| Some(thread_cpu_seconds()? - b));
                    let _ = sender.send(Sample {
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

/// Mean game length over an even mix of modes, and its standard error.
fn mean_seconds(samples: &[Sample]) -> (f64, f64) {
    let (mut mean, mut variance) = (0.0, 0.0);
    for mode in MODES {
        let (m, v) = mode_seconds(samples, mode);
        mean += m / MODES.len() as f64;
        variance += v / (MODES.len() as f64).powi(2);
    }
    (mean, variance.sqrt())
}

/// Mean game length in one mode, and the variance of that mean.
fn mode_seconds(samples: &[Sample], mode: MatchMode) -> (f64, f64) {
    let times: Vec<f64> = samples
        .iter()
        .filter(|s| s.case.mode == mode)
        .map(|s| s.seconds)
        .collect();
    let n = times.len() as f64;
    let mean = times.iter().sum::<f64>() / n;
    let squares: f64 = times.iter().map(|t| (t - mean).powi(2)).sum();
    (mean, squares / (n - 1.0) / n)
}

/// Games and minutes of one step of a run.
struct Step {
    name: String,
    games: usize,
    minutes: f64,
}

/// Runs the search and the gate with sleeps, `1 / speedup` as long as the measured games.
fn rehearse(
    cfg: &BenchConfig,
    genes: &[Gene],
    mut search: Search,
    samples: &[Sample],
    speedup: f64,
) -> Vec<Step> {
    let played = AtomicUsize::new(0);
    let play = |jobs: &[(&[f32], Case)]| {
        played.fetch_add(jobs.len(), Ordering::Relaxed);
        run_batch(jobs, |genome, case| {
            // A measured game of the same mode and map type; which one depends on the job alone.
            let similar: Vec<&Sample> = samples
                .iter()
                .filter(|s| s.case.mode == case.mode && s.case.seed % 4 == case.seed % 4)
                .collect();
            let mut hasher = DefaultHasher::new();
            genome.iter().for_each(|v| v.to_bits().hash(&mut hasher));
            (case.seed, case.swapped).hash(&mut hasher);
            let sample = similar[Rng(hasher.finish()).below(similar.len())];
            thread::sleep(Duration::from_secs_f64(sample.seconds / speedup));
            0.5
        })
    };
    let (generations, gate_seeds) = cfg.preset.budget();
    let opponents = cfg.opponents.len();
    let mut steps = Vec::new();
    let mut step = |name: String, run: &mut dyn FnMut()| {
        let started = Instant::now();
        run();
        steps.push(Step {
            name,
            games: played.swap(0, Ordering::Relaxed),
            minutes: started.elapsed().as_secs_f64() * speedup / 60.0,
        });
    };
    for generation in 0..generations {
        let block = search_block(0, generation, opponents);
        step(format!("generation {}", generation + 1), &mut || {
            search.run_generation(genes, generations, &block, &play);
        });
    }
    let cases = gate_cases(0, gate_seeds, opponents);
    let genome = |i: usize| search.population[i].genome.as_slice();
    step("gate".to_string(), &mut || {
        play(&gate_jobs(genome(0), genome(1), &cases));
    });
    steps
}

/// Benchmarks this machine and returns the report.
pub fn run(cfg: &BenchConfig) -> Result<String, String> {
    let genes = cfg.bot.genes();
    if genes.is_empty() {
        return Err(format!("{} has no genes to evolve", cfg.bot.as_str()));
    }
    if cfg.opponents.is_empty() || cfg.opponents.len() > 16 {
        return Err("Expected 1 to 16 opponents".to_string());
    }
    // The pool `evolve` uses: one thread per available core, or $RAYON_NUM_THREADS.
    let threads = rayon::current_num_threads();
    println!(
        "Playing {} games on {threads} threads for {} s, then until they finish...",
        cfg.bot.as_str(),
        cfg.seconds
    );
    let seeds = vec![cfg.bot.shipped_genome(), cfg.bot.default_genome()];
    let search = Search::new(genes, seeds, 1);
    let genomes = search.population.iter().map(|c| c.genome.clone()).collect();
    let samples = measure(cfg, genomes, threads);
    let (mean, error) = mean_seconds(&samples);
    let (generations, gate_seeds) = cfg.preset.budget();
    let budget = cfg.opponents.len()
        * MODES.len()
        * (generations * (POPULATION + SURVIVORS) + gate_seeds * 4);
    // At least 1, so that sleeps are never longer than the games they stand for.
    let ideal_seconds = budget as f64 * mean / threads as f64;
    let speedup = (ideal_seconds / REHEARSAL_SECONDS).max(1.0);
    let steps = rehearse(cfg, genes, search, &samples, speedup);
    Ok(report(threads, &samples, (mean, error), &steps))
}

fn report(threads: usize, samples: &[Sample], (mean, error): (f64, f64), steps: &[Step]) -> String {
    let full_speed = threads as f64 * 60.0 / mean;
    let games: usize = steps.iter().map(|s| s.games).sum();
    let minutes: f64 = steps.iter().map(|s| s.minutes).sum();
    let rate = games as f64 / minutes;
    let mut out = format!("\nMeasured {} games on {threads} threads:", samples.len());
    for mode in MODES {
        let seconds = mode_seconds(samples, mode).0;
        let _ = write!(out, " {} {seconds:.1} s,", mode.label());
    }
    let _ = writeln!(out, " average {mean:.1} s per game");
    let _ = writeln!(out, "With every core busy: {full_speed:.1} games/min");
    let _ = writeln!(out, "\nPredicted `evolve` run ({games} games for one bot):");
    for s in steps {
        let _ = writeln!(
            out,
            "  {:<13} {:>5} games {:>7.1} min  {:>7.1} games/min",
            s.name,
            s.games,
            s.minutes,
            s.games as f64 / s.minutes
        );
    }
    let _ = writeln!(
        out,
        "\nPREDICTION: {rate:.1} games/min (+/- {:.0}%), {minutes:.0} min per bot, cores {:.0}% busy",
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
        let cfg = BenchConfig {
            bot: CompetitorId::SonnetHigh,
            preset: Preset::Standard,
            opponents: vec![BotSpec::BaselineV0; 5],
            seconds: 0,
        };
        let genes = cfg.bot.genes();
        let samples: Vec<Sample> = (0..MIN_GAMES)
            .map(|i| Sample {
                case: bench_case(i, 5),
                seconds: 6.0,
                cpu_seconds: None,
            })
            .collect();
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(64)
            .build()
            .unwrap();
        let search = Search::new(genes, vec![cfg.bot.shipped_genome()], 1);
        let steps = pool.install(|| rehearse(&cfg, genes, search, &samples, 600.0));
        assert_eq!(steps.iter().map(|s| s.games).sum::<usize>(), 1120);
        // 160 games on 64 threads take the time of three games and 40 more take one, although
        // 200 / 64 is only 3.1. The gate's 320 games take five.
        for (step, rounds) in steps.iter().zip([4.0, 4.0, 4.0, 4.0, 5.0]) {
            assert!(step.minutes >= rounds * 0.1, "{}", step.name);
        }
    }
}
