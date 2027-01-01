//! Carries out planned shots one after another.

use super::damage::{apply_unit_damage, damage_building};
use super::geometry::{ray_circle_2d, seg_building_hit_2d};
use super::ordnance::Struck;
use super::random::det_signed;
use super::Battlefield;
use crate::soa::{BuildingStore, ProjectileSpawn, ProjectileStore, UnitStore};
use crate::spatial::SpatialHash;
use crate::terrain::TerrainGrid;
use crate::types::{
    BuildingKind, FireBallisticEvent, KillCause, MechanicsCounters, ProjectileKind, ShotFxEvent,
    TerrainCell, UnitKind, WorldFxQueue, BLDG_FLAG_ALIVE, MAX_BUILDING_HALF_EXTENT, SIM_TICK_DT,
    UNIT_FLAG_ALIVE, UNIT_FLAG_LOW_AMMO, UNIT_FLAG_REVEALED, UNIT_FLAG_SHOOTING, UNIT_FLAG_STEALTH,
};
use crate::vars::GameVars;

/// Action emitted by parallel target acquisition for deterministic batched application.
#[derive(Debug, Clone, Copy)]
pub enum FireAction {
    SweptRay {
        shooter_idx: usize,
        origin: [f32; 3],
        end: [f32; 3],
        damage: f32,
        siege_mult: f32,
        kind: ProjectileKind,
        team: u8,
        owner: u8,
        hits_air: bool,
    },
    SpawnOrdnance {
        shooter_idx: usize,
        spawn: ProjectileSpawn,
        target_id: u32,
        consume_rocket: bool,
    },
}

/// Applies a batch of planned fire actions deterministically (swept-ray hits + ordnance spawn).
#[allow(clippy::too_many_arguments)]
pub fn execute_fire_actions(
    vars: &GameVars,
    tick: u32,
    actions: &[FireAction],
    units: &mut UnitStore,
    buildings: &mut BuildingStore,
    projectiles: &mut ProjectileStore,
    terrain: &TerrainGrid,
    spatial: &SpatialHash,
    fx: &mut WorldFxQueue,
    counters: &mut MechanicsCounters,
) {
    let mut field = Battlefield {
        vars,
        tick,
        units,
        buildings,
        terrain,
        spatial,
        fx,
        counters,
    };
    for &action in actions {
        let (FireAction::SweptRay { shooter_idx, .. }
        | FireAction::SpawnOrdnance { shooter_idx, .. }) = action;
        if shooter_idx >= field.units.len()
            || (field.units.flags[shooter_idx] & UNIT_FLAG_ALIVE) == 0
        {
            continue;
        }
        match action {
            FireAction::SweptRay {
                shooter_idx,
                origin,
                end,
                damage,
                siege_mult,
                kind,
                team,
                owner,
                hits_air,
            } => {
                start_small_arms_cooldown(vars, tick, field.units, shooter_idx);
                show_firing(vars, field.units, shooter_idx);
                field.fx.gunfire.push((shooter_idx, kind));
                let ray = Ray {
                    shooter_id: field.units.ids[shooter_idx],
                    kind,
                    team,
                    owner,
                    origin,
                    delta: [end[0] - origin[0], end[1] - origin[1], end[2] - origin[2]],
                    damage,
                    siege_mult,
                    hits_air,
                };
                let end = field.resolve_ray(&ray).unwrap_or(end);
                field.fx.shots.push(ShotFxEvent {
                    origin,
                    end,
                    kind,
                    team,
                });
            }
            FireAction::SpawnOrdnance {
                shooter_idx,
                spawn,
                target_id,
                consume_rocket,
            } => {
                let is_loaded = use_ordnance(
                    vars,
                    tick,
                    field.units,
                    shooter_idx,
                    consume_rocket,
                    field.counters,
                );
                if !is_loaded {
                    continue;
                }
                show_firing(vars, field.units, shooter_idx);
                field.fx.gunfire.push((shooter_idx, spawn.kind));
                field.fx.ballistics.push(launch_event(&spawn));
                projectiles.spawn_ordnance(spawn);
                if let Some(last) = projectiles.target_id.last_mut() {
                    *last = target_id;
                }
            }
        }
    }
}

fn launch_event(spawn: &ProjectileSpawn) -> FireBallisticEvent {
    FireBallisticEvent {
        origin: [spawn.x, spawn.y, spawn.z],
        velocity: [spawn.vx, spawn.vy, spawn.vz],
        kind: spawn.kind,
        team: spawn.team,
    }
}

