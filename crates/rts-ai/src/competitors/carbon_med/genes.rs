//! Tunable genetic parameters for **Gemini Carbon Medium** (`carbon_med`).
//!
//! Evolved automatically between submission integration and official tournaments
//! by `scripts/evolve-round.sh`. Keep every value in every `[min, max]` range playable.

crate::gene::genes! {
    pub struct Params {
        /// Minimum Tanks required before launching a main ground offensive wave.
        wave_min_tanks: usize = 6, 3..=9;
        /// Extra army power margin over estimated enemy force required to launch a wave.
        wave_power_lead: usize = 5, 0..=14;
        /// Local enemy-to-friendly power ratio that triggers a tactical regroup pullback.
        retreat_power_ratio: f32 = 1.04, 0.78..=1.35;
        /// Cooldown ticks spent consolidating with reinforcements after breaking off a push.
        regroup_ticks: u32 = 160, 70..=280;
        /// HP fraction below which a damaged Tank docks at a free Factory for full repair.
        combat_dock_hp: f32 = 0.46, 0.28..=0.62;
        /// Post-T2 combined-arms Infantry screen cap in ground armor wars.
        infantry_screen_cap: usize = 10, 5..=18;
        /// Active Tank threshold to latch saving for a 2nd Factory on multi-Derrick eco.
        second_factory_tanks: usize = 5, 3..=9;
        /// Target post-T2 Engineer count when unclaimed Derricks, scrap, or 2+ Factories exist.
        max_field_engineers: usize = 4, 3..=6;
    }
}
