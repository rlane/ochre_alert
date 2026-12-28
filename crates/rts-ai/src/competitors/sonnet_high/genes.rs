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
        /// Infantry that march with a strike as spotters; the rest hold at home.
        strike_infantry: usize = 4, 0..=16;
        /// Tanks open fire on units within this distance (cannon range is the upper limit).
        engage_range: f32 = 40.0, 28.0..=48.0;
        /// Reserve strength that is sent after an ongoing strike.
        reinforce_power: f32 = 9.0, 3.0..=20.0;
        /// Break off once this share of the Tanks sent forward has been destroyed.
        abort_loss: f32 = 0.3, 0.1..=0.8;
        /// 1v1: Tanks wanted before pressing an enemy whose armor wave has been destroyed. Alone,
        /// this is the only attack; high means hold the midfield to the end.
        press_tanks: usize = 12, 6..=30;
    }
}

/// Tanks fewer than usual that still join a teammate's strike.
pub const JOIN_DISCOUNT: usize = 3;
/// How far a Tank steps sideways when a friend blocks its shot.
pub const SIDESTEP: f32 = 5.6295;
/// 1v1 values of `retreat_ratio` and `engage_range`.
const SOLO_RETREAT_RATIO: f32 = 1.3;
const SOLO_ENGAGE_RANGE: f32 = 48.0;
/// Team games: Tanks both bots hold together, and this bot alone, before pressing a spent enemy.
pub const TEAM_PRESS: usize = 36;
pub const TEAM_PRESS_OWN: usize = 10;
impl Params {
    /// The 1v1 set: games without a teammate are tuned apart from team games.
    pub fn solo(self) -> Self {
        Self {
            retreat_ratio: SOLO_RETREAT_RATIO,
            engage_range: SOLO_ENGAGE_RANGE,
            ..self
        }
    }
}
