//! `QrfDefenseLieutenant`: Rapid base & teammate defense using garrisons, pre-fortified chokes,
//! intercepting armor, and Artillery on stationary base sieges.

use rts_sim::types::{UnitKind, NEUTRAL_ID};
use rts_sim::vars::DefaultStats;

use crate::competitors::carbon_med::interface::{
    Lieutenant, LieutenantContext, LieutenantOutput, LieutenantReport, MissionStatus, Objective,
    OrderPriority, SupportRequest,
};
use crate::competitors::carbon_med::lieutenants::{
    centroid, combat_value, idle_output, lt_attack, lt_form, lt_fortify, lt_garrison, lt_move,
    lt_ungarrison, pick_focus_target, resolve_units,
};
use crate::geo::clamp_map;

#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct QrfDefenseLieutenant;

impl QrfDefenseLieutenant {
    pub fn new() -> Self { Self }
}

impl Lieutenant for QrfDefenseLieutenant {
    fn role_name(&self) -> &'static str { "qrf_defense" }
    fn preferred_unit_kinds(&self) -> &'static [UnitKind] { &[UnitKind::Infantry, UnitKind::Tank] }
    fn to_state(&self) -> crate::competitors::carbon_med::lieutenants::LieutenantState {
        crate::competitors::carbon_med::lieutenants::LieutenantState::QrfDefense(self.clone())
    }

