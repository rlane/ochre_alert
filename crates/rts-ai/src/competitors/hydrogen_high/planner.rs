//! Macro economy planner, threat-adaptive tech progression, building placement, and FoW-only recon.
//!
//! Owned exclusively by **Gemini Hydrogen High** (`hydrogen-high`).

use std::collections::{BTreeMap, VecDeque};

use rts_sim::types::{BuildingKind, FowState, PlayerCommand, TerrainCell, UnitKind};

use crate::apm::CommandPriority;
use crate::genome::BotGenome;
use crate::observe::{BotObservation, ObservedBuilding};

/// Desired next building to construct, if any.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TechFocus {
    ArmorFirst,
    AirFirst,
    Balanced,
}

impl TechFocus {
    pub fn for_player(player_id: u8) -> Self {
        match player_id % 3 {
            0 => Self::ArmorFirst,
            1 => Self::AirFirst,
            _ => Self::Balanced,
        }
    }
}

/// FoW-observed threat intelligence used to adapt macro build & unit mix.
#[derive(Debug, Clone, Copy, Default)]
pub struct ThreatIntel {
    pub enemy_inf_seen: usize,
    pub enemy_tanks_seen: usize,
    pub enemy_helis_seen: usize,
    pub enemy_has_factory: bool,
    pub enemy_has_helipad: bool,
    pub attackers_near_home: usize,
    pub inf_rush_detected: bool,
    pub advancing_rush: bool,
}

impl ThreatIntel {
    pub fn from_obs(
        obs: &BotObservation<'_>,
        home_x: f32,
        home_z: f32,
        remembered_enemy_kinds: &[(f32, f32, BuildingKind)],
        under_attack_radius: f32,
        recent_enemy_inf_peak: usize,
        advancing_rush_active: bool,
    ) -> Self {
        let mut intel = Self::default();
        let ua_r2 = under_attack_radius * under_attack_radius;
        let home_r2 = (under_attack_radius + 10.0) * (under_attack_radius + 10.0);

        for e in &obs.enemy_units {
            match e.kind {
                UnitKind::Infantry => intel.enemy_inf_seen += 1,
                UnitKind::Tank => intel.enemy_tanks_seen += 1,
                UnitKind::Helicopter => intel.enemy_helis_seen += 1,
                UnitKind::Engineer => {}
            }
            let near_bldg = obs.my_buildings.iter().any(|b| {
                let dx = e.x - b.x;
                let dz = e.z - b.z;
                dx * dx + dz * dz < ua_r2
            });
            let near_home = (e.x - home_x).powi(2) + (e.z - home_z).powi(2) < home_r2;
            if (near_bldg || near_home) && e.kind != UnitKind::Engineer {
                intel.attackers_near_home += 1;
            }
        }

        for eb in &obs.enemy_buildings {
            match eb.kind {
                BuildingKind::Factory => intel.enemy_has_factory = true,
                BuildingKind::Helipad => intel.enemy_has_helipad = true,
                _ => {}
            }
        }
        for &(_, _, k) in remembered_enemy_kinds {
            match k {
                BuildingKind::Factory => intel.enemy_has_factory = true,
                BuildingKind::Helipad => intel.enemy_has_helipad = true,
                _ => {}
            }
        }

        intel.enemy_inf_seen = intel.enemy_inf_seen.max(recent_enemy_inf_peak);
        intel.advancing_rush =
            advancing_rush_active || (intel.attackers_near_home >= 5 && intel.enemy_tanks_seen == 0);
        intel.inf_rush_detected = intel.advancing_rush
            || (intel.enemy_inf_seen >= 7
                && !intel.enemy_has_factory
                && !intel.enemy_has_helipad
                && obs.tick < 4400);

        intel
    }
}

/// Counts queued units per kind from our tracked per-building production queues.
pub fn count_queued_units(
    obs: &BotObservation<'_>,
    pending_queues: &mut BTreeMap<u32, VecDeque<UnitKind>>,
) -> [usize; 4] {
    // Sync tracked queues with live building queue_len (FIFO spawn pops from front).
    pending_queues.retain(|bid, q| {
        if let Some(b) = obs.my_buildings.iter().find(|b| b.id == *bid) {
            while q.len() > b.queue_len {
                q.pop_front();
            }
            true
        } else {
            false
        }
    });

    let mut counts = [0usize; 4];
    for q in pending_queues.values() {
        for &uk in q {
            counts[uk as usize] += 1;
        }
    }
    counts
}

