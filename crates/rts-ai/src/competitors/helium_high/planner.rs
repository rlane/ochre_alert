//! Macro economy planner, building placement spiral search, and FoW-only scout selector.

use rts_sim::types::{BuildingKind, FowState, PlayerCommand, TerrainCell, UnitKind};

use crate::apm::CommandPriority;
use crate::genome::BotGenome;
use crate::observe::{BotObservation, ObservedBuilding};
use super::cmd::{CmdEffect, CmdQueue};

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

/// Intelligence learned strictly from FoW-visible enemy observations during the match.
#[derive(Debug, Clone, Copy, Default)]
pub struct EnemyIntel {
    pub ever_saw_air: bool,
    pub ever_saw_armor: bool,
    pub peak_inf_seen: usize,
    pub last_air_seen_tick: u32,
    /// True once 2 unique own Tanks have existed (prevents screen/3rd-Eng re-deadlock after trades!).
    pub opening_armor_secured: bool,
    /// Clean multi-signal early Infantry rush flag — true ONLY once enemy Infantry actually cross
    /// midfield or threaten our base (defeats rush-fake / wall-abort traps!).
    pub rush_detected: bool,
    /// Soft early warning: >= 8 enemy Infantry seen anywhere (pre-Factory, no armor). Prepares a
    /// moderate 7-8 Inf buffer without recalling Derrick Engineers or dumping 15 idle Inf!
    pub enemy_mass_inf_seen: bool,
}

