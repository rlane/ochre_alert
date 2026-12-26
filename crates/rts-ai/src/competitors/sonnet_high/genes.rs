//! Constants tuned by `rts-arena evolve` (see `docs/AI_GENOME_EVOLUTION.md`).
//!
//! Edit names, defaults and ranges here; `genome.json` holds evolved values and is written only by
//! the tool. Changing a default discards that gene's evolved value.

crate::gene::genes! {
    pub struct Params {
        /// Tanks (plus enough power) massed before a strike. One fewer if no armor was seen; two more
        /// strike regardless of power.
        strike_min_tanks: usize = 20, 3..=26;
        /// Strike power wanted per unit of known enemy strength.
        strike_power_ratio: f32 = 1.2, 0.8..=2.0;
        /// Break off when local enemy strength exceeds ours by this factor.
        retreat_ratio: f32 = 1.1, 0.7..=1.8;
        /// Infantry screen kept once the Factory is up.
        screen_infantry: usize = 6, 3..=12;
        /// Infantry that march with a strike as spotters; the rest hold at home.
        strike_infantry: usize = 4, 0..=16;
        /// Screen size multiplier in team games.
        team_screen_scale: f32 = 1.5, 1.0..=2.0;
        /// Tanks open fire on units within this distance (cannon range is the upper limit).
        engage_range: f32 = 40.0, 28.0..=53.0;
        /// Infantry trained as insurance before the first Factory (three more against a crowd).
        hedge_infantry: usize = 4, 2..=6;
        /// Reserve strength that is sent after an ongoing strike.
        reinforce_power: f32 = 9.0, 3.0..=20.0;
        /// Break off once this share of the Tanks sent forward has been destroyed.
        abort_loss: f32 = 0.3, 0.1..=0.8;
        /// 1v1: Tanks wanted before pressing an enemy whose armor wave has been destroyed. Alone,
        /// this is the only attack; high means hold the midfield to the end.
        press_tanks: usize = 12, 6..=30;
        /// Team games: share of the way to the enemy base where the reserve holds (0.5 is the
        /// center). 1v1 uses `SOLO_FORWARD`.
        forward_hold: f32 = 0.47, 0.1..=0.55;
    }
}

/// Tanks fewer than usual that still join a teammate's strike.
pub const JOIN_DISCOUNT: usize = 3;
/// How far a Tank steps sideways when a friend blocks its shot.
pub const SIDESTEP: f32 = 5.6295;
/// 1v1 values of `retreat_ratio`, `engage_range`, `screen_infantry` and `forward_hold`.
const SOLO_RETREAT_RATIO: f32 = 1.3;
const SOLO_ENGAGE_RANGE: f32 = 52.0;
const SOLO_SCREEN: usize = 6;
/// 1v1 holding line: closer to the Factory, so reinforcements and repairs are near.
const SOLO_FORWARD: f32 = 0.32;
/// Team games: Infantry each bot keeps of its own once its Factory is up, filled before Tanks.
pub const TEAM_SCREEN: usize = 6;
/// Team games: how far the holding line moves toward the teammate's (0.5 is one shared line).
pub const TEAM_PULL: f32 = 0.5;
/// Team games: Tanks both bots hold together, and this bot alone, before pressing a spent enemy.
pub const TEAM_PRESS: usize = 36;
pub const TEAM_PRESS_OWN: usize = 10;
/// 1v1: reserve Tanks needed before it leaves home for the forward position.
pub const HOLD_TANKS: usize = 4;

impl Params {
    /// The 1v1 set: games without a teammate are tuned apart from team games.
    pub fn solo(self) -> Self {
        Self {
            retreat_ratio: SOLO_RETREAT_RATIO,
            engage_range: SOLO_ENGAGE_RANGE,
            screen_infantry: SOLO_SCREEN,
            forward_hold: SOLO_FORWARD,
            ..self
        }
    }
}
