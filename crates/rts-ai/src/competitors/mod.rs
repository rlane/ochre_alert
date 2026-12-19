//! Multi-agent competitive RTS AI registry (`crates/rts-ai/src/competitors/`).
//!
//! Each competing model-based agent owns EXCLUSIVELY its own submodule directory:
//! - `neon_high`     -> Gemini Neon (High)
//! - `carbon_med`    -> Gemini Carbon (Medium)
//! - `helium_high`   -> Gemini Helium (High)
//! - `hydrogen_high` -> Gemini Hydrogen (High)
//! - `opus_med`      -> Claude Opus 5.5 (Medium)
//! - `sonnet_high`   -> Claude Sonnet 5.5 (High)
//!
//! All competitors consume strictly FoW-filtered [`BotObservation`] and are capped at
//! 120 APM (rolling 60s <= 120 commands, 1s burst <= 6 commands) both internally and
//! independently in `rts-arena`.

pub mod carbon_med;
pub mod helium_high;
pub mod hydrogen_high;
pub mod neon_high;
pub mod opus_med;
pub mod sonnet_high;

use rts_sim::PlayerCommand;

use crate::observe::BotObservation;
use crate::BotDifficulty;

/// Common interface implemented by every competing agent-owned RTS AI.
pub trait CompetitorBot: Send {
    fn id(&self) -> &'static str;
    fn display_name(&self) -> &'static str;
    fn player_id(&self) -> u8;
    fn team_id(&self) -> u8;
    fn think_observation(&mut self, obs: &BotObservation<'_>) -> Vec<PlayerCommand>;
}

/// Stable identifier for all competing model-based bots.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CompetitorId {
    NeonHigh,
    CarbonMed,
    HeliumHigh,
    HydrogenHigh,
    OpusMed,
    SonnetHigh,
}

impl CompetitorId {
    pub const ALL: &'static [CompetitorId] = &[
        Self::NeonHigh,
        Self::CarbonMed,
        Self::HeliumHigh,
        Self::HydrogenHigh,
        Self::OpusMed,
        Self::SonnetHigh,
    ];

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "neon_high" | "neon-high" => Some(Self::NeonHigh),
            "carbon_med" | "carbon-med" => Some(Self::CarbonMed),
            "helium_high" | "helium-high" => Some(Self::HeliumHigh),
            "hydrogen_high" | "hydrogen-high" => Some(Self::HydrogenHigh),
            "opus_med" | "opus-med" => Some(Self::OpusMed),
            "sonnet_high" | "sonnet-high" => Some(Self::SonnetHigh),
            _ => None,
        }
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::NeonHigh => "neon_high",
            Self::CarbonMed => "carbon_med",
            Self::HeliumHigh => "helium_high",
            Self::HydrogenHigh => "hydrogen_high",
            Self::OpusMed => "opus_med",
            Self::SonnetHigh => "sonnet_high",
        }
    }

    pub const fn display_name(self) -> &'static str {
        match self {
            Self::NeonHigh => "Gemini Neon High",
            Self::CarbonMed => "Gemini Carbon Medium",
            Self::HeliumHigh => "Gemini Helium High",
            Self::HydrogenHigh => "Gemini Hydrogen High",
            Self::OpusMed => "Claude Opus 5.5 Medium",
            Self::SonnetHigh => "Claude Sonnet 5.5 High",
        }
    }

    pub fn create(
        self,
        player_id: u8,
        team_id: u8,
        difficulty: BotDifficulty,
    ) -> Box<dyn CompetitorBot> {
        match self {
            Self::NeonHigh => Box::new(neon_high::Competitor::new(player_id, team_id, difficulty)),
            Self::CarbonMed => Box::new(carbon_med::Competitor::new(player_id, team_id, difficulty)),
            Self::HeliumHigh => Box::new(helium_high::Competitor::new(player_id, team_id, difficulty)),
            Self::HydrogenHigh => Box::new(hydrogen_high::Competitor::new(player_id, team_id, difficulty)),
            Self::OpusMed => Box::new(opus_med::Competitor::new(player_id, team_id, difficulty)),
            Self::SonnetHigh => Box::new(sonnet_high::Competitor::new(player_id, team_id, difficulty)),
        }
    }
}
