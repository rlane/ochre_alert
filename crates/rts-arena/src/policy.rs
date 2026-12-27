//! Which bots play in `rts-arena` ([`BotSpec`]).

use std::fs;
use std::path::PathBuf;
use std::sync::Arc;

#[cfg(feature = "exploiters")]
use rts_ai::competitors::{shipped_genome, EvolvableBot};
#[cfg(feature = "exploiters")]
use rts_ai::gene::default_genome;
use rts_ai::gene::{Gene, GenomeFile};
use rts_ai::{BotDifficulty, CompetitorBot, CompetitorId};

#[cfg(feature = "exploiters")]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ExploiterKind {
    Flanker,
    Ambush,
    Rush,
    Urban,
    Greed,
    Gunship,
}

/// Any bot target that `rts-arena evolve` can tune (league competitors or specialist exploiters).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EvolvableTarget {
    Competitor(CompetitorId),
    #[cfg(feature = "exploiters")]
    ExploiterFlanker,
    #[cfg(feature = "exploiters")]
    ExploiterAmbush,
    #[cfg(feature = "exploiters")]
    ExploiterRush,
    #[cfg(feature = "exploiters")]
    ExploiterUrban,
    #[cfg(feature = "exploiters")]
    ExploiterGreed,
    #[cfg(feature = "exploiters")]
    ExploiterGunship,
}

