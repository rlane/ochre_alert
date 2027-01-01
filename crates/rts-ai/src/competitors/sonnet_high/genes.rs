//! Constants tuned by `rts-arena evolve` (see `docs/AI_GENOME_EVOLUTION.md`).
//!
//! Edit names, defaults and ranges here; `genome.json` holds evolved values and is written only by
//! the tool. Changing a default discards that gene's evolved value.

crate::gene::genes! {
    pub struct Params {
        /// `line`: fewest Tanks that advance on an enemy who has fewer.
        strike_min_tanks: usize = 10, 4..=16;
        /// `line`: Tanks it wants beyond the enemy Tanks seen lately.
        tank_lead: usize = 3, 0..=8;
        /// Break off when local enemy strength exceeds ours by this factor.
        retreat_ratio: f32 = 1.1, 0.7..=1.8;
        /// Tanks open fire on units within this distance (cannon range is the upper limit).
        engage_range: f32 = 40.0, 28.0..=48.0;
        /// Break off once this share of the Tanks sent forward has been destroyed.
        abort_loss: f32 = 0.3, 0.1..=0.8;
    }
}

/// How far a Tank steps sideways when a friend blocks its shot.
pub const SIDESTEP: f32 = 5.6295;
/// 1v1 values of `retreat_ratio` and `engage_range`.
const SOLO_RETREAT_RATIO: f32 = 1.3;
const SOLO_ENGAGE_RANGE: f32 = 48.0;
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
