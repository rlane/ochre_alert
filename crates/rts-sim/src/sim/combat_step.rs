//! Runs one tick of combat for the whole world. The rules are in `crate::combat`.

use crate::combat::{
    acquire_and_plan_fire_detailed, cleanup_destroyed_entities, det_unit, execute_fire_actions,
    step_ordnance_and_splash, FireAction, PlannedCombat,
};
use crate::sim::World;
use crate::types::{
    turn_toward, wrap_angle, FireBallisticEvent, ProjectileKind, UnitKind, UnitOrder,
    ALERT_KIND_BUILDING_UNDER_ATTACK, ALERT_KIND_UNIT_UNDER_ATTACK, SIM_TICK_DT,
    UNIT_FLAG_LOF_BLOCKED,
};
#[cfg(feature = "parallel")]
use rayon::prelude::*;

const UNDER_ATTACK_ALERT_COOLDOWN_TICKS: u32 = 100;

impl World {
    pub(super) fn step_combat(&mut self) {
        self.plan_fire();
        let actions = self.aim_weapons();

        let alerts_before_combat = self.fx.alerts.len();

        execute_fire_actions(
            &self.vars,
            self.tick,
            &actions,
            &mut self.units,
            &mut self.buildings,
            &mut self.projectiles,
            &self.terrain,
            &self.spatial,
            &mut self.fx,
            &mut self.counters,
        );

        self.hear_gunfire();
        self.step_pending_artillery();

        let spawned_smoke = step_ordnance_and_splash(
            &self.vars,
            self.tick,
            &mut self.projectiles,
            &mut self.units,
            &mut self.buildings,
            &mut self.scrap,
            &self.terrain,
            &self.spatial,
            &mut self.fx,
            &mut self.counters,
            &mut self.smoke_clouds,
        );
        if spawned_smoke {
            self.fow.update_with_smoke(
                &self.vars,
                &self.terrain,
                &self.units,
                &self.buildings,
                &self.smoke_clouds,
            );
            self.fow
                .sync_tile_grid(self.local_team_id, &mut self.terrain);
        }
        self.spot_ballistics();
        self.throttle_under_attack_alerts(alerts_before_combat);

        cleanup_destroyed_entities(
            &self.vars,
            &mut self.units,
            &mut self.buildings,
            &mut self.scrap,
            &mut self.terrain,
            &mut self.players,
            &mut self.next_entity_id,
            &mut self.fx,
            &mut self.counters,
        );
    }

    /// Reports shells and rockets to the teams that see them only now, because they were launched out
    /// of sight. Whoever sees a launch learns of it from that. Artillery and smoke shells come down
    /// from the sky, and are left to `TeamSight::sees_ballistic`.
    fn spot_ballistics(&mut self) {
        let shells = &mut self.projectiles;
        for i in 0..shells.len() {
            let kind = ProjectileKind::from_u8(shells.kind[i]);
            if matches!(
                kind,
                ProjectileKind::ArtilleryShell | ProjectileKind::SmokeShell
            ) {
                continue;
            }
            let is_new = shells.age_sec[i] <= SIM_TICK_DT * 1.5;
            let mut sighted_by = 0_u32;
            for team in 0..self.team_count.min(32) {
                let bit = 1 << team;
                if shells.seen_by[i] & bit != 0 {
                    continue;
                }
                let sees = |x: f32, z: f32| self.fow.is_live_visible(team, x, z);
                if is_new && sees(shells.prev_x[i], shells.prev_z[i]) {
                    shells.seen_by[i] |= bit;
                } else if sees(shells.pos_x[i], shells.pos_z[i]) {
                    shells.seen_by[i] |= bit;
                    sighted_by |= bit;
                }
            }
            if sighted_by != 0 {
                let event = FireBallisticEvent {
                    origin: [shells.pos_x[i], shells.pos_y[i], shells.pos_z[i]],
                    velocity: [shells.vel_x[i], shells.vel_y[i], shells.vel_z[i]],
                    kind,
                    team: shells.team[i],
                };
                self.fx.sighted_ballistics.push((event, sighted_by));
            }
        }
    }

