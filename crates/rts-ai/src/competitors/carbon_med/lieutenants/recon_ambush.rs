//! `ReconAmbushLieutenant`: Early-game wide lateral FoW scout revealing Oil Derricks & bases,
//! transitioning into stealth Hold-Fire spotters in Forests/Buildings ahead of Tank lines.

use rts_sim::types::UnitKind;

use crate::competitors::carbon_med::interface::{
    Lieutenant, LieutenantContext, LieutenantOutput, LieutenantReport, MissionStatus, Objective,
    OrderIntent, OrderPriority, Posture, SupportRequest,
};
use crate::competitors::carbon_med::lieutenants::{
    centroid, combat_value, idle_output, lt_attack, lt_fortify, lt_garrison, lt_hold_fire, lt_move,
    lt_ungarrison, resolve_units,
};
use crate::geo::{find_nearest_stealth_cover, nearest_unexplored_in_sector, StealthCover};
use crate::observe::ObservedUnit;

#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct ReconAmbushLieutenant {
    scout_toggle: u32,
}

impl ReconAmbushLieutenant {
    pub fn new() -> Self { Self::default() }
}

impl Lieutenant for ReconAmbushLieutenant {
    fn role_name(&self) -> &'static str { "recon_ambush" }
    fn preferred_unit_kinds(&self) -> &'static [UnitKind] { &[UnitKind::Infantry] }
    fn to_state(&self) -> crate::competitors::carbon_med::lieutenants::LieutenantState {
        crate::competitors::carbon_med::lieutenants::LieutenantState::ReconAmbush(self.clone())
    }

    fn step(&mut self, ctx: &LieutenantContext<'_>) -> LieutenantOutput {
        let (obs, intel, pid) = (ctx.obs, ctx.intel, ctx.player_id);
        let units: Vec<_> = resolve_units(obs, ctx.assigned_units).into_iter()
            .filter(|u| u.kind == UnitKind::Infantry && !u.is_docked()).collect();
        let mut intents = Vec::new();
        let mut requests = Vec::new();
        if units.is_empty() {
            return idle_output(ctx.id, self.role_name(), intents, requests, MissionStatus::Idle, 0.0, Some((UnitKind::Infantry, 1)));
        }
        if obs.economy.artillery_cooldown_sec <= 0.1 && (obs.tick >= 90 * 20 || obs.economy.credits >= 2200.0) {
            if let Some((cx, cz, val)) = intel.threat.best_artillery_target(obs, intel.map.home.0, intel.map.home.1, 500.0) {
                if val >= 380.0 {
                    requests.push(SupportRequest::Artillery {
                        requester: ctx.id, x: cx, z: cz, urgency: 0.89,
                        estimated_damage_value: val, reason: "spotter_arty_call",
                    });
                }
            }
        }

        for u in &units {
            if u.is_garrisoned() {
                if let Some(b) = obs.civilian_buildings.iter().find(|b| {
                    b.team == obs.team_id && (b.x - u.x).hypot(b.z - u.z) < 2.5 && b.hp <= b.max_hp * ctx.params.garrison_evac_hp
                }) {
                    intents.push(lt_ungarrison(ctx.id, OrderPriority::EmergencySurvival, pid, b.id, "evac_scout_bldg"));
                }
            }
        }

        let mut local_enemy = 0.0_f32;
        let base_facing = intel.map.forward_heading();
        let n = units.len();
        for (idx, u) in units.iter().enumerate() {
            local_enemy += intel.threat.local_enemy_danger(obs, u.x, u.z, 34.0);
            if !u.is_garrisoned() && !u.is_fortified() && !u.is_fortifying()
                && intel.threat.nearest_enemy_tank_dist(u.x, u.z).is_some_and(|(d, _)| d < 21.0)
            {
                intents.push(lt_fortify(ctx.id, OrderPriority::EmergencySurvival, pid, vec![u.id], true, "scout_anticrush"));
                continue;
            }
            match &ctx.directive.objective {
                Objective::ScoutFog { origin, dir_rad, .. } => {
                    const OFFSETS: [f32; 5] = [-1.35, 1.35, 0.0, -0.75, 0.75];
                    let sector = dir_rad + OFFSETS[(idx + self.scout_toggle as usize) % OFFSETS.len()];
                    if let Some((sx, sz)) = nearest_unexplored_in_sector(obs, origin.0, origin.1, sector, 0.55, 22.0, intel.map.base_span.max(180.0)) {
                        if !u.is_moving() {
                            intents.push(lt_move(ctx.id, OrderPriority::Maneuver, pid, vec![u.id], sx, sz, "scout_fog"));
                        }
                    } else if obs.tick > 95 * 20 {
                        let (wx, wz) = intel.map.axis_point(0.48, ((idx as f32) - 1.0) * 32.0);
                        self.position_stealth_spotter(ctx, u, wx, wz, &mut intents);
                    } else {
                        self.scout_toggle = self.scout_toggle.wrapping_add(1);
                        let lat = if self.scout_toggle.is_multiple_of(2) { 48.0 } else { -48.0 };
                        let (ax, az) = intel.map.axis_point(0.50, lat);
                        if (u.x - ax).hypot(u.z - az) > 10.0 && !u.is_moving() {
                            intents.push(lt_move(ctx.id, OrderPriority::Maneuver, pid, vec![u.id], ax, az, "scout_patrol"));
                        }
                    }
                }
                Objective::ScreenLine { center, facing, depth_ahead, width } => {
                    let lat = if n <= 1 { 0.0 } else { ((idx as f32 / (n - 1) as f32) - 0.5) * width };
                    let (fx, fz) = (facing.cos(), facing.sin());
                    self.position_stealth_spotter(ctx, u, center.0 + fx * depth_ahead - fz * lat, center.1 + fz * depth_ahead + fx * lat, &mut intents);
                }
                Objective::SectorControl { anchor, radius } => {
                    let ang = base_facing + (idx as f32) * 1.1;
                    let off = if n == 1 { 0.0 } else { (radius * 0.45).min(14.0) };
                    self.position_stealth_spotter(ctx, u, anchor.0 + ang.cos() * off, anchor.1 + ang.sin() * off, &mut intents);
                }
                _ => {
                    let (wx, wz) = intel.map.axis_point(0.50, ((idx as f32) - 1.0) * 28.0);
                    self.position_stealth_spotter(ctx, u, wx, wz, &mut intents);
                }
            }
        }

        LieutenantOutput {
            intents, support_requests: requests,
            report: LieutenantReport {
                id: ctx.id, role: self.role_name(), assigned_count: units.len(), combat_ready_value: combat_value(&units),
                centroid: centroid(&units), status: MissionStatus::Holding,
                local_enemy_value: local_enemy / units.len().max(1) as f32,
                needs_reinforcements: (units.len() < 2).then_some((UnitKind::Infantry, 1)),
            },
        }
    }
}

