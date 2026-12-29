//! `GunshipWingLieutenant`: Pack-calibrated AA avoidance, Engineer/Derrick raids, rear-angle
//! building strikes, nose-forward RTB reload, and Artillery calls against AA nests.

use rts_sim::types::{BuildingKind, UnitKind};

use crate::competitors::carbon_med::interface::{
    Lieutenant, LieutenantContext, LieutenantOutput, LieutenantReport, MissionStatus, Objective,
    OrderPriority, SupportRequest,
};
use crate::competitors::carbon_med::lieutenants::{
    centroid, combat_value, idle_output, lt_attack, lt_move, lt_reload_heli, nearest_enemy,
    resolve_units,
};
use crate::geo::{clamp_map, flank_waypoint};

#[derive(Debug, Default)]
pub struct GunshipWingLieutenant;

impl GunshipWingLieutenant {
    pub fn new() -> Self { Self }
}

impl Lieutenant for GunshipWingLieutenant {
    fn role_name(&self) -> &'static str { "gunship_wing" }
    fn preferred_unit_kinds(&self) -> &'static [UnitKind] { &[UnitKind::Helicopter] }

    fn step(&mut self, ctx: &LieutenantContext<'_>) -> LieutenantOutput {
        let (obs, intel, pid) = (ctx.obs, ctx.intel, ctx.player_id);
        let (mut intents, mut requests) = (Vec::new(), Vec::new());
        let helis: Vec<_> = resolve_units(obs, ctx.assigned_units).into_iter()
            .filter(|u| u.kind == UnitKind::Helicopter && !u.is_docked() && u.passengers == 0).collect();
        if helis.is_empty() {
            return idle_output(ctx.id, self.role_name(), intents, requests, MissionStatus::Idle, 0.0, Some((UnitKind::Helicopter, 2)));
        }

        let cent = centroid(&helis).unwrap_or(intel.map.home);
        let has_pad = obs.my_buildings.iter().chain(obs.ally_buildings.iter())
            .any(|b| b.kind == BuildingKind::Helipad && b.is_complete());
        let (target, side, defend_mode) = match &ctx.directive.objective {
            Objective::FlankArc { target, side, .. } => (*target, *side, false),
            Objective::AssaultTarget { pos, focus_buildings } => (*pos, 1.0, !*focus_buildings),
            _ => (intel.primary_enemy_target(obs), 1.0, false),
        };
        let pack_bonus = (helis.len().saturating_sub(1) as f32 * 0.45).min(1.35);
        let aa_limit = 1.35 + pack_bonus + if defend_mode { 0.5 } else { 0.0 };

        if obs.economy.artillery_cooldown_sec <= 0.1 && (obs.tick >= 165 * 20 || obs.economy.credits >= 2200.0) {
            if let Some((cx, cz, cnt)) = intel.threat.densest_enemy_inf_cluster() {
                if cnt >= 4 && (cx - cent.0).hypot(cz - cent.1) < 58.0 {
                    requests.push(SupportRequest::Artillery {
                        requester: ctx.id, x: cx, z: cz, urgency: 0.88,
                        estimated_damage_value: cnt as f32 * 80.0, reason: "clear_aa_nest",
                    });
                }
            }
        }

        let mut raiders = Vec::new();
        for h in &helis {
            let hp = h.hp / h.max_hp.max(1.0);
            let air_d = intel.threat.air_danger_at(h.x, h.z);
            let needs_reload = h.rocket_count == 0
                && !obs.enemy_units.iter().any(|e| e.kind == UnitKind::Engineer && (e.x - h.x).hypot(e.z - h.z) < 26.0 && air_d < aa_limit);
            let retreat_hp = if helis.len() >= 4 { ctx.params.heli_retreat_hp.min(0.42) } else { ctx.params.heli_retreat_hp.max(0.50) };
            if has_pad && (hp < retreat_hp || needs_reload) {
                intents.push(lt_reload_heli(ctx.id, OrderPriority::EmergencySurvival, pid, vec![h.id], "heli_rtb_reload"));
                continue;
            }
            if air_d >= aa_limit {
                let (hx, hz) = intel.map.home;
                let (dx, dz) = (hx - h.x, hz - h.z);
                let l = dx.hypot(dz).max(1e-3);
                let (ex, ez) = clamp_map(obs, h.x + (dx / l) * 28.0, h.z + (dz / l) * 28.0, 8.0);
                intents.push(lt_move(ctx.id, OrderPriority::EmergencySurvival, pid, vec![h.id], ex, ez, "heli_evade_aa"));
                continue;
            }
            raiders.push(*h);
        }

        if !raiders.is_empty() {
            let rc = centroid(&raiders).unwrap_or(cent);
            let ids: Vec<u32> = raiders.iter().map(|h| h.id).collect();
            let soft = obs.enemy_units.iter()
                .filter(|e| e.kind == UnitKind::Engineer || (e.kind == UnitKind::Infantry && (e.is_moving() || defend_mode)))
                .filter(|e| (e.x - rc.0).hypot(e.z - rc.1) < 58.0
                    && intel.threat.air_danger_at(e.x, e.z) < aa_limit
                    && intel.threat.segment_air_danger(rc.0, rc.1, e.x, e.z) < aa_limit + 0.35)
                .min_by(|a, b| {
                    let aw = if a.kind == UnitKind::Engineer { 0.0 } else { 14.0 };
                    let bw = if b.kind == UnitKind::Engineer { 0.0 } else { 14.0 };
                    ((a.x - rc.0).hypot(a.z - rc.1) + aw).total_cmp(&((b.x - rc.0).hypot(b.z - rc.1) + bw))
                });
            let armor_or_air = obs.enemy_units.iter()
                .filter(|e| matches!(e.kind, UnitKind::Helicopter | UnitKind::Tank))
                .filter(|e| {
                    let lim = aa_limit + if e.hp < e.max_hp * 0.35 { 0.45 } else { 0.1 };
                    (e.x - rc.0).hypot(e.z - rc.1) < 54.0
                        && intel.threat.air_danger_at(e.x, e.z) < lim
                        && intel.threat.segment_air_danger(rc.0, rc.1, e.x, e.z) < lim + 0.35
                })
                .min_by(|a, b| {
                    let ap = if a.kind == UnitKind::Helicopter { 0.7 } else { 1.0 };
                    let bp = if b.kind == UnitKind::Helicopter { 0.7 } else { 1.0 };
                    (a.hp * ap + (a.x - rc.0).hypot(a.z - rc.1) * 4.0).total_cmp(&(b.hp * bp + (b.x - rc.0).hypot(b.z - rc.1) * 4.0))
                });

            if let Some(tgt) = if defend_mode { armor_or_air.or(soft) } else { soft.or(armor_or_air) } {
                intents.push(lt_attack(ctx.id, OrderPriority::LethalTactical, pid, ids, tgt.id, "heli_strike"));
            } else if let Some(b) = obs.enemy_buildings.iter().find(|b| b.kind.is_production() && (b.x - rc.0).hypot(b.z - rc.1) < 78.0) {
                let b_lim = aa_limit + if helis.len() >= 4 { 0.45 } else { 0.1 };
                if intel.threat.air_danger_at(b.x, b.z) < b_lim {
                    intents.push(lt_attack(ctx.id, OrderPriority::LethalTactical, pid, ids, b.id, "heli_hit_bldg"));
                } else if let Some((inf, _)) = nearest_enemy(obs, b.x, b.z, 40.0, |e| e.kind == UnitKind::Infantry) {
                    let (dx, dz) = (b.x - inf.x, b.z - inf.z);
                    let l = dx.hypot(dz).max(1.0);
                    let (rx, rz) = clamp_map(obs, b.x + (dx / l) * 24.0, b.z + (dz / l) * 24.0, 8.0);
                    if intel.threat.air_danger_at(rx, rz) < aa_limit * 0.85 && (rc.0 - rx).hypot(rc.1 - rz) > 6.0 {
                        intents.push(lt_move(ctx.id, OrderPriority::Maneuver, pid, ids, rx, rz, "heli_rear_angle"));
                    }
                }
            } else {
                let wp = if defend_mode {
                    target
                } else if let Some((e, _)) = nearest_enemy(obs, rc.0, rc.1, 80.0, |e| e.kind == UnitKind::Engineer) {
                    (e.x, e.z)
                } else {
                    flank_waypoint(obs, intel.map.home.0, intel.map.home.1, target.0, target.1, side, 1.05, 42.0)
                };
                if (rc.0 - wp.0).hypot(rc.1 - wp.1) > 10.0 {
                    intents.push(lt_move(ctx.id, OrderPriority::Maneuver, pid, ids, wp.0, wp.1, "heli_flank_sweep"));
                }
            }
        }

        let local_enemy = intel.threat.local_enemy_danger(obs, cent.0, cent.1, 44.0);
        LieutenantOutput {
            intents, support_requests: requests,
            report: LieutenantReport {
                id: ctx.id, role: self.role_name(), assigned_count: helis.len(), combat_ready_value: combat_value(&helis),
                centroid: Some(cent),
                status: if local_enemy > 80.0 { MissionStatus::Engaged } else { MissionStatus::MovingToPosition },
                local_enemy_value: local_enemy,
                needs_reinforcements: (helis.len() < 3).then_some((UnitKind::Helicopter, 1)),
            },
        }
    }
}
