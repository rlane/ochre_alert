//! Adapter layer translating between `rts-sim::World` and `rts-proto` wire types.
//!
//! Keeping all simulation-to-protocol translation in this single module cleanly isolates
//! `rts-server`'s async networking, lobbies, and replay engine from `rts-sim` internals.

use std::collections::BTreeMap;

use rts_proto::{
    pack_unit_wire_flags, quantize_angle, quantize_ballistic_vel, quantize_coord, quantize_height,
    quantize_hp, quantize_radius, quantize_ratio, quantize_vel, BuildingQueueState,
    CreditPopupFxEvent, FireBallisticEvent, FortifyMode, HoldFireMode, ImpactEvent,
    LobbyConfigData, MatchEndReason, NetCommand, OmniscientTickView, PlayerEconomyState,
    PlayerMatchStats, QuantizedBuilding, QuantizedScrap, QuantizedUnit, ShotFxEvent,
    TacticalAlertFxEvent, NET_CMD_FLAG_SHIFT_QUEUE,
};
use rts_sim::types::{
    BuildingKind, MatchConfig, MatchStatus, PlayerCommand, PlayerSlotConfig, UnitKind,
    BLDG_FLAG_ALIVE, BLDG_FLAG_CAPTURING, BLDG_FLAG_PRODUCING, BLDG_FLAG_RELOADING_HELI,
    BLDG_FLAG_REPAIRING_UNIT, BLDG_FLAG_UNDER_CONSTRUCTION, HELIPAD_RELOAD_SEC, HELI_MAX_ROCKETS,
    NEUTRAL_ID, PASSIVE_INCOME_PER_SEC, SCRAP_FLAG_ACTIVE, STARTING_CREDITS, UNIT_FLAG_ALIVE,
};
use rts_sim::World;

/// Player slot metadata needed to construct a `MatchConfig`.
#[derive(Debug, Clone)]
pub struct MatchSlotSpec {
    pub player_id: u8,
    pub team_id: u8,
    pub is_ai: bool,
    pub name: String,
}

/// Extracted omniscient view + per-team full-resolution FoW grids for one server tick.
pub struct ExtractedTickData {
    pub omniscient: OmniscientTickView,
    pub team_fow: BTreeMap<u8, Vec<u8>>,
}

/// Builds a fresh authoritative `rts_sim::World` from lobby settings and slot roster.
pub fn create_match_world(lobby: &LobbyConfigData, slots: &[MatchSlotSpec]) -> World {
    create_match_world_with_biome(lobby, slots, rts_sim::types::MapBiome::TemperateTown)
}

/// Builds a fresh authoritative `rts_sim::World` with an explicit [`rts_sim::types::MapBiome`].
pub fn create_match_world_with_biome(
    lobby: &LobbyConfigData,
    slots: &[MatchSlotSpec],
    biome: rts_sim::types::MapBiome,
) -> World {
    let players: Vec<PlayerSlotConfig> = slots
        .iter()
        .map(|s| PlayerSlotConfig {
            player_id: s.player_id,
            team_id: s.team_id,
            is_ai: s.is_ai,
            name: s.name.clone(),
        })
        .collect();

    let team_count = lobby.team_count.clamp(2, rts_sim::MAX_TEAMS as u8);
    let players_per_team = players.len().div_ceil(team_count as usize);
    let unit_cap = if lobby.unit_cap_per_player == 0 {
        if players_per_team <= 4 {
            120
        } else if players_per_team <= 8 {
            100
        } else {
            90
        }
    } else {
        lobby.unit_cap_per_player
    };

    let cfg = MatchConfig {
        seed: lobby.map_seed,
        map_width: (lobby.map_width as u32).clamp(64, 512),
        map_height: (lobby.map_height as u32).clamp(64, 512),
        biome,
        team_count,
        unit_cap_per_player: unit_cap,
        starting_credits: STARTING_CREDITS,
        passive_income_per_sec: PASSIVE_INCOME_PER_SEC,
        players,
    };

    World::new_match(cfg)
}