impl ReconAmbushLieutenant {
    fn position_stealth_spotter(&self, ctx: &LieutenantContext<'_>, u: &ObservedUnit, wx: f32, wz: f32, intents: &mut Vec<OrderIntent>) {
        let (obs, pid) = (ctx.obs, ctx.player_id);
        let stealth = ctx.directive.posture == Posture::StealthHold;
        let dist_want = (u.x - wx).hypot(u.z - wz);

        if (u.is_garrisoned() || (u.is_fortified() && dist_want < 28.0)) && dist_want < 32.0 {
            let ambush = obs.enemy_units.iter().find(|e| {
                let d = (e.x - u.x).hypot(e.z - u.z);
                (e.kind == UnitKind::Infantry && d <= 6.2) || (e.kind != UnitKind::Infantry && d <= 3.5)
            });
            if stealth {
                if let Some(tgt) = ambush {
                    intents.push(lt_attack(ctx.id, OrderPriority::LethalTactical, pid, vec![u.id], tgt.id, "ambush_snipe"));
                } else if !u.is_hold_fire() {
                    intents.push(lt_hold_fire(ctx.id, OrderPriority::CombatPositioning, pid, vec![u.id], true, "spotter_hf_on"));
                }
            } else if u.is_hold_fire() {
                intents.push(lt_hold_fire(ctx.id, OrderPriority::CombatPositioning, pid, vec![u.id], false, "spotter_hf_off"));
            }
            return;
        }

        if let Some(cover) = find_nearest_stealth_cover(obs, wx, wz, 32.0) {
            match cover {
                StealthCover::CivilianBuilding { id, x, z } => {
                    if !u.is_garrisoned() && (u.x - x).hypot(u.z - z) < 38.0 {
                        intents.push(lt_garrison(ctx.id, OrderPriority::CombatPositioning, pid, vec![u.id], id, "scout_garrison"));
                    } else if !u.is_moving() {
                        intents.push(lt_move(ctx.id, OrderPriority::Maneuver, pid, vec![u.id], x, z, "scout_to_bldg"));
                    }
                }
                StealthCover::Forest(fx, fz) | StealthCover::Crops(fx, fz) => {
                    let d = (u.x - fx).hypot(u.z - fz);
                    if d <= 3.5 {
                        if stealth && !u.is_hold_fire() {
                            intents.push(lt_hold_fire(ctx.id, OrderPriority::CombatPositioning, pid, vec![u.id], true, "spotter_hf_on"));
                        }
                        if !u.is_fortified() && !u.is_fortifying() {
                            intents.push(lt_fortify(ctx.id, OrderPriority::CombatPositioning, pid, vec![u.id], true, "spotter_fortify"));
                        }
                    } else if !u.is_moving() || d > 12.0 {
                        intents.push(lt_move(ctx.id, OrderPriority::Maneuver, pid, vec![u.id], fx, fz, "scout_to_cover"));
                    }
                }
            }
        } else if dist_want > 6.0 && !u.is_moving() {
            intents.push(lt_move(ctx.id, OrderPriority::Maneuver, pid, vec![u.id], wx, wz, "scout_to_screen"));
        } else if dist_want <= 6.0 && !u.is_fortified() && !u.is_fortifying() {
            intents.push(lt_fortify(ctx.id, OrderPriority::CombatPositioning, pid, vec![u.id], true, "scout_fortify_open"));
        }
    }
}
