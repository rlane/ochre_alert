//! Runs one tick of combat for the whole world. The rules are in `crate::combat`.

use crate::combat::{
    acquire_and_plan_fire_with_scratch, bazooka_target_demand, cleanup_destroyed_entities,
    det_unit, execute_fire_actions, heli_forward_flight_dir, step_ordnance_and_splash, FireAction,
    PlannedCombat, HELI_FORWARD_ARC_RAD,
};
use crate::sim::World;
use crate::soa::{BAZOOKA_STATE_BAZOOKA, BAZOOKA_STATE_PACKING, BAZOOKA_STATE_RIFLE};
use crate::types::{
    turn_toward, wrap_angle, BazookaLaserFxEvent, FireBallisticEvent, ProjectileKind, UnitKind,
    UnitOrder, ALERT_KIND_BUILDING_UNDER_ATTACK, ALERT_KIND_UNIT_UNDER_ATTACK, SIM_TICK_DT,
    UNIT_FLAG_ALIVE, UNIT_FLAG_BAZOOKA_MODE, UNIT_FLAG_DOCKED, UNIT_FLAG_FORTIFIED,
    UNIT_FLAG_FORTIFYING, UNIT_FLAG_GARRISONED, UNIT_FLAG_HOLD_FIRE, UNIT_FLAG_LOF_BLOCKED,
    UNIT_FLAG_MOVING,
};
#[cfg(feature = "parallel")]
use rayon::prelude::*;

const UNDER_ATTACK_ALERT_COOLDOWN_TICKS: u32 = 100;

impl World {
    pub(super) fn step_combat(&mut self) {
        let n = self.units.len();
        if self.spot_demands_scratch.len() != n {
            self.spot_demands_scratch.resize_with(n, Vec::new);
        }
        for d in &mut self.spot_demands_scratch {
            d.clear();
        }
        self.spotting.promote_ready(self.tick);

        self.step_infantry_bazooka_states();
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
            &self.fow,
            &mut self.spotting,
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
            if !self.headless {
                self.fow
                    .sync_tile_grid(self.local_team_id, &mut self.terrain);
            }
        }
        self.spotting.step(
            &self.vars,
            self.tick,
            self.team_count,
            &self.fow,
            &self.terrain,
            &self.spatial,
            &mut self.units,
            &self.buildings,
            &self.smoke_clouds,
            &self.spot_demands_scratch,
        );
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
            &mut self.spot_demands_scratch,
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

