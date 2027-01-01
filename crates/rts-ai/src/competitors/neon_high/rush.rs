//! Infantry rush of the `rush` and `air` plans: gathers a squad in front of the own base, storms the enemy
//! base before many Tanks are out, and sends smaller waves until our own Tanks take over.

use std::collections::BTreeSet;

use rts_sim::types::{PlayerCommand, UnitKind};

use crate::apm::CommandPriority;
use crate::observe::{BotObservation, ObservedUnit};

use super::geom::{dist_sq, lerp_pt, Pt};
use super::macro_plan::CmdList;
use super::state::Memory;

/// Infantry that stay out of the squad, for scouting.
pub const SCOUTS: usize = 2;
/// Size of the first wave, and of those that follow it.
pub const FIRST_WAVE: usize = 12;
const NEXT_WAVE: usize = 6;
/// With this many Tanks, Infantry go back to screening them.
const TANKS_TAKE_OVER: usize = 4;

#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct Rush {
    /// Those who wait in front of our base.
    pub gathering: BTreeSet<u32>,
    pub storming: BTreeSet<u32>,
    pub waves: u32,
    /// Latched true once Tanks take over so late-game Tank losses never pull AA/screen back into rush waves.
    pub finished: bool,
}

impl Memory {
    /// Whether production should still feed the rush.
    pub fn is_rushing(&self, tanks: usize) -> bool {
        self.playbook.opens_with_rush() && !self.rush.finished && tanks < TANKS_TAKE_OVER
    }
}

/// Commands the squad and returns its members, which nobody else may command.
pub fn micro_rush(obs: &BotObservation<'_>, mem: &mut Memory, cmds: &mut CmdList) -> BTreeSet<u32> {
    if !mem.playbook.opens_with_rush() {
        return BTreeSet::new();
    }
    let tanks = obs.my_units.iter().filter(|u| u.kind == UnitKind::Tank).count();
    if tanks >= TANKS_TAKE_OVER || obs.tick >= 7200 {
        mem.rush.finished = true;
    }
    let mut infantry: Vec<&ObservedUnit> = obs
        .my_units
        .iter()
        .filter(|u| u.kind == UnitKind::Infantry && !u.is_docked() && !u.is_garrisoned())
        .collect();
    infantry.sort_by_key(|u| u.id);
    let alive: BTreeSet<u32> = infantry.iter().map(|u| u.id).collect();
    mem.rush.gathering.retain(|id| alive.contains(id));
    mem.rush.storming.retain(|id| alive.contains(id));
    if mem.is_rushing(tanks) {
        let scouts: BTreeSet<u32> = infantry.iter().take(SCOUTS).map(|u| u.id).collect();
        let new = infantry.iter().map(|u| u.id).filter(|id| !scouts.contains(id));
        let recruits: Vec<u32> = new.filter(|id| !mem.rush.storming.contains(id)).collect();
        mem.rush.gathering.extend(recruits);
    } else {
        mem.rush.gathering.clear();
    }

    // Defending the base comes first for those who have not left yet (including when facing a bigger rush!).
    let defend_home = mem.base_threat.is_some()
        || (mem.rush_defense_active(obs) && (mem.rush.waves > 0 || mem.enemy_rush_inf_peak >= if mem.is_team_mode { 16 } else { 8 }));
    if !defend_home {
        let wave = if mem.rush.waves == 0 { FIRST_WAVE } else { NEXT_WAVE };
        if mem.rush.gathering.len() >= wave {
            let wave = std::mem::take(&mut mem.rush.gathering);
            mem.rush.storming.extend(wave);
            mem.rush.waves += 1;
        }
        let waiting = members(&infantry, &mem.rush.gathering);
        gather(obs, mem, &waiting, cmds);
    }
    let storming = members(&infantry, &mem.rush.storming);
    storm(obs, mem, &storming, cmds);

    let mut busy = mem.rush.storming.clone();
    if !defend_home {
        busy.extend(&mem.rush.gathering);
    }
    busy
}

fn members<'a>(infantry: &[&'a ObservedUnit], ids: &BTreeSet<u32>) -> Vec<&'a ObservedUnit> {
    infantry.iter().copied().filter(|u| ids.contains(&u.id)).collect()
}

