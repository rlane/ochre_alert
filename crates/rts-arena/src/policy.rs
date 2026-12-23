//! Bot policy specifications (`BotSpec`) and live bot instances for `rts-arena`.

use std::fs;
use std::path::Path;
use std::sync::Arc;

use rts_ai::gene::GenomeFile;
use rts_ai::{
    BaselineV0Bot, BotDifficulty, BotGenome, BotObservation, CompetitorBot, CompetitorId,
    SkirmishBot,
};
use rts_sim::PlayerCommand;

/// Specification for constructing a bot team in self-play tournaments.
#[derive(Debug, Clone)]
#[allow(clippy::large_enum_variant)]
pub enum BotSpec {
    /// Frozen Iteration-0 original AI (under 80 APM ceiling).
    BaselineV0,
    /// Current `SkirmishBot` using default `BotGenome`.
    Current,
    /// `SkirmishBot` configured with a specific [`BotGenome`].
    Genome(BotGenome),
    /// Dedicated model-agent-owned competitor bot (`crates/rts-ai/src/competitors/<id>/`).
    Competitor(CompetitorId),
    /// The same bot with a genome other than the one it ships with.
    Evolved {
        id: CompetitorId,
        genome: Arc<[f32]>,
        label: String,
    },
    /// Most recent league winner (Round 9 `neon_high` @ `79f792d`); Elo anchor at `1900.0`.
    #[cfg_attr(not(feature = "hof_anchors"), allow(dead_code))]
    HofPrev1,
    /// Winner of the round before that (Round 8 `neon_high` @ `41823e1`).
    #[cfg_attr(not(feature = "hof_anchors"), allow(dead_code))]
    HofPrev2,
}

impl BotSpec {
    pub fn parse(spec: &str) -> Result<Self, String> {
        match spec {
            "baseline" | "v0" | "baseline_v0" => Ok(Self::BaselineV0),
            "current" | "champion" => Ok(Self::Current),
            "arch:inf_rush" => Ok(Self::Genome(BotGenome::archetype_infantry_rush())),
            "arch:armor" | "arch:armor_push" => Ok(Self::Genome(BotGenome::archetype_armor_push())),
            "arch:air" | "arch:air_raid" => Ok(Self::Genome(BotGenome::archetype_air_raid())),
            "arch:turtle" | "arch:turtle_eco" => Ok(Self::Genome(BotGenome::archetype_turtle_eco())),
            "hof:prev1" | "hof:r9_neon" | "hof_prev1" | "hof_r9_neon" => {
                Self::require_hof(spec, Self::HofPrev1)
            }
            "hof:prev2" | "hof:r8_neon" | "hof_prev2" | "hof_r8_neon" => {
                Self::require_hof(spec, Self::HofPrev2)
            }
            s if s.starts_with("bot:") => {
                Self::parse_competitor(&s[4..])
            }
            s if CompetitorId::parse(s).is_some() => Self::parse_competitor(s),
            s if s.starts_with("file:") => {
                let path = &s[5..];
                Self::from_file(Path::new(path))
            }
            path if Path::new(path).exists() => Self::from_file(Path::new(path)),
            other => Err(format!(
                "Unknown BotSpec '{other}'. Expected: baseline, current, hof:prev1, hof:prev2, bot:<competitor>[@defaults|@<genome.json>], arch:*, or file:<path.json>"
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
                .genome(id.genes())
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

    pub fn from_file(path: &Path) -> Result<Self, String> {
        let raw = fs::read_to_string(path)
            .map_err(|e| format!("Failed to read genome {}: {e}", path.display()))?;
        let mut genome: BotGenome = serde_json::from_str(&raw)
            .map_err(|e| format!("Failed to parse genome {}: {e}", path.display()))?;
        genome.clamp();
        Ok(Self::Genome(genome))
    }

    pub fn label(&self) -> String {
        match self {
            Self::BaselineV0 => "baseline_v0".to_string(),
            Self::Current => "current".to_string(),
            Self::Genome(g) => g.name.clone(),
            Self::Competitor(cid) => cid.as_str().to_string(),
            Self::Evolved { label, .. } => label.clone(),
            Self::HofPrev1 => "hof_r9_neon".to_string(),
            Self::HofPrev2 => "hof_r8_neon".to_string(),
        }
    }

    pub fn instantiate(
        &self,
        player_id: u8,
        team_id: u8,
        difficulty: BotDifficulty,
    ) -> BotInstance {
        match self {
            Self::BaselineV0 => {
                BotInstance::Baseline(BaselineV0Bot::new(player_id, team_id, difficulty))
            }
            Self::Current => {
                BotInstance::Skirmish(SkirmishBot::new(player_id, team_id, difficulty))
            }
            Self::Genome(g) => BotInstance::Skirmish(SkirmishBot::with_genome(
                player_id,
                team_id,
                difficulty,
                g.clone(),
            )),
            Self::Competitor(cid) => {
                BotInstance::Competitor(cid.create(player_id, team_id, difficulty))
            }
            Self::Evolved { id, genome, .. } => BotInstance::Competitor(
                id.create_with_genome(player_id, team_id, difficulty, genome),
            ),
            #[cfg(feature = "hof_anchors")]
            Self::HofPrev1 => BotInstance::Competitor(Box::new(
                rts_ai::hof_prev1::Competitor::new(player_id, team_id, difficulty),
            )),
            #[cfg(feature = "hof_anchors")]
            Self::HofPrev2 => BotInstance::Competitor(Box::new(
                rts_ai::hof_prev2::Competitor::new(player_id, team_id, difficulty),
            )),
            #[cfg(not(feature = "hof_anchors"))]
            Self::HofPrev1 | Self::HofPrev2 => {
                panic!("{} requires --features hof_anchors", self.label())
            }
        }
    }
}

/// Live polymorphic bot instance running inside a match.
#[allow(clippy::large_enum_variant)]
pub enum BotInstance {
    Baseline(BaselineV0Bot),
    Skirmish(SkirmishBot),
    Competitor(Box<dyn CompetitorBot>),
}

impl BotInstance {
    pub fn player_id(&self) -> u8 {
        match self {
            Self::Baseline(b) => b.player_id,
            Self::Skirmish(b) => b.player_id,
            Self::Competitor(b) => b.player_id(),
        }
    }

    pub fn team_id(&self) -> u8 {
        match self {
            Self::Baseline(b) => b.team_id,
            Self::Skirmish(b) => b.team_id,
            Self::Competitor(b) => b.team_id(),
        }
    }

    pub fn think_observation(&mut self, obs: &BotObservation<'_>) -> Vec<PlayerCommand> {
        match self {
            Self::Baseline(b) => b.think_observation(obs),
            Self::Skirmish(b) => b.think_observation(obs),
            Self::Competitor(b) => b.think_observation(obs),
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
            (["hof:prev1", "hof:r9_neon"], "hof_r9_neon"),
            (["hof:prev2", "hof:r8_neon"], "hof_r8_neon"),
        ] {
            for spec in specs {
                let parsed = BotSpec::parse(spec).unwrap();
                assert_eq!(parsed.label(), label);
                let BotInstance::Competitor(bot) = parsed.instantiate(0, 0, BotDifficulty::Hard)
                else {
                    panic!("{spec} should instantiate a competitor bot");
                };
                assert_eq!(bot.id(), label);
            }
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
    fn retired_hof_r5_spec_is_rejected() {
        assert!(BotSpec::parse("hof:r5_opus").is_err());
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
