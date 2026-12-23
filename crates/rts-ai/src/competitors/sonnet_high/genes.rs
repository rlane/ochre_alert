//! Constants tuned by `rts-arena evolve` (see `docs/AI_GENOME_EVOLUTION.md`).
//!
//! Edit names, defaults and ranges here; `genome.json` holds evolved values and is written only by
//! the tool. Changing a default discards that gene's evolved value.

crate::gene::genes! {
    pub struct Params {
        /// Tanks (plus enough power) before a strike. One fewer if no armor was seen; two more
        /// strike regardless of power.
        strike_min_tanks: usize = 6, 3..=9;
        /// Strike power wanted per unit of known enemy strength.
        strike_power_ratio: f32 = 1.2, 0.8..=2.0;
        /// Break off when local enemy strength exceeds ours by this factor.
        retreat_ratio: f32 = 1.1, 0.7..=1.8;
        /// Ticks to regroup after breaking off a strike.
        regroup_ticks: u32 = 140, 40..=300;
        /// Tanks below this HP fraction dock in a Factory.
        dock_hp: f32 = 0.45, 0.25..=0.70;
        /// Infantry screen kept once the Factory is up.
        screen_infantry: usize = 6, 3..=12;
        /// Own Infantry above which spare credits stop buying more.
        infantry_cap: usize = 18, 8..=26;
        /// Screen size multiplier in team games.
        team_screen_scale: f32 = 1.5, 1.0..=2.0;
    }
}
