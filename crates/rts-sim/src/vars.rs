//! Game variables: the numbers that balance the game, which cheats can change during a match.
//!
//! `game_vars.toml` holds the defaults and explains each variable. The simulation only ever reads
//! `World::vars`. Bots and other code that plans for a normal match use [`defaults`], or the
//! [`DefaultStats`] of a unit or building.

use std::sync::LazyLock;

use serde::{Deserialize, Serialize};
use serde_json::{Number, Value};
use toml_edit::DocumentMut;

use crate::combat::{Flight, Spread, WeaponStats};
use crate::soa::{BuildingStore, UnitStore};
use crate::types::{
    BuildingKind, ProjectileKind, UnitKind, MAX_PASSENGERS, MAX_ROCKETS, SIM_TICK_HZ,
    UNIT_FLAG_GARRISONED, UNIT_FLAG_LIGHT_COVER, UNIT_FLAG_STEALTH,
};

const DEFAULTS_TOML: &str = include_str!("game_vars.toml");

static DEFAULTS: LazyLock<GameVars> =
    LazyLock::new(|| toml_edit::de::from_str(DEFAULTS_TOML).expect("game_vars.toml is valid"));

/// The values of a match in which nobody cheats.
#[inline]
pub fn defaults() -> &'static GameVars {
    &DEFAULTS
}