/// Translates a wire [`NetCommand`] into an authoritative [`PlayerCommand`] and applies it to `world`.
pub fn apply_net_command(world: &mut World, player_id: u8, flags: u8, cmd: &NetCommand) {
    let shift_queue = (flags & NET_CMD_FLAG_SHIFT_QUEUE) != 0;
    match cmd {
        NetCommand::Move { unit_ids, x, z } => {
            world.apply_player_command(PlayerCommand::Move {
                player_id,
                unit_ids: unit_ids.clone(),
                x: *x,
                z: *z,
                shift_queue,
            });
        }
        NetCommand::FormationMove {
            unit_ids,
            x,
            z,
            facing_rad,
            spacing,
        } => {
            world.apply_player_command(PlayerCommand::FormationMove {
                player_id,
                unit_ids: unit_ids.clone(),
                center_x: *x,
                center_z: *z,
                facing_rad: *facing_rad,
                spacing: *spacing,
                shift_queue,
            });
        }
        NetCommand::AttackEntity {
            unit_ids,
            target_entity_id,
        } => {
            world.apply_player_command(PlayerCommand::AttackEntity {
                player_id,
                unit_ids: unit_ids.clone(),
                target_id: *target_entity_id,
                shift_queue,
            });
        }
        NetCommand::Stop { unit_ids } => {
            world.apply_player_command(PlayerCommand::Stop {
                player_id,
                unit_ids: unit_ids.clone(),
            });
        }
        NetCommand::Fortify { unit_ids, mode } => {
            let enable = match mode {
                FortifyMode::Toggle => None,
                FortifyMode::Fortify => Some(true),
                FortifyMode::Unfortify => Some(false),
            };
            world.apply_player_command(PlayerCommand::Fortify {
                player_id,
                unit_ids: unit_ids.clone(),
                enable,
                shift_queue,
            });
        }
        NetCommand::Garrison {
            unit_ids,
            building_id,
        } => {
            world.apply_player_command(PlayerCommand::Garrison {
                player_id,
                unit_ids: unit_ids.clone(),
                building_id: *building_id,
                shift_queue,
            });
        }
        NetCommand::Ungarrison { building_id } => {
            world.apply_player_command(PlayerCommand::Ungarrison {
                player_id,
                building_id: *building_id,
            });
        }
        NetCommand::BuildOrder {
            engineer_id,
            building_kind,
            x,
            z,
        } => {
            if let Some(kind) = BuildingKind::from_u8(*building_kind) {
                world.apply_player_command(PlayerCommand::BuildOrder {
                    player_id,
                    engineer_id: *engineer_id,
                    kind,
                    x: *x,
                    z: *z,
                    shift_queue,
                });
            }
        }
        NetCommand::RepairOrAssist {
            engineer_ids,
            building_id,
        } => {
            world.apply_player_command(PlayerCommand::RepairOrAssist {
                player_id,
                engineer_ids: engineer_ids.clone(),
                building_id: *building_id,
                shift_queue,
            });
        }
        NetCommand::CollectScrap {
            engineer_ids,
            scrap_id,
            x,
            z,
        } => {
            world.apply_player_command(PlayerCommand::CollectScrap {
                player_id,
                engineer_ids: engineer_ids.clone(),
                scrap_id: *scrap_id,
                x: *x,
                z: *z,
                radius: 24.0,
                shift_queue,
            });
        }
        NetCommand::ToggleAutoRepair {
            engineer_ids,
            enabled,
        } => {
            for &eid in engineer_ids {
                if let Some(ui) = world.units.index_of(eid) {
                    if world.units.owner[ui] == player_id {
                        let auto_reclaim = world.units.auto_reclaim[ui] != 0;
                        let rcx = world.units.reclaim_center_x[ui];
                        let rcz = world.units.reclaim_center_z[ui];
                        let rad = world.units.reclaim_radius[ui];
                        world.apply_player_command(PlayerCommand::EngineerAutoMode {
                            player_id,
                            engineer_ids: vec![eid],
                            auto_repair: *enabled,
                            auto_reclaim,
                            reclaim_center_x: rcx,
                            reclaim_center_z: rcz,
                            reclaim_radius: rad,
                        });
                    }
                }
            }
        }
        NetCommand::ToggleAreaCollect {
            engineer_ids,
            enabled,
            center_x,
            center_z,
            radius,
        } => {
            for &eid in engineer_ids {
                if let Some(ui) = world.units.index_of(eid) {
                    if world.units.owner[ui] == player_id {
                        let auto_repair = world.units.auto_repair[ui] != 0;
                        world.apply_player_command(PlayerCommand::EngineerAutoMode {
                            player_id,
                            engineer_ids: vec![eid],
                            auto_repair,
                            auto_reclaim: *enabled,
                            reclaim_center_x: *center_x,
                            reclaim_center_z: *center_z,
                            reclaim_radius: *radius,
                        });
                    }
                }
            }
        }
        NetCommand::HelipadReload {
            unit_ids,
            helipad_id,
        } => {
            world.apply_player_command(PlayerCommand::HelipadReload {
                player_id,
                heli_ids: unit_ids.clone(),
                helipad_id: *helipad_id,
                shift_queue,
            });
        }
        NetCommand::QueueUnit {
            building_id,
            unit_kind,
            count,
        } => {
            if let Some(kind) = UnitKind::from_u8(*unit_kind) {
                let n = (*count).clamp(1, 16);
                for _ in 0..n {
                    world.apply_player_command(PlayerCommand::QueueUnit {
                        player_id,
                        building_id: *building_id,
                        kind,
                    });
                }
            }
        }
        NetCommand::CancelQueue {
            building_id,
            slot_index,
        } => {
            world.apply_player_command(PlayerCommand::CancelQueue {
                player_id,
                building_id: *building_id,
                slot: *slot_index as usize,
            });
        }
        NetCommand::CancelBuilding { building_id } => {
            world.apply_player_command(PlayerCommand::CancelQueue {
                player_id,
                building_id: *building_id,
                slot: usize::MAX,
            });
        }
        NetCommand::SetRally {
            building_id,
            x,
            z,
            target_entity_id: _,
        } => {
            world.apply_player_command(PlayerCommand::SetRally {
                player_id,
                building_id: *building_id,
                x: *x,
                z: *z,
            });
        }
        NetCommand::HoldFire { unit_ids, mode } => {
            let enable = match mode {
                HoldFireMode::Toggle => None,
                HoldFireMode::Enable => Some(true),
                HoldFireMode::Disable => Some(false),
            };
            world.set_hold_fire(player_id, unit_ids, enable);
        }
        NetCommand::RepairUnit {
            engineer_ids,
            target_unit_id,
        } => {
            world.order_repair_unit(player_id, engineer_ids, *target_unit_id, shift_queue);
        }
        NetCommand::RepairAtBuilding {
            unit_ids,
            building_id,
        } => {
            world.order_repair_at_building(player_id, unit_ids, *building_id, shift_queue);
        }
        NetCommand::EjectDocked { building_id } => {
            world.eject_docked_unit(player_id, *building_id);
        }
    }
}