/// Determines the next production building this bot wants to build.
///
/// Returns `Some((kind, min_credits_to_dispatch))` if the bot needs a structure.
pub fn desired_next_building(
    obs: &BotObservation<'_>,
    focus: TechFocus,
    allow_full_tech: bool,
    genome: &BotGenome,
    intel: &ThreatIntel,
) -> Option<(BuildingKind, f32)> {
    let mut barracks = 0usize;
    let mut factories = 0usize;
    let mut helipads = 0usize;

    for b in &obs.my_buildings {
        match b.kind {
            BuildingKind::Barracks => barracks += 1,
            BuildingKind::Factory => factories += 1,
            BuildingKind::Helipad => helipads += 1,
            _ => {}
        }
    }

    let has_many_allies = obs.ally_units.len() + obs.ally_buildings.len() >= 3;
    let role_slot = (obs.player_id / obs.team_count.max(1)) % 8;
    let fast_factory_role = has_many_allies && allow_full_tech && matches!(role_slot, 1 | 4 | 7);
    let fast_helipad_role = has_many_allies && allow_full_tech && matches!(role_slot, 2 | 5);

    // 1. Opening structure
    if fast_factory_role && factories == 0 {
        return Some((BuildingKind::Factory, BuildingKind::Factory.credit_cost() as f32));
    }
    if fast_helipad_role && helipads == 0 {
        return Some((BuildingKind::Helipad, BuildingKind::Helipad.credit_cost() as f32));
    }
    if barracks == 0 {
        return Some((BuildingKind::Barracks, BuildingKind::Barracks.credit_cost() as f32));
    }

    // Wait until our first Barracks is complete before planning T2
    let has_complete_barracks = obs
        .my_buildings
        .iter()
        .any(|b| b.kind == BuildingKind::Barracks && b.is_complete());
    if !has_complete_barracks {
        return None;
    }

    if !allow_full_tech {
        if factories == 0 {
            return Some((BuildingKind::Factory, BuildingKind::Factory.credit_cost() as f32));
        }
        return None;
    }

    // 2. First T2 expansion (Factory-first in 1v1/2v2 for armor/siege/crush tempo)
    let disc = genome.tech_dispatch_discount.min(95.0);
    let effective_focus = if genome.forced_focus.is_none() && !has_many_allies {
        TechFocus::ArmorFirst
    } else {
        focus
    };

    let my_tanks = obs
        .my_units
        .iter()
        .filter(|u| u.kind == UnitKind::Tank)
        .count();
    let enemy_has_air = intel.enemy_helis_seen > 0 || intel.enemy_has_helipad;

    // Unlock 2nd T2 (non-stalling!):
    // - Counter-air Helipad immediately if enemy goes air (once >= 7 Inf screening)
    // - In 1v1: Helipad at 4+ Tanks & 1650cr surplus (exploits opus_med & sonnet_high having 0 Helipads!)
    //   then 2nd Factory once Helipad is online & >= 1750cr
    let my_inf_now = obs
        .my_units
        .iter()
        .filter(|u| u.kind == UnitKind::Infantry)
        .count();
    let allow_second_t2 = (enemy_has_air && helipads == 0 && my_inf_now >= 7)
        || (helipads == 0 && my_tanks >= 4 && obs.economy.credits >= 1650.0)
        || (helipads >= 1 && factories < 2 && obs.economy.credits >= 1750.0);

    match effective_focus {
        TechFocus::ArmorFirst | TechFocus::Balanced => {
            if factories == 0 {
                return Some((
                    BuildingKind::Factory,
                    (BuildingKind::Factory.credit_cost() as f32 - disc).max(0.0),
                ));
            }
            if helipads == 0 && allow_second_t2 {
                return Some((
                    BuildingKind::Helipad,
                    (BuildingKind::Helipad.credit_cost() as f32 - disc).max(0.0),
                ));
            }
            if factories < 2 && allow_second_t2 {
                return Some((
                    BuildingKind::Factory,
                    (BuildingKind::Factory.credit_cost() as f32 - disc).max(0.0),
                ));
            }
        }
        TechFocus::AirFirst => {
            if helipads == 0 {
                return Some((
                    BuildingKind::Helipad,
                    (BuildingKind::Helipad.credit_cost() as f32 - disc).max(0.0),
                ));
            }
            if factories == 0 && allow_second_t2 {
                return Some((
                    BuildingKind::Factory,
                    (BuildingKind::Factory.credit_cost() as f32 - disc).max(0.0),
                ));
            }
        }
    }

    // 3. Optional extra production if swimming in surplus credits late-game
    if obs.economy.credits >= genome.second_factory_credits && factories < 2 {
        return Some((
            BuildingKind::Factory,
            (genome.second_factory_credits - 200.0).max(BuildingKind::Factory.credit_cost() as f32),
        ));
    }
    if obs.economy.credits >= genome.second_barracks_credits && barracks < 2 {
        return Some((
            BuildingKind::Barracks,
            (genome.second_barracks_credits - 200.0).max(BuildingKind::Barracks.credit_cost() as f32),
        ));
    }
    if obs.economy.credits >= genome.second_helipad_credits && helipads < 2 {
        return Some((
            BuildingKind::Helipad,
            (genome.second_helipad_credits - 200.0).max(BuildingKind::Helipad.credit_cost() as f32),
        ));
    }

    None
}