    /// Picks a target for every unit, in `combat_aim_scratch`.
    fn plan_fire(&mut self) {
        let n = self.units.len();
        if self.combat_aim_scratch.len() != n {
            self.combat_aim_scratch.resize(n, None);
        }

        let vars = &self.vars;
        let units = &self.units;
        let buildings = &self.buildings;
        let spatial = &self.spatial;
        let fow = &self.fow;
        let terrain = &self.terrain;
        let smoke_clouds = &self.smoke_clouds;
        let tick = self.tick;
        let plan = |(i, slot): (usize, &mut Option<PlannedCombat>)| {
            let forced = match units.order_queue[i].front() {
                Some(UnitOrder::AttackEntity { target_id }) => *target_id,
                _ => 0,
            };
            *slot = acquire_and_plan_fire_detailed(
                vars,
                i,
                tick,
                units,
                buildings,
                spatial,
                fow,
                Some(terrain),
                smoke_clouds,
                forced,
            );
        };

        #[cfg(feature = "parallel")]
        self.combat_aim_scratch
            .par_iter_mut()
            .enumerate()
            .for_each(plan);
        #[cfg(not(feature = "parallel"))]
        self.combat_aim_scratch
            .iter_mut()
            .enumerate()
            .for_each(plan);
    }

    /// Turns every unit's weapon towards its target. Returns the shots to fire.
    fn aim_weapons(&mut self) -> Vec<FireAction> {
        let mut actions: Vec<FireAction> = Vec::new();
        for i in 0..self.units.len() {
            let kind = UnitKind::from_u8(self.units.kind[i]).unwrap_or(UnitKind::Infantry);
            let Some(plan) = self.combat_aim_scratch[i] else {
                self.units.flags[i] &= !UNIT_FLAG_LOF_BLOCKED;
                self.rest_weapon(i, kind);
                self.units.no_target_sec[i] = (self.units.no_target_sec[i] + SIM_TICK_DT).min(60.0);
                continue;
            };
            if plan.lof_blocked {
                self.units.flags[i] |= UNIT_FLAG_LOF_BLOCKED;
            } else {
                self.units.flags[i] &= !UNIT_FLAG_LOF_BLOCKED;
            }
            if kind == UnitKind::Tank {
                let t = self.units.team[i] as usize;
                if t < 2 {
                    self.counters.tank_engaged_ticks[t] += 1;
                    if plan.lof_blocked {
                        self.counters.tank_lof_blocked_ticks[t] += 1;
                    }
                }
            }
            self.units.last_combat_aim[i] = plan.aim_angle;
            self.aim_at(i, kind, plan.aim_angle);
            if self.has_reacted(i) {
                actions.extend(plan.action);
            }
        }
        actions
    }

    /// Whether unit `i`, which has a target, has had it for long enough to fire. The time this
    /// takes is random, so that units which meet an enemy together don't fire together.
    fn has_reacted(&mut self, i: usize) -> bool {
        let reaction = &self.vars.reaction;
        if self.units.no_target_sec[i] >= reaction.reset_time {
            let share = det_unit(self.units.ids[i], self.tick);
            self.units.reaction_sec[i] =
                reaction.min_time + (reaction.max_time - reaction.min_time).max(0.0) * share;
        } else {
            self.units.reaction_sec[i] = (self.units.reaction_sec[i] - SIM_TICK_DT).max(0.0);
        }
        self.units.no_target_sec[i] = 0.0;
        self.units.reaction_sec[i] <= 1e-4
    }

