//! Serializable strategic & tactical parameter genome (`BotGenome`) for `rts-ai`.
//!
//! Enables:
//! - Clean A/B testing and automated hill-climbing / evolutionary tuning in `rts-arena`
//! - Archiving frozen Hall-of-Fame champion genomes in JSON
//! - Diverse Archetype Challengers (`infantry_rush`, `armor_push`, `air_raid`, `turtle_eco`)

use serde::{Deserialize, Serialize};

use crate::planner::TechFocus;

/// Tunable strategic, macro, and micro parameters for [`crate::SkirmishBot`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct BotGenome {
    /// Human-readable label for logging / Elo ledger.
    pub name: String,
    /// Structural strategy version tag (allows exact A/B ablation of algorithmic features).
    pub strategy_version: u32,
    /// Optional forced opening focus (`None` = player-slot default, `Some(0)`=Armor, `1`=Air, `2`=Balanced).
    pub forced_focus: Option<u8>,

    // --- Macro & Economy ---
    /// Decision tick cadence for Hard difficulty (`4..=16`, always bounded by 120 APM).
    pub decision_interval: u32,
    /// Early Infantry cap before Factory/Helipad is built (when not under attack).
    pub pre_tech_inf_cap: usize,
    /// Early Infantry cap when under attack pre-tech.
    pub pre_tech_inf_defense_cap: usize,
    /// Desired Engineers before Factory/Helipad is complete.
    pub pre_tech_eng_target: usize,
    /// Desired Engineers after Factory/Helipad is complete.
    pub post_tech_eng_target: usize,
    /// Minimum Infantry count before reserving credits for Factory/Helipad.
    pub tech_save_min_inf: usize,
    /// Minimum Engineer count before reserving credits for Factory/Helipad.
    pub tech_save_min_eng: usize,
    /// Credit discount when dispatching Engineer to start walking to T2 build site.
    pub tech_dispatch_discount: f32,
    /// Surplus credit threshold to build a 2nd Factory.
    pub second_factory_credits: f32,
    /// Surplus credit threshold to build a 2nd Barracks.
    pub second_barracks_credits: f32,
    /// Surplus credit threshold to build a 2nd Helipad.
    pub second_helipad_credits: f32,
    /// Target Tank share of unit cap (`0.10..=0.70`).
    pub tank_cap_ratio: f32,
    /// Target Helicopter share of unit cap (`0.05..=0.50`).
    pub heli_cap_ratio: f32,
    /// Target Infantry share of unit cap once full tech is up (`0.20..=0.75`).
    pub inf_cap_ratio: f32,
    /// Max units queued simultaneously per production building (`1..=4`).
    pub max_queue_depth: usize,
    /// Radius around own buildings to detect base-under-attack emergency.
    pub under_attack_radius: f32,

    // --- Army Waves & Staging ---
    /// Reserve army power (`Inf=1, Tank=3, Heli=3`) required to release an assault wave.
    pub wave_power_threshold: usize,
    /// Reserve Tank count that independently triggers an assault wave.
    pub wave_tanks_threshold: usize,
    /// Reduced reserve power once an enemy production building has been located.
    pub wave_known_base_power: usize,
    /// Max ticks to hold reserves before releasing them regardless.
    pub wave_max_wait_ticks: u32,
    /// Distance forward from home toward center for reserve staging.
    pub staging_dist: f32,

    // --- Unit Micro & Combat ---
    /// Max distance for Tank opportunistic crush of unfortified Infantry/Engineers.
    pub tank_crush_radius: f32,
    /// Tank standoff distance when sieging buildings.
    pub tank_siege_standoff: f32,
    /// Infantry flank standoff distance around enemy buildings.
    pub inf_flank_standoff: f32,
    /// Enemy Tank proximity that triggers emergency Infantry anti-crush fortify.
    pub inf_fortify_tank_dist: f32,
    /// Max fraction of Infantry fortified simultaneously (`0.10..=0.60`).
    pub inf_fortify_max_ratio: f32,
    /// Max range for Infantry to seek civilian building garrison.
    pub inf_garrison_range: f32,
    /// Pull Helicopter back to Helipad when rockets <= this threshold (`0..=6`).
    pub heli_reload_rockets: u8,
    /// Pull injured Helicopter back to reload when HP ratio < this (`0.30..=0.95`).
    pub heli_retreat_hp_ratio: f32,
    /// Desired Helicopter firing standoff vs ground targets (`15.0..=20.5`).
    pub heli_standoff_dist: f32,
    /// Max distance idle Engineer travels to reclaim visible scrap.
    pub scrap_search_radius: f32,
    /// Max distance Engineer travels to repair/assist a friendly building.
    pub repair_search_radius: f32,
    /// Formation spacing for Infantry combat lines.
    pub formation_spacing_inf: f32,
    /// Formation spacing for Tank combat concaves.
    pub formation_spacing_tank: f32,
}