/// Extracts the omniscient quantized snapshot and per-team full-resolution FoW grids from `world`.
pub fn extract_tick_data(world: &World, team_ids: &[u8]) -> ExtractedTickData {
    let w = world.terrain.width as u16;
    let h = world.terrain.height as u16;
    let cell_count = (w as usize) * (h as usize);

    // 1. Units + authoritative per-team visibility bitmask
    let u = &world.units;
    let mut units = Vec::with_capacity(u.len());
    let mut unit_team_vis_mask = Vec::with_capacity(u.len());
    for i in 0..u.len() {
        if (u.flags[i] & UNIT_FLAG_ALIVE) == 0 {
            continue;
        }
        let mut vis_mask = 0u32;
        for &team in team_ids {
            if team < 32 && world.is_unit_visible_to_team(i, team) {
                vis_mask |= 1u32 << team;
            }
        }
        unit_team_vis_mask.push(vis_mask);
        units.push(QuantizedUnit {
            entity_id: u.ids[i],
            kind: u.kind[i],
            team: u.team[i],
            owner: u.owner[i],
            pos_x: quantize_coord(u.pos_x[i]),
            pos_z: quantize_coord(u.pos_z[i]),
            pos_y: quantize_height(u.pos_y[i]),
            vel_x: quantize_vel(u.vel_x[i]),
            vel_z: quantize_vel(u.vel_z[i]),
            hull_heading: quantize_angle(u.hull_heading[i]),
            turret_heading: quantize_angle(u.turret_heading[i]),
            hp: quantize_hp(u.hp[i]),
            flags: pack_unit_wire_flags(u.flags[i]),
            rocket_count: u.rocket_count[i],
        });
    }

    // 2. Buildings + production queues + per-player building count
    let b = &world.buildings;
    let mut buildings = Vec::with_capacity(b.len());
    let mut production_queues = Vec::new();
    let mut bldg_counts: BTreeMap<u8, u8> = BTreeMap::new();

    for i in 0..b.len() {
        if (b.flags[i] & BLDG_FLAG_ALIVE) == 0 {
            continue;
        }
        let kind = BuildingKind::from_u8(b.kind[i]).unwrap_or(BuildingKind::Barracks);
        if kind.is_production() {
            let e = bldg_counts.entry(b.owner[i]).or_insert(0);
            *e = e.saturating_add(1);
        }
        let (hp_q, build_progress_q, aux_byte, flags_out, bldg_team, bldg_owner) =
            if kind.is_oil_derrick() {
                let cap_team = b.capture_team.get(i).copied().unwrap_or(NEUTRAL_ID);
                let cap_prog = b.capture_progress.get(i).copied().unwrap_or(0.0);
                let active_cap = cap_team != NEUTRAL_ID && cap_prog > 0.0;
                let mut fl = b.flags[i] & !BLDG_FLAG_CAPTURING;
                if active_cap {
                    fl |= BLDG_FLAG_CAPTURING;
                    (
                        quantize_hp(b.max_hp[i]),
                        quantize_ratio(cap_prog.clamp(0.0, 1.0)),
                        cap_team,
                        fl,
                        b.team[i],
                        b.owner[i],
                    )
                } else {
                    (
                        quantize_hp(b.max_hp[i]),
                        255u8,
                        NEUTRAL_ID,
                        fl,
                        b.team[i],
                        b.owner[i],
                    )
                }
            } else if kind.is_production() {
                let q = &b.queue[i];
                let under_construction = (b.flags[i] & BLDG_FLAG_UNDER_CONSTRUCTION) != 0;
                let producing = !under_construction
                    && (b.flags[i] & BLDG_FLAG_PRODUCING) != 0
                    && !q.items.is_empty();
                let mut fl = b.flags[i]
                    & !(BLDG_FLAG_PRODUCING | BLDG_FLAG_RELOADING_HELI | BLDG_FLAG_REPAIRING_UNIT);
                let mut prod_aux = 0u8;
                let mut pub_prog = b.build_progress[i];

                if !under_construction {
                    if producing {
                        fl |= BLDG_FLAG_PRODUCING;
                        let first_time = q.items[0].build_time_sec().max(0.1);
                        prod_aux = quantize_ratio((q.progress_sec / first_time).clamp(0.0, 1.0));
                    }
                    let svc_uid = b.reloading_heli_id[i];
                    if svc_uid != 0 {
                        if let Some(di) = world.units.index_of(svc_uid) {
                            let d_hp_r = (world.units.hp[di] / world.units.max_hp[di].max(1.0))
                                .clamp(0.0, 1.0);
                            let needs_hp = world.units.hp[di] < world.units.max_hp[di] - 0.5;
                            if kind == BuildingKind::Factory {
                                fl |= BLDG_FLAG_REPAIRING_UNIT;
                                pub_prog = d_hp_r;
                            } else if kind == BuildingKind::Helipad {
                                fl |= BLDG_FLAG_RELOADING_HELI;
                                if needs_hp {
                                    fl |= BLDG_FLAG_REPAIRING_UNIT;
                                }
                                let needs_rockets = world.units.rocket_count[di] < HELI_MAX_ROCKETS;
                                let rel_p = (world.units.reload_progress[di] / HELIPAD_RELOAD_SEC)
                                    .clamp(0.0, 1.0);
                                pub_prog = match (needs_hp, needs_rockets) {
                                    (true, true) => d_hp_r.min(rel_p),
                                    (true, false) => d_hp_r,
                                    (false, true) => rel_p,
                                    (false, false) => 1.0,
                                };
                            }
                        }
                    } else if (b.flags[i] & BLDG_FLAG_RELOADING_HELI) != 0 {
                        fl |= BLDG_FLAG_RELOADING_HELI;
                    }
                }
                (
                    quantize_hp(b.hp[i]),
                    quantize_ratio(pub_prog),
                    prod_aux,
                    fl,
                    b.team[i],
                    b.owner[i],
                )
            } else {
                // #27: Resolve live civilian building occupant team/owner cleanly so
                // OmniscientTickView matches World::update_last_seen_civilian_buildings & abi.rs.
                let (live_garr, live_team, live_owner) = if b.garrison_count[i] == 0 {
                    (0u8, NEUTRAL_ID, NEUTRAL_ID)
                } else {
                    let (occ_team, occ_owner) = world
                        .building_garrison_occupant(i)
                        .unwrap_or((b.team[i], b.owner[i]));
                    (b.garrison_count[i], occ_team, occ_owner)
                };
                (
                    quantize_hp(b.hp[i]),
                    quantize_ratio(b.build_progress[i]),
                    live_garr,
                    b.flags[i],
                    live_team,
                    live_owner,
                )
            };
        buildings.push(QuantizedBuilding {
            entity_id: b.ids[i],
            kind: b.kind[i],
            team: bldg_team,
            owner: bldg_owner,
            pos_x: quantize_coord(b.pos_x[i]),
            pos_z: quantize_coord(b.pos_z[i]),
            pos_y: quantize_height(b.pos_y[i]),
            hp: hp_q,
            build_progress: build_progress_q,
            garrison_count: aux_byte,
            flags: flags_out,
            footprint_x: b.footprint_x[i],
            footprint_z: b.footprint_z[i],
        });

        let q = &b.queue[i];
        if !q.items.is_empty() {
            let first_time = q.items[0].build_time_sec().max(0.1);
            let prog = (q.progress_sec / first_time).clamp(0.0, 1.0);
            production_queues.push(BuildingQueueState {
                building_id: b.ids[i],
                progress_q8: quantize_ratio(prog),
                queue: q.items.iter().map(|k| *k as u8).collect(),
            });
        }
    }

    // 3. Scrap + authoritative per-team visibility bitmask
    let s = &world.scrap;
    let mut scrap = Vec::with_capacity(s.len());
    let mut scrap_team_vis_mask = Vec::with_capacity(s.len());
    for i in 0..s.len() {
        if (s.flags[i] & SCRAP_FLAG_ACTIVE) == 0 {
            continue;
        }
        let mut vis_mask = 0u32;
        for &team in team_ids {
            if team < 32 && world.is_scrap_visible_to_team(i, team) {
                vis_mask |= 1u32 << team;
            }
        }
        scrap_team_vis_mask.push(vis_mask);
        scrap.push(QuantizedScrap {
            entity_id: s.ids[i],
            pos_x: quantize_coord(s.pos_x[i]),
            pos_y: quantize_height(s.pos_y[i]),
            pos_z: quantize_coord(s.pos_z[i]),
            rotation: quantize_angle(s.rotation[i]),
            credit_value: s.credit_value[i],
            source_kind: s.source_kind[i],
            flags: s.flags[i],
        });
    }

    // 4. Per-player economy states
    let mut players = Vec::with_capacity(world.players.len());
    for p in &world.players {
        let bcount = *bldg_counts.get(&p.player_id).unwrap_or(&0);
        let respawn_ticks = (p.engineer_respawn_timer.max(0.0) * (rts_sim::SIM_TICK_HZ as f32))
            .round() as u16;
        let supply_used = world.player_supply_used(p.player_id).min(u16::MAX as u32) as u16;
        players.push(PlayerEconomyState {
            player_id: p.player_id,
            team_id: p.team_id,
            credits: p.credits.max(0.0).round() as u32,
            income_tenths_per_sec: (p.passive_income_per_sec.max(0.0) * 10.0).round() as u16,
            unit_count: supply_used,
            unit_cap: p.unit_cap,
            engineer_respawn_ticks: respawn_ticks,
            building_count: bcount,
            alive: bcount > 0 || supply_used > 0 || !p.has_built_production,
        });
    }

    // 5. Fire-and-forget ballistic & explosion FX from current tick
    let shot_fx: Vec<ShotFxEvent> = world
        .fx
        .shots
        .iter()
        .map(|e| ShotFxEvent {
            kind: e.kind as u8,
            team: e.team,
            origin_x: quantize_coord(e.origin[0]),
            origin_y: quantize_height(e.origin[1]),
            origin_z: quantize_coord(e.origin[2]),
            end_x: quantize_coord(e.end[0]),
            end_y: quantize_height(e.end[1]),
            end_z: quantize_coord(e.end[2]),
        })
        .collect();

    let ballistics: Vec<FireBallisticEvent> = world
        .fx
        .ballistics
        .iter()
        .map(|e| FireBallisticEvent {
            kind: e.kind as u8,
            team: e.team,
            origin_x: quantize_coord(e.origin[0]),
            origin_y: quantize_height(e.origin[1]),
            origin_z: quantize_coord(e.origin[2]),
            vel_x: quantize_ballistic_vel(e.velocity[0]),
            vel_y: quantize_ballistic_vel(e.velocity[1]),
            vel_z: quantize_ballistic_vel(e.velocity[2]),
        })
        .collect();

    let impacts: Vec<ImpactEvent> = world
        .fx
        .impacts
        .iter()
        .map(|e| ImpactEvent {
            kind: if e.is_building_collapse {
                5
            } else {
                e.kind as u8
            },
            pos_x: quantize_coord(e.pos[0]),
            pos_y: quantize_height(e.pos[1]),
            pos_z: quantize_coord(e.pos[2]),
            radius_q8: quantize_radius(e.radius),
            flags: u8::from(e.is_building_collapse),
        })
        .collect();

    let credit_popups: Vec<CreditPopupFxEvent> = world
        .fx
        .credit_popups
        .iter()
        .map(|e| CreditPopupFxEvent {
            source: e.source,
            team: e.team,
            player_id: e.player_id,
            pos_x: quantize_coord(e.pos[0]),
            pos_y: quantize_height(e.pos[1]),
            pos_z: quantize_coord(e.pos[2]),
            amount: e.amount.clamp(0.0, u16::MAX as f32).round() as u16,
        })
        .collect();

    let tactical_alerts: Vec<TacticalAlertFxEvent> = world
        .fx
        .alerts
        .iter()
        .map(|e| TacticalAlertFxEvent {
            alert_kind: e.alert_kind,
            team: e.team,
            player_id: e.player_id,
            pos_x: quantize_coord(e.pos[0]),
            pos_y: quantize_height(e.pos[1]),
            pos_z: quantize_coord(e.pos[2]),
        })
        .collect();

    // 6. Per-team full-resolution FoW grids & sticky last-seen Civilian Building state (#27)
    let mut team_fow = BTreeMap::new();
    let mut team_last_seen_civ: BTreeMap<u8, BTreeMap<u32, rts_sim::sim::LastSeenCivState>> =
        BTreeMap::new();
    for &team in team_ids {
        if team_fow.contains_key(&team) {
            continue;
        }
        let mut grid = vec![0u8; cell_count];
        world
            .fow
            .write_to_tile_grid(team, &mut grid, world.terrain.width, world.terrain.height);
        team_fow.insert(team, grid);
        if let Some(civ_map) = world.last_seen_civ.get(team as usize) {
            if !civ_map.is_empty() {
                let sorted = civ_map.iter().map(|(&bid, &st)| (bid, st)).collect();
                team_last_seen_civ.insert(team, sorted);
            }
        }
    }

    ExtractedTickData {
        omniscient: OmniscientTickView {
            tick: world.tick,
            map_width: w,
            map_height: h,
            units,
            unit_team_vis_mask,
            buildings,
            team_last_seen_civ,
            scrap,
            scrap_team_vis_mask,
            players,
            production_queues,
            shot_fx,
            ballistics,
            impacts,
            credit_popups,
            tactical_alerts,
        },
        team_fow,
    }
}

