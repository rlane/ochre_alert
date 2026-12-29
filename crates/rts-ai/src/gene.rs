//! Tunable numeric constants ("genes") for competitor bots.
//!
//! A bot declares its genes with [`genes!`](crate::gene::genes) in its own folder. At runtime it
//! receives a genome, a `&[f32]` with one value in `[0, 1]` per gene, and decodes it into its
//! `Params` struct. `rts-arena evolve` searches for good genomes and writes the winner to the
//! bot's `genome.json`. See `docs/AI_GENOME_EVOLUTION.md`.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// Most genes one bot may declare: a short search over many genes finds very little.
pub const MAX_GENES: usize = 12;

/// One tunable constant and the range the search may explore.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Gene {
    pub name: &'static str,
    pub min: f32,
    pub max: f32,
    pub default: f32,
    /// Decoded values are rounded to a whole number.
    pub integer: bool,
}

impl Gene {
    /// Position of a real value in the gene's range, clamped to `[0, 1]`.
    pub fn encode(&self, value: f32) -> f32 {
        ((value - self.min) / (self.max - self.min)).clamp(0.0, 1.0)
    }

    /// Real value for a position in `[0, 1]`. The encoded default gives back exactly the default,
    /// so moving a literal into a gene does not change the bot. NaN and infinities do too.
    pub fn decode(&self, position: f32) -> f32 {
        if !position.is_finite() || (position - self.encode(self.default)).abs() < 1e-6 {
            return self.default;
        }
        let value = self.min + position.clamp(0.0, 1.0) * (self.max - self.min);
        if self.integer {
            value.round()
        } else {
            value.clamp(self.min, self.max)
        }
    }
}

/// Field types a gene can decode to.
pub trait GeneValue {
    const INTEGER: bool;
    fn from_gene(value: f32) -> Self;
}

impl GeneValue for f32 {
    const INTEGER: bool = false;
    fn from_gene(value: f32) -> Self {
        value
    }
}

impl GeneValue for usize {
    const INTEGER: bool = true;
    fn from_gene(value: f32) -> Self {
        value as usize
    }
}

impl GeneValue for u32 {
    const INTEGER: bool = true;
    fn from_gene(value: f32) -> Self {
        value as u32
    }
}