impl EvolvableTarget {
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            #[cfg(feature = "exploiters")]
            "exp:flanker" | "exploiter:flanker" | "exp_flanker" | "exploiter_flanker" => {
                Some(Self::ExploiterFlanker)
            }
            #[cfg(feature = "exploiters")]
            "exp:ambush" | "exploiter:ambush" | "exp_ambush" | "exploiter_ambush" => {
                Some(Self::ExploiterAmbush)
            }
            #[cfg(feature = "exploiters")]
            "exp:rush" | "exploiter:rush" | "exp_rush" | "exploiter_rush" => {
                Some(Self::ExploiterRush)
            }
            #[cfg(feature = "exploiters")]
            "exp:urban" | "exploiter:urban" | "exp_urban" | "exploiter_urban" => {
                Some(Self::ExploiterUrban)
            }
            #[cfg(feature = "exploiters")]
            "exp:greed" | "exploiter:greed" | "exp_greed" | "exploiter_greed" => {
                Some(Self::ExploiterGreed)
            }
            #[cfg(feature = "exploiters")]
            "exp:gunship" | "exploiter:gunship" | "exp_gunship" | "exploiter_gunship" => {
                Some(Self::ExploiterGunship)
            }
            other => CompetitorId::parse(other).map(Self::Competitor),
        }
    }

    pub fn is_enabled(self) -> bool {
        match self {
            Self::Competitor(id) => id.is_enabled(),
            #[cfg(feature = "exploiters")]
            Self::ExploiterFlanker
            | Self::ExploiterAmbush
            | Self::ExploiterRush
            | Self::ExploiterUrban
            | Self::ExploiterGreed
            | Self::ExploiterGunship => true,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Competitor(id) => id.as_str(),
            #[cfg(feature = "exploiters")]
            Self::ExploiterFlanker => "exp_flanker",
            #[cfg(feature = "exploiters")]
            Self::ExploiterAmbush => "exp_ambush",
            #[cfg(feature = "exploiters")]
            Self::ExploiterRush => "exp_rush",
            #[cfg(feature = "exploiters")]
            Self::ExploiterUrban => "exp_urban",
            #[cfg(feature = "exploiters")]
            Self::ExploiterGreed => "exp_greed",
            #[cfg(feature = "exploiters")]
            Self::ExploiterGunship => "exp_gunship",
        }
    }

    pub fn genes(self) -> &'static [Gene] {
        match self {
            Self::Competitor(id) => id.genes(),
            #[cfg(feature = "exploiters")]
            Self::ExploiterFlanker => rts_ai::exploiters::flanker::Competitor::genes(),
            #[cfg(feature = "exploiters")]
            Self::ExploiterAmbush => rts_ai::exploiters::ambush::Competitor::genes(),
            #[cfg(feature = "exploiters")]
            Self::ExploiterRush => rts_ai::exploiters::rush::Competitor::genes(),
            #[cfg(feature = "exploiters")]
            Self::ExploiterUrban => rts_ai::exploiters::urban::Competitor::genes(),
            #[cfg(feature = "exploiters")]
            Self::ExploiterGreed => rts_ai::exploiters::greed::Competitor::genes(),
            #[cfg(feature = "exploiters")]
            Self::ExploiterGunship => rts_ai::exploiters::gunship::Competitor::genes(),
        }
    }

    pub fn default_genome(self) -> Vec<f32> {
        match self {
            Self::Competitor(id) => id.default_genome(),
            #[cfg(feature = "exploiters")]
            Self::ExploiterFlanker
            | Self::ExploiterAmbush
            | Self::ExploiterRush
            | Self::ExploiterUrban
            | Self::ExploiterGreed
            | Self::ExploiterGunship => default_genome(self.genes()),
        }
    }

    pub fn shipped_genome(self) -> Vec<f32> {
        match self {
            Self::Competitor(id) => id.shipped_genome(),
            #[cfg(feature = "exploiters")]
            Self::ExploiterFlanker => shipped_genome::<rts_ai::exploiters::flanker::Competitor>(),
            #[cfg(feature = "exploiters")]
            Self::ExploiterAmbush => shipped_genome::<rts_ai::exploiters::ambush::Competitor>(),
            #[cfg(feature = "exploiters")]
            Self::ExploiterRush => shipped_genome::<rts_ai::exploiters::rush::Competitor>(),
            #[cfg(feature = "exploiters")]
            Self::ExploiterUrban => shipped_genome::<rts_ai::exploiters::urban::Competitor>(),
            #[cfg(feature = "exploiters")]
            Self::ExploiterGreed => shipped_genome::<rts_ai::exploiters::greed::Competitor>(),
            #[cfg(feature = "exploiters")]
            Self::ExploiterGunship => shipped_genome::<rts_ai::exploiters::gunship::Competitor>(),
        }
    }

    pub fn genome_epoch(self) -> u32 {
        match self {
            Self::Competitor(id) => id.genome_epoch(),
            #[cfg(feature = "exploiters")]
            Self::ExploiterFlanker => rts_ai::exploiters::flanker::Competitor::genome_epoch(),
            #[cfg(feature = "exploiters")]
            Self::ExploiterAmbush => rts_ai::exploiters::ambush::Competitor::genome_epoch(),
            #[cfg(feature = "exploiters")]
            Self::ExploiterRush => rts_ai::exploiters::rush::Competitor::genome_epoch(),
            #[cfg(feature = "exploiters")]
            Self::ExploiterUrban => rts_ai::exploiters::urban::Competitor::genome_epoch(),
            #[cfg(feature = "exploiters")]
            Self::ExploiterGreed => rts_ai::exploiters::greed::Competitor::genome_epoch(),
            #[cfg(feature = "exploiters")]
            Self::ExploiterGunship => rts_ai::exploiters::gunship::Competitor::genome_epoch(),
        }
    }

    pub fn genome_json_path(self) -> PathBuf {
        match self {
            Self::Competitor(id) => {
                format!("crates/rts-ai/src/competitors/{}/genome.json", id.as_str()).into()
            }
            #[cfg(feature = "exploiters")]
            Self::ExploiterFlanker => "crates/rts-ai/src/exploiters/flanker/genome.json".into(),
            #[cfg(feature = "exploiters")]
            Self::ExploiterAmbush => "crates/rts-ai/src/exploiters/ambush/genome.json".into(),
            #[cfg(feature = "exploiters")]
            Self::ExploiterRush => "crates/rts-ai/src/exploiters/rush_genome.json".into(),
            #[cfg(feature = "exploiters")]
            Self::ExploiterUrban => "crates/rts-ai/src/exploiters/urban_genome.json".into(),
            #[cfg(feature = "exploiters")]
            Self::ExploiterGreed => "crates/rts-ai/src/exploiters/greed_genome.json".into(),
            #[cfg(feature = "exploiters")]
            Self::ExploiterGunship => "crates/rts-ai/src/exploiters/gunship_genome.json".into(),
        }
    }

    pub fn matches_spec(self, spec: &BotSpec) -> bool {
        match (self, spec) {
            (Self::Competitor(a), BotSpec::Competitor(b)) => a == *b,
            #[cfg(feature = "exploiters")]
            (Self::ExploiterFlanker, BotSpec::ExploiterFlanker)
            | (Self::ExploiterAmbush, BotSpec::ExploiterAmbush)
            | (Self::ExploiterRush, BotSpec::ExploiterRush)
            | (Self::ExploiterUrban, BotSpec::ExploiterUrban)
            | (Self::ExploiterGreed, BotSpec::ExploiterGreed)
            | (Self::ExploiterGunship, BotSpec::ExploiterGunship) => true,
            _ => false,
        }
    }

    pub fn evolved_spec(self, genome: Arc<[f32]>) -> BotSpec {
        let label = self.as_str().to_string();
        match self {
            Self::Competitor(id) => BotSpec::Evolved { id, genome, label },
            #[cfg(feature = "exploiters")]
            Self::ExploiterFlanker => BotSpec::EvolvedExploiter {
                kind: ExploiterKind::Flanker,
                genome,
                label,
            },
            #[cfg(feature = "exploiters")]
            Self::ExploiterAmbush => BotSpec::EvolvedExploiter {
                kind: ExploiterKind::Ambush,
                genome,
                label,
            },
            #[cfg(feature = "exploiters")]
            Self::ExploiterRush => BotSpec::EvolvedExploiter {
                kind: ExploiterKind::Rush,
                genome,
                label,
            },
            #[cfg(feature = "exploiters")]
            Self::ExploiterUrban => BotSpec::EvolvedExploiter {
                kind: ExploiterKind::Urban,
                genome,
                label,
            },
            #[cfg(feature = "exploiters")]
            Self::ExploiterGreed => BotSpec::EvolvedExploiter {
                kind: ExploiterKind::Greed,
                genome,
                label,
            },
            #[cfg(feature = "exploiters")]
            Self::ExploiterGunship => BotSpec::EvolvedExploiter {
                kind: ExploiterKind::Gunship,
                genome,
                label,
            },
        }
    }
}