/// Declares the structs of variables, which must match `game_vars.toml` exactly.
macro_rules! var_structs {
    ($($(#[$meta:meta])* $name:ident { $($field:ident: $type:ty),* $(,)? })*) => { $(
        $(#[$meta])*
        #[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
        #[serde(deny_unknown_fields)]
        pub struct $name { $(pub $field: $type),* }
    )* };
}

var_structs! {
    GameVars {
        economy: EconomyVars,
        oil_derrick: OilDerrickVars,
        units: UnitsVars,
        buildings: BuildingsVars,
        weapons: WeaponsVars,
        reaction: ReactionVars,
        infantry: InfantryVars,
        engineer: EngineerVars,
        tank: TankVars,
        helicopter: HelicopterVars,
        cover: CoverVars,
        stealth: StealthVars,
        suppression: SuppressionVars,
        repair: RepairVars,
        artillery: ArtilleryVars,
        smoke: SmokeVars,
        fog: FogVars,
        spotting: SpottingVars,
    }
    EconomyVars { passive_income: f32, unit_cap: u16, cancel_refund: f32 }
    OilDerrickVars {
        income_solo: f32,
        income_small_team: f32,
        income_large_team: f32,
        capture_time: f32,
        capture_bounty: f32,
        capture_hold_time: f32,
        capture_decay_time: f32,
    }
    UnitsVars { engineer: UnitVars, infantry: UnitVars, tank: UnitVars, helicopter: UnitVars }
    UnitVars {
        max_hp: f32,
        cost: u16,
        supply: u32,
        build_time: f32,
        speed: f32,
        turn_rate: f32,
        vision: f32,
        scrap: f32,
    }
    BuildingsVars {
        barracks: ProductionVars,
        factory: ProductionVars,
        helipad: ProductionVars,
        civilian_small: CivilianVars,
        civilian_large: CivilianVars,
        civilian_block: CivilianVars,
        civilian_tower: CivilianVars,
        oil_derrick: DerrickVars,
        bridge: BridgeVars,
    }
    ProductionVars { max_hp: f32, cost: u16, build_time: f32, vision: f32 }
    CivilianVars { max_hp: f32, garrison: u8, garrison_reach: f32, vision: f32 }
    DerrickVars { max_hp: f32, vision: f32 }
    BridgeVars { max_hp: f32, cost: u16, vision: f32 }
    WeaponsVars {
        rifle: WeaponStats,
        bazooka: WeaponStats,
        bazooka_anti_air: AntiAirVars,
        tank_cannon: WeaponStats,
        heli_rocket: WeaponStats,
        heli_gun: WeaponStats,
        splash: SplashVars,
    }
    AntiAirVars { spread_base: f32, spread_at_range: f32, flight: Flight }
    SplashVars { edge_mult: f32 }
    ReactionVars {
        min_time: f32,
        max_time: f32,
        reset_time: f32,
        cooldown_variation: f32,
    }
    InfantryVars {
        fortify_time: f32,
        unfortify_time: f32,
        bazooka_react_min: f32,
        bazooka_react_max: f32,
        bazooka_aim_time: f32,
        bazooka_pack_time: f32,
        bazooka_stow_min: f32,
        bazooka_stow_max: f32,
        regen_per_sec: f32,
        regen_delay: f32,
        regen_max: f32,
    }
    EngineerVars {
        auto_repair_radius: f32,
        salvage_time: f32,
        respawn_time: f32,
        fallback_respawn_time: f32,
    }
    TankVars {
        turret_turn_rate: f32,
        ready_rack: u8,
        ready_rack_refill_time: f32,
        empty_rack_reload_mult: f32,
        armor_front: f32,
        armor_side: f32,
        armor_rear: f32,
        reverse_max_dist: f32,
        reverse_speed_mult: f32,
    }
    HelicopterVars {
        max_rockets: u8,
        rearm_time: f32,
        rocket_aim_degrees: f32,
        gun_aim_degrees: f32,
        fuze_radius: f32,
        reverse_max_dist: f32,
        passengers: u8,
        land_time: f32,
        takeoff_time: f32,
        board_time: f32,
        crash_survivor_hp: f32,
    }
    CoverVars {
        fortified_mult: f32,
        building_mult: f32,
        forest_mult: f32,
        crops_mult: f32,
        min_mult: f32,
        tank_shell_fortified_mult: f32,
        artillery_fortified_mult: f32,
        collapse_hp: f32,
        bullet_garrison_chance: f32,
        blast_garrison_chance: f32,
    }
    StealthVars {
        detect_radius: f32,
        infantry_detect_radius: f32,
        heli_forest_detect_radius: f32,
        crops_detect_radius: f32,
        heli_crops_detect_radius: f32,
        fire_reveal_time: f32,
    }
    SuppressionVars {
        threshold: f32,
        radius: f32,
        hold_time: f32,
        recovery_time: f32,
        bullet: f32,
        rocket: f32,
        tank_shell: f32,
        in_cover_mult: f32,
        heavy_hit: f32,
        move_slow: f32,
        spread_increase: f32,
        tank_reload_increase: f32,
    }
    RepairVars {
        building_per_sec: f32,
        bridge_per_sec: f32,
        tank_per_sec: f32,
        tank_max: f32,
        garrison_max: f32,
        inside_per_sec: f32,
        inside_delay: f32,
        factory_per_sec: f32,
        helipad_per_sec: f32,
        cost: f32,
        factory_cost: f32,
        under_fire_delay: f32,
        under_fire_mult: f32,
        broke_credits: f32,
        broke_mult: f32,
    }
    ArtilleryVars {
        cost: f32,
        cooldown: f32,
        delay: f32,
        shells: u8,
        shell_interval: f32,
        scatter_visible: f32,
        scatter_shroud: f32,
        damage: f32,
        splash_radius: f32,
        suppression: f32,
        suppression_radius: f32,
    }
    SmokeVars {
        cost: f32,
        cooldown: f32,
        delay: f32,
        shells: u8,
        shell_interval: f32,
        scatter_visible: f32,
        scatter_shroud: f32,
        cloud_radius: f32,
        cloud_time: f32,
        vision: f32,
    }
    FogVars {
        high_ground_vision: f32,
        high_ground_range: f32,
    }
    SpottingVars {
        acquire_min: f32,
        acquire_max: f32,
        relay_latency: f32,
        report_interval: f32,
        memory_grace: f32,
        max_extrap_sec: f32,
        load_cadence_inc: f32,
        multi_cadence_mult: f32,
        min_report_interval: f32,
        base_target_error: f32,
        base_lay_error: f32,
        near_error_share: f32,
        bias_correlation: f32,
        triangulation_bonus: f32,
        vel_trust: f32,
        vel_angle_noise: f32,
        vel_speed_noise: f32,
        spread_mult: f32,
        spread_mult_bracketed: f32,
        moving_error_mult: f32,
        moving_latency_mult: f32,
        suppressed_error_inc: f32,
        suppressed_latency_inc: f32,
        shooter_in_smoke_error_mult: f32,
        bracket_observe_radius: f32,
        bracket_decay: f32,
        bracket_min_error: f32,
        bracket_max_steps: u8,
        bracket_min_interval: f32,
        bracket_reset_dist: f32,
        shooter_move_reset_dist: f32,
        max_fusion_spotters: u8,
        fortified_inf_targets: u8,
        fortified_inf_brackets: u8,
        inf_targets: u8,
        inf_brackets: u8,
        heli_targets: u8,
        heli_brackets: u8,
        tank_targets: u8,
        tank_brackets: u8,
        engineer_targets: u8,
        engineer_brackets: u8,
        building_targets: u8,
        building_brackets: u8,
        fortified_inf_error_mult: f32,
        fortified_inf_latency_mult: f32,
        inf_error_mult: f32,
        inf_latency_mult: f32,
        heli_error_mult: f32,
        heli_latency_mult: f32,
        tank_error_mult: f32,
        tank_latency_mult: f32,
        engineer_error_mult: f32,
        engineer_latency_mult: f32,
        building_error_mult: f32,
        building_latency_mult: f32,
    }
}

/// Per-role spotting bandwidth and accuracy profile.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpotterProfile {
    pub target_cap: u8,
    pub bracket_cap: u8,
    pub error_mult: f32,
    pub latency_mult: f32,
}

/// Whole ticks in `sec` seconds.
#[inline]
pub(crate) fn ticks(sec: f32) -> u16 {
    (sec * SIM_TICK_HZ as f32).round() as u16
}

impl GameVars {
    #[inline]
    pub fn unit(&self, kind: UnitKind) -> &UnitVars {
        match kind {
            UnitKind::Engineer => &self.units.engineer,
            UnitKind::Infantry => &self.units.infantry,
            UnitKind::Tank => &self.units.tank,
            UnitKind::Helicopter => &self.units.helicopter,
        }
    }

    /// What `kind` is like. `cost`, `build_time` and `garrison` are 0 where they don't apply.
    pub fn building(&self, kind: BuildingKind) -> BuildingStats {
        let all = &self.buildings;
        let production = |b: &ProductionVars| BuildingStats {
            max_hp: b.max_hp,
            cost: b.cost,
            build_time: b.build_time,
            vision: b.vision,
            garrison: 0,
        };
        let civilian = |b: &CivilianVars| BuildingStats {
            max_hp: b.max_hp,
            cost: 0,
            build_time: 0.0,
            vision: b.vision,
            garrison: b.garrison,
        };
        match kind {
            BuildingKind::Barracks => production(&all.barracks),
            BuildingKind::Factory => production(&all.factory),
            BuildingKind::Helipad => production(&all.helipad),
            BuildingKind::CivilianSmall => civilian(&all.civilian_small),
            BuildingKind::CivilianLarge => civilian(&all.civilian_large),
            BuildingKind::CivilianBlock => civilian(&all.civilian_block),
            BuildingKind::CivilianTower => civilian(&all.civilian_tower),
            BuildingKind::OilDerrick => BuildingStats {
                max_hp: all.oil_derrick.max_hp,
                cost: 0,
                build_time: 0.0,
                vision: all.oil_derrick.vision,
                garrison: 0,
            },
            BuildingKind::Bridge => BuildingStats {
                max_hp: all.bridge.max_hp,
                cost: all.bridge.cost,
                build_time: 20.0,
                vision: all.bridge.vision,
                garrison: 0,
            },
        }
    }

    /// Multiplier of the vision and weapon range of unit `ui`: more than 1 inside a building, which
    /// lets units look out from upstairs.
    #[inline]
    pub(crate) fn reach_mult(
        &self,
        units: &UnitStore,
        ui: usize,
        buildings: &BuildingStore,
    ) -> f32 {
        if units.flags[ui] & UNIT_FLAG_GARRISONED == 0 {
            return 1.0;
        }
        let kind = buildings
            .index_of(units.garrison_building_id[ui])
            .and_then(|bi| BuildingKind::from_u8(buildings.kind[bi]));
        let all = &self.buildings;
        1.0 + match kind {
            Some(BuildingKind::CivilianSmall) => all.civilian_small.garrison_reach,
            Some(BuildingKind::CivilianLarge) => all.civilian_large.garrison_reach,
            Some(BuildingKind::CivilianBlock) => all.civilian_block.garrison_reach,
            Some(BuildingKind::CivilianTower) => all.civilian_tower.garrison_reach,
            _ => 0.0,
        }
    }

    /// Credits per second that each derrick of a team gives each of its `players_per_team`.
    #[inline]
    pub fn derrick_income_per_player(&self, players_per_team: usize) -> f32 {
        match players_per_team {
            0..=1 => self.oil_derrick.income_solo,
            2..=4 => self.oil_derrick.income_small_team,
            _ => self.oil_derrick.income_large_team,
        }
    }

    /// Damage multiplier from the terrain or building that a unit with these `flags` is in.
    #[inline]
    pub(crate) fn cover_damage_mult(&self, flags: u32) -> f32 {
        if flags & UNIT_FLAG_GARRISONED != 0 {
            self.cover.building_mult
        } else if flags & UNIT_FLAG_LIGHT_COVER != 0 {
            self.cover.crops_mult
        } else if flags & UNIT_FLAG_STEALTH != 0 {
            self.cover.forest_mult
        } else {
            1.0
        }
    }

    /// How close an enemy of `observer` kind must come to reveal a hidden unit with `target_flags`.
    #[inline]
    pub(crate) fn stealth_detect_radius_for(&self, observer: UnitKind, target_flags: u32) -> f32 {
        let in_crops =
            target_flags & UNIT_FLAG_LIGHT_COVER != 0 && target_flags & UNIT_FLAG_GARRISONED == 0;
        if in_crops {
            match observer {
                UnitKind::Helicopter => self.stealth.heli_crops_detect_radius,
                _ => self.stealth.crops_detect_radius,
            }
        } else {
            match observer {
                UnitKind::Infantry => self.stealth.infantry_detect_radius,
                UnitKind::Helicopter => self.stealth.heli_forest_detect_radius,
                UnitKind::Tank | UnitKind::Engineer => self.stealth.detect_radius,
            }
        }
    }

    /// Maximum distance at which any ground or air enemy could reveal a hidden unit with `flags`.
    #[inline]
    pub(crate) fn stealth_search_radii(&self, flags: u32) -> (f32, f32) {
        let in_crops = flags & UNIT_FLAG_LIGHT_COVER != 0 && flags & UNIT_FLAG_GARRISONED == 0;
        if in_crops {
            (
                self.stealth.crops_detect_radius,
                self.stealth.heli_crops_detect_radius,
            )
        } else {
            (
                self.stealth
                    .detect_radius
                    .max(self.stealth.infantry_detect_radius),
                self.stealth.heli_forest_detect_radius,
            )
        }
    }

    /// Every variable and its value, in the order of the file.
    pub fn list(&self) -> Vec<(String, String)> {
        let values = self.to_json();
        default_paths()
            .into_iter()
            .map(|path| {
                let Some(Value::Number(number)) = values.pointer(&pointer(&path)) else {
                    unreachable!("the file and the structs match");
                };
                let value = format_number(number);
                (path, value)
            })
            .collect()
    }

    pub fn get(&self, path: &str) -> Option<String> {
        match self.to_json().pointer(&pointer(path))? {
            Value::Number(number) => Some(format_number(number)),
            _ => None,
        }
    }

    /// Like [`Self::get`], but says which variables have similar names if there is none.
    pub(crate) fn value_of(&self, path: &str) -> Result<String, String> {
        self.get(path).ok_or_else(|| unknown_variable(path))
    }

    /// Changes the variable called `path`, like `units.tank.speed`.
    pub fn set(&mut self, path: &str, value: &str) -> Result<(), String> {
        let mut all = self.to_json();
        let Some(Value::Number(number)) = all.pointer_mut(&pointer(path)) else {
            return Err(unknown_variable(path));
        };
        *number = parse_number(path, value, number.is_u64())?;
        *self = serde_json::from_value(all).map_err(|e| format!("{path}: {e}"))?;
        Ok(())
    }

    /// The file of defaults, with its comments, but the values of `self`.
    pub fn to_toml(&self) -> String {
        let mut doc: DocumentMut = DEFAULTS_TOML.parse().expect("game_vars.toml is valid");
        let before = defaults().list();
        for ((path, value), (_, default)) in self.list().into_iter().zip(before) {
            if value == default {
                continue;
            }
            let item = path
                .split('.')
                .fold(doc.as_item_mut(), |item, key| &mut item[key]);
            let old = item.as_value_mut().expect("every variable is a value");
            let decor = old.decor().clone();
            *old = value.parse().expect("numbers are valid TOML");
            *old.decor_mut() = decor;
        }
        doc.to_string()
    }

    /// Takes over the variables in a file like that of [`Self::to_toml`], which may leave some
    /// out. Changes nothing if anything is wrong with it. Returns how many had other values.
    pub fn import_toml(&mut self, text: &str) -> Result<usize, String> {
        fn visit(
            prefix: &str,
            table: &dyn toml_edit::TableLike,
            vars: &mut GameVars,
        ) -> Result<(), String> {
            for (key, item) in table.iter() {
                let path = match prefix {
                    "" => key.to_string(),
                    _ => format!("{prefix}.{key}"),
                };
                if let Some(table) = item.as_table_like() {
                    visit(&path, table, vars)?;
                    continue;
                }
                let value = item
                    .as_float()
                    .or(item.as_integer().map(|v| v as f64))
                    .ok_or_else(|| format!("{path} must be a number"))?;
                vars.set(&path, &value.to_string())?;
            }
            Ok(())
        }
        let doc: DocumentMut = text.parse().map_err(|e| format!("not a TOML file: {e}"))?;
        let mut vars = self.clone();
        visit("", doc.as_table(), &mut vars)?;
        let changed = vars
            .list()
            .iter()
            .zip(self.list())
            .filter(|(new, old)| **new != *old)
            .count();
        *self = vars;
        Ok(changed)
    }

    pub fn to_json(&self) -> Value {
        serde_json::to_value(self).expect("variables are finite numbers")
    }
}

/// The names of all variables, in the order of the file.
pub(crate) fn default_paths() -> Vec<String> {
    fn visit(prefix: &str, table: &dyn toml_edit::TableLike, out: &mut Vec<String>) {
        for (key, item) in table.iter() {
            let path = match prefix {
                "" => key.to_string(),
                _ => format!("{prefix}.{key}"),
            };
            match item.as_table_like() {
                Some(table) => visit(&path, table, out),
                None => out.push(path),
            }
        }
    }
    let doc: DocumentMut = DEFAULTS_TOML.parse().expect("game_vars.toml is valid");
    let mut out = Vec::new();
    visit("", doc.as_table(), &mut out);
    out
}

fn pointer(path: &str) -> String {
    format!("/{}", path.replace('.', "/"))
}

/// The shortest text that gives the same number.
fn format_number(number: &Number) -> String {
    match number.as_u64() {
        Some(whole) => whole.to_string(),
        None => format!("{:?}", number.as_f64().unwrap_or(0.0) as f32),
    }
}

fn parse_number(path: &str, text: &str, is_whole: bool) -> Result<Number, String> {
    let value: f64 = text
        .parse()
        .map_err(|_| format!("{path}: \"{text}\" is not a number"))?;
    let (min, max) = limits(path);
    if !(min..=max).contains(&value) {
        return Err(format!("{path} must be from {min} to {max}"));
    }
    if !is_whole {
        // The variables are `f32`, and must read the same after a round trip.
        return Ok(Number::from_f64(f64::from(value as f32)).expect("checked to be finite"));
    }
    if value.fract() != 0.0 {
        return Err(format!("{path} must be a whole number"));
    }
    Ok(Number::from(value as u64))
}

/// What the simulation can cope with.
pub(crate) fn limits(path: &str) -> (f64, f64) {
    let (group, name) = path.rsplit_once('.').unwrap_or(("", path));
    let is_unit = group.starts_with("units.");
    match name {
        "max_hp" => (1.0, 1e6),
        "unit_cap" => (1.0, 1000.0),
        "supply" => (0.0, 1000.0),
        "cost" if is_unit || group.starts_with("buildings.") => (0.0, 50_000.0),
        "garrison" => (0.0, 100.0),
        "ready_rack" => (0.0, 200.0),
        "max_rockets" => (0.0, f64::from(MAX_ROCKETS)),
        "passengers" => (0.0, f64::from(MAX_PASSENGERS)),
        "land_time" | "takeoff_time" | "board_time" => (0.05, 60.0),
        "shells" => (1.0, 200.0),
        "shell_interval" => (0.05, 60.0),
        "delay" => (0.75, 600.0),
        "speed" if is_unit => (0.1, 40.0),
        "turn_rate" | "turret_turn_rate" => (0.05, 100.0),
        "speed" => (1.0, 400.0),
        "range" => (1.0, 400.0),
        "noise" => (0.0, 400.0),
        "min_time" | "max_time" if group == "reaction" => (0.0, 60.0),
        "min_time" | "max_time" => (0.03, 60.0),
        "reset_time" | "bazooka_react_min" | "bazooka_react_max" | "bazooka_aim_time"
        | "bazooka_pack_time" | "bazooka_stow_min" | "bazooka_stow_max" => (0.0, 60.0),
        "cooldown_variation" => (0.0, 1.0),
        "vision" if group == "buildings.bridge" => (0.0, 400.0),
        "vision" | "auto_repair_radius" => (0.5, 400.0),
        "cloud_radius" | "suppression_radius" | "radius" => (0.5, 100.0),
        "splash_radius"
        | "fuze_radius"
        | "detect_radius"
        | "infantry_detect_radius"
        | "heli_forest_detect_radius"
        | "crops_detect_radius"
        | "heli_crops_detect_radius"
        | "high_ground_vision"
        | "reverse_max_dist" => (0.0, 100.0),
        "high_ground_range" => (0.0, 1.0),
        "scatter_visible" | "scatter_shroud" => (0.0, 400.0),
        "rocket_aim_degrees" | "gun_aim_degrees" => (0.0, 180.0),
        "base" | "at_range" | "moving" | "spread_base" | "spread_at_range" => (0.0, 3.0),
        "curve" => (0.0, 20.0),
        "distance_mult" => (0.0, 10.0),
        "capture_time"
        | "capture_decay_time"
        | "recovery_time"
        | "fortify_time"
        | "unfortify_time"
        | "rearm_time"
        | "ready_rack_refill_time" => (0.05, 3000.0),
        "capture_hold_time" => (0.0, 3000.0),
        // The simulation stops counting at 60 seconds.
        "regen_delay" | "inside_delay" | "under_fire_delay" => (0.0, 60.0),
        "empty_rack_reload_mult" => (0.01, 100.0),
        "garrison_reach" => (0.0, 10.0),
        "tank_max"
        | "garrison_max"
        | "regen_max"
        | "collapse_hp"
        | "crash_survivor_hp"
        | "factory_cost"
        | "under_fire_mult"
        | "reverse_speed_mult"
        | "bullet_garrison_chance"
        | "blast_garrison_chance" => (0.0, 1.0),
        "move_slow" => (0.0, 0.95),
        _ if group == "spotting" => match name {
            "fortified_inf_targets"
            | "fortified_inf_brackets"
            | "inf_targets"
            | "inf_brackets"
            | "heli_targets"
            | "heli_brackets"
            | "tank_targets"
            | "tank_brackets"
            | "engineer_targets"
            | "engineer_brackets"
            | "building_targets"
            | "building_brackets" => (0.0, 64.0),
            "bracket_max_steps" | "max_fusion_spotters" => (1.0, 16.0),
            "near_error_share"
            | "bias_correlation"
            | "triangulation_bonus"
            | "vel_trust"
            | "vel_speed_noise"
            | "bracket_decay" => (0.0, 1.0),
            "vel_angle_noise" => (0.0, std::f64::consts::PI),
            "base_target_error"
            | "base_lay_error"
            | "bracket_observe_radius"
            | "bracket_min_error"
            | "bracket_reset_dist"
            | "shooter_move_reset_dist" => (0.0, 100.0),
            "acquire_min"
            | "acquire_max"
            | "relay_latency"
            | "report_interval"
            | "memory_grace"
            | "max_extrap_sec"
            | "min_report_interval"
            | "bracket_min_interval" => (0.0, 60.0),
            "load_cadence_inc" | "suppressed_error_inc" | "suppressed_latency_inc" => (0.0, 10.0),
            "multi_cadence_mult"
            | "spread_mult"
            | "spread_mult_bracketed"
            | "moving_error_mult"
            | "moving_latency_mult"
            | "shooter_in_smoke_error_mult"
            | "fortified_inf_error_mult"
            | "fortified_inf_latency_mult"
            | "inf_error_mult"
            | "inf_latency_mult"
            | "heli_error_mult"
            | "heli_latency_mult"
            | "tank_error_mult"
            | "tank_latency_mult"
            | "engineer_error_mult"
            | "engineer_latency_mult"
            | "building_error_mult"
            | "building_latency_mult" => (0.05, 10.0),
            _ => (0.0, 1e6),
        },
        _ => (0.0, 1e6),
    }
}

fn unknown_variable(path: &str) -> String {
    let last = path.rsplit('.').next().unwrap_or(path);
    let similar: Vec<_> = default_paths()
        .into_iter()
        .filter(|p| !last.is_empty() && p.contains(last))
        .take(5)
        .collect();
    if similar.is_empty() {
        format!("there is no variable \"{path}\"")
    } else {
        format!(
            "there is no variable \"{path}\". Similar: {}",
            similar.join(", ")
        )
    }
}

/// See [`GameVars::building`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BuildingStats {
    pub max_hp: f32,
    pub cost: u16,
    pub build_time: f32,
    pub vision: f32,
    pub garrison: u8,
}

