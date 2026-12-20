//! Macro economy planner, building placement spiral search, and FoW-only scout selector.

use rts_sim::types::{BuildingKind, FowState, PlayerCommand, TerrainCell, UnitKind};

use super::rush::RushPhase;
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

/// Determines the next production building this bot wants to build.
///
/// Returns `Some((kind, min_credits_to_dispatch))` if the bot needs a structure.
pub fn desired_next_building(
    obs: &BotObservation<'_>,
    focus: TechFocus,
    allow_full_tech: bool,
    genome: &BotGenome,
    known_enemy_helis: usize,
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
    // In large team games, balance opening roles per team (~37.5% Barracks, ~37.5% Factory, ~25% Helipad)
    // using the per-team slot index so 2-team (16v16) and 4-team (8v8v8v8 / 4v4v4v4) teams stay symmetric.
    let role_slot = (obs.player_id / obs.team_count.max(1)) % 8;
    let fast_factory_role = has_many_allies && allow_full_tech && matches!(role_slot, 1 | 4 | 7);
    let fast_helipad_role = has_many_allies && allow_full_tech && matches!(role_slot, 2 | 5);

    // 1. Opening structure: standard Barracks first, with team-role Factory/Helipad specialists in large team games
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

    // 2. Expand to Factory and Helipad based on tech focus
    let disc = genome.tech_dispatch_discount;
    let my_heavy_units = obs
        .my_units
        .iter()
        .filter(|u| matches!(u.kind, UnitKind::Tank | UnitKind::Helicopter))
        .count();
    let my_tanks = obs
        .my_units
        .iter()
        .filter(|u| u.kind == UnitKind::Tank)
        .count();
    let enemy_has_air = known_enemy_helis > 0;
    let duel = !has_many_allies && obs.ally_units.is_empty() && obs.ally_buildings.is_empty();
    // Duel follow-up to the first Factory: a Helipad only against a real air switch, otherwise a
    // second Factory as soon as one line cannot spend the income. Both leave Factory #1 running.
    if duel && factories >= 1 && my_tanks >= 3 {
        if helipads == 0 && known_enemy_helis >= 2 && obs.economy.credits >= 1200.0 {
            return Some((BuildingKind::Helipad, BuildingKind::Helipad.credit_cost() as f32));
        }
        if factories < 2 && my_tanks >= 4 && obs.economy.credits >= 1600.0 {
            return Some((BuildingKind::Factory, BuildingKind::Factory.credit_cost() as f32));
        }
    }
    let allow_second_t2 = if genome.strategy_version >= 1 {
        // Don't starve our first T2 building by sinking 2,000 cr into a 2nd T2 before we have
        // an active heavy core (4+ Tanks), big surplus credits, or enemy air to counter!
        let _ = my_heavy_units;
        // In a duel, banking 2,000 cr for a second tech building freezes Tank production for
        // minutes, so it may only come out of genuine surplus.
        if !duel {
            my_tanks >= 4 || enemy_has_air || obs.economy.credits >= 1800.0
        } else {
            obs.economy.credits >= 2300.0
        }
    } else {
        true
    };
    let effective_focus = if genome.strategy_version >= 1
        && genome.forced_focus.is_none()
        && !has_many_allies
    {
        // In 1v1/2v2, Factory-first gives stronger armor/siege/crush tempo than Helipad-first
        TechFocus::ArmorFirst
    } else {
        focus
    };

    match effective_focus {
        TechFocus::ArmorFirst | TechFocus::Balanced => {
            if factories == 0 {
                return Some((BuildingKind::Factory, (BuildingKind::Factory.credit_cost() as f32 - disc).max(0.0)));
            }
            if helipads == 0 && allow_second_t2 {
                return Some((BuildingKind::Helipad, (BuildingKind::Helipad.credit_cost() as f32 - disc).max(0.0)));
            }
        }
        TechFocus::AirFirst => {
            if helipads == 0 {
                return Some((BuildingKind::Helipad, (BuildingKind::Helipad.credit_cost() as f32 - disc).max(0.0)));
            }
            if factories == 0 && allow_second_t2 {
                return Some((BuildingKind::Factory, (BuildingKind::Factory.credit_cost() as f32 - disc).max(0.0)));
            }
        }
    }

    // 3. Optional extra production if swimming in surplus credits late-game
    if obs.economy.credits >= genome.second_factory_credits && factories < 2 {
        return Some((BuildingKind::Factory, (genome.second_factory_credits - 200.0).max(BuildingKind::Factory.credit_cost() as f32)));
    }
    if obs.economy.credits >= genome.second_barracks_credits && barracks < 2 {
        return Some((BuildingKind::Barracks, (genome.second_barracks_credits - 200.0).max(BuildingKind::Barracks.credit_cost() as f32)));
    }
    if obs.economy.credits >= genome.second_helipad_credits && helipads < 2 {
        return Some((BuildingKind::Helipad, (genome.second_helipad_credits - 200.0).max(BuildingKind::Helipad.credit_cost() as f32)));
    }

    None
}