/// Checks if the authoritative match has reached victory or tick limit.
pub fn check_match_end(
    world: &World,
    tick_limit: Option<u32>,
) -> Option<(u8, MatchEndReason, Vec<PlayerMatchStats>)> {
    let outcome = match world.match_status {
        MatchStatus::Victory { winning_team } => Some((winning_team, MatchEndReason::Elimination)),
        MatchStatus::Draw => Some((255, MatchEndReason::Elimination)),
        MatchStatus::InProgress => {
            if let Some(limit) = tick_limit {
                if world.tick >= limit {
                    Some((255, MatchEndReason::TickLimit))
                } else {
                    None
                }
            } else {
                None
            }
        }
    }?;

    let stats: Vec<PlayerMatchStats> = world
        .players
        .iter()
        .map(|p| PlayerMatchStats {
            player_id: p.player_id,
            team_id: p.team_id,
            units_produced: p.unit_count as u32 + p.units_lost,
            units_lost: p.units_lost,
            buildings_destroyed: p.units_killed,
            scrap_collected: p.total_scrap_collected,
        })
        .collect();

    Some((outcome.0, outcome.1, stats))
}

#[cfg(test)]
mod tests {
    use super::*;
    use rts_proto::{ClientDeltaEncoder, ClientViewState};

    #[test]
    fn oil_derrick_scenario_replicates_capture_progress_and_team_income_bonus() {
        let mut world = World::new_scenario("oil_derrick_capture").expect("load scenario");

        // Pick the OilDerrick nearest to Team 0's Engineers
        let team0_eng_indices: Vec<usize> = (0..world.units.len())
            .filter(|&i| world.units.team[i] == 0 && world.units.kind[i] == UnitKind::Engineer as u8)
            .collect();
        assert!(!team0_eng_indices.is_empty(), "expected Team 0 engineers in scenario");

        let derrick_id = (0..world.buildings.len())
            .filter(|&i| world.buildings.kind[i] == BuildingKind::OilDerrick as u8)
            .min_by(|&a, &b| {
                let da = team0_eng_indices
                    .iter()
                    .map(|&u| {
                        (world.units.pos_x[u] - world.buildings.pos_x[a])
                            .hypot(world.units.pos_z[u] - world.buildings.pos_z[a])
                    })
                    .fold(f32::INFINITY, f32::min);
                let db = team0_eng_indices
                    .iter()
                    .map(|&u| {
                        (world.units.pos_x[u] - world.buildings.pos_x[b])
                            .hypot(world.units.pos_z[u] - world.buildings.pos_z[b])
                    })
                    .fold(f32::INFINITY, f32::min);
                da.total_cmp(&db)
            })
            .map(|i| world.buildings.ids[i])
            .expect("scenario has OilDerrick");

        // Dispatch all Team 0 Engineers within 25 tiles of that derrick via NetCommand::RepairOrAssist
        let bi = world.buildings.index_of(derrick_id).unwrap();
        let (dx, dz) = (world.buildings.pos_x[bi], world.buildings.pos_z[bi]);
        let mut team0_engs: Vec<(u8, u32)> = team0_eng_indices
            .into_iter()
            .filter(|&i| (world.units.pos_x[i] - dx).hypot(world.units.pos_z[i] - dz) < 25.0)
            .map(|i| (world.units.owner[i], world.units.ids[i]))
            .collect();
        assert!(!team0_engs.is_empty(), "expected Team 0 engineers near derrick");

        // Group by owner and send wire RepairOrAssist commands
        team0_engs.sort_by_key(|&(owner, _)| owner);
        for (owner, eid) in team0_engs {
            apply_net_command(
                &mut world,
                owner,
                0,
                &NetCommand::RepairOrAssist {
                    engineer_ids: vec![eid],
                    building_id: derrick_id,
                },
            );
        }

        let initial_data = extract_tick_data(&world, &[0, 1]);
        let mut enc0 = ClientDeltaEncoder::new(0, 0);
        let mut client0 = ClientViewState::default();
        let base = enc0.build_baseline(&initial_data.omniscient, &initial_data.team_fow[&0]);
        client0.apply_baseline(&base).unwrap();

        let base_income_p0 = client0.players[&0].income_tenths_per_sec;
        assert_eq!(base_income_p0, 100); // +10.0/s initially

        let mut saw_capturing = false;
        let mut captured = false;

        for _ in 0..1400 {
            world.step();
            let tick_data = extract_tick_data(&world, &[0, 1]);
            let delta = enc0.build_delta(&tick_data.omniscient, &tick_data.team_fow[&0]);
            client0.apply_delta(&delta).unwrap();

            if let Some(d) = client0.buildings.get(&derrick_id) {
                if (d.flags & BLDG_FLAG_CAPTURING) != 0
                    && d.garrison_count == 0
                    && d.build_progress > 0
                    && d.build_progress < 255
                {
                    saw_capturing = true;
                }
                if d.team == 0 {
                    captured = true;
                    assert_eq!(d.flags & BLDG_FLAG_CAPTURING, 0);
                    assert_eq!(d.garrison_count, NEUTRAL_ID);
                    break;
                }
            }
        }

        assert!(saw_capturing, "must replicate active BLDG_FLAG_CAPTURING + capture_team=0 + progress");
        assert!(captured, "derrick must complete capture and flip ownership to Team 0");

        // Verify EVERY Team 0 player received the +1.0/s (+10 tenths) passive income bonus on the wire!
        let team0_players: Vec<_> = client0
            .players
            .values()
            .filter(|p| p.team_id == 0)
            .collect();
        assert!(!team0_players.is_empty());
        for p in team0_players {
            assert!(
                p.income_tenths_per_sec >= base_income_p0 + 10,
                "player {} expected >= {} tenths/s after derrick capture, got {}",
                p.player_id,
                base_income_p0 + 10,
                p.income_tenths_per_sec
            );
        }
    }