/// Checks if a building footprint centered at `(cx, cz)` is clear of impassable terrain
/// and all currently observed buildings (plus a 2.5-tile egress buffer so tanks don't get stuck!).
///
/// Strictly uses only static terrain cells (`Open | Road`) + FoW-visible buildings (no maphack!).
pub fn is_valid_build_site(
    obs: &BotObservation<'_>,
    kind: BuildingKind,
    cx: f32,
    cz: f32,
) -> bool {
    let (fx, fz) = kind.footprint();
    let half_x = (fx as i32) / 2;
    let half_z = (fz as i32) / 2;
    let bx = cx.floor() as i32;
    let bz = cz.floor() as i32;
    let w = obs.map_width as i32;
    let h = obs.map_height as i32;

    let span_x = (fx as i32 - half_x - 1).max(half_x);
    let span_z = (fz as i32 - half_z - 1).max(half_z);
    for dz in -half_z..=span_z {
        let iz = bz + dz;
        if iz < 5 || iz >= h - 5 {
            return false;
        }
        for dx in -half_x..=span_x {
            let ix = bx + dx;
            if ix < 5 || ix >= w - 5 {
                return false;
            }
            let cell = obs.terrain.cell_at(ix as u32, iz as u32);
            if cell != TerrainCell::Open {
                return false;
            }
        }
    }

    let my_rad = (fx.max(fz) as f32) * 0.5;
    let check_list = |list: &[ObservedBuilding]| -> bool {
        for b in list {
            let b_rad = (b.footprint_x.max(b.footprint_z) as f32) * 0.5;
            let min_dist = my_rad + b_rad + 2.5;
            let dx = b.x - cx;
            let dz = b.z - cz;
            if dx * dx + dz * dz < min_dist * min_dist {
                return false;
            }
        }
        true
    };

    check_list(&obs.my_buildings)
        && check_list(&obs.ally_buildings)
        && check_list(&obs.enemy_buildings)
        && check_list(&obs.civilian_buildings)
        && check_list(&obs.oil_derricks)
}

