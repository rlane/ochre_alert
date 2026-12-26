//! Engineer micro: instant Barracks, fast multi-Derrick capture, multi-Engineer Factory rush,
//! aggressive post-battle scrap reclamation, field Tank repair, and surgical Derrick steals!

use std::collections::BTreeSet;

use rts_sim::types::{BuildingKind, PlayerCommand, UnitKind, NEUTRAL_ID};

use crate::apm::CommandPriority;
use crate::observe::{BotObservation, ObservedUnit};

use super::genes::Params;
use super::geom::{axis_progress, dist, dist_sq, lerp_pt, step_toward, tank_centroid};
use super::macro_plan::{choose_home_build_site, desired_building, CmdList};
use super::state::Memory;

pub fn micro_engineers(
    obs: &BotObservation<'_>,
    mem: &mut Memory,
    _params: &Params,
    cmds: &mut CmdList,
) {
    let tick = obs.tick;
    let pid = obs.player_id;

    let engineers: Vec<&ObservedUnit> = obs
        .my_units
        .iter()
        .filter(|u| u.kind == UnitKind::Engineer && !u.is_docked() && !u.is_garrisoned())
        .collect();
    if engineers.is_empty() {
        return;
    }

    // 1. Enable auto_repair + auto_reclaim on any Engineer that doesn't have it yet (1 batched cmd!).
    let need_auto: Vec<u32> = engineers
        .iter()
        .filter(|e| !e.auto_mode_enabled && mem.can_order(e.id, tick, 40))
        .map(|e| e.id)
        .collect();
    if !need_auto.is_empty() {
        mem.mark_ordered(&need_auto, tick);
        cmds.push((
            CommandPriority::Housekeeping,
            PlayerCommand::EngineerAutoMode {
                player_id: pid,
                engineer_ids: need_auto,
                auto_repair: true,
                auto_reclaim: true,
                reclaim_center_x: obs.map_width as f32 * 0.5,
                reclaim_center_z: obs.map_height as f32 * 0.5,
                reclaim_radius: obs.map_width.max(obs.map_height) as f32,
            },
        ));
    }

    let mut assigned: BTreeSet<u32> = BTreeSet::new();
    evade_engineer_threats(obs, mem, &engineers, &mut assigned, cmds);
    assist_and_build_structures(obs, mem, &engineers, &mut assigned, cmds);
    repair_and_raid_derrick(obs, mem, &engineers, &mut assigned, cmds);

    let has_factory = obs
        .my_buildings
        .iter()
        .any(|b| b.kind == BuildingKind::Factory && b.is_complete());
    collect_safe_scrap(obs, mem, &engineers, has_factory, &mut assigned, cmds);
    assign_derrick_captures(obs, mem, &engineers, has_factory, &mut assigned, cmds);
    stage_frontline_engineers(obs, mem, &engineers, has_factory, &assigned, cmds);
}

/// Evades nearby enemy combat units to keep Engineers alive.
fn evade_engineer_threats(
    obs: &BotObservation<'_>,
    mem: &mut Memory,
    engineers: &[&ObservedUnit],
    assigned: &mut BTreeSet<u32>,
    cmds: &mut CmdList,
) {
    let tick = obs.tick;
    let pid = obs.player_id;
    let home = mem.home_pt(obs);
    for e in engineers {
        if let Some(threat) = closest_engineer_threat(obs, e) {
            if mem.can_order(e.id, tick, 14) {
                let away = step_toward((threat.x, threat.z), (e.x, e.z), dist(threat.x, threat.z, e.x, e.z) + 22.0);
                let safe = obs.find_nearest_fair_passable(
                    UnitKind::Engineer,
                    (away.0 * 0.65 + home.0 * 0.35).clamp(6.0, obs.map_width as f32 - 6.0),
                    (away.1 * 0.65 + home.1 * 0.35).clamp(6.0, obs.map_height as f32 - 6.0),
                    8,
                );
                mem.eng_derrick_target.remove(&e.id);
                mem.mark_ordered(&[e.id], tick);
                cmds.push((
                    CommandPriority::CriticalSurvival,
                    PlayerCommand::Move {
                        player_id: pid,
                        unit_ids: vec![e.id],
                        x: safe.0,
                        z: safe.1,
                        shift_queue: false,
                    },
                ));
            }
            assigned.insert(e.id);
        }
    }
}

