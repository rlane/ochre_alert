//! `AirliftDropLieutenant`: Coordinates 1 transport Helicopter + Infantry/Engineers along wide
//! perimeter routes to drop behind enemy production or seize far Oil Derricks.

use rts_sim::types::UnitKind;

use crate::competitors::carbon_med::interface::{
    Lieutenant, LieutenantContext, LieutenantOutput, LieutenantReport, MissionStatus, Objective,
    OrderPriority,
};
use crate::competitors::carbon_med::lieutenants::{
    combat_value, lt_fortify, lt_load, lt_move, lt_reload_heli, lt_repair_bldg, lt_unload,
    resolve_units,
};
use crate::geo::clamp_map;

#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct AirliftDropLieutenant {
    stage: u8,
}

impl AirliftDropLieutenant {
    pub fn new() -> Self { Self::default() }
}

impl Lieutenant for AirliftDropLieutenant {
    fn role_name(&self) -> &'static str { "airlift_drop" }
    fn preferred_unit_kinds(&self) -> &'static [UnitKind] { &[UnitKind::Helicopter, UnitKind::Infantry, UnitKind::Engineer] }
    fn to_state(&self) -> crate::competitors::carbon_med::lieutenants::LieutenantState {
        crate::competitors::carbon_med::lieutenants::LieutenantState::AirliftDrop(self.clone())
    }

    fn step(&mut self, ctx: &LieutenantContext<'_>) -> LieutenantOutput {
        let (obs, intel, pid) = (ctx.obs, ctx.intel, ctx.player_id);
        let mut intents = Vec::new();
        let all = resolve_units(obs, ctx.assigned_units);
        let heli = all.iter().find(|u| u.kind == UnitKind::Helicopter && !u.is_docked()).copied();
        let ground: Vec<_> = all.iter()
            .filter(|u| matches!(u.kind, UnitKind::Infantry | UnitKind::Engineer) && !u.is_docked() && !u.is_garrisoned())
            .copied().collect();

        let Some(heli) = heli else {
            self.stage = 0;
            let fort: Vec<u32> = ground.iter().filter(|u| u.kind == UnitKind::Infantry && !u.is_fortified() && !u.is_fortifying()).map(|u| u.id).collect();
            if !fort.is_empty() {
                intents.push(lt_fortify(ctx.id, OrderPriority::EmergencySurvival, pid, fort, true, "airlift_stranded_fortify"));
            }
            return LieutenantOutput {
                intents, support_requests: Vec::new(),
                report: LieutenantReport {
                    id: ctx.id, role: self.role_name(), assigned_count: ground.len(), combat_ready_value: combat_value(&ground),
                    centroid: ground.first().map(|u| (u.x, u.z)),
                    status: if ground.is_empty() { MissionStatus::Idle } else { MissionStatus::Completed },
                    local_enemy_value: 0.0, needs_reinforcements: None,
                },
            };
        };

        let (drop_zone, target_derrick_id) = match &ctx.directive.objective {
            Objective::AirliftRaid { drop_zone, target_derrick_id, .. } => (*drop_zone, *target_derrick_id),
            _ => (intel.map.axis_point(0.92, 30.0), None),
        };
        let corner = if heli.x + (obs.map_height as f32 - heli.z) > obs.map_width as f32 {
            clamp_map(obs, obs.map_width as f32 - 18.0, 18.0, 12.0)
        } else {
            clamp_map(obs, 18.0, obs.map_height as f32 - 18.0, 12.0)
        };

        if heli.hp < heli.max_hp * 0.35 && self.stage < 2 {
            intents.push(lt_reload_heli(ctx.id, OrderPriority::EmergencySurvival, pid, vec![heli.id], "airlift_abort_rtb"));
            return LieutenantOutput {
                intents, support_requests: Vec::new(),
                report: LieutenantReport {
                    id: ctx.id, role: self.role_name(), assigned_count: all.len(), combat_ready_value: combat_value(&all),
                    centroid: Some((heli.x, heli.z)), status: MissionStatus::Retreating, local_enemy_value: 0.0, needs_reinforcements: None,
                },
            };
        }

        if heli.passengers == 0 && self.stage <= 1 && !ground.is_empty() {
            let mut pax: Vec<u32> = ground.iter().take(6).map(|u| u.id).collect();
            pax.push(heli.id);
            intents.push(lt_load(ctx.id, OrderPriority::CombatPositioning, pid, pax, heli.id, "airlift_load"));
            self.stage = 1;
        } else if heli.passengers > 0 {
            if self.stage == 1 && (heli.x - corner.0).hypot(heli.z - corner.1) > 24.0 && (heli.x - drop_zone.0).hypot(heli.z - drop_zone.1) > 52.0 {
                intents.push(lt_move(ctx.id, OrderPriority::Maneuver, pid, vec![heli.id], corner.0, corner.1, "airlift_perimeter"));
            } else {
                self.stage = 2;
                let (ux, uz) = clamp_map(obs, drop_zone.0, drop_zone.1, 8.0);
                let safe = if intel.threat.air_danger_at(ux, uz) > 1.8 {
                    let (dx, dz) = (intel.map.home.0 - ux, intel.map.home.1 - uz);
                    let l = dx.hypot(dz).max(1.0);
                    clamp_map(obs, ux + (dx / l) * 16.0, uz + (dz / l) * 16.0, 8.0)
                } else { (ux, uz) };
                intents.push(lt_unload(ctx.id, OrderPriority::LethalTactical, pid, vec![heli.id], safe.0, safe.1, "airlift_unload"));
            }
        } else if self.stage >= 2 {
            self.stage = 3;
            let inf: Vec<u32> = ground.iter().filter(|u| u.kind == UnitKind::Infantry && !u.is_fortified() && !u.is_fortifying()).map(|u| u.id).collect();
            if !inf.is_empty() {
                intents.push(lt_fortify(ctx.id, OrderPriority::EmergencySurvival, pid, inf, true, "airlift_drop_fortify"));
            }
            if let Some(did) = target_derrick_id {
                let eng: Vec<u32> = ground.iter().filter(|u| u.kind == UnitKind::Engineer).map(|u| u.id).collect();
                if !eng.is_empty() {
                    intents.push(lt_repair_bldg(ctx.id, OrderPriority::LogisticsAndDerricks, pid, eng, did, "airlift_cap_derrick"));
                }
            }
        }

        let status = match self.stage { 0 => MissionStatus::Idle, 1 | 2 => MissionStatus::MovingToPosition, _ => MissionStatus::Completed };
        LieutenantOutput {
            intents, support_requests: Vec::new(),
            report: LieutenantReport {
                id: ctx.id, role: self.role_name(), assigned_count: all.len(), combat_ready_value: combat_value(&all),
                centroid: Some((heli.x, heli.z)), status,
                local_enemy_value: intel.threat.local_enemy_danger(obs, heli.x, heli.z, 36.0), needs_reinforcements: None,
            },
        }
    }
}