/// Deterministic spiral search for a valid build site near `(anchor_x, anchor_z)`.
pub fn find_build_site(
    obs: &BotObservation<'_>,
    kind: BuildingKind,
    anchor_x: f32,
    anchor_z: f32,
    player_id: u8,
    attempt_offset: u32,
) -> Option<(f32, f32)> {
    // Opening Barracks: place right within build reach (3.0..5.0 tiles) toward map center
    // so the starting Engineer begins construction immediately on tick 1 with zero wasted walk!
    let is_opening_barracks = kind == BuildingKind::Barracks && obs.my_buildings.is_empty();
    let base_angle = if is_opening_barracks {
        let toward_ang = (obs.map_height as f32 * 0.5 - anchor_z)
            .atan2(obs.map_width as f32 * 0.5 - anchor_x);
        toward_ang + ((attempt_offset as f32) * 0.78)
    } else if matches!(kind, BuildingKind::Factory | BuildingKind::Helipad) {
        // Tuck T2 production slightly behind Barracks away from center so it's sheltered
        let away_ang = (anchor_z - obs.map_height as f32 * 0.5)
            .atan2(anchor_x - obs.map_width as f32 * 0.5);
        away_ang + ((attempt_offset as f32) * 0.75)
    } else {
        ((player_id as f32) * 1.618 + (attempt_offset as f32) * 0.93) % std::f32::consts::TAU
    };

    let start_r = if is_opening_barracks { 2.6 } else { 3.3 };
    for ring in 1..=14 {
        let radius = (ring as f32) * start_r;
        let samples = (8 + ring * 2).min(24);
        for s in 0..samples {
            let ang = base_angle + (s as f32) * (std::f32::consts::TAU / (samples as f32));
            let cx = (anchor_x + ang.cos() * radius).floor() + 0.5;
            let cz = (anchor_z + ang.sin() * radius).floor() + 0.5;
            if is_valid_build_site(obs, kind, cx, cz) {
                return Some((cx, cz));
            }
        }
    }
    None
}