    #[test]
    fn production_building_progress_replicates_live_and_hides_from_enemy() {
        let mut world = World::new_match(MatchConfig::skirmish_1v1(42));
        // Spawn a completed Barracks for Player 0 (Team 0) and a scout for Team 1 with live vision over it
        let bx = world.units.pos_x[0];
        let bz = world.units.pos_z[0];
        let barracks_id =
            world.spawn_match_building(BuildingKind::Barracks, 0, 0, bx + 4.0, bz, 1.0);
        world.spawn_match_unit(UnitKind::Helicopter, 1, 1, bx + 4.0, bz + 2.0, 0.0);
        world.step();

        // Queue an Infantry via wire command
        apply_net_command(
            &mut world,
            0,
            0,
            &NetCommand::QueueUnit {
                building_id: barracks_id,
                unit_kind: UnitKind::Infantry as u8,
                count: 1,
            },
        );

        let mut enc_t0 = ClientDeltaEncoder::new(0, 0);
        let mut enc_t1 = ClientDeltaEncoder::new(1, 1);
        let mut view_t0 = ClientViewState::default();
        let mut view_t1 = ClientViewState::default();

        let d0 = extract_tick_data(&world, &[0, 1]);
        view_t0
            .apply_baseline(&enc_t0.build_baseline(&d0.omniscient, &d0.team_fow[&0]))
            .unwrap();
        view_t1
            .apply_baseline(&enc_t1.build_baseline(&d0.omniscient, &d0.team_fow[&1]))
            .unwrap();

        let mut max_seen_prog = 0u8;
        let mut saw_producing_flag = false;
        for _ in 0..45 {
            world.step();
            let td = extract_tick_data(&world, &[0, 1]);
            view_t0
                .apply_delta(&enc_t0.build_delta(&td.omniscient, &td.team_fow[&0]))
                .unwrap();
            view_t1
                .apply_delta(&enc_t1.build_delta(&td.omniscient, &td.team_fow[&1]))
                .unwrap();

            let b0 = view_t0.buildings[&barracks_id];
            if (b0.flags & BLDG_FLAG_PRODUCING) != 0 {
                saw_producing_flag = true;
                max_seen_prog = max_seen_prog.max(b0.garrison_count);
            }

            // Enemy team (even with Helicopter hovering directly overhead!) must NEVER see production progress
            if let Some(b1) = view_t1.buildings.get(&barracks_id) {
                assert_eq!(b1.flags & BLDG_FLAG_PRODUCING, 0);
                assert_eq!(b1.garrison_count, 0);
            }
        }

        assert!(saw_producing_flag, "Team 0 must see BLDG_FLAG_PRODUCING while training");
        assert!(
            max_seen_prog > 64,
            "expected live advancing production progress > 25%, got {max_seen_prog}"
        );
    }