/// Specification for constructing a bot team in self-play tournaments.
#[derive(Debug, Clone)]
pub enum BotSpec {
    /// Dedicated model-agent-owned competitor bot (`crates/rts-ai/src/competitors/<id>/`).
    Competitor(CompetitorId),
    /// The same bot with a genome other than the one it ships with.
    Evolved {
        id: CompetitorId,
        genome: Arc<[f32]>,
        label: String,
    },
    /// Most recent league winner (Round 11 `opus_med` @ `0913826`); Elo anchor at `1900.0`.
    #[cfg_attr(not(feature = "hof_anchors"), allow(dead_code))]
    HofPrev1,
    /// Winner of the round before that (Round 10 `sonnet_high` @ `b9ed198`).
    #[cfg_attr(not(feature = "hof_anchors"), allow(dead_code))]
    HofPrev2,
    /// Most recent league winner (`hof:prev1`) with a +20% base passive income multiplier (`1.20x`).
    #[cfg_attr(not(feature = "hof_anchors"), allow(dead_code))]
    HofPrev1Boost,
    /// Specialist sparring exploiter: two-wing flanker & derrick raider (`exp:flanker`).
    #[cfg_attr(not(feature = "exploiters"), allow(dead_code))]
    ExploiterFlanker,
    /// Specialist sparring exploiter: stealth-spotter ambusher & territorial creeper (`exp:ambush`).
    #[cfg_attr(not(feature = "exploiters"), allow(dead_code))]
    ExploiterAmbush,
    /// Specialist sparring exploiter: early Infantry/Engineer Derrick-rush & harass (`exp:rush`).
    #[cfg_attr(not(feature = "exploiters"), allow(dead_code))]
    ExploiterRush,
    /// Specialist sparring exploiter: Civilian-garrison & Forest stealth spotter + Arty/Smoke (`exp:urban`).
    #[cfg_attr(not(feature = "exploiters"), allow(dead_code))]
    ExploiterUrban,
    /// Specialist sparring exploiter: 4-Engineer Derrick boom + 2-Factory + Helipad economy (`exp:greed`).
    #[cfg_attr(not(feature = "exploiters"), allow(dead_code))]
    ExploiterGreed,
    /// Specialist sparring exploiter: air-first gunship fleet, rear-arc rocket strikes (`exp:gunship`).
    #[cfg_attr(not(feature = "exploiters"), allow(dead_code))]
    ExploiterGunship,
    /// Evolved exploiter genome used during `rts-arena evolve`.
    #[cfg(feature = "exploiters")]
    EvolvedExploiter {
        kind: ExploiterKind,
        genome: Arc<[f32]>,
        label: String,
    },
}

