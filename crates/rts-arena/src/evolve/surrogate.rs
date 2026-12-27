//! A Gaussian process that predicts a genome's score from every game played so far.
//!
//! One game says little about a genome, but nearby genomes play alike. The model pools their
//! games, learns which genes matter, and knows how unsure it is. Games of one block share their
//! maps and opponents, so each block also has an unknown offset that is estimated along the way.
//! There are never more than a few hundred observations, so plain dense algebra is enough.

use super::Rng;

/// Typical spread of true scores over the genome space, and its log-scale uncertainty. Measured on
/// the bots of Rounds 27 and 28. A larger value makes the model take luck for skill: with 0.08 it
/// promised leads of 8 to 12 points that the gate did not confirm.
const PRIOR_AMPLITUDE: (f64, f64) = (0.03, 0.4);
/// Log-scale mean and spread of a gene's length scale, before scaling with the square root of
/// the number of genes. The wide spread lets genes without influence drop out.
const PRIOR_LENGTH: (f64, f64) = (-0.7, 1.0);
/// Spread of the blocks' offsets.
const BLOCK_SPREAD: f64 = 0.15;
/// Factors tried on each hyperparameter while fitting.
const FIT_FACTORS: [f64; 4] = [0.5, 0.8, 1.25, 2.0];
const FIT_SWEEPS: usize = 3;

/// Mean score of one genome over some games of one block.
#[derive(Debug, Clone)]
pub struct Observation {
    pub genome: Vec<f32>,
    pub block: usize,
    pub mean: f64,
    /// Variance of `mean` around the genome's true score plus the block's offset.
    pub variance: f64,
}

/// Lower triangular factor of a symmetric positive definite matrix.
struct Cholesky(Vec<Vec<f64>>);

impl Cholesky {
    /// `matrix(i, j)` is only asked for `j <= i`.
    fn new(n: usize, matrix: impl Fn(usize, usize) -> f64) -> Self {
        let mut rows: Vec<Vec<f64>> = Vec::with_capacity(n);
        for i in 0..n {
            let mut row = Vec::with_capacity(i + 1);
            for j in 0..=i {
                let other = if j == i { &row } else { &rows[j] };
                let rest = matrix(i, j) - dot(&row, &other[..j]);
                row.push(if i == j {
                    rest.max(1e-10).sqrt()
                } else {
                    rest / rows[j][j]
                });
            }
            rows.push(row);
        }
        Self(rows)
    }

    /// Solves `L x = b`.
    fn solve(&self, b: &[f64]) -> Vec<f64> {
        let mut x: Vec<f64> = Vec::with_capacity(b.len());
        for (row, b) in self.0.iter().zip(b) {
            let i = x.len();
            x.push((b - dot(row, &x)) / row[i]);
        }
        x
    }
}

/// Dot product over the shorter length, in four lanes so that it compiles to vector code.
fn dot(a: &[f64], b: &[f64]) -> f64 {
    let n = a.len().min(b.len());
    let (a, b) = (a[..n].chunks_exact(4), b[..n].chunks_exact(4));
    let rest: f64 = a
        .remainder()
        .iter()
        .zip(b.remainder())
        .map(|(a, b)| a * b)
        .sum();
    let mut lanes = [0.0; 4];
    for (a, b) in a.zip(b) {
        for (lane, (a, b)) in lanes.iter_mut().zip(a.iter().zip(b)) {
            *lane += a * b;
        }
    }
    lanes.iter().sum::<f64>() + rest
}

/// Matérn 5/2 covariance with one length scale per gene.
#[derive(Debug, Clone)]
struct Kernel {
    /// The amplitude, then the length scales.
    parameters: Vec<f64>,
}

impl Kernel {
    fn covariance(&self, a: &[f32], b: &[f32]) -> f64 {
        let scales = &self.parameters[1..];
        let squared: f64 = a
            .iter()
            .zip(b)
            .zip(scales)
            .map(|((a, b), scale)| (f64::from(a - b) / scale).powi(2))
            .sum();
        let r = (5.0 * squared).sqrt();
        self.parameters[0].powi(2) * (1.0 + r + r * r / 3.0) * (-r).exp()
    }

    fn log_prior(&self) -> f64 {
        let genes = self.parameters.len() - 1;
        let score =
            |value: f64, (mean, spread): (f64, f64)| -0.5 * ((value.ln() - mean) / spread).powi(2);
        let length = (PRIOR_LENGTH.0 + 0.5 * (genes as f64).ln(), PRIOR_LENGTH.1);
        let amplitude = (PRIOR_AMPLITUDE.0.ln(), PRIOR_AMPLITUDE.1);
        let lengths = &self.parameters[1..];
        score(self.parameters[0], amplitude)
            + lengths.iter().map(|&l| score(l, length)).sum::<f64>()
    }
}

