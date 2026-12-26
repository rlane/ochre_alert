//! Genetic search over a competitor's genome (`rts-arena evolve`).
//!
//! Every generation plays all genomes on the same fresh block of games, re-tests the best few with
//! sides swapped, and breeds the next generation from them. The best genome then has to beat the
//! shipped one on held-out maps before it is written to the bot's `genome.json`.
//! See `docs/AI_GENOME_EVOLUTION.md`.

pub mod bench;
mod cores;

use std::collections::hash_map::DefaultHasher;
use std::fmt::Write as _;
use std::fs;
use std::hash::{Hash, Hasher};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

use rts_ai::gene::{decode_all, Gene, GenomeFile};
use serde::{Deserialize, Serialize};

use self::cores::share_cores;
use crate::policy::{BotSpec, EvolvableTarget};
use crate::runner::{
    evolution_map, run_single_match, MatchMode, RunOptions, GATE_SEEDS, SEARCH_SEEDS,
};

const POPULATION: usize = 16;
const SURVIVORS: usize = 4;
const MODES: [MatchMode; 2] = [MatchMode::OneVsOne, MatchMode::TwoVsTwo];
/// Chance that a child mixes two parents instead of copying one.
const CROSSOVER_CHANCE: f32 = 0.5;
const MUTATION_CHANCE: f32 = 0.3;
/// Mutation step (standard deviation) in the first and last generation.
const MUTATION_STEP: (f32, f32) = (0.30, 0.15);
/// Games' worth of the generation's mean mixed into every ranking score.
const PRIOR_GAMES: f32 = 10.0;
/// Lead over the shipped genome needed for acceptance, in standard errors.
/// `1.25 SE` cuts pure-noise false positives from ~31% (at 0.5 SE) down to ~10.5%.
const GATE_STANDARD_ERRORS: f32 = 1.25;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Preset {
    Standard,
    Long,
    Overnight,
}

impl Preset {
    pub fn parse(s: &str) -> Result<Self, String> {
        match s {
            "standard" => Ok(Self::Standard),
            "long" => Ok(Self::Long),
            "overnight" => Ok(Self::Overnight),
            _ => Err(format!(
                "Unknown preset '{s}'. Expected: standard, long, overnight"
            )),
        }
    }

    /// `(generations, gate seeds per opponent and mode)`.
    fn budget(self) -> (usize, usize) {
        match self {
            Self::Standard => (4, 8),
            Self::Long => (8, 8),
            Self::Overnight => (12, 16),
        }
    }
}

/// A bot to evolve and the bots it plays against.
#[derive(Debug, Clone)]
pub struct Entrant {
    pub bot: EvolvableTarget,
    pub opponents: Vec<BotSpec>,
}

impl Entrant {
    fn play(&self, genome: &[f32], case: Case) -> f32 {
        play_game(self.bot, &self.opponents, genome, case)
    }
}

pub struct EvolveConfig {
    pub entrants: Vec<Entrant>,
    pub round: u32,
    pub preset: Preset,
    pub state_dir: PathBuf,
    /// Where to write an accepted genome instead of the bot's own `genome.json`.
    pub genome_path: Option<PathBuf>,
    pub resume: bool,
    /// Number of games to play at once.
    pub threads: usize,
}

/// One game for the bot under test. Playing it again gives the same score.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Case {
    opponent: usize,
    mode: MatchMode,
    seed: u64,
    swapped: bool,
}

/// Plays each `(genome, case)` and returns the genome's score in `[0, 1]`.
type Play<'a> = dyn Fn(&[(&[f32], Case)]) -> Vec<f32> + 'a;