/// Assists unfinished buildings, starts new Barracks/Factories, and pre-stages at 1720 cr.
fn assist_and_build_structures(
    obs: &BotObservation<'_>,
    mem: &mut Memory,
    engineers: &[&ObservedUnit],
    assigned: &mut BTreeSet<u32>,
    cmds: &mut CmdList,
) {
    let tick = obs.tick;
    let pid = obs.player_id;
    let home = mem.home_pt(obs);
    for b in &obs.my_buildings {
        if b.is_complete() {
            continue;
        }
        let want_helpers = if b.kind == BuildingKind::Factory { 3 } else { 2 };
        let mut cands: Vec<&ObservedUnit> = engineers
            .iter()
            .copied()
            .filter(|e| !assigned.contains(&e.id))
            .filter(|e| {
                // Pull Engineers onto Factory unless >72% done on a distant Derrick!
                b.kind == BuildingKind::Barracks
                    || !(is_finishing_derrick(obs, e) && dist_sq(e.x, e.z, b.x, b.z) > 45.0 * 45.0)
            })
            .collect();
        cands.sort_by(|a, c| dist_sq(a.x, a.z, b.x, b.z).total_cmp(&dist_sq(c.x, c.z, b.x, b.z)));

        let mut helper_ids = Vec::new();
        for e in cands.into_iter().take(want_helpers) {
            assigned.insert(e.id);
            mem.eng_derrick_target.remove(&e.id);
            if !e.is_working() || dist_sq(e.x, e.z, b.x, b.z) > 64.0 {
                if mem.can_order(e.id, tick, 24) {
                    helper_ids.push(e.id);
                }
            }
        }
        if !helper_ids.is_empty() {
            mem.mark_ordered(&helper_ids, tick);
            cmds.push((
                CommandPriority::MacroProduction,
                PlayerCommand::RepairOrAssist {
                    player_id: pid,
                    engineer_ids: helper_ids,
                    building_id: b.id,
                    shift_queue: false,
                },
            ));
        }
    }

    // 4. START NEW BUILDING (Barracks, 1st Factory, or 2nd Factory when rich) OR PRE-STAGE!
    if let Some(bkind) = desired_building(obs, mem) {
        let cost = match bkind {
            BuildingKind::Barracks => 1200.0,
            BuildingKind::Factory => 2200.0,
            BuildingKind::Helipad => 2000.0,
            _ => 9999.0,
        };
        // If an Engineer is ALREADY walking to place this building, reserve it and NEVER spam BuildOrder!
        if let Some((pending_id, issued)) = mem.pending_build_eng {
            if let Some(pe) = engineers.iter().find(|e| e.id == pending_id) {
                if pe.is_busy && tick.saturating_sub(issued) < 160 {
                    assigned.insert(pending_id);
                } else {
                    mem.pending_build_eng = None;
                }
            }
        }
        if mem.pending_build_eng.is_none() && obs.economy.credits >= cost {
            if let Some(site) = choose_home_build_site(obs, mem, bkind) {
                let site_safe = obs.tick <= 5000
                    || bkind != BuildingKind::Factory
                    || is_point_safe_for_eng(obs, mem, site.0, site.1);
                let builder = if site_safe {
                    engineers
                        .iter()
                        .copied()
                        .filter(|e| !assigned.contains(&e.id))
                        .min_by(|a, b| {
                            let pa = if is_finishing_derrick(obs, a) { 8000.0 } else { 0.0 };
                            let pb = if is_finishing_derrick(obs, b) { 8000.0 } else { 0.0 };
                            (dist_sq(a.x, a.z, site.0, site.1) + pa)
                                .total_cmp(&(dist_sq(b.x, b.z, site.0, site.1) + pb))
                        })
                } else {
                    None
                };
                if let Some(e) = builder {
                    assigned.insert(e.id);
                    mem.eng_derrick_target.remove(&e.id);
                    mem.pending_build_eng = Some((e.id, tick));
                    mem.mark_ordered(&[e.id], tick);
                    cmds.push((
                        CommandPriority::MacroProduction,
                        PlayerCommand::BuildOrder {
                            player_id: pid,
                            engineer_id: e.id,
                            kind: bkind,
                            x: site.0,
                            z: site.1,
                            shift_queue: false,
                        },
                    ));
                }
            }
        } else if mem.pending_build_eng.is_none()
            && bkind == BuildingKind::Factory
            && obs.economy.credits >= 1720.0
        {
            // Pre-stage 1st Engineer at 1720 cr and 2nd non-finishing Engineer at 1920 cr so
            // Factory builds in ~23s instead of ~31s (shaving ~8s off 1st Tank timing!).
            let want_pre = if obs.economy.credits >= 1920.0 { 2 } else { 1 };
            let stage_pt = choose_home_build_site(obs, mem, bkind).unwrap_or(home);
            let mut cands: Vec<&ObservedUnit> = engineers
                .iter()
                .copied()
                .filter(|e| !assigned.contains(&e.id) && !is_finishing_derrick(obs, e))
                .collect();
            cands.sort_by(|a, b| {
                dist_sq(a.x, a.z, stage_pt.0, stage_pt.1)
                    .total_cmp(&dist_sq(b.x, b.z, stage_pt.0, stage_pt.1))
            });
            for e in cands.into_iter().take(want_pre) {
                assigned.insert(e.id);
                mem.eng_derrick_target.remove(&e.id);
                if dist_sq(e.x, e.z, stage_pt.0, stage_pt.1) > 10.0 * 10.0
                    && mem.can_order(e.id, tick, 35)
                {
                    mem.mark_ordered(&[e.id], tick);
                    cmds.push((
                        CommandPriority::MacroProduction,
                        PlayerCommand::Move {
                            player_id: pid,
                            unit_ids: vec![e.id],
                            x: stage_pt.0,
                            z: stage_pt.1,
                            shift_queue: false,
                        },
                    ));
                }
            }
        }
    } else {
        mem.pending_build_eng = None;
    }
}

