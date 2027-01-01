//! Frozen gene table of `hof_r34_carbon`; `genome.json` is empty, so the defaults below are used.
//! Do not edit: changing a default would change how the anchor plays.

crate::gene::genes! {
    pub struct Params {
        /// Early infantry count trained before Ironclad General saves for Factory #1.
        ironclad_early_inf: usize = 8, 3..=12;
        /// Minimum tanks before Ironclad releases a flanking detachment.
        ironclad_flank_min_tanks: usize = 5, 3..=9;
        /// Initial wave size before Stormfront launches its first siege march.
        stormfront_wave_size: usize = 9, 5..=16;
        /// HP fraction at which a damaged Tank reverses/pulls back for repair.
        tank_retreat_hp: f32 = 0.44, 0.28..=0.62;
        /// Distance (tiles) forward of the Tank line where stealth spotters hold.
        spotter_screen_depth: f32 = 16.0, 10.0..=24.0;
        /// Minimum infantry count before Skyfall saves for Helipad #1.
        skyfall_early_inf: usize = 5, 2..=10;
        /// HP fraction at which a Helicopter immediately retreats to Helipad.
        heli_retreat_hp: f32 = 0.48, 0.30..=0.68;
        /// Minimum estimated enemy value in an 8t radius to approve Artillery.
        arty_min_value: f32 = 340.0, 180.0..=700.0;
        /// Maximum target HP fraction before evacuating a friendly garrisoned building.
        garrison_evac_hp: f32 = 0.30, 0.26..=0.45;
        /// Seconds before Stormfront builds its follow-up Factory transition.
        stormfront_factory_sec: f32 = 210.0, 150.0..=320.0;
        /// Maximum Engineers trained in opening economy phase.
        opening_engineers: usize = 3, 2..=5;
        /// Minimum tank count required before Ironclad commits a frontal assault.
        ironclad_commit_tanks: usize = 4, 2..=8;
    }
}
