//! Chooses which genomes to play next, and which one is the best so far.

use rts_ai::gene::{decode_all, Gene};
use serde::{Deserialize, Serialize};

use super::surrogate::{Observation, Surrogate};
use super::{Case, Play, Rng};

/// Genomes that play each block of games.
pub const BATCH: usize = 20;
/// Genomes the model ranks before each block.
const POOL: usize = 300;
/// Of those, the best played ones, and the played ones that new genomes are bred from.
const POOL_PLAYED: usize = 20;
const PARENTS: usize = 6;
/// Chance that a new genome mixes two parents instead of copying one.
const CROSSOVER_CHANCE: f32 = 0.5;
const MUTATION_CHANCE: f32 = 0.3;
/// Mutation steps (standard deviations) of new genomes, from fine to coarse.
const MUTATION_STEPS: [f32; 3] = [0.05, 0.15, 0.30];
/// Chance and step for the first genomes: they spread wider, to show which genes matter.
const FIRST_MUTATION: (f32, f32) = (0.5, 0.30);
/// Noise assumed for one game while there are too few games to measure it.
const DEFAULT_GAME_VARIANCE: f64 = 0.1;

/// The genomes that played one block of games, and their score in each game.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct Block {
    genomes: Vec<Vec<f32>>,
    scores: Vec<Vec<f32>>,
}

/// Search state between blocks.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Search {
    blocks: Vec<Block>,
    /// Genomes for the next block.
    next: Vec<Vec<f32>>,
    rng: Rng,
}

/// A genome with its expected lead over the shipped one.
pub struct Ranked {
    pub genome: Vec<f32>,
    pub lead: f64,
    /// Standard deviation of `lead`.
    pub uncertainty: f64,
}

impl Ranked {
    fn cautious_lead(&self) -> f64 {
        self.lead - self.uncertainty
    }
}

impl Search {
    /// Starts from `seeds` (the shipped genome first) and fills up with mutations of the first.
    pub fn new(genes: &[Gene], seeds: Vec<Vec<f32>>, rng_seed: u64) -> Self {
        let mut rng = Rng(rng_seed);
        let mut next = Vec::new();
        for genome in seeds.into_iter().take(BATCH) {
            add_new(genes, &mut next, genome);
        }
        let shipped = next[0].clone();
        let (chance, step) = FIRST_MUTATION;
        fill(genes, &mut next, BATCH, || {
            mutate(&mut rng, &shipped, chance, step)
        });
        Self {
            blocks: Vec::new(),
            next,
            rng,
        }
    }

    pub fn blocks_played(&self) -> usize {
        self.blocks.len()
    }

    /// Genomes of the coming block.
    pub fn next(&self) -> &[Vec<f32>] {
        &self.next
    }

    /// Plays one block with the chosen genomes and chooses those for the next.
    pub fn play_block(&mut self, genes: &[Gene], cases: &[Case], play: &Play) {
        let genomes = std::mem::take(&mut self.next);
        let jobs: Vec<(&[f32], Case)> = genomes
            .iter()
            .flat_map(|g| cases.iter().map(|&case| (g.as_slice(), case)))
            .collect();
        let scores = play(&jobs)
            .chunks(cases.len())
            .map(<[f32]>::to_vec)
            .collect();
        self.blocks.push(Block { genomes, scores });

        let model = self.model();
        let pool = self.pool(genes, &model);
        // The shipped genome plays every block: all leads are measured against it.
        self.next = vec![self.blocks[0].genomes[0].clone()];
        for pick in model.likely_best(&pool, BATCH, &mut self.rng) {
            if self.next.len() < BATCH && !self.next.contains(&pool[pick]) {
                self.next.push(pool[pick].clone());
            }
        }
    }

    /// Variance of one game's score after removing what the genome and the game explain.
    fn game_variance(&self) -> f64 {
        let (mut squares, mut freedom) = (0.0, 0);
        for Block { scores, .. } in &self.blocks {
            let (genomes, games) = (scores.len(), scores[0].len());
            let by_genome: Vec<f64> = scores.iter().map(|s| mean(s)).collect();
            let all = by_genome.iter().sum::<f64>() / genomes as f64;
            for game in 0..games {
                let by_game = scores.iter().map(|s| f64::from(s[game])).sum::<f64>();
                let offset = by_game / genomes as f64 - all;
                for (scores, by_genome) in scores.iter().zip(&by_genome) {
                    squares += (f64::from(scores[game]) - by_genome - offset).powi(2);
                }
            }
            freedom += (genomes - 1) * (games - 1);
        }
        if freedom == 0 {
            return DEFAULT_GAME_VARIANCE;
        }
        // A bot whose genes change nothing has no noise at all; keep the model well-behaved.
        (squares / freedom as f64).max(1e-4)
    }