/// Repairs damaged production buildings and sends the raid Engineer once escort Tanks clear the Derrick.
fn repair_and_raid_derrick(
    obs: &BotObservation<'_>,
    mem: &mut Memory,
    engineers: &[&ObservedUnit],
    assigned: &mut BTreeSet<u32>,
    cmds: &mut CmdList,
) {
    let tick = obs.tick;
    let pid = obs.player_id;
    if let Some(dmg_b) = obs
        .my_buildings
        .iter()
        .find(|b| b.kind.is_production() && b.is_damaged())
    {
        if let Some(e) = engineers
            .iter()
            .copied()
            .filter(|e| !assigned.contains(&e.id))
            .min_by(|a, b| dist_sq(a.x, a.z, dmg_b.x, dmg_b.z).total_cmp(&dist_sq(b.x, b.z, dmg_b.x, dmg_b.z)))
        {
            assigned.insert(e.id);
            if (!e.is_working() || dist_sq(e.x, e.z, dmg_b.x, dmg_b.z) > 64.0)
                && mem.can_order(e.id, tick, 24)
            {
                mem.mark_ordered(&[e.id], tick);
                cmds.push((
                    CommandPriority::TacticalMicro,
                    PlayerCommand::RepairOrAssist {
                        player_id: pid,
                        engineer_ids: vec![e.id],
                        building_id: dmg_b.id,
                        shift_queue: false,
                    },
                ));
            }
        }
    }

    // 6. SURGICAL DERRICK RAID ENGINEER (only enters once raid Tanks confirm Derrick is clear!).
    if let (Some(raid), Some(reng_id)) = (mem.raid, mem.raid_eng_id) {
        if let Some(e) = engineers.iter().copied().find(|e| e.id == reng_id && !assigned.contains(&e.id)) {
            let escort_arrived = obs
                .my_units
                .iter()
                .filter(|u| mem.raid_tank_ids.contains(&u.id))
                .any(|t| dist_sq(t.x, t.z, raid.target_x, raid.target_z) < 28.0 * 28.0);
            let target_clear = !obs.enemy_units.iter().any(|eu| {
                eu.kind != UnitKind::Engineer
                    && dist_sq(eu.x, eu.z, raid.target_x, raid.target_z) < 34.0 * 34.0
            });
            if escort_arrived && target_clear {
                assigned.insert(e.id);
                if (!e.is_working() || dist_sq(e.x, e.z, raid.target_x, raid.target_z) > 49.0)
                    && mem.can_order(e.id, tick, 36)
                {
                    mem.mark_ordered(&[e.id], tick);
                    cmds.push((
                        CommandPriority::TacticalMicro,
                        PlayerCommand::RepairOrAssist {
                            player_id: pid,
                            engineer_ids: vec![e.id],
                            building_id: raid.derrick_id,
                            shift_queue: false,
                        },
                    ));
                }
            }
        }
    }
}