impl UnitVars {
    /// Credits in the wreck.
    #[inline]
    pub fn scrap_value(&self) -> u16 {
        (f32::from(self.cost) * self.scrap) as u16
    }
}

/// What units and buildings are like by default, for bots, which plan with that. The simulation
/// must use `World::vars` instead.
pub trait DefaultStats: Copy {
    fn max_hp(self) -> f32;
    fn credit_cost(self) -> u16;
    fn build_time_sec(self) -> f32;
    /// In tiles.
    fn vision_radius(self) -> f32;
    /// How much of the unit cap the unit uses. 0 for buildings.
    fn supply_cost(self) -> u32 {
        0
    }
    /// How many infantry fit inside. 0 for units.
    fn garrison_capacity(self) -> u8 {
        0
    }
}

impl DefaultStats for UnitKind {
    fn max_hp(self) -> f32 {
        defaults().unit(self).max_hp
    }
    fn credit_cost(self) -> u16 {
        defaults().unit(self).cost
    }
    fn build_time_sec(self) -> f32 {
        defaults().unit(self).build_time
    }
    fn vision_radius(self) -> f32 {
        defaults().unit(self).vision
    }
    fn supply_cost(self) -> u32 {
        defaults().unit(self).supply
    }
}

impl DefaultStats for BuildingKind {
    fn max_hp(self) -> f32 {
        defaults().building(self).max_hp
    }
    fn credit_cost(self) -> u16 {
        defaults().building(self).cost
    }
    fn build_time_sec(self) -> f32 {
        defaults().building(self).build_time
    }
    fn vision_radius(self) -> f32 {
        defaults().building(self).vision
    }
    fn garrison_capacity(self) -> u8 {
        defaults().building(self).garrison
    }
}