/// SplitMix64; its whole state is one number, so a checkpoint can store it.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Uniform in `[0, 1)`.
    fn unit(&mut self) -> f32 {
        (self.next() >> 40) as f32 / (1u64 << 24) as f32
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }

    fn gaussian(&mut self) -> f32 {
        let radius = (-2.0 * (1.0 - self.unit()).ln()).sqrt();
        radius * (std::f32::consts::TAU * self.unit()).cos()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Candidate {
    genome: Vec<f32>,
    total: f32,
    games: u32,
}

impl Candidate {
    fn new(genome: Vec<f32>) -> Self {
        Self {
            genome,
            total: 0.0,
            games: 0,
        }
    }

    fn mean(&self) -> f32 {
        self.total / self.games.max(1) as f32
    }

    /// Mean score pulled toward the generation's mean, so a lucky first block does not win.
    fn rank_score(&self, generation_mean: f32) -> f32 {
        (self.total + PRIOR_GAMES * generation_mean) / (self.games as f32 + PRIOR_GAMES)
    }
}

/// Search state between generations.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct Search {
    generation: usize,
    /// Best first once a generation has been played.
    population: Vec<Candidate>,
    rng: Rng,
}

impl Search {
    /// Starts from `seeds` (the shipped genome first) and fills up with mutations of the first.
    fn new(genes: &[Gene], seeds: Vec<Vec<f32>>, rng_seed: u64) -> Self {
        let mut search = Self {
            generation: 0,
            population: Vec::new(),
            rng: Rng(rng_seed),
        };
        for genome in seeds {
            if !search.contains(genes, &genome) {
                search.population.push(Candidate::new(genome));
            }
        }
        let shipped = search.population[0].genome.clone();
        search.fill(genes, |rng| mutate(rng, &shipped, MUTATION_STEP.0));
        search
    }

    /// True if some candidate decodes to the same constants, and so plays identically.
    fn contains(&self, genes: &[Gene], genome: &[f32]) -> bool {
        let values = decode_all(genes, genome);
        self.population
            .iter()
            .any(|c| decode_all(genes, &c.genome) == values)
    }

    fn fill(&mut self, genes: &[Gene], mut child: impl FnMut(&mut Rng) -> Vec<f32>) {
        // With a few integer genes there may not be enough distinct genomes; accept repeats then.
        let mut tries = 0;
        while self.population.len() < POPULATION {
            let genome = child(&mut self.rng);
            tries += 1;
            if tries > 1000 || !self.contains(genes, &genome) {
                self.population.push(Candidate::new(genome));
            }
        }
    }

    fn breed(&mut self, genes: &[Gene], generations: usize) {
        let progress = self.generation as f32 / (generations - 1).max(1) as f32;
        let step = MUTATION_STEP.0 + (MUTATION_STEP.1 - MUTATION_STEP.0) * progress;
        let parents: Vec<Vec<f32>> = self.population.iter().map(|c| c.genome.clone()).collect();
        self.fill(genes, |rng| {
            let mut child = parents[rng.below(parents.len())].clone();
            if rng.unit() < CROSSOVER_CHANCE {
                let other = &parents[rng.below(parents.len())];
                for (value, &theirs) in child.iter_mut().zip(other) {
                    if rng.unit() < 0.5 {
                        *value = theirs;
                    }
                }
            }
            mutate(rng, &child, step)
        });
    }

    fn run_generation(&mut self, genes: &[Gene], generations: usize, block: &[Case], play: &Play) {
        if self.generation > 0 {
            self.breed(genes, generations);
        }
        play_block(&mut self.population, block, play);
        let mean = self.population.iter().map(|c| c.total).sum::<f32>()
            / self.population.iter().map(|c| c.games).sum::<u32>() as f32;
        let sort = |population: &mut Vec<Candidate>| {
            population.sort_by(|a, b| b.rank_score(mean).total_cmp(&a.rank_score(mean)));
        };
        sort(&mut self.population);
        self.population.truncate(SURVIVORS);
        let mirrored: Vec<Case> = block
            .iter()
            .map(|c| Case {
                swapped: !c.swapped,
                ..*c
            })
            .collect();
        play_block(&mut self.population, &mirrored, play);
        sort(&mut self.population);
        self.generation += 1;
    }
}