impl Default for BotGenome {
    fn default() -> Self {
        Self {
            name: "champion_v3".to_string(),
            strategy_version: 3,
            forced_focus: None,
            decision_interval: 8,
            pre_tech_inf_cap: 4,
            pre_tech_inf_defense_cap: 12,
            pre_tech_eng_target: 2,
            post_tech_eng_target: 2,
            tech_save_min_inf: 4,
            tech_save_min_eng: 2,
            tech_dispatch_discount: 140.0,
            second_factory_credits: 3600.0,
            second_barracks_credits: 3400.0,
            second_helipad_credits: 3800.0,
            tank_cap_ratio: 0.52,
            heli_cap_ratio: 0.20,
            inf_cap_ratio: 0.42,
            max_queue_depth: 2,
            under_attack_radius: 38.0,
            wave_power_threshold: 8,
            wave_tanks_threshold: 2,
            wave_known_base_power: 6,
            wave_max_wait_ticks: 320,
            staging_dist: 20.0,
            tank_crush_radius: 14.5,
            tank_siege_standoff: 18.0,
            inf_flank_standoff: 10.5,
            inf_fortify_tank_dist: 10.0,
            inf_fortify_max_ratio: 0.25,
            inf_garrison_range: 46.0,
            heli_reload_rockets: 2,
            heli_retreat_hp_ratio: 0.78,
            heli_standoff_dist: 18.5,
            scrap_search_radius: 155.0,
            repair_search_radius: 76.0,
            formation_spacing_inf: 2.8,
            formation_spacing_tank: 4.2,
        }
    }
}

impl BotGenome {
    /// Resolves effective [`TechFocus`] for a given `player_id`.
    pub fn resolve_focus(&self, player_id: u8) -> TechFocus {
        match self.forced_focus {
            Some(0) => TechFocus::ArmorFirst,
            Some(1) => TechFocus::AirFirst,
            Some(_) => TechFocus::Balanced,
            None => TechFocus::for_player(player_id),
        }
    }

    /// Archetype Challenger 1: Early Infantry Rush (fast pressure, high early infantry cap, fast waves).
    pub fn archetype_infantry_rush() -> Self {
        Self {
            name: "arch_inf_rush".to_string(),
            forced_focus: Some(0),
            pre_tech_inf_cap: 14,
            pre_tech_eng_target: 1,
            tech_save_min_inf: 12,
            tech_save_min_eng: 1,
            wave_power_threshold: 5,
            wave_known_base_power: 3,
            wave_max_wait_ticks: 140,
            inf_fortify_tank_dist: 11.0,
            inf_garrison_range: 54.0,
            ..Self::default()
        }
    }

    /// Archetype Challenger 2: Fast Armor Push (rush Factory + Tanks + aggressive crush).
    pub fn archetype_armor_push() -> Self {
        Self {
            name: "arch_armor_push".to_string(),
            forced_focus: Some(0),
            pre_tech_inf_cap: 3,
            pre_tech_eng_target: 2,
            tech_save_min_inf: 2,
            tech_save_min_eng: 2,
            tech_dispatch_discount: 120.0,
            tank_cap_ratio: 0.55,
            heli_cap_ratio: 0.10,
            inf_cap_ratio: 0.35,
            wave_power_threshold: 8,
            wave_tanks_threshold: 2,
            tank_crush_radius: 40.0,
            ..Self::default()
        }
    }

    /// Archetype Challenger 3: Fast Air Raid (rush Helipad + Helicopters + fast reload cycle).
    pub fn archetype_air_raid() -> Self {
        Self {
            name: "arch_air_raid".to_string(),
            forced_focus: Some(1),
            pre_tech_inf_cap: 4,
            pre_tech_eng_target: 2,
            tech_save_min_inf: 3,
            tech_save_min_eng: 2,
            tech_dispatch_discount: 120.0,
            heli_cap_ratio: 0.40,
            tank_cap_ratio: 0.25,
            heli_reload_rockets: 1,
            heli_retreat_hp_ratio: 0.65,
            ..Self::default()
        }
    }