    #[test]
    fn new_wire_commands_and_fow_masking_end_to_end() {
        use rts_sim::types::{
            BLDG_FLAG_REPAIRING_UNIT, UNIT_FLAG_DOCKED, UNIT_FLAG_HOLD_FIRE,
        };

        let mut world = World::new_match(MatchConfig::skirmish_1v1(77));
        let bx = world.units.pos_x[0];
        let bz = world.units.pos_z[0];

        let inf_id = world.spawn_match_unit(UnitKind::Infantry, 0, 0, bx + 2.0, bz, 0.0);
        let eng_id = world.spawn_match_unit(UnitKind::Engineer, 0, 0, bx + 4.0, bz, 0.0);
        let tank_id = world.spawn_match_unit(UnitKind::Tank, 0, 0, bx + 6.0, bz, 0.0);
        let factory_id =
            world.spawn_match_building(BuildingKind::Factory, 0, 0, bx + 11.0, bz, 1.0);
        // Enemy Engineer nearby gives Team 1 full live vision without shooting the damaged Tank
        world.spawn_match_unit(UnitKind::Engineer, 1, 1, bx + 8.0, bz + 5.0, 0.0);

        // Damage Tank to 20% HP so both field repair (to 50%) and docked Factory repair (to 100%) apply
        let ti = world.units.index_of(tank_id).unwrap();
        let max_hp = world.units.max_hp[ti];
        world.units.hp[ti] = max_hp * 0.20;
        world.step();

        // 1. Wire HoldFire ON on Infantry -> visible to Team 0, masked from Team 1
        apply_net_command(
            &mut world,
            0,
            0,
            &NetCommand::HoldFire {
                unit_ids: vec![inf_id],
                mode: HoldFireMode::Enable,
            },
        );
        let td = extract_tick_data(&world, &[0, 1]);
        let mut enc0 = ClientDeltaEncoder::new(0, 0);
        let mut enc1 = ClientDeltaEncoder::new(1, 1);
        let mut v0 = ClientViewState::default();
        let mut v1 = ClientViewState::default();
        v0.apply_baseline(&enc0.build_baseline(&td.omniscient, &td.team_fow[&0]))
            .unwrap();
        v1.apply_baseline(&enc1.build_baseline(&td.omniscient, &td.team_fow[&1]))
            .unwrap();
        assert_ne!(v0.units[&inf_id].flags & (UNIT_FLAG_HOLD_FIRE as u16), 0);
        assert_eq!(v1.units[&inf_id].flags & (UNIT_FLAG_HOLD_FIRE as u16), 0);

        // 2. Wire RepairUnit (Engineer field-repairs Tank up to 50% cap)
        apply_net_command(
            &mut world,
            0,
            0,
            &NetCommand::RepairUnit {
                engineer_ids: vec![eng_id],
                target_unit_id: tank_id,
            },
        );
        for _ in 0..80 {
            world.step();
        }
        let ti = world.units.index_of(tank_id).unwrap();
        assert!(
            world.units.hp[ti] > max_hp * 0.30 && world.units.hp[ti] <= max_hp * 0.50 + 1.0,
            "expected field repair between 30% and 50% cap, got {}",
            world.units.hp[ti] / max_hp
        );

        // 3. Wire RepairAtBuilding (Tank docks inside Factory -> DOCKED + BLDG_FLAG_REPAIRING_UNIT + progress)
        apply_net_command(
            &mut world,
            0,
            0,
            &NetCommand::RepairAtBuilding {
                unit_ids: vec![tank_id],
                building_id: factory_id,
            },
        );
        let mut saw_docked_and_repairing = false;
        for _ in 0..160 {
            world.step();
            let td = extract_tick_data(&world, &[0, 1]);
            v0.apply_delta(&enc0.build_delta(&td.omniscient, &td.team_fow[&0]))
                .unwrap();
            v1.apply_delta(&enc1.build_delta(&td.omniscient, &td.team_fow[&1]))
                .unwrap();

            if let Some(t0) = v0.units.get(&tank_id) {
                if (t0.flags & (UNIT_FLAG_DOCKED as u16)) != 0 {
                    saw_docked_and_repairing = true;
                    // Friendly Factory shows BLDG_FLAG_REPAIRING_UNIT and live progress < 255
                    let f0 = v0.buildings[&factory_id];
                    assert_ne!(f0.flags & BLDG_FLAG_REPAIRING_UNIT, 0);
                    assert!(f0.build_progress < 255);
                    // Enemy MUST NOT see docked Tank, BLDG_FLAG_REPAIRING_UNIT, or repair progress!
                    assert!(
                        !v1.units.contains_key(&tank_id),
                        "docked Tank must not leak to enemy team"
                    );
                    let f1 = v1.buildings[&factory_id];
                    assert_eq!(f1.flags & BLDG_FLAG_REPAIRING_UNIT, 0);
                    assert_eq!(f1.build_progress, 255);
                    break;
                }
            }
        }
        assert!(
            saw_docked_and_repairing,
            "Tank must dock inside Factory and replicate BLDG_FLAG_REPAIRING_UNIT + progress"
        );

        // 4. Wire EjectDocked immediately ejects the Tank back onto the battlefield
        apply_net_command(
            &mut world,
            0,
            0,
            &NetCommand::EjectDocked {
                building_id: factory_id,
            },
        );
        let ti = world.units.index_of(tank_id).unwrap();
        assert_eq!(
            world.units.flags[ti] & UNIT_FLAG_DOCKED,
            0,
            "EjectDocked must immediately clear UNIT_FLAG_DOCKED"
        );
    }