    /// Independent probabilistic Rifle/Bazooka state machine for every Infantry unit.
    fn step_infantry_bazooka_states(&mut self) {
        const THRESHOLD_SALT: u32 = 0xBA20_0CA1;
        const REACT_SALT: u32 = 0x51A7_E001;
        const STOW_SALT: u32 = 0x570C_0002;
        let r_min = self.vars.infantry.bazooka_react_min;
        let r_span = (self.vars.infantry.bazooka_react_max - r_min).max(0.0);
        let s_min = self.vars.infantry.bazooka_stow_min;
        let s_span = (self.vars.infantry.bazooka_stow_max - s_min).max(0.0);
        let n = self.units.len();
        self.infantry_no_enemy_scratch.resize(n, false);
        self.infantry_no_enemy_scratch.fill(false);
        let baz_covers_rifle = self.vars.weapons.bazooka.range >= self.vars.weapons.rifle.range;
        for i in 0..n {
            if self.units.kind[i] != UnitKind::Infantry as u8 {
                continue;
            }
            let flags = self.units.flags[i];
            if (flags & UNIT_FLAG_ALIVE) == 0 || (flags & UNIT_FLAG_DOCKED) != 0 {
                continue;
            }
            let state = self.units.bazooka_state[i];
            if state != BAZOOKA_STATE_RIFLE {
                self.units.flags[i] |= UNIT_FLAG_BAZOOKA_MODE;
            } else {
                self.units.flags[i] &= !UNIT_FLAG_BAZOOKA_MODE;
            }
            if state == BAZOOKA_STATE_PACKING || (flags & UNIT_FLAG_FORTIFYING) != 0 {
                self.units.bazooka_react_sec[i] = -1.0;
                self.units.bazooka_aim_sec[i] = 0.0;
                self.units.bazooka_aim_target_id[i] = 0;
                continue;
            }
            let spd_sq = self.units.vel_x[i] * self.units.vel_x[i]
                + self.units.vel_z[i] * self.units.vel_z[i];
            let pending_move = match self.units.order_queue[i].front() {
                Some(UnitOrder::Garrison { .. } | UnitOrder::Board { .. }) => true,
                Some(UnitOrder::Move { .. } | UnitOrder::FormationSlot { .. }) => {
                    let dx = self.units.target_x[i] - self.units.pos_x[i];
                    let dz = self.units.target_z[i] - self.units.pos_z[i];
                    dx * dx + dz * dz > 0.25 * 0.25
                }
                _ => false,
            };
            let is_stationary = !pending_move
                && ((flags & (UNIT_FLAG_FORTIFIED | UNIT_FLAG_GARRISONED)) != 0
                    || ((flags & UNIT_FLAG_MOVING) == 0 && spd_sq <= 0.25 * 0.25));
            if !is_stationary {
                if state == BAZOOKA_STATE_BAZOOKA {
                    self.begin_bazooka_pack(i);
                }
                self.units.bazooka_react_sec[i] = -1.0;
                self.units.bazooka_aim_sec[i] = 0.0;
                self.units.bazooka_aim_target_id[i] = 0;
                self.units.bazooka_stow_sec[i] = -1.0;
                continue;
            }

            let ordered = match self.units.order_queue[i].front() {
                Some(UnitOrder::AttackEntity { target_id }) => *target_id,
                _ => 0,
            };
            let demand = bazooka_target_demand(
                &self.vars,
                i,
                self.tick,
                &self.units,
                &self.buildings,
                &self.spatial,
                &self.fow,
                &self.spotting,
                Some(&self.terrain),
                &self.smoke_clouds,
                ordered,
            );
            if ordered == 0
                && (flags & UNIT_FLAG_HOLD_FIRE) == 0
                && baz_covers_rifle
                && !demand.any_enemy_in_baz_range
            {
                self.infantry_no_enemy_scratch[i] = true;
            }
            let id = self.units.ids[i];
            let u_i = det_unit(id, THRESHOLD_SALT);
            let want_bazooka = demand.force_bazooka
                || (!demand.force_rifle && demand.probability > 0.0 && u_i < demand.probability);

            match state {
                BAZOOKA_STATE_RIFLE => {
                    if want_bazooka {
                        if self.units.bazooka_react_sec[i] < 0.0 {
                            self.units.bazooka_react_sec[i] =
                                r_min + r_span * det_unit(id, self.tick ^ REACT_SALT);
                        }
                        self.units.bazooka_react_sec[i] -= SIM_TICK_DT;
                        if self.units.bazooka_react_sec[i] <= 1e-4 {
                            self.units.bazooka_state[i] = BAZOOKA_STATE_BAZOOKA;
                            self.units.flags[i] |= UNIT_FLAG_BAZOOKA_MODE;
                            self.units.bazooka_react_sec[i] = -1.0;
                            self.units.bazooka_aim_sec[i] = 0.0;
                            self.units.bazooka_aim_target_id[i] = 0;
                            self.units.bazooka_stow_sec[i] = -1.0;
                        }
                    } else {
                        self.units.bazooka_react_sec[i] = -1.0;
                    }
                }
                BAZOOKA_STATE_BAZOOKA => {
                    if demand.force_rifle {
                        self.begin_bazooka_pack(i);
                    } else if want_bazooka {
                        self.units.bazooka_stow_sec[i] = -1.0;
                    } else {
                        if self.units.bazooka_stow_sec[i] < 0.0 {
                            self.units.bazooka_stow_sec[i] =
                                s_min + s_span * det_unit(id, self.tick ^ STOW_SALT);
                        }
                        self.units.bazooka_stow_sec[i] -= SIM_TICK_DT;
                        if self.units.bazooka_stow_sec[i] <= 1e-4 {
                            self.begin_bazooka_pack(i);
                            self.units.bazooka_stow_sec[i] = -1.0;
                        }
                    }
                }
                _ => {}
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
        let spotting = &self.spotting;
        let terrain = &self.terrain;
        let smoke_clouds = &self.smoke_clouds;
        let no_enemy = &self.infantry_no_enemy_scratch;
        let tick = self.tick;
        let plan = |group_buf: &mut Vec<_>,
                    (i, (slot, demands)): (
            usize,
            (
                &mut Option<PlannedCombat>,
                &mut Vec<crate::spotting::SpotDemand>,
            ),
        )| {
            if no_enemy.get(i).copied().unwrap_or(false) {
                *slot = None;
                return;
            }
            let forced = match units.order_queue[i].front() {
                Some(UnitOrder::AttackEntity { target_id }) => *target_id,
                _ => 0,
            };
            *slot = acquire_and_plan_fire_with_scratch(
                vars,
                i,
                tick,
                units,
                buildings,
                spatial,
                fow,
                spotting,
                Some(terrain),
                smoke_clouds,
                forced,
                demands,
                group_buf,
            );
        };

        #[cfg(feature = "parallel")]
        self.combat_aim_scratch
            .par_iter_mut()
            .zip(self.spot_demands_scratch.par_iter_mut())
            .enumerate()
            .for_each_init(Vec::new, plan);
        #[cfg(not(feature = "parallel"))]
        {
            let mut group_buf = Vec::new();
            self.combat_aim_scratch
                .iter_mut()
                .zip(self.spot_demands_scratch.iter_mut())
                .enumerate()
                .for_each(|item| plan(&mut group_buf, item));
        }
    }

    /// Turns every unit's weapon towards its target. Returns the shots to fire.
    fn aim_weapons(&mut self) -> Vec<FireAction> {
        let mut actions: Vec<FireAction> = Vec::new();
        for i in 0..self.units.len() {
            let kind = UnitKind::from_u8(self.units.kind[i]).unwrap_or(UnitKind::Infantry);
            let Some(plan) = self.combat_aim_scratch[i] else {
                self.units.flags[i] &= !UNIT_FLAG_LOF_BLOCKED;
                self.units.bazooka_aim_sec[i] = 0.0;
                self.units.bazooka_aim_target_id[i] = 0;
                let tid = self.units.spot_target_id[i];
                if tid != 0 {
                    let team = self.units.team[i];
                    let has_demand = self
                        .spot_demands_scratch
                        .get(i)
                        .is_some_and(|ds| ds.iter().any(|d| d.target_id == tid));
                    if !has_demand
                        && (self.spotting.track(team, tid).is_none()
                            || self.units.no_target_sec[i] >= self.vars.spotting.memory_grace)
                    {
                        self.units.spot_target_id[i] = 0;
                        self.units.bracket_spotter_id[i] = 0;
                        self.units.lay_bias_x[i] = 0.0;
                        self.units.lay_bias_z[i] = 0.0;
                        self.units.bracket_steps[i] = 0;
                    }
                }
                self.rest_weapon(i, kind);
                if kind == UnitKind::Helicopter
                    && heli_forward_flight_dir(&self.vars, &self.units, &self.buildings, i)
                        .is_some()
                {
                    self.units.no_target_ticks[i] = self.units.no_target_ticks[i].max(12);
                }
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
            if plan.direct_target_id != 0 {
                self.units.last_direct_target_id[i] = plan.direct_target_id;
                self.units.last_direct_tick[i] = self.tick;
                self.units.spot_target_id[i] = 0;
                self.units.bracket_spotter_id[i] = 0;
                self.units.bracket_steps[i] = 0;
            } else if let Some(init) = plan.spotted_init {
                if self.units.spot_target_id[i] != init.target_id {
                    self.units.spot_target_id[i] = init.target_id;
                    self.units.bracket_spotter_id[i] = 0;
                    self.units.lay_bias_x[i] = init.lay_bias_x;
                    self.units.lay_bias_z[i] = init.lay_bias_z;
                    self.units.bracket_anchor_x[i] = init.anchor_x;
                    self.units.bracket_anchor_z[i] = init.anchor_z;
                    self.units.shooter_anchor_x[i] = self.units.pos_x[i];
                    self.units.shooter_anchor_z[i] = self.units.pos_z[i];
                    self.units.bracket_steps[i] = 0;
                }
            }
            self.units.last_combat_aim[i] = plan.aim_angle;
            self.aim_at(i, kind, plan.aim_angle);
            if let Some(laser) = plan.laser {
                self.fx.bazooka_lasers.push(BazookaLaserFxEvent {
                    origin: laser.origin,
                    end: laser.end,
                    team: self.units.team[i],
                    progress: laser.progress,
                });
                self.units.no_target_sec[i] = 0.0;
                if let Some(action) = plan.action {
                    self.units.bazooka_aim_sec[i] = 0.0;
                    self.units.bazooka_aim_target_id[i] = 0;
                    actions.push(action);
                } else {
                    self.units.bazooka_aim_target_id[i] = laser.target_id;
                    self.units.bazooka_aim_sec[i] = laser.next_aim_sec;
                }
            } else {
                self.units.bazooka_aim_sec[i] = 0.0;
                self.units.bazooka_aim_target_id[i] = 0;
                if self.has_reacted(i) {
                    actions.extend(plan.action);
                }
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
            let turning_to_flight =
                heli_forward_flight_dir(&self.vars, &self.units, &self.buildings, i).is_some_and(
                    |flight_dir| {
                        wrap_angle(flight_dir - self.units.hull_heading[i]).abs()
                            > HELI_FORWARD_ARC_RAD
                    },
                );
            if turning_to_flight {
                self.units.no_target_ticks[i] = self.units.no_target_ticks[i].max(12);
            } else {
                self.units.no_target_ticks[i] = 0;
                // Helicopters rotate their nose (`hull_heading`) smoothly toward their target
                // to align rockets (±9°) and chin gun (±22.5°) while hovering, strafing, or
                // engaging forward targets in flight!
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