    fn aim_at(&mut self, i: usize, kind: UnitKind, aim_angle: f32) {
        if kind == UnitKind::Tank {
            self.units.no_target_ticks[i] = 0;
            // Stopped Tanks keep hull facing fixed and rotate ONLY their turret toward enemies.
            self.units.turret_heading[i] = turn_toward(
                self.units.turret_heading[i],
                aim_angle,
                self.vars.tank.turret_turn_rate * SIM_TICK_DT,
            );
        } else if kind == UnitKind::Infantry {
            self.units.no_target_ticks[i] = 0;
            // Infantry always face their combat target even when walking backwards or strafing!
            self.units.hull_heading[i] = aim_angle;
            self.units.turret_heading[i] = aim_angle;
        } else if kind == UnitKind::Helicopter {
            let retreating = self.is_retreating(i, aim_angle);
            if retreating {
                self.units.no_target_ticks[i] = self.units.no_target_ticks[i].max(12);
            } else {
                self.units.no_target_ticks[i] = 0;
                // Helicopters rotate their nose (`hull_heading`) smoothly toward their target
                // to align rockets (±9°) and chin gun (±22.5°) while hovering or strafing!
                let new_h = turn_toward(
                    self.units.hull_heading[i],
                    aim_angle,
                    self.vars.unit(kind).turn_rate * SIM_TICK_DT,
                );
                self.units.hull_heading[i] = new_h;
                self.units.turret_heading[i] = new_h;
            }
        } else {
            self.units.no_target_ticks[i] = 0;
            self.units.turret_heading[i] = aim_angle;
        }
    }

    /// Whether helicopter `i` flies away from its target. It then turns around and flees at full
    /// speed, instead of keeping its nose on the target and flying backwards.
    fn is_retreating(&mut self, i: usize, aim_angle: f32) -> bool {
        match self.units.order_queue[i].front().copied() {
            Some(UnitOrder::Move { x, z } | UnitOrder::FormationSlot { x, z, .. }) => {
                let dx = x - self.units.pos_x[i];
                let dz = z - self.units.pos_z[i];
                if dx * dx + dz * dz > 2.25 {
                    let ang_diff = wrap_angle(dz.atan2(dx) - aim_angle).abs();
                    if self.units.heli_retreat_mode[i] != 0 || ang_diff > 2.27 {
                        self.units.heli_retreat_mode[i] = 1;
                        true
                    } else {
                        false
                    }
                } else {
                    self.units.heli_retreat_mode[i] = 0;
                    false
                }
            }
            _ => {
                self.units.heli_retreat_mode[i] = 0;
                false
            }
        }
    }

    /// Without a target, tanks turn their turret forward again after a while: when they drive, or
    /// stand in a formation. Otherwise it stays where it was.
    fn rest_weapon(&mut self, i: usize, kind: UnitKind) {
        let reset_after_ticks = if kind == UnitKind::Tank {
            let speed_sq = self.units.vel_x[i] * self.units.vel_x[i]
                + self.units.vel_z[i] * self.units.vel_z[i];
            let in_formation = self.units.formation_arrived[i] != 0
                || matches!(
                    self.units.order_queue[i].front(),
                    Some(UnitOrder::FormationSlot { .. })
                );
            if speed_sq > 0.25 * 0.25 {
                Some(100)
            } else if in_formation {
                Some(60)
            } else {
                return;
            }
        } else {
            None
        };
        self.units.no_target_ticks[i] = self.units.no_target_ticks[i].saturating_add(1);
        if reset_after_ticks.is_some_and(|ticks| self.units.no_target_ticks[i] >= ticks) {
            self.units.turret_heading[i] = turn_toward(
                self.units.turret_heading[i],
                self.units.hull_heading[i],
                self.vars.tank.turret_turn_rate * SIM_TICK_DT,
            );
        }
    }

    /// Drops "under attack" alerts of a player who got one of the same kind a moment ago.
    /// Only looks at the alerts from index `first` on.
    fn throttle_under_attack_alerts(&mut self, first: usize) {
        for ev in self.fx.alerts.split_off(first) {
            let last_ticks = match ev.alert_kind {
                ALERT_KIND_BUILDING_UNDER_ATTACK => &mut self.last_bldg_alert_tick,
                ALERT_KIND_UNIT_UNDER_ATTACK => &mut self.last_unit_alert_tick,
                _ => {
                    self.fx.alerts.push(ev);
                    continue;
                }
            };
            let Some(last) = last_ticks.get_mut(ev.player_id as usize) else {
                continue;
            };
            if *last == 0 || self.tick.saturating_sub(*last) >= UNDER_ATTACK_ALERT_COOLDOWN_TICKS {
                *last = self.tick.max(1);
                self.fx.alerts.push(ev);
            }
        }
    }
}
