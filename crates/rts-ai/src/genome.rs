//! Constants that some of the competing bots share ([`BotGenome`]). Each bot sets its own values in
//! its `new()`. The genes that `rts-arena evolve` tunes are in [`crate::gene`] instead.

/// Strategic, macro and micro parameters.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct BotGenome {
    /// Human-readable label for logging / Elo ledger.
    pub name: String,
    /// Structural strategy version tag (allows exact A/B ablation of algorithmic features).
    pub strategy_version: u32,
    /// Optional forced opening focus (`None` = player-slot default, `Some(0)`=Armor, `1`=Air, `2`=Balanced).
    pub forced_focus: Option<u8>,

    // --- Macro & Economy ---
    /// Decision tick cadence for Hard difficulty (`4..=16`, always bounded by 80 APM).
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
            name: "default".to_string(),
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
            .clamp(14.0, rts_sim::vars::defaults().weapons.tank_cannon.range - 4.0);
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
}
