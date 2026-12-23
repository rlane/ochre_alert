//! Carries out planned shots one after another.

use super::damage::{apply_unit_damage, damage_building};
use super::geometry::{ray_circle_2d, seg_building_hit_2d};
use super::ordnance::Struck;
use super::weapons::{BAZOOKA, HELI_GUN, HELI_ROCKET, RIFLE, SMALL_ARMS_SIEGE_MULT, TANK_CANNON};
use super::Battlefield;
use crate::soa::{BuildingStore, ProjectileSpawn, ProjectileStore, UnitStore};
use crate::spatial::SpatialHash;
use crate::terrain::TerrainGrid;
use crate::types::{
    BuildingKind, FireBallisticEvent, MechanicsCounters, ProjectileKind, ShotFxEvent, TerrainCell,
    UnitKind, WorldFxQueue, BLDG_FLAG_ALIVE, MAX_BUILDING_HALF_EXTENT, STEALTH_FIRE_REVEAL_SEC,
    SUPPRESSION_BULLET_AMOUNT, SUPPRESSION_RADIUS, SUPPRESSION_TANK_RELOAD_INCREASE_MAX,
    TANK_EMPTY_RACK_RELOAD_SPEED, UNIT_FLAG_ALIVE, UNIT_FLAG_GARRISONED, UNIT_FLAG_LOW_AMMO,
    UNIT_FLAG_REVEALED, UNIT_FLAG_SHOOTING, UNIT_FLAG_STEALTH,
};

/// Action emitted by parallel target acquisition for deterministic batched application.
#[derive(Debug, Clone, Copy)]
pub enum FireAction {
    SweptRay {
        shooter_idx: usize,
        origin: [f32; 3],
        end: [f32; 3],
        damage: f32,
        kind: ProjectileKind,
        team: u8,
        owner: u8,
        hits_air: bool,
    },
    SpawnOrdnance {
        shooter_idx: usize,
        spawn: ProjectileSpawn,
        consume_rocket: bool,
    },
}

/// Applies a batch of planned fire actions deterministically (swept-ray hits + ordnance spawn).
#[allow(clippy::too_many_arguments)]
pub fn execute_fire_actions(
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
                kind,
                team,
                owner,
                hits_air,
            } => {
                start_small_arms_cooldown(field.units, shooter_idx);
                show_firing(field.units, shooter_idx);
                let ray = Ray {
                    shooter_id: field.units.ids[shooter_idx],
                    team,
                    owner,
                    origin,
                    delta: [end[0] - origin[0], end[1] - origin[1], end[2] - origin[2]],
                    damage,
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
                consume_rocket,
            } => {
                let is_loaded =
                    use_ordnance(field.units, shooter_idx, consume_rocket, field.counters);
                if !is_loaded {
                    continue;
                }
                show_firing(field.units, shooter_idx);
                field.fx.ballistics.push(launch_event(&spawn));
                projectiles.spawn_ordnance(spawn);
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

fn start_small_arms_cooldown(units: &mut UnitStore, i: usize) {
    units.weapon_cd[i] = match UnitKind::from_u8(units.kind[i]) {
        Some(UnitKind::Helicopter) => HELI_GUN.cooldown_sec,
        _ => RIFLE.cooldown_sec,
    };
}

/// Starts the cooldown and takes the round from the unit's stock. Returns `false` if it has none.
fn use_ordnance(
    units: &mut UnitStore,
    i: usize,
    consume_rocket: bool,
    counters: &mut MechanicsCounters,
) -> bool {
    match UnitKind::from_u8(units.kind[i]).unwrap_or(UnitKind::Tank) {
        UnitKind::Tank => {
            let reload_sec = if units.ready_rack[i] > 0 {
                units.ready_rack[i] -= 1;
                TANK_CANNON.cooldown_sec
            } else {
                TANK_CANNON.cooldown_sec / TANK_EMPTY_RACK_RELOAD_SPEED
            };
            units.ready_rack_refill_sec[i] = 0.0;
            let suppression = units.suppression[i].clamp(0.0, 1.0);
            units.weapon_cd[i] =
                reload_sec * (1.0 + SUPPRESSION_TANK_RELOAD_INCREASE_MAX * suppression);
        }
        UnitKind::Infantry => units.secondary_cd[i] = BAZOOKA.cooldown_sec,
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
            units.secondary_cd[i] = HELI_ROCKET.cooldown_sec;
        }
        UnitKind::Engineer => {}
    }
    true
}

/// Firing gives away hidden infantry for a while (DESIGN.md Section 5).
fn show_firing(units: &mut UnitStore, i: usize) {
    units.flags[i] |= UNIT_FLAG_SHOOTING;
    if (units.flags[i] & (UNIT_FLAG_STEALTH | UNIT_FLAG_GARRISONED)) != 0 {
        units.flags[i] |= UNIT_FLAG_REVEALED;
        units.reveal_timer[i] = STEALTH_FIRE_REVEAL_SEC;
    }
}

/// A burst of small arms fire, which hits at once.
struct Ray {
    shooter_id: u32,
    team: u8,
    owner: u8,
    origin: [f32; 3],
    delta: [f32; 3],
    damage: f32,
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
                self.report_unit_hit(ui, ray.team, ray.shooter_id);
                apply_unit_damage(self.units, ui, ray.damage);
            }
            Some(Struck::Building(bi)) => {
                let kind = BuildingKind::from_u8(self.buildings.kind[bi])
                    .unwrap_or(BuildingKind::Barracks);
                if !kind.is_indestructible() {
                    self.report_building_hit(bi, ray.team);
                    let damage = ray.damage * SMALL_ARMS_SIEGE_MULT;
                    damage_building(self.buildings, bi, damage, ray.team, ray.owner, self.fx);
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
            SUPPRESSION_BULLET_AMOUNT,
            SUPPRESSION_RADIUS,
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

            let (min_x, max_x, min_z, max_z) = ray.bounds(MAX_BUILDING_HALF_EXTENT);
            self.spatial
                .for_each_building_aabb(min_x, max_x, min_z, max_z, |bi| {
                    if (buildings.flags[bi] & BLDG_FLAG_ALIVE) == 0 {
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