impl BotSpec {
    pub fn parse(spec: &str) -> Result<Self, String> {
        match spec {
            "hof:prev1" | "hof:r23_opus" | "hof_prev1" | "hof_r23_opus" => {
                Self::require_hof(spec, Self::HofPrev1)
            }
            "hof:prev2" | "hof:r22_neon" | "hof_prev2" | "hof_r22_neon" => {
                Self::require_hof(spec, Self::HofPrev2)
            }
            "hof:boss" | "hof:prev1_boost" | "hof:prev1+20" | "hof_boss" | "hof_prev1_boost" => {
                Self::require_hof(spec, Self::HofPrev1Boost)
            }
            "exp:flanker" | "exploiter:flanker" | "exp_flanker" | "exploiter_flanker" => {
                Self::require_exploiters(spec, Self::ExploiterFlanker)
            }
            "exp:ambush" | "exploiter:ambush" | "exp_ambush" | "exploiter_ambush" => {
                Self::require_exploiters(spec, Self::ExploiterAmbush)
            }
            "exp:rush" | "exploiter:rush" | "exp_rush" | "exploiter_rush" => {
                Self::require_exploiters(spec, Self::ExploiterRush)
            }
            "exp:urban" | "exploiter:urban" | "exp_urban" | "exploiter_urban" => {
                Self::require_exploiters(spec, Self::ExploiterUrban)
            }
            "exp:greed" | "exploiter:greed" | "exp_greed" | "exploiter_greed" => {
                Self::require_exploiters(spec, Self::ExploiterGreed)
            }
            "exp:gunship" | "exploiter:gunship" | "exp_gunship" | "exploiter_gunship" => {
                Self::require_exploiters(spec, Self::ExploiterGunship)
            }
            s if s.starts_with("bot:") => {
                Self::parse_competitor(&s[4..])
            }
            s if CompetitorId::parse(s).is_some() => Self::parse_competitor(s),
            other => Err(format!(
                "Unknown BotSpec '{other}'. Expected: hof:prev1, hof:prev2 or bot:<competitor>[@defaults|@<genome.json>]"
            )),
        }
    }