/// Checks if a building footprint centered at `(cx, cz)` is clear of impassable terrain
/// and all currently observed buildings (plus a 2-tile egress buffer so tanks don't get stuck!).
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

    // Match `TerrainGrid::can_place_building` bounds + check Open/Road cells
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

    // Check clearance against all visible buildings (own, ally, enemy, civilian)
    // with extra 2.5-tile spacing so units can always exit and maneuver cleanly.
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
/// `attempt_offset` rotates/shifts the starting angle when retrying after a blocked arrival.
pub fn find_build_site(
    obs: &BotObservation<'_>,
    kind: BuildingKind,
    anchor_x: f32,
    anchor_z: f32,
    player_id: u8,
    attempt_offset: u32,
) -> Option<(f32, f32)> {
    // Bias T2 production buildings (Factory/Helipad) slightly toward the rear/safe side away
    // from map center so high-value structures sit behind our defensive line & Barracks!
    let base_angle = if matches!(kind, BuildingKind::Factory | BuildingKind::Helipad) {
        let away_ang = (anchor_z - obs.map_height as f32 * 0.5)
            .atan2(anchor_x - obs.map_width as f32 * 0.5);
        away_ang + ((attempt_offset as f32) * 0.75)
    } else {
        ((player_id as f32) * 1.618 + (attempt_offset as f32) * 0.93) % std::f32::consts::TAU
    };

    // Try expanding rings from 3 tiles out to 46 tiles out
    for ring in 1..=14 {
        let radius = (ring as f32) * 3.3;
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

/// Emits balanced unit production commands (`QueueUnit`) and initial rally points (`SetRally`)
/// across all completed friendly production buildings within unit cap & tech savings budget.
/// FoW-fair summary of remembered enemy army composition (from `TacticalMemory::enemy_seen`).
#[derive(Debug, Clone, Copy, Default)]
pub struct ThreatInfo {
    pub enemy_inf: usize,
    pub enemy_tanks: usize,
    pub enemy_helis: usize,
    pub enemy_power: f32,
}

#[allow(clippy::too_many_arguments)]
pub fn plan_production(
    obs: &BotObservation<'_>,
    focus: TechFocus,
    allow_heavy_production: bool,
    genome: &BotGenome,
    rally_target: (f32, f32),
    rallied_buildings: &mut Vec<u32>,
    threat: ThreatInfo,
    rush: RushPhase,
    last_eng_queue_tick: &mut u32,
    out_cmds: &mut Vec<PlayerCommand>,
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

    // Set rally point once on each newly completed building toward the frontline/center
    for b in &obs.my_buildings {
        if !b.is_complete() || !b.kind.is_production() {
            continue;
        }
        if !rallied_buildings.contains(&b.id) {
            rallied_buildings.push(b.id);
            let dx = rally_target.0 - b.x;
            let dz = rally_target.1 - b.z;
            let dist = (dx * dx + dz * dz).sqrt().max(1.0);
            let rx = (b.x + (dx / dist) * 9.0).clamp(5.0, obs.map_width as f32 - 5.0);
            let rz = (b.z + (dz / dist) * 9.0).clamp(5.0, obs.map_height as f32 - 5.0);
            out_cmds.push(PlayerCommand::SetRally {
                player_id: obs.player_id,
                building_id: b.id,
                x: rx,
                z: rz,
            });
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
    // A couple of observers near the base is not an attack: weigh raiders against our army.
    let raid_weight: f32 = obs
        .enemy_units
        .iter()
        .filter(|e| {
            obs.my_buildings.iter().any(|b| {
                let dx = e.x - b.x;
                let dz = e.z - b.z;
                dx * dx + dz * dz < ua_r2
            })
        })
        .map(|e| super::tactics::unit_power(e.kind))
        .sum();
    let army = inf_count as f32 + tank_count as f32 * 4.2 + heli_count as f32 * 4.0;
    let under_attack = raid_weight > 0.0 && raid_weight > army * 0.3;

    // Reserve credits for Factory/Helipad expansion once we have basic early defense
    let small_map = obs.map_width.min(obs.map_height) <= 210;
    let enemy_air_threat = threat.enemy_helis > 0;
    let saving_for_tech =
        if let Some((next_bldg, _)) = desired_next_building(obs, focus, allow_heavy_production, genome, threat.enemy_helis)
        {
            let min_inf_needed = if genome.strategy_version >= 3 {
                // Fast-Factory discipline: 4-5 fortified defending Infantry hold early pressure
                // while getting Factory ~50-90s faster!
                if small_map {
                    genome.tech_save_min_inf + 1
                } else {
                    genome.tech_save_min_inf
                }
            } else if genome.strategy_version >= 2 && small_map {
                genome.tech_save_min_inf + 2
            } else {
                genome.tech_save_min_inf
            };
            let have_min_defense =
                inf_count >= min_inf_needed && eng_count >= genome.tech_save_min_eng;
            // Once already banked >= 600-700 cr toward T2, lock in savings so losing 1 scout doesn't
            // cause Barracks to blow the entire Factory bank on Infantry!
            let lock_thresh = if genome.strategy_version >= 3 {
                650.0
            } else if genome.strategy_version >= 2 && small_map {
                1050.0
            } else {
                700.0
            };
            let locked_in = genome.strategy_version >= 1
                && budget >= lock_thresh
                && eng_count >= 1
                && (genome.strategy_version < 2
                    || (genome.strategy_version >= 3 && inf_count >= 2)
                    || inf_count >= 3);
            if next_bldg != BuildingKind::Barracks && (have_min_defense || locked_in) && !under_attack
            {
                next_bldg.credit_cost() as f32
            } else {
                0.0
            }
        } else {
            0.0
        };

    // Only break tech savings for base defense if enemy threat is genuinely larger than our defenders!
    let serious_attack = if genome.strategy_version >= 3 {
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
        (attackers_near >= 3 && under_attack) || (attackers_near >= 1 && inf_count < 3)
            || obs.enemy_units.iter().any(|e| e.kind == UnitKind::Helicopter)
    } else {
        under_attack
    };

    // Threat-scaled defense: never bank for tech while the remembered enemy army clearly
    // outguns our own (counters infantry rushes and early pressure).
    let my_power = inf_count as f32 + tank_count as f32 * 4.2 + heli_count as f32 * 4.0;
    // A small early poke must not wipe out our Factory bank: only a clearly superior army counts.
    let behind = threat.enemy_power > my_power * 1.4 + 3.0;
    // Infantry timing attack: everything goes into bodies until the window closes.
    // While the wave is alive at the enemy base, keep feeding it past the nominal window.
    let all_in = match rush {
        RushPhase::Prep => obs.tick < 3400,
        RushPhase::Attack => obs.tick < 5200,
        RushPhase::Done => false,
    };
    let saving_for_tech = if behind || all_in { 0.0 } else { saving_for_tech };
    let spendable = (budget - saving_for_tech).max(0.0);
    let mut remaining_cap = unit_cap.saturating_sub(effective_units);
    let mut avail = if serious_attack { budget } else { spendable };

    // Priority 1: Keep Helipads and Factories producing combined-arms heavy units
    let max_queue = if allow_heavy_production {
        genome.max_queue_depth.max(1)
    } else {
        1
    };
    let target_helis = if allow_heavy_production {
        ((unit_cap as f32 * genome.heli_cap_ratio / UnitKind::Helicopter.supply_cost() as f32)
            .round() as usize)
            .clamp(2, 18)
    } else {
        1
    };
    let target_tanks = if allow_heavy_production {
        ((unit_cap as f32 * genome.tank_cap_ratio / UnitKind::Tank.supply_cost() as f32).round()
            as usize)
            .clamp(4, 24)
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
                let reserve_heli = if genome.strategy_version >= 1 {
                    let desired_ratio = ((tank_count + 1) / 2).max(1).min(target_helis);
                    let enemy_has_tanks_or_air = obs
                        .enemy_units
                        .iter()
                        .any(|e| matches!(e.kind, UnitKind::Tank | UnitKind::Helicopter));
                    heli_count < desired_ratio
                        || (enemy_has_tanks_or_air && heli_count < target_helis)
                        || !has_factory
                } else {
                    false
                };
                if heli_count < target_helis
                    && remaining_cap >= UnitKind::Helicopter.supply_cost() as usize
                {
                    if avail >= cost {
                        out_cmds.push(PlayerCommand::QueueUnit {
                            player_id: obs.player_id,
                            building_id: b.id,
                            kind: UnitKind::Helicopter,
                        });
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
                let reserve_tank = if genome.strategy_version >= 1 {
                    let desired_ratio = (inf_count / 2).max(6).min(target_tanks);
                    tank_count < desired_ratio
                } else {
                    false
                };
                if tank_count < target_tanks
                    && remaining_cap >= UnitKind::Tank.supply_cost() as usize
                {
                    // Saving for another building never idles a running Factory.
                    if avail >= cost || (b.queue_len == 0 && budget >= cost) {
                        out_cmds.push(PlayerCommand::QueueUnit {
                            player_id: obs.player_id,
                            building_id: b.id,
                            kind: UnitKind::Tank,
                        });
                        avail = (avail - cost).max(0.0);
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

    // Reserve credits for idle Factory/Helipad so Barracks doesn't starve heavy production!
    let heavy_reserve = if genome.strategy_version >= 1 && allow_heavy_production {
        let min_inf_screen = if enemy_air_threat {
            (6 + threat.enemy_helis).min(11)
        } else if genome.strategy_version >= 3 {
            // Keep a healthy 4-Infantry screen once we already have 2+ Tanks
            if tank_count >= 3 {
                6
            } else if tank_count >= 1 {
                4
            } else {
                3
            }
        } else {
            3
        };
        if inf_count >= min_inf_screen {
            if need_reserve_tank {
                UnitKind::Tank.credit_cost() as f32
            } else if need_reserve_heli {
                UnitKind::Helicopter.credit_cost() as f32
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

    // Priority 2: Barracks produces Engineers and Infantry
    let desired_engs = if !allow_heavy_production {
        1
    } else if genome.strategy_version >= 1 {
        // 2 well-protected Engineers per player give 1.7x solo / 3.1x team cooperative build & repair,
        // but while our base is contested only replace down to 1 (stop the Engineer re-buy bleed).
        if under_attack || behind || (all_in && inf_count < 11) {
            1
        } else if tank_count >= 1 && has_factory {
            // Salvage and Derrick crews pay for themselves once armor can cover them.
            let piles = obs.visible_scrap.iter().filter(|s| s.credit_value >= 100).count();
            if tank_count >= 2 && piles >= 2 { 4 } else { 3 }
        } else {
            2
        }
    } else if has_factory || has_helipad {
        genome.post_tech_eng_target
    } else {
        genome.pre_tech_eng_target
    };
    let threat_inf = (threat.enemy_inf + 2 + threat.enemy_helis * 3).min(16);
    let max_inf = if !allow_heavy_production {
        4
    } else if all_in {
        30
    } else if !has_factory && !has_helipad && behind {
        threat_inf.max(genome.pre_tech_inf_cap)
    } else if has_factory && has_helipad {
        ((unit_cap as f32 * genome.inf_cap_ratio).round() as usize).max(8)
    } else if has_factory || has_helipad {
        ((unit_cap as f32 * (genome.inf_cap_ratio + 0.10).min(0.80)).round() as usize).max(10)
    } else {
        // Pre-tech cap so we save for Factory/Helipad unless under attack
        if under_attack {
            genome.pre_tech_inf_defense_cap
        } else if genome.strategy_version >= 2 && small_map {
            genome.pre_tech_inf_cap + 2
        } else {
            genome.pre_tech_inf_cap
        }
    };

    for b in &obs.my_buildings {
        if remaining_cap == 0 || !b.is_complete() || b.kind != BuildingKind::Barracks || b.queue_len >= max_queue {
            continue;
        }
        // Engineers still in a Barracks queue are invisible in `my_units`: don't double-queue.
        let eng_in_flight = obs.tick.saturating_sub(*last_eng_queue_tick) < 200;
        if eng_count < desired_engs
            && !eng_in_flight
            && remaining_cap >= UnitKind::Engineer.supply_cost() as usize
            && budget >= UnitKind::Engineer.credit_cost() as f32
        {
            *last_eng_queue_tick = obs.tick;
            let cost = UnitKind::Engineer.credit_cost() as f32;
            out_cmds.push(PlayerCommand::QueueUnit {
                player_id: obs.player_id,
                building_id: b.id,
                kind: UnitKind::Engineer,
            });
            budget -= cost;
            avail = (avail - cost).max(0.0);
            inf_avail = (inf_avail - cost).max(0.0);
            eng_count += 1;
            remaining_cap -= UnitKind::Engineer.supply_cost() as usize;
        } else if !(eng_count == 0 && !eng_in_flight && inf_count >= 1)
            && inf_count + b.queue_len < max_inf
            && remaining_cap >= UnitKind::Infantry.supply_cost() as usize
            && inf_avail >= UnitKind::Infantry.credit_cost() as f32
        {
            let cost = UnitKind::Infantry.credit_cost() as f32;
            out_cmds.push(PlayerCommand::QueueUnit {
                player_id: obs.player_id,
                building_id: b.id,
                kind: UnitKind::Infantry,
            });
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

    // 2. Scan a coarse 6x6 grid of map sectors for Unexplored or Shrouded passable tiles,
    // preferring sectors farthest from our home base (natural opposing quadrant on symmetric maps).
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
            // Gentle per-player/phase tie-breaker so teammates spread across distant sectors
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

    // Fallback: mirrored opposite quadrant across map center
    let opp_x = (w - home_x).clamp(16.0, w - 16.0);
    let opp_z = (h - home_z).clamp(16.0, h - 16.0);
    (opp_x, opp_z)
}