/// Emits prioritized unit production (`QueueUnit`) and initial rally (`SetRally`) commands.
#[allow(clippy::too_many_arguments)]
pub fn plan_production(
    obs: &BotObservation<'_>,
    focus: TechFocus,
    allow_heavy_production: bool,
    genome: &BotGenome,
    intel: &ThreatIntel,
    rally_target: (f32, f32),
    reserved_build_credits: f32,
    rallied_buildings: &mut Vec<u32>,
    pending_queues: &mut BTreeMap<u32, VecDeque<UnitKind>>,
    out_cmds: &mut Vec<(CommandPriority, PlayerCommand)>,
) {
    let mut eng_alive = 0usize;
    let mut inf_alive = 0usize;
    let mut tank_alive = 0usize;
    let mut heli_alive = 0usize;

    for u in &obs.my_units {
        match u.kind {
            UnitKind::Engineer => eng_alive += 1,
            UnitKind::Infantry => inf_alive += 1,
            UnitKind::Tank => tank_alive += 1,
            UnitKind::Helicopter => heli_alive += 1,
        }
    }

    let queued_counts = count_queued_units(obs, pending_queues);
    let mut eng_count = eng_alive + queued_counts[UnitKind::Engineer as usize];
    let mut inf_count = inf_alive + queued_counts[UnitKind::Infantry as usize];
    let mut tank_count = tank_alive + queued_counts[UnitKind::Tank as usize];
    let mut heli_count = heli_alive + queued_counts[UnitKind::Helicopter as usize];

    let effective_units = obs.effective_supply_used();
    let unit_cap = obs.economy.unit_cap as usize;

    // Set rally point once on each newly completed production building
    for b in &obs.my_buildings {
        if !b.is_complete() || !b.kind.is_production() {
            continue;
        }
        if !rallied_buildings.contains(&b.id) {
            let dx = rally_target.0 - b.x;
            let dz = rally_target.1 - b.z;
            let dist = (dx * dx + dz * dz).sqrt().max(1.0);
            let rx = (b.x + (dx / dist) * 9.0).clamp(5.0, obs.map_width as f32 - 5.0);
            let rz = (b.z + (dz / dist) * 9.0).clamp(5.0, obs.map_height as f32 - 5.0);
            out_cmds.push((
                CommandPriority::Housekeeping,
                PlayerCommand::SetRally {
                    player_id: obs.player_id,
                    building_id: b.id,
                    x: rx,
                    z: rz,
                },
            ));
        }
    }

    if effective_units >= unit_cap {
        return;
    }

    let mut budget = (obs.economy.credits - reserved_build_credits).max(0.0);
    let has_factory = obs
        .my_buildings
        .iter()
        .any(|b| b.kind == BuildingKind::Factory && b.is_complete());
    let has_any_factory = obs
        .my_buildings
        .iter()
        .any(|b| b.kind == BuildingKind::Factory);
    let has_helipad = obs
        .my_buildings
        .iter()
        .any(|b| b.kind == BuildingKind::Helipad && b.is_complete());
    let has_any_helipad = obs
        .my_buildings
        .iter()
        .any(|b| b.kind == BuildingKind::Helipad);

    let ua_r2 = genome.under_attack_radius * genome.under_attack_radius;
    let home_heavy_threat = obs.enemy_units.iter().any(|e| {
        matches!(e.kind, UnitKind::Tank | UnitKind::Helicopter)
            && obs.my_buildings.iter().any(|b| {
                let dx = e.x - b.x;
                let dz = e.z - b.z;
                dx * dx + dz * dz < ua_r2
            })
    });
    let my_bldg_damaged = obs
        .my_buildings
        .iter()
        .any(|b| b.is_complete() && b.hp < b.max_hp * 0.90);
    // Ignore 1 lone probing Infantry/scout so it doesn't stall Factory tech savings!
    let under_attack = intel.attackers_near_home >= 2 || home_heavy_threat || my_bldg_damaged;

    let small_map = obs.map_width.min(obs.map_height) <= 210;
    let enemy_air_threat = intel.enemy_helis_seen > 0 || intel.enemy_has_helipad;
    let pure_air_enemy =
        enemy_air_threat && !intel.enemy_has_factory && intel.enemy_tanks_seen == 0;
    let my_bldg_critical = obs
        .my_buildings
        .iter()
        .any(|b| b.is_complete() && b.hp < b.max_hp * 0.60);

    // Smart Factory/Tech savings:
    // - 3 Infantry (4 on compact rush maps) + 2 Engineers gets Factory fast vs normal/armor.
    // - When a real pre-Factory Infantry rush is latched (no 1850cr cutoff!), train 12-15
    //   open fortified defenders until repelled or walled (>= 12 live defenders).
    let next_bldg_opt = desired_next_building(obs, focus, allow_heavy_production, genome, intel);
    let rush_defense_needed = !has_any_factory
        && (intel.advancing_rush
            || intel.inf_rush_detected
            || (intel.attackers_near_home >= 5 && intel.enemy_tanks_seen == 0));
    let desired_rush_inf = if intel.advancing_rush
        || intel.attackers_near_home >= 3
        || (intel.enemy_inf_seen >= 7
            && !intel.enemy_has_factory
            && !intel.enemy_has_helipad
            && obs.tick < 2500)
    {
        (intel.enemy_inf_seen.max(intel.attackers_near_home * 2) + 2).clamp(11, 14)
    } else {
        // Post-2500 quiet suspected rush: hold light 6-7 Inf screen without starving Factory
        intel.enemy_inf_seen.clamp(6, 7)
    };

    let saving_for_tech = if let Some((next_bldg, _)) = next_bldg_opt {
        let is_first_t2 = !has_any_factory && !has_any_helipad;
        if next_bldg == BuildingKind::Barracks {
            0.0
        } else if is_first_t2 {
            let base_min_inf = if small_map { 4 } else { 3 };
            let min_inf_needed = if rush_defense_needed {
                desired_rush_inf
            } else {
                base_min_inf
            };
            let have_min_defense = inf_count >= min_inf_needed && eng_count >= 2;
            let locked_in = !rush_defense_needed
                && budget >= 700.0
                && eng_count >= 1
                && inf_count >= 3
                && !my_bldg_critical;
            let near_factory_finish = (!rush_defense_needed && budget >= 1750.0 && eng_count >= 1 && inf_alive >= 4)
                || (budget >= 1800.0
                    && eng_count >= 1
                    && !my_bldg_critical
                    && (inf_alive >= 9
                        || (obs.tick >= 4200 && inf_alive >= 6)
                        || (intel.attackers_near_home == 0 && inf_alive >= 6)));
            if ((have_min_defense && !under_attack) || locked_in || near_factory_finish)
                && !my_bldg_critical
            {
                next_bldg.credit_cost() as f32
            } else {
                0.0
            }
        } else {
            // Second T2 building (Helipad or 2nd Factory):
            // NEVER freeze an empty Factory queue (`queue_len == 0`) to save unless countering air!
            let has_idle_factory = obs
                .my_buildings
                .iter()
                .any(|b| b.is_complete() && b.kind == BuildingKind::Factory && b.queue_len == 0);
            let air_counter_save = enemy_air_threat && !has_helipad && inf_alive >= 8 && budget >= 850.0;
            let surplus_t2_save = (budget >= next_bldg.credit_cost() as f32
                || (!has_idle_factory && tank_alive >= 4 && budget >= 1550.0))
                && !air_counter_save;
            if (air_counter_save || surplus_t2_save)
                && !under_attack
                && !my_bldg_critical
            {
                next_bldg.credit_cost() as f32
            } else {
                0.0
            }
        }
    } else {
        0.0
    };

    // Break tech savings if defenders are overwhelmed by an active rush or enemy air!
    let serious_attack = (rush_defense_needed
        && inf_count < desired_rush_inf
        && !(budget >= 1800.0 && (inf_alive >= 8 || (!intel.advancing_rush && inf_alive >= 6))))
        || (intel.attackers_near_home >= 1 && inf_alive < 2)
        || my_bldg_critical
        || (enemy_air_threat && inf_alive < 7);

    let spendable = (budget - saving_for_tech).max(0.0);
    let mut remaining_cap = unit_cap.saturating_sub(effective_units);
    let mut avail = if serious_attack { budget } else { spendable };

    // Priority 1: Keep Factories and Helipads producing heavy combined-arms units
    let max_queue = if allow_heavy_production {
        genome.max_queue_depth.max(1)
    } else {
        1
    };
    let target_helis = if allow_heavy_production {
        let base = ((unit_cap as f32 * genome.heli_cap_ratio
            / UnitKind::Helicopter.supply_cost() as f32)
            .round() as usize)
            .clamp(2, 16);
        if enemy_air_threat { base.max(6) } else { base }
    } else {
        1
    };
    let target_tanks = if allow_heavy_production {
        if pure_air_enemy {
            // Keep building up to 4 Tanks to siege enemy Helipad & clear ground defenders while AA Infantry guard skies
            4
        } else {
            ((unit_cap as f32 * genome.tank_cap_ratio / UnitKind::Tank.supply_cost() as f32)
                .round() as usize)
                .clamp(4, 26)
        }
    } else {
        2
    };

    let mut need_reserve_tank = false;
    let mut need_reserve_heli = false;

    for b in &obs.my_buildings {
        if remaining_cap == 0 || !b.is_complete() || b.queue_len >= max_queue {
            continue;
        }
        match b.kind {
            BuildingKind::Helipad => {
                let cost = UnitKind::Helicopter.credit_cost() as f32;
                let desired_ratio = ((tank_count + 1) / 2).max(2).min(target_helis);
                let reserve_heli = heli_count < desired_ratio
                    || (intel.enemy_tanks_seen > 0 && heli_count < 3)
                    || !has_factory;
                if heli_count < target_helis
                    && remaining_cap >= UnitKind::Helicopter.supply_cost() as usize
                {
                    if avail >= cost {
                        out_cmds.push((
                            CommandPriority::MacroProduction,
                            PlayerCommand::QueueUnit {
                                player_id: obs.player_id,
                                building_id: b.id,
                                kind: UnitKind::Helicopter,
                            },
                        ));
                        avail -= cost;
                        budget -= cost;
                        heli_count += 1;
                        remaining_cap -= UnitKind::Helicopter.supply_cost() as usize;
                    } else if reserve_heli && b.queue_len == 0 && saving_for_tech <= 0.0 {
                        need_reserve_heli = true;
                    }
                }
            }
            BuildingKind::Factory => {
                let cost = UnitKind::Tank.credit_cost() as f32;
                let desired_ratio = (inf_count / 2).max(3).min(target_tanks);
                let reserve_tank = tank_count < desired_ratio || !has_helipad;
                if tank_count < target_tanks
                    && remaining_cap >= UnitKind::Tank.supply_cost() as usize
                {
                    if avail >= cost {
                        out_cmds.push((
                            CommandPriority::MacroProduction,
                            PlayerCommand::QueueUnit {
                                player_id: obs.player_id,
                                building_id: b.id,
                                kind: UnitKind::Tank,
                            },
                        ));
                        avail -= cost;
                        budget -= cost;
                        tank_count += 1;
                        remaining_cap -= UnitKind::Tank.supply_cost() as usize;
                    } else if reserve_tank && b.queue_len == 0 && saving_for_tech <= 0.0 {
                        need_reserve_tank = true;
                    }
                }
            }
            _ => {}
        }
    }

    // Reserve credits for Factory/Helipad so Barracks doesn't drain Tank credits into excess Infantry!
    // Keep a partial 240cr Tank buffer even while Factory has 1 Tank queued so Tank #2/#3 never stall.
    let mut active_factory_buffer = false;
    for b in &obs.my_buildings {
        if b.is_complete() && b.kind == BuildingKind::Factory && b.queue_len >= 1 && tank_count < target_tanks {
            active_factory_buffer = true;
        }
    }
    let heavy_reserve = if allow_heavy_production && (has_factory || has_helipad) {
        let min_inf_screen = if tank_count < 2 {
            4
        } else if pure_air_enemy {
            7
        } else {
            5
        };
        if inf_count >= min_inf_screen {
            if need_reserve_heli {
                UnitKind::Helicopter.credit_cost() as f32
            } else if need_reserve_tank {
                UnitKind::Tank.credit_cost() as f32
            } else if active_factory_buffer && !pure_air_enemy {
                240.0
            } else {
                0.0
            }
        } else {
            0.0
        }
    } else {
        0.0
    };
    let mut inf_avail = (avail - heavy_reserve).max(0.0);

    // Priority 2: Barracks produces Engineers (capped via queue tracking!) and Infantry
    let unowned_derrick = obs.oil_derricks.iter().any(|d| d.team != obs.team_id);
    let many_scrap = obs.visible_scrap.len() >= 2;
    let desired_engs = if !allow_heavy_production {
        1
    } else if has_any_factory && has_any_helipad && budget >= 900.0 {
        3
    } else if has_factory && (unowned_derrick || many_scrap) && tank_count >= 1 && inf_alive >= 4 {
        3
    } else {
        2
    };

    let max_inf = if !allow_heavy_production {
        4
    } else if pure_air_enemy {
        ((unit_cap as f32 * 0.55).round() as usize).max(14)
    } else if has_factory && has_helipad {
        ((unit_cap as f32 * genome.inf_cap_ratio).round() as usize).clamp(7, 12)
    } else if has_factory || has_helipad {
        let min_aa = if enemy_air_threat { 11 } else { 6 };
        let scale_cap = (tank_count + 5).clamp(min_aa, if enemy_air_threat { 14 } else { 11 });
        scale_cap.min(((unit_cap as f32 * (genome.inf_cap_ratio + 0.10).min(0.75)).round() as usize).max(min_aa))
    } else if rush_defense_needed || under_attack || intel.inf_rush_detected {
        desired_rush_inf
    } else if small_map {
        4
    } else {
        3
    };

    let barracks_max_q = if rush_defense_needed || under_attack {
        max_queue.max(2)
    } else {
        max_queue
    };
    for b in &obs.my_buildings {
        if remaining_cap == 0
            || !b.is_complete()
            || b.kind != BuildingKind::Barracks
            || b.queue_len >= barracks_max_q
        {
            continue;
        }
        // Check Engineer cap using eng_count (alive + tracked queued)!
        if eng_count < desired_engs
            && remaining_cap >= UnitKind::Engineer.supply_cost() as usize
            && budget >= UnitKind::Engineer.credit_cost() as f32
        {
            let cost = UnitKind::Engineer.credit_cost() as f32;
            let eng_prio = if eng_alive == 0 {
                CommandPriority::CriticalSurvival
            } else {
                CommandPriority::MacroProduction
            };
            out_cmds.push((
                eng_prio,
                PlayerCommand::QueueUnit {
                    player_id: obs.player_id,
                    building_id: b.id,
                    kind: UnitKind::Engineer,
                },
            ));
            budget -= cost;
            avail = (avail - cost).max(0.0);
            inf_avail = (inf_avail - cost).max(0.0);
            eng_count += 1;
            remaining_cap -= UnitKind::Engineer.supply_cost() as usize;
        } else if inf_count < max_inf
            && remaining_cap >= UnitKind::Infantry.supply_cost() as usize
            && inf_avail >= UnitKind::Infantry.credit_cost() as f32
        {
            let cost = UnitKind::Infantry.credit_cost() as f32;
            out_cmds.push((
                CommandPriority::MacroProduction,
                PlayerCommand::QueueUnit {
                    player_id: obs.player_id,
                    building_id: b.id,
                    kind: UnitKind::Infantry,
                },
            ));
            avail -= cost;
            inf_avail -= cost;
            budget -= cost;
            inf_count += 1;
            remaining_cap -= UnitKind::Infantry.supply_cost() as usize;
        }
    }
}