    #[test]
    fn civilian_garrison_sticky_fow_and_red_team_buildings_end_to_end() {
        let mut world = World::new_scenario("forest_garrison_ambush").expect("load scenario");
        let civ_bi = (0..world.buildings.len())
            .find(|&i| {
                BuildingKind::from_u8(world.buildings.kind[i])
                    .is_some_and(|k| k.is_civilian())
            })
            .expect("scenario has civilian building");
        let civ_id = world.buildings.ids[civ_bi];
        let (cx, cz) = (world.buildings.pos_x[civ_bi], world.buildings.pos_z[civ_bi]);

        // Let Team 0 infantry finish garrisoning the civilian building
        for _ in 0..140 {
            world.step();
            let bi = world.buildings.index_of(civ_id).unwrap();
            if world.buildings.garrison_count[bi] > 0 {
                break;
            }
        }
        let bi = world.buildings.index_of(civ_id).unwrap();
        let garr_count = world.buildings.garrison_count[bi];
        assert!(garr_count > 0, "expected Team 0 infantry to garrison building");

        // Move any existing Team 1 units far away, then control Team 1 vision with a dedicated scout
        for ui in 0..world.units.len() {
            if world.units.team[ui] == 1 {
                world.units.pos_x[ui] = 240.0;
                world.units.pos_z[ui] = 16.0;
            }
        }
        let scout = world.spawn_match_unit(UnitKind::Helicopter, 1, 1, cx + 5.0, cz, 0.0);
        world.refresh_spatial_and_fow();

        // 1. Visible: Team 1 sees live team=0 and garrison_count=garr_count over the wire
        let mut enc1 = ClientDeltaEncoder::new(1, 1);
        let mut view1 = ClientViewState::default();
        let td1 = extract_tick_data(&world, &[0, 1]);
        view1
            .apply_baseline(&enc1.build_baseline(&td1.omniscient, &td1.team_fow[&1]))
            .unwrap();
        let b_vis = view1.buildings[&civ_id];
        assert_eq!(b_vis.team, 0, "Visible civilian building must expose occupant team 0");
        assert_eq!(b_vis.garrison_count, garr_count);

        // 2. Move scout away -> Explored Shroud, then ungarrison Team 0 in World:
        //    Team 1 MUST retain sticky last-seen (team=0, garrison_count=garr_count) with zero leak!
        let si = world.units.index_of(scout).unwrap();
        world.units.pos_x[si] = 240.0;
        world.units.pos_z[si] = 16.0;
        world.refresh_spatial_and_fow();
        apply_net_command(
            &mut world,
            0,
            0,
            &NetCommand::Ungarrison {
                building_id: civ_id,
            },
        );
        world.tick += 1;
        world.refresh_spatial_and_fow();

        let td2 = extract_tick_data(&world, &[0, 1]);
        view1
            .apply_delta(&enc1.build_delta(&td2.omniscient, &td2.team_fow[&1]))
            .unwrap();
        let b_fow = view1.buildings[&civ_id];
        assert_eq!(b_fow.team, 0, "Shroud civilian building must retain sticky team 0");
        assert_eq!(
            b_fow.garrison_count, garr_count,
            "Shroud civilian building must retain sticky garrison count"
        );

        // Reconnect / spectator switch into Team 1 during Shroud also gets sticky World::last_seen_civ!
        let mut spec_enc = ClientDeltaEncoder::new(rts_proto::NO_PLAYER, 1);
        let mut spec_view = ClientViewState::default();
        spec_view
            .apply_baseline(&spec_enc.build_baseline(&td2.omniscient, &td2.team_fow[&1]))
            .unwrap();
        assert_eq!(spec_view.buildings[&civ_id].team, 0);
        assert_eq!(spec_view.buildings[&civ_id].garrison_count, garr_count);

        // 3. Re-scout -> Visible: Team 1 updates immediately to NEUTRAL_ID / 0!
        let si = world.units.index_of(scout).unwrap();
        world.units.pos_x[si] = cx + 5.0;
        world.units.pos_z[si] = cz;
        world.tick += 1;
        world.refresh_spatial_and_fow();

        let td3 = extract_tick_data(&world, &[0, 1]);
        view1
            .apply_delta(&enc1.build_delta(&td3.omniscient, &td3.team_fow[&1]))
            .unwrap();
        let b_rescout = view1.buildings[&civ_id];
        assert_eq!(b_rescout.team, NEUTRAL_ID);
        assert_eq!(b_rescout.owner, NEUTRAL_ID);
        assert_eq!(b_rescout.garrison_count, 0);

        // 4. #6 Audit: Red Team 1 Barracks, Factory, Helipad, captured OilDerrick, and
        //    Team-1 garrisoned CivilianSmall MUST all replicate with team == 1 to Team 0!
        let mut w2 = World::new_match(MatchConfig::skirmish_1v1(99));
        let (x0, z0) = (w2.units.pos_x[0], w2.units.pos_z[0]);
        let r_bar = w2.spawn_match_building(BuildingKind::Barracks, 1, 1, x0 + 6.0, z0, 1.0);
        let r_fac = w2.spawn_match_building(BuildingKind::Factory, 1, 1, x0 + 12.0, z0, 1.0);
        let r_pad = w2.spawn_match_building(BuildingKind::Helipad, 1, 1, x0 + 6.0, z0 + 6.0, 1.0);
        let r_oil = w2.spawn_match_building(BuildingKind::OilDerrick, 1, 1, x0 + 12.0, z0 + 6.0, 1.0);
        let r_civ =
            w2.spawn_match_building(BuildingKind::CivilianSmall, NEUTRAL_ID, NEUTRAL_ID, x0 + 6.0, z0 - 6.0, 1.0);
        let r_inf = w2.spawn_match_unit(UnitKind::Infantry, 1, 1, x0 + 6.0, z0 - 4.0, 0.0);
        w2.apply_player_command(PlayerCommand::Garrison {
            player_id: 1,
            unit_ids: vec![r_inf],
            building_id: r_civ,
            shift_queue: false,
        });
        for _ in 0..30 {
            w2.step();
            let cbi = w2.buildings.index_of(r_civ).unwrap();
            if w2.buildings.garrison_count[cbi] > 0 {
                break;
            }
        }
        w2.refresh_spatial_and_fow();
        let td_red = extract_tick_data(&w2, &[0, 1]);
        let mut enc0 = ClientDeltaEncoder::new(0, 0);
        let mut view0 = ClientViewState::default();
        view0
            .apply_baseline(&enc0.build_baseline(&td_red.omniscient, &td_red.team_fow[&0]))
            .unwrap();
        for (label, bid) in [
            ("Barracks", r_bar),
            ("Factory", r_fac),
            ("Helipad", r_pad),
            ("OilDerrick", r_oil),
            ("CivilianSmall", r_civ),
        ] {
            let b = view0
                .buildings
                .get(&bid)
                .unwrap_or_else(|| panic!("expected Team 1 {label} ({bid}) visible to Team 0"));
            assert_eq!(b.team, 1, "Red Team 1 {label} must replicate with team=1, never 0");
        }
    }
}
