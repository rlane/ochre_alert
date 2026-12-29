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
//! 80 APM (rolling 60s <= 80 commands, 1s burst <= 6 commands) both internally and
//! independently in `rts-arena`.

#[allow(clippy::all)]
#[cfg(feature = "bot_carbon_med")]
pub mod carbon_med;
#[allow(clippy::all)]
#[cfg(feature = "bot_helium_high")]
pub mod helium_high;
#[allow(clippy::all)]
#[cfg(feature = "bot_hydrogen_high")]
pub mod hydrogen_high;
#[allow(clippy::all)]
#[cfg(feature = "bot_neon_high")]
pub mod neon_high;
#[allow(clippy::all)]
#[cfg(feature = "bot_opus_med")]
pub mod opus_med;
#[allow(clippy::all)]
#[cfg(feature = "bot_sonnet_high")]
pub mod sonnet_high;

use rts_sim::PlayerCommand;

use crate::gene::{default_genome, Gene, GenomeFile};
use crate::observe::{BotObservation, ObservedNoise};
use crate::plan::Plan;
use crate::thoughts::Thought;
use crate::BotDifficulty;

/// Common interface implemented by every competing agent-owned RTS AI.
pub trait CompetitorBot: Send {
    fn id(&self) -> &'static str;
    fn display_name(&self) -> &'static str;
    fn player_id(&self) -> u8;
    fn team_id(&self) -> u8;
    fn think_observation(&mut self, obs: &BotObservation<'_>) -> Vec<PlayerCommand>;

    /// The gunfire that the bot's team hears now, right before every [`Self::think_observation`].
    /// It has the same noises that human players are shown. While a unit keeps firing, its noise
    /// stays and `age_ticks` starts over with each shot.
    fn hear(&mut self, _noises: &[ObservedNoise]) {}

    /// The different ways in which the bot can play a match. See [`crate::plan`].
    fn plans(&self) -> &'static [Plan] {
        &[]
    }

    /// Follow this entry of [`Self::plans`] for the whole match. Called at most once, before the
    /// first [`Self::think_observation`]. If it is not called, the bot follows the first plan.
    fn follow_plan(&mut self, _plan: usize) {}

    /// What the bot has on its mind, in plain words for human players, such as "Their base looks
    /// weak, sending 6 tanks". Asked after every [`Self::think_observation`]. Everybody sees it,
    /// enemies too, and it has no effect on the match. See [`crate::thoughts`] for the limits.
    fn take_thought(&mut self) -> Option<Thought> {
        None
    }

    fn snapshot_state(&self) -> Result<serde_json::Value, String> {
        Err(format!("bot '{}' does not support state serialization", self.id()))
    }
}

/// A bot built from a genome: one value in `[0, 1]` per entry of [`EvolvableBot::genes`].
///
/// The defaults describe a bot without genes. To adopt them, a bot overrides all three functions
/// and makes its `new()` call `from_genome` with [`shipped_genome`].
pub trait EvolvableBot: CompetitorBot + Sized + 'static {
    fn genes() -> &'static [Gene] {
        &[]
    }

    /// Contents of the bot's `genome.json`, written only by `rts-arena evolve`.
    fn genome_json() -> &'static str {
        r#"{ "round": 0, "genes": {} }"#
    }

    /// Optional behavioral epoch. Bump this after a major behavioral rewrite to cleanly invalidate
    /// all previously evolved values in `genome.json` without having to perturb every gene default.
    fn genome_epoch() -> u32 {
        0
    }

    fn from_genome(player_id: u8, team_id: u8, difficulty: BotDifficulty, genome: &[f32]) -> Self;
}