    /// Archetype Challenger 4: Turtle & Scrap Economy (heavy defense, big waves, 4 engineers).
    pub fn archetype_turtle_eco() -> Self {
        Self {
            name: "arch_turtle_eco".to_string(),
            forced_focus: Some(2),
            pre_tech_inf_cap: 8,
            pre_tech_eng_target: 3,
            post_tech_eng_target: 4,
            wave_power_threshold: 16,
            wave_tanks_threshold: 4,
            wave_known_base_power: 10,
            wave_max_wait_ticks: 420,
            inf_fortify_max_ratio: 0.45,
            repair_search_radius: 90.0,
            scrap_search_radius: 185.0,
            ..Self::default()
        }
    }

    /// Clamps all continuous and discrete parameters into legal, sane bounds.
    pub fn clamp(&mut self) {
        self.decision_interval = self.decision_interval.clamp(4, 16);
        self.pre_tech_inf_cap = self.pre_tech_inf_cap.clamp(1, 20);
        self.pre_tech_inf_defense_cap = self.pre_tech_inf_defense_cap.clamp(4, 24);
        self.pre_tech_eng_target = self.pre_tech_eng_target.clamp(1, 5);
        self.post_tech_eng_target = self.post_tech_eng_target.clamp(1, 6);
        self.tech_save_min_inf = self.tech_save_min_inf.clamp(0, 16);
        self.tech_save_min_eng = self.tech_save_min_eng.clamp(1, 4);
        self.tech_dispatch_discount = self.tech_dispatch_discount.clamp(0.0, 260.0);
        self.second_factory_credits = self.second_factory_credits.clamp(2200.0, 6000.0);
        self.second_barracks_credits = self.second_barracks_credits.clamp(1400.0, 6000.0);
        self.second_helipad_credits = self.second_helipad_credits.clamp(2000.0, 6000.0);
        self.tank_cap_ratio = self.tank_cap_ratio.clamp(0.10, 0.70);
        self.heli_cap_ratio = self.heli_cap_ratio.clamp(0.05, 0.50);
        self.inf_cap_ratio = self.inf_cap_ratio.clamp(0.15, 0.75);
        self.max_queue_depth = self.max_queue_depth.clamp(1, 4);
        self.under_attack_radius = self.under_attack_radius.clamp(22.0, 65.0);
        self.wave_power_threshold = self.wave_power_threshold.clamp(3, 24);
        self.wave_tanks_threshold = self.wave_tanks_threshold.clamp(1, 6);
        self.wave_known_base_power = self.wave_known_base_power.clamp(2, 16);
        self.wave_max_wait_ticks = self.wave_max_wait_ticks.clamp(80, 600);
        self.staging_dist = self.staging_dist.clamp(12.0, 48.0);
        self.tank_crush_radius = self.tank_crush_radius.clamp(10.0, 48.0);
        self.tank_siege_standoff = self
            .tank_siege_standoff
            .clamp(14.0, rts_sim::combat::TANK_CANNON_RANGE - 4.0);
        self.inf_flank_standoff = self.inf_flank_standoff.clamp(8.5, 13.0);
        self.inf_fortify_tank_dist = self.inf_fortify_tank_dist.clamp(6.0, 18.0);
        self.inf_fortify_max_ratio = self.inf_fortify_max_ratio.clamp(0.10, 0.65);
        self.inf_garrison_range = self.inf_garrison_range.clamp(12.0, 64.0);
        self.heli_reload_rockets = self.heli_reload_rockets.clamp(0, 6);
        self.heli_retreat_hp_ratio = self.heli_retreat_hp_ratio.clamp(0.30, 0.95);
        self.heli_standoff_dist = self.heli_standoff_dist.clamp(14.5, 20.5);
        self.scrap_search_radius = self.scrap_search_radius.clamp(40.0, 220.0);
        self.repair_search_radius = self.repair_search_radius.clamp(30.0, 110.0);
        self.formation_spacing_inf = self.formation_spacing_inf.clamp(2.0, 5.0);
        self.formation_spacing_tank = self.formation_spacing_tank.clamp(3.0, 6.5);
    }