/// Vacuums safe battlefield Tank scrap (`scrap_id: 0`) with 2v2 teammate parity splitting.
fn collect_safe_scrap(
    obs: &BotObservation<'_>,
    mem: &mut Memory,
    engineers: &[&ObservedUnit],
    has_factory: bool,
    assigned: &mut BTreeSet<u32>,
    cmds: &mut CmdList,
) {
    let tick = obs.tick;
    let pid = obs.player_id;
    let home = mem.home_pt(obs);
    let enemy = mem.enemy_base_guess;
    let enemy_tanks_seen = obs.enemy_units.iter().any(|u| u.kind == UnitKind::Tank);
    let max_scrap_r = if obs.map_width >= 320 { 130.0_f32 } else { 112.0_f32 };
    let mut claimed_scrap: BTreeSet<u32> = BTreeSet::new();
    if has_factory && !obs.visible_scrap.is_empty() {
        for e in engineers {
            if assigned.contains(&e.id) || is_finishing_derrick(obs, e) {
                continue;
            }
            let best_scrap = obs
                .visible_scrap
                .iter()
                .filter(|s| {
                    !claimed_scrap.contains(&s.id)
                        && dist_sq(e.x, e.z, s.x, s.z) < max_scrap_r * max_scrap_r
                        && (!enemy_tanks_seen
                            || axis_progress((s.x, s.z), home, enemy) <= mem.hold_frac + 0.10)
                        && is_point_safe_for_eng(obs, mem, s.x, s.z)
                        && is_point_safe_for_eng(obs, mem, (e.x + s.x) * 0.5, (e.z + s.z) * 0.5)
                })
                .min_by(|a, b| {
                    // In 2v2, soft parity tie-breaker splits battlefield wrecks cleanly between teammates!
                    let pa = if mem.is_team_mode && (a.id as u8 % 2) != (mem.teammate_rank % 2) {
                        320.0
                    } else {
                        0.0
                    };
                    let pb = if mem.is_team_mode && (b.id as u8 % 2) != (mem.teammate_rank % 2) {
                        320.0
                    } else {
                        0.0
                    };
                    let da = dist_sq(e.x, e.z, a.x, a.z) + pa - (a.credit_value as f32) * 3.0;
                    let db = dist_sq(e.x, e.z, b.x, b.z) + pb - (b.credit_value as f32) * 3.0;
                    da.total_cmp(&db)
                });
            if let Some(s) = best_scrap {
                claimed_scrap.insert(s.id);
                assigned.insert(e.id);
                mem.eng_derrick_target.remove(&e.id);
                if !e.is_working() && mem.can_order(e.id, tick, 38) {
                    mem.mark_ordered(&[e.id], tick);
                    cmds.push((
                        CommandPriority::TacticalMicro,
                        PlayerCommand::CollectScrap {
                            player_id: pid,
                            engineer_ids: vec![e.id],
                            scrap_id: 0,
                            x: s.x,
                            z: s.z,
                            radius: 34.0,
                            shift_queue: false,
                        },
                    ));
                }
            }
        }
    }
}

