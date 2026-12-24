//! High-precision combined-arms unit micro-controllers (Engineer, Infantry, Tank, Helicopter)
//! for Gemini Neon High (`neon-high`).
//!
//! Strictly FoW-compliant, deterministic (`BTreeMap`/`BTreeSet` only), and priority-tagged for
//! optimal 80 APM budgeting.

use std::collections::{BTreeMap, BTreeSet};

use rts_sim::vars::{defaults, DefaultStats};
use rts_sim::types::{
    is_pos_in_smoke, BuildingKind, FowState, MapPingKind, PlayerCommand, TerrainCell, UnitKind,
    NEUTRAL_ID, };

use crate::apm::CommandPriority;
use crate::observe::{BotObservation, ObservedBuilding, ObservedUnit};
use super::genes::Params;
use super::planner::{
    desired_next_building, find_build_site_with_fallback, pick_exploration_target, TechFocus,
};
use super::state::{dist_sq, TacticalMemory};

/// Runs Round 7 Off-Map Support Abilities (`ArtilleryCall`, `SmokeCall`), emergency
/// `EjectDocked` safety, and strictly team-only `MapPing` coordination.
pub fn micro_support_abilities(
    obs: &BotObservation<'_>,
    mem: &mut TacticalMemory,
    out_cmds: &mut Vec<(CommandPriority, PlayerCommand)>,
) {
    let (home_x, home_z) = mem.home(obs);
    let has_factory = obs
        .my_buildings
        .iter()
        .any(|b| b.kind == BuildingKind::Factory && b.is_complete());

    // 1. Emergency `EjectDocked`: never lose a docked Tank/Heli inside a dying Factory/Helipad,
    //    and pull a mostly-healed docked Tank out immediately if our base is being overrun!
    for b in &obs.my_buildings {
        if !b.is_complete() || !b.is_repairing_unit() {
            continue;
        }
        let docked_unit = obs
            .my_units
            .iter()
            .find(|u| u.is_docked() && dist_sq(u.x, u.z, b.x, b.z) < 7.0 * 7.0);
        let enemy_tank_sieging = obs
            .enemy_units
            .iter()
            .any(|e| e.kind == UnitKind::Tank && dist_sq(e.x, e.z, b.x, b.z) < 55.0 * 55.0);
        let bldg_critical = b.hp < b.max_hp * 0.45 || (enemy_tank_sieging && b.hp < b.max_hp * 0.62);
        let base_emergency_eject = docked_unit.is_some_and(|u| {
            u.kind == UnitKind::Tank
                && u.hp >= u.max_hp * 0.68
                && (mem.intel.enemy_tanks_near_base >= 2 || mem.intel.enemy_inf_near_base >= 7)
        });
        if bldg_critical || base_emergency_eject {
            if let Some(u) = docked_unit {
                mem.docking_units.remove(&u.id);
            }
            out_cmds.push((
                CommandPriority::CriticalSurvival,
                PlayerCommand::EjectDocked {
                    player_id: obs.player_id,
                    building_id: b.id,
                },
            ));
        }
    }

    // 2. Off-Map `ArtilleryCall` ($1,000, 60s CD, strictly FowState::Visible, zero FF within 19t):
    //    Shatters entrenched Fortified Infantry walls (0.75x vs Tank's 0.095x!) & clustered bases!
    if has_factory
        && obs.economy.artillery_cooldown_sec <= 0.0
        && obs.economy.credits >= defaults().artillery.cost
        && obs.tick.saturating_sub(mem.last_artillery_tick) >= 40
    {
        if let Some((ax, az, _score)) = mem.pending_artillery_target {
            if obs.fow_at(ax, az) == FowState::Visible {
                out_cmds.push((
                    CommandPriority::TacticalMicro,
                    PlayerCommand::ArtilleryCall {
                        player_id: obs.player_id,
                        x: ax,
                        z: az,
                    },
                ));
            }
        }
    }

    // 3. Off-Map `SmokeCall` ($500, 30s CD, 6s impact -> 25s FoW/LoS curtain):
    //    Case A: Emergency Base Siege Shield when enemy Tanks are shelling a damaged own building!
    //    Case B: Blind an overwhelming enemy Tank/Fortified battery during retreat or stalemate!
    if has_factory
        && obs.economy.smoke_cooldown_sec <= 0.0
        && obs.economy.credits >= defaults().smoke.cost
        && obs.tick.saturating_sub(mem.last_smoke_tick) >= 40
    {
        let already_smoked = |sx: f32, sz: f32| {
            obs.smoke_clouds.iter().any(|c| {
                c.remaining_sec > 5.0 && dist_sq(c.x, c.z, sx, sz) < (c.radius + 4.0).powi(2)
            })
        };

        // Case A: Shield damaged own production building under Tank bombardment
        let mut smoke_cmd: Option<(CommandPriority, f32, f32)> = None;
        for b in &obs.my_buildings {
            if !b.is_complete() || !b.kind.is_production() || b.hp >= b.max_hp * 0.72 {
                continue;
            }
            let sieging_tanks: Vec<&ObservedUnit> = obs
                .enemy_units
                .iter()
                .filter(|e| e.kind == UnitKind::Tank && dist_sq(e.x, e.z, b.x, b.z) < 55.0 * 55.0)
                .collect();
            let enough_threat =
                sieging_tanks.len() >= 2 || (!sieging_tanks.is_empty() && b.hp < b.max_hp * 0.48);
            if enough_threat {
                let ex = sieging_tanks.iter().map(|e| e.x).sum::<f32>() / sieging_tanks.len() as f32;
                let ez = sieging_tanks.iter().map(|e| e.z).sum::<f32>() / sieging_tanks.len() as f32;
                let dx = ex - b.x;
                let dz = ez - b.z;
                let d = (dx * dx + dz * dz).sqrt().max(1.0);
                let sx = (b.x + (dx / d) * 9.5).clamp(6.0, obs.map_width as f32 - 6.0);
                let sz = (b.z + (dz / d) * 9.5).clamp(6.0, obs.map_height as f32 - 6.0);
                if obs.fow_at(sx, sz) != FowState::Unexplored && !already_smoked(sx, sz) {
                    smoke_cmd = Some((CommandPriority::CriticalSurvival, sx, sz));
                    break;
                }
            }
        }

        // Case B: Blind a superior enemy Tank battery ONLY when genuinely outgunned or retreating!
        // Round 8: NEVER fire Case-B Smoke while saving for Artillery, NEVER within 26t of an
        // enemy production building (blinds our own base siege!), and NEVER when we outnumber them!
        if smoke_cmd.is_none()
            && obs.economy.credits >= 850.0
            && mem.artillery_reserve_start_tick.is_none()
        {
            let my_field_tanks: Vec<&ObservedUnit> = obs
                .my_units
                .iter()
                .filter(|u| u.kind == UnitKind::Tank && !u.is_docked())
                .collect();
            if my_field_tanks.len() >= 2 {
                // Find visible enemy Tank cluster threatening our Tanks
                for et in obs.enemy_units.iter().filter(|e| e.kind == UnitKind::Tank) {
                    if obs.fow_at(et.x, et.z) != FowState::Visible || already_smoked(et.x, et.z) {
                        continue;
                    }
                    // Never drop smoke on top of enemy production buildings we are sieging!
                    if obs.enemy_buildings.iter().any(|b| {
                        b.kind.is_production() && dist_sq(b.x, b.z, et.x, et.z) < 26.0 * 26.0
                    }) {
                        continue;
                    }
                    let my_near: Vec<&ObservedUnit> = my_field_tanks
                        .iter()
                        .copied()
                        .filter(|t| dist_sq(t.x, t.z, et.x, et.z) < 55.0 * 55.0)
                        .collect();
                    if my_near.is_empty() {
                        continue;
                    }
                    // Never drop smoke directly on top of our own Tanks
                    if my_near.iter().any(|t| dist_sq(t.x, t.z, et.x, et.z) < 12.0 * 12.0) {
                        continue;
                    }
                    let en_tanks_cluster = obs
                        .enemy_units
                        .iter()
                        .filter(|e| e.kind == UnitKind::Tank && dist_sq(e.x, e.z, et.x, et.z) < 16.0 * 16.0)
                        .count();
                    let outgunned_or_retreating = en_tanks_cluster >= my_near.len() + 1
                        || (obs.tick < mem.regroup_until_tick && en_tanks_cluster >= 2);
                    if outgunned_or_retreating {
                        smoke_cmd = Some((CommandPriority::TacticalMicro, et.x, et.z));
                        break;
                    }
                }
            }
        }

        if let Some((prio, sx, sz)) = smoke_cmd {
            out_cmds.push((
                prio,
                PlayerCommand::SmokeCall {
                    player_id: obs.player_id,
                    x: sx,
                    z: sz,
                },
            ));
        }
    }

    // 4. Team-Only Map Pings (zero APM cost in 1v1; active coordination in 2v2+ / human-AI coop!)
    let has_teammates = !obs.ally_buildings.is_empty() || !obs.ally_units.is_empty();
    if has_teammates && obs.tick.saturating_sub(mem.last_ping_tick) >= 180 {
        if mem.intel.own_bldg_taking_heavy_dmg || mem.intel.enemy_tanks_near_base >= 2 {
            out_cmds.push((
                CommandPriority::Housekeeping,
                PlayerCommand::MapPing {
                    player_id: obs.player_id,
                    kind: MapPingKind::Defend,
                    x: home_x,
                    z: home_z,
                },
            ));
        } else if obs.tick.saturating_sub(mem.wave_state_tick) <= 24
            && !mem.committed_attackers.is_empty()
        {
            let (tx, tz) = pick_ground_combat_target(obs, mem, true, true);
            out_cmds.push((
                CommandPriority::Housekeeping,
                PlayerCommand::MapPing {
                    player_id: obs.player_id,
                    kind: MapPingKind::Attack,
                    x: tx,
                    z: tz,
                },
            ));
        }
    }
}