fn gather(obs: &BotObservation<'_>, mem: &mut Memory, squad: &[&ObservedUnit], cmds: &mut CmdList) {
    let home = mem.home_pt(obs);
    let raw = lerp_pt(home, mem.enemy_base_guess, 0.16);
    let spot = obs.find_nearest_fair_passable(UnitKind::Infantry, raw.0, raw.1, 10);
    let late: Vec<u32> = squad
        .iter()
        .filter(|u| !u.is_moving() && dist_sq(u.x, u.z, spot.0, spot.1) > 10.0 * 10.0 && mem.can_order(u.id, obs.tick, 50))
        .map(|u| u.id)
        .collect();
    if !late.is_empty() {
        mem.mark_ordered(&late, obs.tick);
        let facing = (mem.enemy_base_guess.1 - spot.1).atan2(mem.enemy_base_guess.0 - spot.0);
        cmds.push((CommandPriority::ArmyMovement, PlayerCommand::FormationMove {
            player_id: obs.player_id, unit_ids: late, center_x: spot.0, center_z: spot.1, facing_rad: facing, spacing: 2.8, shift_queue: false,
        }));
    }
}

fn storm(obs: &BotObservation<'_>, mem: &mut Memory, squad: &[&ObservedUnit], cmds: &mut CmdList) {
    if squad.is_empty() {
        return;
    }
    let (tick, pid, home) = (obs.tick, obs.player_id, mem.home_pt(obs));
    let near = |u: &ObservedUnit, p: Pt, r: f32| dist_sq(u.x, u.z, p.0, p.1) <= r * r;
    let n = squad.len() as f32;
    let (cx, cz) = (squad.iter().map(|u| u.x).sum::<f32>() / n, squad.iter().map(|u| u.z).sum::<f32>() / n);

    // Never march a smaller Infantry wave head-first into a bigger or fortified Infantry wall!
    let enemy_inf_eff: f32 = obs.enemy_units.iter()
        .filter(|e| e.kind == UnitKind::Infantry && dist_sq(e.x, e.z, cx, cz) <= 30.0 * 30.0)
        .map(|e| if e.is_fortified() || e.is_garrisoned() { 1.75 } else { 1.0 })
        .sum();
    let enemy_inf_raw = obs.enemy_units.iter()
        .filter(|e| e.kind == UnitKind::Infantry && dist_sq(e.x, e.z, cx, cz) <= 30.0 * 30.0)
        .count();
    let enemy_bldg_dying = obs.enemy_buildings.iter()
        .any(|b| b.kind.is_production() && b.hp < b.max_hp * 0.55 && dist_sq(b.x, b.z, cx, cz) <= 30.0 * 30.0);
    if enemy_inf_eff > n * 1.25 && !enemy_bldg_dying {
        if enemy_inf_raw >= 10 && squad.len() < enemy_inf_raw && tick >= 3600 {
            mem.rush.finished = true;
            mem.rush.storming.clear();
        }
        let retreat = obs.find_nearest_fair_passable(UnitKind::Infantry, lerp_pt((cx, cz), home, 0.45).0, lerp_pt((cx, cz), home, 0.45).1, 8);
        let ids: Vec<u32> = squad.iter().filter(|u| mem.can_order(u.id, tick, 24)).map(|u| u.id).collect();
        if !ids.is_empty() {
            mem.mark_ordered(&ids, tick);
            cmds.push((CommandPriority::CriticalSurvival, PlayerCommand::Move {
                player_id: pid, unit_ids: ids, x: retreat.0, z: retreat.1, shift_queue: false,
            }));
        }
        return;
    }

    let target = storm_target(mem, squad);
    let focus_inf = obs.enemy_units.iter()
        .filter(|e| matches!(e.kind, UnitKind::Infantry | UnitKind::Engineer) && dist_sq(e.x, e.z, cx, cz) <= 24.0 * 24.0)
        .min_by(|a, b| {
            let sa = a.hp + if a.is_fortified() { 80.0 } else { 0.0 } + dist_sq(a.x, a.z, cx, cz) * 0.12;
            let sb = b.hp + if b.is_fortified() { 80.0 } else { 0.0 } + dist_sq(b.x, b.z, cx, cz) * 0.12;
            sa.total_cmp(&sb)
        });
    let (mut dig_in, mut pack_up, mut march) = (Vec::new(), Vec::new(), Vec::new());
    let mut shoot: Vec<(u32, u32)> = Vec::new();
    for u in squad {
        let tank_near = obs
            .enemy_units
            .iter()
            .any(|e| matches!(e.kind, UnitKind::Tank | UnitKind::Helicopter) && near(u, (e.x, e.z), 29.0));
        let is_dug_in = u.is_fortified() || u.is_fortifying();
        if tank_near {
            if !is_dug_in && mem.can_order(u.id, tick, 40) {
                dig_in.push(u.id);
            }
            continue;
        }
        let near_soldier = focus_inf.filter(|e| near(u, (e.x, e.z), 17.5)).or_else(|| {
            obs.enemy_units.iter()
                .filter(|e| matches!(e.kind, UnitKind::Infantry | UnitKind::Engineer) && near(u, (e.x, e.z), 17.5))
                .min_by(|a, b| dist_sq(u.x, u.z, a.x, a.z).total_cmp(&dist_sq(u.x, u.z, b.x, b.z)))
        });
        if let Some(es) = near_soldier {
            // Force immediate 0.45s bazooka->rifle switch and focus-fire weakened enemy rifles!
            if u.is_bazooka_mode() || !u.is_shooting() {
                if mem.can_order(u.id, tick, 18) {
                    shoot.push((es.id, u.id));
                }
            }
            continue;
        }
        let building = obs
            .enemy_buildings
            .iter()
            .filter(|b| b.kind.is_production() && near(u, (b.x, b.z), 30.0))
            .min_by(|a, b| a.hp.total_cmp(&b.hp).then(a.id.cmp(&b.id)));
        if let Some(b) = building {
            if mem.can_order(u.id, tick, 120) {
                shoot.push((b.id, u.id));
            }
        } else if mem.can_order(u.id, tick, if is_dug_in { 60 } else { 100 }) {
            if is_dug_in { pack_up.push(u.id) } else { march.push(u.id) }
        }
    }
    if !dig_in.is_empty() {
        mem.mark_ordered(&dig_in, tick);
        cmds.push((CommandPriority::CriticalSurvival, PlayerCommand::Fortify {
            player_id: pid, unit_ids: dig_in, enable: Some(true), shift_queue: false,
        }));
    }
    shoot.sort_unstable();
    for group in shoot.chunk_by(|a, b| a.0 == b.0) {
        let unit_ids: Vec<u32> = group.iter().map(|s| s.1).collect();
        mem.mark_ordered(&unit_ids, tick);
        cmds.push((CommandPriority::TacticalMicro, PlayerCommand::AttackEntity {
            player_id: pid, unit_ids, target_id: group[0].0, shift_queue: false,
        }));
    }
    march.extend(pack_up);
    attack_move(obs, mem, march, target, 0, cmds);
}

