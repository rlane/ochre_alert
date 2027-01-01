//! `ArmoredLineLieutenant`: Single-rank Tank concave (`spacing=1.50, depth=1`) preventing
//! `AttackEntity` clumping (`LOF_BLOCKED`), tracked-heading reverse-kiting (locks `0.65x` front
//! armor), safe Factory repair, crush lunges, and Artillery/Smoke support requests.

use std::collections::BTreeMap;

use rts_sim::types::{wrap_angle, BuildingKind, FowState, UnitKind};

use crate::competitors::carbon_med::interface::{
    Lieutenant, LieutenantContext, LieutenantOutput, LieutenantReport, MissionStatus, Objective,
    OrderPriority, Posture, SupportRequest,
};
use crate::competitors::carbon_med::lieutenants::{
    centroid, combat_value, idle_output, lt_attack, lt_dock_repair, lt_eject, lt_form, lt_move,
    nearest_enemy, resolve_units,
};
use crate::geo::{best_tank_ground, clamp_map};

#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct ArmoredLineLieutenant {
    last_facing: BTreeMap<u32, f32>,
}

impl ArmoredLineLieutenant {
    pub fn new() -> Self { Self::default() }
}

impl Lieutenant for ArmoredLineLieutenant {
    fn role_name(&self) -> &'static str { "armored_line" }
    fn preferred_unit_kinds(&self) -> &'static [UnitKind] { &[UnitKind::Tank] }
    fn to_state(&self) -> crate::competitors::carbon_med::lieutenants::LieutenantState {
        crate::competitors::carbon_med::lieutenants::LieutenantState::ArmoredLine(self.clone())
    }

