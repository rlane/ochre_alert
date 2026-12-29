//! `PioneerLieutenant`: Base construction (pre-stage + cooperative build assist), Oil Derrick
//! captures, scrap salvage, Tank field-repair, safe base repair, and Engineer evacuation.

use std::collections::{BTreeMap, BTreeSet};

use rts_sim::types::{FowState, UnitKind, NEUTRAL_ID};
use rts_sim::vars::DefaultStats;
use rts_sim::PlayerCommand;

use crate::competitors::carbon_med::interface::{
    Lieutenant, LieutenantContext, LieutenantOutput, LieutenantReport, MissionStatus, Objective,
    OrderIntent, OrderPriority,
};
use crate::competitors::carbon_med::lieutenants::{
    centroid, idle_output, lt_build, lt_move, lt_repair_bldg, lt_repair_unit, lt_scrap_id,
    resolve_units,
};
use crate::geo::{clamp_map, nearest_unexplored_in_sector};

#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct PioneerLieutenant {
    prev_eng_pos: BTreeMap<u32, (f32, f32)>,
    death_zones: Vec<(f32, f32, u32)>,
}

impl PioneerLieutenant {
    pub fn new() -> Self { Self::default() }
}

impl Lieutenant for PioneerLieutenant {
    fn role_name(&self) -> &'static str { "pioneer" }
    fn preferred_unit_kinds(&self) -> &'static [UnitKind] { &[UnitKind::Engineer] }
    fn to_state(&self) -> crate::competitors::carbon_med::lieutenants::LieutenantState {
        crate::competitors::carbon_med::lieutenants::LieutenantState::Pioneer(self.clone())
    }

