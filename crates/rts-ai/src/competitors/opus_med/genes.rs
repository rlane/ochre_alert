//! Constants tuned by `rts-arena evolve` (see `docs/AI_GENOME_EVOLUTION.md`).
//!
//! Edit names, defaults and ranges here. `genome.json` is written only by the tool; changing a
//! default discards that gene's evolved value.

crate::gene::genes! {
    pub struct Params {
        /// Tanks in reserve before a wave may launch (team games: one fewer each).
        launch_tanks: usize = 6, 3..=9;
        /// Combat power floor for a wave (Infantry = 1, Tank = 4.2).
        launch_power: f32 = 28.0, 16.0..=44.0;
        /// Launch margin demanded over the symmetric-economy estimate; fades by 0.3 in 3 minutes.
        prior_margin: f32 = 1.3, 0.9..=1.6;
        /// Multiplier on the launch power floor in team games.
        team_power_scale: f32 = 1.2, 0.8..=2.0;
        /// Break off when local enemy power exceeds ours by this factor.
        retreat_ratio: f32 = 1.2, 0.8..=2.0;
        /// A wave goes for the enemy base (not a Derrick) once the enemy's estimated army is below
        /// this share of our team's.
        press_ratio: f32 = 0.85, 0.5..=1.15;
        /// Own Infantry above which spare credits wait for Tanks instead.
        infantry_cap: usize = 8, 5..=24;
        /// How far ahead of the home Tank line the two Infantry pickets dig in.
        picket_lead: f32 = 24.0, 12.0..=40.0;
    }
}

impl Default for Params {
    fn default() -> Self {
        Self::decode(&crate::gene::default_genome(GENES))
    }
}
