//! Tunable strategic & tactical constants ("genes") for Gemini Neon High (`neon_high`).
//!
//! Evolved offline between rounds by `scripts/evolve-round.sh` (`rts-arena evolve`).
//! Every value in every `[min, max]` range is strictly playable under FoW + 80 APM.

crate::gene::genes! {
    pub struct Params {
        /// Minimum reserve Tanks required before launching a coordinated strike wave
        /// (large >= 300 maps add +1).
        strike_min_tanks: usize = 11, 6..=16;
        /// Enemy-to-friendly local power ratio that triggers a forward wave abort & regroup.
        wave_retreat_ratio: f32 = 0.94, 0.78..=1.35;
        /// Cooldown ticks after aborting a wave before launching the next assault.
        regroup_ticks: u32 = 300, 140..=540;
        /// Tank HP fraction below which a wounded Tank disengages to dock at a Factory.
        combat_dock_hp: f32 = 0.64, 0.25..=0.80;
        /// Tank HP fraction below which an engaged Tank pulls back out of 54t cannon range.
        wounded_pullback_hp: f32 = 0.34, 0.15..=0.55;
        /// Core post-Factory Infantry screen floor protected before Tank credit reserves.
        min_inf_screen: usize = 5, 3..=9;
        /// Maximum post-Factory Infantry trained from genuine surplus credits above Tank upkeep.
        infantry_cap: usize = 9, 5..=14;
        /// Minimum tile clearance from enemy Tanks for shielded Engineer scrap reclamation
        /// (unshielded adds +8 tiles).
        scrap_tank_clearance: f32 = 38.0, 28.0..=56.0;
        /// Fraction from home toward map center where a healthy Tank pack stages for midfield control.
        midfield_stage_frac: f32 = 0.72, 0.45..=0.95;
        /// Minimum combined healthy team Tanks in 2v2 before both teammates launch together.
        team_wave_min_tanks: usize = 24, 16..=34;
        /// Retreat ratio multiplier when globally ahead in Tanks to press and close won games.
        press_advantage_ratio: f32 = 1.28, 1.05..=1.55;
    }
}
