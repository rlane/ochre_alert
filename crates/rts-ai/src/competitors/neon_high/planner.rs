//! Adaptive macro economy planner, safe building placement, and FoW-only exploration selector
//! for Gemini Neon High (`neon-high`).

use rts_sim::vars::{defaults, DefaultStats};
use rts_sim::types::{BuildingKind, FowState, PlayerCommand, UnitKind};

use crate::apm::CommandPriority;
use crate::observe::BotObservation;
use super::genes::Params;
use super::state::{dist_sq, TacticalMemory};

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
/// Returns `Some((kind, credit_cost))` if the bot needs a structure.
pub fn desired_next_building(
    obs: &BotObservation<'_>,
    mem: &TacticalMemory,
    focus: TechFocus,
    allow_full_tech: bool,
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

    let is_2v2 = mem.is_2v2();
    let is_large_team = mem.is_large_team();

    // 1. Opening structure: every player opens Barracks first; large teams specialize T2 via focus.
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

    let my_tanks = obs
        .my_units
        .iter()
        .filter(|u| u.kind == UnitKind::Tank)
        .count()
        + mem.queued_count(UnitKind::Tank);
    let my_helis = obs
        .my_units
        .iter()
        .filter(|u| u.kind == UnitKind::Helicopter)
        .count()
        + mem.queued_count(UnitKind::Helicopter);

    // 2. First T2: Factory-first in 1v1 and 2v2 for superior tempo, siege, and crush defense.
    //    Round 10: Prioritize 2nd Factory BEFORE Helipad when enemy has NO air (doubles Tank
    //    throughput AND doubles 70 HP/s Tank repair dock bays!). Build Helipad immediately vs air,
    //    or after 2nd Factory on rich maps.
    let effective_focus = if is_large_team {
        focus
    } else {
        TechFocus::ArmorFirst
    };

    let early_air_support_2v2 = is_2v2 && !mem.is_lead_2v2_slot(obs);
    let large_map = obs.map_width.max(obs.map_height) >= 300;
    let rich_derricks = mem.intel.owned_derricks >= 2;
    let want_second_factory = factories == 1
        && ((!is_2v2 && rich_derricks && my_tanks >= 5 && obs.economy.credits >= 1650.0)
            || (is_2v2 && rich_derricks && my_tanks >= 5 && obs.economy.credits >= 1750.0)
            || (my_tanks >= 6 && obs.economy.credits >= 2000.0));
    let allow_second_t2 = if mem.saving_helipad_latch {
        true
    } else if mem.intel.enemy_has_air && my_tanks >= 2 {
        true
    } else if early_air_support_2v2 {
        factories >= 2 && rich_derricks && my_tanks >= 6 && obs.economy.credits >= 1750.0
    } else {
        (factories >= 2 && large_map && mem.intel.owned_derricks >= 3 && my_tanks >= 7 && obs.economy.credits >= 1650.0)
            || (factories >= 2 && rich_derricks && my_tanks >= 8 && obs.economy.credits >= 1950.0)
    };

    match effective_focus {
        TechFocus::ArmorFirst | TechFocus::Balanced => {
            if factories == 0 {
                return Some((BuildingKind::Factory, BuildingKind::Factory.credit_cost() as f32));
            }
            if helipads == 0 && mem.intel.enemy_has_air && allow_second_t2 {
                return Some((BuildingKind::Helipad, BuildingKind::Helipad.credit_cost() as f32));
            }
            if want_second_factory {
                return Some((BuildingKind::Factory, BuildingKind::Factory.credit_cost() as f32));
            }
            if helipads == 0 && allow_second_t2 {
                return Some((BuildingKind::Helipad, BuildingKind::Helipad.credit_cost() as f32));
            }
        }
        TechFocus::AirFirst => {
            if helipads == 0 {
                return Some((BuildingKind::Helipad, BuildingKind::Helipad.credit_cost() as f32));
            }
            if factories == 0 && (my_helis >= 2 || obs.economy.credits >= 1800.0) {
                return Some((BuildingKind::Factory, BuildingKind::Factory.credit_cost() as f32));
            }
        }
    }

    // 3. Mid/Late-game production scaling so surplus credits/scrap convert into army fast
    if factories < 2 && obs.economy.credits >= 2650.0 {
        return Some((BuildingKind::Factory, BuildingKind::Factory.credit_cost() as f32));
    }
    if helipads < 2 && my_helis >= 2 && obs.economy.credits >= 2900.0 {
        return Some((BuildingKind::Helipad, BuildingKind::Helipad.credit_cost() as f32));
    }
    if barracks < 2 && obs.economy.credits >= 2950.0 {
        return Some((BuildingKind::Barracks, BuildingKind::Barracks.credit_cost() as f32));
    }

    None
}

