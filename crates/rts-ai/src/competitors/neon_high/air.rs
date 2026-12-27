//! Helicopter pack of the `air` plan. Tanks cannot shoot at Helicopters, so the pack hunts Tanks
//! and Engineers that have no Bazooka Infantry near them, and stays away from all others.

use rts_sim::types::{BuildingKind, PlayerCommand, UnitKind};

use crate::apm::CommandPriority;
use crate::observe::{BotObservation, ObservedUnit};

use super::geom::{clamp_map, dist, dist_sq, lerp_pt, step_toward, Pt};
use super::macro_plan::CmdList;
use super::state::Memory;

/// Bazookas reach 31 tiles, and Infantry may come closer while the pack attacks.
const DANGER: f32 = 36.0;
/// The pack accepts one Bazooka for this many Helicopters.
const HELIS_PER_BAZOOKA: usize = 2;

/// Commands all Helicopters.
pub fn micro_air_pack(obs: &BotObservation<'_>, mem: &mut Memory, cmds: &mut CmdList) {
    let (tick, pid, home) = (obs.tick, obs.player_id, mem.home_pt(obs));
    let pads: Vec<Pt> = obs
        .my_buildings
        .iter()
        .filter(|b| b.kind == BuildingKind::Helipad && b.is_complete())
        .map(|b| (b.x, b.z))
        .collect();
    let (mut pack, mut spent): (Vec<&ObservedUnit>, Vec<&ObservedUnit>) = obs
        .my_units
        .iter()
        .filter(|u| u.kind == UnitKind::Helicopter && !u.is_docked())
        .partition(|h| !h.is_low_ammo() && h.hp >= h.max_hp * 0.55);
    if pads.is_empty() {
        pack.append(&mut spent);
    }
    let resting: Vec<u32> = spent
        .iter()
        .filter(|h| (!h.is_moving() || h.is_shooting()) && mem.can_order(h.id, tick, 60))
        .map(|h| h.id)
        .collect();
    if !resting.is_empty() {
        mem.mark_ordered(&resting, tick);
        cmds.push((CommandPriority::CriticalSurvival, PlayerCommand::RepairAtBuilding {
            player_id: pid, unit_ids: resting, building_id: 0, shift_queue: false,
        }));
    }
    if pack.is_empty() {
        return;
    }
    let n = pack.len() as f32;
    let center = (pack.iter().map(|h| h.x).sum::<f32>() / n, pack.iter().map(|h| h.z).sum::<f32>() / n);
    let bold = pack.len() / HELIS_PER_BAZOOKA;

    let here = bazookas(mem, tick, center);
    if here > bold && pack.iter().any(|h| h.hp < h.max_hp * 0.9) {
        let ids: Vec<u32> = pack.iter().map(|h| h.id).filter(|&id| mem.can_order(id, tick, 30)).collect();
        fly(obs, mem, ids, step_toward(center, home, 40.0), CommandPriority::CriticalSurvival, cmds);
        return;
    }
    if let Some(prey) = pick_prey(obs, mem, center, bold) {
        let unit_ids: Vec<u32> = pack.iter().map(|h| h.id).filter(|&id| mem.can_order(id, tick, 24)).collect();
        if !unit_ids.is_empty() {
            mem.mark_ordered(&unit_ids, tick);
            cmds.push((CommandPriority::TacticalMicro, PlayerCommand::AttackEntity {
                player_id: pid, unit_ids, target_id: prey, shift_queue: false,
            }));
        }
        return;
    }
    let ids: Vec<u32> = pack
        .iter()
        .filter(|h| !h.is_moving() && mem.can_order(h.id, tick, 40))
        .map(|h| h.id)
        .collect();
    let spot = patrol_spot(obs, mem, home, bold);
    fly(obs, mem, ids, spot, CommandPriority::ArmyMovement, cmds);
}

/// Enemy Infantry seen near `p` lately.
fn bazookas(mem: &Memory, tick: u32, p: Pt) -> usize {
    mem.enemy_units
        .values()
        .filter(|e| {
            e.kind == UnitKind::Infantry
                && tick.saturating_sub(e.last_seen_tick) <= 300
                && dist_sq(e.x, e.z, p.0, p.1) <= DANGER * DANGER
        })
        .count()
}

fn pick_prey(obs: &BotObservation<'_>, mem: &Memory, center: Pt, bold: usize) -> Option<u32> {
    let mut best: Option<(f32, u32)> = None;
    for e in &obs.enemy_units {
        let risk = bazookas(mem, obs.tick, (e.x, e.z));
        let alone = usize::from(e.kind == UnitKind::Infantry);
        if risk > bold + alone {
            continue;
        }
        let worth = match e.kind {
            UnitKind::Engineer => 90.0,
            UnitKind::Helicopter => 110.0,
            UnitKind::Tank => 100.0,
            UnitKind::Infantry => 40.0,
        };
        let score = worth + 60.0 * (1.0 - e.hp / e.max_hp.max(1.0))
            - dist(e.x, e.z, center.0, center.1)
            - 25.0 * risk as f32;
        if best.is_none_or(|(s, _)| score > s) {
            best = Some((score, e.id));
        }
    }
    best.map(|(_, id)| id)
}

/// Goes round the oil derricks on the enemy's side and the front line, except where Bazookas are.
fn patrol_spot(obs: &BotObservation<'_>, mem: &Memory, home: Pt, bold: usize) -> Pt {
    let enemy = mem.enemy_base_guess;
    let mut spots: Vec<Pt> = obs
        .oil_derricks
        .iter()
        .filter(|d| dist_sq(d.x, d.z, enemy.0, enemy.1) < dist_sq(d.x, d.z, home.0, home.1))
        .map(|d| (d.x, d.z))
        .collect();
    spots.push(lerp_pt(home, enemy, 0.62));
    spots.retain(|&p| bazookas(mem, obs.tick, p) <= bold);
    if spots.is_empty() {
        return lerp_pt(home, enemy, 0.40);
    }
    spots[(obs.tick / 200) as usize % spots.len()]
}

fn fly(
    obs: &BotObservation<'_>,
    mem: &mut Memory,
    unit_ids: Vec<u32>,
    to: Pt,
    priority: CommandPriority,
    cmds: &mut CmdList,
) {
    if unit_ids.is_empty() {
        return;
    }
    mem.mark_ordered(&unit_ids, obs.tick);
    let (x, z) = clamp_map(obs, to.0, to.1, 8.0);
    cmds.push((priority, PlayerCommand::Move {
        player_id: obs.player_id, unit_ids, x, z, shift_queue: false,
    }));
}
