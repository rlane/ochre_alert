//! Tunable strategic & tactical constants ("genes") for Gemini Neon High (`neon_high`).
//!
//! Evolved offline between rounds by `scripts/evolve-round.sh` (`rts-arena evolve`).
//! Every value in every `[min, max]` range is strictly playable under FoW + 80 APM.

crate::gene::genes! {
    pub struct Params {
        /// Minimum reserve Tanks required before launching a coordinated strike wave
        /// (large >= 300 maps add +1).
        strike_min_tanks: usize = 9, 5..=14;
        /// Enemy-to-friendly local power ratio that triggers a forward wave abort & regroup.
        wave_retreat_ratio: f32 = 1.02, 0.78..=1.35;
        /// Cooldown ticks after aborting a wave before launching the next assault.
        regroup_ticks: u32 = 340, 160..=600;
        /// Tank HP fraction below which a wounded Tank disengages to dock at a Factory.
        combat_dock_hp: f32 = 0.46, 0.25..=0.65;
        /// Tank HP fraction below which an engaged Tank pulls back out of 54t cannon range.
        wounded_pullback_hp: f32 = 0.38, 0.15..=0.55;
        /// Core post-Factory Infantry screen floor protected before Tank credit reserves.
        min_inf_screen: usize = 5, 3..=9;
        /// Maximum post-Factory Infantry trained from genuine surplus credits above Tank upkeep.
        infantry_cap: usize = 11, 6..=18;
        /// Minimum tile clearance from enemy Tanks for shielded Engineer scrap reclamation
        /// (unshielded adds +8 tiles).
        scrap_tank_clearance: f32 = 44.0, 32.0..=58.0;
    }
}
