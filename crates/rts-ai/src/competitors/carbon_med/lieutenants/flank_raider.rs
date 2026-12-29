//! `FlankRaiderLieutenant`: Mobile Tank detachment sweeping wide to strike side/rear armor,
//! snipe Engineers, and disrupt enemy Oil Derricks.

use rts_sim::types::{BuildingKind, UnitKind, NEUTRAL_ID};

use crate::competitors::carbon_med::interface::{
    Lieutenant, LieutenantContext, LieutenantOutput, LieutenantReport, MissionStatus, Objective,
    OrderPriority,
};
use crate::competitors::carbon_med::lieutenants::{
    centroid, combat_value, idle_output, lt_attack, lt_dock_repair, lt_form, lt_move,
    nearest_enemy, pick_focus_target, resolve_units,
};
use crate::geo::{clamp_map, flank_waypoint};

#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct FlankRaiderLieutenant;

impl FlankRaiderLieutenant {
    pub fn new() -> Self { Self }
}

impl Lieutenant for FlankRaiderLieutenant {
    fn role_name(&self) -> &'static str { "flank_raider" }
    fn preferred_unit_kinds(&self) -> &'static [UnitKind] { &[UnitKind::Tank] }
    fn to_state(&self) -> crate::competitors::carbon_med::lieutenants::LieutenantState {
        crate::competitors::carbon_med::lieutenants::LieutenantState::FlankRaider(self.clone())
    }

    fn step(&mut self, ctx: &LieutenantContext<'_>) -> LieutenantOutput {
        let (obs, intel, pid) = (ctx.obs, ctx.intel, ctx.player_id);
        let mut intents = Vec::new();
        let tanks: Vec<_> = resolve_units(obs, ctx.assigned_units).into_iter()
            .filter(|u| u.kind == UnitKind::Tank && !u.is_docked()).collect();
        if tanks.is_empty() {
            return idle_output(ctx.id, self.role_name(), intents, Vec::new(), MissionStatus::Idle, 0.0, None);
        }

        let cent = centroid(&tanks).unwrap_or(intel.map.home);
        let (target, side, standoff) = match &ctx.directive.objective {
            Objective::FlankArc { target, side, standoff } => (*target, *side, *standoff),
            Objective::AssaultTarget { pos, .. } => (*pos, 1.0, 26.0),
            _ => (intel.primary_enemy_target(obs), 1.0, 38.0),
        };
        let local_enemy = intel.threat.local_enemy_danger(obs, cent.0, cent.1, 48.0);
        let has_fac = obs.my_buildings.iter().any(|b| b.kind == BuildingKind::Factory && b.is_complete());

        let mut active = Vec::new();
        for t in &tanks {
            if t.hp / t.max_hp.max(1.0) < ctx.params.tank_retreat_hp {
                if let Some((e, d)) = nearest_enemy(obs, t.x, t.z, 48.0, |_| true) {
                    if d < 46.0 {
                        let (dx, dz) = (t.x - e.x, t.z - e.z);
                        let l = dx.hypot(dz).max(1e-3);
                        let (rx, rz) = clamp_map(obs, t.x + (dx / l) * 10.5, t.z + (dz / l) * 10.5, 5.0);
                        intents.push(lt_move(ctx.id, OrderPriority::EmergencySurvival, pid, vec![t.id], rx, rz, "raider_reverse"));
                        continue;
                    }
                }
                if has_fac {
                    intents.push(lt_dock_repair(ctx.id, OrderPriority::EmergencySurvival, pid, vec![t.id], "raider_dock"));
                    continue;
                }
            }
            active.push(*t);
        }

        if !active.is_empty() {
            let ids: Vec<u32> = active.iter().map(|t| t.id).collect();
            let ac = centroid(&active).unwrap_or(cent);
            if let Some((v, _)) = nearest_enemy(obs, ac.0, ac.1, 20.0, |e| {
                e.kind == UnitKind::Engineer || (e.kind == UnitKind::Infantry && !e.is_fortified() && !e.is_garrisoned())
            }) {
                if (v.x - ac.0).hypot(v.z - ac.1) <= 9.0 {
                    intents.push(lt_move(ctx.id, OrderPriority::LethalTactical, pid, ids, v.x, v.z, "raider_crush"));
                } else {
                    intents.push(lt_attack(ctx.id, OrderPriority::LethalTactical, pid, ids, v.id, "raider_snipe_eng"));
                }
            } else if let Some(tid) = pick_focus_target(obs, ac.0, ac.1, 49.0, false) {
                let target_pos = obs.enemy_units.iter().find(|e| e.id == tid).map(|e| (e.x, e.z))
                    .or_else(|| obs.enemy_buildings.iter().find(|b| b.id == tid).map(|b| (b.x, b.z)));
                if let Some((tx, tz)) = target_pos.filter(|&(tx, tz)| active.len() >= 2 && (tx - ac.0).hypot(tz - ac.1) > 44.0) {
                    let (dx, dz) = (tx - ac.0, tz - ac.1);
                    let l = dx.hypot(dz).max(1e-3);
                    let (wx, wz) = clamp_map(obs, tx - (dx / l) * 42.0, tz - (dz / l) * 42.0, 5.0);
                    let facing = dz.atan2(dx);
                    intents.push(lt_form(ctx.id, OrderPriority::Maneuver, pid, ids, wx, wz, facing, 1.25, 1, "raider_close_line"));
                } else {
                    intents.push(lt_attack(ctx.id, OrderPriority::LethalTactical, pid, ids, tid, "raider_flank_fire"));
                }
            } else {
                let wp = obs.oil_derricks.iter()
                    .filter(|d| d.team != obs.team_id && d.team != NEUTRAL_ID)
                    .min_by(|a, b| (a.x - ac.0).hypot(a.z - ac.1).total_cmp(&(b.x - ac.0).hypot(b.z - ac.1)))
                    .map_or_else(
                        || flank_waypoint(obs, intel.map.home.0, intel.map.home.1, target.0, target.1, side, 1.15, standoff),
                        |d| flank_waypoint(obs, intel.map.home.0, intel.map.home.1, d.x, d.z, side, 0.5, 22.0),
                    );
                if (ac.0 - wp.0).hypot(ac.1 - wp.1) > 8.0 {
                    let facing = (target.1 - wp.1).atan2(target.0 - wp.0);
                    intents.push(lt_form(ctx.id, OrderPriority::Maneuver, pid, ids, wp.0, wp.1, facing, 1.25, 1, "raider_swing"));
                }
            }
        }

        LieutenantOutput {
            intents, support_requests: Vec::new(),
            report: LieutenantReport {
                id: ctx.id, role: self.role_name(), assigned_count: tanks.len(), combat_ready_value: combat_value(&tanks),
                centroid: Some(cent), status: if local_enemy > 100.0 { MissionStatus::Engaged } else { MissionStatus::MovingToPosition },
                local_enemy_value: local_enemy, needs_reinforcements: None,
            },
        }
    }
}
