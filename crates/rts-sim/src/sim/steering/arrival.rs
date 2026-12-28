//! Whether a unit has arrived, and what it does once it has.

use super::contact::kind_of;
use super::{is_dug_in, is_on_field, Ctx, Steering};
use crate::pathfind::{FlowRequest, NavLayer};
use crate::types::*;

/// How long units try to get closer to a goal nearby.
const GIVE_UP_TICKS: u16 = 100;

impl Steering<'_> {
    /// How close to its goal the unit has to get, e.g. within weapon range of its target.
    pub(super) fn stop_radius(&self) -> f32 {
        let Ctx {
            i,
            units,
            buildings,
            fow,
            kind,
            front_order,
            ..
        } = self.ctx;
        let is_working = (units.flags[i] & UNIT_FLAG_WORKING) != 0;
        match front_order {
            Some(UnitOrder::FormationSlot { .. }) if self.ctx.is_intermediate => 1.6,
            Some(UnitOrder::FormationSlot { .. }) => 0.22,
            Some(UnitOrder::AttackEntity { target_id }) => match kind {
                UnitKind::Tank => {
                    let my_team = units.team[i];
                    let target_vis = units
                        .index_of(target_id)
                        .is_some_and(|ti| fow.is_unit_visible_to_team(units, ti, my_team))
                        || buildings.index_of(target_id).is_some_and(|bi| {
                            fow.is_live_visible(my_team, buildings.pos_x[bi], buildings.pos_z[bi])
                        });
                    if target_vis {
                        (self.ctx.vars.weapons.tank_cannon.range - 2.0).max(20.0)
                    } else {
                        (self.ctx.vars.units.tank.vision - 2.0).max(16.0)
                    }
                }
                UnitKind::Helicopter => (self.ctx.vars.weapons.heli_gun.range - 7.0).max(12.0),
                UnitKind::Infantry => {
                    let is_baz_target = buildings.index_of(target_id).is_some()
                        || units.index_of(target_id).is_some_and(|ti| {
                            matches!(
                                UnitKind::from_u8(units.kind[ti]),
                                Some(UnitKind::Tank | UnitKind::Helicopter)
                            )
                        });
                    if is_baz_target {
                        let my_team = units.team[i];
                        let target_vis = units
                            .index_of(target_id)
                            .is_some_and(|ti| fow.is_unit_visible_to_team(units, ti, my_team))
                            || buildings.index_of(target_id).is_some_and(|bi| {
                                fow.is_live_visible(
                                    my_team,
                                    buildings.pos_x[bi],
                                    buildings.pos_z[bi],
                                )
                            });
                        if target_vis {
                            (self.ctx.vars.weapons.bazooka.range - 3.5).max(16.0)
                        } else {
                            (self.ctx.vars.units.infantry.vision - 2.5).max(16.0)
                        }
                    } else {
                        (self.ctx.vars.weapons.rifle.range - 2.5).max(10.0)
                    }
                }
                UnitKind::Engineer => 2.5,
            },
            Some(UnitOrder::Build { kind: bkind, .. }) => {
                let (fx, fz) = bkind.footprint();
                // Clean standoff strictly outside the building AABB + clearance pushout zone
                (fx.max(fz) as f32) * 0.5 + kind.radius() + 1.95
            }
            Some(UnitOrder::RepairOrAssist { building_id }) => {
                let fp_max = buildings.index_of(building_id).map_or(4.0, |bi| {
                    buildings.footprint_x[bi].max(buildings.footprint_z[bi]) as f32
                });
                let base_standoff = fp_max * 0.5 + kind.radius() + 1.95;
                // Hysteresis: once actively channeling (`UNIT_FLAG_WORKING`) inside work reach,
                // stay completely stationary (`vel = 0`) instead of creeping into the building wall!
                if is_working {
                    (fp_max * 0.65 + 2.85).max(base_standoff + 0.65)
                } else {
                    base_standoff
                }
            }
            Some(UnitOrder::RepairUnit { .. }) => {
                // Clean non-vibrating standoff outside Tank separation radius (1.25 + 0.55 = 1.80, sep ~2.57);
                // matches work reach (3.9) once working so Engineer halts immediately on first repair tick!
                if is_working {
                    3.9
                } else {
                    3.0
                }
            }
            Some(UnitOrder::RepairAtBuilding { building_id }) => {
                // Approach Factory front door closely if slot is open; wait politely outside if another Tank is inside
                let slot_busy = buildings
                    .index_of(building_id)
                    .is_some_and(|bi| buildings.reloading_heli_id[bi] != 0);
                if slot_busy {
                    3.4
                } else {
                    1.8
                }
            }
            Some(UnitOrder::Garrison { .. }) => 3.5,
            // Just outside of the helicopter.
            Some(UnitOrder::Board { .. }) => 2.9,
            Some(UnitOrder::PickUp { .. } | UnitOrder::Unload { .. }) => 0.5,
            Some(UnitOrder::CollectScrap { .. }) => 2.5,
            Some(UnitOrder::HelipadReload { helipad_id }) => {
                let slot_busy = buildings.index_of(helipad_id).is_some_and(|bi| {
                    let slot = buildings.reloading_heli_id[bi];
                    slot != 0 && slot != units.ids[i]
                });
                if units.reload_progress[i] > 0.0 || slot_busy {
                    3.2
                } else {
                    1.6
                }
            }
            _ => 1.6,
        }
    }

    pub(super) fn is_at_goal(&self, stop_r: f32) -> bool {
        self.ctx.dist_sq <= stop_r * stop_r
    }

    /// Stands still, facing what the order is about.
    pub(super) fn hold_position(&mut self) {
        let cx = self.ctx;
        let facing = match cx.front_order {
            Some(UnitOrder::FormationSlot { facing_rad, .. }) => {
                if cx.is_intermediate {
                    self.reached_goal = true;
                    None
                } else {
                    // Done once it faces the right way, or is busy fighting.
                    let fights = matches!(cx.kind, UnitKind::Infantry | UnitKind::Tank)
                        && cx.units.no_target_ticks[cx.i] < 12;
                    self.reached_goal = fights || wrap_angle(facing_rad - self.hull).abs() < 0.08;
                    (!fights).then_some(facing_rad)
                }
            }
            Some(
                UnitOrder::Build { .. }
                | UnitOrder::RepairOrAssist { .. }
                | UnitOrder::RepairUnit { .. },
            ) if cx.dist_sq > 1e-4 => Some(cx.dz.atan2(cx.dx)),
            // Infantry has to face its target before it digs in.
            Some(UnitOrder::AttackEntity { .. })
                if cx.dist_sq > 1e-4 && cx.kind != UnitKind::Tank =>
            {
                Some(cx.dz.atan2(cx.dx))
            }
            _ => None,
        };
        if let Some(facing) = facing {
            self.hull = turn_toward(self.hull, facing, cx.stats.turn_rate * cx.dt);
        }
        self.reached_goal |= !cx.is_formation_slot;
        self.flags &= !UNIT_FLAG_MOVING;
    }

    /// Whether allies who arrived first are in the way, so that this is as close as the unit gets.
    pub(super) fn is_goal_taken(&self) -> bool {
        let cx = self.ctx;
        let units = cx.units;
        let near = if cx.kind == UnitKind::Tank { 7.5 } else { 5.0 };
        if !(cx.is_move_like || cx.is_formation_slot) || cx.dist > near {
            return false;
        }
        let mut touching = 0;
        let mut on_goal = false;
        let mut at_dug_in = false;
        cx.for_each_neighbour(self.pos_x, self.pos_z, near + 2.0, |j| {
            let flags = units.flags[j];
            if j == cx.i || !is_on_field(flags) || (flags & UNIT_FLAG_MOVING) != 0 {
                return;
            }
            let reach = cx.my_r + kind_of(units, j).radius();
            let (x, z) = (units.pos_x[j] - self.pos_x, units.pos_z[j] - self.pos_z);
            let from_goal = (units.pos_x[j] - cx.target_x).hypot(units.pos_z[j] - cx.target_z);
            let d = x.hypot(z);
            at_dug_in |= is_dug_in(flags) && units.team[j] == cx.my_team && d < reach * 1.2 + 1.0;
            on_goal |= from_goal < reach && d < reach * 1.75;
            let ahead = x * cx.goal_dir_x + z * cx.goal_dir_z > 0.5 * d;
            touching += u32::from(ahead && from_goal < near && d < reach * 1.75);
        });
        if at_dug_in && self.is_goal_enclosed() {
            return true;
        }
        // Units in a formation have a place of their own, so they wait for it.
        let circling = units.circling_ticks[cx.i];
        let is_blocked = units.stuck_ticks[cx.i] >= 10 || circling >= 20;
        (cx.is_move_like || cx.is_intermediate)
            && (on_goal || (is_blocked && touching > 0) || circling >= GIVE_UP_TICKS)
    }

    fn is_goal_enclosed(&self) -> bool {
        let cx = self.ctx;
        NavLayer::for_unit(cx.kind).is_some_and(|layer| {
            cx.flow_fields.is_enclosed(&FlowRequest {
                layer,
                team: cx.my_team,
                from: (self.pos_x, self.pos_z),
                goal: (cx.target_x, cx.target_z),
            })
        })
    }
}