/// The nearest known production building, or where the enemy base should be.
fn storm_target(mem: &Memory, squad: &[&ObservedUnit]) -> Pt {
    let n = squad.len() as f32;
    let (cx, cz) = (squad.iter().map(|u| u.x).sum::<f32>() / n, squad.iter().map(|u| u.z).sum::<f32>() / n);
    mem.enemy_buildings
        .values()
        .min_by(|a, b| dist_sq(a.x, a.z, cx, cz).total_cmp(&dist_sq(b.x, b.z, cx, cz)))
        .map_or(mem.enemy_base_guess, |b| (b.x, b.z))
}

fn attack_move(
    obs: &BotObservation<'_>,
    mem: &mut Memory,
    ids: Vec<u32>,
    to: Pt,
    cooldown: u32,
    cmds: &mut CmdList,
) {
    let unit_ids: Vec<u32> = ids.into_iter().filter(|&id| mem.can_order(id, obs.tick, cooldown)).collect();
    if unit_ids.is_empty() {
        return;
    }
    mem.mark_ordered(&unit_ids, obs.tick);
    cmds.push((CommandPriority::ArmyMovement, PlayerCommand::AttackMove {
        player_id: obs.player_id, unit_ids, x: to.0, z: to.1, shift_queue: false,
    }));
}