    fn step(&mut self, ctx: &LieutenantContext<'_>) -> LieutenantOutput {
        let (obs, intel, pid) = (ctx.obs, ctx.intel, ctx.player_id);
        let (mut intents, mut requests) = (Vec::new(), Vec::new());
        let units: Vec<_> = resolve_units(obs, ctx.assigned_units).into_iter()
            .filter(|u| !u.is_docked() && u.kind != UnitKind::Engineer).collect();
        let (anchor, radius) = match &ctx.directive.objective {
            Objective::DefendBase { anchor, radius } => (*anchor, *radius),
            _ => (intel.map.home, 58.0),
        };

        let mut threats: Vec<_> = obs.enemy_units.iter().filter(|e| {
            let dh = (e.x - anchor.0).hypot(e.z - anchor.1);
            let da = intel.map.ally_home.map_or(f32::MAX, |(ax, az)| (e.x - ax).hypot(e.z - az));
            dh <= radius + 24.0 || da <= radius + 16.0
        }).collect();
        threats.sort_by(|a, b| (a.x - anchor.0).hypot(a.z - anchor.1).total_cmp(&(b.x - anchor.0).hypot(b.z - anchor.1)));
        let threat_val: f32 = threats.iter().map(|e| e.kind.credit_cost() as f32).sum();

        if obs.economy.artillery_cooldown_sec <= 0.1 && (obs.tick >= 90 * 20 || obs.economy.credits >= 2200.0) {
            let st: Vec<_> = threats.iter().filter(|e| e.is_fortified() || e.is_garrisoned() || !e.is_moving()).collect();
            if st.len() >= 5 {
                let n = st.len() as f32;
                let (tx, tz) = (st.iter().map(|e| e.x).sum::<f32>() / n, st.iter().map(|e| e.z).sum::<f32>() / n);
                let tight: f32 = st.iter().filter(|e| (e.x - tx).hypot(e.z - tz) <= 10.0).map(|e| e.kind.credit_cost() as f32).sum();
                if tight >= 400.0 && (tx - anchor.0).hypot(tz - anchor.1) > 10.0 {
                    requests.push(SupportRequest::Artillery { requester: ctx.id, x: tx, z: tz, urgency: 0.90, estimated_damage_value: tight, reason: "wipe_base_siege" });
                }
            }
        }
        if units.is_empty() {
            let st = if threats.is_empty() { MissionStatus::Idle } else { MissionStatus::Blocked };
            return idle_output(ctx.id, self.role_name(), intents, requests, st, threat_val, (!threats.is_empty()).then_some((UnitKind::Infantry, 3)));
        }

        for u in &units {
            if u.is_garrisoned() {
                if let Some(b) = obs.civilian_buildings.iter().find(|b| {
                    let low = b.hp <= b.max_hp * ctx.params.garrison_evac_hp;
                    let far_anchor = (b.x - anchor.0).hypot(b.z - anchor.1) > 48.0;
                    let far_threat = threats.first().is_some_and(|ft| (b.x - ft.x).hypot(b.z - ft.z) > 26.0);
                    b.team == obs.team_id && (b.x - u.x).hypot(b.z - u.z) < 3.0 && (low || far_anchor || far_threat)
                }) {
                    intents.push(lt_ungarrison(ctx.id, OrderPriority::EmergencySurvival, pid, b.id, "qrf_evac_bldg"));
                }
            }
        }

        let inf: Vec<_> = units.iter().filter(|u| u.kind == UnitKind::Infantry).copied().collect();
        let tanks: Vec<_> = units.iter().filter(|u| u.kind == UnitKind::Tank).copied().collect();

        let mut gar_ids = Vec::new();
        if let Some(b) = obs.civilian_buildings.iter()
            .filter(|b| (b.team == NEUTRAL_ID || b.team == obs.team_id) && b.hp > b.max_hp * 0.45
                && (b.x - anchor.0).hypot(b.z - anchor.1) <= 46.0
                && (b.garrison_count as usize) < b.kind.garrison_capacity() as usize
                && threats.first().is_none_or(|ft| (b.x - ft.x).hypot(b.z - ft.z) <= 22.0))
            .min_by(|a, b| (a.x - anchor.0).hypot(a.z - anchor.1).total_cmp(&(b.x - anchor.0).hypot(b.z - anchor.1)))
        {
            let free = (b.kind.garrison_capacity() as usize).saturating_sub(b.garrison_count as usize);
            let cands: Vec<u32> = inf.iter().filter(|u| !u.is_garrisoned() && (u.x - b.x).hypot(u.z - b.z) < 22.0).take(free).map(|u| u.id).collect();
            if !cands.is_empty() {
                gar_ids = cands.clone();
                intents.push(lt_garrison(ctx.id, OrderPriority::CombatPositioning, pid, cands, b.id, "qrf_garrison"));
            }
        }
        let open_inf: Vec<_> = inf.iter().filter(|u| !u.is_garrisoned() && !gar_ids.contains(&u.id)).copied().collect();

        if let Some(ft) = threats.first() {
            let has_armor_air = threats.iter().any(|e| matches!(e.kind, UnitKind::Tank | UnitKind::Helicopter));
            // Against Infantry-only raiders, NEVER freeze outside 16t Rifle range!
            let fort_dist = if has_armor_air { 31.0 } else { 15.5 };
            let unfort: Vec<u32> = open_inf.iter()
                .filter(|u| u.is_fortified() && !u.is_fortifying() && !has_armor_air
                    && threats.iter().all(|e| (e.x - u.x).hypot(e.z - u.z) > 22.0))
                .map(|u| u.id).collect();
            if !unfort.is_empty() {
                intents.push(lt_fortify(ctx.id, OrderPriority::EmergencySurvival, pid, unfort, false, "qrf_unfortify_chase"));
            }
            let fort: Vec<u32> = open_inf.iter()
                .filter(|u| !u.is_fortified() && !u.is_fortifying() && threats.iter().any(|e| {
                    let lim = if matches!(e.kind, UnitKind::Tank | UnitKind::Helicopter) { 31.0 } else { fort_dist };
                    (e.x - u.x).hypot(e.z - u.z) <= lim
                }))
                .map(|u| u.id).collect();
            if !fort.is_empty() {
                intents.push(lt_fortify(ctx.id, OrderPriority::EmergencySurvival, pid, fort, true, "qrf_fortify"));
            }
            let atk_inf: Vec<u32> = inf.iter()
                .filter(|u| u.is_garrisoned() || (u.is_fortified() && threats.iter().any(|e| {
                    let r = if matches!(e.kind, UnitKind::Tank | UnitKind::Helicopter) { 33.0 } else { 17.5 };
                    (e.x - u.x).hypot(e.z - u.z) <= r
                })))
                .map(|u| u.id).collect();
            if !atk_inf.is_empty() {
                let rng = if has_armor_air { 34.0 } else { 18.0 };
                if let Some(tid) = pick_focus_target(obs, ft.x, ft.z, rng, false) {
                    intents.push(lt_attack(ctx.id, OrderPriority::LethalTactical, pid, atk_inf, tid, "qrf_focus_inf"));
                }
            }
            if !tanks.is_empty() {
                intents.push(lt_attack(ctx.id, OrderPriority::LethalTactical, pid, tanks.iter().map(|t| t.id).collect(), ft.id, "qrf_intercept_tank"));
            }
            let far: Vec<u32> = open_inf.iter()
                .filter(|u| !u.is_fortified() && !u.is_fortifying() && (u.x - ft.x).hypot(u.z - ft.z) > fort_dist)
                .map(|u| u.id).collect();
            if !far.is_empty() {
                let (ix, iz) = clamp_map(obs, ft.x, ft.z, 6.0);
                if far.len() >= 3 {
                    let facing = (iz - anchor.1).atan2(ix - anchor.0);
                    intents.push(lt_form(ctx.id, OrderPriority::CombatPositioning, pid, far, ix, iz, facing, 2.45, 2, "qrf_respond"));
                } else {
                    intents.push(lt_move(ctx.id, OrderPriority::CombatPositioning, pid, far, ix, iz, "qrf_respond"));
                }
            }
        } else {
            let fwd = intel.map.axis_point(0.04, 0.0);
            let mv: Vec<u32> = open_inf.iter().filter(|u| (u.x - fwd.0).hypot(u.z - fwd.1) > 14.0).map(|u| u.id).collect();
            if !mv.is_empty() {
                let unfort: Vec<u32> = open_inf.iter().filter(|u| u.is_fortified() && !u.is_fortifying() && (u.x - fwd.0).hypot(u.z - fwd.1) > 14.0).map(|u| u.id).collect();
                if !unfort.is_empty() {
                    intents.push(lt_fortify(ctx.id, OrderPriority::CombatPositioning, pid, unfort, false, "qrf_unfortify_stage"));
                } else if mv.len() >= 3 {
                    intents.push(lt_form(ctx.id, OrderPriority::Maneuver, pid, mv, fwd.0, fwd.1, intel.map.forward_heading(), 2.45, 2, "qrf_stage"));
                } else {
                    intents.push(lt_move(ctx.id, OrderPriority::Maneuver, pid, mv, fwd.0, fwd.1, "qrf_stage"));
                }
            } else if intel.threat.nearest_enemy_tank_dist(fwd.0, fwd.1).is_some_and(|(d, _)| d < 56.0) {
                let dig: Vec<u32> = open_inf.iter().filter(|u| !u.is_fortified() && !u.is_fortifying()).map(|u| u.id).collect();
                if !dig.is_empty() {
                    intents.push(lt_fortify(ctx.id, OrderPriority::CombatPositioning, pid, dig, true, "qrf_dig_in"));
                }
            }
        }

        LieutenantOutput {
            intents, support_requests: requests,
            report: LieutenantReport {
                id: ctx.id, role: self.role_name(), assigned_count: units.len(), combat_ready_value: combat_value(&units),
                centroid: centroid(&units), status: if !threats.is_empty() { MissionStatus::Engaged } else { MissionStatus::Holding },
                local_enemy_value: threat_val, needs_reinforcements: (threat_val > combat_value(&units) * 1.15).then_some((UnitKind::Infantry, 3)),
            },
        }
    }
}
