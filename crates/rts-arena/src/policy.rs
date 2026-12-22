//! Bot policy specifications (`BotSpec`) and live bot instances for `rts-arena`.

use std::fs;
use std::path::Path;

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
                let id = &s[4..];
                let cid = CompetitorId::parse(id)
                    .ok_or_else(|| format!("Unknown competitor bot '{id}'"))?;
                if !cid.is_enabled() {
                    return Err(format!(
                        "Competitor '{}' is not enabled in this build (compile with --features bot_{})",
                        cid.as_str(),
                        cid.as_str()
                    ));
                }
                Ok(Self::Competitor(cid))
            }
            s if CompetitorId::parse(s).is_some() => {
                let cid = CompetitorId::parse(s).unwrap();
                if !cid.is_enabled() {
                    return Err(format!(
                        "Competitor '{}' is not enabled in this build (compile with --features bot_{})",
                        cid.as_str(),
                        cid.as_str()
                    ));
                }
                Ok(Self::Competitor(cid))
            }
            s if s.starts_with("file:") => {
                let path = &s[5..];
                Self::from_file(Path::new(path))
            }
            path if Path::new(path).exists() => Self::from_file(Path::new(path)),
            other => Err(format!(
                "Unknown BotSpec '{other}'. Expected: baseline, current, hof:prev1, hof:prev2, bot:<competitor>, arch:*, or file:<path.json>"
            )),
        }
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
}
