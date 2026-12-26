//! Tunable strategic thresholds for `helium_high`.
//!
//! Keep 6–8 high-leverage trade-offs here so post-round genome evolution can tune
//! timings and ratios without wasting eval budget on hand-tuned numbers.

crate::gene::genes! {
    /// Decoded strategic parameters for Gemini Helium High.
    pub struct Params {
        /// Tank HP fraction below which an engaged Tank executes a short reverse pullback (`<= 11t`).
        tank_reverse_hp: f32 = 0.66, 0.45..=0.82;
        /// Tank HP fraction below which a damaged Tank withdraws to dock at a Factory (`50 HP/s`).
        tank_dock_hp: f32 = 0.44, 0.25..=0.62;
        /// Friendly-to-visible-enemy combat power ratio needed before committing a main-force push.
        attack_power_ratio: f32 = 1.25, 0.90..=1.70;
        /// Minimum Tanks (or equivalent armor/air mass) before launching a primary offensive wave.
        min_attack_tanks: usize = 7, 4..=12;
        /// Share of healthy push Tanks routed onto a lateral flanking wing against side/rear armor.
        flank_share: f32 = 0.30, 0.00..=0.50;
        /// Target steady-state Infantry count (spotters, Bazooka screen, anti-stealth, raids).
        inf_target_cap: usize = 7, 4..=12;
        /// Effective army supply threshold (after Factory starts) before adding a Helipad.
        heli_tech_supply: usize = 24, 14..=42;
        /// Minimum clustered enemy credit value required to call an off-map Artillery strike.
        artillery_min_value: f32 = 750.0, 450.0..=1800.0;
    }
}
