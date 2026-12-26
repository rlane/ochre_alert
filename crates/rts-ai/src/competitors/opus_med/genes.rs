//! Constants tuned by `rts-arena evolve` (see `docs/AI_GENOME_EVOLUTION.md`).
//!
//! Edit names, defaults and ranges here. `genome.json` is written only by the tool; changing a
//! default discards that gene's evolved value.

crate::gene::genes! {
    pub struct Params {
        /// A wave turns back once our power falls below this share of what its launch needed.
        give_up: f32 = 0.55, 0.3..=0.9;
        /// Launch margin demanded over the symmetric-economy estimate; fades by 0.3 in 3 minutes.
        prior_margin: f32 = 1.65, 1.1..=2.4;
        /// Multiplier on the launch power floor in team games.
        team_power_scale: f32 = 1.2, 0.8..=2.0;
        /// Break off when local enemy power exceeds ours by this factor.
        retreat_ratio: f32 = 1.2, 0.8..=2.0;
        /// How far ahead of the home Tank line the two Infantry pickets dig in.
        picket_lead: f32 = 24.0, 12.0..=40.0;
        /// Charge unseen guns while they number at most this many per healthy Tank of ours.
        storm_odds: f32 = 1.5, 0.6..=3.0;
        /// While no enemy is near, home Tanks below this share of their health dock for repair.
        dock_hp: f32 = 0.75, 0.5..=0.9375;
        /// Edge over the estimated enemy army that a winning team needs to press on.
        press_margin: f32 = 1.6, 1.1..=2.4;
        /// Second of the match from which teams attack at even strength, to leave time to finish.
        team_parity_sec: f32 = 850.0, 600.0..=1080.0;
        /// Second of a duel until which the army lets the rival attack first.
        hold_sec: f32 = 1450.0, 600.0..=1500.0;
        /// The same for team games.
        team_hold_sec: f32 = 1150.0, 600.0..=1400.0;
        /// Lead in destroyed combat power that ends the wait: their wave is broken, strike back.
        strike_edge: f32 = 25.0, 5.0..=60.0;
    }
}

impl Default for Params {
    fn default() -> Self {
        Self::decode(&crate::gene::default_genome(GENES))
    }
}
