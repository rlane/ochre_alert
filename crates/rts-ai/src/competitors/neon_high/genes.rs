//! Tunable strategic & tactical constants ("genes") for Gemini Neon High (`neon_high`).
//!
//! Evolved offline between rounds by `scripts/evolve-round.sh` (`rts-arena evolve`).
//! Every value in every `[min, max]` range is strictly playable under FoW + 80 APM.

crate::gene::genes! {
    pub struct Params {
        /// Minimum reserve Tanks required before launching a blind strike wave
        /// (counter-punches after won fights launch earlier; large >= 300 maps add +1).
        strike_min_tanks: usize = 14, 9..=19;
        /// Enemy-to-friendly local power ratio that triggers a forward wave abort & regroup.
        wave_retreat_ratio: f32 = 1.02, 0.85..=1.35;
        /// Cooldown ticks after aborting a wave before launching the next assault.
        regroup_ticks: u32 = 200, 100..=360;
        /// Tank HP fraction below which a wounded Tank disengages to dock at a Factory.
        combat_dock_hp: f32 = 0.56, 0.30..=0.72;
        /// Tank HP fraction below which an engaged Tank pulls back out of 54t cannon range.
        wounded_pullback_hp: f32 = 0.34, 0.15..=0.55;
        /// Core post-Factory Infantry screen floor protected before Tank credit reserves.
        min_inf_screen: usize = 5, 3..=9;
        /// Maximum post-Factory Infantry trained from genuine surplus credits above Tank upkeep.
        infantry_cap: usize = 8, 5..=12;
        /// Minimum tile clearance from enemy Tanks for shielded Engineer scrap reclamation
        /// (unshielded adds +10 tiles).
        scrap_tank_clearance: f32 = 34.0, 24.0..=50.0;
        /// Fraction from home toward map center where a healthy Tank pack stages for midfield control.
        midfield_stage_frac: f32 = 0.72, 0.48..=0.95;
        /// Minimum combined healthy team Tanks in 2v2 before both teammates launch together.
        team_wave_min_tanks: usize = 24, 16..=34;
        /// Retreat ratio multiplier when globally ahead in Tanks to press and close won games.
        press_advantage_ratio: f32 = 1.28, 1.05..=1.60;
        /// Fraction of attacking Tanks routed onto a coordinated lateral flanking wing.
        flank_wing_share: f32 = 0.25, 0.0..=0.45;
    }
}