    fn model(&self) -> Surrogate {
        let variance = self.game_variance();
        let observation = |(block, genome, scores): (usize, &Vec<f32>, &Vec<f32>)| Observation {
            genome: genome.clone(),
            block,
            mean: mean(scores),
            variance: variance / scores.len() as f64,
        };
        let blocks = self.blocks.iter().enumerate();
        let played = blocks.flat_map(|(i, b)| {
            let games = b.genomes.iter().zip(&b.scores);
            games.map(move |(genome, scores)| (i, genome, scores))
        });
        Surrogate::fit(played.map(observation).collect())
    }

    /// All played genomes, the one with the highest expected score first.
    fn played(&self, model: &Surrogate) -> Vec<Vec<f32>> {
        let mut played: Vec<(f64, &Vec<f32>)> = Vec::new();
        for genome in self.blocks.iter().flat_map(|b| &b.genomes) {
            if !played.iter().any(|(_, known)| *known == genome) {
                played.push((model.predict(genome), genome));
            }
        }
        played.sort_by(|a, b| b.0.total_cmp(&a.0));
        played
            .into_iter()
            .map(|(_, genome)| genome.clone())
            .collect()
    }

    /// The `count` best genomes so far, best first. They may include some that have not played.
    /// The order is by expected lead over the shipped genome minus its uncertainty: the best of
    /// many uncertain estimates is usually a lucky one.
    pub fn best(&self, genes: &[Gene], count: usize) -> Vec<Ranked> {
        let model = self.model();
        let shipped = &self.blocks[0].genomes[0];
        // Work on a copy, so that looking at the best genomes does not change the search.
        let pool = self.clone().pool(genes, &model);
        let mut ranked: Vec<Ranked> = pool
            .into_iter()
            .map(|genome| {
                let (lead, uncertainty) = model.lead(&genome, shipped);
                Ranked {
                    genome,
                    lead,
                    uncertainty,
                }
            })
            .collect();
        ranked.sort_by(|a, b| b.cautious_lead().total_cmp(&a.cautious_lead()));
        ranked.truncate(count);
        ranked
    }

    /// Genomes worth considering next: good ones already played, and mixes and mutations of them.
    fn pool(&mut self, genes: &[Gene], model: &Surrogate) -> Vec<Vec<f32>> {
        let played = self.played(model);
        let parents = &played[..played.len().min(PARENTS)];
        let mut pool: Vec<Vec<f32>> = played.iter().take(POOL_PLAYED).cloned().collect();
        add_new(genes, &mut pool, self.blocks[0].genomes[0].clone());
        let rng = &mut self.rng;
        fill(genes, &mut pool, POOL, || {
            let mut child = parents[rng.below(parents.len())].clone();
            if rng.unit() < CROSSOVER_CHANCE {
                let other = &parents[rng.below(parents.len())];
                for (value, &theirs) in child.iter_mut().zip(other) {
                    if rng.unit() < 0.5 {
                        *value = theirs;
                    }
                }
            }
            let step = MUTATION_STEPS[rng.below(MUTATION_STEPS.len())];
            mutate(rng, &child, MUTATION_CHANCE, step)
        });
        pool
    }
}

fn mean(scores: &[f32]) -> f64 {
    scores.iter().map(|&s| f64::from(s)).sum::<f64>() / scores.len() as f64
}

/// Adds a genome unless one that decodes to the same constants, and so plays identically, is
/// already there. Positions are first moved to the value they decode to, so that the model sees
/// the integer a bot really uses.
fn add_new(genes: &[Gene], genomes: &mut Vec<Vec<f32>>, genome: Vec<f32>) {
    let values = decode_all(genes, &genome);
    let genome: Vec<f32> = genes.iter().zip(values).map(|(g, v)| g.encode(v)).collect();
    if !genomes.contains(&genome) {
        genomes.push(genome);
    }
}

/// Adds children until there are `size` genomes, or fewer if a few integer genes do not allow
/// that many.
fn fill(
    genes: &[Gene],
    genomes: &mut Vec<Vec<f32>>,
    size: usize,
    mut child: impl FnMut() -> Vec<f32>,
) {
    for _ in 0..size * 10 {
        if genomes.len() >= size {
            break;
        }
        add_new(genes, genomes, child());
    }
}

fn mutate(rng: &mut Rng, genome: &[f32], chance: f32, step: f32) -> Vec<f32> {
    let mut child = genome.to_vec();
    let forced = rng.below(child.len());
    for (i, value) in child.iter_mut().enumerate() {
        if rng.unit() < chance || i == forced {
            *value = (*value + rng.gaussian() * step).clamp(0.0, 1.0);
        }
    }
    child
}