fn mutate(rng: &mut Rng, genome: &[f32], step: f32) -> Vec<f32> {
    let mut child = genome.to_vec();
    let forced = rng.below(child.len());
    for (i, value) in child.iter_mut().enumerate() {
        if rng.unit() < MUTATION_CHANCE || i == forced {
            *value = (*value + rng.gaussian() * step).clamp(0.0, 1.0);
        }
    }
    child
}

fn play_block(population: &mut [Candidate], block: &[Case], play: &Play) {
    let jobs: Vec<(&[f32], Case)> = population
        .iter()
        .flat_map(|c| block.iter().map(|&case| (c.genome.as_slice(), case)))
        .collect();
    let scores = play(&jobs);
    for (candidate, scores) in population.iter_mut().zip(scores.chunks(block.len())) {
        candidate.total += scores.iter().sum::<f32>();
        candidate.games += scores.len() as u32;
    }
}

/// One game per opponent and mode. Over four generations each pairing visits all four map types.
fn search_block(round: u32, generation: usize, opponents: usize) -> Vec<Case> {
    let mut cases = Vec::new();
    for (m, mode) in MODES.into_iter().enumerate() {
        for opponent in 0..opponents {
            let index = generation * 40 + generation % 4 + m * opponents + opponent;
            cases.push(Case {
                opponent,
                mode,
                seed: SEARCH_SEEDS + u64::from(round) * 10_000 + index as u64,
                swapped: (opponent + m + generation / 4) % 2 == 1,
            });
        }
    }
    cases
}

/// Held-out games: `seeds` maps per opponent and mode, each played from both sides.
fn gate_cases(round: u32, seeds: usize, opponents: usize) -> Vec<Case> {
    let mut cases = Vec::new();
    for (m, mode) in MODES.into_iter().enumerate() {
        for opponent in 0..opponents {
            for s in 0..seeds {
                let index = (m * opponents + opponent) * seeds + s;
                let seed = GATE_SEEDS + u64::from(round) * 10_000 + index as u64;
                cases.extend([false, true].map(|swapped| Case {
                    opponent,
                    mode,
                    seed,
                    swapped,
                }));
            }
        }
    }
    cases
}

