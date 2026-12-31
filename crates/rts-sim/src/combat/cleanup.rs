//! Removes what was destroyed this tick, and deals with what that leaves behind.

use crate::soa::{BuildingStore, ScrapStore, UnitStore};
use crate::terrain::TerrainGrid;
use crate::types::{
    BuildingKind, ImpactEvent, KillCause, MechanicsCounters, PlayerState, ProjectileKind,
    UnitDeathEvent, UnitKind, UnitOrder, WorldFxQueue, BLDG_FLAG_ALIVE, BLDG_FLAG_RUINED,
    BLDG_FLAG_UNDER_CONSTRUCTION, HELI_HOVER_ALTITUDE, SCRAP_FLAG_ACTIVE, UNIT_COVER_FLAGS,
    UNIT_FLAG_ALIVE, UNIT_FLAG_DOCKED, UNIT_FLAG_GARRISONED, UNIT_FLAG_HOLD_FIRE,
};
use crate::vars::GameVars;

/// Removes dead buildings (which sets free whoever is inside), dead units (which may leave
/// scrap), and scrap piles that are used up, and credits players for the buildings they destroyed.
#[allow(clippy::too_many_arguments)]
pub fn cleanup_destroyed_entities(
    vars: &GameVars,
    units: &mut UnitStore,
    buildings: &mut BuildingStore,
    scrap: &mut ScrapStore,
    terrain: &mut TerrainGrid,
    players: &mut [PlayerState],
    next_entity_id: &mut u32,
    fx: &mut WorldFxQueue,
    counters: &mut MechanicsCounters,
    spot_demands_scratch: &mut Vec<Vec<crate::spotting::SpotDemand>>,
) {
    for pid in fx.building_kills.drain(..) {
        if let Some(p) = players.iter_mut().find(|p| p.player_id == pid) {
            p.buildings_destroyed += 1;
        }
    }

    let mut bi = 0;
    while bi < buildings.len() {
        let kind = BuildingKind::from_u8(buildings.kind[bi]).unwrap_or(BuildingKind::Barracks);
        if kind.is_bridge() {
            if buildings.hp[bi] <= 0.0 && (buildings.flags[bi] & BLDG_FLAG_RUINED) == 0 {
                buildings.flags[bi] |= BLDG_FLAG_RUINED;
                buildings.hp[bi] = 0.0;
                let bridge_idx = buildings.look[bi] as usize;
                terrain.set_bridge_destroyed(bridge_idx, true);
                if let Some(bridge) = terrain.bridges.get(bridge_idx).copied() {
                    // Units standing over water on the collapsing span drown immediately.
                    for ui in 0..units.len() {
                        let uf = units.flags[ui];
                        if (uf & UNIT_FLAG_ALIVE) == 0 || (uf & UNIT_FLAG_DOCKED) != 0 {
                            continue;
                        }
                        let uk = UnitKind::from_u8(units.kind[ui]).unwrap_or(UnitKind::Infantry);
                        if uk.is_air() {
                            continue;
                        }
                        let (ux, uz) = (units.pos_x[ui], units.pos_z[ui]);
                        if bridge.contains_deck(ux, uz, 0.5, 0.25)
                            && terrain.sample_river_sdf(ux, uz) < 0.35
                        {
                            units.hp[ui] = 0.0;
                            units.last_hit_cause[ui] = KillCause::Unknown as u8;
                        }
                    }
                    // Scrap resting on the collapsed span sinks into the river.
                    for si in 0..scrap.len() {
                        if (scrap.flags[si] & SCRAP_FLAG_ACTIVE) == 0 {
                            continue;
                        }
                        let (sx, sz) = (scrap.pos_x[si], scrap.pos_z[si]);
                        if bridge.contains_deck(sx, sz, 0.5, 0.25)
                            && terrain.sample_river_sdf(sx, sz) < 0.35
                        {
                            scrap.flags[si] &= !SCRAP_FLAG_ACTIVE;
                        }
                    }
                }
                fx.impacts.push(collapse_event(buildings, bi, kind));
            }
            bi += 1;
            continue;
        }
        let is_standing = buildings.hp[bi] > 0.0 && (buildings.flags[bi] & BLDG_FLAG_ALIVE) != 0;
        if kind.is_indestructible() || is_standing {
            bi += 1;
            continue;
        }
        terrain.set_building_footprint(
            buildings.ids[bi],
            buildings.pos_x[bi],
            buildings.pos_z[bi],
            buildings.footprint_x[bi],
            buildings.footprint_z[bi],
            false,
        );
        counters.buildings_destroyed += 1;
        release_queue(vars, buildings, bi, players);
        eject_docked_units(units, buildings, bi, terrain);
        if kind.is_civilian() {
            counters.civilian_collapses += 1;
            counters.ejected_infantry += eject_garrison(vars, units, buildings, bi, terrain);
        }
        fx.impacts.push(collapse_event(buildings, bi, kind));
        buildings.swap_remove(bi);
    }

    // When a helicopter crashes, passengers survive at `crash_survivor_hp` on nearby passable
    // ground (or perish if `crash_survivor_hp <= 0` or over deep water with no nearby landing).
    for ui in 0..units.len() {
        if units.hp[ui] <= 0.0 && !units.passengers[ui].is_empty() {
            let hx = units.pos_x[ui];
            let hz = units.pos_z[ui];
            let h_heading = units.hull_heading[ui];
            let survivor_share = vars.helicopter.crash_survivor_hp;
            let passengers = std::mem::take(&mut units.passengers[ui]);
            for (slot, id) in passengers.into_iter().enumerate() {
                let Some(pi) = units.index_of(id) else {
                    continue;
                };
                if survivor_share <= 0.0 {
                    units.hp[pi] = 0.0;
                    units.last_hit_cause[pi] = KillCause::Crash as u8;
                    units.last_hit_team[pi] = units.last_hit_team[ui];
                    continue;
                }
                let pkind = UnitKind::from_u8(units.kind[pi]).unwrap_or(UnitKind::Infantry);
                let ang = slot as f32 * 1.05 + h_heading;
                let rx = (hx + 2.2 * ang.cos()).clamp(2.5, terrain.width as f32 - 2.5);
                let rz = (hz + 2.2 * ang.sin()).clamp(2.5, terrain.height as f32 - 2.5);
                let (px, pz) = terrain.find_nearest_passable(pkind, rx, rz, 6);
                if !terrain.is_terrain_passable(pkind, px, pz) || (px - hx).hypot(pz - hz) > 8.0 {
                    units.hp[pi] = 0.0;
                    units.last_hit_cause[pi] = KillCause::Crash as u8;
                    units.last_hit_team[pi] = units.last_hit_team[ui];
                    continue;
                }
                units.pos_x[pi] = px;
                units.pos_z[pi] = pz;
                units.pos_y[pi] = terrain.sample_height(px, pz);
                units.target_x[pi] = px;
                units.target_z[pi] = pz;
                units.vel_x[pi] = 0.0;
                units.vel_z[pi] = 0.0;
                units.stationary_sec[pi] = 0.0;
                units.time_since_damaged[pi] = 0.0;
                units.transport_id[pi] = 0;
                units.order_queue[pi].clear();
                units.bazooka_state[pi] = crate::soa::BAZOOKA_STATE_RIFLE;
                units.bazooka_react_sec[pi] = -1.0;
                units.bazooka_aim_sec[pi] = 0.0;
                units.bazooka_aim_target_id[pi] = 0;
                units.bazooka_pack_sec[pi] = 0.0;
                units.bazooka_stow_sec[pi] = -1.0;
                units.flags[pi] &= !(UNIT_FLAG_DOCKED
                    | UNIT_FLAG_HOLD_FIRE
                    | UNIT_COVER_FLAGS
                    | crate::types::UNIT_FLAG_BAZOOKA_MODE);
                let cap_hp = (units.max_hp[pi] * survivor_share).max(1.0);
                units.hp[pi] = units.hp[pi].min(cap_hp).max(1.0);
            }
        }
    }

    let mut ui = 0;
    while ui < units.len() {
        if units.hp[ui] > 0.0 && (units.flags[ui] & UNIT_FLAG_ALIVE) != 0 {
            ui += 1;
            continue;
        }
        let kind = UnitKind::from_u8(units.kind[ui]).unwrap_or(UnitKind::Infantry);
        fx.unit_deaths.push(UnitDeathEvent {
            pos: [units.pos_x[ui], units.pos_y[ui], units.pos_z[ui]],
            heading: units.hull_heading[ui],
            kind,
            team: units.team[ui],
        });
        vacate_buildings(units, ui, buildings);
        record_death(counters, units, ui, kind);
        if let Some(ps) = players.get_mut(units.owner[ui] as usize) {
            ps.unit_count = ps.unit_count.saturating_sub(vars.unit(kind).supply as u16);
            ps.units_lost += 1;
        }
        // By default, only tanks and helicopters leave scrap.
        let scrap_value = vars.unit(kind).scrap_value();
        if scrap_value > 0 {
            leave_scrap(units, ui, kind, scrap_value, scrap, terrain, next_entity_id);
            counters.scrap_spawned += 1;
        }
        units.swap_remove(ui);
        if ui < spot_demands_scratch.len() {
            spot_demands_scratch.swap_remove(ui);
        }
    }

    let mut si = 0;
    while si < scrap.len() {
        if (scrap.flags[si] & SCRAP_FLAG_ACTIVE) == 0 {
            scrap.swap_remove(si);
        } else {
            si += 1;
        }
    }
}

