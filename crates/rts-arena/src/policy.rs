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
    /// Frozen Iteration-0 original AI (under 120 APM ceiling).
    BaselineV0,
    /// Current `SkirmishBot` using default `BotGenome`.
    Current,
    /// `SkirmishBot` configured with a specific [`BotGenome`].
    Genome(BotGenome),
    /// Dedicated model-agent-owned competitor bot (`crates/rts-ai/src/competitors/<id>/`).
    Competitor(CompetitorId),
    /// Frozen Round 5 Champion (`opus_med` @ `504b6d8`) for stable cross-round Hall-of-Fame Elo.
    #[cfg_attr(not(feature = "hof_anchors"), allow(dead_code))]
    HofR5Opus,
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
            "hof:r5_opus" | "hof_r5_opus" => {
                #[cfg(feature = "hof_anchors")]
                {
                    Ok(Self::HofR5Opus)
                }
                #[cfg(not(feature = "hof_anchors"))]
                {
                    Err("Hall-of-Fame anchor 'hof:r5_opus' not compiled into this binary; rebuild with --features hof_anchors".to_string())
                }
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
                "Unknown BotSpec '{other}'. Expected: baseline, current, bot:<competitor>, arch:*, or file:<path.json>"
            )),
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
            Self::HofR5Opus => "hof_r5_opus".to_string(),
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
            Self::HofR5Opus => {
                #[cfg(feature = "hof_anchors")]
                {
                    BotInstance::Competitor(Box::new(rts_ai::hof_r5_opus::Competitor::new(
                        player_id, team_id, difficulty,
                    )))
                }
                #[cfg(not(feature = "hof_anchors"))]
                {
                    panic!("hof_r5_opus requires --features hof_anchors")
                }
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