    fn step(&mut self, ctx: &LieutenantContext<'_>) -> LieutenantOutput {
        let (obs, intel, pid) = (ctx.obs, ctx.intel, ctx.player_id);
        let (mut intents, mut requests) = (Vec::new(), Vec::new());
        let tanks: Vec<_> = resolve_units(obs, ctx.assigned_units).into_iter()
            .filter(|u| u.kind == UnitKind::Tank && !u.is_docked()).collect();

        for b in &obs.my_buildings {
            if b.kind == BuildingKind::Factory && b.is_repairing_unit() && b.hp < b.max_hp * 0.20
                && intel.threat.local_enemy_danger(obs, b.x, b.z, 30.0) > 250.0
            {
                intents.push(lt_eject(ctx.id, OrderPriority::EmergencySurvival, pid, b.id, "eject_crit_fac"));
            }
        }
        if tanks.is_empty() {
            self.last_facing.clear();
            return idle_output(ctx.id, self.role_name(), intents, requests, MissionStatus::Idle, 0.0, Some((UnitKind::Tank, 2)));
        }
        self.last_facing.retain(|id, _| tanks.iter().any(|t| t.id == *id));

        let cent = centroid(&tanks).unwrap_or(intel.map.home);
        let (goal_x, goal_z, focus_bldgs) = match &ctx.directive.objective {
            Objective::AssaultTarget { pos, focus_buildings } => (pos.0, pos.1, *focus_buildings),
            Objective::SectorControl { anchor, .. } | Objective::DefendBase { anchor, .. } => (anchor.0, anchor.1, false),
            _ => { let t = intel.primary_enemy_target(obs); (t.0, t.1, true) }
        };
        let local_enemy = intel.threat.local_enemy_danger(obs, cent.0, cent.1, 56.0);
        let goal_visible = obs.fow_at(goal_x, goal_z) == FowState::Visible;

        let etanks: Vec<_> = obs.enemy_units.iter()
            .filter(|e| e.kind == UnitKind::Tank && (e.x - cent.0).hypot(e.z - cent.1) <= 68.0).collect();
        let threat_pt = if !etanks.is_empty() {
            let n = etanks.len() as f32;
            (etanks.iter().map(|e| e.x).sum::<f32>() / n, etanks.iter().map(|e| e.z).sum::<f32>() / n)
        } else {
            nearest_enemy(obs, cent.0, cent.1, 68.0, |e| matches!(e.kind, UnitKind::Tank | UnitKind::Infantry))
                .map_or((goal_x, goal_z), |(e, _)| (e.x, e.z))
        };
        let enemy_inf_near = obs.enemy_units.iter()
            .filter(|e| e.kind == UnitKind::Infantry && (e.x - cent.0).hypot(e.z - cent.1) <= 58.0).count();
        let has_healthy_buddy = tanks.iter().any(|t| t.hp > t.max_hp * 0.55);

        // 1. Tracked-heading reverse-kiting (ONLY along `-last_facing`!) & safe Factory dock.
        let mut line_tanks = Vec::new();
        let mut dock_sent = 0usize;
        let max_dock = obs.my_buildings.iter()
            .filter(|b| b.kind == BuildingKind::Factory && b.is_complete() && !b.is_repairing_unit()).count();
        for t in &tanks {
            let hp = t.hp / t.max_hp.max(1.0);
            let near_combat = nearest_enemy(obs, t.x, t.z, 40.0, |e| e.kind != UnitKind::Engineer).is_some();
            let fac_near = obs.my_buildings.iter().any(|b| b.kind == BuildingKind::Factory && b.is_complete() && (b.x - t.x).hypot(b.z - t.z) <= 95.0);
            // Never turn 180° inside cannon range unless critically low (< 0.22)!
            if fac_near && dock_sent < max_dock && ((hp < 0.34 && !near_combat) || hp < 0.22) {
                dock_sent += 1;
                intents.push(lt_dock_repair(ctx.id, OrderPriority::EmergencySurvival, pid, vec![t.id], "tank_dock_repair"));
                continue;
            }
            let baz_e = nearest_enemy(obs, t.x, t.z, 37.5, |e| {
                e.kind == UnitKind::Infantry && (e.is_fortified() || e.is_garrisoned() || !e.is_moving())
            });
            let baz_trigger = baz_e.is_some_and(|(e, d)| d < if e.is_garrisoned() { 37.0 } else { 33.5 })
                && (etanks.is_empty() || hp < 0.55)
                && !(tanks.len() >= 3 && enemy_inf_near <= 1 && focus_bldgs)
                && !(intel.finishing_blow && focus_bldgs && tanks.len() >= 2 && enemy_inf_near <= 3);
            if (hp < 0.40 && has_healthy_buddy && nearest_enemy(obs, t.x, t.z, 48.0, |_| true).is_some()) || baz_trigger {
                if let Some(&f) = self.last_facing.get(&t.id) {
                    let ref_pt = baz_e.map_or(threat_pt, |(e, _)| (e.x, e.z));
                    let ang_to_threat = (ref_pt.1 - t.z).atan2(ref_pt.0 - t.x);
                    if wrap_angle(ang_to_threat - f).abs() < 0.68 {
                        let (rx, rz) = clamp_map(obs, t.x - f.cos() * 9.5, t.z - f.sin() * 9.5, 5.0);
                        if obs.is_fair_passable(UnitKind::Tank, rx, rz) {
                            intents.push(lt_move(ctx.id, OrderPriority::EmergencySurvival, pid, vec![t.id], rx, rz, "tank_reverse"));
                            continue;
                        }
                    }
                }
            }
            if hp > 0.65 && intel.threat.tank_danger_at(t.x, t.z) < 0.85 {
                if let Some((v, _)) = nearest_enemy(obs, t.x, t.z, 6.5, |e| {
                    matches!(e.kind, UnitKind::Infantry | UnitKind::Engineer) && !e.is_fortified() && !e.is_garrisoned()
                }) {
                    intents.push(lt_move(ctx.id, OrderPriority::LethalTactical, pid, vec![t.id], v.x, v.z, "tank_crush"));
                    continue;
                }
            }
            line_tanks.push(*t);
        }

        // 2. Support requests (Artillery vs Bazooka walls / Tank clumps, Smoke when outgunned).
        if obs.economy.artillery_cooldown_sec <= 0.1 && (obs.tick >= 90 * 20 || obs.economy.credits >= 2200.0) {
            if let Some((cx, cz, val)) = intel.threat.best_artillery_target(obs, cent.0, cent.1, 72.0) {
                if val >= 300.0 {
                    requests.push(SupportRequest::Artillery {
                        requester: ctx.id, x: cx, z: cz, urgency: 0.90,
                        estimated_damage_value: val, reason: "clear_bazooka_wall",
                    });
                }
            }
            if requests.is_empty() && etanks.len() >= 3 {
                let n = etanks.len() as f32;
                requests.push(SupportRequest::Artillery {
                    requester: ctx.id,
                    x: etanks.iter().map(|t| t.x).sum::<f32>() / n,
                    z: etanks.iter().map(|t| t.z).sum::<f32>() / n,
                    urgency: 0.85, estimated_damage_value: n * 400.0, reason: "shell_tank_clump",
                });
            }
        }
        if obs.economy.smoke_cooldown_sec <= 0.1 && local_enemy > combat_value(&line_tanks) * 1.35 {
            requests.push(SupportRequest::Smoke {
                requester: ctx.id, x: cent.0 * 0.6 + goal_x * 0.4, z: cent.1 * 0.6 + goal_z * 0.4,
                urgency: 0.70, reason: "screen_outgunned_tanks",
            });
        }

        // 3. Single-rank concave: advance to standoff ONLY when farther than `standoff + 4.0`;
        //    NEVER walk backward/sideways inside enemy cannon range (keeps `Rear < 8%` and `LOF < 7%`!).
        if !line_tanks.is_empty() {
            let line_c = centroid(&line_tanks).unwrap_or(cent);
            let facing = (threat_pt.1 - line_c.1).atan2(threat_pt.0 - line_c.0);
            let holding_sync = ctx.directive.sync_commit_tick.is_some_and(|tk| obs.tick < tk);
            let bazooka_present = enemy_inf_near >= 1;
            let finish_push = intel.finishing_blow && focus_bldgs && etanks.len() <= 1;
            let standoff = if (!goal_visible && etanks.is_empty() && !bazooka_present) || finish_push {
                22.0
            } else if bazooka_present && etanks.is_empty() {
                40.5
            } else if !etanks.is_empty() {
                38.5
            } else if focus_bldgs {
                28.0
            } else {
                30.0
            };
            let (dx, dz) = (line_c.0 - threat_pt.0, line_c.1 - threat_pt.1);
            let dist_threat = dx.hypot(dz).max(1.0);
            let retracting_under_fire = (holding_sync || ctx.directive.posture == Posture::MethodicalHold)
                && (!etanks.is_empty() || local_enemy >= 160.0)
                && (line_c.0 - goal_x).hypot(line_c.1 - goal_z) > 14.0;
            let anchor = if ctx.directive.posture == Posture::RetreatAndPreserve {
                intel.map.home
            } else if retracting_under_fire {
                if combat_value(&line_tanks) >= local_enemy * 0.80 {
                    line_c
                } else {
                    best_tank_ground(obs, line_c.0 + (dx / dist_threat) * 10.0, line_c.1 + (dz / dist_threat) * 10.0, 5.0)
                }
            } else if holding_sync || ctx.directive.posture == Posture::MethodicalHold {
                best_tank_ground(obs, goal_x, goal_z, 10.0)
            } else if dist_threat > standoff + 4.0 {
                best_tank_ground(obs, threat_pt.0 + (dx / dist_threat) * standoff, threat_pt.1 + (dz / dist_threat) * standoff, 6.0)
            } else {
                // Already within fighting range: hold `line_c` and keep single-rank front facing enemy!
                line_c
            };
            let move_d = (line_c.0 - anchor.0).hypot(line_c.1 - anchor.1);
            // Measure spread along facing axis: if stacked in 2+ rows (> 5.5t depth), spread once into 1 rank.
            let (fx, fz) = (facing.cos(), facing.sin());
            let max_depth = line_tanks.iter()
                .map(|t| ((t.x - line_c.0) * fx + (t.z - line_c.1) * fz).abs())
                .fold(0.0_f32, f32::max);
            let need_spread = line_tanks.len() >= 3 && max_depth > 4.0;

            let finish_bldg = (finish_push && line_tanks.len() >= 2).then(|| {
                obs.enemy_buildings.iter()
                    .filter(|b| b.kind.is_production() && !b.kind.is_indestructible() && (b.x - line_c.0).hypot(b.z - line_c.1) <= 48.0)
                    .min_by(|a, b| {
                        let sa = a.hp - if a.kind == BuildingKind::Factory { 1200.0 } else { 0.0 };
                        let sb = b.hp - if b.kind == BuildingKind::Factory { 1200.0 } else { 0.0 };
                        sa.total_cmp(&sb)
                    })
                    .map(|b| (b.id, b.x, b.z))
            }).flatten();
            let focus_tgt = finish_bldg
                .or_else(|| obs.enemy_units.iter()
                    .filter(|e| e.kind == UnitKind::Tank && (e.x - line_c.0).hypot(e.z - line_c.1) <= 49.0)
                    .min_by(|a, b| a.hp.total_cmp(&b.hp))
                    .map(|e| (e.id, e.x, e.z)))
                .or_else(|| focus_bldgs.then(|| obs.enemy_buildings.iter()
                    .filter(|b| b.kind.is_production() && !b.kind.is_indestructible() && (b.x - line_c.0).hypot(b.z - line_c.1) <= 48.0)
                    .min_by(|a, b| a.hp.total_cmp(&b.hp))
                    .map(|b| (b.id, b.x, b.z))).flatten())
                .or_else(|| obs.enemy_units.iter()
                    .filter(|e| matches!(e.kind, UnitKind::Infantry | UnitKind::Engineer)
                        && !e.is_fortified() && !e.is_garrisoned() && (e.x - line_c.0).hypot(e.z - line_c.1) <= 47.5)
                    .min_by(|a, b| a.hp.total_cmp(&b.hp))
                    .map(|e| (e.id, e.x, e.z)))
                .or_else(|| obs.civilian_buildings.iter()
                    .filter(|b| b.team != obs.team_id && b.team != rts_sim::types::NEUTRAL_ID
                        && (b.x - line_c.0).hypot(b.z - line_c.1) <= 47.5)
                    .min_by(|a, b| a.hp.total_cmp(&b.hp))
                    .map(|b| (b.id, b.x, b.z)))
                .or_else(|| obs.enemy_units.iter()
                    .filter(|e| e.kind == UnitKind::Infantry && e.is_fortified()
                        && (e.x - line_c.0).hypot(e.z - line_c.1) <= 47.0)
                    .min_by(|a, b| a.hp.total_cmp(&b.hp))
                    .map(|e| (e.id, e.x, e.z)));

            let (mut fire_ids, mut form_ids) = (Vec::new(), Vec::new());
            for t in &line_tanks {
                let on_line = ((t.x - anchor.0) * fx + (t.z - anchor.1) * fz).abs() <= 6.5;
                let can_focus = move_d <= 6.0 && !need_spread && on_line
                    && focus_tgt.is_some_and(|(_, tx, tz)| (t.x - tx).hypot(t.z - tz) <= 47.0);
                if can_focus { fire_ids.push(t.id); } else { form_ids.push(t.id); }
            }
            let mut fired = false;
            if !fire_ids.is_empty() {
                if let Some((tid, tx, tz)) = focus_tgt {
                    fired = true;
                    for &id in &fire_ids {
                        if let Some(t) = line_tanks.iter().find(|t| t.id == id) {
                            self.last_facing.insert(id, (tz - t.z).atan2(tx - t.x));
                        }
                    }
                    intents.push(lt_attack(ctx.id, OrderPriority::LethalTactical, pid, fire_ids, tid, "tank_focus_line"));
                }
            }
            if !form_ids.is_empty() && (move_d > 6.0 || need_spread || !fired) {
                for &id in &form_ids { self.last_facing.insert(id, facing); }
                intents.push(lt_form(ctx.id, OrderPriority::CombatPositioning, pid, form_ids, anchor.0, anchor.1, facing, 1.55, 1, "tank_single_rank"));
            }
        }

        let status = if local_enemy > 200.0 { MissionStatus::Engaged } else if (cent.0 - goal_x).hypot(cent.1 - goal_z) > 22.0 { MissionStatus::MovingToPosition } else { MissionStatus::Holding };
        LieutenantOutput {
            intents, support_requests: requests,
            report: LieutenantReport {
                id: ctx.id, role: self.role_name(), assigned_count: tanks.len(), combat_ready_value: combat_value(&tanks),
                centroid: Some(cent), status, local_enemy_value: local_enemy,
                needs_reinforcements: (tanks.len() < 4).then_some((UnitKind::Tank, 2)),
            },
        }
    }
}