/// Counts the death of unit `ui` by team, kind and what last hurt it (`MechanicsCounters::deaths`).
fn record_death(counters: &mut MechanicsCounters, units: &UnitStore, ui: usize, kind: UnitKind) {
    let team = units.team[ui] as usize;
    if team >= counters.deaths.len() {
        return;
    }
    let cause = KillCause::from_u8(units.last_hit_cause[ui]);
    counters.deaths[team][kind as usize][cause as usize] += 1;
    if units.last_hit_team[ui] == units.team[ui] {
        counters.friendly_deaths[team][kind as usize] += 1;
    }
}

/// Gives back the supply reserved for units that the building was yet to produce, and their price
/// if it was not finished, so could not have begun.
fn release_queue(
    vars: &GameVars,
    buildings: &mut BuildingStore,
    bi: usize,
    players: &mut [PlayerState],
) {
    let items = &mut buildings.queue[bi].items;
    let queued_supply: u32 = items.iter().map(|k| vars.unit(*k).supply).sum();
    let price: f32 = items.iter().map(|k| f32::from(vars.unit(*k).cost)).sum();
    items.clear();
    let is_unfinished = (buildings.flags[bi] & BLDG_FLAG_UNDER_CONSTRUCTION) != 0;
    if let Some(ps) = players.get_mut(buildings.owner[bi] as usize) {
        if is_unfinished {
            ps.credits += price;
        }
        ps.unit_count = ps.unit_count.saturating_sub(queued_supply as u16);
    }
}