/// Checks if a building footprint centered at `(cx, cz)` is clear of impassable terrain,
/// riverbanks (`river_sdf < 0.75`), 4-tile forest clearance, 6-tile same-team production keep-out,
/// and FoW-visible buildings with default comfortable egress spacing.
pub fn is_valid_build_site(
    obs: &BotObservation<'_>,
    kind: BuildingKind,
    cx: f32,
    cz: f32,
) -> bool {
    let spacing = if matches!(kind, BuildingKind::Factory | BuildingKind::Helipad) {
        2.9
    } else {
        2.5
    };
    crate::planner::is_valid_build_site_with_spacing(obs, kind, cx, cz, spacing)
}

/// Deterministic spiral search for a valid build site near `(anchor_x, anchor_z)`.
/// - Pass 1: prefers comfortable egress spacing (`2.9`/`2.5`) and avoids placing T2 right beside
///   non-friendly civilian buildings (UrbanDesert garrison ambush prevention).
/// - Pass 2+: progressively relaxes non-production spacing (`1.5 -> 0.5 -> 0.0`) and falls back to
///   searching around `fallback_anchor` (typically the builder Engineer's position) and finally a
///   coarse map scan so building production NEVER stalls on crowded maps (`AlpineVillage`/`UrbanDesert`).
pub fn find_build_site(
    obs: &BotObservation<'_>,
    mem: &TacticalMemory,
    kind: BuildingKind,
    anchor_x: f32,
    anchor_z: f32,
    player_id: u8,
    attempt_offset: u32,
) -> Option<(f32, f32)> {
    find_build_site_with_fallback(
        obs,
        mem,
        kind,
        anchor_x,
        anchor_z,
        None,
        player_id,
        attempt_offset,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn find_build_site_with_fallback(
    obs: &BotObservation<'_>,
    mem: &TacticalMemory,
    kind: BuildingKind,
    anchor_x: f32,
    anchor_z: f32,
    fallback_anchor: Option<(f32, f32)>,
    player_id: u8,
    attempt_offset: u32,
) -> Option<(f32, f32)> {
    let is_opening_barracks = kind == BuildingKind::Barracks && obs.my_buildings.is_empty();
    let nearest_ally_eng = if is_opening_barracks {
        obs.ally_units
            .iter()
            .filter(|u| u.kind == UnitKind::Engineer)
            .min_by(|a, b| {
                dist_sq(anchor_x, anchor_z, a.x, a.z)
                    .total_cmp(&dist_sq(anchor_x, anchor_z, b.x, b.z))
            })
            .map(|u| (u.x, u.z))
    } else {
        None
    };

    // Round 9 2v2 Zero-Collision Placement:
    // - Opening Barracks: bias away from teammate starting Engineer AND enforce 11.5t clearance
    //   so BOTH teammates start Barracks on tick 1 without colliding on the 6-tile keep-out!
    // - T2 Factory/Helipad: split lead vs wing slot ±0.55 rad around rear vector so teammates
    //   never pre-stage onto the same site!
    let base_angle = if matches!(kind, BuildingKind::Factory | BuildingKind::Helipad) {
        let away_ang = (anchor_z - obs.map_height as f32 * 0.5)
            .atan2(anchor_x - obs.map_width as f32 * 0.5);
        let slot_bias = if mem.is_2v2() {
            if mem.is_lead_2v2_slot(obs) { -0.55 } else { 0.55 }
        } else {
            0.0
        };
        away_ang + slot_bias + ((attempt_offset as f32) * 0.75)
    } else if let Some((ax, az)) = nearest_ally_eng {
        (anchor_z - az).atan2(anchor_x - ax) + ((attempt_offset as f32) * 0.85)
    } else {
        ((player_id as f32) * 1.618 + (attempt_offset as f32) * 0.93) % std::f32::consts::TAU
    };

    let clear_of_ally_eng = |cx: f32, cz: f32| -> bool {
        if !is_opening_barracks {
            return true;
        }
        obs.ally_units
            .iter()
            .filter(|u| u.kind == UnitKind::Engineer)
            .all(|u| dist_sq(cx, cz, u.x, u.z) >= 11.5 * 11.5)
    };

    // Avoid placing T2 right next to a contested or large non-friendly civilian building in Pass 1.
    let safe_from_civ_ambush = |cx: f32, cz: f32| -> bool {
        if kind == BuildingKind::Barracks {
            return true;
        }
        !obs.civilian_buildings.iter().any(|c| {
            if c.team == obs.team_id {
                return false;
            }
            let civ_rad = (c.footprint_x.max(c.footprint_z) as f32) * 0.5;
            let keep = if mem.contested_civ_buildings.contains_key(&c.id) {
                22.0 + civ_rad
            } else {
                13.5 + civ_rad
            };
            dist_sq(cx, cz, c.x, c.z) < keep * keep
        })
    };

    // Round 10 (`ca370cd`): Exact footprint snapping — 5x5 Factory uses half-tile centers (`x.5`),
    // while 4x4 Barracks & Helipad use whole-tile centers (`x.0`) so footprints never bloat +1 tile!
    let snap_center = |v: f32| -> f32 {
        if kind == BuildingKind::Factory {
            v.floor() + 0.5
        } else {
            v.round()
        }
    };

    let default_spacing = if matches!(kind, BuildingKind::Factory | BuildingKind::Helipad) {
        2.9
    } else {
        2.5
    };

    if is_opening_barracks && attempt_offset == 0 {
        // Immediate build-in-place check within Engineer's 5.2-tile build reach!
        for radius in [2.6_f32, 3.8_f32] {
            for s in 0..8 {
                let signed_step = if s == 0 {
                    0.0
                } else if s % 2 == 1 {
                    ((s + 1) / 2) as f32
                } else {
                    -((s / 2) as f32)
                };
                let ang = base_angle + signed_step * (std::f32::consts::TAU / 8.0);
                let cx = snap_center(anchor_x + ang.cos() * radius);
                let cz = snap_center(anchor_z + ang.sin() * radius);
                if clear_of_ally_eng(cx, cz)
                    && crate::planner::is_valid_build_site_with_spacing(
                        obs,
                        kind,
                        cx,
                        cz,
                        default_spacing,
                    )
                {
                    return Some((cx, cz));
                }
            }
        }
    }

    let search_rings = |ax: f32,
                        az: f32,
                        max_rings: usize,
                        step: f32,
                        spacing: f32,
                        avoid_civ: bool,
                        check_ally: bool|
     -> Option<(f32, f32)> {
        for ring in 1..=max_rings {
            let radius = (ring as f32) * step;
            let samples = (8 + ring * 2).min(36);
            for s in 0..samples {
                let signed_step = if s == 0 {
                    0.0
                } else if s % 2 == 1 {
                    ((s + 1) / 2) as f32
                } else {
                    -((s / 2) as f32)
                };
                let ang = base_angle + signed_step * (std::f32::consts::TAU / (samples as f32));
                let cx = snap_center(ax + ang.cos() * radius);
                let cz = snap_center(az + ang.sin() * radius);
                if (ring > 4 || !check_ally || clear_of_ally_eng(cx, cz))
                    && (!avoid_civ || safe_from_civ_ambush(cx, cz))
                    && crate::planner::is_valid_build_site_with_spacing(obs, kind, cx, cz, spacing)
                {
                    return Some((cx, cz));
                }
            }
        }
        None
    };

    // Pass 1: Preferred spacing & civilian-ambush clearance near anchor
    if let Some(pos) = search_rings(anchor_x, anchor_z, 18, 3.2, default_spacing, true, true) {
        return Some(pos);
    }
    // Pass 2: Standard spacing near anchor without civilian-ambush restriction
    if let Some(pos) = search_rings(anchor_x, anchor_z, 24, 3.4, default_spacing, false, true) {
        return Some(pos);
    }
    // Pass 3: Tighter non-production spacing on crowded AlpineVillage / UrbanDesert maps
    for spacing in [1.4_f32, 0.5, 0.0] {
        if let Some(pos) = search_rings(anchor_x, anchor_z, 26, 3.0, spacing, false, false) {
            return Some(pos);
        }
    }
    // Pass 4: Fallback search around builder Engineer's position (never stall on crowded maps!)
    if let Some((ex, ez)) = fallback_anchor {
        for spacing in [1.8_f32, 0.5, 0.0] {
            if let Some(pos) = search_rings(ex, ez, 24, 3.0, spacing, false, false) {
                return Some(pos);
            }
        }
    }
    // Pass 5: Last-resort coarse grid scan across the entire map closest to anchor
    let mut best: Option<(f32, f32, f32)> = None;
    let w = obs.map_width as i32;
    let h = obs.map_height as i32;
    for iz in (8..h - 8).step_by(6) {
        for ix in (8..w - 8).step_by(6) {
            let cx = snap_center(ix as f32);
            let cz = snap_center(iz as f32);
            if crate::planner::is_valid_build_site_with_spacing(obs, kind, cx, cz, 0.0) {
                let d2 = dist_sq(anchor_x, anchor_z, cx, cz);
                if best.is_none_or(|b| d2 < b.0) {
                    best = Some((d2, cx, cz));
                }
            }
        }
    }
    best.map(|(_, x, z)| (x, z))
}

/// Emits prioritized unit production (`QueueUnit`) and initial rally points (`SetRally`).
///
/// Uses shadow queue tracking from `TacticalMemory` so we NEVER over-train Engineers or blow
/// tech savings on redundant queues!
pub fn plan_production(
    obs: &BotObservation<'_>,
    mem: &TacticalMemory,
    params: &Params,
    focus: TechFocus,
    allow_heavy_production: bool,
    rally_target: (f32, f32),
    out_cmds: &mut Vec<(CommandPriority, PlayerCommand)>,
) {
    let mut eng_count = mem.queued_count(UnitKind::Engineer);
    let mut inf_count = mem.queued_count(UnitKind::Infantry);
    let mut tank_count = mem.queued_count(UnitKind::Tank);
    let mut heli_count = mem.queued_count(UnitKind::Helicopter);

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

    // 1. Set rally point once per newly completed production building
    for b in &obs.my_buildings {
        if !b.is_complete() || !b.kind.is_production() {
            continue;
        }
        if !mem.rallied_buildings.contains(&b.id) {
            let dx = rally_target.0 - b.x;
            let dz = rally_target.1 - b.z;
            let dist = (dx * dx + dz * dz).sqrt().max(1.0);
            let rx = (b.x + (dx / dist) * 8.5).clamp(5.0, obs.map_width as f32 - 5.0);
            let rz = (b.z + (dz / dist) * 8.5).clamp(5.0, obs.map_height as f32 - 5.0);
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

    let mut budget = obs.economy.credits;
    let has_factory = obs
        .my_buildings
        .iter()
        .any(|b| b.kind == BuildingKind::Factory && b.is_complete());
    let has_helipad = obs
        .my_buildings
        .iter()
        .any(|b| b.kind == BuildingKind::Helipad && b.is_complete());
    let small_map = obs.map_width.min(obs.map_height) <= 210;

    // 2. Smart Tech Savings Reservation:
    //    Save cleanly for Factory (or Helipad once eligible) without ever letting an early
    //    Infantry rush trick us into spending 6,000 cr on unfortified Infantry!
    let next_bldg_opt = desired_next_building(obs, mem, focus, allow_heavy_production);

    // Check if enemy combat units (or a hidden garrison firing on our base!) are directly camping
    // any of our production buildings (< 17.5t) so we NEVER burn 1,500 cr feeding 60-HP Engineers
    // one-by-one into rifle fire while an incomplete Factory stalls!
    let enemy_camping_barracks = obs.my_buildings.iter().any(|b| {
        let close_enemies = obs
            .enemy_units
            .iter()
            .filter(|e| e.kind != UnitKind::Engineer && dist_sq(e.x, e.z, b.x, b.z) < 17.5 * 17.5)
            .count();
        let bldg_hit_unbuilt = !b.is_complete()
            && mem
                .bldg_under_fire_until
                .get(&b.id)
                .is_some_and(|&until| obs.tick < until);
        (b.kind == BuildingKind::Barracks && close_enemies >= 2)
            || (!b.is_complete() && close_enemies >= 1)
            || bldg_hit_unbuilt
    });

    // Dynamic minimum defensive Infantry required to safely hold while banking for Factory:
    // Against an early all-in Infantry rush (12-18 Infantry before Factory), break Factory lock
    // and mass 10-13 Fortified/Forest/Garrisoned defenders, then IMMEDIATELY re-lock Factory once
    // `rush_repelled` latches so we beat the rusher to Tanks by 60-90s!
    // Two-Stage Proportional Anti-Rush Defense:
    // - Stage 1 (`enemy_inf_rush` staging, NOT crossing midfield): build a lean 8-9 fortified
    //   Barracks wall (trips opus_med's pre-launch abort for ~400 cr while keeping Oil Derricks!).
    // - Stage 2 (`enemy_rush_advancing`): escalate to 12-16 defenders + 3rd repair Engineer!
    // - Round 8 safety: only trigger `observer_blind` if BOTH observers died blind (strong rush
    //   signal -> 10 fortified defenders on 192/256, 8 on 320!) OR after t=105s (135s on 320x320
    //   since crossing a 320x320 river map takes ~95s!) — eliminates false-alarm Infantry spend
    //   against macro rivals while crushing surprise 27-Inf rushes!
    let large_map_macro = obs.map_width.max(obs.map_height) >= 300;
    let is_2v2_macro = mem.is_2v2();
    let ts_macro = mem.team_size().max(1);
    let both_lost_tick = if large_map_macro { 2200 } else { 1500 };
    let blind_tick = if large_map_macro { 2700 } else { 2100 };
    let both_observers_lost_blind = !has_factory
        && obs.tick >= both_lost_tick
        && obs.tick < 3600
        && mem.perimeter_obs_dispatches >= 2
        && mem.perimeter_obs_1.is_none()
        && mem.remembered_enemy_buildings.is_empty()
        && !mem.intel.enemy_inf_rush;
    let observer_blind = !has_factory
        && obs.tick >= blind_tick
        && obs.tick < 3600
        && mem.perimeter_obs_1.is_none()
        && mem.remembered_enemy_buildings.is_empty()
        && !mem.intel.enemy_inf_rush;
    // Round 10: Keep pre-Factory blind guard lean (`3-5` Inf, never `7` without spotting an actual
    // Infantry rush!) — fixes the 25s 192x192 Factory deficit vs macro rivals (`carbon_med`), while
    // `active_inf_rush` / `advancing_inf_rush` still break Factory lock immediately vs real rushes!
    let base_min_inf = if is_2v2_macro {
        if both_observers_lost_blind {
            4
        } else {
            3
        }
    } else if both_observers_lost_blind {
        if large_map_macro { 4 } else { 5 }
    } else if observer_blind {
        if large_map_macro { 3 } else { 4 }
    } else {
        3
    };
    let advancing_inf_rush = !has_factory
        && (mem.intel.enemy_rush_advancing || mem.intel.enemy_inf_near_base >= 4 * ts_macro);
    let active_inf_rush = !has_factory
        && !mem.intel.rush_repelled
        && (mem.intel.enemy_inf_rush || advancing_inf_rush);
    let peak_inf_threat = mem
        .intel
        .enemy_inf_peak
        .max(mem.intel.enemy_inf_near_base)
        .div_ceil(ts_macro);
    let dynamic_def_inf = if mem.intel.enemy_air_near_base > 0 || mem.intel.enemy_has_air {
        base_min_inf.max(if is_2v2_macro { 5 } else { 6 })
    } else if advancing_inf_rush {
        // Round 6/9: Hold fortified defenders vs Inf all-ins (scaled per player in 2v2!)
        if is_2v2_macro {
            ((peak_inf_threat * 2 / 3) + 3).clamp(8, 12)
        } else {
            ((peak_inf_threat * 2 / 3) + 4).clamp(11, 15)
        }
    } else if active_inf_rush {
        // Scale proactively when perimeter observer spots Infantry massing before launch!
        if peak_inf_threat >= 10 {
            if is_2v2_macro {
                ((peak_inf_threat * 2 / 3) + 1).clamp(7, 10)
            } else {
                ((peak_inf_threat * 2 / 3) + 2).clamp(10, 13)
            }
        } else if is_2v2_macro {
            6
        } else if small_map {
            9
        } else {
            8
        }
    } else if !has_factory && mem.intel.enemy_inf_rush {
        // Post-repel Factory transition: keep lean wall while banking cleanly for Factory!
        if is_2v2_macro { 6 } else { 8 }
    } else if mem.intel.enemy_inf_near_base >= 2 * ts_macro {
        base_min_inf.max(5)
    } else if mem.intel.enemy_tanks_near_base > 0 && !has_factory {
        6
    } else {
        base_min_inf
    };

    // Round 11: Every new map has 2-5 natural Derricks on our half (even 192x192 has 2-3!).
    // Unlock Engineer #3 early in 1v1 so 2 capture Derricks in parallel while 1 builds/assists
    // Factory (16.5s faster Factory!), and allow a 4th Engineer mid/late for scrap + extra Derricks!
    let opening_armor_done = tank_count >= 2 || mem.seen_own_tank_ids.len() >= 2;
    let early_macro_3rd_eng = !is_2v2_macro
        && !has_factory
        && !active_inf_rush
        && !mem.intel.own_under_attack
        && inf_count >= 2
        && budget < 1150.0;
    let want_third_eng = has_factory
        && opening_armor_done
        && (budget >= 200.0 || !mem.remembered_scrap.is_empty() || mem.intel.has_unowned_derrick);
    let desired_engs = if !allow_heavy_production {
        1
    } else if enemy_camping_barracks && inf_count < 4 {
        // Clear close campers with Infantry first instead of feeding Engineers!
        0
    } else if enemy_camping_barracks {
        1
    } else if want_third_eng
        || early_macro_3rd_eng
        || (advancing_inf_rush && inf_count >= 10 && !enemy_camping_barracks && budget < 1450.0)
        || (mem.intel.own_bldg_taking_heavy_dmg && !enemy_camping_barracks)
    {
        3
    } else {
        2
    };

    let saving_for_tech = if let Some((next_bldg, cost)) = next_bldg_opt {
        if next_bldg == BuildingKind::Barracks {
            0.0
        } else if next_bldg == BuildingKind::Helipad {
            // Round 8: NEVER starve core Infantry screen (< 4 Inf) when saving for Helipad!
            if !mem.intel.own_under_attack
                && inf_count >= 4
                && (mem.saving_helipad_latch || (inf_count >= dynamic_def_inf && eng_count >= 1))
            {
                cost
            } else {
                0.0
            }
        } else if has_factory {
            // Round 8: 2nd Factory is strictly surplus-driven; NEVER freeze core Infantry (< 5 Inf)!
            if !mem.intel.own_under_attack && inf_count >= 5 && eng_count >= 1 {
                cost
            } else {
                0.0
            }
        } else {
            let have_defense =
                inf_count >= dynamic_def_inf && (eng_count >= 2 || enemy_camping_barracks);
            let critical_danger = obs
                .my_buildings
                .iter()
                .any(|b| b.is_complete() && b.hp < b.max_hp * 0.48)
                && inf_count < 11;
            // Round 8 Anti-Camp Escape: if >=8 enemy Infantry are camping our Barracks while we
            // only have <=5 Infantry and already float >=$1,650 (with healthy Barracks > 48% HP),
            // STOP trickle-feeding 80-cr Infantry 1-by-1 into 16 rifles and lock Factory immediately!
            let barracks_healthy_enough = obs
                .my_buildings
                .iter()
                .any(|b| b.kind == BuildingKind::Barracks && b.is_complete() && b.hp > b.max_hp * 0.48);
            let escape_camp_to_factory = advancing_inf_rush
                && mem.intel.enemy_inf_near_base >= 8
                && inf_count <= 5
                && eng_count >= 1
                && budget >= (cost - 550.0)
                && barracks_healthy_enough;
            // Two-Phase Anti-Rush Factory Transition:
            // - Phase 1: Build the full 11-14 fortified wall FIRST (never die with 2000 cr & 8 Inf!).
            // - Phase 2: Once >= 12 Inf are alive (or escape_camp_to_factory) and credits >= 1500,
            //   lock Factory savings so Tanks beat the rusher by 30-80s!
            let close_lock = if escape_camp_to_factory {
                true
            } else if advancing_inf_rush {
                budget >= (cost - 700.0)
                    && eng_count >= 1
                    && inf_count >= 12
                    && mem.intel.enemy_inf_near_base < 12
                    && !critical_danger
            } else if active_inf_rush {
                budget >= (cost - 650.0)
                    && eng_count >= 1
                    && inf_count >= dynamic_def_inf.min(11)
                    && !critical_danger
            } else {
                budget >= (cost - 550.0) && eng_count >= 1 && inf_count >= 2 && !critical_danger
            };
            let min_mid_inf = if mem.intel.enemy_inf_rush {
                if is_2v2_macro { 6 } else { 8 }
            } else if both_observers_lost_blind || observer_blind {
                base_min_inf
            } else {
                2
            };
            let mid_lock = !active_inf_rush
                && budget >= 850.0
                && eng_count >= 2
                && inf_count >= min_mid_inf
                && mem.intel.enemy_total_near_base < 3 * ts_macro
                && !critical_danger;

            if have_defense || close_lock || mid_lock {
                cost
            } else {
                0.0
            }
        }
    } else {
        0.0
    };

    let artillery_reserve = if has_factory
        && mem.artillery_reserve_start_tick.is_some()
        && obs.economy.artillery_cooldown_sec <= 0.0
        && !mem.intel.own_under_attack
    {
        defaults().artillery.cost
    } else {
        0.0
    };
    let mut avail = (budget - saving_for_tech.max(artillery_reserve)).max(0.0);
    let mut remaining_cap = unit_cap.saturating_sub(effective_units);

    // Round 10: Keep Factory/Helipad queue depth 2 (proven +6.8 Tanks/game in 2v2!) while
    // `artillery_reserve` cleanly gates `avail` whenever late-game Artillery is ready to save!
    let heavy_max_queue = if !allow_heavy_production { 1 } else { 2 };
    let barracks_max_queue = if !allow_heavy_production {
        1
    } else if budget >= 850.0 || active_inf_rush || mem.intel.own_under_attack {
        2
    } else {
        1
    };

    let enemy_air_only = mem.intel.enemy_has_air && !mem.intel.enemy_has_armor;
    let target_tanks = if !allow_heavy_production {
        2
    } else if enemy_air_only {
        // Against pure Helicopters, cap Tanks at 3-4 so we don't feed helpless 400-cr Tanks
        // and instead overwhelm them with AA Infantry + own Helicopters!
        if has_helipad { 3 } else { 4 }
    } else if mem.intel.enemy_has_air && has_helipad {
        ((unit_cap as f32 * 0.42 / UnitKind::Tank.supply_cost() as f32).round() as usize)
            .clamp(4, 24)
    } else {
        ((unit_cap as f32 * 0.54 / UnitKind::Tank.supply_cost() as f32).round() as usize)
            .clamp(6, 28)
    };
    let target_helis = if !allow_heavy_production {
        1
    } else if enemy_air_only {
        ((unit_cap as f32 * 0.30 / UnitKind::Helicopter.supply_cost() as f32).round() as usize)
            .clamp(4, 16)
    } else if mem.intel.enemy_has_air || mem.intel.enemy_has_armor {
        ((unit_cap as f32 * 0.24 / UnitKind::Helicopter.supply_cost() as f32).round() as usize)
            .clamp(3, 14)
    } else {
        ((unit_cap as f32 * 0.18 / UnitKind::Helicopter.supply_cost() as f32).round() as usize)
            .clamp(2, 10)
    };

    let mut need_reserve_tank = false;
    let mut need_partial_tank_reserve = false;
    let mut need_reserve_heli = false;

    // 4a. Priority 1A: Helipad produces Helicopters FIRST when under desired ratio so Factory
    //     (400 cr) doesn't continuously drain credits before Helipad can afford 650 cr!
    let mut reserve_for_heli_before_tank = 0.0_f32;
    for b in &obs.my_buildings {
        if remaining_cap < UnitKind::Helicopter.supply_cost() as usize
            || !b.is_complete()
            || b.queue_len >= heavy_max_queue
        {
            continue;
        }
        if b.kind == BuildingKind::Helipad && heli_count < target_helis {
            let cost = UnitKind::Helicopter.credit_cost() as f32;
            let desired_helis_now = if mem.intel.enemy_has_air || !has_factory {
                target_helis
            } else {
                // Maintain 1 Helicopter per 2 Tanks (at least 2 Helis once Helipad is built!)
                ((tank_count + 1) / 2).max(2).min(target_helis)
            };
            if heli_count < desired_helis_now {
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
                } else if b.queue_len == 0 && saving_for_tech <= 0.0 {
                    need_reserve_heli = true;
                    // Hold credits for Helipad over Factory once we already have 5+ Tanks or vs Air
                    if tank_count >= 5 || mem.intel.enemy_has_air {
                        reserve_for_heli_before_tank = cost;
                    }
                }
            }
        }
    }

    // 4b. Priority 1B: Factory produces Tanks (respecting Helipad reserve when Helipad needs to spawn!)
    let mut tank_avail = (avail - reserve_for_heli_before_tank).max(0.0);
    for b in &obs.my_buildings {
        if remaining_cap < UnitKind::Tank.supply_cost() as usize
            || !b.is_complete()
            || b.queue_len >= heavy_max_queue
        {
            continue;
        }
        if b.kind == BuildingKind::Factory && tank_count < target_tanks {
            let cost = UnitKind::Tank.credit_cost() as f32;
            // Non-blocking 2nd-Factory exemption: NEVER let distant 2nd-Factory savings idle Factory #1,
            // EXCEPT when an Engineer has an active pending_build, Artillery is reserving, or Helipad is latched!
            let idle_exempt = has_factory
                && b.queue_len == 0
                && mem.pending_build.is_none()
                && !mem.saving_helipad_latch
                && artillery_reserve <= 0.0
                && reserve_for_heli_before_tank <= 0.0
                && saving_for_tech > 0.0
                && budget >= cost
                && budget + 520.0 < saving_for_tech;
            if tank_avail >= cost || idle_exempt {
                out_cmds.push((
                    CommandPriority::MacroProduction,
                    PlayerCommand::QueueUnit {
                        player_id: obs.player_id,
                        building_id: b.id,
                        kind: UnitKind::Tank,
                    },
                ));
                tank_avail = (tank_avail - cost).max(0.0);
                avail = (avail - cost).max(0.0);
                budget -= cost;
                tank_count += 1;
                remaining_cap -= UnitKind::Tank.supply_cost() as usize;
            } else if b.queue_len == 0 && saving_for_tech <= 0.0 && reserve_for_heli_before_tank <= 0.0 {
                need_reserve_tank = true;
            } else if b.queue_len == 1 && saving_for_tech <= 0.0 && reserve_for_heli_before_tank <= 0.0 {
                need_partial_tank_reserve = true;
            }
        }
    }

    // 5. Heavy reserve: PROTECT CONTINUOUS FACTORY TANK UPTIME while keeping a reliable Infantry
    //    spotting/anti-fortify screen alive!
    //    Round 10 Root Fix: Reserve `$360` whenever a Factory only has `queue_len == 1` (was `$100`),
    //    and cap `max_inf` sensibly post-Factory so Barracks NEVER burns thousands of Tank credits
    //    massing 15-20 Infantry (`Q=175` -> ~`75`, matching `carbon_med`'s 10-Tank midgame timing!).
    let heavy_inf_opp = mem.intel.enemy_inf_peak >= 12 * ts_macro;
    let base_screen: usize = params.min_inf_screen;
    let min_inf_screen = if enemy_air_only {
        if is_2v2_macro { 7 } else { 10 }
    } else if mem.intel.enemy_has_air || mem.intel.enemy_air_near_base > 0 {
        if is_2v2_macro { 5 } else { 7 }
    } else if has_factory && tank_count >= 3 {
        if heavy_inf_opp {
            base_screen + 2
        } else {
            base_screen
        }
    } else if has_factory {
        if heavy_inf_opp {
            base_screen + 1
        } else {
            base_screen.saturating_sub(1).max(3)
        }
    } else {
        dynamic_def_inf
    };

    // Round 11: ALWAYS reserve $360 whenever Factory has queue_len == 1 (once min_inf_screen is met)
    // so Barracks NEVER steals Tank credits — extra Infantry up to `infantry_cap` are trained
    // purely from genuine surplus credits after Factory's queue is full!
    let heavy_reserve = if allow_heavy_production && inf_count >= min_inf_screen {
        if need_reserve_tank {
            UnitKind::Tank.credit_cost() as f32
        } else if need_reserve_heli {
            UnitKind::Helicopter.credit_cost() as f32
        } else if need_partial_tank_reserve {
            360.0
        } else {
            0.0
        }
    } else {
        0.0
    };

    // Round 8/10: Never let saving_for_tech (Helipad/2nd Factory) or Artillery reserve starve our
    // core spotting screen once Factory is live!
    let spotter_floor = if is_2v2_macro { 3 } else { 4 };
    let emergency_spotter_inf = has_factory
        && inf_count < spotter_floor
        && mem.pending_build.is_none()
        && artillery_reserve <= 0.0
        && budget >= UnitKind::Infantry.credit_cost() as f32;
    let mut inf_avail = if emergency_spotter_inf {
        (budget - heavy_reserve).max(UnitKind::Infantry.credit_cost() as f32)
    } else {
        (avail - heavy_reserve).max(0.0)
    };

    // 6. Priority 2: Barracks produces exact needed Engineers and Infantry screen
    let inf_cap_param: usize = params.infantry_cap;
    let max_inf = if !allow_heavy_production {
        4
    } else if enemy_air_only {
        ((unit_cap as f32 * 0.32).round() as usize).clamp(min_inf_screen + 2, 18)
    } else if has_factory || has_helipad {
        if heavy_inf_opp {
            (inf_cap_param + 4).max(min_inf_screen + 3)
        } else {
            inf_cap_param.max(min_inf_screen + 2)
        }
    } else {
        dynamic_def_inf
    };

    for b in &obs.my_buildings {
        if remaining_cap == 0
            || !b.is_complete()
            || b.kind != BuildingKind::Barracks
            || b.queue_len >= barracks_max_queue
        {
            continue;
        }
        // Train 1st Infantry BEFORE 2nd Engineer so our hilltop Oil Derrick scout departs at t=28s
        // (6s earlier!), while Engineer #2 still pops at t=34s!
        // Round 9: Core Engineers #1-#2 draw from `budget`, while optional Engineer #3 respects
        // `heavy_reserve` (`inf_avail`) so replacing a forward medic NEVER starves a $400 Tank!
        let want_scout_inf_first = !has_factory && inf_count == 0 && eng_count >= 1;
        let eng_pool = if eng_count >= 2 && has_factory && !mem.intel.own_bldg_taking_heavy_dmg {
            inf_avail
        } else {
            budget
        };
        if !want_scout_inf_first
            && eng_count < desired_engs
            && remaining_cap >= UnitKind::Engineer.supply_cost() as usize
            && eng_pool >= UnitKind::Engineer.credit_cost() as f32
        {
            let cost = UnitKind::Engineer.credit_cost() as f32;
            out_cmds.push((
                CommandPriority::MacroProduction,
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

/// Picks the highest-value FoW-only exploration / attack sector when no enemies are visible.
pub fn pick_exploration_target(
    obs: &BotObservation<'_>,
    home_x: f32,
    home_z: f32,
    remembered_enemy_sites: &[(f32, f32)],
    scout_phase: u32,
    for_air: bool,
) -> (f32, f32) {
    // 1. Go finish remembered enemy production buildings first!
    if !remembered_enemy_sites.is_empty() {
        let idx = (scout_phase as usize) % remembered_enemy_sites.len();
        return remembered_enemy_sites[idx];
    }

    let w = obs.map_width as f32;
    let h = obs.map_height as f32;

    // 2. Always prioritize the mirrored opposite corner on symmetric maps until it is live-cleared
    //    (not just scout_phase == 0, which previously expired at t=21s and wandered to random corners!).
    let opp_x = (w - home_x).clamp(18.0, w - 18.0);
    let opp_z = (h - home_z).clamp(18.0, h - 18.0);
    let opp_fow = obs.fow_at(opp_x, opp_z);
    if opp_fow == FowState::Unexplored || (scout_phase % 3 == 0 && opp_fow != FowState::Visible) {
        if for_air {
            return (opp_x, opp_z);
        }
        return obs.find_nearest_fair_passable(UnitKind::Tank, opp_x, opp_z, 12);
    }

    // 3. Scan coarse 6x6 grid preferring farthest Unexplored, then Shroud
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