/// Makes a cooldown a little longer or shorter, so that units which fire together drift apart.
fn vary_cooldown(vars: &GameVars, tick: u32, units: &UnitStore, i: usize, cooldown: f32) -> f32 {
    const SALT: u32 = 0x5EED_C001;
    let variation = vars.reaction.cooldown_variation;
    if variation <= 0.0 {
        return cooldown;
    }
    let varied = cooldown * (1.0 + variation * det_signed(units.ids[i], tick ^ SALT));
    // It ends at the tick after it has run out, which is half a tick late on average.
    (varied - SIM_TICK_DT * 0.5).max(0.0)
}

fn start_small_arms_cooldown(vars: &GameVars, tick: u32, units: &mut UnitStore, i: usize) {
    let cooldown = match UnitKind::from_u8(units.kind[i]) {
        Some(UnitKind::Helicopter) => vars.weapons.heli_gun.cooldown,
        _ => vars.weapons.rifle.cooldown,
    };
    units.weapon_cd[i] = vary_cooldown(vars, tick, units, i, cooldown);
}

/// Starts the cooldown and takes the round from the unit's stock. Returns `false` if it has none.
fn use_ordnance(
    vars: &GameVars,
    tick: u32,
    units: &mut UnitStore,
    i: usize,
    consume_rocket: bool,
    counters: &mut MechanicsCounters,
) -> bool {
    match UnitKind::from_u8(units.kind[i]).unwrap_or(UnitKind::Tank) {
        UnitKind::Tank => {
            let reload_sec = if units.ready_rack[i] > 0 {
                units.ready_rack[i] -= 1;
                vars.weapons.tank_cannon.cooldown
            } else {
                vars.weapons.tank_cannon.cooldown / vars.tank.empty_rack_reload_mult
            };
            units.ready_rack_refill_sec[i] = 0.0;
            let suppression = units.suppression[i].clamp(0.0, 1.0);
            let cooldown = reload_sec * (1.0 + vars.suppression.tank_reload_increase * suppression);
            units.weapon_cd[i] = vary_cooldown(vars, tick, units, i, cooldown);
        }
        UnitKind::Infantry => {
            units.secondary_cd[i] =
                vary_cooldown(vars, tick, units, i, vars.weapons.bazooka.cooldown);
        }
        UnitKind::Helicopter => {
            if consume_rocket {
                if units.rocket_count[i] == 0 {
                    return false;
                }
                units.rocket_count[i] -= 1;
                counters.heli_rockets_fired += 1;
                if units.rocket_count[i] == 0 {
                    units.flags[i] |= UNIT_FLAG_LOW_AMMO;
                }
            }
            units.secondary_cd[i] =
                vary_cooldown(vars, tick, units, i, vars.weapons.heli_rocket.cooldown);
        }
        UnitKind::Engineer => {}
    }
    true
}

/// Firing gives away hidden infantry for a while (DESIGN.md Section 5).
fn show_firing(vars: &GameVars, units: &mut UnitStore, i: usize) {
    units.flags[i] |= UNIT_FLAG_SHOOTING;
    if (units.flags[i] & UNIT_FLAG_STEALTH) != 0 {
        units.flags[i] |= UNIT_FLAG_REVEALED;
        units.reveal_timer[i] = vars.stealth.fire_reveal_time;
    }
}

/// A burst of small arms fire, which hits at once.
struct Ray {
    shooter_id: u32,
    kind: ProjectileKind,
    team: u8,
    owner: u8,
    origin: [f32; 3],
    delta: [f32; 3],
    damage: f32,
    siege_mult: f32,
    hits_air: bool,
}

impl Ray {
    /// The point at fraction `t` of the ray.
    fn at(&self, t: f32) -> [f32; 3] {
        [
            self.origin[0] + self.delta[0] * t,
            self.origin[1] + self.delta[1] * t,
            self.origin[2] + self.delta[2] * t,
        ]
    }

    /// `(min_x, max_x, min_z, max_z)`, grown by `pad`.
    fn bounds(&self, pad: f32) -> (f32, f32, f32, f32) {
        let [x0, _, z0] = self.origin;
        let [x1, _, z1] = self.at(1.0);
        (
            x0.min(x1) - pad,
            x0.max(x1) + pad,
            z0.min(z1) - pad,
            z0.max(z1) + pad,
        )
    }
}