/// Moves any Tank or Helicopter docked inside the Factory / Helipad to beside the rubble, at its
/// CURRENT HP (never deleted or trapped!).
fn eject_docked_units(
    units: &mut UnitStore,
    buildings: &BuildingStore,
    bi: usize,
    terrain: &TerrainGrid,
) {
    let bid = buildings.ids[bi];
    let docked_slot_uid = buildings.reloading_heli_id[bi];
    for ui in 0..units.len() {
        let is_docked_here = (units.flags[ui] & UNIT_FLAG_ALIVE) != 0
            && (units.docked_building_id[ui] == bid
                || (docked_slot_uid != 0
                    && units.ids[ui] == docked_slot_uid
                    && (units.flags[ui] & UNIT_FLAG_DOCKED) != 0));
        if !is_docked_here {
            continue;
        }
        let uk = UnitKind::from_u8(units.kind[ui]).unwrap_or(UnitKind::Tank);
        let door_dir = if buildings.team[bi] == 1 {
            -1.0_f32
        } else {
            1.0_f32
        };
        let raw_x = (buildings.pos_x[bi]
            + door_dir * ((buildings.footprint_x[bi] as f32) * 0.5 + 2.2))
            .clamp(2.5, terrain.width as f32 - 2.5);
        let raw_z = buildings.pos_z[bi].clamp(2.5, terrain.height as f32 - 2.5);
        let (ex, ez) = if uk.is_air() {
            (raw_x, raw_z)
        } else {
            terrain.find_nearest_footprint_passable(
                uk,
                raw_x,
                raw_z,
                uk.footprint_clearance_margin(),
                10,
            )
        };
        let ground_y = terrain.sample_height(ex, ez);
        units.pos_x[ui] = ex;
        units.pos_z[ui] = ez;
        units.pos_y[ui] = if uk.is_air() {
            ground_y.max(0.0) + HELI_HOVER_ALTITUDE
        } else {
            ground_y
        };
        units.target_x[ui] = ex;
        units.target_z[ui] = ez;
        units.vel_x[ui] = 0.0;
        units.vel_z[ui] = 0.0;
        units.docked_building_id[ui] = 0;
        units.reload_progress[ui] = 0.0;
        units.flags[ui] &= !UNIT_FLAG_DOCKED;
        let was_served_here = match units.order_queue[ui].front() {
            Some(UnitOrder::RepairAtBuilding { building_id }) => *building_id == bid,
            Some(UnitOrder::HelipadReload { helipad_id }) => *helipad_id == bid,
            _ => false,
        };
        if was_served_here {
            units.order_queue[ui].pop_front();
        }
    }
}