/// Runs Engineer micro: emergency retreat, T2 pre-staging + zero-fail build, batched cooperative
/// repair/assist, direct field Tank repair, safe scrap reclamation, and safe auto-mode.
pub fn micro_engineers(
    obs: &BotObservation<'_>,
    mem: &mut TacticalMemory,
    params: &Params,
    focus: TechFocus,
    allow_full_tech: bool,
    out_cmds: &mut Vec<(CommandPriority, PlayerCommand)>,
) {
    let engineers: Vec<ObservedUnit> = obs
        .my_units
        .iter()
        .copied()
        .filter(|u| u.kind == UnitKind::Engineer)
        .collect();
    if engineers.is_empty() {
        return;
    }

    let (home_x, home_z) = mem.home(obs);
    let mut assigned: BTreeSet<u32> = BTreeSet::new();
    let mut claimed_scrap: BTreeSet<u32> = BTreeSet::new();
    let mut repair_batches: BTreeMap<u32, (CommandPriority, Vec<u32>)> = BTreeMap::new();
    let mut tank_repair_batches: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
    let mut auto_mode_ids: Vec<u32> = Vec::new();
    let mut retreat_ids: Vec<u32> = Vec::new();
    let mut return_home_ids: Vec<u32> = Vec::new();

    if let Some(pb) = mem.pending_build {
        assigned.insert(pb.engineer_id);
    }

    // 0. Emergency retreat for exposed Engineers (both away from home AND when enemies
    //    swarm right onto a healthy Barracks — never feed 60 HP Engineers into 10 Infantry!).
    let mut evade_cmds: Vec<(u32, f32, f32)> = Vec::new();
    for eng in &engineers {
        if assigned.contains(&eng.id) {
            continue;
        }
        let far_from_home = dist_sq(eng.x, eng.z, home_x, home_z) > 18.0 * 18.0;
        let close_hostiles: Vec<&ObservedUnit> = obs
            .enemy_units
            .iter()
            .filter(|e| {
                let r = match e.kind {
                    UnitKind::Tank => if far_from_home { 42.0 } else { 26.0 },
                    UnitKind::Helicopter => 25.5,
                    UnitKind::Infantry => 21.5,
                    UnitKind::Engineer => return false,
                };
                dist_sq(e.x, e.z, eng.x, eng.z) < r * r
            })
            .collect();
        if far_from_home && !close_hostiles.is_empty() {
            let already_retreating = eng.is_moving()
                && mem.moved_near_recently(eng.id, home_x, home_z, 10.0);
            let since = mem.ticks_since_order(obs.tick, eng.id);
            if (!already_retreating && since >= 14) || since >= 54 {
                retreat_ids.push(eng.id);
            }
            assigned.insert(eng.id);
        } else if !far_from_home && !close_hostiles.is_empty() {
            // Keep healthy Engineers repairing damaged completed Barracks/Factory up to 85% HP,
            // EXCEPT evade when an enemy is ACTUALLY nearby AND the Engineer itself is wounded
            // (< 78% HP) OR an enemy is camping right next to an incomplete building!
            let any_damaged = obs
                .my_buildings
                .iter()
                .any(|b| b.is_complete() && b.hp < b.max_hp * 0.85);
            let very_close = close_hostiles
                .iter()
                .filter(|e| dist_sq(e.x, e.z, eng.x, eng.z) < 15.5 * 15.5)
                .count();
            let near_incomplete_threat = obs.my_buildings.iter().any(|b| {
                !b.is_complete()
                    && dist_sq(eng.x, eng.z, b.x, b.z) < 10.0 * 10.0
                    && (very_close >= 1
                        || mem
                            .bldg_under_fire_until
                            .get(&b.id)
                            .is_some_and(|&until| obs.tick < until))
            });
            let should_evade = eng.hp < eng.max_hp * 0.78
                || near_incomplete_threat
                || (!any_damaged && close_hostiles.len() >= 3 && very_close >= 2);
            if should_evade {
                if mem.ticks_since_order(obs.tick, eng.id) >= 18 {
                    let ex = close_hostiles.iter().map(|e| e.x).sum::<f32>()
                        / close_hostiles.len() as f32;
                    let ez = close_hostiles.iter().map(|e| e.z).sum::<f32>()
                        / close_hostiles.len() as f32;
                    let dx = eng.x - ex;
                    let dz = eng.z - ez;
                    let d = (dx * dx + dz * dz).sqrt().max(0.5);
                    let sx = (ex + (dx / d) * 21.0).clamp(5.0, obs.map_width as f32 - 5.0);
                    let sz = (ez + (dz / d) * 21.0).clamp(5.0, obs.map_height as f32 - 5.0);
                    let (px, pz) = obs.find_nearest_fair_passable(UnitKind::Engineer, sx, sz, 6);
                    evade_cmds.push((eng.id, px, pz));
                }
                assigned.insert(eng.id);
            }
        }
    }
    if !retreat_ids.is_empty() {
        let (rx, rz) = obs.find_nearest_fair_passable(UnitKind::Engineer, home_x, home_z, 8);
        out_cmds.push((
            CommandPriority::CriticalSurvival,
            PlayerCommand::Move {
                player_id: obs.player_id,
                unit_ids: retreat_ids,
                x: rx,
                z: rz,
                shift_queue: false,
            },
        ));
    }
    for (eid, px, pz) in evade_cmds {
        out_cmds.push((
            CommandPriority::CriticalSurvival,
            PlayerCommand::Move {
                player_id: obs.player_id,
                unit_ids: vec![eid],
                x: px,
                z: pz,
                shift_queue: false,
            },
        ));
    }

    // 1. Construct needed production building (with pre-staging so T2 starts the EXACT tick
    //    credits hit threshold — zero arrival failure & instant 1.7x multi-Engineer build!).
    let desired_bldg = desired_next_building(obs, mem, focus, allow_full_tech);
    let mut prestage_pos: Option<(f32, f32)> = None;

    if mem.pending_build.is_none() {
        if let Some((bkind, cost)) = desired_bldg {
            let is_first_factory = bkind == BuildingKind::Factory
                && !obs
                    .my_buildings
                    .iter()
                    .any(|b| b.kind == BuildingKind::Factory);
            let prestage_margin = if is_first_factory { 650.0 } else { 240.0 };
            let need_site = bkind == BuildingKind::Barracks
                || obs.economy.credits >= (cost - prestage_margin).max(0.0);
            if need_site {
                // Reuse cached prestaged site if still valid for this building kind
                let fallback_eng_pos = engineers
                    .iter()
                    .find(|e| !assigned.contains(&e.id))
                    .map(|e| (e.x, e.z));
                let site = match mem.prestaged_site {
                    Some((sk, sx, sz))
                        if sk == bkind
                            && crate::planner::is_valid_build_site_with_spacing(
                                obs, bkind, sx, sz, 0.0,
                            ) =>
                    {
                        Some((sx, sz))
                    }
                    _ => {
                        let s = find_build_site_with_fallback(
                            obs,
                            mem,
                            bkind,
                            home_x,
                            home_z,
                            fallback_eng_pos,
                            obs.player_id,
                            mem.build_retry_count,
                        );
                        if let Some((sx, sz)) = s {
                            mem.prestaged_site = Some((bkind, sx, sz));
                        }
                        s
                    }
                };

                if let Some((bx, bz)) = site {
                    // Pick closest available Engineer to the site (prefer non-working)
                    if let Some(builder) = engineers
                        .iter()
                        .filter(|e| !assigned.contains(&e.id))
                        .min_by(|a, b| {
                            let ba = a.is_working() as u8;
                            let bb = b.is_working() as u8;
                            ba.cmp(&bb).then_with(|| {
                                dist_sq(a.x, a.z, bx, bz).total_cmp(&dist_sq(b.x, b.z, bx, bz))
                            })
                        })
                    {
                        let walk_dist = (dist_sq(builder.x, builder.z, bx, bz).sqrt() - 4.8).max(0.0);
                        // Conservative travel income estimate (9.0 cr/s vs 10.0 passive, speed 3.6)
                        // guarantees Engineer NEVER arrives before credits >= cost!
                        let safe_discount = ((walk_dist / 3.6) * 8.5).min(110.0);
                        if obs.economy.credits + safe_discount >= cost {
                            out_cmds.push((
                                CommandPriority::MacroProduction,
                                PlayerCommand::BuildOrder {
                                    player_id: obs.player_id,
                                    engineer_id: builder.id,
                                    kind: bkind,
                                    x: bx,
                                    z: bz,
                                    shift_queue: false,
                                },
                            ));
                            assigned.insert(builder.id);
                            prestage_pos = Some((bx, bz));
                        } else if bkind != BuildingKind::Barracks {
                            // Pre-stage Engineers beside the chosen site while final 240 cr ticks up!
                            prestage_pos = Some((bx, bz));
                        }
                    }
                }
            }
        }
    } else if let Some(pb) = mem.pending_build {
        prestage_pos = Some((pb.x, pb.z));
    }

    // 2. Collect incomplete or damaged friendly + nearby ally buildings for batched repair/assist
    //    (stack 2-3 Engineers for 238-336 HP/s combat repair! Only skip if >=2 hostiles are
    //    directly inside 15.0 tiles while building HP > 45% so Engineers don't die to campers).
    let mut repair_targets: Vec<&ObservedBuilding> = obs
        .my_buildings
        .iter()
        .chain(obs.ally_buildings.iter())
        .filter(|b| {
            let threatened_bldg = b.owner == obs.player_id
                && obs
                    .enemy_units
                    .iter()
                    .any(|e| e.kind != UnitKind::Engineer && dist_sq(e.x, e.z, b.x, b.z) < 54.0 * 54.0);
            // Round 6: Repair costs 18% credits and runs at 35 HP/s — don't waste credits/Engs on scratches!
            let hp_thresh = if threatened_bldg { 0.94 } else { 0.86 };
            if b.is_complete() && b.hp >= b.max_hp * hp_thresh {
                return false;
            }
            if b.is_complete() && b.hp > b.max_hp * 0.82 {
                let swarmed = obs
                    .enemy_units
                    .iter()
                    .filter(|e| e.kind != UnitKind::Engineer && dist_sq(e.x, e.z, b.x, b.z) < 10.5 * 10.5)
                    .count()
                    >= 4;
                if swarmed {
                    return false;
                }
            }
            // Round 11: NEVER feed Engineers one-by-one into an incomplete Factory that is being
            // camped by enemy Infantry or a contested civilian building until our army clears it!
            if !b.is_complete() {
                let camped_by_enemy = obs.enemy_units.iter().any(|e| {
                    e.kind != UnitKind::Engineer && dist_sq(e.x, e.z, b.x, b.z) < 17.5 * 17.5
                });
                let camped_by_civ = obs.civilian_buildings.iter().any(|c| {
                    if c.team == obs.team_id || !mem.contested_civ_buildings.contains_key(&c.id) {
                        return false;
                    }
                    let rad = (c.footprint_x.max(c.footprint_z) as f32) * 0.5 + 18.0;
                    dist_sq(c.x, c.z, b.x, b.z) < rad * rad
                });
                let taking_unopposed_fire = mem
                    .bldg_under_fire_until
                    .get(&b.id)
                    .is_some_and(|&until| obs.tick < until);
                if camped_by_enemy || camped_by_civ || taking_unopposed_fire {
                    return false;
                }
            }
            true
        })
        .collect();
    repair_targets.sort_by(|a, b| {
        let score = |x: &ObservedBuilding| -> f32 {
            let own_pen = if x.owner == obs.player_id { 0.0 } else { 28.0 };
            let hp_ratio = x.hp / x.max_hp.max(1.0);
            let urgency = if x.owner == obs.player_id && x.is_complete() && hp_ratio < 0.88 {
                -30.0 + hp_ratio * 20.0
            } else if !x.is_complete() {
                -10.0 + x.build_progress * 8.0
            } else {
                hp_ratio * 22.0
            };
            own_pen + urgency
        };
        score(a).total_cmp(&score(b))
    });

    let own_critical_bldg = repair_targets.iter().copied().find(|b| {
        if b.owner != obs.player_id || !b.is_complete() {
            return false;
        }
        let threatened = obs
            .enemy_units
            .iter()
            .any(|e| e.kind != UnitKind::Engineer && dist_sq(e.x, e.z, b.x, b.z) < 54.0 * 54.0);
        b.hp < b.max_hp * if threatened { 0.85 } else { 0.70 }
    });

    let mut prestage_move_ids: Vec<u32> = Vec::new();
    let approaching_t2 = desired_bldg.is_some_and(|(bk, cost)| {
        bk != BuildingKind::Barracks && obs.economy.credits >= (cost - 280.0).max(0.0)
    });
    let has_factory = obs
        .my_buildings
        .iter()
        .any(|b| b.kind == BuildingKind::Factory && b.is_complete());
    // Round 9: Pre-recall 1 dedicated builder Engineer home once credits reach $1,550 toward our
    // first Factory so we NEVER suffer a 30-35s walk-back delay from distant Derricks on 320x320!
    let early_factory_builder_recall = !has_factory
        && desired_bldg.is_some_and(|(bk, cost)| {
            bk == BuildingKind::Factory && obs.economy.credits >= (cost - 650.0).max(0.0)
        });
    let (opp_x, opp_z) = mem.mirrored_enemy_corner(obs);

    // Pre-filter safe unowned Oil Derricks for capture (+1.0 cr/s permanent team income each!)
    let mut derrick_slots: BTreeMap<u32, usize> = BTreeMap::new();
    let mut safe_derricks: Vec<&ObservedBuilding> = obs
        .oil_derricks
        .iter()
        .filter(|d| {
            if d.team == obs.team_id {
                return false;
            }
            let d_home = dist_sq(home_x, home_z, d.x, d.z).sqrt();
            let d_opp = dist_sq(opp_x, opp_z, d.x, d.z).sqrt();
            let on_our_half = d_home <= d_opp + 12.0;
            if !has_factory {
                // Defeat Rush-Fake Traps: NEVER halt Oil Derrick captures merely because enemy
                // Infantry are staged at their own base! Only recall Derrick Engineers when enemy
                // Infantry are actually advancing across midfield or threatening our base!
                if approaching_t2
                    || mem.intel.own_under_attack
                    || mem.intel.enemy_rush_advancing
                    || !on_our_half
                {
                    return false;
                }
            } else if !on_our_half {
                // Only capture enemy-half Oil Derricks when escorted by >= 2 friendly combat units!
                let escorted = obs
                    .my_units
                    .iter()
                    .chain(obs.ally_units.iter())
                    .filter(|a| {
                        a.kind != UnitKind::Engineer && dist_sq(a.x, a.z, d.x, d.z) < 34.0 * 34.0
                    })
                    .count()
                    >= 2;
                if !escorted {
                    return false;
                }
            }
            let enemy_near = obs.enemy_units.iter().any(|e| {
                let r = match e.kind {
                    UnitKind::Tank => 34.0,
                    UnitKind::Helicopter => 26.0,
                    UnitKind::Infantry => 22.0,
                    UnitKind::Engineer => return false,
                };
                dist_sq(e.x, e.z, d.x, d.z) < r * r
            });
            let near_enemy_bldg = obs.enemy_buildings.iter().any(|b| {
                b.kind.is_production() && dist_sq(b.x, b.z, d.x, d.z) < 22.0 * 22.0
            });
            !enemy_near && !near_enemy_bldg
        })
        .collect();
    safe_derricks.sort_by(|a, b| {
        let ally_eng_on = |d: &ObservedBuilding| -> bool {
            mem.is_2v2()
                && !mem.is_lead_2v2_slot(obs)
                && obs.ally_units.iter().any(|u| {
                    u.kind == UnitKind::Engineer && dist_sq(u.x, u.z, d.x, d.z) < 28.0 * 28.0
                })
        };
        let score = |d: &ObservedBuilding| -> f32 {
            let cap_bonus = if d.is_capturing() && d.garrison_count == obs.team_id {
                if ally_eng_on(d) { 5.0 } else { -35.0 }
            } else if ally_eng_on(d) {
                // Round 9 2v2: If teammate's Engineer is already claiming Derrick #1 and another
                // safe Derrick is available, wing slot takes Derrick #2 in parallel!
                42.0
            } else {
                0.0
            };
            dist_sq(home_x, home_z, d.x, d.z).sqrt() + cap_bonus
        };
        score(a).total_cmp(&score(b))
    });
    let total_safe_derricks = safe_derricks.len();
    for d in &safe_derricks {
        // Round 11: Spread Engineers across ALL 2-5 natural Derricks on the new maps!
        // CRITICAL: Only Wing (`!is_lead_2v2_slot`) yields to Lead's Engineer — never both,
        // preventing symmetric 2v2 deadlock where both teammates yield to each other!
        let cap_thresh = if mem.is_2v2() { 1500.0 } else { 1250.0 };
        let wing_yields_to_lead = mem.is_2v2()
            && !mem.is_lead_2v2_slot(obs)
            && obs.ally_units.iter().any(|u| {
                u.kind == UnitKind::Engineer && dist_sq(u.x, u.z, d.x, d.z) < 42.0 * 42.0
            });
        let max_engs_for_derrick = if wing_yields_to_lead && total_safe_derricks >= 2 {
            0
        } else if (wing_yields_to_lead && !has_factory)
            || (!has_factory && obs.economy.credits >= cap_thresh && engineers.len() <= 2)
            || (total_safe_derricks >= 2 && engineers.len() <= 3)
        {
            1
        } else {
            2
        };
        derrick_slots.insert(d.id, max_engs_for_derrick);
    }

    for (eng_idx, eng) in engineers.iter().enumerate() {
        if assigned.contains(&eng.id) {
            continue;
        }
        let eng_since = mem.ticks_since_order(obs.tick, eng.id);

        // If an own production building is damaged/threatened, pull idle/salvaging/capturing Engineers!
        if let Some(crit_b) = own_critical_bldg {
            let at_crit = dist_sq(eng.x, eng.z, crit_b.x, crit_b.z) <= 6.5 * 6.5;
            if !at_crit && (!eng.is_working() || dist_sq(eng.x, eng.z, crit_b.x, crit_b.z) > 8.0 * 8.0) {
                if (!eng.is_busy && eng_since >= 16) || eng_since >= 40 {
                    repair_batches
                        .entry(crit_b.id)
                        .or_insert_with(|| (CommandPriority::MacroProduction, Vec::new()))
                        .1
                        .push(eng.id);
                }
                assigned.insert(eng.id);
                continue;
            }
        }

        // Round 9/10: Recall Engineer #0 home to `prestage_pos` early (`>= $1,550`) for our first
        // Factory while Engineer #1 finishes any distant Derrick solo — NEVER pull an Engineer off
        // a Derrick that is already >= 45% captured (finishing pays +$250 instant bounty + +4 cr/s!).
        if early_factory_builder_recall && eng_idx == 0 {
            if let Some((px, pz)) = prestage_pos {
                let near_almost_done_derrick = obs.oil_derricks.iter().any(|d| {
                    d.team != obs.team_id
                        && d.is_capturing()
                        && d.garrison_count == obs.team_id
                        && d.build_progress >= 0.45
                        && dist_sq(eng.x, eng.z, d.x, d.z) < 8.5 * 8.5
                });
                if !near_almost_done_derrick && dist_sq(eng.x, eng.z, px, pz) > 6.5 * 6.5 {
                    if !eng.is_busy
                        || (eng_since >= 30 && !mem.moved_near_recently(eng.id, px, pz, 5.5))
                    {
                        prestage_move_ids.push(eng.id);
                    }
                    assigned.insert(eng.id);
                    continue;
                }
            }
        }

        // If approaching T2 (Factory/Helipad), recall distant Engineers capturing Derricks
        // ONLY if the Derrick is < 30% done — in Round 6 finishing a Derrick pays +$250 instant
        // bounty + +3.0 cr/s (40s / n capture), which ACCELERATES Factory!
        if approaching_t2 {
            if let Some((px, pz)) = prestage_pos {
                let near_finishing_derrick = obs.oil_derricks.iter().any(|d| {
                    d.team != obs.team_id
                        && d.is_capturing()
                        && d.garrison_count == obs.team_id
                        && d.build_progress >= 0.30
                        && dist_sq(eng.x, eng.z, d.x, d.z) < 8.5 * 8.5
                });
                if !near_finishing_derrick && dist_sq(eng.x, eng.z, px, pz) > 6.5 * 6.5 {
                    if !eng.is_busy
                        || (eng_since >= 30 && !mem.moved_near_recently(eng.id, px, pz, 5.5))
                    {
                        prestage_move_ids.push(eng.id);
                    }
                    assigned.insert(eng.id);
                    continue;
                }
            }
        }

        // Let actively working Engineers finish their current build/repair/salvage/capture
        if eng.is_working() {
            assigned.insert(eng.id);
            continue;
        }

        // Check nearby incomplete or damaged building (own up to 76 tiles, ally up to 54 tiles)
        if let Some(target) = repair_targets.iter().copied().find(|b| {
            let max_r = if b.owner == obs.player_id { 76.0 } else { 54.0 };
            dist_sq(eng.x, eng.z, b.x, b.z) <= max_r * max_r
        }) {
            if (!eng.is_busy && eng_since >= 22) || eng_since >= 140 {
                let prio = if target.owner == obs.player_id {
                    CommandPriority::MacroProduction
                } else {
                    CommandPriority::TacticalMicro
                };
                repair_batches
                    .entry(target.id)
                    .or_insert_with(|| (prio, Vec::new()))
                    .1
                    .push(eng.id);
            }
            assigned.insert(eng.id);
            continue;
        }

        // Pre-stage idle Engineers beside the upcoming/in-flight T2 site for instant 1.7x speed!
        if let Some((px, pz)) = prestage_pos {
            if dist_sq(eng.x, eng.z, px, pz) > 6.0 * 6.0 {
                if (!eng.is_busy && eng_since >= 24)
                    || (eng_since >= 50 && !mem.moved_near_recently(eng.id, px, pz, 5.0))
                {
                    prestage_move_ids.push(eng.id);
                }
                assigned.insert(eng.id);
                continue;
            }
        }

        // 3. Aggressive Safe Scrap Reclamation (200-325 cr in 1.5s!) using both live
        //    `obs.visible_scrap` AND FoW-remembered shroud scrap (`mem.remembered_scrap`)!
        let map_diag_eng =
            ((obs.map_width * obs.map_width + obs.map_height * obs.map_height) as f32).sqrt();
        let max_scrap_home = if approaching_t2 && eng_idx == 0 {
            48.0
        } else {
            (map_diag_eng * 0.96).max(260.0)
        };
        let best_scrap = mem
            .remembered_scrap
            .iter()
            .filter_map(|(&sid, &(sx, sz, sval, _))| {
                if claimed_scrap.contains(&sid) {
                    return None;
                }
                let d_home_sq = dist_sq(home_x, home_z, sx, sz);
                let d_eng_sq = dist_sq(eng.x, eng.z, sx, sz);
                if d_eng_sq > 240.0 * 240.0 || d_home_sq > max_scrap_home * max_scrap_home {
                    return None;
                }
                let d_home = d_home_sq.sqrt();
                let d_opp = dist_sq(opp_x, opp_z, sx, sz).sqrt();
                let is_live_visible = obs.fow_at(sx, sz) == rts_sim::types::FowState::Visible;
                // Round 11: Collect live-visible scrap anywhere safe, and shrouded remembered_scrap
                // on our half (never walk Engineers blindly into enemy-half fog!).
                if !is_live_visible && d_home > d_opp + 6.0 {
                    return None;
                }
                let on_neutral_or_our_half = d_home <= d_opp + 28.0;
                let friendly_ctrl = obs
                    .my_units
                    .iter()
                    .chain(obs.ally_units.iter())
                    .filter(|a| {
                        a.kind != UnitKind::Engineer
                            && !a.is_docked()
                            && dist_sq(a.x, a.z, sx, sz) < 42.0 * 42.0
                    })
                    .count();
                if !on_neutral_or_our_half && friendly_ctrl < 2 {
                    return None;
                }
                // Round 11 Shielded-Frontline Scrap with strict Tank-cannon survival:
                let danger_r = if friendly_ctrl >= 3 { 18.0 } else { 21.5 };
                let shielded_tank_r: f32 = params.scrap_tank_clearance;
                let unshielded_tank_r: f32 = shielded_tank_r + 8.0;
                let mid_x = (eng.x + sx) * 0.5;
                let mid_z = (eng.z + sz) * 0.5;
                let enemy_danger = obs.enemy_units.iter().any(|e| {
                    let (r, mid_r) = match e.kind {
                        UnitKind::Tank => {
                            let d_es = dist_sq(e.x, e.z, sx, sz).sqrt();
                            let shielded = friendly_ctrl >= 2
                                && obs
                                    .my_units
                                    .iter()
                                    .chain(obs.ally_units.iter())
                                    .any(|a| {
                                        a.kind == UnitKind::Tank
                                            && !a.is_docked()
                                            && dist_sq(a.x, a.z, e.x, e.z).sqrt() + 3.0 < d_es
                                    });
                            if shielded {
                                (shielded_tank_r, 26.0)
                            } else {
                                (unshielded_tank_r, 30.0)
                            }
                        }
                        UnitKind::Helicopter => (26.5, 19.0),
                        UnitKind::Infantry => (danger_r, 17.5),
                        UnitKind::Engineer => return false,
                    };
                    dist_sq(e.x, e.z, sx, sz) < r * r
                        || dist_sq(e.x, e.z, mid_x, mid_z) < mid_r * mid_r
                });
                let near_enemy_bldg = obs.enemy_buildings.iter().any(|b| {
                    b.kind.is_production() && dist_sq(b.x, b.z, sx, sz) < 18.5 * 18.5
                });
                if enemy_danger || near_enemy_bldg {
                    None
                } else {
                    Some((sid, sx, sz, sval, d_eng_sq))
                }
            })
            .min_by(|a, b| {
                let sa = a.4 / (a.3.max(50) as f32);
                let sb = b.4 / (b.3.max(50) as f32);
                sa.total_cmp(&sb)
            });

        if let Some((sid, sx, sz, _, _)) = best_scrap {
            claimed_scrap.insert(sid);
            if (!eng.is_busy && eng_since >= 16)
                || (eng_since >= 140 && !mem.moved_near_recently(eng.id, sx, sz, 6.0))
            {
                out_cmds.push((
                    CommandPriority::TacticalMicro,
                    PlayerCommand::CollectScrap {
                        player_id: obs.player_id,
                        engineer_ids: vec![eng.id],
                        scrap_id: sid,
                        x: sx,
                        z: sz,
                        radius: 10.0,
                        shift_queue: false,
                    },
                ));
            }
            assigned.insert(eng.id);
            continue;
        }

        // 3b. Capture Safe Unowned Oil Derricks (+1.0 cr/s permanent team income + 10t vision!)
        //     Keep at least 1 Engineer near home if base is threatened; otherwise send up to 2
        //     idle Engineers per safe Derrick for fast 30s cooperative capture!
        let allow_derrick = !approaching_t2
            && (!mem.intel.own_under_attack || (engineers.len() >= 3 && eng_idx >= 1));
        if allow_derrick {
            if let Some(derrick) = safe_derricks.iter().copied().find(|d| {
                derrick_slots.get(&d.id).copied().unwrap_or(0) > 0
                    && dist_sq(eng.x, eng.z, d.x, d.z) <= 155.0 * 155.0
            }) {
                if let Some(rem) = derrick_slots.get_mut(&derrick.id) {
                    *rem = rem.saturating_sub(1);
                }
                if (!eng.is_busy && eng_since >= 24) || eng_since >= 165 {
                    repair_batches
                        .entry(derrick.id)
                        .or_insert_with(|| (CommandPriority::TacticalMicro, Vec::new()))
                        .1
                        .push(eng.id);
                }
                assigned.insert(eng.id);
                continue;
            }
        }

        // 4. Enable Auto-Repair + safe home-perimeter Auto-Reclaim (batched!)
        if !eng.auto_mode_enabled {
            auto_mode_ids.push(eng.id);
            assigned.insert(eng.id);
            continue;
        }

        // 4b. Round 7/10 Explicit Field Tank Repair (`RepairUnit` — 28 HP/s up to 50% HP):
        //     Directly patch nearby friendly/ally wounded Tanks that aren't already docking at a
        //     Factory, keeping a strict 38t safety buffer from enemy 54t Tank cannons!
        let allow_field_tank_repair = !approaching_t2 && (engineers.len() >= 2 || has_factory);
        if allow_field_tank_repair {
            let max_rep_r = if eng_idx + 1 == engineers.len() && engineers.len() >= 3 {
                42.0
            } else {
                24.0
            };
            let best_wounded_tank = obs
                .my_units
                .iter()
                .chain(obs.ally_units.iter())
                .filter(|t| {
                    t.kind == UnitKind::Tank
                        && !t.is_docked()
                        && t.hp < t.max_hp * 0.495
                        && !mem.docking_units.contains(&t.id)
                        && dist_sq(eng.x, eng.z, t.x, t.z) <= max_rep_r * max_rep_r
                        && !obs.enemy_units.iter().any(|e| {
                            let r = match e.kind {
                                UnitKind::Tank => 38.0,
                                UnitKind::Helicopter => 25.0,
                                UnitKind::Infantry => 20.5,
                                UnitKind::Engineer => return false,
                            };
                            dist_sq(e.x, e.z, t.x, t.z) < r * r
                        })
                })
                .min_by(|a, b| {
                    let sa = (a.hp / a.max_hp.max(1.0)) * 20.0 + dist_sq(eng.x, eng.z, a.x, a.z).sqrt();
                    let sb = (b.hp / b.max_hp.max(1.0)) * 20.0 + dist_sq(eng.x, eng.z, b.x, b.z).sqrt();
                    sa.total_cmp(&sb)
                });
            if let Some(wt) = best_wounded_tank {
                if (!eng.is_busy && eng_since >= 18) || eng_since >= 48 {
                    tank_repair_batches.entry(wt.id).or_default().push(eng.id);
                }
                assigned.insert(eng.id);
                continue;
            }
        }

        // 5. Persistent Forward Combat-Support Field-Repair & Salvage Staging for 3rd idle Engineer:
        //    Stage safely 34t behind our attacking Tank vanguard (outside 54t enemy Tank cannons!)
        //    so our Engineer survives AND immediately scoops wrecks after fights!
        if has_factory
            && !approaching_t2
            && !mem.intel.own_under_attack
            && engineers.len() >= 3
            && eng_idx + 1 == engineers.len()
        {
            let attacking_tanks_eng: Vec<ObservedUnit> = obs
                .my_units
                .iter()
                .copied()
                .filter(|u| u.kind == UnitKind::Tank && !u.is_docked() && mem.is_attacker(u.id))
                .collect();
            let tn = attacking_tanks_eng.len();
            let vanguard = vanguard_tank_centroid(&attacking_tanks_eng, opp_x, opp_z);
            let wounded_staging_tank = obs.my_units.iter().find(|u| {
                u.kind == UnitKind::Tank
                    && !mem.is_attacker(u.id)
                    && u.hp < u.max_hp * 0.55
            });
            let (raw_fx, raw_fz) = if let Some(wt) = wounded_staging_tank {
                (wt.x, wt.z)
            } else if let Some((tcx, tcz)) = vanguard.filter(|_| tn >= 2) {
                let dx = home_x - tcx;
                let dz = home_z - tcz;
                let d = (dx * dx + dz * dz).sqrt().max(1.0);
                (
                    (tcx + (dx / d) * 34.0).clamp(8.0, obs.map_width as f32 - 8.0),
                    (tcz + (dz / d) * 34.0).clamp(8.0, obs.map_height as f32 - 8.0),
                )
            } else {
                let cx = obs.map_width as f32 * 0.5;
                let cz = obs.map_height as f32 * 0.5;
                (
                    (home_x * 0.72 + cx * 0.28).clamp(8.0, obs.map_width as f32 - 8.0),
                    (home_z * 0.72 + cz * 0.28).clamp(8.0, obs.map_height as f32 - 8.0),
                )
            };
            let dh = dist_sq(home_x, home_z, raw_fx, raw_fz).sqrt();
            let do_ = dist_sq(opp_x, opp_z, raw_fx, raw_fz).sqrt();
            // Follow behind our attacking Tank force even across midfield when >= 2 Tanks hold the front
            // so we claim mid-map & enemy-side 200-cr Tank wrecks AND field-repair damaged Tanks!
            if dh + 6.0 <= do_ || tn >= 2 || wounded_staging_tank.is_some() {
                let (sx, sz) = obs.find_nearest_fair_passable(UnitKind::Engineer, raw_fx, raw_fz, 6);
                let safe_spot = !obs.enemy_units.iter().any(|e| {
                    let r = if e.kind == UnitKind::Tank { 36.0 } else { 24.0 };
                    e.kind != UnitKind::Engineer && dist_sq(e.x, e.z, sx, sz) < r * r
                });
                if safe_spot
                    && dist_sq(eng.x, eng.z, sx, sz) > 12.0 * 12.0
                    && ((!eng.is_busy && eng_since >= 28)
                        || (eng_since >= 75 && !mem.moved_near_recently(eng.id, sx, sz, 10.0)))
                {
                    out_cmds.push((
                        CommandPriority::Housekeeping,
                        PlayerCommand::Move {
                            player_id: obs.player_id,
                            unit_ids: vec![eng.id],
                            x: sx,
                            z: sz,
                            shift_queue: false,
                        },
                    ));
                }
                assigned.insert(eng.id);
                continue;
            }
        }

        // 6. Return other idle Engineers safely home after finishing distant salvage
        if !eng.is_busy && eng_since >= 80 && dist_sq(eng.x, eng.z, home_x, home_z) > 22.0 * 22.0 {
            return_home_ids.push(eng.id);
        }
    }

    for (bid, (prio, eids)) in repair_batches {
        out_cmds.push((
            prio,
            PlayerCommand::RepairOrAssist {
                player_id: obs.player_id,
                engineer_ids: eids,
                building_id: bid,
                shift_queue: false,
            },
        ));
    }

    for (tid, eids) in tank_repair_batches {
        out_cmds.push((
            CommandPriority::TacticalMicro,
            PlayerCommand::RepairUnit {
                player_id: obs.player_id,
                engineer_ids: eids,
                unit_id: tid,
                shift_queue: false,
            },
        ));
    }

    if !prestage_move_ids.is_empty() {
        if let Some((px, pz)) = prestage_pos {
            let (sx, sz) = obs.find_nearest_fair_passable(UnitKind::Engineer, px, pz, 6);
            out_cmds.push((
                CommandPriority::TacticalMicro,
                PlayerCommand::Move {
                    player_id: obs.player_id,
                    unit_ids: prestage_move_ids,
                    x: sx,
                    z: sz,
                    shift_queue: false,
                },
            ));
        }
    }

    if !auto_mode_ids.is_empty() {
        let rx = (home_x * 0.85 + (obs.map_width as f32 * 0.5) * 0.15)
            .clamp(8.0, obs.map_width as f32 - 8.0);
        let rz = (home_z * 0.85 + (obs.map_height as f32 * 0.5) * 0.15)
            .clamp(8.0, obs.map_height as f32 - 8.0);
        out_cmds.push((
            CommandPriority::Housekeeping,
            PlayerCommand::EngineerAutoMode {
                player_id: obs.player_id,
                engineer_ids: auto_mode_ids,
                auto_repair: true,
                auto_reclaim: true,
                reclaim_center_x: rx,
                reclaim_center_z: rz,
                reclaim_radius: 58.0,
            },
        ));
    }

    if !return_home_ids.is_empty() {
        let (sx, sz) = obs.find_nearest_fair_passable(UnitKind::Engineer, home_x, home_z, 8);
        out_cmds.push((
            CommandPriority::Housekeeping,
            PlayerCommand::Move {
                player_id: obs.player_id,
                unit_ids: return_home_ids,
                x: sx,
                z: sz,
                shift_queue: false,
            },
        ));
    }
}