/// Fans Engineers out to all uncaptured safe Oil Derricks with sticky locking and immediate redirect.
fn assign_derrick_captures(
    obs: &BotObservation<'_>,
    mem: &mut Memory,
    engineers: &[&ObservedUnit],
    has_factory: bool,
    assigned: &mut BTreeSet<u32>,
    cmds: &mut CmdList,
) {
    let tick = obs.tick;
    let pid = obs.player_id;
    let home = mem.home_pt(obs);
    let enemy = mem.enemy_base_guess;
    let mut claimed_derricks: BTreeSet<u32> = BTreeSet::new();
    for e in engineers {
        if assigned.contains(&e.id) {
            continue;
        }
        if let Some(&did) = mem.eng_derrick_target.get(&e.id) {
            if let Some(d) = obs.oil_derricks.iter().find(|d| d.id == did) {
                let primary_ok = !claimed_derricks.contains(&d.id);
                let secondary_working = !primary_ok && !has_factory && e.is_working();
                if d.team != obs.team_id
                    && (primary_ok || secondary_working)
                    && is_point_safe_for_eng(obs, mem, d.x, d.z)
                {
                    if primary_ok {
                        claimed_derricks.insert(d.id);
                    }
                    assigned.insert(e.id);
                    if (!e.is_working() && !e.is_busy) && mem.can_order(e.id, tick, 30) {
                        mem.mark_ordered(&[e.id], tick);
                        cmds.push((
                            CommandPriority::TacticalMicro,
                            PlayerCommand::RepairOrAssist {
                                player_id: pid,
                                engineer_ids: vec![e.id],
                                building_id: d.id,
                                shift_queue: false,
                            },
                        ));
                    }
                    continue;
                }
            }
            mem.eng_derrick_target.remove(&e.id);
        }
    }

    // Assign remaining Engineers to uncaptured Derricks: cap unescorted depth to hold_frac+0.10
    // (0.56..0.68) unless a friendly Tank escorts it, preventing 2v2 Engineer backline suicides!
    let max_unescorted_prog = if has_factory {
        (mem.hold_frac + 0.10).clamp(0.56, 0.68)
    } else {
        0.58
    };
    let mut candidate_derricks: Vec<_> = obs
        .oil_derricks
        .iter()
        .filter(|d| {
            let prog = axis_progress((d.x, d.z), home, enemy);
            let tank_escorted = obs
                .my_units
                .iter()
                .chain(obs.ally_units.iter())
                .any(|u| u.kind == UnitKind::Tank && !u.is_docked() && dist_sq(u.x, u.z, d.x, d.z) < 36.0 * 36.0);
            d.team != obs.team_id
                && is_point_safe_for_eng(obs, mem, d.x, d.z)
                && (prog <= max_unescorted_prog || tank_escorted)
        })
        .collect();
    candidate_derricks.sort_by(|a, b| {
        dist_sq(a.x, a.z, home.0, home.1).total_cmp(&dist_sq(b.x, b.z, home.0, home.1))
    });

    for e in engineers {
        if assigned.contains(&e.id) {
            continue;
        }
        // Prefer unclaimed derrick (with 2v2 parity bias if multiple are open).
        let pick = candidate_derricks
            .iter()
            .enumerate()
            .filter(|(_, d)| !claimed_derricks.contains(&d.id))
            .filter(|(_, d)| {
                // Skip if an ally Engineer is already sitting right on it in 2v2!
                !obs.ally_units.iter().any(|au| {
                    au.kind == UnitKind::Engineer && dist_sq(au.x, au.z, d.x, d.z) < 10.0 * 10.0
                })
            })
            .min_by(|(ia, a), (ib, b)| {
                let parity_a = if mem.is_team_mode && (*ia % 2) as u8 != mem.teammate_rank % 2 {
                    18.0
                } else {
                    0.0
                };
                let parity_b = if mem.is_team_mode && (*ib % 2) as u8 != mem.teammate_rank % 2 {
                    18.0
                } else {
                    0.0
                };
                let neut_a = if a.team == NEUTRAL_ID { -15.0 } else { 0.0 };
                let neut_b = if b.team == NEUTRAL_ID { -15.0 } else { 0.0 };
                (dist(e.x, e.z, a.x, a.z) + parity_a + neut_a)
                    .total_cmp(&(dist(e.x, e.z, b.x, b.z) + parity_b + neut_b))
            })
            .map(|(_, d)| *d)
            .or_else(|| {
                // Only double-up on closest Derrick during opening if already near it (don't waste
                // Engineer #3 walking 80t to double-up when Derrick #3 is about to be uncovered!).
                if !has_factory {
                    candidate_derricks
                        .first()
                        .copied()
                        .filter(|d| dist_sq(e.x, e.z, d.x, d.z) < 42.0 * 42.0)
                } else {
                    None
                }
            });

        if let Some(d) = pick {
            let _is_primary = claimed_derricks.insert(d.id);
            assigned.insert(e.id);
            let prev_target = mem.eng_derrick_target.insert(e.id, d.id);
            // Redirect IMMEDIATELY when assigned a new Derrick (even if `e.is_busy` from exploring!),
            // but once recorded in `eng_derrick_target`, wait until idle so we never spam APM!
            let is_new_target = prev_target != Some(d.id);
            if !e.is_working()
                && (is_new_target || !e.is_busy)
                && mem.can_order(e.id, tick, if is_new_target { 16 } else { 40 })
            {
                mem.mark_ordered(&[e.id], tick);
                cmds.push((
                    CommandPriority::TacticalMicro,
                    PlayerCommand::RepairOrAssist {
                        player_id: pid,
                        engineer_ids: vec![e.id],
                        building_id: d.id,
                        shift_queue: false,
                    },
                ));
            }
        }
    }
}

