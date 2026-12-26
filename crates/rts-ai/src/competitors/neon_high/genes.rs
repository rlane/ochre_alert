//! Tunable strategic & tactical constants ("genes") for Gemini Neon High (`neon_high`).
//!
//! Evolved offline by `rts-arena evolve`. Every `[min, max]` range is strictly
//! playable under FoW and the 80 APM / 6-per-sec burst budget.

crate::gene::genes! {
    pub struct Params {
        /// Initial forward holding line along home->enemy axis (0.50+ scores full territory).
        hold_line_frac: f32 = 0.50, 0.36..=0.72;
        /// Forward creep increment (percent of map axis) when spotters confirm clear ground ahead.
        creep_step_pct: usize = 5, 0..=10;
        /// Own-to-estimated-enemy power ratio required to launch a synchronized pincer assault.
        strike_advantage: f32 = 1.38, 0.90..=2.20;
        /// Local enemy-to-friendly power ratio that triggers a tactical pullback / ambush lure.
        retreat_ratio: f32 = 1.24, 1.05..=1.85;
        /// Share of attacking Tanks routed onto the lateral Hammer flanking wing.
        flank_share: f32 = 0.36, 0.0..=0.55;
        /// Flanking arc offset (radians) for the Hammer wing around the target.
        flank_angle: f32 = 0.62, 0.20..=1.05;
        /// Desired Tank engagement standoff (tiles) when stealth spotters provide vision (cannon=48t).
        standoff_dist: f32 = 39.5, 30.0..=45.0;
        /// Distance (tiles) ahead of our Tank line where HoldFire stealth spotters position.
        spotter_lead: f32 = 25.0, 14.0..=34.0;
        /// Target post-Factory Infantry count (stealth spotters + flank watchers + bazookas).
        inf_screen_target: usize = 8, 5..=13;
        /// Tank HP fraction below which damaged Tanks dock at Factory for 50 HP/s repair.
        dock_hp_frac: f32 = 0.44, 0.25..=0.65;
        /// Minimum healthy Tanks before detaching a 2-3 Tank + 1 Eng Derrick raid squad.
        raid_min_tanks: usize = 7, 5..=20;
        /// Minimum stationary enemy cluster credit value to call ArtilleryCall (850 cr, 8s delay).
        arty_min_value: f32 = 950.0, 600.0..=1800.0;
    }
}