/// Determines the next production building this bot wants to build.
///
/// Returns `Some((kind, min_credits_to_dispatch, freeze_units_to_save))`.
/// Crucially, `freeze_units_to_save` is ONLY true for our opening Barracks and first T2
/// building (Factory), preventing the `champ_v3` bug where spotting 1 Heli or reaching 4 Tanks
/// suddenly freezes ALL production for 200 seconds while hoarding 2,000 cr for a Helipad!
pub fn desired_next_building(
    obs: &BotObservation<'_>,
    focus: TechFocus,
    allow_full_tech: bool,
    genome: &BotGenome,
    intel: EnemyIntel,
) -> Option<(BuildingKind, f32, bool)> {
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
        return Some((
            BuildingKind::Factory,
            BuildingKind::Factory.credit_cost() as f32,
            true,
        ));
    }
    if fast_helipad_role && helipads == 0 {
        return Some((
            BuildingKind::Helipad,
            BuildingKind::Helipad.credit_cost() as f32,
            true,
        ));
    }
    if barracks == 0 {
        return Some((
            BuildingKind::Barracks,
            BuildingKind::Barracks.credit_cost() as f32,
            true,
        ));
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
            return Some((
                BuildingKind::Factory,
                BuildingKind::Factory.credit_cost() as f32,
                true,
            ));
        }
        return None;
    }

    let disc = genome.tech_dispatch_discount.min(90.0);
    let my_tanks = obs
        .my_units
        .iter()
        .filter(|u| u.kind == UnitKind::Tank)
        .count();

    let effective_focus = if !has_many_allies {
        // In 1v1/2v2, Factory-first gives stronger armor/siege/crush tempo than Helipad-first
        TechFocus::ArmorFirst
    } else {
        focus
    };

    // 2. First T2 production structure (save aggressively!)
    match effective_focus {
        TechFocus::ArmorFirst | TechFocus::Balanced => {
            if factories == 0 {
                return Some((
                    BuildingKind::Factory,
                    (BuildingKind::Factory.credit_cost() as f32 - disc).max(0.0),
                    true,
                ));
            }
        }
        TechFocus::AirFirst => {
            if helipads == 0 {
                return Some((
                    BuildingKind::Helipad,
                    (BuildingKind::Helipad.credit_cost() as f32 - disc).max(0.0),
                    true,
                ));
            }
        }
    }

    // 3. Secondary T2 & expansion buildings — ONLY from true surplus credits!
    // Never freeze an active Factory/Barracks for 200 seconds in a 10 cr/s game!
    let credits = obs.economy.credits;
    if factories == 0 && credits >= 1950.0 {
        return Some((
            BuildingKind::Factory,
            (BuildingKind::Factory.credit_cost() as f32 - disc).max(0.0),
            true,
        ));
    }
    if helipads == 0 {
        // Wait for genuine surplus (scrap haul / high-income / strong tank lead).
        // In 1v1, prioritize 2nd Factory BEFORE an unprompted Helipad so armor scaling never stalls!
        // Counter enemy air cheaply with Infantry rifles (44.4 DPS vs air for 80 cr!),
        // NOT by freezing Factory for 2,000 cr!
        let heli_cost = BuildingKind::Helipad.credit_cost() as f32;
        let enough_for_heli = (has_many_allies && my_tanks >= 3 && credits >= heli_cost)
            || (factories >= 2 && my_tanks >= 6 && credits >= heli_cost + 150.0)
            || (!intel.ever_saw_air && factories >= 2 && credits >= 2450.0)
            || (!has_many_allies && credits >= 2850.0);
        if enough_for_heli {
            return Some((BuildingKind::Helipad, heli_cost, false));
        }
    }

    // 4. Late-game / high-income / scrap-rich surplus expansion (pure 2-Factory armor scaling first!)
    //    Dispatch at 2140.0 (short home walk earns the last 60 cr without failing silently on arrival!);
    //    plan_production exempts idle Factory #1 (`queue_len == 0`) so Tank output NEVER stalls!
    if factories < 2 && ((my_tanks >= 4 && credits >= 1550.0) || credits >= 1850.0) {
        return Some((
            BuildingKind::Factory,
            2140.0,
            false,
        ));
    }
    if credits >= 2800.0 && barracks < 2 {
        return Some((
            BuildingKind::Barracks,
            BuildingKind::Barracks.credit_cost() as f32,
            false,
        ));
    }
    if credits >= 3200.0 && helipads < 2 {
        return Some((
            BuildingKind::Helipad,
            BuildingKind::Helipad.credit_cost() as f32,
            false,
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

    let units_ok = !obs
        .my_units
        .iter()
        .chain(obs.ally_units.iter())
        .any(|u| {
            (u.is_fortified() || u.is_fortifying())
                && (u.x - cx).abs() < (fx as f32) * 0.5 + 1.5
                && (u.z - cz).abs() < (fz as f32) * 0.5 + 1.5
        });

    units_ok
        && check_list(&obs.my_buildings)
        && check_list(&obs.ally_buildings)
        && check_list(&obs.enemy_buildings)
        && check_list(&obs.civilian_buildings)
        && check_list(&obs.oil_derricks)
}

/// Deterministic spiral search for a valid build site near `(anchor_x, anchor_z)`.
/// Prefers rear-biased, enemy-clear sites with open egress around T2 structures.
pub fn find_build_site(
    obs: &BotObservation<'_>,
    kind: BuildingKind,
    anchor_x: f32,
    anchor_z: f32,
    player_id: u8,
    attempt_offset: u32,
) -> Option<(f32, f32)> {
    let base_angle = if matches!(kind, BuildingKind::Factory | BuildingKind::Helipad) {
        let away_ang = (anchor_z - obs.map_height as f32 * 0.5)
            .atan2(anchor_x - obs.map_width as f32 * 0.5);
        away_ang + ((attempt_offset as f32) * 0.75)
    } else {
        ((player_id as f32) * 1.618 + (attempt_offset as f32) * 0.93) % std::f32::consts::TAU
    };

    let mut fallback: Option<(f32, f32)> = None;
    for ring in 1..=14 {
        let radius = (ring as f32) * 3.3;
        let samples = (8 + ring * 2).min(24);
        for s in 0..samples {
            let ang = base_angle + (s as f32) * (std::f32::consts::TAU / (samples as f32));
            let cx = (anchor_x + ang.cos() * radius).floor() + 0.5;
            let cz = (anchor_z + ang.sin() * radius).floor() + 0.5;
            if !is_valid_build_site(obs, kind, cx, cz) {
                continue;
            }
            let near_enemy = obs.enemy_units.iter().any(|e| {
                let dx = e.x - cx;
                let dz = e.z - cz;
                dx * dx + dz * dz < 14.0 * 14.0
            });
            if !near_enemy {
                return Some((cx, cz));
            }
            if fallback.is_none() {
                fallback = Some((cx, cz));
            }
        }
    }
    fallback
}

/// Emits balanced unit production commands (`QueueUnit`) and initial rally points (`SetRally`)
/// tagged with priority and deferred side effects.
pub fn plan_production(
    obs: &BotObservation<'_>,
    focus: TechFocus,
    allow_heavy_production: bool,
    genome: &BotGenome,
    intel: EnemyIntel,
    rally_target: (f32, f32),
    rallied_buildings: &[u32],
    queue: &mut CmdQueue,
) {
    let mut eng_count = 0usize;
    let mut inf_count = 0usize;
    let mut tank_count = 0usize;
    let mut heli_count = 0usize;

    for u in &obs.my_units {
        match u.kind {
            UnitKind::Engineer => eng_count += 1,
            UnitKind::Infantry => inf_count += 1,
            UnitKind::Tank => tank_count += 1,
            UnitKind::Helicopter => heli_count += 1,
        }
    }

    let effective_units = obs.effective_supply_used();
    let unit_cap = obs.economy.unit_cap as usize;

    // Set rally point once on each newly completed building (Housekeeping priority; retries if dropped!)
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
            queue.push_sub(
                CommandPriority::Housekeeping,
                100,
                CmdEffect::RallyBuilding(b.id),
                PlayerCommand::SetRally {
                    player_id: obs.player_id,
                    building_id: b.id,
                    x: rx,
                    z: rz,
                },
            );
        }
    }

    if effective_units >= unit_cap {
        return;
    }

    let mut budget = obs.economy.credits;
    let has_factory = obs
        .my_buildings
        .iter()
        .any(|b| b.kind == BuildingKind::Factory && b.is_complete());
    let has_helipad = obs
        .my_buildings
        .iter()
        .any(|b| b.kind == BuildingKind::Helipad && b.is_complete());

    let ua_r2 = genome.under_attack_radius * genome.under_attack_radius;
    let attackers_near = obs
        .enemy_units
        .iter()
        .filter(|e| {
            obs.my_buildings.iter().any(|b| {
                let dx = e.x - b.x;
                let dz = e.z - b.z;
                dx * dx + dz * dz < ua_r2
            })
        })
        .count();
    let enemy_air_now = obs
        .enemy_units
        .iter()
        .filter(|e| e.kind == UnitKind::Helicopter)
        .count();
    let enemy_inf_now = obs
        .enemy_units
        .iter()
        .filter(|e| e.kind == UnitKind::Infantry)
        .count();
    let enemy_tank_now = obs
        .enemy_units
        .iter()
        .filter(|e| e.kind == UnitKind::Tank)
        .count();
    let enemy_air_recent =
        enemy_air_now > 0 || (intel.ever_saw_air && obs.tick.saturating_sub(intel.last_air_seen_tick) <= 1800);

    let small_map = obs.map_width.min(obs.map_height) <= 210;

    // Smart Factory saving: never freeze production for secondary T2 (Helipad after Factory).
    // Separate soft warning (`enemy_mass_inf_seen` -> 8 Inf buffer, Derricks keep capping!)
    // from committed rush (`intel.rush_detected` -> up to 15 Inf when Infantry cross midfield!).
    let early_inf_rush = !has_factory && obs.tick < 4400 && intel.rush_detected;
    let soft_rush_prep = !has_factory && obs.tick < 4400 && intel.enemy_mass_inf_seen && !early_inf_rush;
    let rush_repelled = obs.tick >= 3600 && attackers_near == 0 && inf_count >= 8;
    let desired_bldg = desired_next_building(obs, focus, allow_heavy_production, genome, intel);
    let saving_for_second_factory = desired_bldg
        .is_some_and(|(kind, _, freeze)| kind == BuildingKind::Factory && !freeze && has_factory);
    let saving_for_tech = if let Some((next_bldg, _, freeze_to_save)) = desired_bldg {
        if !freeze_to_save || next_bldg == BuildingKind::Barracks {
            0.0
        } else if early_inf_rush && !rush_repelled && inf_count < 15 {
            0.0
        } else if soft_rush_prep && inf_count < 8 {
            0.0
        } else {
            let base_inf = if small_map { 4 } else { 3 };
            let min_inf_needed = if early_inf_rush && !rush_repelled {
                (enemy_inf_now + 2).clamp(10, 15)
            } else if soft_rush_prep {
                8
            } else {
                base_inf
            };
            let have_min_defense = inf_count >= min_inf_needed && eng_count >= 2;
            let locked_in = (budget >= 700.0 && eng_count >= 1 && inf_count >= 2 && !early_inf_rush && !soft_rush_prep && attackers_near < 2)
                || (early_inf_rush && (inf_count >= 15 || rush_repelled) && eng_count >= 1)
                || (soft_rush_prep && inf_count >= 8 && eng_count >= 1);
            if (have_min_defense || locked_in) && attackers_near < 2 {
                next_bldg.credit_cost() as f32
            } else {
                0.0
            }
        }
    } else {
        0.0
    };

    let serious_attack = (attackers_near >= 2 && inf_count < 15)
        || (early_inf_rush && !rush_repelled && inf_count < 15)
        || (attackers_near >= 1 && inf_count < 3)
        || (attackers_near >= 1 && enemy_tank_now >= 1 && !has_factory)
        || enemy_air_now > 0;

    let spendable = (budget - saving_for_tech).max(0.0);
    let mut remaining_cap = unit_cap.saturating_sub(effective_units);
    let mut avail = if serious_attack { budget } else { spendable };

    // Keep queue depth tight when saving or low on credits; allow depth 2 under active rush!
    let max_queue = if !allow_heavy_production || (!early_inf_rush && (saving_for_tech > 0.0 || saving_for_second_factory || budget < 950.0)) {
        1
    } else {
        genome.max_queue_depth.clamp(1, 2)
    };

    let target_helis = if allow_heavy_production {
        ((unit_cap as f32 * 0.25 / UnitKind::Helicopter.supply_cost() as f32).round() as usize)
            .clamp(2, 16)
    } else {
        1
    };
    let target_tanks = if allow_heavy_production {
        ((unit_cap as f32 * 0.62 / UnitKind::Tank.supply_cost() as f32).round() as usize)
            .clamp(6, 26)
    } else {
        2
    };

    let mut need_reserve_tank = false;
    let mut need_reserve_heli = false;

    // Priority 1: Keep Factories & Helipads continuously producing
    for b in &obs.my_buildings {
        if remaining_cap == 0 || !b.is_complete() || b.queue_len >= max_queue {
            continue;
        }
        match b.kind {
            BuildingKind::Factory => {
                let cost = UnitKind::Tank.credit_cost() as f32;
                let desired_tank_ratio = (inf_count / 2).max(4).min(target_tanks);
                if tank_count < target_tanks
                    && remaining_cap >= UnitKind::Tank.supply_cost() as usize
                {
                    if avail >= cost {
                        queue.push_sub(
                            CommandPriority::MacroProduction,
                            if b.queue_len == 0 { 10 } else { 40 },
                            CmdEffect::None,
                            PlayerCommand::QueueUnit {
                                player_id: obs.player_id,
                                building_id: b.id,
                                kind: UnitKind::Tank,
                            },
                        );
                        avail -= cost;
                        budget -= cost;
                        tank_count += 1;
                        remaining_cap -= UnitKind::Tank.supply_cost() as usize;
                    } else if tank_count < desired_tank_ratio
                        && b.queue_len == 0
                        && saving_for_tech <= 0.0
                    {
                        need_reserve_tank = true;
                    }
                }
            }
            BuildingKind::Helipad => {
                let cost = UnitKind::Helicopter.credit_cost() as f32;
                let desired_heli_ratio = ((tank_count + 1) / 3).max(1).min(target_helis);
                if heli_count < target_helis
                    && remaining_cap >= UnitKind::Helicopter.supply_cost() as usize
                {
                    if avail >= cost {
                        queue.push_sub(
                            CommandPriority::MacroProduction,
                            if b.queue_len == 0 { 12 } else { 42 },
                            CmdEffect::None,
                            PlayerCommand::QueueUnit {
                                player_id: obs.player_id,
                                building_id: b.id,
                                kind: UnitKind::Helicopter,
                            },
                        );
                        avail -= cost;
                        budget -= cost;
                        heli_count += 1;
                        remaining_cap -= UnitKind::Helicopter.supply_cost() as usize;
                    } else if (heli_count < desired_heli_ratio || !has_factory)
                        && b.queue_len == 0
                        && saving_for_tech <= 0.0
                    {
                        need_reserve_heli = true;
                    }
                }
            }
            _ => {}
        }
    }

    // Reserve credits for idle/active Factory; permanently keep a 5-6 Inf screen once 2 Tanks have
    // existed (`opening_armor_secured`) so trades down to 1 Tank never starve our screen!
    // When saving for a 2nd Factory, clamp excess Barracks/queue spend (Factory #1 `queue_len == 0`
    // is ALREADY queued above and NEVER stalls!).
    let min_inf_screen = if enemy_air_now > 0 {
        (6 + enemy_air_now * 2).min(12)
    } else if enemy_air_recent {
        7
    } else if early_inf_rush && !rush_repelled {
        15
    } else if soft_rush_prep {
        8
    } else if tank_count >= 4 {
        6
    } else if intel.opening_armor_secured || tank_count >= 2 {
        5
    } else {
        3
    };
    let factory_has_one_queued = obs
        .my_buildings
        .iter()
        .any(|b| b.kind == BuildingKind::Factory && b.is_complete() && b.queue_len == 1);
    let heavy_reserve = if allow_heavy_production && inf_count >= min_inf_screen {
        if need_reserve_tank {
            UnitKind::Tank.credit_cost() as f32
        } else if need_reserve_heli {
            UnitKind::Helicopter.credit_cost() as f32
        } else if saving_for_second_factory && avail < 2200.0 {
            avail
        } else if factory_has_one_queued && has_factory && avail < 420.0 {
            // 12.0s Tank train time earns 120 cr passive; 100 cr buffer keeps Factory & Barracks humming
            100.0
        } else {
            0.0
        }
    } else {
        0.0
    };
    let mut inf_avail = (avail - heavy_reserve).max(0.0);

    // Priority 2: Barracks produces Engineers (2 base; permanently 3-4 once opening_armor_secured!)
    let unowned_derrick_count = obs
        .oil_derricks
        .iter()
        .filter(|d| d.team != obs.team_id)
        .count();
    let desired_engs = if !allow_heavy_production {
        1
    } else if has_factory && intel.opening_armor_secured {
        if unowned_derrick_count >= 2 && obs.economy.credits >= 650.0 {
            4
        } else if unowned_derrick_count >= 1 || obs.visible_scrap.len() >= 2 || obs.economy.credits >= 480.0 {
            3
        } else {
            2
        }
    } else {
        2
    };
    let max_inf = if !allow_heavy_production {
        4
    } else if enemy_air_now > 0 {
        (8 + enemy_air_now * 3).min(18)
    } else if has_factory && has_helipad {
        ((unit_cap as f32 * 0.42).round() as usize).max(8)
    } else if has_factory || has_helipad {
        ((unit_cap as f32 * 0.50).round() as usize).max(10)
    } else if attackers_near > 0 || early_inf_rush {
        16
    } else if soft_rush_prep || enemy_inf_now >= 5 {
        8
    } else if small_map {
        4
    } else {
        3
    };

    // Keep Engineer rebuild safe during heavy rush, but NEVER stay at 0 Engineers while under attack
    // if we already have >= 4 Infantry defenders!
    let base_under_siege = attackers_near >= 3 && (eng_count >= 1 || inf_count < 4);
    for b in &obs.my_buildings {
        if remaining_cap == 0
            || !b.is_complete()
            || b.kind != BuildingKind::Barracks
            || b.queue_len >= max_queue
        {
            continue;
        }
        let need_eng_now = eng_count < desired_engs
            && !base_under_siege
            && (eng_count == 0
                || (eng_count == 1 && (!serious_attack || inf_count >= 3))
                || (eng_count >= 2
                    && has_factory
                    && intel.opening_armor_secured
                    && !serious_attack
                    && !(saving_for_second_factory && obs.economy.credits < 2200.0)
                    && avail >= 320.0));
        if need_eng_now
            && remaining_cap >= UnitKind::Engineer.supply_cost() as usize
            && budget >= UnitKind::Engineer.credit_cost() as f32
        {
            let cost = UnitKind::Engineer.credit_cost() as f32;
            let prio = if eng_count == 0 {
                CommandPriority::CriticalSurvival
            } else {
                CommandPriority::MacroProduction
            };
            queue.push_sub(
                prio,
                15,
                CmdEffect::None,
                PlayerCommand::QueueUnit {
                    player_id: obs.player_id,
                    building_id: b.id,
                    kind: UnitKind::Engineer,
                },
            );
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
            let prio = if (attackers_near >= 2 || enemy_air_now > 0) && inf_count < min_inf_screen {
                CommandPriority::CriticalSurvival
            } else {
                CommandPriority::MacroProduction
            };
            queue.push_sub(
                prio,
                20,
                CmdEffect::None,
                PlayerCommand::QueueUnit {
                    player_id: obs.player_id,
                    building_id: b.id,
                    kind: UnitKind::Infantry,
                },
            );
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
/// Strictly inspects `obs.fow_grid` and `remembered_enemy_sites` (no maphacking!).
pub fn pick_exploration_target(
    obs: &BotObservation<'_>,
    home_x: f32,
    home_z: f32,
    remembered_enemy_sites: &[(f32, f32)],
    scout_phase: u32,
    for_air: bool,
) -> (f32, f32) {
    // 1. If we previously saw an enemy production building (now in shroud), go finish it!
    if !remembered_enemy_sites.is_empty() {
        let idx = (scout_phase as usize) % remembered_enemy_sites.len();
        return remembered_enemy_sites[idx];
    }

    let w = obs.map_width as f32;
    let h = obs.map_height as f32;

    // 2. Check mirrored opposite quadrant first on symmetric skirmish maps (100% FoW-fair!).
    let opp_x = (w - home_x).clamp(16.0, w - 16.0);
    let opp_z = (h - home_z).clamp(16.0, h - 16.0);
    let (m_x, m_z) = if for_air {
        (opp_x, opp_z)
    } else {
        obs.find_nearest_fair_passable(UnitKind::Tank, opp_x, opp_z, 12)
    };
    if scout_phase == 0 && obs.fow_at(m_x, m_z) == FowState::Unexplored {
        return (m_x, m_z);
    }

    // 3. Scan a coarse 6x6 grid of map sectors for Unexplored or Shrouded passable tiles,
    // preferring sectors farthest from our home base.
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
            let hash = ((gx * 7 + gz * 13 + (obs.player_id as usize) * 5 + (scout_phase as usize) * 3) % 11) as f32;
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

    (m_x, m_z)
}