    /// `<id>`, `<id>@defaults` (default genes) or `<id>@<genome.json>`.
    fn parse_competitor(spec: &str) -> Result<Self, String> {
        let (name, source) = match spec.split_once('@') {
            Some((name, source)) => (name, Some(source)),
            None => (spec, None),
        };
        let id =
            CompetitorId::parse(name).ok_or_else(|| format!("Unknown competitor bot '{name}'"))?;
        if !id.is_enabled() {
            return Err(format!(
                "Competitor '{}' is not enabled in this build (compile with --features bot_{})",
                id.as_str(),
                id.as_str()
            ));
        }
        let Some(source) = source else {
            return Ok(Self::Competitor(id));
        };
        if id.genes().is_empty() {
            return Err(format!("Competitor '{}' has no genes", id.as_str()));
        }
        let genome = if source == "defaults" {
            id.default_genome()
        } else {
            let raw = fs::read_to_string(source)
                .map_err(|e| format!("Failed to read genome {source}: {e}"))?;
            GenomeFile::parse(&raw)
                .map_err(|e| format!("{source}: {e}"))?
                .genome_for_epoch(id.genes(), id.genome_epoch())
        };
        Ok(Self::Evolved {
            id,
            genome: genome.into(),
            label: format!("{}@{source}", id.as_str()),
        })
    }

    /// Rejects a Hall-of-Fame spec when the frozen snapshots are not compiled in.
    fn require_hof(spec: &str, anchor: Self) -> Result<Self, String> {
        if cfg!(feature = "hof_anchors") {
            Ok(anchor)
        } else {
            Err(format!(
                "Hall-of-Fame anchor '{spec}' not compiled into this binary; rebuild with --features hof_anchors"
            ))
        }
    }

    /// Rejects an exploiter spec when `exploiters` is not compiled in.
    fn require_exploiters(spec: &str, bot: Self) -> Result<Self, String> {
        if cfg!(feature = "exploiters") {
            Ok(bot)
        } else {
            Err(format!(
                "Exploiter bot '{spec}' not compiled into this binary; rebuild with --features exploiters"
            ))
        }
    }

    /// Base passive income multiplier applied to this bot's players (matches AI difficulty scaling).
    pub fn income_multiplier(&self) -> f32 {
        match self {
            Self::HofPrev1Boost => 1.20,
            Self::ExploiterFlanker
            | Self::ExploiterAmbush
            | Self::ExploiterRush
            | Self::ExploiterUrban
            | Self::ExploiterGreed
            | Self::ExploiterGunship => 1.10,
            #[cfg(feature = "exploiters")]
            Self::EvolvedExploiter { .. } => 1.10,
            _ => 1.0,
        }
    }

    pub fn label(&self) -> String {
        match self {
            Self::Competitor(cid) => cid.as_str().to_string(),
            Self::Evolved { label, .. } => label.clone(),
            #[cfg(feature = "exploiters")]
            Self::EvolvedExploiter { label, .. } => label.clone(),
            Self::HofPrev1 => "hof_r23_opus".to_string(),
            Self::HofPrev2 => "hof_r22_neon".to_string(),
            Self::HofPrev1Boost => "hof_boss".to_string(),
            Self::ExploiterFlanker => "exp_flanker".to_string(),
            Self::ExploiterAmbush => "exp_ambush".to_string(),
            Self::ExploiterRush => "exp_rush".to_string(),
            Self::ExploiterUrban => "exp_urban".to_string(),
            Self::ExploiterGreed => "exp_greed".to_string(),
            Self::ExploiterGunship => "exp_gunship".to_string(),
        }
    }