    /// Produces a deterministic mutated child genome for evolutionary / hill-climbing search.
    pub fn mutated(&self, seed: u64, scale: f32, child_name: String) -> Self {
        struct SplitMix(u64);
        impl SplitMix {
            fn next_u64(&mut self) -> u64 {
                self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
                let mut z = self.0;
                z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
                z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
                z ^ (z >> 31)
            }
            fn next_f(&mut self) -> f32 {
                ((self.next_u64() & 0xFFFF) as f32) / 65535.0
            }
            fn jitter(&mut self, v: f32, span: f32, prob: f32, scale: f32) -> f32 {
                if self.next_f() < prob {
                    v + (self.next_f() * 2.0 - 1.0) * span * scale
                } else {
                    v
                }
            }
            fn jitter_usize(&mut self, v: usize, span: f32, prob: f32, scale: f32) -> usize {
                if self.next_f() < prob {
                    let delta = ((self.next_f() * 2.0 - 1.0) * span * scale).round() as isize;
                    (v as isize + delta).max(0) as usize
                } else {
                    v
                }
            }
        }

        let mut child = self.clone();
        child.name = child_name;
        let mut rng = SplitMix(seed ^ 0x9E37_79B9_7F4A_7C15);

        let p = 0.25_f32;
        if rng.next_f() < 0.12 * scale {
            child.forced_focus = match rng.next_u64() % 4 {
                0 => None,
                1 => Some(0),
                2 => Some(1),
                _ => Some(2),
            };
        }
        child.decision_interval = rng.jitter_usize(child.decision_interval as usize, 3.0, p, scale) as u32;
        child.pre_tech_inf_cap = rng.jitter_usize(child.pre_tech_inf_cap, 4.0, p, scale);
        child.pre_tech_inf_defense_cap = rng.jitter_usize(child.pre_tech_inf_defense_cap, 4.0, p, scale);
        child.pre_tech_eng_target = rng.jitter_usize(child.pre_tech_eng_target, 1.5, p, scale);
        child.post_tech_eng_target = rng.jitter_usize(child.post_tech_eng_target, 1.5, p, scale);
        child.tech_save_min_inf = rng.jitter_usize(child.tech_save_min_inf, 3.0, p, scale);
        child.tech_save_min_eng = rng.jitter_usize(child.tech_save_min_eng, 1.0, p, scale);
        child.tech_dispatch_discount = rng.jitter(child.tech_dispatch_discount, 80.0, p, scale);
        child.second_factory_credits = rng.jitter(child.second_factory_credits, 700.0, p, scale);
        child.second_barracks_credits = rng.jitter(child.second_barracks_credits, 700.0, p, scale);
        child.second_helipad_credits = rng.jitter(child.second_helipad_credits, 700.0, p, scale);
        child.tank_cap_ratio = rng.jitter(child.tank_cap_ratio, 0.15, p, scale);
        child.heli_cap_ratio = rng.jitter(child.heli_cap_ratio, 0.12, p, scale);
        child.inf_cap_ratio = rng.jitter(child.inf_cap_ratio, 0.15, p, scale);
        child.max_queue_depth = rng.jitter_usize(child.max_queue_depth, 1.2, p, scale);
        child.under_attack_radius = rng.jitter(child.under_attack_radius, 12.0, p, scale);
        child.wave_power_threshold = rng.jitter_usize(child.wave_power_threshold, 5.0, p, scale);
        child.wave_tanks_threshold = rng.jitter_usize(child.wave_tanks_threshold, 2.0, p, scale);
        child.wave_known_base_power = rng.jitter_usize(child.wave_known_base_power, 3.0, p, scale);
        child.wave_max_wait_ticks = rng.jitter_usize(child.wave_max_wait_ticks as usize, 100.0, p, scale) as u32;
        child.staging_dist = rng.jitter(child.staging_dist, 10.0, p, scale);
        child.tank_crush_radius = rng.jitter(child.tank_crush_radius, 10.0, p, scale);
        child.tank_siege_standoff = rng.jitter(child.tank_siege_standoff, 2.5, p, scale);
        child.inf_flank_standoff = rng.jitter(child.inf_flank_standoff, 1.5, p, scale);
        child.inf_fortify_tank_dist = rng.jitter(child.inf_fortify_tank_dist, 3.5, p, scale);
        child.inf_fortify_max_ratio = rng.jitter(child.inf_fortify_max_ratio, 0.15, p, scale);
        child.inf_garrison_range = rng.jitter(child.inf_garrison_range, 16.0, p, scale);
        child.heli_reload_rockets = rng.jitter_usize(child.heli_reload_rockets as usize, 2.0, p, scale) as u8;
        child.heli_retreat_hp_ratio = rng.jitter(child.heli_retreat_hp_ratio, 0.20, p, scale);
        child.heli_standoff_dist = rng.jitter(child.heli_standoff_dist, 2.0, p, scale);
        child.scrap_search_radius = rng.jitter(child.scrap_search_radius, 40.0, p, scale);
        child.repair_search_radius = rng.jitter(child.repair_search_radius, 25.0, p, scale);
        child.formation_spacing_inf = rng.jitter(child.formation_spacing_inf, 0.8, p, scale);
        child.formation_spacing_tank = rng.jitter(child.formation_spacing_tank, 1.0, p, scale);

        child.clamp();
        child
    }
}