/// Declares a bot's `Params` struct together with its `GENES` table:
///
/// ```ignore
/// crate::gene::genes! {
///     pub struct Params {
///         /// Tanks required before a strike.
///         strike_min_tanks: usize = 6, 3..=9;
///     }
/// }
/// ```
macro_rules! genes {
    ($(#[$struct_meta:meta])* pub struct $params:ident {
        $($(#[$meta:meta])* $name:ident : $ty:ty = $default:literal, $min:literal ..= $max:literal;)*
    }) => {
        $(#[$struct_meta])*
        #[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
        pub struct $params { $($(#[$meta])* pub $name: $ty,)* }

        pub const GENES: &[$crate::gene::Gene] = &[$($crate::gene::Gene {
            name: stringify!($name),
            min: $min as f32,
            max: $max as f32,
            default: $default as f32,
            integer: <$ty as $crate::gene::GeneValue>::INTEGER,
        },)*];

        impl $params {
            /// Decodes one `[0, 1]` value per entry of [`GENES`], in the same order.
            pub fn decode(genome: &[f32]) -> Self {
                let mut values = $crate::gene::decode_all(GENES, genome).into_iter();
                Self { $($name: <$ty as $crate::gene::GeneValue>::from_gene(
                    values.next().expect("one value per gene")
                ),)* }
            }
        }
    };
}
pub(crate) use genes;

/// Real values of a genome. Panics when the genome does not have one entry per gene.
pub fn decode_all(genes: &[Gene], genome: &[f32]) -> Vec<f32> {
    assert_eq!(
        genome.len(),
        genes.len(),
        "genome has {} values for {} genes",
        genome.len(),
        genes.len()
    );
    genes.iter().zip(genome).map(|(g, &p)| g.decode(p)).collect()
}

/// The genome that decodes to every gene's default.
pub fn default_genome(genes: &[Gene]) -> Vec<f32> {
    genes.iter().map(|g| g.encode(g.default)).collect()
}

/// An evolved value, and the default it was evolved from.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct EvolvedGene {
    pub default: f32,
    pub value: f32,
}

fn is_zero(v: &u32) -> bool {
    *v == 0
}

/// Contents of a bot's `genome.json`: real values by name, so it survives edits to the gene table.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct GenomeFile {
    pub round: u32,
    /// Optional schema/behavior epoch declared by `EvolvableBot::genome_epoch()`.
    /// When a bot bumps its epoch after a behavioral rewrite, older genomes reset cleanly to defaults.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub epoch: u32,
    pub genes: BTreeMap<String, EvolvedGene>,
}

impl GenomeFile {
    pub fn parse(json: &str) -> Result<Self, String> {
        serde_json::from_str(json).map_err(|e| format!("invalid genome JSON: {e}"))
    }

    pub fn new(round: u32, genes: &[Gene], genome: &[f32]) -> Self {
        Self::new_with_epoch(round, 0, genes, genome)
    }

    pub fn new_with_epoch(round: u32, epoch: u32, genes: &[Gene], genome: &[f32]) -> Self {
        let values = decode_all(genes, genome);
        let entry = |(g, v): (&Gene, f32)| {
            // Four decimals are plenty, and keep the file readable.
            let value = if v == g.default { v } else { (v * 1e4).round() / 1e4 };
            (g.name.to_string(), EvolvedGene { default: g.default, value })
        };
        Self {
            round,
            epoch,
            genes: genes.iter().zip(values).map(entry).collect(),
        }
    }

    /// Fits the file to the current gene table. New genes start at their default, removed ones are
    /// ignored, and a gene whose default was edited since it evolved takes the new default.
    pub fn genome(&self, genes: &[Gene]) -> Vec<f32> {
        self.genome_for_epoch(genes, self.epoch)
    }

    /// Fits the file to the current gene table for `expected_epoch`. If the file was evolved under
    /// a different epoch, every gene resets cleanly to its current default.
    pub fn genome_for_epoch(&self, genes: &[Gene], expected_epoch: u32) -> Vec<f32> {
        if self.epoch != expected_epoch {
            return default_genome(genes);
        }
        let position = |g: &Gene| match self.genes.get(g.name) {
            Some(e) if e.default == g.default => g.encode(e.value),
            _ => g.encode(g.default),
        };
        genes.iter().map(position).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    genes! {
        pub struct Params {
            tanks: usize = 6, 3..=9;
            hp: f32 = 0.45, 0.25..=0.70;
            ticks: u32 = 140, 60..=300;
        }
    }

    #[test]
    fn decodes_defaults_bounds_and_bad_values() {
        let home = Params { tanks: 6, hp: 0.45, ticks: 140 };
        assert_eq!(Params::decode(&default_genome(GENES)), home);
        assert_eq!(Params::decode(&[f32::NAN; 3]), home);
        let low = Params { tanks: 3, hp: 0.25, ticks: 60 };
        assert_eq!(Params::decode(&[0.0; 3]), low);
        assert_eq!(Params::decode(&[-4.0; 3]), low);
        let high = Params { tanks: 9, hp: 0.70, ticks: 300 };
        assert_eq!(Params::decode(&[1.0; 3]), high);
        assert_eq!(Params::decode(&[7.0; 3]), high);
        // Integers round to the nearest value: 3 + 0.4 * 6 = 5.4.
        assert_eq!(Params::decode(&[0.4, 0.5, 0.5]).tanks, 5);
    }

    #[test]
    #[should_panic(expected = "genome has 2 values for 3 genes")]
    fn wrong_length_panics() {
        Params::decode(&[0.5, 0.5]);
    }

    #[test]
    fn genome_file_survives_gene_table_edits() {
        let gene = |name, min, max, default| Gene { name, min, max, default, integer: false };
        let old = [
            gene("kept", 0.0, 10.0, 5.0),
            gene("removed", 0.0, 10.0, 5.0),
            gene("narrowed", 0.0, 10.0, 5.0),
            gene("new_default", 0.0, 10.0, 5.0),
        ];
        let file = GenomeFile::new(3, &old, &[0.8; 4]);
        let file = GenomeFile::parse(&serde_json::to_string(&file).unwrap()).unwrap();
        let new = [
            gene("added", 0.0, 1.0, 0.3),
            gene("new_default", 0.0, 10.0, 6.0),
            gene("narrowed", 4.0, 7.0, 5.0),
            gene("kept", 0.0, 20.0, 5.0),
        ];
        assert_eq!(decode_all(&new, &file.genome(&new)), [0.3, 6.0, 7.0, 8.0]);
        assert_eq!(GenomeFile::default().genome(&new), default_genome(&new));
        assert!(GenomeFile::parse("nonsense").is_err());

        // Bumping the bot's epoch resets every gene cleanly to its current default.
        assert_eq!(
            decode_all(&new, &file.genome_for_epoch(&new, 1)),
            [0.3, 6.0, 5.0, 5.0]
        );
        let ep2 = GenomeFile::new_with_epoch(4, 2, &old, &[0.8; 4]);
        let ep2 = GenomeFile::parse(&serde_json::to_string(&ep2).unwrap()).unwrap();
        assert_eq!(ep2.epoch, 2);
        assert_eq!(
            decode_all(&new, &ep2.genome_for_epoch(&new, 2)),
            [0.3, 6.0, 7.0, 8.0]
        );
        assert_eq!(
            decode_all(&new, &ep2.genome_for_epoch(&new, 3)),
            [0.3, 6.0, 5.0, 5.0]
        );
    }
}