fn gate_jobs<'a>(
    shipped: &'a [f32],
    candidate: &'a [f32],
    cases: &[Case],
) -> Vec<(&'a [f32], Case)> {
    [shipped, candidate]
        .into_iter()
        .flat_map(|genome| cases.iter().map(move |&case| (genome, case)))
        .collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
struct ModeGateStats {
    shipped: f32,
    candidate: f32,
    standard_error: f32,
    games: usize,
}

impl ModeGateStats {
    fn new(shipped: &[f32], candidate: &[f32]) -> Self {
        let n = shipped.len() as f32;
        let mean = |scores: &[f32]| scores.iter().sum::<f32>() / n;
        let (a, b) = (mean(shipped), mean(candidate));
        let se = if shipped.len() > 1 {
            let squares: f32 = shipped
                .iter()
                .zip(candidate)
                .map(|(s, c)| (c - s - (b - a)).powi(2))
                .sum();
            (squares / (n - 1.0) / n).sqrt()
        } else {
            0.0
        };
        Self {
            shipped: a,
            candidate: b,
            standard_error: se,
            games: shipped.len(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
struct GateResult {
    shipped: f32,
    candidate: f32,
    /// Standard error of the difference, from the game-by-game differences.
    standard_error: f32,
    games: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    mode_1v1: Option<ModeGateStats>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    mode_2v2: Option<ModeGateStats>,
}

impl GateResult {
    fn new(shipped: &[f32], candidate: &[f32]) -> Self {
        let stats = ModeGateStats::new(shipped, candidate);
        Self {
            shipped: stats.shipped,
            candidate: stats.candidate,
            standard_error: stats.standard_error,
            games: stats.games,
            mode_1v1: None,
            mode_2v2: None,
        }
    }

    fn from_cases(cases: &[Case], shipped: &[f32], candidate: &[f32]) -> Self {
        let mut res = Self::new(shipped, candidate);
        let split_mode = |target: MatchMode| -> Option<ModeGateStats> {
            let mut sa = Vec::new();
            let mut sb = Vec::new();
            for ((c, &a), &b) in cases.iter().zip(shipped).zip(candidate) {
                if c.mode == target {
                    sa.push(a);
                    sb.push(b);
                }
            }
            (!sa.is_empty()).then(|| ModeGateStats::new(&sa, &sb))
        };
        res.mode_1v1 = split_mode(MatchMode::OneVsOne);
        res.mode_2v2 = split_mode(MatchMode::TwoVsTwo);
        res
    }

    fn accepted(&self) -> bool {
        let lead = self.candidate - self.shipped;
        lead > 0.0 && lead >= GATE_STANDARD_ERRORS * self.standard_error
    }
}

/// `ai_arena/evolution/round_<N>/<bot>.json`: the checkpoint, and later the record of the run.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct State {
    bot: String,
    round: u32,
    /// Identifies the build and settings; a run only resumes under the same ones.
    fingerprint: u64,
    search: Search,
    /// Best genomes as real values, to seed the next round.
    finalists: Vec<GenomeFile>,
    gate: Option<GateResult>,
}

fn write_json(path: &Path, value: &impl Serialize) -> Result<(), String> {
    let fail = |e: std::io::Error| format!("Failed to write {}: {e}", path.display());
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(fail)?;
    }
    let mut json = serde_json::to_string_pretty(value).expect("serializable");
    json.push('\n');
    // Replace in one step: an interrupted write must not destroy the checkpoint.
    let partial = path.with_extension("json.partial");
    fs::write(&partial, json).map_err(fail)?;
    fs::rename(&partial, path).map_err(fail)
}

fn read_state(path: &Path) -> Result<Option<State>, String> {
    if !path.exists() {
        return Ok(None);
    }
    let raw =
        fs::read_to_string(path).map_err(|e| format!("Failed to read {}: {e}", path.display()))?;
    let state =
        serde_json::from_str(&raw).map_err(|e| format!("Invalid {}: {e}", path.display()))?;
    Ok(Some(state))
}

/// Evolves all entrants at once and returns their reports in order. Each report is also saved
/// beside the checkpoint.
pub fn run(cfg: &EvolveConfig) -> Vec<Result<String, String>> {
    let play = |i: usize, genome: &[f32], case| cfg.entrants[i].play(genome, case);
    share_cores(cfg.threads, cfg.entrants.len(), &play, |i, play| {
        let entrant = &cfg.entrants[i];
        let bot = entrant.bot.as_str();
        let report = evolve(cfg, entrant, play).map_err(|e| format!("{bot}: {e}"))?;
        let path = cfg.state_dir.join(format!("round_{}/{bot}.txt", cfg.round));
        fs::create_dir_all(path.parent().expect("inside the round's directory"))
            .and_then(|()| fs::write(&path, &report))
            .map_err(|e| format!("Failed to write {}: {e}", path.display()))?;
        Ok(report)
    })
}

/// Runs the search and the gate for one bot, and writes its `genome.json` if a better genome was
/// found.
fn evolve(cfg: &EvolveConfig, entrant: &Entrant, play: &Play) -> Result<String, String> {
    let Entrant { bot: id, opponents } = entrant;
    let bot = id.as_str();
    let genes = id.genes();
    if genes.is_empty() {
        return Ok(format!("{bot} R{}: SKIPPED (no genes)\n", cfg.round));
    }
    if opponents.is_empty() || opponents.len() > 16 {
        return Err("Expected 1 to 16 opponents".to_string());
    }
    let (generations, gate_seeds) = cfg.preset.budget();
    let state_path = |round: u32| cfg.state_dir.join(format!("round_{round}/{bot}.json"));
    let path = state_path(cfg.round);
    let fingerprint = fingerprint(cfg.preset, opponents)?;

    let saved = if cfg.resume { read_state(&path)? } else { None };
    let mut state = match saved {
        Some(state) if state.fingerprint != fingerprint => {
            return Err(format!(
                "{} is from a different build or different settings; run without --resume",
                path.display()
            ));
        }
        Some(state) => state,
        None => {
            let epoch = id.genome_epoch();
            let mut seeds = vec![id.shipped_genome(), id.default_genome()];
            let previous = (0..cfg.round).rev().find(|&r| state_path(r).exists());
            if let Some(previous) = previous {
                let state = read_state(&state_path(previous))?;
                seeds.extend(
                    state
                        .iter()
                        .flat_map(|s| &s.finalists)
                        .map(|f| f.genome_for_epoch(genes, epoch)),
                );
            }
            let mut hasher = DefaultHasher::new();
            (bot, cfg.round).hash(&mut hasher);
            State {
                bot: bot.to_string(),
                round: cfg.round,
                fingerprint,
                search: Search::new(genes, seeds, hasher.finish()),
                finalists: Vec::new(),
                gate: None,
            }
        }
    };

    println!(
        "{bot}: evolving for round {}, {} genes, {generations} generations",
        cfg.round,
        genes.len()
    );
    let started = Instant::now();
    while state.search.generation < generations {
        let generation = state.search.generation;
        let block = search_block(cfg.round, generation, opponents.len());
        state
            .search
            .run_generation(genes, generations, &block, play);
        let epoch = id.genome_epoch();
        state.finalists = state
            .search
            .population
            .iter()
            .map(|c| GenomeFile::new_with_epoch(cfg.round, epoch, genes, &c.genome))
            .collect();
        write_json(&path, &state)?;
        let best: Vec<String> = state
            .search
            .population
            .iter()
            .map(|c| format!("{:.1}% ({} games)", c.mean() * 100.0, c.games))
            .collect();
        println!(
            "{bot}: generation {}/{generations}: {} [{:.0}s since start]",
            generation + 1,
            best.join(", "),
            started.elapsed().as_secs_f32()
        );
    }

    // Gate the genome exactly as it will be read back from genome.json.
    let shipped = id.shipped_genome();
    let winner = &state.finalists[0];
    let candidate = winner.genome_for_epoch(genes, id.genome_epoch());
    if decode_all(genes, &candidate) == decode_all(genes, &shipped) {
        return Ok(format!(
            "{bot} R{}: KEPT (the search found nothing better)\n",
            cfg.round
        ));
    }
    let gate = match state.gate {
        Some(gate) => gate,
        None => {
            let cases = gate_cases(cfg.round, gate_seeds, opponents.len());
            println!("{bot}: gate, 2 x {} games on held-out maps", cases.len());
            let scores = play(&gate_jobs(&shipped, &candidate, &cases));
            let (a, b) = scores.split_at(cases.len());
            GateResult::from_cases(&cases, a, b)
        }
    };
    if gate.accepted() {
        write_json(
            &cfg.genome_path
                .clone()
                .unwrap_or_else(|| id.genome_json_path()),
            winner,
        )?;
    }
    state.gate = Some(gate);
    write_json(&path, &state)?;
    Ok(report(bot, cfg.round, genes, &shipped, &candidate, &gate))
}

fn report(
    bot: &str,
    round: u32,
    genes: &[Gene],
    shipped: &[f32],
    candidate: &[f32],
    gate: &GateResult,
) -> String {
    let mut out = format!(
        "{bot} R{round}: {}  {:.1}% -> {:.1}% ({:+.1} +/- {:.1}, {} gate games each)\n",
        if gate.accepted() {
            "ACCEPTED"
        } else {
            "REJECTED"
        },
        gate.shipped * 100.0,
        gate.candidate * 100.0,
        (gate.candidate - gate.shipped) * 100.0,
        gate.standard_error * 100.0,
        gate.games
    );
    if let (Some(m1), Some(m2)) = (gate.mode_1v1, gate.mode_2v2) {
        let _ = writeln!(
            out,
            "  Modes: 1v1 {:.1}% -> {:.1}% ({:+.1} +/- {:.1}, {}g) | 2v2 {:.1}% -> {:.1}% ({:+.1} +/- {:.1}, {}g)",
            m1.shipped * 100.0,
            m1.candidate * 100.0,
            (m1.candidate - m1.shipped) * 100.0,
            m1.standard_error * 100.0,
            m1.games,
            m2.shipped * 100.0,
            m2.candidate * 100.0,
            (m2.candidate - m2.shipped) * 100.0,
            m2.standard_error * 100.0,
            m2.games
        );
    }
    let show = |g: &Gene, v: f32| {
        if g.integer {
            format!("{v}")
        } else {
            format!("{}", (v * 1e3).round() / 1e3)
        }
    };
    let values = decode_all(genes, shipped)
        .into_iter()
        .zip(decode_all(genes, candidate));
    let mut at_limit = Vec::new();
    let mut changes = Vec::new();
    for (g, (old, new)) in genes.iter().zip(values) {
        if new == g.min || new == g.max {
            at_limit.push(g.name);
        }
        changes.push(if old == new {
            format!("{} {} (unchanged)", g.name, show(g, old))
        } else {
            format!("{} {} -> {}", g.name, show(g, old), show(g, new))
        });
    }
    // Two genes a line keeps the whole report within eight lines.
    for line in changes.chunks(2) {
        let _ = writeln!(out, "  {}", line.join(" | "));
    }
    let limits = if at_limit.is_empty() {
        "none".to_string()
    } else {
        at_limit.join(", ")
    };
    let _ = writeln!(out, "  At range limit: {limits}");
    out
}

/// Hash of this executable and the settings that decide which games are played.
fn fingerprint(preset: Preset, opponents: &[BotSpec]) -> Result<u64, String> {
    let exe = std::env::current_exe()
        .and_then(fs::read)
        .map_err(|e| format!("Failed to read this executable: {e}"))?;
    let mut hasher = DefaultHasher::new();
    exe.hash(&mut hasher);
    preset.budget().hash(&mut hasher);
    for opponent in opponents {
        opponent.label().hash(&mut hasher);
    }
    Ok(hasher.finish())
}

fn play_game(id: EvolvableTarget, opponents: &[BotSpec], genome: &[f32], case: Case) -> f32 {
    let bot = id.evolved_spec(Arc::from(genome));
    let (map, size) = evolution_map(case.seed);
    let opts = RunOptions {
        mode: case.mode,
        ..RunOptions::default()
    };
    let game = || {
        let opponent = &opponents[case.opponent];
        run_single_match(&bot, opponent, case.seed, map, size, case.swapped, &opts).score_a
    };
    // A genome that crashes the bot loses; the panic message is already on stderr.
    catch_unwind(AssertUnwindSafe(game)).unwrap_or(0.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rts_sim::types::MapId;
    use std::collections::BTreeSet;

    const GENES: [Gene; 4] = {
        const fn gene(name: &'static str) -> Gene {
            Gene {
                name,
                min: 0.0,
                max: 10.0,
                default: 2.0,
                integer: false,
            }
        }
        [gene("a"), gene("b"), gene("c"), gene("d")]
    };

    fn true_score(genome: &[f32]) -> f32 {
        0.8 - genome.iter().map(|v| (v - 0.7).powi(2)).sum::<f32>() * 0.4
    }

    /// Noise as large as in real games, but fixed for each genome and case.
    fn noisy(jobs: &[(&[f32], Case)]) -> Vec<f32> {
        let score = |&(genome, case): &(&[f32], Case)| {
            let mut h = DefaultHasher::new();
            genome.iter().for_each(|v| v.to_bits().hash(&mut h));
            (case.seed, case.swapped).hash(&mut h);
            true_score(genome) + Rng(h.finish()).gaussian() * 0.44
        };
        jobs.iter().map(score).collect()
    }

    fn search(seed: u64) -> Vec<f32> {
        let start = vec![0.2; GENES.len()];
        let mut search = Search::new(&GENES, vec![start], seed);
        for generation in 0..12 {
            search.run_generation(&GENES, 12, &search_block(1, generation, 5), &noisy);
        }
        search.population[0].genome.clone()
    }

    #[test]
    fn search_climbs_a_noisy_hill_and_is_reproducible() {
        let start = true_score(&[0.2; 4]);
        let runs = 20;
        let mean = (0..runs).map(|s| true_score(&search(s))).sum::<f32>() / runs as f32;
        assert!(mean > start + 0.2, "{start} -> {mean}, best possible 0.8");
        assert_eq!(search(5), search(5));
    }

    #[test]
    fn a_saved_search_continues_identically() {
        let run = |search: &mut Search, from: usize, to: usize| {
            for g in from..to {
                search.run_generation(&GENES, 4, &search_block(1, g, 5), &noisy);
            }
        };
        let mut whole = Search::new(&GENES, vec![vec![0.2; 4]], 9);
        run(&mut whole, 0, 4);
        let mut first = Search::new(&GENES, vec![vec![0.2; 4]], 9);
        run(&mut first, 0, 2);
        let json = serde_json::to_string_pretty(&first).unwrap();
        let mut resumed: Search = serde_json::from_str(&json).unwrap();
        run(&mut resumed, 2, 4);
        assert_eq!(
            serde_json::to_string(&resumed).unwrap(),
            serde_json::to_string(&whole).unwrap()
        );
    }

    #[test]
    fn population_has_no_duplicates_even_with_integer_genes() {
        let genes = [Gene {
            name: "n",
            min: 0.0,
            max: 20.0,
            default: 6.0,
            integer: true,
        }];
        let search = Search::new(&genes, vec![vec![0.3], vec![0.3]], 1);
        let values: BTreeSet<_> = search
            .population
            .iter()
            .map(|c| decode_all(&genes, &c.genome)[0] as u32)
            .collect();
        assert_eq!(
            (search.population.len(), values.len()),
            (POPULATION, POPULATION)
        );
        // Two possible values cannot fill the population; this must still finish.
        let tiny = [Gene {
            max: 1.0,
            default: 0.0,
            ..genes[0]
        }];
        assert_eq!(
            Search::new(&tiny, vec![vec![0.0]], 1).population.len(),
            POPULATION
        );
    }

    #[test]
    fn games_are_balanced_and_never_reused() {
        let opponents = 5;
        let blocks: Vec<Case> = (0..12)
            .flat_map(|g| search_block(11, g, opponents))
            .collect();
        let gate = gate_cases(11, 8, opponents);
        assert_eq!((blocks.len(), gate.len()), (120, 160));
        let search_seeds: BTreeSet<u64> = blocks.iter().map(|c| c.seed).collect();
        assert_eq!(search_seeds.len(), blocks.len());
        assert!(gate.iter().all(|c| !search_seeds.contains(&c.seed)));
        for opponent in 0..opponents {
            for mode in MODES {
                let maps = |cases: &[Case]| -> BTreeSet<u8> {
                    cases
                        .iter()
                        .filter(|c| c.opponent == opponent && c.mode == mode)
                        .map(|c| evolution_map(c.seed).0 as u8)
                        .collect()
                };
                assert_eq!(maps(&blocks[..40]).len(), 3, "opponent {opponent} {mode:?}");
                assert_eq!(maps(&gate).len(), 3);
            }
        }
        assert_eq!(evolution_map(SEARCH_SEEDS), (MapId::UrbanDesert, 256));
    }

    #[test]
    fn gate_requires_1_25_standard_errors_and_tracks_mode_breakdown() {
        let gate = |lead: f32| GateResult {
            shipped: 0.5,
            candidate: 0.5 + lead,
            standard_error: 0.05,
            games: 160,
            mode_1v1: None,
            mode_2v2: None,
        };
        assert!(gate(0.063).accepted());
        assert!(!gate(0.061).accepted());
        assert!(!gate(0.030).accepted());
        assert!(!gate(-0.1).accepted());
        // Identical play is not an improvement.
        assert!(!GateResult::new(&[1.0, 0.0, 1.0], &[1.0, 0.0, 1.0]).accepted());
        let g = GateResult::new(&[0.0, 0.0, 1.0, 1.0], &[1.0, 0.0, 1.0, 1.0]);
        assert_eq!(
            (g.shipped, g.candidate, g.standard_error),
            (0.5, 0.75, 0.25)
        );
        // Mode breakdown splits 1v1 and 2v2 cleanly.
        let cases = [
            Case {
                opponent: 0,
                mode: MatchMode::OneVsOne,
                seed: 1,
                swapped: false,
            },
            Case {
                opponent: 0,
                mode: MatchMode::OneVsOne,
                seed: 1,
                swapped: true,
            },
            Case {
                opponent: 0,
                mode: MatchMode::TwoVsTwo,
                seed: 2,
                swapped: false,
            },
            Case {
                opponent: 0,
                mode: MatchMode::TwoVsTwo,
                seed: 2,
                swapped: true,
            },
        ];
        let gm = GateResult::from_cases(&cases, &[0.0, 0.0, 1.0, 1.0], &[1.0, 1.0, 0.0, 1.0]);
        let m1 = gm.mode_1v1.unwrap();
        let m2 = gm.mode_2v2.unwrap();
        assert_eq!((m1.games, m1.shipped, m1.candidate), (2, 0.0, 1.0));
        assert_eq!((m2.games, m2.shipped, m2.candidate), (2, 1.0, 0.5));
    }

    #[test]
    fn sharing_cores_does_not_change_any_result() {
        let evolve = |i: usize, play: &Play| {
            let mut search = Search::new(&GENES, vec![vec![0.2; 4]], i as u64);
            for g in 0..3 {
                search.run_generation(&GENES, 3, &search_block(1, g, 5), play);
            }
            serde_json::to_string(&search).unwrap()
        };
        let alone: Vec<String> = (0..4).map(|i| evolve(i, &noisy)).collect();
        for threads in [1, 3, 64] {
            let play = |_: usize, genome: &[f32], case| noisy(&[(genome, case)])[0];
            assert_eq!(share_cores(threads, 4, &play, evolve), alone);
        }
    }

    #[test]
    fn earlier_bots_and_longer_games_go_first() {
        use std::sync::{Barrier, Mutex};
        let played = Mutex::new(Vec::new());
        let queued = Barrier::new(2);
        let play = |bot: usize, _: &[f32], case: Case| {
            // The one worker is held in this game until both bots have queued the rest.
            if case.seed == 0 {
                queued.wait();
                std::thread::sleep(std::time::Duration::from_millis(300));
            } else {
                let size = evolution_map(case.seed).1;
                played.lock().unwrap().push((bot, case.mode.label(), size));
            }
            0.0
        };
        let case = |mode, seed| Case {
            opponent: 0,
            mode,
            seed,
            swapped: false,
        };
        let (small, large) = (1, 3);
        let games = [
            case(MatchMode::OneVsOne, small),
            case(MatchMode::TwoVsTwo, small),
            case(MatchMode::OneVsOne, large),
        ];
        share_cores(1, 3, &play, |bot, play: &Play| {
            if bot == 0 {
                play(&[(&[], case(MatchMode::OneVsOne, 0))]);
            } else {
                if bot == 1 {
                    queued.wait();
                } else {
                    std::thread::sleep(std::time::Duration::from_millis(100));
                }
                play(&games.map(|c| (&[][..], c)));
            }
        });
        let order = [("2v2", 192), ("1v1", 320), ("1v1", 192)];
        let expected: Vec<_> = [1, 2]
            .into_iter()
            .flat_map(|bot| order.map(|(mode, size)| (bot, mode, size)))
            .collect();
        assert_eq!(*played.lock().unwrap(), expected);
    }
}
