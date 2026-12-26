//! Tunable genetic parameters for **Gemini Carbon Medium** (`carbon_med`).
//!
//! Evolved automatically between submission integration and official tournaments
//! by `scripts/evolve-round.sh`. Keep every value in every `[min, max]` range playable.

crate::gene::genes! {
    pub struct Params {
        /// Minimum Tanks required before launching a main ground offensive wave.
        wave_min_tanks: usize = 12, 6..=16;
        /// Extra army power margin over estimated enemy force required to launch a wave.
        wave_power_lead: usize = 10, 2..=18;
        /// Local enemy-to-friendly power ratio that triggers a tactical regroup pullback.
        retreat_power_ratio: f32 = 1.02, 0.88..=1.35;
        /// Healthy-Tank retention fraction of wave peak below which an outgunned wave retreats.
        wave_keep_frac: f32 = 0.60, 0.44..=0.76;
        /// Cooldown ticks spent consolidating with reinforcements after breaking off a push.
        regroup_ticks: u32 = 240, 160..=380;
        /// Midfield hold offset back from map center as fraction of home-to-center distance.
        midfield_hold_frac: f32 = 0.18, 0.10..=0.26;
        /// HP fraction below which an out-of-combat Tank docks at a nearby free Factory.
        combat_dock_hp: f32 = 0.58, 0.32..=0.66;
        /// Post-T2 combined-arms Infantry screen cap in ground armor wars.
        infantry_screen_cap: usize = 12, 6..=16;
        /// HP fraction below which an unfocused Tank steps behind healthier allied Tanks.
        wounded_kite_hp: f32 = 0.62, 0.35..=0.68;
        /// Target post-T2 Engineer count when unclaimed Derricks, scrap, or 2+ Factories exist.
        max_field_engineers: usize = 3, 2..=5;
    }
}