    pub fn instantiate(
        &self,
        player_id: u8,
        team_id: u8,
        difficulty: BotDifficulty,
    ) -> Box<dyn CompetitorBot> {
        match self {
            Self::Competitor(cid) => cid.create(player_id, team_id, difficulty),
            Self::Evolved { id, genome, .. } => {
                id.create_with_genome(player_id, team_id, difficulty, genome)
            }
            #[cfg(feature = "hof_anchors")]
            Self::HofPrev1 | Self::HofPrev1Boost => Box::new(rts_ai::hof_prev1::Competitor::new(
                player_id, team_id, difficulty,
            )),
            #[cfg(feature = "hof_anchors")]
            Self::HofPrev2 => Box::new(rts_ai::hof_prev2::Competitor::new(
                player_id, team_id, difficulty,
            )),
            #[cfg(not(feature = "hof_anchors"))]
            Self::HofPrev1 | Self::HofPrev2 | Self::HofPrev1Boost => {
                panic!("{} requires --features hof_anchors", self.label())
            }
            #[cfg(feature = "exploiters")]
            Self::ExploiterFlanker => Box::new(rts_ai::exploiters::flanker::Competitor::new(
                player_id, team_id, difficulty,
            )),
            #[cfg(feature = "exploiters")]
            Self::ExploiterAmbush => Box::new(rts_ai::exploiters::ambush::Competitor::new(
                player_id, team_id, difficulty,
            )),
            #[cfg(feature = "exploiters")]
            Self::ExploiterRush => Box::new(rts_ai::exploiters::rush::Competitor::new(
                player_id, team_id, difficulty,
            )),
            #[cfg(feature = "exploiters")]
            Self::ExploiterUrban => Box::new(rts_ai::exploiters::urban::Competitor::new(
                player_id, team_id, difficulty,
            )),
            #[cfg(feature = "exploiters")]
            Self::ExploiterGreed => Box::new(rts_ai::exploiters::greed::Competitor::new(
                player_id, team_id, difficulty,
            )),
            #[cfg(feature = "exploiters")]
            Self::ExploiterGunship => Box::new(rts_ai::exploiters::gunship::Competitor::new(
                player_id, team_id, difficulty,
            )),
            #[cfg(feature = "exploiters")]
            Self::EvolvedExploiter { kind, genome, .. } => match kind {
                ExploiterKind::Flanker => {
                    Box::new(rts_ai::exploiters::flanker::Competitor::from_genome(
                        player_id, team_id, difficulty, genome,
                    ))
                }
                ExploiterKind::Ambush => {
                    Box::new(rts_ai::exploiters::ambush::Competitor::from_genome(
                        player_id, team_id, difficulty, genome,
                    ))
                }
                ExploiterKind::Rush => Box::new(rts_ai::exploiters::rush::Competitor::from_genome(
                    player_id, team_id, difficulty, genome,
                )),
                ExploiterKind::Urban => {
                    Box::new(rts_ai::exploiters::urban::Competitor::from_genome(
                        player_id, team_id, difficulty, genome,
                    ))
                }
                ExploiterKind::Greed => {
                    Box::new(rts_ai::exploiters::greed::Competitor::from_genome(
                        player_id, team_id, difficulty, genome,
                    ))
                }
                ExploiterKind::Gunship => {
                    Box::new(rts_ai::exploiters::gunship::Competitor::from_genome(
                        player_id, team_id, difficulty, genome,
                    ))
                }
            },
            #[cfg(not(feature = "exploiters"))]
            Self::ExploiterFlanker
            | Self::ExploiterAmbush
            | Self::ExploiterRush
            | Self::ExploiterUrban
            | Self::ExploiterGreed
            | Self::ExploiterGunship => {
                panic!("{} requires --features exploiters", self.label())
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(feature = "hof_anchors")]
    #[test]
    fn hof_specs_parse_and_labels_match_bot_ids() {
        for (specs, label) in [
            (
                ["hof:prev1", "hof:r23_opus", "hof_prev1", "hof_r23_opus"],
                "hof_r23_opus",
            ),
            (
                ["hof:prev2", "hof:r22_neon", "hof_prev2", "hof_r22_neon"],
                "hof_r22_neon",
            ),
        ] {
            for spec in specs {
                let parsed = BotSpec::parse(spec).unwrap();
                assert_eq!(parsed.label(), label);
                assert_eq!(parsed.instantiate(0, 0, BotDifficulty::Hard).id(), label);
                assert!((parsed.income_multiplier() - 1.0).abs() < 1e-5);
            }
        }
        for spec in [
            "hof:boss",
            "hof:prev1_boost",
            "hof:prev1+20",
            "hof_boss",
            "hof_prev1_boost",
        ] {
            let parsed = BotSpec::parse(spec).unwrap();
            assert_eq!(parsed.label(), "hof_boss");
            assert!((parsed.income_multiplier() - 1.20).abs() < 1e-5);
            assert_eq!(
                parsed.instantiate(0, 0, BotDifficulty::Hard).id(),
                "hof_r23_opus"
            );
        }
    }

    #[cfg(not(feature = "hof_anchors"))]
    #[test]
    fn hof_specs_report_the_missing_feature() {
        for spec in ["hof:prev1", "hof:prev2"] {
            assert!(BotSpec::parse(spec)
                .unwrap_err()
                .contains("--features hof_anchors"));
        }
    }

    #[test]
    fn retired_specs_are_rejected() {
        for spec in ["hof:r5_opus", "hof:r8_neon", "baseline", "current"] {
            assert!(BotSpec::parse(spec).is_err());
        }
    }

    #[cfg(feature = "exploiters")]
    #[test]
    fn exploiter_specs_parse_and_labels_match_bot_ids() {
        for (specs, label) in [
            (
                ["exp:flanker", "exploiter:flanker", "exp_flanker"],
                "exp_flanker",
            ),
            (
                ["exp:ambush", "exploiter:ambush", "exp_ambush"],
                "exp_ambush",
            ),
            (["exp:rush", "exploiter:rush", "exp_rush"], "exp_rush"),
            (["exp:urban", "exploiter:urban", "exp_urban"], "exp_urban"),
            (["exp:greed", "exploiter:greed", "exp_greed"], "exp_greed"),
            (["exp:gunship", "exploiter:gunship", "exp_gunship"], "exp_gunship"),
        ] {
            for spec in specs {
                let parsed = BotSpec::parse(spec).unwrap();
                assert_eq!(parsed.label(), label);
                assert_eq!(parsed.instantiate(0, 0, BotDifficulty::Hard).id(), label);
                assert!((parsed.income_multiplier() - 1.10).abs() < 1e-5);
            }
        }
        for spec in [
            "hof:boss",
            "hof:prev1_boost",
            "hof:prev1+20",
            "hof_boss",
            "hof_prev1_boost",
        ] {
            let parsed = BotSpec::parse(spec).unwrap();
            assert_eq!(parsed.label(), "hof_boss");
            assert!((parsed.income_multiplier() - 1.20).abs() < 1e-5);
            assert_eq!(
                parsed.instantiate(0, 0, BotDifficulty::Hard).id(),
                "hof_r23_opus"
            );
        }
    }

    #[test]
    fn genome_specs_parse() {
        let id = CompetitorId::SonnetHigh;
        if !id.is_enabled() {
            return;
        }
        let genome_of = |spec: &str| match BotSpec::parse(spec) {
            Ok(BotSpec::Evolved { genome, .. }) => genome.to_vec(),
            other => panic!("{spec}: {other:?}"),
        };
        assert_eq!(genome_of("bot:sonnet_high@defaults"), id.default_genome());
        assert!(matches!(
            BotSpec::parse("bot:sonnet_high"),
            Ok(BotSpec::Competitor(_))
        ));
        assert!(BotSpec::parse("bot:sonnet_high@/no/such/file.json").is_err());
        assert!(BotSpec::parse("bot:nobody@defaults").is_err());
        let shipped = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../rts-ai/src/competitors/sonnet_high/genome.json"
        );
        assert_eq!(
            genome_of(&format!("bot:sonnet_high@{shipped}")),
            id.shipped_genome()
        );
    }
}