/// Puts the units inside a collapsed civilian building around it, badly hurt. Returns how many.
fn eject_garrison(
    vars: &GameVars,
    units: &mut UnitStore,
    buildings: &mut BuildingStore,
    bi: usize,
    terrain: &TerrainGrid,
) -> u64 {
    let (bid, bx, bz) = (buildings.ids[bi], buildings.pos_x[bi], buildings.pos_z[bi]);
    let mut occupants = std::mem::take(&mut buildings.garrison_units[bi]);
    // Belt-and-suspenders: also catch any live unit whose garrison_building_id matches `bid`
    for ui in 0..units.len() {
        let uid = units.ids[ui];
        if (units.flags[ui] & UNIT_FLAG_ALIVE) != 0
            && units.garrison_building_id[ui] == bid
            && !occupants.contains(&uid)
        {
            occupants.push(uid);
        }
    }

    let mut ejected = 0;
    for (slot, uid) in occupants.into_iter().enumerate() {
        let Some(ui) = units.index_of(uid) else {
            continue;
        };
        let kind = UnitKind::from_u8(units.kind[ui]).unwrap_or(UnitKind::Infantry);
        let ang = (slot as f32) * 1.15;
        let dist = 2.6 + ((slot / 6) as f32) * 1.5;
        let raw_x = (bx + ang.cos() * dist).clamp(2.5, terrain.width as f32 - 2.5);
        let raw_z = (bz + ang.sin() * dist).clamp(2.5, terrain.height as f32 - 2.5);
        let (ex, ez) = terrain.find_nearest_footprint_passable(
            kind,
            raw_x,
            raw_z,
            kind.footprint_clearance_margin(),
            8,
        );
        units.pos_x[ui] = ex;
        units.pos_z[ui] = ez;
        units.pos_y[ui] = terrain.sample_height(ex, ez);
        units.garrison_building_id[ui] = 0;
        units.flags[ui] &= !(UNIT_FLAG_GARRISONED | UNIT_COVER_FLAGS | UNIT_FLAG_HOLD_FIRE);
        let eject_hp = (units.max_hp[ui] * vars.cover.collapse_hp).max(10.0);
        units.hp[ui] = units.hp[ui].min(eject_hp);
        units.time_since_damaged[ui] = 0.0;
        ejected += 1;
    }
    ejected
}

fn collapse_event(buildings: &BuildingStore, bi: usize, kind: BuildingKind) -> ImpactEvent {
    let (fp_x, fp_z) = (buildings.footprint_x[bi], buildings.footprint_z[bi]);
    ImpactEvent {
        pos: [
            buildings.pos_x[bi],
            buildings.pos_y[bi] + 1.0,
            buildings.pos_z[bi],
        ],
        radius: (fp_x.max(fp_z) as f32) * 0.9,
        kind: ProjectileKind::TankShell,
        team: buildings.team[bi],
        is_building_collapse: true,
        building_kind: kind as u8,
        footprint: [fp_x, fp_z],
    }
}

/// Frees the place of dead unit `ui` in the building that it was inside of.
fn vacate_buildings(units: &UnitStore, ui: usize, buildings: &mut BuildingStore) {
    let uid = units.ids[ui];
    let garrison_bid = units.garrison_building_id[ui];
    if garrison_bid != 0 {
        if let Some(bi) = buildings.index_of(garrison_bid) {
            buildings.garrison_units[bi].retain(|&id| id != uid);
            buildings.garrison_count[bi] = buildings.garrison_units[bi].len() as u8;
        }
    }
    let docked_bid = units.docked_building_id[ui];
    if docked_bid != 0 {
        if let Some(bi) = buildings.index_of(docked_bid) {
            if buildings.reloading_heli_id[bi] == uid {
                buildings.reloading_heli_id[bi] = 0;
            }
        }
    }
}

/// Leaves a wreck worth `value` credits, where infantry and engineers can reach it.
fn leave_scrap(
    units: &UnitStore,
    ui: usize,
    kind: UnitKind,
    value: u16,
    scrap: &mut ScrapStore,
    terrain: &TerrainGrid,
    next_entity_id: &mut u32,
) {
    let (px, pz) = (units.pos_x[ui], units.pos_z[ui]);
    let (x, z) = if terrain.is_terrain_passable(UnitKind::Infantry, px, pz) {
        (px, pz)
    } else {
        terrain.find_nearest_passable(UnitKind::Infantry, px, pz, 8)
    };
    let id = *next_entity_id;
    *next_entity_id = next_entity_id.wrapping_add(1).max(1);
    let y = terrain.sample_height(x, z);
    scrap.spawn(id, x, y, z, units.hull_heading[ui], kind, value);
}