/// Runs Infantry micro:
/// - Civilian building evacuation (`Ungarrison`) before collapse + reclaiming idle garrisons
/// - Dedicated early scout (discovers enemy base & build order, then camps as forward observer)
/// - Forest + Fortify (~5x EHP stealth ambush!) defensive perimeter
/// - Forward spotter offset laterally from Tank line (unlocks 20..24 tile Tank shelling!)
/// - Anti-Air focus fire (44.4 DPS vs Helicopters) + anti-crush emergency Fortify
/// - Batched spread `FormationMove` concaves
pub fn micro_infantry(
    obs: &BotObservation<'_>,
    mem: &mut TacticalMemory,
    out_cmds: &mut Vec<(CommandPriority, PlayerCommand)>,
) {
    let (home_x, home_z) = mem.home(obs);

    // 0. Check friendly-garrisoned civilian buildings for collapse evacuation or reclaiming idle units
    let has_pushing_tanks = obs
        .my_units
        .iter()
        .filter(|u| u.kind == UnitKind::Tank && mem.is_attacker(u.id))
        .count()
        >= 2;
    let has_garrisoned_mine = obs
        .my_units
        .iter()
        .any(|u| u.kind == UnitKind::Infantry && u.is_garrisoned());
    if has_garrisoned_mine {
        for civ in &obs.civilian_buildings {
            if civ.team != obs.team_id || civ.garrison_count == 0 {
                continue;
            }
            // Only ungarrison if one of OUR Infantry is actually inside this building
            let civ_rad = (civ.footprint_x.max(civ.footprint_z) as f32) * 0.5;
            let inside_r = civ_rad + 3.0;
            let my_inside = obs.my_units.iter().any(|u| {
                u.kind == UnitKind::Infantry
                    && u.is_garrisoned()
                    && dist_sq(u.x, u.z, civ.x, civ.z) < inside_r * inside_r
            });
            if !my_inside {
                continue;
            }
            // Rescue before building collapses (avoids 75% HP ejection penalty!)
            if civ.hp < civ.max_hp * 0.35 {
                out_cmds.push((
                    CommandPriority::CriticalSurvival,
                    PlayerCommand::Ungarrison {
                        player_id: obs.player_id,
                        building_id: civ.id,
                    },
                ));
                continue;
            }
            // Reclaim stale garrisons once Factory is online OR if our base/Factory is under fire
            // while no enemy is inside this garrison's actual 16t rifle reach!
            let rifle_r = 17.0 + civ_rad;
            let no_enemies_in_rifle = !obs
                .enemy_units
                .iter()
                .any(|e| dist_sq(e.x, e.z, civ.x, civ.z) < rifle_r * rifle_r);
            let base_needs_help = (mem.intel.own_under_attack || !mem.bldg_under_fire_until.is_empty())
                && no_enemies_in_rifle;
            let no_enemies_near = !obs
                .enemy_units
                .iter()
                .any(|e| dist_sq(e.x, e.z, civ.x, civ.z) < (28.0 + civ_rad).powi(2))
                && !obs
                    .enemy_buildings
                    .iter()
                    .any(|b| dist_sq(b.x, b.z, civ.x, civ.z) < (28.0 + civ_rad).powi(2));
            let has_factory_now = obs
                .my_buildings
                .iter()
                .any(|b| b.kind == BuildingKind::Factory && b.is_complete());
            if ((has_factory_now || has_pushing_tanks) && no_enemies_near && obs.tick % 24 == 0)
                || (base_needs_help && obs.tick % 12 == 0)
            {
                out_cmds.push((
                    CommandPriority::TacticalMicro,
                    PlayerCommand::Ungarrison {
                        player_id: obs.player_id,
                        building_id: civ.id,
                    },
                ));
            }
        }
    }

    let infantry: Vec<ObservedUnit> = obs
        .my_units
        .iter()
        .copied()
        .filter(|u| u.kind == UnitKind::Infantry && !u.is_garrisoned())
        .collect();
    if infantry.is_empty() {
        return;
    }

    // 1. Assign 1 safe natural-arc Derrick sweeper on Infantry #1 (t=28s!) AND 1 stealthed
    //    Hold-Fire enemy-base perimeter observer on Infantry #2 (t=38s!).
    //    Round 7 Fixes:
    //    - NEVER let an early `enemy_inf_rush` permanently disable Derrick sweeping once the rush
    //      is repelled or Factory is complete (fixed d=1 vs 2 loss on TemperateTown B!).
    //    - Allow 1 replacement perimeter observer if #1 dies early before spotting enemy base
    //      (prevents flying blind into 25-Infantry rushes!).
    let has_factory_early = obs
        .my_buildings
        .iter()
        .any(|b| b.kind == BuildingKind::Factory && b.is_complete());
    // Round 11 New Maps: Oil Derrick counts increased across AlpineVillage, UrbanDesert, Farmland!
    // Natural half holds 2-3 (192), 3-4 (256), 4-5 (320) Derricks -> set target to 3/4/5 and
    // dispatch TWO simultaneous opposite-flank Derrick scouts in 1v1 so ALL natural Derricks are
    // discovered in ~40-65s!
    let rush_blocking_scout = !has_factory_early && mem.intel.enemy_rush_advancing;
    let small_map_scout = obs.map_width.min(obs.map_height) <= 210;
    let large_map_scout = obs.map_width.max(obs.map_height) >= 300;
    let target_nat_derricks = if large_map_scout {
        5
    } else if small_map_scout {
        3
    } else {
        4
    };
    let max_derrick_scout_tick = if large_map_scout {
        10800
    } else if small_map_scout {
        6600
    } else {
        8400
    };
    let need_derrick_resweep = mem.scout_unit_id.is_none()
        && mem.intel.owned_derricks < target_nat_derricks
        && obs.tick < max_derrick_scout_tick
        && !mem.intel.own_under_attack
        && !rush_blocking_scout
        && (!mem.early_scout_sent || infantry.len() >= 2);
    if need_derrick_resweep {
        let cand = infantry
            .iter()
            .find(|u| {
                mem.scout_unit_id_2 != Some(u.id)
                    && mem.perimeter_obs_1 != Some(u.id)
                    && !u.is_fortified()
                    && !u.is_fortifying()
                    && !mem.is_attacker(u.id)
            })
            .or_else(|| {
                if infantry.len() >= 3 {
                    infantry.iter().find(|u| {
                        mem.scout_unit_id_2 != Some(u.id)
                            && mem.perimeter_obs_1 != Some(u.id)
                            && !u.is_fortifying()
                            && !mem.is_attacker(u.id)
                    })
                } else {
                    None
                }
            });
        if let Some(cand) = cand {
            mem.scout_unit_id = Some(cand.id);
            if !mem.early_scout_sent {
                mem.scout_waypoint_idx = 0;
                mem.early_scout_sent = true;
            }
        }
    }
    // Second opposite-flank natural Derrick scout in 1v1 (discovers 2nd & 3rd Derricks in half the time!)
    let need_second_scout = !mem.is_2v2()
        && mem.scout_unit_id_2.is_none()
        && !mem.early_scout_2_sent
        && mem.intel.owned_derricks < target_nat_derricks
        && obs.tick < 3600
        && !mem.intel.own_under_attack
        && !rush_blocking_scout
        && infantry.len() >= 2;
    if need_second_scout {
        if let Some(cand) = infantry.iter().find(|u| {
            mem.scout_unit_id != Some(u.id)
                && mem.perimeter_obs_1 != Some(u.id)
                && !u.is_fortified()
                && !u.is_fortifying()
                && !mem.is_attacker(u.id)
        }) {
            mem.scout_unit_id_2 = Some(cand.id);
            mem.scout_waypoint_idx_2 = 0;
            mem.early_scout_2_sent = true;
        }
    }
    // Round 9/11: In 1v1 send perimeter observer on Infantry #3 (after both Derrick scouts leave!);
    // in 2v2 Lead dispatches perimeter observer on Infantry #2 while both teammates cover both flanks!
    let obs_min_inf = if mem.is_2v2() { 2 } else { 3 };
    let allow_obs_slot = !mem.is_2v2() || mem.is_lead_2v2_slot(obs) || obs.tick >= 1100;
    let can_dispatch_obs = allow_obs_slot
        && mem.perimeter_obs_1.is_none()
        && !has_factory_early
        && obs.tick < 2600
        && !mem.intel.own_under_attack
        && ((mem.perimeter_obs_dispatches == 0 && infantry.len() >= obs_min_inf)
            || (mem.perimeter_obs_dispatches == 1
                && !mem.intel.enemy_inf_rush
                && mem.remembered_enemy_buildings.is_empty()
                && infantry.len() >= obs_min_inf + 1));
    if can_dispatch_obs {
        if let Some(cand) = infantry.iter().find(|u| {
            mem.scout_unit_id != Some(u.id)
                && mem.scout_unit_id_2 != Some(u.id)
                && !u.is_fortified()
                && !u.is_fortifying()
                && !mem.is_attacker(u.id)
        }) {
            mem.perimeter_obs_1 = Some(cand.id);
            mem.perimeter_obs_1_sent = true;
            mem.perimeter_obs_dispatches = mem.perimeter_obs_dispatches.saturating_add(1);
        }
    }

    // 1b. Identify a lateral Forward Spotter anchored to our fighting Tank VANGUARD
    //     Round 9: Using vanguard centroid (ignoring fresh reinforcements at home!) ensures the
    //     spotter stays 16-23t ahead of the actual fighting Tanks on 256/320 maps!
    let attacking_tanks: Vec<ObservedUnit> = obs
        .my_units
        .iter()
        .copied()
        .filter(|u| u.kind == UnitKind::Tank && !u.is_docked() && mem.is_attacker(u.id))
        .collect();
    let (opp_x_inf, opp_z_inf) = mem.mirrored_enemy_corner(obs);
    let tank_centroid = vanguard_tank_centroid(&attacking_tanks, opp_x_inf, opp_z_inf);
    let forward_spotter_id = if let Some((tcx, tcz)) = tank_centroid {
        let heli_spotting = obs
            .my_units
            .iter()
            .any(|u| u.kind == UnitKind::Helicopter && dist_sq(u.x, u.z, tcx, tcz) < 42.0 * 42.0);
        if !heli_spotting {
            infantry
                .iter()
                .filter(|u| {
                    mem.is_attacker(u.id)
                        && !u.is_fortified()
                        && !u.is_fortifying()
                        && dist_sq(u.x, u.z, tcx, tcz) < 48.0 * 48.0
                })
                .min_by(|a, b| {
                    dist_sq(a.x, a.z, tcx, tcz).total_cmp(&dist_sq(b.x, b.z, tcx, tcz))
                })
                .map(|u| u.id)
        } else {
            None
        }
    } else {
        None
    };

    // Prepare garrison candidates (healthy neutral/friendly civilian buildings)
    let mut garrison_candidates: BTreeMap<u32, u8> = BTreeMap::new();
    for civ in &obs.civilian_buildings {
        if civ.hp > civ.max_hp * 0.45
            && (civ.team == NEUTRAL_ID || civ.team == obs.team_id)
            && civ.garrison_count < civ.kind.garrison_capacity()
        {
            let slots = civ
                .kind
                .garrison_capacity()
                .saturating_sub(civ.garrison_count)
                .min(4);
            garrison_candidates.insert(civ.id, slots);
        }
    }

    // Track which home forest spots already have an Infantry occupying or heading to them
    let mut forest_spot_used = vec![false; mem.home_forest_spots.len()];
    for (idx, &(fx, fz)) in mem.home_forest_spots.iter().enumerate() {
        if infantry
            .iter()
            .any(|u| dist_sq(u.x, u.z, fx, fz) < 2.8 * 2.8)
        {
            forest_spot_used[idx] = true;
        }
    }

    let mut fortified_count = infantry
        .iter()
        .filter(|u| u.is_fortified() || u.is_fortifying())
        .count();
    let has_factory_inf = obs
        .my_buildings
        .iter()
        .any(|b| b.kind == BuildingKind::Factory && b.is_complete());
    let pre_t2_rush_hold = !has_factory_inf
        && ((mem.intel.enemy_inf_rush && !mem.intel.rush_repelled)
            || mem.intel.enemy_inf_near_base >= 4
            || (obs.tick >= 1600
                && obs.tick < 3400
                && mem.perimeter_obs_1.is_none()
                && mem.remembered_enemy_buildings.is_empty()));
    let max_fortified = if pre_t2_rush_hold {
        // Fortify ~90% of open Barracks-arc defenders vs early Infantry rushes (3x-5x EHP + 1.8x abort!)
        ((infantry.len() as f32 * 0.90).ceil() as usize).clamp(4, 16)
    } else if mem.intel.own_under_attack && mem.intel.enemy_has_air {
        ((infantry.len() as f32 * 0.85).ceil() as usize).clamp(3, 14)
    } else if mem.intel.own_under_attack {
        ((infantry.len() as f32 * 0.65).ceil() as usize).clamp(2, 10)
    } else {
        ((infantry.len() as f32 * 0.40).round() as usize).clamp(2, 8)
    };

    let mut attack_group: Vec<u32> = Vec::new();
    let mut staging_group: Vec<u32> = Vec::new();
    let mut fortify_urgent: Vec<u32> = Vec::new();
    let mut fortify_tactical: Vec<u32> = Vec::new();
    let mut hold_fire_on: Vec<u32> = Vec::new();
    let mut hold_fire_off: Vec<u32> = Vec::new();
    let mut garrison_batches: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
    let mut inf_attack_batches: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
    let mut blast_retreat_ids: Vec<u32> = Vec::new();
    let mut blast_retreat_target: Option<(f32, f32)> = None;
    let inf_staging_target = pick_ground_combat_target(obs, mem, false, false);
    let inf_attack_target = pick_ground_combat_target(obs, mem, false, true);
    let inf_peaceful_staging = !mem.intel.own_under_attack
        && mem.ally_defend_ping.is_none()
        && mem.intel.enemy_capturing_derrick.is_none();

    for inf in &infantry {
        let is_attacker = mem.is_attacker(inf.id);
        let inf_since = mem.ticks_since_order(obs.tick, inf.id);
        let cell_here = obs.terrain.cell_at(inf.x as u32, inf.z as u32);
        let in_forest = cell_here == TerrainCell::Forest;
        let in_cover = in_forest || cell_here == TerrainCell::Crops;

        let nearest_tank_d2 = obs
            .enemy_units
            .iter()
            .filter(|e| e.kind == UnitKind::Tank)
            .map(|e| dist_sq(inf.x, inf.z, e.x, e.z))
            .min_by(f32::total_cmp);
        let nearest_enemy_d2 = obs
            .enemy_units
            .iter()
            .map(|e| dist_sq(inf.x, inf.z, e.x, e.z))
            .min_by(f32::total_cmp);

        // 1. Dedicated early natural-Derrick & tripwire scouts (#1 & 1v1 #2 sweep opposite flanks
        //    simultaneously to discover ALL 2-5 natural Derricks on AlpineVillage/UrbanDesert/Farmland!)
        let is_scout_1 = mem.scout_unit_id == Some(inf.id);
        let is_scout_2 = mem.scout_unit_id_2 == Some(inf.id);
        if is_scout_1 || is_scout_2 {
            let max_scout_tick = if is_scout_2 { 4200 } else { max_derrick_scout_tick };
            let done_derricks = mem.intel.owned_derricks >= target_nat_derricks
                && obs
                    .my_buildings
                    .iter()
                    .any(|b| b.kind == BuildingKind::Factory && b.is_complete());
            if mem.intel.own_under_attack
                || rush_blocking_scout
                || obs.tick > max_scout_tick
                || done_derricks
            {
                if is_scout_1 {
                    mem.scout_unit_id = None;
                } else {
                    mem.scout_unit_id_2 = None;
                }
                if inf.is_hold_fire() {
                    hold_fire_off.push(inf.id);
                }
            } else if let Some(near_e) = obs
                .enemy_units
                .iter()
                .filter(|e| e.kind != UnitKind::Engineer && dist_sq(inf.x, inf.z, e.x, e.z) < 17.5 * 17.5)
                .min_by(|a, b| {
                    dist_sq(inf.x, inf.z, a.x, a.z).total_cmp(&dist_sq(inf.x, inf.z, b.x, b.z))
                })
            {
                // Enemy spotted! Retreat cleanly toward home so we keep our scout alive!
                if is_scout_1 {
                    mem.scout_unit_id = None;
                } else {
                    mem.scout_unit_id_2 = None;
                }
                if inf_since >= 12 {
                    let dx = home_x - near_e.x;
                    let dz = home_z - near_e.z;
                    let d = (dx * dx + dz * dz).sqrt().max(0.5);
                    let rx = (inf.x + (dx / d) * 16.0).clamp(6.0, obs.map_width as f32 - 6.0);
                    let rz = (inf.z + (dz / d) * 16.0).clamp(6.0, obs.map_height as f32 - 6.0);
                    let (sx, sz) = obs.find_nearest_fair_passable(UnitKind::Infantry, rx, rz, 6);
                    out_cmds.push((
                        CommandPriority::CriticalSurvival,
                        PlayerCommand::Move {
                            player_id: obs.player_id,
                            unit_ids: vec![inf.id],
                            x: sx,
                            z: sz,
                            shift_queue: false,
                        },
                    ));
                }
                continue;
            } else {
                let wps = mem.natural_scout_waypoints(obs, is_scout_2);
                let wp_idx = if is_scout_1 {
                    &mut mem.scout_waypoint_idx
                } else {
                    &mut mem.scout_waypoint_idx_2
                };
                // Scout #2 only needs its 3 opposite-flank waypoints (near_b, edge_b, outer_b)
                let wp_limit = if is_scout_2 { 3 } else { wps.len() };
                while *wp_idx < wp_limit {
                    let (wx, wz) = wps[*wp_idx];
                    if dist_sq(inf.x, inf.z, wx, wz) < 15.0 * 15.0
                        || obs.fow_at(wx, wz) != rts_sim::types::FowState::Unexplored
                    {
                        *wp_idx += 1;
                    } else {
                        break;
                    }
                }
                let next_wp: Option<(f32, f32)> = if *wp_idx < wp_limit {
                    Some(wps[*wp_idx])
                } else if is_scout_1 && mem.intel.owned_derricks < target_nat_derricks {
                    // Fallback: scan our half of the map for ANY remaining Unexplored pocket!
                    let (ox, oz) = mem.mirrored_enemy_corner(obs);
                    let mut best_unexp: Option<(f32, f32, f32)> = None;
                    let w = obs.map_width as i32;
                    let h = obs.map_height as i32;
                    for iz in (16..h - 16).step_by(16) {
                        for ix in (16..w - 16).step_by(16) {
                            let fx = ix as f32 + 0.5;
                            let fz = iz as f32 + 0.5;
                            if obs.fow_at(fx, fz) != FowState::Unexplored {
                                continue;
                            }
                            let dh = dist_sq(home_x, home_z, fx, fz).sqrt();
                            let do_ = dist_sq(ox, oz, fx, fz).sqrt();
                            if dh < 34.0 || dh + 10.0 >= do_ {
                                continue;
                            }
                            if !obs.terrain.is_terrain_passable(UnitKind::Infantry, fx, fz) {
                                continue;
                            }
                            let d_inf = dist_sq(inf.x, inf.z, fx, fz).sqrt();
                            let score = dh * 0.55 + d_inf * 0.45;
                            if best_unexp.is_none_or(|b| score < b.0) {
                                best_unexp = Some((score, fx, fz));
                            }
                        }
                    }
                    best_unexp.map(|(_, x, z)| (x, z))
                } else {
                    None
                };
                if let Some((sx, sz)) = next_wp {
                    let already_en_route = inf.is_busy && mem.moved_near_recently(inf.id, sx, sz, 5.0);
                    if (!inf.is_busy && inf_since >= 18) || (!already_en_route && inf_since >= 85) || inf_since >= 165 {
                        out_cmds.push((
                            CommandPriority::ArmyMovement,
                            PlayerCommand::Move {
                                player_id: obs.player_id,
                                unit_ids: vec![inf.id],
                                x: sx,
                                z: sz,
                                shift_queue: false,
                            },
                        ));
                    }
                    continue;
                } else if is_scout_1 {
                    mem.scout_unit_id = None;
                } else {
                    mem.scout_unit_id_2 = None;
                }
            }
        }

        // 1b. Stealthed Hold-Fire Enemy-Base Perimeter Observer (`perimeter_obs_1`):
        //     Round 7: Uses `HoldFire(true)` + Forest watch tiles (`3.2t` stealth detect, `27.0t`
        //     vision!) to act as an invisible radar over the enemy base without firing stray shots
        //     and dying! Releases HoldFire immediately upon recall or close ambush (`< 5.5t`).
        let is_obs_1 = mem.perimeter_obs_1 == Some(inf.id);
        let is_obs_2 = mem.perimeter_obs_2 == Some(inf.id);
        if is_obs_1 || is_obs_2 {
            let no_rush_recall = !mem.intel.enemy_inf_rush && obs.tick > 2800;
            if mem.intel.own_under_attack
                || no_rush_recall
                || obs.tick > 4000
                || has_factory_inf
                || mem.intel.enemy_has_armor
            {
                if is_obs_1 {
                    mem.perimeter_obs_1 = None;
                } else {
                    mem.perimeter_obs_2 = None;
                }
                if inf.is_hold_fire() {
                    hold_fire_off.push(inf.id);
                }
            } else {
                // Keep HoldFire active so observer never reveals Forest/Crops stealth or pulls rifle aggro!
                if !inf.is_hold_fire() && inf_since >= 20 {
                    hold_fire_on.push(inf.id);
                }
                // Inside Forest invisible beyond 3.2t (kite 7.5t); inside Crops invisible beyond 12t (kite 14.5t)!
                let (ox, oz) = mem.mirrored_enemy_corner(obs);
                let stealthed_on_post = in_cover
                    && inf.is_hold_fire()
                    && dist_sq(inf.x, inf.z, ox, oz) < 44.0 * 44.0;
                let kite_r = if stealthed_on_post {
                    if in_forest { 7.5 } else { 14.5 }
                } else {
                    18.5
                };
                if let Some(near_e) = obs
                    .enemy_units
                    .iter()
                    .filter(|e| e.kind != UnitKind::Engineer && dist_sq(inf.x, inf.z, e.x, e.z) < kite_r * kite_r)
                    .min_by(|a, b| {
                        dist_sq(inf.x, inf.z, a.x, a.z).total_cmp(&dist_sq(inf.x, inf.z, b.x, b.z))
                    })
                {
                    let far_from_enemy_base = dist_sq(inf.x, inf.z, ox, oz) > 58.0 * 58.0;
                    let nearby_hostiles = obs
                        .enemy_units
                        .iter()
                        .filter(|e| e.kind != UnitKind::Engineer && dist_sq(inf.x, inf.z, e.x, e.z) < 20.0 * 20.0)
                        .count();
                    if far_from_enemy_base && nearby_hostiles == 1 {
                        // NEVER let a single mid-map enemy scout herd our observer back home!
                        if inf_since >= 8 {
                            let to_ex = ox - inf.x;
                            let to_ez = oz - inf.z;
                            let te_len = (to_ex * to_ex + to_ez * to_ez).sqrt().max(1.0);
                            let fx = to_ex / te_len;
                            let fz = to_ez / te_len;
                            let px = -fz;
                            let pz = fx;
                            let side = if (near_e.x - inf.x) * px + (near_e.z - inf.z) * pz >= 0.0 {
                                -1.0
                            } else {
                                1.0
                            };
                            let rx = (inf.x + fx * 10.0 + px * side * 14.0)
                                .clamp(6.0, obs.map_width as f32 - 6.0);
                            let rz = (inf.z + fz * 10.0 + pz * side * 14.0)
                                .clamp(6.0, obs.map_height as f32 - 6.0);
                            let (sx, sz) = obs.find_nearest_fair_passable(UnitKind::Infantry, rx, rz, 6);
                            out_cmds.push((
                                CommandPriority::CriticalSurvival,
                                PlayerCommand::Move {
                                    player_id: obs.player_id,
                                    unit_ids: vec![inf.id],
                                    x: sx,
                                    z: sz,
                                    shift_queue: false,
                                },
                            ));
                        }
                        continue;
                    }
                    // Near enemy base or >=2 hostiles: kite 12.5t away + 24-tick hold!
                    mem.obs_kite_until.insert(inf.id, obs.tick + 24);
                    if inf_since >= 12 {
                        let dx = inf.x - near_e.x;
                        let dz = inf.z - near_e.z;
                        let d = (dx * dx + dz * dz).sqrt().max(0.5);
                        let hx_dir = home_x - inf.x;
                        let hz_dir = home_z - inf.z;
                        let hd = (hx_dir * hx_dir + hz_dir * hz_dir).sqrt().max(1.0);
                        let kx = (dx / d) * 0.65 + (hx_dir / hd) * 0.35;
                        let kz = (dz / d) * 0.65 + (hz_dir / hd) * 0.35;
                        let kl = (kx * kx + kz * kz).sqrt().max(0.5);
                        let rx = (inf.x + (kx / kl) * 12.5).clamp(6.0, obs.map_width as f32 - 6.0);
                        let rz = (inf.z + (kz / kl) * 12.5).clamp(6.0, obs.map_height as f32 - 6.0);
                        let (sx, sz) = obs.find_nearest_fair_passable(UnitKind::Infantry, rx, rz, 6);
                        out_cmds.push((
                            CommandPriority::CriticalSurvival,
                            PlayerCommand::Move {
                                player_id: obs.player_id,
                                unit_ids: vec![inf.id],
                                x: sx,
                                z: sz,
                                shift_queue: false,
                            },
                        ));
                    }
                    continue;
                } else if mem
                    .obs_kite_until
                    .get(&inf.id)
                    .is_some_and(|&until| obs.tick < until)
                {
                    continue;
                } else if stealthed_on_post && !inf.is_moving() {
                    // Hold rock-steady inside Forest stealth watching enemy base!
                    continue;
                // Round 8: Fixed flank side per dispatch (no 12s mid-map zig-zagging!).
                // Dispatch #1 skirts +flank cleanly; if #1 dies, Dispatch #2 skirts -flank!
                } else {
                    let flank_sign = if mem.is_2v2() && !mem.is_lead_2v2_slot(obs) {
                        -1.0
                    } else if mem.perimeter_obs_dispatches % 2 == 1 {
                        1.0
                    } else {
                        -1.0
                    };
                    let d_opp = dist_sq(inf.x, inf.z, ox, oz).sqrt();
                    let lat_mag = if d_opp > 68.0 { 34.0 } else { 18.0 };
                    let lat = if is_obs_1 { lat_mag * flank_sign } else { -lat_mag * flank_sign };
                    let (wx, wz) = mem.perimeter_watch_point(obs, lat);
                    let already_walking = inf.is_busy && mem.moved_near_recently(inf.id, wx, wz, 5.5);
                    if dist_sq(inf.x, inf.z, wx, wz) > 6.5 * 6.5
                        && ((!inf.is_busy && inf_since >= 22)
                            || (!already_walking && inf_since >= 85)
                            || inf_since >= 165)
                    {
                        out_cmds.push((
                            CommandPriority::ArmyMovement,
                            PlayerCommand::Move {
                                player_id: obs.player_id,
                                unit_ids: vec![inf.id],
                                x: wx,
                                z: wz,
                                shift_queue: false,
                            },
                        ));
                    }
                    continue;
                }
            }
        }

        // Strict Safety: any non-observer Infantry MUST NEVER remain stuck on HoldFire!
        // Round 11: Removed per-tick HoldFire toggling on moving forward spotters (eliminates 50-190
        // wasted HF commands per match!).
        if inf.is_hold_fire() {
            hold_fire_off.push(inf.id);
        }

        // 2. Fortify management (Round 10 `dac20ca` auto-packs up on Move/FormationMove/Garrison).
        //    Round 11 CRITICAL FIX: Check ACTUAL weapon range (16.5t Rifles vs Inf, 30t Bazookas vs
        //    Tank/Heli)! Previously `nearest_enemy_d2 < 27.5^2` + `hold_defensive_post` FROZE our
        //    fortified home Infantry while an enemy Infantry 19t away killed our Factory & 20 Engineers!
        if inf.is_fortified() || inf.is_fortifying() {
            let tank_or_heli_near = obs.enemy_units.iter().any(|e| {
                matches!(e.kind, UnitKind::Tank | UnitKind::Helicopter)
                    && dist_sq(inf.x, inf.z, e.x, e.z) < 30.0 * 30.0
            });
            let enemy_inf_in_rifle = obs.enemy_units.iter().any(|e| {
                matches!(e.kind, UnitKind::Infantry | UnitKind::Engineer)
                    && dist_sq(inf.x, inf.z, e.x, e.z) < 16.5 * 16.5
            });
            let enemy_bldg_in_bazooka = is_attacker
                && obs.enemy_buildings.iter().any(|b| {
                    b.kind.is_production() && dist_sq(inf.x, inf.z, b.x, b.z) < 28.0 * 28.0
                });
            let contested_civ_in_bazooka = obs.civilian_buildings.iter().any(|c| {
                c.team != obs.team_id
                    && mem.contested_civ_buildings.contains_key(&c.id)
                    && dist_sq(inf.x, inf.z, c.x, c.z)
                        < (28.0 + (c.footprint_x.max(c.footprint_z) as f32) * 0.5).powi(2)
            });
            let enemy_in_weapon_range = tank_or_heli_near
                || enemy_inf_in_rifle
                || enemy_bldg_in_bazooka
                || contested_civ_in_bazooka;
            let near_home = dist_sq(inf.x, inf.z, home_x, home_z) < 30.0 * 30.0;
            let base_raided_out_of_range =
                (mem.intel.own_under_attack || !mem.bldg_under_fire_until.is_empty())
                    && !enemy_in_weapon_range;
            // Keep cover+Fortify home guards dug in when peaceful, EXCEPT unpack immediately if
            // a raider is attacking our base/Factory outside our rifle reach or ally needs help!
            let hold_defensive_post = !is_attacker
                && (near_home || in_cover)
                && !mem.intel.ally_under_attack
                && !base_raided_out_of_range;
            let should_unpack = !enemy_in_weapon_range && !hold_defensive_post;
            if !should_unpack {
                continue;
            }
            fortified_count = fortified_count.saturating_sub(1);
        }

        // 2a. Emergency anti-armor & anti-air Fortify (with `inf_since >= 16` APM guard!)
        let tank_in_bazooka = nearest_tank_d2.is_some_and(|d2| d2 <= 27.8 * 27.8);
        let heli_in_aa = obs.enemy_units.iter().any(|e| {
            e.kind == UnitKind::Helicopter && dist_sq(inf.x, inf.z, e.x, e.z) <= 28.2 * 28.2
        });
        if tank_in_bazooka || heli_in_aa {
            if inf_since >= 16 {
                fortify_urgent.push(inf.id);
                fortified_count += 1;
            }
            continue;
        }

        // 2b. Defensive Fortify: dig in inside Forest/Crops cover or on open Barracks-arc wall!
        //     Round 11: Add `inf_since >= 24` cooldown to slash `Frt` APM spam by ~80%!
        let close_rifle_swarm = obs
            .enemy_units
            .iter()
            .filter(|e| e.kind == UnitKind::Infantry && dist_sq(inf.x, inf.z, e.x, e.z) < 15.5 * 15.5)
            .count()
            >= 4;
        let near_home = dist_sq(inf.x, inf.z, home_x, home_z) < 32.0 * 32.0;
        let base_raided_elsewhere = (mem.intel.own_under_attack || !mem.bldg_under_fire_until.is_empty())
            && nearest_enemy_d2.is_none_or(|d2| d2 > 16.5 * 16.5);
        let forest_ambush =
            !is_attacker && in_cover && near_home && !inf.is_moving() && !base_raided_elsewhere;
        let base_defense_hold = !is_attacker
            && near_home
            && !close_rifle_swarm
            && !base_raided_elsewhere
            && (nearest_enemy_d2.is_some_and(|d2| d2 <= 16.5 * 16.5)
                || (pre_t2_rush_hold
                    && !inf.is_moving()
                    && dist_sq(inf.x, inf.z, home_x, home_z) >= 6.5 * 6.5));
        let proactive_guard = !is_attacker
            && near_home
            && !close_rifle_swarm
            && !base_raided_elsewhere
            && !inf.is_moving()
            && fortified_count < 3
            && dist_sq(inf.x, inf.z, home_x, home_z) > 10.0 * 10.0;

        if (forest_ambush || base_defense_hold || proactive_guard)
            && fortified_count < max_fortified
            && inf_since >= 24
        {
            fortify_tactical.push(inf.id);
            fortified_count += 1;
            continue;
        }

        // 2c. Send idle home-defending Infantry into nearby Forest/Crops cover spots!
        if !is_attacker
            && !in_cover
            && !base_raided_elsewhere
            && !mem.home_forest_spots.is_empty()
            && nearest_enemy_d2.is_none_or(|d2| d2 > 18.0 * 18.0)
        {
            if let Some((spot_idx, &(fx, fz))) = mem
                .home_forest_spots
                .iter()
                .enumerate()
                .filter(|(idx, _)| !forest_spot_used[*idx])
                .min_by(|(_, a), (_, b)| {
                    dist_sq(inf.x, inf.z, a.0, a.1).total_cmp(&dist_sq(inf.x, inf.z, b.0, b.1))
                })
            {
                forest_spot_used[spot_idx] = true;
                if (!inf.is_busy && inf_since >= 20)
                    || (inf_since >= 60 && !mem.moved_near_recently(inf.id, fx, fz, 2.0))
                {
                    out_cmds.push((
                        CommandPriority::TacticalMicro,
                        PlayerCommand::Move {
                            player_id: obs.player_id,
                            unit_ids: vec![inf.id],
                            x: fx,
                            z: fz,
                            shift_queue: false,
                        },
                    ));
                }
                continue;
            }
        }

        // 3. Anti-Air Interception (Round 6: Rifles NO LONGER shoot Helicopters!
        //    Bazookas at 28.0 range require Fortified or 3.0s stationary; step into 23t range
        //    only if Heli is outside 28.2t AA envelope, then 2a immediately fortifies!)
        if let Some(heli_target) = obs
            .enemy_units
            .iter()
            .filter(|e| {
                e.kind == UnitKind::Helicopter
                    && dist_sq(inf.x, inf.z, e.x, e.z) > 27.5 * 27.5
                    && dist_sq(inf.x, inf.z, e.x, e.z) < 42.0 * 42.0
            })
            .min_by(|a, b| {
                dist_sq(inf.x, inf.z, a.x, a.z).total_cmp(&dist_sq(inf.x, inf.z, b.x, b.z))
            })
        {
            if (!inf.is_busy && inf_since >= 22) || inf_since >= 55 {
                let dx = heli_target.x - inf.x;
                let dz = heli_target.z - inf.z;
                let d = (dx * dx + dz * dz).sqrt().max(1.0);
                let tx = (heli_target.x - (dx / d) * 23.0).clamp(5.0, obs.map_width as f32 - 5.0);
                let tz = (heli_target.z - (dz / d) * 23.0).clamp(5.0, obs.map_height as f32 - 5.0);
                let (sx, sz) = obs.find_nearest_fair_passable(UnitKind::Infantry, tx, tz, 6);
                out_cmds.push((
                    CommandPriority::TacticalMicro,
                    PlayerCommand::Move {
                        player_id: obs.player_id,
                        unit_ids: vec![inf.id],
                        x: sx,
                        z: sz,
                        shift_queue: false,
                    },
                ));
            }
            continue;
        }

        // 4. Conditional near-home civilian garrisoning ONLY when actually defending an early
        //    Infantry rush (never let UrbanDesert houses swallow our Derrick scouts & screen!).
        let allow_garrison = !has_factory_inf
            && !is_attacker
            && (pre_t2_rush_hold || mem.intel.enemy_inf_near_base >= 4)
            && infantry.len() >= 4
            && !(mem.intel.enemy_rush_advancing && mem.intel.enemy_inf_near_base >= 6);
        let garr_range = if pre_t2_rush_hold { 30.0 } else { 24.0 };
        let home_garr_r = if pre_t2_rush_hold { 38.0 } else { 34.0 };
        if allow_garrison && (!inf.is_busy || !inf.is_moving()) && inf_since >= 22 {
            if let Some(civ) = obs
                .civilian_buildings
                .iter()
                .filter(|c| {
                    garrison_candidates.get(&c.id).copied().unwrap_or(0) > 0
                        && dist_sq(home_x, home_z, c.x, c.z) < home_garr_r * home_garr_r
                        && dist_sq(inf.x, inf.z, c.x, c.z) < garr_range * garr_range
                })
                .min_by(|a, b| {
                    dist_sq(inf.x, inf.z, a.x, a.z).total_cmp(&dist_sq(inf.x, inf.z, b.x, b.z))
                })
            {
                if let Some(slots) = garrison_candidates.get_mut(&civ.id) {
                    *slots = slots.saturating_sub(1);
                }
                garrison_batches.entry(civ.id).or_default().push(inf.id);
                continue;
            }
        }

        // 5. Deep Forward Spotter for 54-Tile Attacking Tanks!
        //    Advance 20-23 tiles AHEAD of Tank centroid (offset laterally from firing corridor)
        //    so Infantry's 27.0 vision reveals enemy Tanks & Buildings at 45..52t for our Tanks!
        if forward_spotter_id == Some(inf.id) {
            if let Some((tcx, tcz)) = tank_centroid {
                let (obj_x, obj_z) = pick_ground_combat_target(obs, mem, true, true);
                let dx = obj_x - tcx;
                let dz = obj_z - tcz;
                let d = (dx * dx + dz * dz).sqrt().max(1.0);
                if d > 22.0 && d < 95.0 {
                    let fwd_x = dx / d;
                    let fwd_z = dz / d;
                    let side = if (obs.player_id as u32 + inf.id) % 2 == 0 { 1.0 } else { -1.0 };
                    let lat_x = -fwd_z * side;
                    let lat_z = fwd_x * side;
                    let lead = (d - 22.0).clamp(16.0, 23.0);
                    let raw_x = (tcx + fwd_x * lead + lat_x * 8.5).clamp(6.0, obs.map_width as f32 - 6.0);
                    let raw_z = (tcz + fwd_z * lead + lat_z * 8.5).clamp(6.0, obs.map_height as f32 - 6.0);
                    let (sx, sz) = obs.find_nearest_fair_passable(UnitKind::Infantry, raw_x, raw_z, 6);
                    if dist_sq(inf.x, inf.z, sx, sz) > 4.0 * 4.0
                        && ((!inf.is_busy && inf_since >= 22)
                            || (inf_since >= 46 && !mem.moved_near_recently(inf.id, sx, sz, 4.0)))
                    {
                        out_cmds.push((
                            CommandPriority::TacticalMicro,
                            PlayerCommand::Move {
                                player_id: obs.player_id,
                                unit_ids: vec![inf.id],
                                x: sx,
                                z: sz,
                                shift_queue: false,
                            },
                        ));
                    }
                    continue;
                }
            }
        }

        // 6. Clear explosive blast zone (< 6.5 tiles of sieged enemy building when Tanks/Helis fire)
        if let Some(eb) = obs.enemy_buildings.iter().find(|b| {
            b.kind.is_production()
                && dist_sq(inf.x, inf.z, b.x, b.z) < 6.5 * 6.5
                && obs
                    .my_units
                    .iter()
                    .chain(obs.ally_units.iter())
                    .any(|a| {
                        matches!(a.kind, UnitKind::Tank | UnitKind::Helicopter)
                            && dist_sq(a.x, a.z, b.x, b.z) < 28.0 * 28.0
                    })
        }) {
            if inf_since >= 22 {
                blast_retreat_ids.push(inf.id);
                if blast_retreat_target.is_none() {
                    blast_retreat_target =
                        Some(siege_arc_point(obs, eb.x, eb.z, home_x, home_z, 11.5, true));
                }
            }
            continue;
        }

        // 7. Bazooka siege on enemy production buildings OR home-camping contested civilian bunkers!
        if !is_attacker && !mem.contested_civ_buildings.is_empty() {
            if let Some(civ) = obs
                .civilian_buildings
                .iter()
                .filter(|c| {
                    c.team != obs.team_id
                        && mem.contested_civ_buildings.contains_key(&c.id)
                        && dist_sq(home_x, home_z, c.x, c.z) < 46.0 * 46.0
                })
                .min_by(|a, b| {
                    dist_sq(inf.x, inf.z, a.x, a.z).total_cmp(&dist_sq(inf.x, inf.z, b.x, b.z))
                })
            {
                let civ_rad = (civ.footprint_x.max(civ.footprint_z) as f32) * 0.5;
                let d = dist_sq(inf.x, inf.z, civ.x, civ.z).sqrt();
                if d <= 26.5 + civ_rad && d >= 16.5 + civ_rad {
                    if inf_since >= 20 {
                        fortify_tactical.push(inf.id);
                        fortified_count += 1;
                    }
                } else if (!inf.is_busy && inf_since >= 24) || inf_since >= 60 {
                    inf_attack_batches.entry(civ.id).or_default().push(inf.id);
                }
                continue;
            }
        }
        if is_attacker && nearest_enemy_d2.is_none_or(|d2| d2 > 18.0 * 18.0) {
            if let Some(eb) = obs
                .enemy_buildings
                .iter()
                .filter(|b| {
                    if !b.kind.is_production() || dist_sq(inf.x, inf.z, b.x, b.z) >= 52.0 * 52.0 {
                        return false;
                    }
                    !obs.my_units.iter().chain(obs.ally_units.iter()).any(|a| {
                        a.kind == UnitKind::Tank && dist_sq(a.x, a.z, b.x, b.z) < 52.0 * 52.0
                    })
                })
                .min_by(|a, b| {
                    dist_sq(inf.x, inf.z, a.x, a.z).total_cmp(&dist_sq(inf.x, inf.z, b.x, b.z))
                })
            {
                let d2 = dist_sq(inf.x, inf.z, eb.x, eb.z);
                if d2 <= 26.5 * 26.5 {
                    fortify_tactical.push(inf.id);
                    fortified_count += 1;
                } else if (!inf.is_busy && inf_since >= 35) || inf_since >= 80 {
                    inf_attack_batches.entry(eb.id).or_default().push(inf.id);
                }
                continue;
            }
        }

        // 8. Collect mobile Infantry for coordinated attack wave or defensive staging concave
        //    Round 9 (100 APM): Skip redundant staging FormationMove when already parked at staging!
        if is_attacker {
            let already_marching = inf.is_moving()
                && mem.moved_near_recently(inf.id, inf_attack_target.0, inf_attack_target.1, 6.5);
            if (!inf.is_busy && inf_since >= 36) || (!already_marching && inf_since >= 110) || inf_since >= 160 {
                attack_group.push(inf.id);
            }
        } else {
            let parked_at_staging = inf_peaceful_staging
                && !inf.is_moving()
                && dist_sq(inf.x, inf.z, inf_staging_target.0, inf_staging_target.1) <= 10.5 * 10.5;
            if !parked_at_staging && ((!inf.is_busy && inf_since >= 40) || inf_since >= 120) {
                staging_group.push(inf.id);
            }
        }
    }

    // Emit batched Infantry commands with calibrated priorities
    if !fortify_urgent.is_empty() {
        out_cmds.push((
            CommandPriority::CriticalSurvival,
            PlayerCommand::Fortify {
                player_id: obs.player_id,
                unit_ids: fortify_urgent,
                enable: Some(true),
                shift_queue: false,
            },
        ));
    }
    if !fortify_tactical.is_empty() {
        out_cmds.push((
            CommandPriority::TacticalMicro,
            PlayerCommand::Fortify {
                player_id: obs.player_id,
                unit_ids: fortify_tactical,
                enable: Some(true),
                shift_queue: false,
            },
        ));
    }
    if !hold_fire_off.is_empty() {
        out_cmds.push((
            CommandPriority::CriticalSurvival,
            PlayerCommand::HoldFire {
                player_id: obs.player_id,
                unit_ids: hold_fire_off,
                enable: Some(false),
            },
        ));
    }
    if !hold_fire_on.is_empty() {
        out_cmds.push((
            CommandPriority::TacticalMicro,
            PlayerCommand::HoldFire {
                player_id: obs.player_id,
                unit_ids: hold_fire_on,
                enable: Some(true),
            },
        ));
    }
    for (bid, uids) in garrison_batches {
        out_cmds.push((
            CommandPriority::TacticalMicro,
            PlayerCommand::Garrison {
                player_id: obs.player_id,
                unit_ids: uids,
                building_id: bid,
                shift_queue: false,
            },
        ));
    }
    for (tid, uids) in inf_attack_batches {
        out_cmds.push((
            CommandPriority::TacticalMicro,
            PlayerCommand::AttackEntity {
                player_id: obs.player_id,
                unit_ids: uids,
                target_id: tid,
                shift_queue: false,
            },
        ));
    }
    if !blast_retreat_ids.is_empty() {
        if let Some((bx, bz)) = blast_retreat_target {
            out_cmds.push((
                CommandPriority::TacticalMicro,
                PlayerCommand::Move {
                    player_id: obs.player_id,
                    unit_ids: blast_retreat_ids,
                    x: bx,
                    z: bz,
                    shift_queue: false,
                },
            ));
        }
    }

    if !attack_group.is_empty() {
        let (tx, tz) = pick_ground_combat_target(obs, mem, false, true);
        if attack_group.len() >= 2 && !obs.enemy_units.is_empty() {
            let (cx, cz) = unit_group_centroid(&infantry, &attack_group, home_x, home_z);
            let dx = tx - cx;
            let dz = tz - cz;
            let d = (dx * dx + dz * dz).sqrt().max(1.0);
            let facing = dz.atan2(dx);
            let (fx, fz) = if d > 13.0 && d < 36.0 {
                let raw_x = (tx - (dx / d) * 11.8).clamp(5.0, obs.map_width as f32 - 5.0);
                let raw_z = (tz - (dz / d) * 11.8).clamp(5.0, obs.map_height as f32 - 5.0);
                obs.find_nearest_fair_passable(UnitKind::Infantry, raw_x, raw_z, 6)
            } else {
                (tx, tz)
            };
            out_cmds.push((
                CommandPriority::ArmyMovement,
                PlayerCommand::FormationMove {
                    player_id: obs.player_id,
                    unit_ids: attack_group,
                    center_x: fx,
                    center_z: fz,
                    facing_rad: facing,
                    spacing: 2.9,
                    shift_queue: false,
                },
            ));
        } else {
            out_cmds.push((
                CommandPriority::ArmyMovement,
                PlayerCommand::Move {
                    player_id: obs.player_id,
                    unit_ids: attack_group,
                    x: tx,
                    z: tz,
                    shift_queue: false,
                },
            ));
        }
    }

    if !staging_group.is_empty() {
        let (tx, tz) = pick_ground_combat_target(obs, mem, false, false);
        // When defending our base against an Infantry rush, form a spread defensive arc BETWEEN
        // our Barracks and the incoming threat instead of walking individually into the enemy!
        let (fx, fz, facing) = if mem.intel.own_under_attack {
            let dx = tx - home_x;
            let dz = tz - home_z;
            let d = (dx * dx + dz * dz).sqrt().max(1.0);
            let stand = (d - 12.0).clamp(9.0, 17.0);
            let rx = (home_x + (dx / d) * stand).clamp(5.0, obs.map_width as f32 - 5.0);
            let rz = (home_z + (dz / d) * stand).clamp(5.0, obs.map_height as f32 - 5.0);
            let (px, pz) = obs.find_nearest_fair_passable(UnitKind::Infantry, rx, rz, 6);
            (px, pz, dz.atan2(dx))
        } else {
            (tx, tz, (tz - home_z).atan2(tx - home_x))
        };

        if staging_group.len() >= 2 {
            out_cmds.push((
                CommandPriority::ArmyMovement,
                PlayerCommand::FormationMove {
                    player_id: obs.player_id,
                    unit_ids: staging_group,
                    center_x: fx,
                    center_z: fz,
                    facing_rad: facing,
                    spacing: 3.0,
                    shift_queue: false,
                },
            ));
        } else {
            out_cmds.push((
                CommandPriority::ArmyMovement,
                PlayerCommand::Move {
                    player_id: obs.player_id,
                    unit_ids: staging_group,
                    x: fx,
                    z: fz,
                    shift_queue: false,
                },
            ));
        }
    }
}