    fn step(&mut self, ctx: &LieutenantContext<'_>) -> LieutenantOutput {
        let (obs, intel, pid) = (ctx.obs, ctx.intel, ctx.player_id);
        let live_ids: BTreeSet<u32> = obs.my_units.iter().filter(|u| u.kind == UnitKind::Engineer).map(|u| u.id).collect();
        for (&old_id, &(ox, oz)) in &self.prev_eng_pos {
            if !live_ids.contains(&old_id) {
                self.death_zones.push((ox, oz, obs.tick));
            }
        }
        self.prev_eng_pos.clear();
        for u in obs.my_units.iter().filter(|u| u.kind == UnitKind::Engineer) {
            self.prev_eng_pos.insert(u.id, (u.x, u.z));
        }
        self.death_zones.retain(|&(dx, dz, tk)| {
            obs.tick.saturating_sub(tk) < 2200
                && !(obs.fow_at(dx, dz) == FowState::Visible
                    && intel.threat.local_enemy_danger(obs, dx, dz, 50.0) == 0.0)
        });
        let mut intents = Vec::new();
        let free_engs: Vec<_> = resolve_units(obs, ctx.assigned_units).into_iter()
            .filter(|u| u.kind == UnitKind::Engineer && !u.is_docked() && !u.is_garrisoned()).collect();
        if free_engs.is_empty() {
            return idle_output(ctx.id, self.role_name(), intents, Vec::new(), MissionStatus::Idle, 0.0, Some((UnitKind::Engineer, 1)));
        }

        let (build_tasks, max_derrick_risk, salvage_zone, priority_derricks) = match &ctx.directive.objective {
            Objective::Logistics { build_tasks, max_derrick_risk, salvage_zone, priority_derricks } => {
                (build_tasks.as_slice(), *max_derrick_risk, *salvage_zone, priority_derricks.as_slice())
            }
            _ => (&[][..], 420.0, None, &[][..]),
        };
        let mut used: BTreeSet<u32> = BTreeSet::new();
        let (hx, hz) = intel.map.home;

        // 0. Engineer auto-mode fallback.
        let need_auto: Vec<u32> = free_engs.iter().filter(|e| !e.auto_mode_enabled).map(|e| e.id).collect();
        if !need_auto.is_empty() {
            let (rcx, rcz) = intel.map.axis_point(0.20, 0.0);
            intents.push(OrderIntent::from_lt(ctx.id, OrderPriority::Housekeeping, PlayerCommand::EngineerAutoMode {
                player_id: pid, engineer_ids: need_auto, auto_repair: true, auto_reclaim: true,
                reclaim_center_x: rcx, reclaim_center_z: rcz, reclaim_radius: 64.0,
            }, "eng_auto"));
        }

        // 0.5. Evacuate ANY threatened Engineer FIRST (before build/repair/derrick claim!).
        let safe_refuge = obs.my_buildings.iter().filter(|b| b.kind.is_production())
            .min_by(|a, b| intel.threat.local_enemy_danger(obs, a.x, a.z, 28.0).total_cmp(&intel.threat.local_enemy_danger(obs, b.x, b.z, 28.0)))
            .map(|b| (b.x, b.z))
            .filter(|&(bx, bz)| intel.threat.local_enemy_danger(obs, bx, bz, 28.0) < 80.0)
            .unwrap_or_else(|| {
                let (dx, dz) = (hx - intel.map.enemy_home.0, hz - intel.map.enemy_home.1);
                let l = dx.hypot(dz).max(1.0);
                clamp_map(obs, hx + (dx / l) * 24.0, hz + (dz / l) * 24.0, 8.0)
            });
        if obs.tick > 15 * 20 {
            for eng in &free_engs {
                let near_own_prod = obs.my_buildings.iter().any(|b| b.kind.is_production() && (b.x - eng.x).hypot(b.z - eng.z) <= 9.0);
                let inf_evac_r = if near_own_prod { 18.5 } else { 22.0 };
                let under_fire = obs.enemy_units.iter().any(|e| {
                    let d = (e.x - eng.x).hypot(e.z - eng.z);
                    (e.kind == UnitKind::Tank && d <= 51.5)
                        || (e.kind == UnitKind::Helicopter && d <= 35.5)
                        || (e.kind == UnitKind::Infantry && d <= inf_evac_r)
                });
                if under_fire {
                    if (eng.x - safe_refuge.0).hypot(eng.z - safe_refuge.1) > 6.0 {
                        intents.push(lt_move(ctx.id, OrderPriority::EmergencySurvival, pid, vec![eng.id], safe_refuge.0, safe_refuge.1, "eng_evac"));
                    }
                    used.insert(eng.id);
                }
            }
        }

        // 0.6. Never interrupt an Engineer mid-salvage (resets `salvage_progress`).
        let mut claimed_scrap: BTreeSet<u32> = BTreeSet::new();
        for eng in &free_engs {
            if used.contains(&eng.id) || !eng.is_working() { continue; }
            if let Some(s) = obs.visible_scrap.iter().find(|s| (s.x - eng.x).hypot(s.z - eng.z) <= 4.2) {
                used.insert(eng.id);
                claimed_scrap.insert(s.id);
            }
        }

        // 1. Cooperative assist on unfinished own production buildings (3 Eng = 2.4x speed!).
        for b in obs.my_buildings.iter().filter(|b| b.kind.is_production() && !b.is_complete()) {
            let cap = if obs.tick < 240 * 20 { 3 } else { 2 };
            let mut cands: Vec<_> = free_engs.iter().filter(|e| !used.contains(&e.id))
                .map(|e| ((e.x - b.x).hypot(e.z - b.z), e)).collect();
            cands.sort_by(|a, b| a.0.total_cmp(&b.0));
            let helpers: Vec<u32> = cands.into_iter()
                .filter(|&(d, _)| d < 96.0 || obs.my_buildings.len() == 1)
                .take(cap).map(|(_, e)| { used.insert(e.id); e.id }).collect();
            if !helpers.is_empty() {
                intents.push(lt_repair_bldg(ctx.id, OrderPriority::MacroCritical, pid, helpers, b.id, "assist_build"));
            }
        }

        // 2. General BuildMandates (build immediately or pre-stage Engineer near site).
        for m in build_tasks {
            let Some(eng) = free_engs.iter().filter(|e| !used.contains(&e.id))
                .min_by(|a, b| (a.x - m.x).hypot(a.z - m.z).total_cmp(&(b.x - m.x).hypot(b.z - m.z)))
            else { break };
            let prio = if m.urgent { OrderPriority::MacroCritical } else { OrderPriority::MacroStandard };
            if obs.economy.credits >= m.kind.credit_cost() as f32 {
                intents.push(lt_build(ctx.id, prio, pid, eng.id, m.kind, m.x, m.z, "build_order"));
                used.insert(eng.id);
            } else if m.pre_stage {
                if (eng.x - m.x).hypot(eng.z - m.z) > 6.5 {
                    let (px, pz) = clamp_map(obs, m.x, m.z, 6.0);
                    intents.push(lt_move(ctx.id, OrderPriority::MacroStandard, pid, vec![eng.id], px, pz, "prestage_build"));
                }
                used.insert(eng.id);
            }
        }

        // 3. Safe building repair — all-hands lifeboat repair if down to 1 production building.
        let my_prod_count = obs.my_buildings.iter().filter(|b| b.kind.is_production() && b.is_complete()).count();
        let mut dmg_bldgs: Vec<_> = obs.my_buildings.iter()
            .filter(|b| b.kind.is_production() && b.is_complete() && b.hp < b.max_hp * 0.90)
            .filter(|b| {
                if my_prod_count <= 1 && b.hp < b.max_hp * 0.75 {
                    intel.threat.local_enemy_danger(obs, b.x, b.z, 18.5) < 240.0
                } else {
                    intel.threat.local_enemy_danger(obs, b.x, b.z, 24.0) < 160.0
                }
            })
            .collect();
        dmg_bldgs.sort_by(|a, b| (a.hp / a.max_hp.max(1.0)).total_cmp(&(b.hp / b.max_hp.max(1.0))));
        for b in dmg_bldgs {
            let max_rep = if my_prod_count <= 1 && b.hp < b.max_hp * 0.75 { 3 } else if b.hp < b.max_hp * 0.55 { 2 } else { 1 };
            let mut cands: Vec<_> = free_engs.iter().filter(|e| !used.contains(&e.id))
                .map(|e| ((e.x - b.x).hypot(e.z - b.z), e)).filter(|&(d, _)| d <= 58.0).collect();
            cands.sort_by(|a, b| a.0.total_cmp(&b.0));
            let reps: Vec<u32> = cands.into_iter().take(max_rep).map(|(_, e)| { used.insert(e.id); e.id }).collect();
            if !reps.is_empty() {
                let p = if b.hp < b.max_hp * 0.50 { OrderPriority::EmergencySurvival } else { OrderPriority::LogisticsAndDerricks };
                intents.push(lt_repair_bldg(ctx.id, p, pid, reps, b.id, "repair_bldg"));
            }
        }

        // 4. Safe scrap salvage — check live visible threats & Shroud tank danger, partition distinct piles.
        let _ = salvage_zone;
        let safe_scrap: Vec<_> = obs.visible_scrap.iter().filter(|s| {
            let deep = (s.x - hx).hypot(s.z - hz) > 85.0;
            let escorted = !deep || (obs.my_units.iter().chain(obs.ally_units.iter())
                .any(|u| u.kind != UnitKind::Engineer && (u.x - s.x).hypot(u.z - s.z) <= 36.0)
                && intel.threat.local_enemy_danger(obs, s.x, s.z, 52.0) == 0.0);
            escorted
                && !self.death_zones.iter().any(|&(dx, dz, _)| (s.x - dx).hypot(s.z - dz) <= 46.0)
                && intel.threat.tank_danger_at(s.x, s.z) < 0.45
                && !obs.enemy_units.iter().any(|e| {
                    let d = (e.x - s.x).hypot(e.z - s.z);
                    (e.kind == UnitKind::Tank && d <= 54.0)
                        || (e.kind == UnitKind::Helicopter && d <= 38.0)
                        || (e.kind == UnitKind::Infantry && d <= 23.0)
                })
        }).collect();
        if free_engs.len() >= 2 && !safe_scrap.is_empty() && obs.tick > 60 * 20 {
            let has_safe_derrick = obs.oil_derricks.iter().any(|d| {
                d.team != obs.team_id
                    && intel.threat.local_enemy_danger(obs, d.x, d.z, 48.0) <= max_derrick_risk
                    && intel.threat.tank_danger_at(d.x, d.z) < 0.35
            });
            let max_scav = free_engs.len().saturating_sub(usize::from(has_safe_derrick)).clamp(1, 4);
            let mut scav_sent = 0usize;
            for eng in &free_engs {
                if used.contains(&eng.id) || scav_sent >= max_scav { continue; }
                if let Some(s) = safe_scrap.iter()
                    .filter(|s| !claimed_scrap.contains(&s.id) && (s.x - eng.x).hypot(s.z - eng.z) <= 145.0)
                    .min_by(|a, b| {
                        let sa = (a.x - eng.x).hypot(a.z - eng.z) - (a.credit_value as f32) * 0.08;
                        let sb = (b.x - eng.x).hypot(b.z - eng.z) - (b.credit_value as f32) * 0.08;
                        sa.total_cmp(&sb)
                    })
                {
                    claimed_scrap.insert(s.id);
                    intents.push(lt_scrap_id(ctx.id, OrderPriority::LogisticsAndDerricks, pid, vec![eng.id], s.id, s.x, s.z, "salvage_pile"));
                    used.insert(eng.id);
                    scav_sent += 1;
                }
            }
        }

        // 5. Safe Oil Derrick captures (strict 48t Tank envelope check).
        let mut target_derricks: Vec<_> = obs.oil_derricks.iter()
            .filter(|d| d.team != obs.team_id)
            .filter(|d| !self.death_zones.iter().any(|&(dx, dz, _)| (d.x - dx).hypot(d.z - dz) <= 46.0))
            .filter(|d| {
                if obs.tick <= 135 * 20 || (d.team == NEUTRAL_ID && intel.map.progress_of(d.x, d.z) <= 0.48) {
                    return true;
                }
                obs.my_units.iter().chain(obs.ally_units.iter())
                    .any(|u| u.kind != UnitKind::Engineer && (u.x - d.x).hypot(u.z - d.z) <= 42.0)
            })
            .filter(|d| {
                let (mx, mz) = (0.5 * (d.x + hx), 0.5 * (d.z + hz));
                intel.threat.local_enemy_danger(obs, d.x, d.z, 48.0) <= max_derrick_risk
                    && intel.threat.local_enemy_danger(obs, mx, mz, 36.0) <= max_derrick_risk
                    && intel.threat.tank_danger_at(d.x, d.z) < 0.35
                    && intel.threat.tank_danger_at(mx, mz) < 0.35
                    && !obs.enemy_units.iter().any(|e| {
                        (e.kind == UnitKind::Tank && (e.x - d.x).hypot(e.z - d.z) <= 55.0)
                            || (e.kind == UnitKind::Helicopter && (e.x - d.x).hypot(e.z - d.z) <= 40.0)
                    })
            })
            .filter(|d| !(d.team == NEUTRAL_ID && obs.ally_units.iter().any(|au| {
                au.kind == UnitKind::Engineer && au.owner != pid && (au.x - d.x).hypot(au.z - d.z) < 8.0
            })))
            .collect();
        target_derricks.sort_by(|a, b| {
            let ap = usize::from(priority_derricks.contains(&a.id));
            let bp = usize::from(priority_derricks.contains(&b.id));
            let da = (a.x - hx).hypot(a.z - hz) - if a.team != NEUTRAL_ID { 15.0 } else { 0.0 };
            let db = (b.x - hx).hypot(b.z - hz) - if b.team != NEUTRAL_ID { 15.0 } else { 0.0 };
            bp.cmp(&ap).then_with(|| da.total_cmp(&db))
        });
        for derr in target_derricks {
            let want = if (intel.map.progress_of(derr.x, derr.z) >= 0.35 || derr.team != NEUTRAL_ID) && free_engs.len() >= 4 { 2 } else { 1 };
            let mut cands: Vec<_> = free_engs.iter().filter(|e| !used.contains(&e.id))
                .map(|e| ((e.x - derr.x).hypot(e.z - derr.z), e)).collect();
            cands.sort_by(|a, b| a.0.total_cmp(&b.0));
            let chosen: Vec<u32> = cands.into_iter().take(want).map(|(_, e)| { used.insert(e.id); e.id }).collect();
            if !chosen.is_empty() {
                intents.push(lt_repair_bldg(ctx.id, OrderPriority::LogisticsAndDerricks, pid, chosen, derr.id, "cap_derrick"));
            }
        }

        // 5. Frontline Tank field-repair (28 HP/s; max 1 Engineer per Tank, safe from splash).
        let mut claimed_tanks: BTreeSet<u32> = BTreeSet::new();
        for eng in &free_engs {
            if used.contains(&eng.id) { continue; }
            if let Some(tank) = obs.my_units.iter().chain(obs.ally_units.iter())
                .filter(|u| u.kind == UnitKind::Tank && !u.is_docked() && u.hp < u.max_hp * 0.48
                    && !claimed_tanks.contains(&u.id)
                    && (u.x - eng.x).hypot(u.z - eng.z) < 42.0
                    && intel.threat.tank_danger_at(u.x, u.z) < 0.45
                    && intel.threat.local_enemy_danger(obs, u.x, u.z, 22.0) < 300.0
                    && !obs.enemy_units.iter().any(|e| {
                        let d = (e.x - u.x).hypot(e.z - u.z);
                        (e.kind == UnitKind::Tank && d <= 53.0)
                            || (e.kind != UnitKind::Engineer && d <= 34.0)
                    }))
                .min_by(|a, b| (a.hp / a.max_hp.max(1.0)).total_cmp(&(b.hp / b.max_hp.max(1.0))))
            {
                claimed_tanks.insert(tank.id);
                intents.push(lt_repair_unit(ctx.id, OrderPriority::LogisticsAndDerricks, pid, vec![eng.id], tank.id, "field_repair"));
                used.insert(eng.id);
            }
        }

        // 6. Remaining idle Engineers salvage any unclaimed safe scrap pile.
        for eng in &free_engs {
            if used.contains(&eng.id) { continue; }
            if let Some(s) = safe_scrap.iter()
                .filter(|s| !claimed_scrap.contains(&s.id))
                .min_by(|a, b| {
                    let sa = (a.x - eng.x).hypot(a.z - eng.z) - (a.credit_value as f32) * 0.08;
                    let sb = (b.x - eng.x).hypot(b.z - eng.z) - (b.credit_value as f32) * 0.08;
                    sa.total_cmp(&sb)
                })
            {
                claimed_scrap.insert(s.id);
                intents.push(lt_scrap_id(ctx.id, OrderPriority::LogisticsAndDerricks, pid, vec![eng.id], s.id, s.x, s.z, "salvage_pile"));
                used.insert(eng.id);
            }
        }

        // 7. Early lateral fog sweep for idle Engineers.
        for (idx, eng) in free_engs.iter().enumerate() {
            if used.contains(&eng.id) { continue; }
            if obs.tick < 120 * 20 && !eng.is_moving() {
                let dir = intel.map.forward_heading() + if idx.is_multiple_of(2) { 1.3 } else { -1.3 };
                if let Some((sx, sz)) = nearest_unexplored_in_sector(obs, hx, hz, dir, 0.65, 24.0, 85.0) {
                    intents.push(lt_move(ctx.id, OrderPriority::LogisticsAndDerricks, pid, vec![eng.id], sx, sz, "eng_find_derrick"));
                    used.insert(eng.id);
                }
            }
        }

        LieutenantOutput {
            intents, support_requests: Vec::new(),
            report: LieutenantReport {
                id: ctx.id, role: self.role_name(), assigned_count: free_engs.len(), combat_ready_value: 0.0,
                centroid: centroid(&free_engs),
                status: if build_tasks.is_empty() { MissionStatus::Holding } else { MissionStatus::MovingToPosition },
                local_enemy_value: 0.0,
                needs_reinforcements: (free_engs.len() < 2).then_some((UnitKind::Engineer, 1)),
            },
        }
    }
}
