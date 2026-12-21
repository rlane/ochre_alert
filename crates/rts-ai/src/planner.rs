//! Macro economy planner, building placement spiral search, and FoW-only scout selector.

use rts_sim::types::{BuildingKind, FowState, PlayerCommand, TerrainCell, UnitKind};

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

    // 1. Opening structure: EVERY player opens Barracks first (immediately affordable with starting
    //    credits so large 8v8v8v8 / 16v16 teams never sit idle waiting 50-70s for T2 credits).
    //    Team T2 specialization (Factory vs Helipad) naturally balances via `focus` once Barracks is up.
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
    let enemy_has_air = obs
        .enemy_units
        .iter()
        .any(|e| e.kind == UnitKind::Helicopter);
    let allow_second_t2 = if genome.strategy_version >= 1 {
        // Don't starve our first T2 building by sinking 2,000 cr into a 2nd T2 before we have
        // an active heavy core (4+ Tanks), big surplus credits, or enemy air to counter!
        let _ = my_heavy_units;
        my_tanks >= 4 || enemy_has_air || obs.economy.credits >= 1800.0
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

/// Minimum Chebyshev tile clearance from any `TerrainCell::Forest` tile (matches `rts-sim`).
pub const AI_BUILDING_FOREST_CLEARANCE_TILES: i32 = 4;

/// Minimum edge-to-edge Chebyshev gap (tiles) between same-team production buildings
/// (matches `rts-sim`'s `6.0`-tile keep-out plus `0.55`-tile rounding safety margin).
pub const AI_SAME_TEAM_BUILDING_KEEPOUT_TILES: f32 = 6.55;

/// Checks if a building footprint centered at `(cx, cz)` is clear of impassable terrain,
/// respects the `4`-tile forest clearance, respects the `6`-tile edge-to-edge same-team
/// production building keep-out, and maintains `other_spacing` clearance from other buildings.
///
/// Strictly uses only static terrain cells + FoW-visible buildings (no maphack!).
pub fn is_valid_build_site_with_spacing(
    obs: &BotObservation<'_>,
    kind: BuildingKind,
    cx: f32,
    cz: f32,
    other_spacing: f32,
) -> bool {
    let (fx, fz) = kind.footprint();
    let half_x = (fx as i32) / 2;
    let half_z = (fz as i32) / 2;
    let bx = cx.floor() as i32;
    let bz = cz.floor() as i32;
    let w = obs.map_width as i32;
    let h = obs.map_height as i32;

    // Match `TerrainGrid::can_place_building` bounds + check Open cells & river SDF
    let span_x = (fx as i32 - half_x - 1).max(half_x);
    let span_z = (fz as i32 - half_z - 1).max(half_z);
    let min_x = bx - half_x;
    let max_x = bx + span_x;
    let min_z = bz - half_z;
    let max_z = bz + span_z;

    if min_x < 5 || max_x >= w - 5 || min_z < 5 || max_z >= h - 5 {
        return false;
    }

    let sdf_ok = obs.terrain.river_sdf.len() == obs.terrain.cells.len();
    for iz in min_z..=max_z {
        for ix in min_x..=max_x {
            let ux = ix as u32;
            let uz = iz as u32;
            if obs.terrain.cell_at(ux, uz) != TerrainCell::Open {
                return false;
            }
            if sdf_ok && obs.terrain.river_sdf[obs.terrain.index(ux, uz)] < 0.75 {
                return false;
            }
        }
    }

    // 4-tile Chebyshev forest clearance around the entire footprint
    let f_min_x = (min_x - AI_BUILDING_FOREST_CLEARANCE_TILES).max(0);
    let f_max_x = (max_x + AI_BUILDING_FOREST_CLEARANCE_TILES).min(w - 1);
    let f_min_z = (min_z - AI_BUILDING_FOREST_CLEARANCE_TILES).max(0);
    let f_max_z = (max_z + AI_BUILDING_FOREST_CLEARANCE_TILES).min(h - 1);
    for iz in f_min_z..=f_max_z {
        for ix in f_min_x..=f_max_x {
            if obs.terrain.cell_at(ix as u32, iz as u32) == TerrainCell::Forest {
                return false;
            }
        }
    }

    // Check 6-tile edge-to-edge Chebyshev keep-out against same-team production buildings,
    // and normal egress clearance against enemy/civilian/OilDerrick structures.
    let hx_a = (fx as f32) * 0.5;
    let hz_a = (fz as f32) * 0.5;
    let my_rad = (fx.max(fz) as f32) * 0.5;

    let check_friendly = |list: &[ObservedBuilding]| -> bool {
        for b in list {
            if b.kind.is_production() {
                let hx_b = (b.footprint_x as f32) * 0.5;
                let hz_b = (b.footprint_z as f32) * 0.5;
                let gap_x = (b.x - cx).abs() - (hx_a + hx_b);
                let gap_z = (b.z - cz).abs() - (hz_a + hz_b);
                if gap_x.max(gap_z) < AI_SAME_TEAM_BUILDING_KEEPOUT_TILES {
                    return false;
                }
            } else {
                let b_rad = (b.footprint_x.max(b.footprint_z) as f32) * 0.5;
                let min_dist = my_rad + b_rad + other_spacing;
                let dx = b.x - cx;
                let dz = b.z - cz;
                if dx * dx + dz * dz < min_dist * min_dist {
                    return false;
                }
            }
        }
        true
    };

    let check_other = |list: &[ObservedBuilding]| -> bool {
        for b in list {
            let b_rad = (b.footprint_x.max(b.footprint_z) as f32) * 0.5;
            let min_dist = my_rad + b_rad + other_spacing;
            let dx = b.x - cx;
            let dz = b.z - cz;
            if dx * dx + dz * dz < min_dist * min_dist {
                return false;
            }
        }
        true
    };

    check_friendly(&obs.my_buildings)
        && check_friendly(&obs.ally_buildings)
        && check_other(&obs.enemy_buildings)
        && check_other(&obs.civilian_buildings)
        && check_other(&obs.oil_derricks)
}

/// Checks if a building footprint centered at `(cx, cz)` is legal under FoW-only vision
/// with default `2.5`-tile non-production egress spacing.
pub fn is_valid_build_site(
    obs: &BotObservation<'_>,
    kind: BuildingKind,
    cx: f32,
    cz: f32,
) -> bool {
    is_valid_build_site_with_spacing(obs, kind, cx, cz, 2.5)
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

    // Try expanding rings from 3 tiles out to ~99 tiles out (covers dense 8v8v8v8 / 16v16 base corners
    // under the 6-tile same-team keep-out + 4-tile forest clearance rules)
    for ring in 1..=30 {
        let radius = (ring as f32) * 3.3;
        let samples = (8 + ring * 2).min(32);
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
pub fn plan_production(
    obs: &BotObservation<'_>,
    focus: TechFocus,
    allow_heavy_production: bool,
    genome: &BotGenome,
    rally_target: (f32, f32),
    rallied_buildings: &mut Vec<u32>,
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
    let under_attack = obs.enemy_units.iter().any(|e| {
        obs.my_buildings.iter().any(|b| {
            let dx = e.x - b.x;
            let dz = e.z - b.z;
            dx * dx + dz * dz < ua_r2
        })
    });

    // Reserve credits for Factory/Helipad expansion once we have basic early defense
    let has_many_allies = obs.ally_units.len() + obs.ally_buildings.len() >= 3;
    let small_map = obs.map_width.min(obs.map_height) <= 210;
    let enemy_air_threat = obs
        .enemy_units
        .iter()
        .any(|e| e.kind == UnitKind::Helicopter);
    let saving_for_tech =
        if let Some((next_bldg, _)) = desired_next_building(obs, focus, allow_heavy_production, genome)
        {
            let min_inf_needed = if has_many_allies {
                // In large team games (4v4+/8v8v8v8/16v16), teammates share early Infantry
                // screening across 4-16 Barracks, so transition to Factory/Helipad after 2 Infantry
                // instead of endlessly re-spending credits on Infantry as frontline scouts trade.
                2
            } else if genome.strategy_version >= 3 {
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
            // Once already banked >= 600-700 cr toward T2 (or >= 350 cr in large teams), lock in
            // savings so losing 1 scout doesn't cause Barracks to blow the entire Factory/Helipad bank!
            let lock_thresh = if genome.strategy_version >= 3 {
                650.0
            } else if genome.strategy_version >= 2 && small_map {
                1050.0
            } else {
                700.0
            };
            let locked_in = (has_many_allies && budget >= 350.0 && eng_count >= 1)
                || (genome.strategy_version >= 1
                    && budget >= lock_thresh
                    && eng_count >= 1
                    && (genome.strategy_version < 2
                        || (genome.strategy_version >= 3 && inf_count >= 2)
                        || inf_count >= 3));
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
        attackers_near >= 3 || (attackers_near >= 1 && inf_count < 3) || enemy_air_threat
    } else {
        under_attack
    };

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
                    let desired_ratio = tank_count.div_ceil(2).max(1).min(target_helis);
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
                    let desired_ratio = (inf_count / 2).max(3).min(target_tanks);
                    tank_count < desired_ratio
                } else {
                    false
                };
                if tank_count < target_tanks
                    && remaining_cap >= UnitKind::Tank.supply_cost() as usize
                {
                    if avail >= cost {
                        out_cmds.push(PlayerCommand::QueueUnit {
                            player_id: obs.player_id,
                            building_id: b.id,
                            kind: UnitKind::Tank,
                        });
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

    // Reserve credits for idle Factory/Helipad so Barracks doesn't starve heavy production!
    let heavy_reserve = if genome.strategy_version >= 1 && allow_heavy_production {
        let min_inf_screen = if enemy_air_threat {
            if genome.strategy_version >= 3 { 7 } else { 5 }
        } else if genome.strategy_version >= 3 {
            // Keep a healthy 4-Infantry screen once we already have 2+ Tanks
            if tank_count >= 2 { 4 } else { 3 }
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
        // 2 well-protected Engineers per player give 1.7x solo / 3.1x team cooperative build & repair
        2
    } else if has_factory || has_helipad {
        genome.post_tech_eng_target
    } else {
        genome.pre_tech_eng_target
    };
    let max_inf = if !allow_heavy_production {
        4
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
        if eng_count < desired_engs
            && remaining_cap >= UnitKind::Engineer.supply_cost() as usize
            && budget >= UnitKind::Engineer.credit_cost() as f32
        {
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
        } else if inf_count < max_inf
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