/// Runs Tank micro:
/// - Anti-Bazooka kiting (cannon 24 vs Bazooka 13!)
/// - Safe opportunistic Tank Crush on isolated unfortified Infantry/Engineers
/// - Stationary fire discipline (eliminates `+0.09` moving-spread penalty!)
/// - High-value focus-fire (snipe repairing Engineers & lowest-HP enemy Tanks)
/// - Scrap denial (crush enemy-side 200-325 cr scrap piles when safe!)
/// - Wide standoff `FormationMove` concaves (4.6 spacing -> zero FF LoF blocking!)
pub fn micro_tanks(
    obs: &BotObservation<'_>,
    mem: &mut TacticalMemory,
    params: &Params,
    out_cmds: &mut Vec<(CommandPriority, PlayerCommand)>,
) {
    let tanks: Vec<ObservedUnit> = obs
        .my_units
        .iter()
        .copied()
        .filter(|u| u.kind == UnitKind::Tank)
        .collect();
    if tanks.is_empty() {
        return;
    }

    let (home_x, home_z) = mem.home(obs);
    let (opp_x, opp_z) = mem.mirrored_enemy_corner(obs);
    let mut attack_tanks: Vec<u32> = Vec::new();
    let mut staging_tanks: Vec<u32> = Vec::new();
    let mut tank_attack_batches: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
    let mut eng_snipe_claimed: BTreeSet<u32> = BTreeSet::new();
    let mut factory_load: BTreeMap<u32, usize> = BTreeMap::new();
    let friendly_factories: Vec<&ObservedBuilding> = obs
        .my_buildings
        .iter()
        .chain(obs.ally_buildings.iter())
        .filter(|b| {
            b.kind == BuildingKind::Factory
                && b.is_complete()
                && b.hp >= b.max_hp * 0.55
                && !obs
                    .enemy_units
                    .iter()
                    .any(|e| e.kind != UnitKind::Engineer && dist_sq(e.x, e.z, b.x, b.z) < 16.0 * 16.0)
        })
        .collect();
    // Round 10: Track Factory bay occupancy as load (not a binary lock!) so distant wounded Tanks
    // (>22t away = 4s+ drive) can start driving home while the currently docked Tank finishes its
    // 2-4s 70 HP/s repair!
    for b in &friendly_factories {
        if b.is_repairing_unit() {
            *factory_load.entry(b.id).or_insert(0) += 1;
        }
    }
    for t in &tanks {
        if !t.is_docked() && mem.docking_units.contains(&t.id) {
            if let Some(fac) = friendly_factories.iter().min_by(|a, b| {
                dist_sq(t.x, t.z, a.x, a.z).total_cmp(&dist_sq(t.x, t.z, b.x, b.z))
            }) {
                if dist_sq(t.x, t.z, fac.x, fac.z) < 50.0 * 50.0 {
                    *factory_load.entry(fac.id).or_insert(0) += 1;
                }
            }
        }
    }

    // Compute SHARED primary enemy Tank target across full 54.0-tile cannon range.
    // Round 9 2v2: Use combined friendly (own + ally) Tank centroid so BOTH teammates focus-fire
    // the EXACT SAME lowest-HP enemy Tank simultaneously!
    let field_tanks: Vec<&ObservedUnit> = tanks.iter().filter(|t| !t.is_docked()).collect();
    let team_tank_iter = field_tanks.iter().copied().chain(
        obs.ally_units
            .iter()
            .filter(|u| u.kind == UnitKind::Tank && !u.is_docked()),
    );
    let mut t_cx_sum = 0.0_f32;
    let mut t_cz_sum = 0.0_f32;
    let mut t_cnt = 0usize;
    for t in team_tank_iter {
        t_cx_sum += t.x;
        t_cz_sum += t.z;
        t_cnt += 1;
    }
    let (all_tank_cx, all_tank_cz) = if t_cnt == 0 {
        (home_x, home_z)
    } else {
        (t_cx_sum / t_cnt as f32, t_cz_sum / t_cnt as f32)
    };
    let tank_staging_target = pick_ground_combat_target(obs, mem, true, false);
    let tank_attack_target = pick_ground_combat_target(obs, mem, true, true);
    let tank_peaceful_staging = !mem.intel.own_under_attack
        && mem.ally_defend_ping.is_none()
        && mem.intel.enemy_capturing_derrick.is_none();
    let shared_focus_tank_id: Option<u32> = obs
        .enemy_units
        .iter()
        .filter(|e| {
            e.kind == UnitKind::Tank
                && !is_pos_in_smoke(&obs.smoke_clouds, e.x, e.z)
                && field_tanks
                    .iter()
                    .any(|t| dist_sq(t.x, t.z, e.x, e.z) < 51.5 * 51.5)
        })
        .min_by(|a, b| {
            // Round 11: Penalize edge-retreating/docking enemy Tanks (> 48t from centroid) so we
            // don't chase a retreating Tank into enemy Bazookas while closer enemy Tanks shoot us!
            let da = dist_sq(all_tank_cx, all_tank_cz, a.x, a.z).sqrt();
            let db = dist_sq(all_tank_cx, all_tank_cz, b.x, b.z).sqrt();
            let edge_a = if da > 48.0 { 22.0 } else { 0.0 };
            let edge_b = if db > 48.0 { 22.0 } else { 0.0 };
            let sa = (a.hp / a.max_hp.max(1.0)) * 52.0 + da * 0.55 + edge_a;
            let sb = (b.hp / b.max_hp.max(1.0)) * 52.0 + db * 0.55 + edge_b;
            sa.total_cmp(&sb)
        })
        .map(|e| e.id);

    for tank in &tanks {
        // 0. Never interrupt a Tank currently docked inside a Factory repairing at 70 HP/s!
        if tank.is_docked() {
            continue;
        }
        let is_attacker = mem.is_attacker(tank.id);
        let tank_since = mem.ticks_since_order(obs.tick, tank.id);

        // 0b. Keep a Tank walking to Factory dock on task unless healed or Factory died!
        if mem.docking_units.contains(&tank.id) {
            if tank.hp >= tank.max_hp * 0.90 || friendly_factories.is_empty() {
                mem.docking_units.remove(&tank.id);
            } else {
                if !tank.is_busy && tank_since >= 45 {
                    if let Some(fac) = friendly_factories
                        .iter()
                        .filter(|f| {
                            let load = factory_load.get(&f.id).copied().unwrap_or(0);
                            load == 0 || (load == 1 && dist_sq(tank.x, tank.z, f.x, f.z) > 20.0 * 20.0)
                        })
                        .min_by(|a, b| {
                            let sa = (factory_load.get(&a.id).copied().unwrap_or(0) as f32) * 35.0
                                + dist_sq(tank.x, tank.z, a.x, a.z).sqrt();
                            let sb = (factory_load.get(&b.id).copied().unwrap_or(0) as f32) * 35.0
                                + dist_sq(tank.x, tank.z, b.x, b.z).sqrt();
                            sa.total_cmp(&sb)
                        })
                    {
                        *factory_load.entry(fac.id).or_insert(0) += 1;
                        out_cmds.push((
                            CommandPriority::CriticalSurvival,
                            PlayerCommand::RepairAtBuilding {
                                player_id: obs.player_id,
                                unit_ids: vec![tank.id],
                                building_id: fac.id,
                                shift_queue: false,
                            },
                        ));
                    } else {
                        mem.docking_units.remove(&tank.id);
                    }
                }
                continue;
            }
        }

        let nearest_enemy_tank = obs
            .enemy_units
            .iter()
            .filter(|e| e.kind == UnitKind::Tank && dist_sq(tank.x, tank.z, e.x, e.z) < 53.5 * 53.5)
            .min_by(|a, b| {
                dist_sq(tank.x, tank.z, a.x, a.z).total_cmp(&dist_sq(tank.x, tank.z, b.x, b.z))
            });
        let enemy_tank_near = nearest_enemy_tank.is_some();

        // 0c. Round 7 Smoke-Cloud Evasion: if an enemy SmokeCall blinds our Tank (clamps vision &
        //     combat to 3.5t!), immediately step 10.5t out of the smoke cloud to restore 54t fire!
        if let Some(cloud) = obs.smoke_clouds.iter().find(|c| {
            c.remaining_sec > 2.0 && dist_sq(tank.x, tank.z, c.x, c.z) <= c.radius * c.radius
        }) {
            if tank_since >= 16 {
                let mut dx = home_x - cloud.x;
                let mut dz = home_z - cloud.z;
                let d = (dx * dx + dz * dz).sqrt();
                if d < 0.5 {
                    dx = 1.0;
                    dz = 0.0;
                } else {
                    dx /= d;
                    dz /= d;
                }
                let step = cloud.radius + 4.5;
                let raw_x = (cloud.x + dx * step).clamp(5.0, obs.map_width as f32 - 5.0);
                let raw_z = (cloud.z + dz * step).clamp(5.0, obs.map_height as f32 - 5.0);
                let (kx, kz) = obs.find_nearest_fair_passable(UnitKind::Tank, raw_x, raw_z, 8);
                let facing = nearest_enemy_tank.map_or_else(
                    || (opp_z - kz).atan2(opp_x - kx),
                    |et| (et.z - kz).atan2(et.x - kx),
                );
                out_cmds.push((
                    CommandPriority::CriticalSurvival,
                    PlayerCommand::FormationMove {
                        player_id: obs.player_id,
                        unit_ids: vec![tank.id],
                        center_x: kx,
                        center_z: kz,
                        facing_rad: facing,
                        spacing: 4.5,
                        shift_queue: false,
                    },
                ));
            }
            continue;
        }

        // 0d. Round 11 Calibrated Factory Dock Repair (`RepairAtBuilding`, 70 HP/s to 100% HP!):
        //     - Staging / regrouping Tanks (`!is_attacker && !enemy_tank_near`): dock any wounded
        //       Tank (< 75% HP) with pipelining so regrouped waves roll out at 100% HP!
        //     - NEVER peel an attacking Tank off a push across the map at 68% HP!
        //     - Active combat (`enemy_tank_near`): ONLY pull critically wounded Tanks (`< 45%` HP)
        //       when safe (`d_et >= 34t` or healthy closer Tank) AND `field_tanks.len() >= 2` AND
        //       strictly `load == 0` (at most 1 Tank leaving the fight per Factory!).
        let map_diag = ((obs.map_width * obs.map_width + obs.map_height * obs.map_height) as f32).sqrt();
        let near_free_fac = !enemy_tank_near
            && friendly_factories.iter().any(|f| {
                factory_load.get(&f.id).copied().unwrap_or(0) == 0
                    && dist_sq(tank.x, tank.z, f.x, f.z) <= 85.0 * 85.0
            });
        let want_dock_staging = !enemy_tank_near
            && ((!is_attacker && tank.hp < tank.max_hp * 0.76)
                || (is_attacker && near_free_fac && tank.hp < tank.max_hp * 0.56));
        let safe_combat_disengage = if let Some(et) = nearest_enemy_tank {
            let d_et = dist_sq(tank.x, tank.z, et.x, et.z).sqrt();
            let healthy_tank_closer = field_tanks
                .iter()
                .copied()
                .chain(
                    obs.ally_units
                        .iter()
                        .filter(|u| u.kind == UnitKind::Tank && !u.is_docked()),
                )
                .any(|o| {
                    o.id != tank.id
                        && o.hp > tank.max_hp * 0.56
                        && dist_sq(o.x, o.z, et.x, et.z) + 4.0 < d_et * d_et
                });
            (d_et >= 36.0 && field_tanks.len() >= 2)
                || healthy_tank_closer
                || d_et >= 40.0
        } else {
            true
        };
        let want_dock_combat = tank.hp < tank.max_hp * params.combat_dock_hp && safe_combat_disengage;
        if (want_dock_staging || want_dock_combat) && !friendly_factories.is_empty() {
            let max_fac_r = if want_dock_staging {
                (map_diag * 0.88).max(150.0)
            } else {
                (map_diag * 0.80).max(150.0)
            };
            if let Some(fac) = friendly_factories
                .iter()
                .filter(|f| {
                    let d2 = dist_sq(tank.x, tank.z, f.x, f.z);
                    let load = factory_load.get(&f.id).copied().unwrap_or(0);
                    let allow_pipeline = want_dock_staging && load == 1 && d2 > 28.0 * 28.0;
                    d2 <= max_fac_r * max_fac_r && (load == 0 || allow_pipeline)
                })
                .min_by(|a, b| {
                    let sa = (factory_load.get(&a.id).copied().unwrap_or(0) as f32) * 40.0
                        + dist_sq(tank.x, tank.z, a.x, a.z).sqrt();
                    let sb = (factory_load.get(&b.id).copied().unwrap_or(0) as f32) * 40.0
                        + dist_sq(tank.x, tank.z, b.x, b.z).sqrt();
                    sa.total_cmp(&sb)
                })
            {
                *factory_load.entry(fac.id).or_insert(0) += 1;
                if tank_since >= 12 {
                    let prio = if want_dock_combat {
                        CommandPriority::CriticalSurvival
                    } else {
                        CommandPriority::TacticalMicro
                    };
                    out_cmds.push((
                        prio,
                        PlayerCommand::RepairAtBuilding {
                            player_id: obs.player_id,
                            unit_ids: vec![tank.id],
                            building_id: fac.id,
                            shift_queue: false,
                        },
                    ));
                }
                continue;
            }
        }

        // 1. Round 6 Anti-Bazooka Kiting (`CriticalSurvival`):
        //    Tank cannon 54.0 range vs Infantry Bazooka 28.0 range (requires Fortified or 3.0s stationary)!
        //    Kite outside 28.0t Bazookas to 33.5t — STILL 20 tiles inside our 54t Tank cannon!
        //    CRITICAL: NEVER turn our 1.65x REAR ARMOR toward an enemy Tank (< 53.5t) just to dodge
        //    1 Infantry; when enemy Tanks are present, use FormationMove facing the enemy Tank!
        let mut threat_sum_x = 0.0_f32;
        let mut threat_sum_z = 0.0_f32;
        let mut close_baz_cnt = 0usize;
        for e in &obs.enemy_units {
            if e.kind == UnitKind::Infantry && !e.is_garrisoned() {
                let d2 = dist_sq(tank.x, tank.z, e.x, e.z);
                let baz_ready = e.is_fortified() || !e.is_moving();
                if (baz_ready && d2 < 27.8 * 27.8) || d2 < 16.0 * 16.0 {
                    threat_sum_x += e.x;
                    threat_sum_z += e.z;
                    close_baz_cnt += 1;
                }
            }
        }
        // Check enemy-garrisoned / contested civilian buildings inside 28.0t Bazooka range too
        // (scaled by per-building footprint_x/footprint_z for 6x6 CivilianBlock & 8x8 CivilianTower!)
        for civ in &obs.civilian_buildings {
            let civ_rad = (civ.footprint_x.max(civ.footprint_z) as f32) * 0.5;
            let baz_r = 27.8 + civ_rad;
            if civ.team != obs.team_id
                && mem.contested_civ_buildings.contains_key(&civ.id)
                && dist_sq(tank.x, tank.z, civ.x, civ.z) < baz_r * baz_r
            {
                threat_sum_x += civ.x;
                threat_sum_z += civ.z;
                close_baz_cnt += 2;
            }
        }

        // Round 11 Directional-Armor Discipline: NEVER turn 1.65x REAR armor to enemy Tanks
        // (< 53.5t) just to kite Bazookas! Standing with 0.65x front armor gives 2.54x higher EHP!
        let should_kite_inf = !enemy_tank_near && close_baz_cnt >= 1;
        if should_kite_inf {
            if tank_since >= 16 {
                let ex = threat_sum_x / (close_baz_cnt as f32);
                let ez = threat_sum_z / (close_baz_cnt as f32);
                let away_x = tank.x - ex;
                let away_z = tank.z - ez;
                let ad = (away_x * away_x + away_z * away_z).sqrt().max(0.5);
                let raw_x = (ex + (away_x / ad) * 33.5).clamp(5.0, obs.map_width as f32 - 5.0);
                let raw_z = (ez + (away_z / ad) * 33.5).clamp(5.0, obs.map_height as f32 - 5.0);
                let (kx, kz) = obs.find_nearest_fair_passable(UnitKind::Tank, raw_x, raw_z, 8);
                let face_to = nearest_enemy_tank.map_or((ex, ez), |et| (et.x, et.z));
                let facing = (face_to.1 - kz).atan2(face_to.0 - kx);
                out_cmds.push((
                    CommandPriority::CriticalSurvival,
                    PlayerCommand::FormationMove {
                        player_id: obs.player_id,
                        unit_ids: vec![tank.id],
                        center_x: kx,
                        center_z: kz,
                        facing_rad: facing,
                        spacing: 4.5,
                        shift_queue: false,
                    },
                ));
            }
            continue;
        }

        // 1b. Round 6 Directional-Armor-Safe Wounded Tank Pullback (`CriticalSurvival`):
        //     Enemy Tanks now shoot 54.0t and REAR armor takes 1.65x (2.54x vs Front 0.65x)!
        //     ONLY pull a wounded Tank (< 40% HP) out of range if it is ALREADY at >= 35.0t
        //     (so it can escape 54.0t cannon range in ~3s and reach our auto-repair Engineer!)
        //     OR if healthy ally Tanks hold closer to the enemy. NEVER expose 1.65x rear armor
        //     at 18-30t where you'll die before escaping!
        let in_sticky_pullback = mem
            .wounded_retreat_until
            .get(&tank.id)
            .is_some_and(|&until| obs.tick < until);
        if tank.hp < tank.max_hp * params.wounded_pullback_hp && (enemy_tank_near || in_sticky_pullback) {
            if let Some(et) = nearest_enemy_tank {
                let d_et = dist_sq(tank.x, tank.z, et.x, et.z).sqrt();
                let healthy_tank_closer = tanks
                    .iter()
                    .chain(
                        obs.ally_units
                            .iter()
                            .filter(|u| u.kind == UnitKind::Tank && !u.is_docked()),
                    )
                    .any(|o| {
                        o.id != tank.id
                            && o.hp > tank.max_hp * 0.55
                            && dist_sq(o.x, o.z, et.x, et.z) + 4.0 < d_et * d_et
                    });
                if (d_et >= 42.0 || (healthy_tank_closer && d_et >= 34.0)) && d_et < 55.5 {
                    mem.wounded_retreat_until.insert(tank.id, obs.tick + 70);
                    if tank_since >= 14 {
                        let dx = tank.x - et.x;
                        let dz = tank.z - et.z;
                        let d = d_et.max(0.5);
                        let target_r = (d_et + 18.0).clamp(48.0, 58.0);
                        let rx = (et.x + (dx / d) * target_r).clamp(5.0, obs.map_width as f32 - 5.0);
                        let rz = (et.z + (dz / d) * target_r).clamp(5.0, obs.map_height as f32 - 5.0);
                        let (kx, kz) = obs.find_nearest_fair_passable(UnitKind::Tank, rx, rz, 8);
                        out_cmds.push((
                            CommandPriority::CriticalSurvival,
                            PlayerCommand::FormationMove {
                                player_id: obs.player_id,
                                unit_ids: vec![tank.id],
                                center_x: kx,
                                center_z: kz,
                                facing_rad: (et.z - kz).atan2(et.x - kx),
                                spacing: 4.5,
                                shift_queue: false,
                            },
                        ));
                    }
                    continue;
                }
            }
        }

        // 2. Ultra-Safe Opportunistic Tank Crush (ONLY isolated single unfortified Engineer/Infantry
        //    very close < 9.5t when NO enemy Tanks or Bazookas are nearby!)
        let can_safely_crush = tank.hp >= tank.max_hp * 0.72 && !enemy_tank_near && close_baz_cnt == 0;
        let crush_victim = if can_safely_crush {
            obs.enemy_units
                .iter()
                .filter(|e| {
                    let d2 = dist_sq(tank.x, tank.z, e.x, e.z);
                    if !matches!(e.kind, UnitKind::Infantry | UnitKind::Engineer)
                        || e.is_fortified()
                        || e.is_fortifying()
                        || e.is_garrisoned()
                        || d2 >= 9.5 * 9.5
                        || !obs.terrain.is_terrain_passable(UnitKind::Tank, e.x, e.z)
                    {
                        return false;
                    }
                    let hostile_inf_around = obs
                        .enemy_units
                        .iter()
                        .filter(|o| {
                            o.kind == UnitKind::Infantry
                                && !o.is_garrisoned()
                                && dist_sq(o.x, o.z, e.x, e.z) < 28.0 * 28.0
                        })
                        .count();
                    hostile_inf_around < 2
                })
                .min_by(|a, b| {
                    let sa = dist_sq(tank.x, tank.z, a.x, a.z).sqrt()
                        * if a.kind == UnitKind::Engineer { 0.55 } else { 1.0 };
                    let sb = dist_sq(tank.x, tank.z, b.x, b.z).sqrt()
                        * if b.kind == UnitKind::Engineer { 0.55 } else { 1.0 };
                    sa.total_cmp(&sb)
                })
        } else {
            None
        };

        if let Some(victim) = crush_victim {
            let dx = victim.x - tank.x;
            let dz = victim.z - tank.z;
            let d = (dx * dx + dz * dz).sqrt().max(0.5);
            let retrack_cd = if d < 8.0 { 8 } else { 14 };
            if tank_since >= retrack_cd {
                let mut target = (victim.x, victim.z);
                for over in [2.2_f32, 1.3, 0.7] {
                    let ox = (victim.x + (dx / d) * over).clamp(4.0, obs.map_width as f32 - 4.0);
                    let oz = (victim.z + (dz / d) * over).clamp(4.0, obs.map_height as f32 - 4.0);
                    if obs.terrain.is_terrain_passable(UnitKind::Tank, ox, oz) {
                        target = (ox, oz);
                        break;
                    }
                }
                out_cmds.push((
                    CommandPriority::TacticalMicro,
                    PlayerCommand::Move {
                        player_id: obs.player_id,
                        unit_ids: vec![tank.id],
                        x: target.0,
                        z: target.1,
                        shift_queue: false,
                    },
                ));
            }
            continue;
        }

        // 3. Clear explosive blast zone (< 6.0 tiles of enemy building while allies siege it)
        if let Some(eb) = obs.enemy_buildings.iter().find(|b| {
            b.kind.is_production()
                && dist_sq(tank.x, tank.z, b.x, b.z) < 6.0 * 6.0
                && obs
                    .my_units
                    .iter()
                    .chain(obs.ally_units.iter())
                    .any(|a| {
                        a.id != tank.id
                            && matches!(a.kind, UnitKind::Tank | UnitKind::Helicopter)
                            && dist_sq(a.x, a.z, b.x, b.z) < 52.0 * 52.0
                    })
        }) {
            if tank_since >= 20 {
                let (bx, bz) = siege_arc_point(obs, eb.x, eb.z, home_x, home_z, 34.0, false);
                out_cmds.push((
                    CommandPriority::TacticalMicro,
                    PlayerCommand::Move {
                        player_id: obs.player_id,
                        unit_ids: vec![tank.id],
                        x: bx,
                        z: bz,
                        shift_queue: false,
                    },
                ));
            }
            continue;
        }

        // 4. Round 6 54-Tile Synchronized Focus Fire (`AttackEntity` stops Tanks at 52.0t!):
        //    - Live-visible targets inside 52.0t HALT our Tanks immediately (0 moving spread!)
        //      and synchronize all cannons onto `shared_focus_tank_id` -> fast Lanchester kills!
        //    - NEVER waste Tank shells on Fortified Infantry (0.095x dmg = 9.3 dmg/shell!).
        let prio_unit = obs
            .enemy_units
            .iter()
            .filter(|e| {
                let d2 = dist_sq(tank.x, tank.z, e.x, e.z);
                if d2 > 53.6 * 53.6 {
                    return false;
                }
                // Don't issue long-range AttackEntity into a smoke cloud (would drive Tank to 3.5t!)
                if d2 > 7.0 * 7.0 && is_pos_in_smoke(&obs.smoke_clouds, e.x, e.z) {
                    return false;
                }
                match e.kind {
                    UnitKind::Tank => true,
                    UnitKind::Engineer => {
                        !eng_snipe_claimed.contains(&e.id)
                            && (!enemy_tank_near || (e.is_working() && d2 < 46.0 * 46.0))
                    }
                    UnitKind::Infantry => {
                        // Only focus unfortified Infantry if no enemy Tanks OR enemy Buildings in range
                        !enemy_tank_near
                            && !e.is_fortified()
                            && !e.is_garrisoned()
                            && !obs.enemy_buildings.iter().any(|b| {
                                b.kind.is_production() && dist_sq(tank.x, tank.z, b.x, b.z) < 52.5 * 52.5
                            })
                    }
                    UnitKind::Helicopter => false,
                }
            })
            .min_by(|a, b| {
                let score = |e: &ObservedUnit| -> f32 {
                    let d = dist_sq(tank.x, tank.z, e.x, e.z).sqrt();
                    match e.kind {
                        UnitKind::Tank => {
                            let shared_bonus = if shared_focus_tank_id == Some(e.id) {
                                -35.0
                            } else {
                                0.0
                            };
                            (e.hp / e.max_hp.max(1.0)) * 42.0 + d * 0.35 + shared_bonus
                        }
                        UnitKind::Engineer => {
                            if enemy_tank_near {
                                d * 0.65 + 45.0
                            } else {
                                d * 0.35 + 5.0
                            }
                        }
                        UnitKind::Infantry => d * 0.50 + 60.0,
                        UnitKind::Helicopter => 999.0,
                    }
                };
                score(a).total_cmp(&score(b))
            });
        if let Some(target) = prio_unit {
            if target.kind == UnitKind::Engineer {
                eng_snipe_claimed.insert(target.id);
            }
            let same_target = mem.last_attack_target.get(&tank.id) == Some(&target.id);
            let need_reissue = if same_target && (tank.is_busy || tank.is_shooting()) {
                tank_since >= 60
            } else {
                (!tank.is_busy && tank_since >= 10) || tank_since >= 16
            };
            if need_reissue {
                tank_attack_batches
                    .entry(target.id)
                    .or_default()
                    .push(tank.id);
            }
            continue;
        }

        // 5. Direct 54-Tile Siege Focus-Fire on Halved-HP Enemy Production Buildings!
        //    Round 6: Barracks = 2000 HP, Helipad = 2500 HP, Factory = 3000 HP!
        //    Tank shells deal 142 dmg vs buildings at 54t range (`stop_r = 52.0` on live-visible!)
        //    -> 4 Tanks delete a Factory in ~12 seconds from OUTSIDE 28t enemy Bazookas!!
        let siege_bldg = obs
            .enemy_buildings
            .iter()
            .filter(|b| {
                let d2 = dist_sq(tank.x, tank.z, b.x, b.z);
                if d2 > 7.0 * 7.0 && is_pos_in_smoke(&obs.smoke_clouds, b.x, b.z) {
                    return false;
                }
                let finishing_blow = b.hp < b.max_hp * 0.50;
                b.kind.is_production()
                    && d2 < 52.5 * 52.5
                    && (finishing_blow || !enemy_tank_near)
            })
            .min_by(|a, b| {
                let score = |x: &ObservedBuilding| -> f32 {
                    let kind_bias = match x.kind {
                        BuildingKind::Factory => -12.0,
                        BuildingKind::Helipad => -8.0,
                        _ => 0.0,
                    };
                    dist_sq(tank.x, tank.z, x.x, x.z).sqrt() * 0.45
                        + (x.hp / x.max_hp.max(1.0)) * 36.0
                        + kind_bias
                };
                score(a).total_cmp(&score(b))
            });

        if let Some(bldg) = siege_bldg {
            let same_bldg = mem.last_attack_target.get(&tank.id) == Some(&bldg.id);
            let need_reissue = if same_bldg && (tank.is_busy || tank.is_shooting()) {
                tank_since >= 75
            } else {
                (!tank.is_busy && tank_since >= 20) || tank_since >= 36
            };
            if need_reissue {
                tank_attack_batches
                    .entry(bldg.id)
                    .or_default()
                    .push(tank.id);
            }
            continue;
        }

        // 6. Stationary Fire Sweet-Spot Discipline (29.0..52.5t):
        //    If Tank is ALREADY stationary at optimal standoff of a visible non-fortified enemy,
        //    let it fire stationary (zero moving spread penalty!).
        if !tank.is_moving() {
            let in_sweet_spot = obs.enemy_units.iter().any(|e| {
                if e.kind.is_air() || (e.kind == UnitKind::Infantry && e.is_fortified()) {
                    return false;
                }
                let d2 = dist_sq(tank.x, tank.z, e.x, e.z);
                d2 >= 28.5 * 28.5 && d2 <= 52.5 * 52.5
            });
            if in_sweet_spot {
                continue;
            }
        }

        // 7. Demolish ONLY confirmed enemy-garrisoned (`contested_civ_buildings`) civilian buildings
        //    from 52t cannon standoff — NEVER waste 25s shelling empty 4500-HP UrbanDesert towers!
        if !enemy_tank_near && close_baz_cnt == 0 && !mem.contested_civ_buildings.is_empty() {
            let contested_civ = obs
                .civilian_buildings
                .iter()
                .filter(|c| {
                    c.team != obs.team_id
                        && mem.contested_civ_buildings.contains_key(&c.id)
                        && dist_sq(tank.x, tank.z, c.x, c.z) < 52.5 * 52.5
                })
                .min_by(|a, b| {
                    let sa = dist_sq(tank.x, tank.z, a.x, a.z).sqrt() * 0.55
                        + (a.hp / a.max_hp.max(1.0)) * 45.0;
                    let sb = dist_sq(tank.x, tank.z, b.x, b.z).sqrt() * 0.55
                        + (b.hp / b.max_hp.max(1.0)) * 45.0;
                    sa.total_cmp(&sb)
                });
            if let Some(civ) = contested_civ {
                if (!tank.is_busy && tank_since >= 28) || tank_since >= 62 {
                    tank_attack_batches
                        .entry(civ.id)
                        .or_default()
                        .push(tank.id);
                }
                continue;
            }
        }

        // 8. Scrap Denial: crush genuinely enemy-side scrap (closer to enemy base than home,
        //    no friendly Engineer within 38 tiles) to deny rivals +200..325 cr free Tanks!
        if !enemy_tank_near
            && close_baz_cnt == 0
            && !obs
                .enemy_units
                .iter()
                .any(|e| e.kind != UnitKind::Engineer && dist_sq(tank.x, tank.z, e.x, e.z) < 26.0 * 26.0)
        {
            if let Some(scrap) = obs
                .visible_scrap
                .iter()
                .filter(|s| {
                    let d_home_sq = dist_sq(home_x, home_z, s.x, s.z);
                    let d_opp_sq = dist_sq(opp_x, opp_z, s.x, s.z);
                    let home_safe_r = (obs.map_width.min(obs.map_height) as f32 * 0.41).max(78.0);
                    s.credit_value >= 180
                        && dist_sq(tank.x, tank.z, s.x, s.z) < 24.0 * 24.0
                        && d_home_sq > home_safe_r * home_safe_r
                        && d_opp_sq < d_home_sq * 0.85
                        && obs.terrain.is_terrain_passable(UnitKind::Tank, s.x, s.z)
                        && !obs
                            .my_units
                            .iter()
                            .chain(obs.ally_units.iter())
                            .any(|a| a.kind == UnitKind::Engineer && dist_sq(a.x, a.z, s.x, s.z) < 38.0 * 38.0)
                })
                .min_by(|a, b| {
                    dist_sq(tank.x, tank.z, a.x, a.z).total_cmp(&dist_sq(tank.x, tank.z, b.x, b.z))
                })
            {
                if tank_since >= 24 {
                    let dx = scrap.x - tank.x;
                    let dz = scrap.z - tank.z;
                    let d = (dx * dx + dz * dz).sqrt().max(0.5);
                    let ox = (scrap.x + (dx / d) * 1.6).clamp(4.0, obs.map_width as f32 - 4.0);
                    let oz = (scrap.z + (dz / d) * 1.6).clamp(4.0, obs.map_height as f32 - 4.0);
                    out_cmds.push((
                        CommandPriority::TacticalMicro,
                        PlayerCommand::Move {
                            player_id: obs.player_id,
                            unit_ids: vec![tank.id],
                            x: ox,
                            z: oz,
                            shift_queue: false,
                        },
                    ));
                }
                continue;
            }
        }

        // 8b. Anti-Air Escort Leash: when facing pure Air (no enemy armor), Tanks must not outrun
        //     their 28t Fortified Bazooka Infantry umbrella!
        if mem.intel.enemy_has_air
            && !mem.intel.enemy_has_armor
            && is_attacker
            && !enemy_tank_near
            && !obs.enemy_buildings.iter().any(|b| {
                b.kind.is_production() && dist_sq(tank.x, tank.z, b.x, b.z) < 50.0 * 50.0
            })
        {
            let inf_escort_close = obs.my_units.iter().chain(obs.ally_units.iter()).any(|a| {
                a.kind == UnitKind::Infantry
                    && !a.is_garrisoned()
                    && dist_sq(a.x, a.z, tank.x, tank.z) < 22.0 * 22.0
            });
            if !inf_escort_close {
                if let Some(escort) = obs
                    .my_units
                    .iter()
                    .filter(|a| {
                        a.kind == UnitKind::Infantry
                            && !a.is_garrisoned()
                            && mem.is_attacker(a.id)
                            && dist_sq(a.x, a.z, tank.x, tank.z) < 52.0 * 52.0
                    })
                    .min_by(|a, b| {
                        dist_sq(a.x, a.z, tank.x, tank.z).total_cmp(&dist_sq(b.x, b.z, tank.x, tank.z))
                    })
                {
                    if tank_since >= 24 {
                        let (ex, ez) =
                            obs.find_nearest_fair_passable(UnitKind::Tank, escort.x, escort.z, 6);
                        out_cmds.push((
                            CommandPriority::ArmyMovement,
                            PlayerCommand::Move {
                                player_id: obs.player_id,
                                unit_ids: vec![tank.id],
                                x: ex,
                                z: ez,
                                shift_queue: false,
                            },
                        ));
                    }
                    continue;
                }
            }
        }

        // 9. Collect mobile Tanks for coordinated wave push or defensive staging.
        //    Round 11: NEVER interrupt marching/firing Tanks with redundant 26-tick FormationMove!
        if is_attacker {
            let already_marching = tank.is_moving()
                && mem.moved_near_recently(tank.id, tank_attack_target.0, tank_attack_target.1, 8.0);
            if (!tank.is_busy && tank_since >= 28)
                || (!already_marching && tank_since >= 65)
                || tank_since >= 155
            {
                attack_tanks.push(tank.id);
            }
        } else {
            let parked_at_staging = tank_peaceful_staging
                && !tank.is_moving()
                && dist_sq(tank.x, tank.z, tank_staging_target.0, tank_staging_target.1) <= 12.5 * 12.5;
            if !parked_at_staging && ((!tank.is_busy && tank_since >= 36) || tank_since >= 115) {
                staging_tanks.push(tank.id);
            }
        }
    }

    for (tid, uids) in tank_attack_batches {
        out_cmds.push((
            CommandPriority::TacticalMicro,
            PlayerCommand::AttackEntity {
                player_id: obs.player_id,
                unit_ids: uids,
                target_id: tid,
                shift_queue: false,
            },
        ));
    }

    if !attack_tanks.is_empty() {
        let (tx, tz) = pick_ground_combat_target(obs, mem, true, true);
        let (cx, cz) = unit_group_centroid(&tanks, &attack_tanks, home_x, home_z);
        let visible_ground_enemy = obs.enemy_units.iter().any(|e| !e.kind.is_air())
            || obs.enemy_buildings.iter().any(|b| b.kind.is_production());
        if visible_ground_enemy {
            let dx = tx - cx;
            let dz = tz - cz;
            let d = (dx * dx + dz * dz).sqrt().max(1.0);
            let has_spotter = obs.my_units.iter().chain(obs.ally_units.iter()).any(|a| {
                (a.kind == UnitKind::Infantry && dist_sq(a.x, a.z, tx, tz) < 26.0 * 26.0)
                    || (a.kind == UnitKind::Helicopter && dist_sq(a.x, a.z, tx, tz) < 38.0 * 38.0)
            });
            let standoff = if has_spotter { 46.0 } else { 29.8 };
            // Round 11: Use `AttackMove` instead of wide `FormationMove` for advancing Tank groups!
            // On dense UrbanDesert streets and AlpineVillage bridges, wide FormationMove split our
            // 6-Tank army across parallel streets and rotated side armor; AttackMove keeps the full
            // column unified and auto-fires the instant any enemy enters 54t range!
            if d > standoff {
                let (ax, az) = if d < 85.0 {
                    let raw_x = (tx - (dx / d) * standoff).clamp(5.0, obs.map_width as f32 - 5.0);
                    let raw_z = (tz - (dz / d) * standoff).clamp(5.0, obs.map_height as f32 - 5.0);
                    obs.find_nearest_fair_passable(UnitKind::Tank, raw_x, raw_z, 8)
                } else {
                    (tx, tz)
                };
                out_cmds.push((
                    CommandPriority::ArmyMovement,
                    PlayerCommand::AttackMove {
                        player_id: obs.player_id,
                        unit_ids: attack_tanks,
                        x: ax,
                        z: az,
                        shift_queue: false,
                    },
                ));
            }
        } else {
            out_cmds.push((
                CommandPriority::ArmyMovement,
                PlayerCommand::AttackMove {
                    player_id: obs.player_id,
                    unit_ids: attack_tanks,
                    x: tx,
                    z: tz,
                    shift_queue: false,
                },
            ));
        }
    }

    if !staging_tanks.is_empty() {
        let (tx, tz) = pick_ground_combat_target(obs, mem, true, false);
        let facing = (tz - home_z).atan2(tx - home_x);
        out_cmds.push((
            CommandPriority::ArmyMovement,
            PlayerCommand::FormationMove {
                player_id: obs.player_id,
                unit_ids: staging_tanks,
                center_x: tx,
                center_z: tz,
                facing_rad: facing,
                spacing: 4.8,
                shift_queue: false,
            },
        ));
    }
}