impl WeaponsVars {
    /// How far away ground units hear the weapon that fires `kind`.
    pub(crate) fn noise_of(&self, kind: ProjectileKind) -> f32 {
        match kind {
            ProjectileKind::RifleTracer => self.rifle.noise,
            ProjectileKind::HeliGunTracer => self.heli_gun.noise,
            ProjectileKind::TankShell => self.tank_cannon.noise,
            ProjectileKind::Bazooka => self.bazooka.noise,
            ProjectileKind::HeliRocket => self.heli_rocket.noise,
            // Off-map guns.
            ProjectileKind::ArtilleryShell | ProjectileKind::SmokeShell => 0.0,
        }
    }

    /// The spread and flight of a bazooka aimed at a helicopter. The rest is as for `bazooka`.
    pub(crate) fn bazooka_against_air(&self) -> WeaponStats {
        let anti_air = &self.bazooka_anti_air;
        WeaponStats {
            spread: Spread {
                base: anti_air.spread_base,
                at_range: anti_air.spread_at_range,
                ..self.bazooka.spread
            },
            flight: Some(anti_air.flight),
            ..self.bazooka
        }
    }
}

impl FogVars {
    /// How many tiles a unit at height `y` stands above the usual ground. Aircraft gain nothing
    /// from height.
    fn high_ground(kind: UnitKind, y: f32) -> f32 {
        if kind.is_air() {
            0.0
        } else {
            (y - 1.0).max(0.0)
        }
    }