/// The evolved genome compiled into a bot, fitted to its current gene table and epoch.
pub fn shipped_genome<B: EvolvableBot>() -> Vec<f32> {
    let file = GenomeFile::parse(B::genome_json()).expect("genome.json compiled into the bot");
    file.genome_for_epoch(B::genes(), B::genome_epoch())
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

/// Evaluates `$body` with `$bot` naming the concrete bot type of a [`CompetitorId`].
macro_rules! with_bot {
    ($id:expr, $bot:ident => $body:expr) => {
        #[allow(unreachable_patterns)]
        match $id {
            #[cfg(feature = "bot_neon_high")]
            CompetitorId::NeonHigh => {
                use neon_high::Competitor as $bot;
                $body
            }
            #[cfg(feature = "bot_carbon_med")]
            CompetitorId::CarbonMed => {
                use carbon_med::Competitor as $bot;
                $body
            }
            #[cfg(feature = "bot_helium_high")]
            CompetitorId::HeliumHigh => {
                use helium_high::Competitor as $bot;
                $body
            }
            #[cfg(feature = "bot_hydrogen_high")]
            CompetitorId::HydrogenHigh => {
                use hydrogen_high::Competitor as $bot;
                $body
            }
            #[cfg(feature = "bot_opus_med")]
            CompetitorId::OpusMed => {
                use opus_med::Competitor as $bot;
                $body
            }
            #[cfg(feature = "bot_sonnet_high")]
            CompetitorId::SonnetHigh => {
                use sonnet_high::Competitor as $bot;
                $body
            }
            other => panic!(
                "Competitor '{}' is not compiled into this binary; rebuild with `--features bot_{}`",
                other.as_str(),
                other.as_str()
            ),
        }
    };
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

    /// Subset of competitors compiled into this binary via Cargo `bot_*` features.
    pub const ENABLED: &'static [CompetitorId] = &[
        #[cfg(feature = "bot_neon_high")]
        Self::NeonHigh,
        #[cfg(feature = "bot_carbon_med")]
        Self::CarbonMed,
        #[cfg(feature = "bot_helium_high")]
        Self::HeliumHigh,
        #[cfg(feature = "bot_hydrogen_high")]
        Self::HydrogenHigh,
        #[cfg(feature = "bot_opus_med")]
        Self::OpusMed,
        #[cfg(feature = "bot_sonnet_high")]
        Self::SonnetHigh,
    ];

    pub const fn is_enabled(self) -> bool {
        match self {
            Self::NeonHigh => cfg!(feature = "bot_neon_high"),
            Self::CarbonMed => cfg!(feature = "bot_carbon_med"),
            Self::HeliumHigh => cfg!(feature = "bot_helium_high"),
            Self::HydrogenHigh => cfg!(feature = "bot_hydrogen_high"),
            Self::OpusMed => cfg!(feature = "bot_opus_med"),
            Self::SonnetHigh => cfg!(feature = "bot_sonnet_high"),
        }
    }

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

    /// Builds the bot with its shipped genome.
    pub fn create(
        self,
        player_id: u8,
        team_id: u8,
        difficulty: BotDifficulty,
    ) -> Box<dyn CompetitorBot> {
        with_bot!(self, Bot => Box::new(Bot::new(player_id, team_id, difficulty)))
    }

    /// Builds the bot with `genome`, which has one value in `[0, 1]` per entry of `genes()`.
    pub fn create_with_genome(
        self,
        player_id: u8,
        team_id: u8,
        difficulty: BotDifficulty,
        genome: &[f32],
    ) -> Box<dyn CompetitorBot> {
        with_bot!(self, Bot => Box::new(Bot::from_genome(player_id, team_id, difficulty, genome)))
    }

    /// See [`CompetitorBot::plans`].
    pub fn plans(self) -> &'static [Plan] {
        self.create(0, 0, BotDifficulty::Hard).plans()
    }

    /// Tunable constants of the bot; empty if it has not adopted any.
    pub fn genes(self) -> &'static [Gene] {
        with_bot!(self, Bot => Bot::genes())
    }

    pub fn shipped_genome(self) -> Vec<f32> {
        with_bot!(self, Bot => shipped_genome::<Bot>())
    }

    pub fn genome_epoch(self) -> u32 {
        with_bot!(self, Bot => Bot::genome_epoch())
    }

    pub fn default_genome(self) -> Vec<f32> {
        default_genome(self.genes())
    }

    /// Rebuilds a competitor bot from a value returned by [`CompetitorBot::snapshot_state`].
    pub fn restore_state(self, state: serde_json::Value) -> Result<Box<dyn CompetitorBot>, String> {
        #[allow(unreachable_patterns)]
        match self {
            #[cfg(feature = "bot_neon_high")]
            Self::NeonHigh => {
                let mut bot: neon_high::Competitor = serde_json::from_value(state)
                    .map_err(|e| format!("failed to deserialize neon_high: {e}"))?;
                bot.attach_script();
                Ok(Box::new(bot))
            }
            #[cfg(feature = "bot_carbon_med")]
            Self::CarbonMed => Ok(Box::new(carbon_med::Competitor::restore_state(state)?)),
            #[cfg(feature = "bot_helium_high")]
            Self::HeliumHigh => {
                let mut bot: helium_high::Competitor = serde_json::from_value(state)
                    .map_err(|e| format!("failed to deserialize helium_high: {e}"))?;
                bot.attach_script();
                Ok(Box::new(bot))
            }
            #[cfg(feature = "bot_hydrogen_high")]
            Self::HydrogenHigh => {
                let bot: hydrogen_high::Competitor = serde_json::from_value(state)
                    .map_err(|e| format!("failed to deserialize hydrogen_high: {e}"))?;
                Ok(Box::new(bot))
            }
            #[cfg(feature = "bot_opus_med")]
            Self::OpusMed => {
                let mut bot: opus_med::Competitor = serde_json::from_value(state)
                    .map_err(|e| format!("failed to deserialize opus_med: {e}"))?;
                bot.attach_script();
                Ok(Box::new(bot))
            }
            #[cfg(feature = "bot_sonnet_high")]
            Self::SonnetHigh => {
                let mut bot: sonnet_high::Competitor = serde_json::from_value(state)
                    .map_err(|e| format!("failed to deserialize sonnet_high: {e}"))?;
                bot.attach_script();
                Ok(Box::new(bot))
            }
            other => Err(format!(
                "Competitor '{}' is not compiled into this binary",
                other.as_str()
            )),
        }
    }
}