/// Runs Helicopter micro:
/// - Smart manual Helipad reload (full salvo value, never interrupts active reload hover!)
/// - Instant Anti-AA evasion (never lets 10.5-spd Heli sit inside 16-tile Infantry rifle range!)
/// - True standoff rocket micro (`Move`/`FormationMove` at 19.0 tiles outside 16-tile rifle range!)
/// - Air-to-air interception, anti-armor sniping, and 26-tile forward spotting for Tanks.
pub fn micro_helicopters(
    obs: &BotObservation<'_>,
    mem: &mut TacticalMemory,
    out_cmds: &mut Vec<(CommandPriority, PlayerCommand)>,
) {
    let helis: Vec<ObservedUnit> = obs
        .my_units
        .iter()
        .copied()
        .filter(|u| u.kind == UnitKind::Helicopter)
        .collect();
    if helis.is_empty() {
        return;
    }

    let friendly_pads: Vec<&ObservedBuilding> = obs
        .my_buildings
        .iter()
        .chain(obs.ally_buildings.iter())
        .filter(|b| b.kind == BuildingKind::Helipad && b.is_complete())
        .collect();

    let (home_x, home_z) = mem.home(obs);
    let mut reserved_pads: BTreeSet<u32> = BTreeSet::new();
    let mut strike_group_ids: Vec<u32> = Vec::new();
    let mut strike_group_target: Option<(f32, f32)> = None;
    let mut air_intercept_batches: BTreeMap<u32, Vec<u32>> = BTreeMap::new();

    for heli in &helis {
        // 0. Never interrupt a Helicopter currently docked inside a Helipad repairing/reloading!
        if heli.is_docked() {
            continue;
        }
        let heli_since = mem.ticks_since_order(obs.tick, heli.id);

        // 1. MANDATORY SMART HELIPAD RELOAD & DOCK REPAIR (`RepairAtBuilding` heals 50 HP/s + reloads!)
        let near_kill = obs.enemy_units.iter().any(|e| {
            matches!(e.kind, UnitKind::Tank | UnitKind::Helicopter)
                && e.hp <= 170.0
                && dist_sq(heli.x, heli.z, e.x, e.z) < 23.0 * 23.0
        });
        let needs_reload = heli.rocket_count == 0
            || heli.is_low_ammo()
            || (heli.rocket_count <= 1 && !near_kill)
            || (heli.rocket_count < defaults().helicopter.max_rockets && heli.hp < heli.max_hp * 0.52)
            || heli.hp < heli.max_hp * 0.45;
        let prefer_dock_repair = heli.hp < heli.max_hp * 0.80;

        if needs_reload || mem.reloading_helis.contains(&heli.id) || mem.docking_units.contains(&heli.id) {
            let done_service = heli.rocket_count >= defaults().helicopter.max_rockets && heli.hp >= heli.max_hp * 0.92;
            if done_service {
                mem.reloading_helis.remove(&heli.id);
                mem.docking_units.remove(&heli.id);
            } else if !friendly_pads.is_empty() {
                let already_ordered =
                    mem.reloading_helis.contains(&heli.id) || mem.docking_units.contains(&heli.id);
                let at_helipad = friendly_pads
                    .iter()
                    .any(|p| dist_sq(heli.x, heli.z, p.x, p.z) <= 4.5 * 4.5);
                // NEVER interrupt a Helicopter hovering/docked on a Helipad completing its reload/repair!
                if !already_ordered || (!at_helipad && !heli.is_busy && heli_since >= 140) {
                    let pad = friendly_pads
                        .iter()
                        .min_by(|a, b| {
                            let pa = if a.is_reloading_heli()
                                || a.is_repairing_unit()
                                || reserved_pads.contains(&a.id)
                            {
                                1200.0
                            } else {
                                0.0
                            } + dist_sq(heli.x, heli.z, a.x, a.z);
                            let pb = if b.is_reloading_heli()
                                || b.is_repairing_unit()
                                || reserved_pads.contains(&b.id)
                            {
                                1200.0
                            } else {
                                0.0
                            } + dist_sq(heli.x, heli.z, b.x, b.z);
                            pa.total_cmp(&pb)
                        })
                        .copied()
                        .unwrap();
                    reserved_pads.insert(pad.id);
                    let cmd = if prefer_dock_repair {
                        PlayerCommand::RepairAtBuilding {
                            player_id: obs.player_id,
                            unit_ids: vec![heli.id],
                            building_id: pad.id,
                            shift_queue: false,
                        }
                    } else {
                        PlayerCommand::HelipadReload {
                            player_id: obs.player_id,
                            heli_ids: vec![heli.id],
                            helipad_id: pad.id,
                            shift_queue: false,
                        }
                    };
                    out_cmds.push((CommandPriority::CriticalSurvival, cmd));
                }
                continue;
            }
        }

        // 2. EMERGENCY ANTI-AA EVASION (`CriticalSurvival`):
        //    Round 6: Rifles NO LONGER shoot Helicopters! ONLY Fortified/Garrisoned/Stationary
        //    Infantry Bazookas (28.0 range!) threaten Helicopters! Evade AA threats out to 32.2t!
        let mut aa_sum_x = 0.0_f32;
        let mut aa_sum_z = 0.0_f32;
        let mut aa_cnt = 0usize;
        for e in &obs.enemy_units {
            if is_heli_aa_threat(e) && dist_sq(heli.x, heli.z, e.x, e.z) < 28.8 * 28.8 {
                aa_sum_x += e.x;
                aa_sum_z += e.z;
                aa_cnt += 1;
            }
        }
        for civ in &obs.civilian_buildings {
            let civ_rad = (civ.footprint_x.max(civ.footprint_z) as f32) * 0.5;
            let aa_r = 28.8 + civ_rad;
            if civ.team != obs.team_id
                && mem.contested_civ_buildings.contains_key(&civ.id)
                && dist_sq(heli.x, heli.z, civ.x, civ.z) < aa_r * aa_r
            {
                aa_sum_x += civ.x;
                aa_sum_z += civ.z;
                aa_cnt += 1;
            }
        }
        if aa_cnt > 0 {
            if heli_since >= 10 {
                let ax = aa_sum_x / aa_cnt as f32;
                let az = aa_sum_z / aa_cnt as f32;
                let dx = heli.x - ax;
                let dz = heli.z - az;
                let d = (dx * dx + dz * dz).sqrt().max(0.5);
                let ex = (ax + (dx / d) * 32.5).clamp(5.0, obs.map_width as f32 - 5.0);
                let ez = (az + (dz / d) * 32.5).clamp(5.0, obs.map_height as f32 - 5.0);
                out_cmds.push((
                    CommandPriority::CriticalSurvival,
                    PlayerCommand::Move {
                        player_id: obs.player_id,
                        unit_ids: vec![heli.id],
                        x: ex,
                        z: ez,
                        shift_queue: false,
                    },
                ));
            }
            continue;
        }

        if (heli.is_busy && heli_since < 28) || heli_since < 16 {
            continue;
        }

        // 3. Air-to-Air Interception: focus-fire enemy Helicopters when loaded!
        if heli.rocket_count > 0 {
            if let Some(enemy_heli) = obs
                .enemy_units
                .iter()
                .filter(|e| e.kind == UnitKind::Helicopter)
                .min_by(|a, b| {
                    let sa = dist_sq(heli.x, heli.z, a.x, a.z).sqrt() + a.hp * 0.15;
                    let sb = dist_sq(heli.x, heli.z, b.x, b.z).sqrt() + b.hp * 0.15;
                    sa.total_cmp(&sb)
                })
            {
                let aa_under_target = obs.enemy_units.iter().any(|e| {
                    is_heli_aa_threat(e) && dist_sq(e.x, e.z, enemy_heli.x, enemy_heli.z) < 28.5 * 28.5
                });
                if aa_under_target {
                    let (sx, sz) = safe_heli_standoff(obs, enemy_heli.x, enemy_heli.z, home_x, home_z, 32.0);
                    out_cmds.push((
                        CommandPriority::TacticalMicro,
                        PlayerCommand::Move {
                            player_id: obs.player_id,
                            unit_ids: vec![heli.id],
                            x: sx,
                            z: sz,
                            shift_queue: false,
                        },
                    ));
                } else {
                    air_intercept_batches
                        .entry(enemy_heli.id)
                        .or_default()
                        .push(heli.id);
                }
                continue;
            }
        }

        // 4. Dual Role: High-Value Rocket Strike OR 39-Tile Standoff Spotter for 54-Tile Tanks!
        //    If target is guarded by 28t AA Bazookas, hover safely at 32.5t (inside 39t Heli vision,
        //    outside 28t Bazookas!) so our 54t Tanks shell enemy Tanks/Factories untouched!
        let ground_target: Option<(f32, f32)> = obs
            .enemy_units
            .iter()
            .filter(|e| {
                matches!(e.kind, UnitKind::Tank | UnitKind::Engineer)
                    || (e.kind == UnitKind::Infantry && e.is_moving())
                    || dist_sq(e.x, e.z, home_x, home_z) < 52.0 * 52.0
            })
            .min_by(|a, b| {
                let score = |e: &ObservedUnit| -> f32 {
                    let d = dist_sq(heli.x, heli.z, e.x, e.z).sqrt();
                    let mult = match e.kind {
                        UnitKind::Tank => 0.42,
                        UnitKind::Engineer => 0.58,
                        UnitKind::Infantry => 1.35,
                        UnitKind::Helicopter => 99.0,
                    };
                    d * mult + (e.hp / e.max_hp.max(1.0)) * 12.0
                };
                score(a).total_cmp(&score(b))
            })
            .map(|e| (e.x, e.z))
            .or_else(|| {
                obs.enemy_buildings
                    .iter()
                    .filter(|b| b.kind.is_production())
                    .min_by(|a, b| {
                        let sa = dist_sq(heli.x, heli.z, a.x, a.z).sqrt()
                            + (a.hp / a.max_hp.max(1.0)) * 24.0;
                        let sb = dist_sq(heli.x, heli.z, b.x, b.z).sqrt()
                            + (b.hp / b.max_hp.max(1.0)) * 24.0;
                        sa.total_cmp(&sb)
                    })
                    .map(|b| (b.x, b.z))
            })
            .or_else(|| {
                if heli.rocket_count >= 3 {
                    obs.civilian_buildings
                        .iter()
                        .filter(|c| {
                            c.team != obs.team_id
                                && mem.contested_civ_buildings.contains_key(&c.id)
                                && dist_sq(heli.x, heli.z, c.x, c.z) < 90.0 * 90.0
                        })
                        .min_by(|a, b| {
                            dist_sq(heli.x, heli.z, a.x, a.z)
                                .total_cmp(&dist_sq(heli.x, heli.z, b.x, b.z))
                        })
                        .map(|c| (c.x, c.z))
                } else {
                    None
                }
            });

        if let Some((tx, tz)) = ground_target {
            let aa_guarding_target = obs.enemy_units.iter().any(|e| {
                is_heli_aa_threat(e) && dist_sq(e.x, e.z, tx, tz) < 20.0 * 20.0
            });
            let standoff: f32 = if aa_guarding_target {
                // Hover at 32.5t to safely spot (39t vision!) for 54t Tanks outside 28t AA!
                32.5
            } else if heli.rocket_count > 0 {
                19.2
            } else {
                15.5
            };
            let d2 = dist_sq(heli.x, heli.z, tx, tz);
            if !heli.is_moving()
                && d2 >= (standoff - 2.2).powi(2)
                && d2 <= (standoff + 2.2).powi(2)
            {
                continue;
            }
            let (sx, sz) = safe_heli_standoff(obs, tx, tz, home_x, home_z, standoff);
            if !mem.moved_near_recently(heli.id, sx, sz, 3.0) || !heli.is_busy {
                strike_group_ids.push(heli.id);
                if strike_group_target.is_none() {
                    strike_group_target = Some((sx, sz));
                }
            }
            continue;
        }

        // 5. Fast Air Recon Sweep when enemy base is not yet spotted
        let (sx, sz) = pick_exploration_target(
            obs,
            home_x,
            home_z,
            &mem.remembered_enemy_buildings,
            mem.scout_phase.wrapping_add(heli.id),
            true,
        );
        if !mem.moved_near_recently(heli.id, sx, sz, 6.0) || !heli.is_busy {
            out_cmds.push((
                CommandPriority::ArmyMovement,
                PlayerCommand::Move {
                    player_id: obs.player_id,
                    unit_ids: vec![heli.id],
                    x: sx,
                    z: sz,
                    shift_queue: false,
                },
            ));
        }
    }

    for (tid, hids) in air_intercept_batches {
        out_cmds.push((
            CommandPriority::TacticalMicro,
            PlayerCommand::AttackEntity {
                player_id: obs.player_id,
                unit_ids: hids,
                target_id: tid,
                shift_queue: false,
            },
        ));
    }

    if !strike_group_ids.is_empty() {
        if let Some((sx, sz)) = strike_group_target {
            if strike_group_ids.len() >= 2 {
                let (cx, cz) = unit_group_centroid(&helis, &strike_group_ids, home_x, home_z);
                let facing = (sz - cz).atan2(sx - cx);
                out_cmds.push((
                    CommandPriority::TacticalMicro,
                    PlayerCommand::FormationMove {
                        player_id: obs.player_id,
                        unit_ids: strike_group_ids,
                        center_x: sx,
                        center_z: sz,
                        facing_rad: facing,
                        spacing: 4.3,
                        shift_queue: false,
                    },
                ));
            } else {
                out_cmds.push((
                    CommandPriority::TacticalMicro,
                    PlayerCommand::Move {
                        player_id: obs.player_id,
                        unit_ids: strike_group_ids,
                        x: sx,
                        z: sz,
                        shift_queue: false,
                    },
                ));
            }
        }
    }
}

