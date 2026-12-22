//! Runs one tick of combat for the whole world. The rules are in `crate::combat`.

use crate::combat::{
    acquire_and_plan_fire_detailed, cleanup_destroyed_entities, execute_fire_actions,
    step_ordnance_and_splash, FireAction,
};
use crate::sim::World;
use crate::types::{
    turn_toward, wrap_angle, UnitKind, UnitOrder, ALERT_KIND_BUILDING_UNDER_ATTACK,
    ALERT_KIND_UNIT_UNDER_ATTACK, MAX_PLAYERS, SIM_TICK_DT, UNIT_FLAG_LOF_BLOCKED,
};
#[cfg(feature = "parallel")]
use rayon::prelude::*;

impl World {
    pub(super) fn step_combat(&mut self) {
        let n = self.units.len();
        if self.combat_aim_scratch.len() != n {
            self.combat_aim_scratch.resize(n, None);
        }

        let units = &self.units;
        let buildings = &self.buildings;
        let spatial = &self.spatial;
        let fow = &self.fow;
        let terrain = &self.terrain;
        let smoke_clouds = &self.smoke_clouds;
        let tick = self.tick;

        #[cfg(feature = "parallel")]
        {
            self.combat_aim_scratch
                .par_iter_mut()
                .enumerate()
                .for_each(|(i, slot)| {
                    let forced = match units.order_queue[i].front() {
                        Some(UnitOrder::AttackEntity { target_id }) => *target_id,
                        _ => 0,
                    };
                    *slot = acquire_and_plan_fire_detailed(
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
                });
        }

        #[cfg(not(feature = "parallel"))]
        {
            for (i, slot) in self.combat_aim_scratch.iter_mut().enumerate() {
                let forced = match units.order_queue[i].front() {
                    Some(UnitOrder::AttackEntity { target_id }) => *target_id,
                    _ => 0,
                };
                *slot = acquire_and_plan_fire_detailed(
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
            }
        }

        // Update turret/aim headings (#4 Tank turret reset ONLY while moving, #17 Tank turn-in-place
        // toward target when stopped, Helicopter retreat nose-lock, and LOF-blocked indicator)
        // & gather deterministic fire batch
        let mut actions: Vec<FireAction> = Vec::new();
        for i in 0..n {
            let kind = UnitKind::from_u8(self.units.kind[i]).unwrap_or(UnitKind::Infantry);
            let speed_sq = self.units.vel_x[i] * self.units.vel_x[i]
                + self.units.vel_z[i] * self.units.vel_z[i];
            let is_moving_fast = speed_sq > 0.25 * 0.25;

            if let Some(plan) = self.combat_aim_scratch[i] {
                let aim_angle = plan.aim_angle;
                if plan.lof_blocked {
                    self.units.flags[i] |= UNIT_FLAG_LOF_BLOCKED;
                } else {
                    self.units.flags[i] &= !UNIT_FLAG_LOF_BLOCKED;
                }
                self.units.last_combat_aim[i] = aim_angle;

                if kind == UnitKind::Tank {
                    self.units.no_target_ticks[i] = 0;
                    // Stopped Tanks keep hull facing fixed and rotate ONLY their turret toward enemies.
                    self.units.turret_heading[i] = turn_toward(
                        self.units.turret_heading[i],
                        aim_angle,
                        kind.turret_turn_rate() * SIM_TICK_DT,
                    );
                } else if kind == UnitKind::Infantry {
                    self.units.no_target_ticks[i] = 0;
                    // Infantry always face their combat target even when walking backwards or strafing!
                    self.units.hull_heading[i] = aim_angle;
                    self.units.turret_heading[i] = aim_angle;
                } else if kind == UnitKind::Helicopter {
                    // Release nose-lock on retreat: if player ordered Move/Formation strictly > 90°
                    // away from combat target (or actively flying > 130° away), let the Helicopter
                    // turn forward and flee at full 10.5 speed instead of reverse-crawling at 45%!
                    let retreating = match self.units.order_queue[i].front().copied() {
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
                    };
                    if retreating {
                        self.units.no_target_ticks[i] = self.units.no_target_ticks[i].max(12);
                    } else {
                        self.units.no_target_ticks[i] = 0;
                        // Helicopters rotate their nose (`hull_heading`) smoothly toward their target
                        // to align rockets (±9°) and chin gun (±22.5°) while hovering or strafing!
                        let new_h = turn_toward(
                            self.units.hull_heading[i],
                            aim_angle,
                            kind.hull_turn_rate() * SIM_TICK_DT,
                        );
                        self.units.hull_heading[i] = new_h;
                        self.units.turret_heading[i] = new_h;
                    }
                } else {
                    self.units.no_target_ticks[i] = 0;
                    self.units.turret_heading[i] = aim_angle;
                }
                if let Some(act) = plan.action {
                    actions.push(act);
                }
            } else {
                self.units.flags[i] &= !UNIT_FLAG_LOF_BLOCKED;
                if kind == UnitKind::Tank {
                    // #4: Moving Tanks reset turret forward after 5.0 s (100 ticks) without a target;
                    // stopped Tanks that arrived at a FormationSlot smoothly recenter turret to forward
                    // hull/formation facing after 3.0 s (60 ticks) without a target; regular stopped
                    // non-formation Tanks keep holding their last combat turret aim!
                    let in_formation_rest = !is_moving_fast
                        && (self.units.formation_arrived[i] != 0
                            || matches!(
                                self.units.order_queue[i].front(),
                                Some(UnitOrder::FormationSlot { .. })
                            ));
                    if is_moving_fast {
                        self.units.no_target_ticks[i] =
                            self.units.no_target_ticks[i].saturating_add(1);
                        if self.units.no_target_ticks[i] >= 100 {
                            let hull = self.units.hull_heading[i];
                            self.units.turret_heading[i] = turn_toward(
                                self.units.turret_heading[i],
                                hull,
                                kind.turret_turn_rate() * SIM_TICK_DT,
                            );
                        }
                    } else if in_formation_rest {
                        self.units.no_target_ticks[i] =
                            self.units.no_target_ticks[i].saturating_add(1);
                        if self.units.no_target_ticks[i] >= 60 {
                            let hull = self.units.hull_heading[i];
                            self.units.turret_heading[i] = turn_toward(
                                self.units.turret_heading[i],
                                hull,
                                kind.turret_turn_rate() * SIM_TICK_DT,
                            );
                        }
                    }
                } else {
                    self.units.no_target_ticks[i] = self.units.no_target_ticks[i].saturating_add(1);
                }
            }
        }

        let alerts_before_combat = self.fx.alerts.len();

        execute_fire_actions(
            &actions,
            &mut self.units,
            &mut self.buildings,
            &mut self.projectiles,
            &self.terrain,
            &self.spatial,
            &mut self.fx,
            &mut self.counters,
        );

        self.step_pending_artillery();

        let spawned_smoke = step_ordnance_and_splash(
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
                &self.terrain,
                &self.units,
                &self.buildings,
                &self.smoke_clouds,
            );
            self.fow.write_to_tile_grid(
                self.local_team_id,
                &mut self.terrain.fow,
                self.terrain.width,
                self.terrain.height,
            );
        }

        // Throttle high-frequency under-attack tactical alerts (5.0s = 100 ticks per player per type)
        if self.fx.alerts.len() > alerts_before_combat {
            const ALERT_COOLDOWN_TICKS: u32 = 100;
            let raw_tail = self.fx.alerts.split_off(alerts_before_combat);
            for ev in raw_tail {
                let pid = ev.player_id as usize;
                let keep = match ev.alert_kind {
                    ALERT_KIND_BUILDING_UNDER_ATTACK => {
                        if pid < MAX_PLAYERS
                            && (self.last_bldg_alert_tick[pid] == 0
                                || self.tick.saturating_sub(self.last_bldg_alert_tick[pid])
                                    >= ALERT_COOLDOWN_TICKS)
                        {
                            self.last_bldg_alert_tick[pid] = self.tick.max(1);
                            true
                        } else {
                            false
                        }
                    }
                    ALERT_KIND_UNIT_UNDER_ATTACK => {
                        if pid < MAX_PLAYERS
                            && (self.last_unit_alert_tick[pid] == 0
                                || self.tick.saturating_sub(self.last_unit_alert_tick[pid])
                                    >= ALERT_COOLDOWN_TICKS)
                        {
                            self.last_unit_alert_tick[pid] = self.tick.max(1);
                            true
                        } else {
                            false
                        }
                    }
                    _ => true,
                };
                if keep {
                    self.fx.alerts.push(ev);
                }
            }
        }

        cleanup_destroyed_entities(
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
}