pub struct Surrogate {
    observations: Vec<Observation>,
    kernel: Kernel,
    factor: Cholesky,
    /// `L^-1 (y - mean)`.
    weights: Vec<f64>,
    mean: f64,
}

impl Surrogate {
    /// Fits the kernel to the observations: the most likely one, given the priors above.
    pub fn fit(observations: Vec<Observation>) -> Self {
        let genes = observations[0].genome.len();
        let length = (PRIOR_LENGTH.0 + 0.5 * (genes as f64).ln()).exp();
        let mut parameters = vec![length; genes + 1];
        parameters[0] = PRIOR_AMPLITUDE.0;
        let mut best = Kernel { parameters };
        let (mut factor, mut weights, mean, mut score) = Self::condition(&observations, &best);
        for _ in 0..FIT_SWEEPS {
            let before = score;
            for parameter in 0..=genes {
                let current = best.parameters[parameter];
                for change in FIT_FACTORS {
                    let mut kernel = best.clone();
                    kernel.parameters[parameter] = current * change;
                    let (f, w, _, s) = Self::condition(&observations, &kernel);
                    if s > score {
                        (best, factor, weights, score) = (kernel, f, w, s);
                    }
                }
            }
            if score - before < 0.01 {
                break;
            }
        }
        Self {
            observations,
            kernel: best,
            factor,
            weights,
            mean,
        }
    }

    /// Factor, weights, mean and log posterior density for one kernel.
    fn condition(observations: &[Observation], kernel: &Kernel) -> (Cholesky, Vec<f64>, f64, f64) {
        let n = observations.len();
        let factor = Cholesky::new(n, |i, j| {
            let (a, b) = (&observations[i], &observations[j]);
            let mut covariance = kernel.covariance(&a.genome, &b.genome);
            if a.block == b.block {
                covariance += BLOCK_SPREAD * BLOCK_SPREAD;
            }
            if i == j {
                covariance += a.variance;
            }
            covariance
        });
        let mean = observations.iter().map(|o| o.mean).sum::<f64>() / n as f64;
        let centered: Vec<f64> = observations.iter().map(|o| o.mean - mean).collect();
        let weights = factor.solve(&centered);
        let log_det: f64 = factor.0.iter().map(|row| row[row.len() - 1].ln()).sum();
        let score = -0.5 * dot(&weights, &weights) - log_det + kernel.log_prior();
        (factor, weights, mean, score)
    }

    /// Covariances of a genome with the observations, multiplied by `L^-1`.
    fn project(&self, genome: &[f32]) -> Vec<f64> {
        let covariances: Vec<f64> = self
            .observations
            .iter()
            .map(|o| self.kernel.covariance(genome, &o.genome))
            .collect();
        self.factor.solve(&covariances)
    }

    /// Expected score of a genome in an average block.
    pub fn predict(&self, genome: &[f32]) -> f64 {
        self.mean + dot(&self.project(genome), &self.weights)
    }

    /// Expected lead of a genome over `reference`, and the standard deviation of that estimate.
    pub fn lead(&self, genome: &[f32], reference: &[f32]) -> (f64, f64) {
        let (a, b) = (self.project(genome), self.project(reference));
        let difference: Vec<f64> = a.iter().zip(&b).map(|(a, b)| a - b).collect();
        let covariance = |other| self.kernel.covariance(genome, other);
        let prior = 2.0 * (covariance(genome) - covariance(reference));
        let variance = (prior - dot(&difference, &difference)).max(0.0);
        (dot(&difference, &self.weights), variance.sqrt())
    }

    /// Picks `count` different genomes to play next (all of them if there are fewer). Each pick
    /// draws one score function that fits the games so far and takes the best genome under it that
    /// is still free, so a genome is picked as often as it is likely to be the best one.
    pub fn likely_best(&self, genomes: &[Vec<f32>], count: usize, rng: &mut Rng) -> Vec<usize> {
        let projected: Vec<Vec<f64>> = genomes.iter().map(|g| self.project(g)).collect();
        let means: Vec<f64> = projected.iter().map(|p| dot(p, &self.weights)).collect();
        let factor = Cholesky::new(genomes.len(), |i, j| {
            let jitter = if i == j { 1e-8 } else { 0.0 };
            self.kernel.covariance(&genomes[i], &genomes[j]) - dot(&projected[i], &projected[j])
                + jitter
        });
        let mut free: Vec<usize> = (0..genomes.len()).collect();
        let mut picks = Vec::new();
        while picks.len() < count && !free.is_empty() {
            let normal: Vec<f64> = genomes.iter().map(|_| f64::from(rng.gaussian())).collect();
            let value = |i: usize| means[i] + dot(&factor.0[i], &normal);
            let best = (0..free.len())
                .max_by(|&a, &b| value(free[a]).total_cmp(&value(free[b])))
                .expect("some genome is free");
            picks.push(free.swap_remove(best));
        }
        picks
    }
}