/// Stages frontline repair/salvage Engineers behind our Tank centroid (or explores during opening).
fn stage_frontline_engineers(
    obs: &BotObservation<'_>,
    mem: &mut Memory,
    engineers: &[&ObservedUnit],
    has_factory: bool,
    assigned: &BTreeSet<u32>,
    cmds: &mut CmdList,
) {
    let tick = obs.tick;
    let pid = obs.player_id;
    let home = mem.home_pt(obs);
    let enemy = mem.enemy_base_guess;
    let my_tanks: Vec<_> = obs
        .my_units
        .iter()
        .filter(|u| u.kind == UnitKind::Tank && !u.is_docked())
        .collect();
    if let Some(front) = tank_centroid(&my_tanks) {
        let hot_front = matches!(mem.mode, super::state::StrategyMode::Regroup | super::state::StrategyMode::BaseDefense)
            || obs.enemy_units.iter().any(|e| {
                e.kind == UnitKind::Tank && dist_sq(e.x, e.z, front.0, front.1) < 52.0 * 52.0
            });
        let trail_dist = if hot_front { 42.0 } else { 30.0 };
        let trail = step_toward(front, home, trail_dist);
        let safe_trail = obs.find_nearest_fair_passable(UnitKind::Engineer, trail.0, trail.1, 10);
        let max_frontline = if mem.is_team_mode { 1 } else if engineers.len() >= 3 { 2 } else { 1 };
        let mut frontline_sent = 0usize;
        for e in engineers {
            if assigned.contains(&e.id) {
                continue;
            }
            if frontline_sent < max_frontline && is_point_safe_for_eng(obs, mem, safe_trail.0, safe_trail.1) {
                frontline_sent += 1;
                if !hot_front {
                    if let Some(dmg_t) = my_tanks
                        .iter()
                        .filter(|t| {
                            t.hp < t.max_hp * 0.49
                                && dist_sq(t.x, t.z, e.x, e.z) < 34.0 * 34.0
                                && is_point_safe_for_eng(obs, mem, t.x, t.z)
                        })
                        .min_by(|a, b| a.hp.total_cmp(&b.hp))
                    {
                        if !e.is_working() && mem.can_order(e.id, tick, 36) {
                            mem.mark_ordered(&[e.id], tick);
                            cmds.push((
                                CommandPriority::TacticalMicro,
                                PlayerCommand::RepairUnit {
                                    player_id: pid,
                                    engineer_ids: vec![e.id],
                                    unit_id: dmg_t.id,
                                    shift_queue: false,
                                },
                            ));
                        }
                        continue;
                    }
                }
                if !e.is_working()
                    && !e.is_busy
                    && dist_sq(e.x, e.z, safe_trail.0, safe_trail.1) > 12.0 * 12.0
                    && mem.can_order(e.id, tick, 45)
                {
                    mem.mark_ordered(&[e.id], tick);
                    cmds.push((
                        CommandPriority::Housekeeping,
                        PlayerCommand::Move {
                            player_id: pid,
                            unit_ids: vec![e.id],
                            x: safe_trail.0,
                            z: safe_trail.1,
                            shift_queue: false,
                        },
                    ));
                }
            }
        }
    } else if !has_factory {
        // OPENING: if an idle Engineer has no explored Derrick yet, send it straight toward the
        // nearest Unexplored tile near home so it discovers & captures Derrick #1 by t=72s!
        for (idx, e) in engineers.iter().enumerate() {
            if assigned.contains(&e.id) || e.is_busy || !mem.can_order(e.id, tick, 30) {
                continue;
            }
            let target = super::geom::next_unexplored_in_sector(obs, (e.x, e.z), home, enemy, idx)
                .unwrap_or_else(|| lerp_pt(home, enemy, 0.25));
            if dist_sq(e.x, e.z, target.0, target.1) > 10.0 * 10.0 {
                mem.mark_ordered(&[e.id], tick);
                cmds.push((
                    CommandPriority::Housekeeping,
                    PlayerCommand::Move {
                        player_id: pid,
                        unit_ids: vec![e.id],
                        x: target.0,
                        z: target.1,
                        shift_queue: false,
                    },
                ));
            }
        }
    }
}