/// Round 6: Only Fortified, Garrisoned, or stationary Infantry can fire 28t AA Bazookas!
#[inline]
fn is_heli_aa_threat(e: &ObservedUnit) -> bool {
    e.kind == UnitKind::Infantry && (e.is_fortified() || e.is_garrisoned() || !e.is_moving())
}

/// Computes the safest Helicopter rocket/spotting standoff position at `standoff` tiles from `(tx, tz)`,
/// scanning 8 angles around the target to maximize clearance from 28t AA-capable enemy Infantry
/// while preferring the home-side angle on ties.
fn safe_heli_standoff(
    obs: &BotObservation<'_>,
    tx: f32,
    tz: f32,
    home_x: f32,
    home_z: f32,
    standoff: f32,
) -> (f32, f32) {
    let base_ang = (home_z - tz).atan2(home_x - tx);
    let max_x = obs.map_width as f32 - 5.0;
    let max_z = obs.map_height as f32 - 5.0;

    let mut best_pos = (
        (tx + base_ang.cos() * standoff).clamp(5.0, max_x),
        (tz + base_ang.sin() * standoff).clamp(5.0, max_z),
    );
    let mut best_score = f32::NEG_INFINITY;

    for step in 0..8 {
        let ang = base_ang + (step as f32) * (std::f32::consts::TAU / 8.0);
        let cx = (tx + ang.cos() * standoff).clamp(5.0, max_x);
        let cz = (tz + ang.sin() * standoff).clamp(5.0, max_z);
        let actual_d = dist_sq(cx, cz, tx, tz).sqrt();
        if actual_d < standoff * 0.85 {
            continue;
        }
        let min_aa_d = obs
            .enemy_units
            .iter()
            .filter(|e| is_heli_aa_threat(e))
            .map(|e| dist_sq(cx, cz, e.x, e.z).sqrt())
            .min_by(f32::total_cmp)
            .unwrap_or(45.0)
            .min(36.0);
        let aa_pen = if min_aa_d < 29.0 { -25.0 } else { 0.0 };
        let home_bonus = (ang - base_ang).cos() * 2.5;
        let score = min_aa_d + aa_pen + home_bonus;
        if score > best_score {
            best_score = score;
            best_pos = (cx, cz);
        }
    }

    best_pos
}