    /// How much further a unit at height `y` sees.
    pub(crate) fn vision_bonus(&self, kind: UnitKind, y: f32) -> f32 {
        Self::high_ground(kind, y) * self.high_ground_vision
    }

    /// What to multiply the range of a unit's weapons with at height `y`.
    pub(crate) fn range_mult(&self, kind: UnitKind, y: f32) -> f32 {
        1.0 + Self::high_ground(kind, y) * self.high_ground_range
    }
}

impl SpottingVars {
    /// Spotting capacities and quality multipliers for a unit of `kind`.
    /// Only Infantry and Helicopters can spot; Tanks and Engineers always return zero capacity.
    #[inline]
    pub fn unit_spotter_profile(
        &self,
        kind: UnitKind,
        is_fortified_or_garrisoned: bool,
    ) -> SpotterProfile {
        match kind {
            UnitKind::Infantry if is_fortified_or_garrisoned => SpotterProfile {
                target_cap: self.fortified_inf_targets,
                bracket_cap: self.fortified_inf_brackets,
                error_mult: self.fortified_inf_error_mult,
                latency_mult: self.fortified_inf_latency_mult,
            },
            UnitKind::Infantry => SpotterProfile {
                target_cap: self.inf_targets,
                bracket_cap: self.inf_brackets,
                error_mult: self.inf_error_mult,
                latency_mult: self.inf_latency_mult,
            },
            UnitKind::Helicopter => SpotterProfile {
                target_cap: self.heli_targets,
                bracket_cap: self.heli_brackets,
                error_mult: self.heli_error_mult,
                latency_mult: self.heli_latency_mult,
            },
            UnitKind::Tank => SpotterProfile {
                target_cap: 0,
                bracket_cap: 0,
                error_mult: self.tank_error_mult,
                latency_mult: self.tank_latency_mult,
            },
            UnitKind::Engineer => SpotterProfile {
                target_cap: 0,
                bracket_cap: 0,
                error_mult: self.engineer_error_mult,
                latency_mult: self.engineer_latency_mult,
            },
        }
    }