impl Battlefield<'_> {
    /// Hits the first thing in the way, **friend or foe**, suppresses enemies along the way (even
    /// on misses!), and returns where the ray ends. `None` for a ray too short to go anywhere.
    fn resolve_ray(&mut self, ray: &Ray) -> Option<[f32; 3]> {
        let [dx, _, dz] = ray.delta;
        let len_sq = dx * dx + dz * dz;
        if len_sq < 1e-4 {
            return None;
        }
        let (t, struck) = self.find_ray_hit(ray, len_sq.sqrt());
        match struck {
            Some(Struck::Unit(ui)) => {
                self.report_unit_hit(
                    ui,
                    ray.team,
                    ray.shooter_id,
                    KillCause::from_projectile(ray.kind),
                );
                apply_unit_damage(self.vars, self.units, ui, ray.damage);
            }
            Some(Struck::Building(bi)) => {
                let kind = BuildingKind::from_u8(self.buildings.kind[bi])
                    .unwrap_or(BuildingKind::Barracks);
                if !kind.is_indestructible() {
                    self.report_building_hit(bi, ray.team);
                    let damage = ray.damage * ray.siege_mult;
                    damage_building(self.buildings, bi, damage, ray.team, ray.owner, self.fx);
                    self.shoot_garrison(bi, ray.damage, ray.kind, ray.team, ray.shooter_id);
                }
            }
            None => {}
        }

        let end = ray.at(t);
        self.suppress_along(
            [ray.origin[0], ray.origin[2]],
            [end[0], end[2]],
            ray.team,
            ray.hits_air,
            self.vars.suppression.bullet,
            self.vars.suppression.radius,
        );
        Some(end)
    }

    /// The fraction of the ray before it hits something, and what that is unless it is a cliff.
    fn find_ray_hit(&self, ray: &Ray, len: f32) -> (f32, Option<Struck>) {
        let (units, buildings) = (&*self.units, &*self.buildings);
        let [ox, _, oz] = ray.origin;
        let [dx, _, dz] = ray.delta;
        let mut best_t = 1.0_f32;
        let mut struck: Option<Struck> = None;

        if !ray.hits_air {
            let steps = (len * 0.5).ceil().clamp(2.0, 16.0) as u32;
            for s in 1..steps {
                let t = (s as f32) / (steps as f32);
                let [x, y, z] = ray.at(t);
                if self.terrain.cell_at_world(x, z) == TerrainCell::Cliff
                    && self.terrain.sample_height(x, z) > y + 0.6
                {
                    best_t = t;
                    break;
                }
            }

            let shooter_garrison_id = units
                .index_of(ray.shooter_id)
                .map_or(0, |ui| units.garrison_building_id[ui]);
            let (min_x, max_x, min_z, max_z) = ray.bounds(MAX_BUILDING_HALF_EXTENT);
            self.spatial
                .for_each_building_aabb(min_x, max_x, min_z, max_z, |bi| {
                    if buildings.ids[bi] == shooter_garrison_id
                        || (buildings.flags[bi] & BLDG_FLAG_ALIVE) == 0
                        || !BuildingKind::from_u8(buildings.kind[bi])
                            .is_some_and(BuildingKind::is_solid)
                    {
                        return;
                    }
                    if let Some(t) = seg_building_hit_2d(buildings, bi, 0.0, [ox, oz], [dx, dz]) {
                        if t > 0.02 && t < best_t {
                            best_t = t;
                            struck = Some(Struck::Building(bi));
                        }
                    }
                });
        }

        let check_unit = |ui: usize| {
            if units.ids[ui] == ray.shooter_id || (units.flags[ui] & UNIT_FLAG_ALIVE) == 0 {
                return;
            }
            let kind = UnitKind::from_u8(units.kind[ui]).unwrap_or(UnitKind::Infantry);
            let r = kind.radius() + 0.35;
            let (ux, uz) = (units.pos_x[ui], units.pos_z[ui]);
            if let Some(t) = ray_circle_2d(ox, oz, dx, dz, ux, uz, r) {
                if t > 0.02 && t < best_t {
                    best_t = t;
                    struck = Some(Struck::Unit(ui));
                }
            }
        };
        let (min_x, max_x, min_z, max_z) = ray.bounds(2.0);
        if ray.hits_air {
            self.spatial
                .for_each_air_unit_aabb(min_x, max_x, min_z, max_z, check_unit);
        } else {
            self.spatial
                .for_each_ground_unit_aabb(min_x, max_x, min_z, max_z, check_unit);
        }
        (best_t, struck)
    }
}