/// Chooses the main ground objective (defend base -> visible enemy unit/building -> FoW exploration).
fn pick_ground_combat_target(
    obs: &BotObservation<'_>,
    mem: &TacticalMemory,
    prefer_buildings: bool,
    is_attacker: bool,
) -> (f32, f32) {
    let (home_x, home_z) = mem.home(obs);

    // 1. Defend own & teammate production buildings if any enemy is threatening!
    //    Round 8: Check full 58.0t Tank cannon radius around EVERY own building (not just 50t
    //    around home_pos!), so enemy Tanks shelling our rear Factory NEVER go unanswered!
    if let Some(threat) = obs
        .enemy_units
        .iter()
        .filter(|e| {
            if prefer_buildings && e.kind.is_air() {
                return false;
            }
            let r = if e.kind == UnitKind::Tank { 58.0 } else { 52.0 };
            if obs
                .my_buildings
                .iter()
                .any(|b| dist_sq(e.x, e.z, b.x, b.z) < r * r)
            {
                return true;
            }
            obs.ally_buildings
                .iter()
                .any(|b| b.kind.is_production() && dist_sq(e.x, e.z, b.x, b.z) < 52.0 * 52.0)
        })
        .min_by(|a, b| {
            dist_sq(a.x, a.z, home_x, home_z).total_cmp(&dist_sq(b.x, b.z, home_x, home_z))
        })
    {
        return (threat.x, threat.z);
    }

    // 1a. If one of our own buildings is actively taking fire (e.g. incomplete Factory raided
    //     from shroud or a hidden garrison!) send defenders to that building immediately!
    if let Some(hit_b) = obs.my_buildings.iter().find(|b| {
        mem.bldg_under_fire_until
            .get(&b.id)
            .is_some_and(|&until| obs.tick < until)
    }) {
        return (hit_b.x, hit_b.z);
    }

    // 1b. If staging for a coordinated wave and base is safe:
    //     respond to teammate Defend pings, contest enemy Derrick captures, else mass at staging!
    if !is_attacker {
        if let Some((px, pz)) = mem.ally_defend_ping {
            return (px, pz);
        }
        if let Some((dx, dz)) = mem.intel.enemy_capturing_derrick {
            if dist_sq(home_x, home_z, dx, dz) < 115.0 * 115.0 {
                return (dx, dz);
            }
        }
        return mem.staging_point(obs, 18.0);
    }

    // 2. Round 9 2v2 Double-Team Focus: if teammate pinged Attack, prioritize visible enemy
    //    production buildings near that ping so BOTH teammates crush the same enemy base first!
    if prefer_buildings {
        if let Some((px, pz)) = mem.ally_attack_ping {
            if let Some(eb) = obs
                .enemy_buildings
                .iter()
                .filter(|b| b.kind.is_production() && dist_sq(b.x, b.z, px, pz) < 48.0 * 48.0)
                .min_by(|a, b| {
                    dist_sq(a.x, a.z, px, pz).total_cmp(&dist_sq(b.x, b.z, px, pz))
                })
            {
                let spotted = obs.my_units.iter().chain(obs.ally_units.iter()).any(|u| {
                    (u.kind == UnitKind::Infantry && dist_sq(u.x, u.z, eb.x, eb.z) < 26.0 * 26.0)
                        || (u.kind == UnitKind::Helicopter && dist_sq(u.x, u.z, eb.x, eb.z) < 38.0 * 38.0)
                });
                return siege_arc_point(obs, eb.x, eb.z, home_x, home_z, if spotted { 42.0 } else { 29.5 }, false);
            }
        }
        if let Some(eb) = obs
            .enemy_buildings
            .iter()
            .filter(|b| b.kind.is_production())
            .min_by(|a, b| {
                dist_sq(a.x, a.z, home_x, home_z).total_cmp(&dist_sq(b.x, b.z, home_x, home_z))
            })
        {
            let spotted = obs.my_units.iter().chain(obs.ally_units.iter()).any(|u| {
                (u.kind == UnitKind::Infantry && dist_sq(u.x, u.z, eb.x, eb.z) < 26.0 * 26.0)
                    || (u.kind == UnitKind::Helicopter && dist_sq(u.x, u.z, eb.x, eb.z) < 38.0 * 38.0)
            });
            return siege_arc_point(obs, eb.x, eb.z, home_x, home_z, if spotted { 42.0 } else { 29.5 }, false);
        }
    }

    // 3. Engage nearest visible enemy unit (ground-only for Tanks)
    if let Some(enemy) = obs
        .enemy_units
        .iter()
        .filter(|e| !prefer_buildings || !e.kind.is_air())
        .min_by(|a, b| {
            dist_sq(a.x, a.z, home_x, home_z).total_cmp(&dist_sq(b.x, b.z, home_x, home_z))
        })
    {
        if let Some(eb) = obs
            .enemy_buildings
            .iter()
            .find(|b| b.kind.is_production() && dist_sq(enemy.x, enemy.z, b.x, b.z) < 12.0 * 12.0)
        {
            return if prefer_buildings {
                siege_arc_point(obs, eb.x, eb.z, home_x, home_z, 34.0, false)
            } else {
                siege_arc_point(obs, eb.x, eb.z, home_x, home_z, 22.0, true)
            };
        }
        if prefer_buildings && enemy.is_garrisoned() {
            if let Some(civ) = obs.civilian_buildings.iter().find(|c| {
                let rad = (c.footprint_x.max(c.footprint_z) as f32) * 0.5 + 3.5;
                c.team != obs.team_id && dist_sq(enemy.x, enemy.z, c.x, c.z) < rad * rad
            }) {
                return siege_arc_point(obs, civ.x, civ.z, home_x, home_z, 34.0, false);
            }
        }
        return (enemy.x, enemy.z);
    }

    // 4. Visible enemy buildings for Infantry: flank on wings at 23t Bazooka standoff!
    if let Some(eb) = obs
        .enemy_buildings
        .iter()
        .filter(|b| b.kind.is_production())
        .min_by(|a, b| {
            dist_sq(a.x, a.z, home_x, home_z).total_cmp(&dist_sq(b.x, b.z, home_x, home_z))
        })
    {
        return siege_arc_point(obs, eb.x, eb.z, home_x, home_z, 23.0, true);
    }

    // 5. Push remembered enemy building or committed FoW exploration sector
    if let Some(&(rx, rz)) = mem.remembered_enemy_buildings.first() {
        return (rx, rz);
    }
    if let Some((sx, sz, _)) = mem.committed_sector {
        return (sx, sz);
    }
    pick_exploration_target(
        obs,
        home_x,
        home_z,
        &mem.remembered_enemy_buildings,
        mem.scout_phase,
        false,
    )
}