    /// Spotting capacities and quality multipliers for a building (buildings cannot spot).
    #[inline]
    pub fn building_spotter_profile(&self) -> SpotterProfile {
        SpotterProfile {
            target_cap: 0,
            bracket_cap: 0,
            error_mult: self.building_error_mult,
            latency_mult: self.building_latency_mult,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exporting_the_defaults_gives_the_file_itself() {
        assert_eq!(defaults().to_toml(), DEFAULTS_TOML);
    }

    #[test]
    fn list_has_every_variable_in_the_file_and_accepts_its_own_values() {
        let list = defaults().list();
        assert_eq!(list.len(), default_paths().len());
        assert!(list.len() > 150);
        for (path, value) in list {
            let mut vars = defaults().clone();
            vars.set(&path, &value)
                .unwrap_or_else(|e| panic!("the default is out of range: {e}"));
            assert_eq!(&vars, defaults(), "{path}");
            assert_eq!(vars.get(&path).as_deref(), Some(value.as_str()));
        }
    }

    #[test]
    fn export_and_import_keep_changes_and_comments() {
        let mut vars = defaults().clone();
        vars.set("units.tank.speed", "7.1").unwrap();
        vars.set("units.tank.cost", "300").unwrap();
        vars.set("weapons.rifle.spread.base", "0").unwrap();
        let text = vars.to_toml();
        assert!(text.contains("speed = 7.1"), "{text}");
        assert!(text.contains("spread.base = 0.0\n"));
        assert!(text.contains("cost = 300\n"));
        assert_eq!(text.lines().count(), DEFAULTS_TOML.lines().count());

        let mut imported = defaults().clone();
        assert_eq!(imported.import_toml(&text), Ok(3));
        assert_eq!(imported, vars);
        // A file with only some of the variables leaves the others alone.
        assert_eq!(imported.import_toml("[units.tank]\ncost = 5"), Ok(1));
        assert_eq!(imported.units.tank.speed, 7.1);
    }

    #[test]
    fn bad_input_changes_nothing() {
        let mut vars = defaults().clone();
        for (path, value) in [
            ("units.tank", "5"),
            ("units.tank.wings", "5"),
            ("", "5"),
            ("units.tank.speed", "fast"),
            ("units.tank.speed", "NaN"),
            ("units.tank.speed", "inf"),
            ("units.tank.speed", "-1"),
            ("units.tank.max_hp", "0"),
            ("units.tank.cost", "1.5"),
            ("tank.ready_rack", "300"),
        ] {
            assert!(vars.set(path, value).is_err(), "{path} = {value}");
        }
        for text in [
            "[units.tank]\ncost = 5\nwings = 2",
            "[units.tank]\ncost = \"5\"",
            "cost",
        ] {
            assert!(vars.import_toml(text).is_err(), "{text}");
        }
        assert_eq!(&vars, defaults());
        let error = vars.set("tank.speed", "8").unwrap_err();
        assert!(error.contains("units.tank.speed"), "{error}");
    }
}
