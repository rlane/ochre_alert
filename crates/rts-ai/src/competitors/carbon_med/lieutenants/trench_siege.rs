//! `TrenchSiegeLieutenant`: Forward assault infantry exploiting garrisons, pre-fortification,
//! Smoke/Artillery support, shroud-closing advance, and unfortify cleanup against last buildings.

use rts_sim::types::{FowState, UnitKind, NEUTRAL_ID};
use rts_sim::vars::DefaultStats;

use crate::competitors::carbon_med::interface::{
    Lieutenant, LieutenantContext, LieutenantOutput, LieutenantReport, MissionStatus, Objective,
    OrderPriority, Posture, SupportRequest,
};
use crate::competitors::carbon_med::lieutenants::{
    centroid, combat_value, idle_output, lt_attack, lt_form, lt_fortify, lt_garrison, lt_hold_fire,
    lt_ungarrison, pick_focus_target, resolve_units,
};
use crate::geo::{clamp_map, find_nearest_stealth_cover, flank_waypoint};

#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct TrenchSiegeLieutenant;

impl TrenchSiegeLieutenant {
    pub fn new() -> Self { Self }
}

impl Lieutenant for TrenchSiegeLieutenant {
    fn role_name(&self) -> &'static str { "trench_siege" }
    fn preferred_unit_kinds(&self) -> &'static [UnitKind] { &[UnitKind::Infantry] }
    fn to_state(&self) -> crate::competitors::carbon_med::lieutenants::LieutenantState {
        crate::competitors::carbon_med::lieutenants::LieutenantState::TrenchSiege(self.clone())
    }