/// Computes a per-player standoff siege point on a clean firing concave around `(bx, bz)`.
fn siege_arc_point(
    obs: &BotObservation<'_>,
    bx: f32,
    bz: f32,
    home_x: f32,
    home_z: f32,
    standoff: f32,
    flank_wings: bool,
) -> (f32, f32) {
    let base_ang = (home_z - bz).atan2(home_x - bx);
    let offset = if flank_wings {
        let side = if obs.player_id % 2 == 0 { 1.0 } else { -1.0 };
        let wing_slot = ((obs.player_id as usize / 2) % 4) as f32;
        side * (1.15 + wing_slot * 0.24)
    } else {
        let slot = ((obs.player_id as usize) % 7) as f32 - 3.0;
        slot * 0.34
    };
    let min_dist_sq = (standoff * 0.72).powi(2);
    let max_x = obs.map_width as f32 - 6.0;
    let max_z = obs.map_height as f32 - 6.0;
    for cand_ang in [base_ang + offset, base_ang - offset, base_ang] {
        let raw_x = (bx + cand_ang.cos() * standoff).clamp(6.0, max_x);
        let raw_z = (bz + cand_ang.sin() * standoff).clamp(6.0, max_z);
        if dist_sq(raw_x, raw_z, bx, bz) >= min_dist_sq {
            return obs.find_nearest_fair_passable(UnitKind::Tank, raw_x, raw_z, 8);
        }
    }
    let raw_x = (bx + base_ang.cos() * standoff).clamp(6.0, max_x);
    let raw_z = (bz + base_ang.sin() * standoff).clamp(6.0, max_z);
    obs.find_nearest_fair_passable(UnitKind::Tank, raw_x, raw_z, 8)
}

fn unit_group_centroid(
    units: &[ObservedUnit],
    ids: &[u32],
    fallback_x: f32,
    fallback_z: f32,
) -> (f32, f32) {
    let mut sx = 0.0_f32;
    let mut sz = 0.0_f32;
    let mut cnt = 0usize;
    for u in units {
        if ids.contains(&u.id) {
            sx += u.x;
            sz += u.z;
            cnt += 1;
        }
    }
    if cnt > 0 {
        (sx / cnt as f32, sz / cnt as f32)
    } else {
        (fallback_x, fallback_z)
    }
}

/// Centroid of the forward fighting Tank vanguard (within 55t of the Tank closest to `(opp_x, opp_z)`),
/// preventing fresh reinforcements leaving home Factory from dragging forward spotters & medics back!
fn vanguard_tank_centroid(
    tanks: &[ObservedUnit],
    opp_x: f32,
    opp_z: f32,
) -> Option<(f32, f32)> {
    let lead = tanks.iter().min_by(|a, b| {
        dist_sq(a.x, a.z, opp_x, opp_z).total_cmp(&dist_sq(b.x, b.z, opp_x, opp_z))
    })?;
    let mut sx = 0.0_f32;
    let mut sz = 0.0_f32;
    let mut cnt = 0usize;
    for t in tanks {
        if dist_sq(t.x, t.z, lead.x, lead.z) <= 55.0 * 55.0 {
            sx += t.x;
            sz += t.z;
            cnt += 1;
        }
    }
    if cnt > 0 {
        Some((sx / cnt as f32, sz / cnt as f32))
    } else {
        Some((lead.x, lead.z))
    }
}