/// Picks the highest-value FoW-only exploration / attack sector when no enemies are currently visible.
///
/// Strictly inspects `obs.fow_at` and `remembered_enemy_sites` (no maphacking!).
pub fn pick_exploration_target(
    obs: &BotObservation<'_>,
    home_x: f32,
    home_z: f32,
    remembered_enemy_sites: &[(f32, f32)],
    scout_phase: u32,
    for_air: bool,
) -> (f32, f32) {
    if !remembered_enemy_sites.is_empty() {
        let idx = (scout_phase as usize) % remembered_enemy_sites.len();
        return remembered_enemy_sites[idx];
    }

    let w = obs.map_width as f32;
    let h = obs.map_height as f32;

    // On initial scout_phase == 0, check the natural opposing corner first (common 2-team layout)
    // before sweeping the 6x6 FoW sector grid.
    if scout_phase == 0 {
        let opp_x = (w - home_x).clamp(16.0, w - 16.0);
        let opp_z = (h - home_z).clamp(16.0, h - 16.0);
        if obs.fow_at(opp_x, opp_z) == FowState::Unexplored {
            let target = if for_air {
                (opp_x, opp_z)
            } else {
                obs.find_nearest_fair_passable(UnitKind::Tank, opp_x, opp_z, 10)
            };
            return target;
        }
    }

    let grid = 6usize;
    let mut best_unexplored: Option<(f32, f32, f32)> = None;
    let mut best_shroud: Option<(f32, f32, f32)> = None;

    for gz in 0..grid {
        for gx in 0..grid {
            let cx = ((gx as f32 + 0.5) / (grid as f32)) * (w - 28.0) + 14.0;
            let cz = ((gz as f32 + 0.5) / (grid as f32)) * (h - 28.0) + 14.0;
            if !for_air && !obs.terrain.is_terrain_passable(UnitKind::Tank, cx, cz) {
                continue;
            }
            let fow = obs.fow_at(cx, cz);
            let dist_home = ((cx - home_x).powi(2) + (cz - home_z).powi(2)).sqrt();
            let hash =
                ((gx * 7 + gz * 13 + (obs.player_id as usize) * 5 + (scout_phase as usize) * 3)
                    % 11) as f32;
            let score = dist_home + hash * 1.4;

            match fow {
                FowState::Unexplored => {
                    if best_unexplored.is_none_or(|b| score > b.0) {
                        best_unexplored = Some((score, cx, cz));
                    }
                }
                FowState::Shroud => {
                    if best_shroud.is_none_or(|b| score > b.0) {
                        best_shroud = Some((score, cx, cz));
                    }
                }
                FowState::Visible => {}
            }
        }
    }

    if let Some((_, x, z)) = best_unexplored {
        return (x, z);
    }
    if let Some((_, x, z)) = best_shroud {
        return (x, z);
    }

    let opp_x = (w - home_x).clamp(16.0, w - 16.0);
    let opp_z = (h - home_z).clamp(16.0, h - 16.0);
    (opp_x, opp_z)
}