    fn step(&mut self, ctx: &LieutenantContext<'_>) -> LieutenantOutput {
        let (obs, intel, pid) = (ctx.obs, ctx.intel, ctx.player_id);
        let (mut intents, mut requests) = (Vec::new(), Vec::new());
        let units: Vec<_> = resolve_units(obs, ctx.assigned_units).into_iter()
            .filter(|u| u.kind == UnitKind::Infantry && !u.is_docked()).collect();
        if units.is_empty() {
            return idle_output(ctx.id, self.role_name(), intents, requests, MissionStatus::Idle, 0.0, Some((UnitKind::Infantry, 6)));
        }

        let cent = centroid(&units).unwrap_or(intel.map.home);
        let (target_x, target_z, focus_bldgs) = match &ctx.directive.objective {
            Objective::AssaultTarget { pos, focus_buildings } => (pos.0, pos.1, *focus_buildings),
            Objective::SectorControl { anchor, .. } | Objective::DefendBase { anchor, .. } => (anchor.0, anchor.1, false),
            Objective::FlankArc { target, side, standoff } => {
                let fp = flank_waypoint(obs, cent.0, cent.1, target.0, target.1, *side, 1.05, *standoff);
                (fp.0, fp.1, true)
            }
            _ => { let t = intel.primary_enemy_target(obs); (t.0, t.1, true) }
        };
        let target_visible = obs.fow_at(target_x, target_z) == FowState::Visible;
        let is_defend = matches!(&ctx.directive.objective, Objective::DefendBase { .. });
        let finish = intel.finishing_blow && !is_defend;
        let vis_bldg_close = obs.enemy_buildings.iter().any(|b| b.kind.is_production() && (b.x - cent.0).hypot(b.z - cent.1) <= 30.0);

        // 1. Evacuate low-HP garrisons or garrisons left far behind a DefendBase recall / AllOutSiege push.
        let mut evac = Vec::new();
        for u in &units {
            if !u.is_garrisoned() { continue; }
            if let Some(b) = obs.civilian_buildings.iter().find(|b| {
                let low = b.hp <= b.max_hp * ctx.params.garrison_evac_hp;
                let dist_obj = (b.x - target_x).hypot(b.z - target_z);
                let stale_lim = if finish { 25.0 } else { 38.0 };
                let stale = dist_obj > stale_lim && (is_defend
                    || finish
                    || (ctx.directive.posture == Posture::AllOutSiege
                        && intel.threat.local_enemy_danger(obs, b.x, b.z, 34.0) < 80.0));
                b.team == obs.team_id && (b.x - u.x).hypot(b.z - u.z) < 3.0 && (low || stale)
            }) {
                if !evac.contains(&b.id) {
                    evac.push(b.id);
                    intents.push(lt_ungarrison(ctx.id, OrderPriority::EmergencySurvival, pid, b.id, "evac_garrison"));
                }
            }
        }

        let hf_on: Vec<u32> = units.iter().filter(|u| u.is_hold_fire()).map(|u| u.id).collect();
        if !hf_on.is_empty() {
            intents.push(lt_hold_fire(ctx.id, OrderPriority::CombatPositioning, pid, hf_on, false, "siege_hf_off"));
        }

        let holding_sync = ctx.directive.sync_commit_tick.is_some_and(|t| obs.tick < t);
        let dist_target = (cent.0 - target_x).hypot(cent.1 - target_z);
        let local_enemy = intel.threat.local_enemy_danger(obs, cent.0, cent.1, 36.0);

        // 2. Support requests (Round 33 Smoke: screen OUR advancing Infantry from 60t Tank fire —
        //    never smoke enemy Tanks, which hides them while their spotters let them keep firing out!).
        if obs.economy.smoke_cooldown_sec <= 0.1 && dist_target < 68.0 && units.len() >= 5 {
            let nt: Vec<_> = obs.enemy_units.iter()
                .filter(|e| e.kind == UnitKind::Tank && (e.x - cent.0).hypot(e.z - cent.1) < 62.0).collect();
            if nt.len() >= 2 {
                let n = nt.len() as f32;
                let (tx, tz) = (nt.iter().map(|t| t.x).sum::<f32>() / n, nt.iter().map(|t| t.z).sum::<f32>() / n);
                if (tx - cent.0).hypot(tz - cent.1) > 25.0 {
                    requests.push(SupportRequest::Smoke {
                        requester: ctx.id,
                        x: cent.0 * 0.72 + tx * 0.28,
                        z: cent.1 * 0.72 + tz * 0.28,
                        urgency: 0.78, reason: "screen_siege_advance",
                    });
                }
            }
        }
        if obs.economy.artillery_cooldown_sec <= 0.1 && (obs.tick >= 90 * 20 || obs.economy.credits >= 2200.0) {
            if let Some((cx, cz, val)) = intel.threat.best_artillery_target(obs, cent.0, cent.1, 66.0) {
                if val >= 320.0 {
                    requests.push(SupportRequest::Artillery {
                        requester: ctx.id, x: cx, z: cz, urgency: (0.76 + val / 2400.0).min(0.93),
                        estimated_damage_value: val, reason: "wipe_entrenched_inf",
                    });
                }
            }
        }

        // 3. Keep fortified Infantry dug in (0.34x dmg vs Rifles, 0.119x vs TankShell) BEFORE entering
        //    30t Tank direct sight; ONLY unfortify when recalling home or safe to advance.
        let (mut to_fort, mut to_unfort, mut mobile, mut dug) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
        let (fort_in, fort_out) = (if target_visible && !is_defend { 26.0 } else { 15.0 }, 36.0);
        for u in &units {
            if u.is_garrisoned() { dug.push(*u); continue; }
            let near_tank = intel.threat.nearest_enemy_tank_dist(u.x, u.z).is_some_and(|(d, _)| d < 32.0);
            let crush_risk = intel.threat.nearest_enemy_tank_dist(u.x, u.z).is_some_and(|(d, _)| d < 18.0);
            let near_er = obs.enemy_units.iter().filter(|e| (e.x - u.x).hypot(e.z - u.z) < 32.0).count();
            let in_rifle_fight = obs.enemy_units.iter().any(|e| (e.x - u.x).hypot(e.z - u.z) <= 18.5);
            let u_sees_prod = obs.enemy_buildings.iter().any(|b| b.kind.is_production() && (b.x - u.x).hypot(b.z - u.z) <= 25.0);
            let d_tgt = (u.x - target_x).hypot(u.z - target_z);
            let in_range = d_tgt <= fort_in;
            let recall_home = is_defend && d_tgt > 30.0 && !crush_risk && !in_rifle_fight;
            let finish_advance = finish && !u_sees_prod && !crush_risk;
            if crush_risk && !u.is_fortified() && !u.is_fortifying() {
                to_fort.push(u.id);
            } else if u.is_fortified() && !u.is_fortifying()
                && (recall_home || finish_advance || (!near_tank && near_er == 0 && !holding_sync
                    && (!vis_bldg_close || d_tgt > fort_out)))
            {
                to_unfort.push(u.id);
                mobile.push(*u);
            } else if (u.is_fortified() || u.is_fortifying()) && !recall_home && !finish_advance
                && (near_tank || near_er >= 1 || d_tgt <= fort_out || holding_sync)
            {
                dug.push(*u);
            } else if !recall_home && !finish_advance && (near_tank || (in_range && target_visible) || near_er >= 2)
                && !u.is_fortified() && !u.is_fortifying()
            {
                to_fort.push(u.id);
            } else {
                mobile.push(*u);
            }
        }
        if !to_fort.is_empty() {
            intents.push(lt_fortify(ctx.id, OrderPriority::EmergencySurvival, pid, to_fort, true, "siege_fortify"));
        }
        if !to_unfort.is_empty() {
            intents.push(lt_fortify(ctx.id, OrderPriority::CombatPositioning, pid, to_unfort, false, "siege_unfortify"));
        }

        // 4. Opportunistic garrisoning near front/target.
        let mut gar_used = Vec::new();
        if !mobile.is_empty() {
            let best_b = obs.civilian_buildings.iter()
                .filter(|b| (b.team == NEUTRAL_ID || b.team == obs.team_id) && b.hp > b.max_hp * (ctx.params.garrison_evac_hp + 0.14))
                .filter_map(|b| {
                    let free = (b.kind.garrison_capacity() as usize).saturating_sub(b.garrison_count as usize);
                    let (dt, dc) = ((b.x - target_x).hypot(b.z - target_z), (b.x - cent.0).hypot(b.z - cent.1));
                    (free > 0 && dt <= 33.0 && dc <= 28.0).then_some((dt + dc * 0.4, b.id, free))
                })
                .min_by(|a, b| a.0.total_cmp(&b.0));
            if let Some((_, bid, free)) = best_b {
                let ids: Vec<u32> = mobile.iter().take(free).map(|u| u.id).collect();
                if !ids.is_empty() {
                    gar_used = ids.clone();
                    intents.push(lt_garrison(ctx.id, OrderPriority::CombatPositioning, pid, ids, bid, "siege_garrison"));
                }
            }
        }
        mobile.retain(|u| !gar_used.contains(&u.id));

        // 5. Focus fire from dug-in / garrisoned troops (Round 32: never force 100% Bazookas onto a
        //    building while enemy Infantry are inside Rifle range and no enemy Armor/Air is nearby).
        if !dug.is_empty() {
            let armor_air_near = obs.enemy_units.iter().any(|e| {
                !e.is_docked() && matches!(e.kind, UnitKind::Tank | UnitKind::Helicopter)
                    && (e.x - cent.0).hypot(e.z - cent.1) <= 33.0
            });
            let close_inf = obs.enemy_units.iter().filter(|e| {
                !e.is_docked() && matches!(e.kind, UnitKind::Infantry | UnitKind::Engineer) && (e.x - cent.0).hypot(e.z - cent.1) <= 17.5
            }).count();
            let rifle_threat = !armor_air_near && close_inf >= if finish && focus_bldgs { 4 } else { 1 };
            let prefer_bldg = focus_bldgs && !rifle_threat;
            let rng = if rifle_threat { 19.0 } else { 35.0 };
            if let Some(tid) = pick_focus_target(obs, cent.0, cent.1, rng, prefer_bldg) {
                intents.push(lt_attack(ctx.id, OrderPriority::LethalTactical, pid, dug.iter().map(|u| u.id).collect(), tid, "siege_focus"));
            }
        }

        // 6. Advance mobile troops (close inside 27t direct sight; in finishing_blow lock Bazookas onto production).
        if !mobile.is_empty() {
            let ids: Vec<u32> = mobile.iter().map(|u| u.id).collect();
            let mob_c = centroid(&mobile).unwrap_or(cent);
            let finish_bldg = (finish && focus_bldgs).then(|| {
                obs.enemy_buildings.iter()
                    .filter(|b| b.kind.is_production() && !b.kind.is_indestructible() && (b.x - mob_c.0).hypot(b.z - mob_c.1) <= 35.0)
                    .min_by(|a, b| {
                        let wa = if a.kind == rts_sim::types::BuildingKind::Factory { 0.65 } else { 1.0 };
                        let wb = if b.kind == rts_sim::types::BuildingKind::Factory { 0.65 } else { 1.0 };
                        (((a.x - mob_c.0).hypot(a.z - mob_c.1) + 6.0) * wa)
                            .total_cmp(&(((b.x - mob_c.0).hypot(b.z - mob_c.1) + 6.0) * wb))
                    })
                    .map(|b| b.id)
            }).flatten();
            if let Some(bid) = finish_bldg {
                intents.push(lt_attack(ctx.id, OrderPriority::LethalTactical, pid, ids, bid, "siege_finish_bldg"));
            } else {
                let dest = if ctx.directive.posture == Posture::RetreatAndPreserve {
                    intel.map.home
                } else if holding_sync {
                    find_nearest_stealth_cover(obs, target_x, target_z, 36.0).map_or_else(|| intel.map.axis_point(0.55, 0.0), |c| c.pos())
                } else if ctx.directive.posture == Posture::AllOutSiege {
                    let (dx, dz) = (mob_c.0 - target_x, mob_c.1 - target_z);
                    let d = dx.hypot(dz).max(1.0);
                    let stop_d = if !target_visible { 11.0 } else if finish { 12.5 } else { 20.0 };
                    if d > stop_d + 4.0 { clamp_map(obs, target_x + (dx / d) * stop_d, target_z + (dz / d) * stop_d, 6.0) } else { (target_x, target_z) }
                } else {
                    (target_x, target_z)
                };
                if (mob_c.0 - dest.0).hypot(mob_c.1 - dest.1) > 7.5 {
                    let facing = (dest.1 - mob_c.1).atan2(dest.0 - mob_c.0);
                    intents.push(lt_form(ctx.id, OrderPriority::Maneuver, pid, ids, dest.0, dest.1, facing, 2.65, 2, "siege_advance"));
                } else if target_visible || !obs.enemy_units.is_empty() {
                    let dig: Vec<u32> = mobile.iter().filter(|u| !u.is_fortified() && !u.is_fortifying()).map(|u| u.id).collect();
                    if !dig.is_empty() {
                        intents.push(lt_fortify(ctx.id, OrderPriority::CombatPositioning, pid, dig, true, "siege_dig_in"));
                    }
                }
            }
        }

        let status = if local_enemy > 80.0 { MissionStatus::Engaged } else if dist_target > 28.0 { MissionStatus::MovingToPosition } else { MissionStatus::Holding };
        LieutenantOutput {
            intents, support_requests: requests,
            report: LieutenantReport {
                id: ctx.id, role: self.role_name(), assigned_count: units.len(), combat_ready_value: combat_value(&units),
                centroid: Some(cent), status, local_enemy_value: local_enemy,
                needs_reinforcements: (units.len() < 8).then_some((UnitKind::Infantry, 4)),
            },
        }
    }
}