fn closest_engineer_threat<'a>(obs: &'a BotObservation<'_>, eng: &ObservedUnit) -> Option<&'a ObservedUnit> {
    let shielded = obs
        .my_units
        .iter()
        .chain(obs.ally_units.iter())
        .filter(|u| u.kind == UnitKind::Tank && !u.is_docked())
        .any(|t| dist_sq(t.x, t.z, eng.x, eng.z) < 28.0 * 28.0);
    // Stay outside 54t Tank cannon range when unshielded, and well clear of splash/crossfire when shielded!
    let tank_r = if shielded { 40.0 } else { 52.0 };
    obs.enemy_units
        .iter()
        .filter(|eu| match eu.kind {
            UnitKind::Tank => dist_sq(eu.x, eu.z, eng.x, eng.z) < tank_r * tank_r,
            UnitKind::Helicopter => dist_sq(eu.x, eu.z, eng.x, eng.z) < 26.0 * 26.0,
            UnitKind::Infantry => dist_sq(eu.x, eu.z, eng.x, eng.z) < 19.0 * 19.0,
            UnitKind::Engineer => false,
        })
        .min_by(|a, b| dist_sq(a.x, a.z, eng.x, eng.z).total_cmp(&dist_sq(b.x, b.z, eng.x, eng.z)))
}

fn is_finishing_derrick(obs: &BotObservation<'_>, eng: &ObservedUnit) -> bool {
    eng.is_working()
        && obs.oil_derricks.iter().any(|d| {
            d.team != obs.team_id
                && d.is_capturing()
                && d.garrison_count == obs.team_id
                && d.build_progress >= 0.60
                && dist_sq(d.x, d.z, eng.x, eng.z) < 10.0 * 10.0
        })
}

fn is_point_safe_for_eng(obs: &BotObservation<'_>, mem: &Memory, x: f32, z: f32) -> bool {
    let shielded = obs
        .my_units
        .iter()
        .chain(obs.ally_units.iter())
        .filter(|u| u.kind == UnitKind::Tank && !u.is_docked())
        .any(|t| dist_sq(t.x, t.z, x, z) < 32.0 * 32.0);
    // Strict hysteresis above closest_engineer_threat so Engineers never oscillate or walk into 54t shells!
    let tank_clr = if shielded { 46.0 } else { 56.0 };
    let inf_clr = if shielded { 21.0 } else { 25.0 };
    if !shielded
        && mem.heard_noises.iter().any(|n| {
            n.kind == rts_sim::types::ProjectileKind::TankShell
                && obs.tick.saturating_sub(n.tick) <= 50
                && dist_sq(n.x, n.z, x, z) < 36.0 * 36.0
        })
    {
        return false;
    }
    !mem.enemy_units.values().any(|eu| match eu.kind {
        UnitKind::Tank => dist_sq(eu.x, eu.z, x, z) < tank_clr * tank_clr,
        UnitKind::Helicopter => dist_sq(eu.x, eu.z, x, z) < 30.0 * 30.0,
        UnitKind::Infantry => dist_sq(eu.x, eu.z, x, z) < inf_clr * inf_clr,
        UnitKind::Engineer => false,
    })
}
