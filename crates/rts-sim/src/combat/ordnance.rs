//! Shells and rockets in flight, and what happens when they go off.

use super::damage::{apply_ordnance_unit_damage, damage_building, tank_armor_zone};
use super::geometry::{longest_side, ray_circle_2d, seg_building_hit_2d, seg_circle_hit_2d};
use super::weapons::TANK_SHELL_GRAVITY;
use super::Battlefield;
use crate::fow::FowSystem;
use crate::soa::{BuildingStore, ProjectileStore, ScrapStore, UnitStore};
use crate::spatial::SpatialHash;
use crate::spotting::SpottingSystem;
use crate::terrain::TerrainGrid;
use crate::types::{
    BuildingKind, ImpactEvent, KillCause, MechanicsCounters, ProjectileKind, SmokeCloud, UnitKind,
    WorldFxQueue, BLDG_FLAG_ALIVE, BLDG_FLAG_RUINED, MAX_BUILDING_HALF_EXTENT, MAX_SMOKE_CLOUDS,
    NEUTRAL_ID, SCRAP_FLAG_ACTIVE, SIM_TICK_DT, UNIT_FLAG_ALIVE,
};
use crate::vars::{GameVars, SmokeVars};

/// What a shot hit directly.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Struck {
    Unit(usize),
    Building(usize),
}

impl ProjectileKind {
    /// How much a round pins enemies down, and how many tiles from where it goes off.
    fn suppression(self, vars: &GameVars) -> (f32, f32) {
        match self {
            Self::ArtilleryShell => (
                vars.artillery.suppression,
                vars.artillery.suppression_radius,
            ),
            Self::TankShell => (vars.suppression.tank_shell, vars.suppression.radius),
            Self::Bazooka | Self::HeliRocket => (vars.suppression.rocket, vars.suppression.radius),
            Self::RifleTracer | Self::HeliGunTracer | Self::SmokeShell => {
                (vars.suppression.bullet, vars.suppression.radius)
            }
        }
    }

    /// The share of the damage that a target takes at `ratio` of the splash radius, which loses
    /// `slope` from the center to the edge.
    fn splash_falloff(self, vars: &GameVars, ratio: f32, slope: f32) -> f32 {
        if self == Self::ArtilleryShell {
            // 100% at the center, down to 30% at the edge
            (1.0 - ratio * 0.70).max(0.30)
        } else {
            vars.weapons.splash.edge_mult * (1.0 - ratio * slope).max(0.25)
        }
    }

    /// Shells pass over infantry and engineers, and go off on the ground next to them.
    fn flies_over_foot(self) -> bool {
        matches!(self, Self::TankShell | Self::ArtilleryShell)
    }

    /// Whether it goes off near an enemy helicopter, without a direct hit.
    fn has_proximity_fuze(self) -> bool {
        matches!(self, Self::HeliRocket | Self::Bazooka)
    }

    /// Heavy explosives obliterate battlefield scrap piles (DESIGN.md Section 3).
    fn destroys_scrap(self) -> bool {
        matches!(
            self,
            Self::TankShell | Self::HeliRocket | Self::ArtilleryShell
        )
    }
}

/// One projectile, and the stretch it covers this tick.
struct Round {
    kind: ProjectileKind,
    team: u8,
    owner: u8,
    source_id: u32,
    target_id: u32,
    hits_air: bool,
    damage: f32,
    splash_radius: f32,
    siege_mult: f32,
    from: [f32; 3],
    to: [f32; 3],
    delta: [f32; 3],
    horiz_len: f32,
    vel_x: f32,
    vel_z: f32,
}

/// Steps all physical projectiles with swept-segment collision (`prev -> next`),
/// radial splash damage (full friendly fire!), and scrap obliteration.
/// Returns whether any smoke cloud appeared.
#[allow(clippy::too_many_arguments)]
pub fn step_ordnance_and_splash(
    vars: &GameVars,
    tick: u32,
    projectiles: &mut ProjectileStore,
    units: &mut UnitStore,
    buildings: &mut BuildingStore,
    scrap: &mut ScrapStore,
    terrain: &TerrainGrid,
    spatial: &SpatialHash,
    fow: &FowSystem,
    spotting: &mut SpottingSystem,
    fx: &mut WorldFxQueue,
    counters: &mut MechanicsCounters,
    smoke_clouds: &mut Vec<SmokeCloud>,
) -> bool {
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
    let max_x = terrain.width as f32 - 1.0;
    let max_z = terrain.height as f32 - 1.0;
    let mut spawned_smoke = false;

    let mut i = 0;
    while i < projectiles.len() {
        let round = advance_projectile(projectiles, i);
        let [x, _, z] = round.to;
        let out_of_bounds = x < 0.0 || x > max_x || z < 0.0 || z > max_z;
        let expired = projectiles.age_sec[i] >= projectiles.max_age_sec[i];

        let ground_hit = find_ground_hit(&round, terrain);
        let ground_y = ground_hit.map_or_else(
            || terrain.sample_height(x.clamp(0.0, max_x), z.clamp(0.0, max_z)),
            |hit| hit.ground_y,
        );
        let entity_hit = if round.is_live() {
            field.find_entity_hit(&round, ground_y)
        } else {
            None
        };

        if ground_hit.is_none() && entity_hit.is_none() && !expired && !out_of_bounds {
            if round.is_live() {
                field.suppress_flyby(&round, ground_y);
            }
            i += 1;
            continue;
        }

        if !out_of_bounds {
            let (t, struck) = match (entity_hit, ground_hit) {
                (Some((t, struck)), Some(ground)) if t <= ground.t => (t, Some(struck)),
                (_, Some(ground)) => (ground.t, None),
                (Some((t, struck)), None) => (t, Some(struck)),
                (None, None) => (1.0, None),
            };
            let at = [
                round.from[0] + round.delta[0] * t,
                (round.from[1] + round.delta[1] * t).max(ground_y),
                round.from[2] + round.delta[2] * t,
            ];
            if round.kind == ProjectileKind::SmokeShell {
                let at = [at[0].clamp(0.0, max_x), at[1], at[2].clamp(0.0, max_z)];
                add_smoke_cloud(&vars.smoke, smoke_clouds, at);
                field.show_impact(at, vars.smoke.cloud_radius, &round);
                spawned_smoke = true;
            } else if round.is_live() {
                field.detonate(&round, at, struck, scrap);
                spotting.on_ordnance_impact(
                    vars,
                    tick,
                    fow,
                    terrain,
                    field.units,
                    field.buildings,
                    smoke_clouds,
                    round.team,
                    round.source_id,
                    round.target_id,
                    round.kind,
                    at[0],
                    at[2],
                );
            }
        }
        projectiles.swap_remove(i);
    }
    spawned_smoke
}

/// Moves projectile `i` by one tick.
fn advance_projectile(projectiles: &mut ProjectileStore, i: usize) -> Round {
    let dt = SIM_TICK_DT;
    let kind = ProjectileKind::from_u8(projectiles.kind[i]);
    if kind == ProjectileKind::TankShell {
        projectiles.vel_y[i] -= TANK_SHELL_GRAVITY * dt;
    }
    let from = [
        projectiles.pos_x[i],
        projectiles.pos_y[i],
        projectiles.pos_z[i],
    ];
    let to = [
        from[0] + projectiles.vel_x[i] * dt,
        from[1] + projectiles.vel_y[i] * dt,
        from[2] + projectiles.vel_z[i] * dt,
    ];
    projectiles.prev_x[i] = from[0];
    projectiles.prev_y[i] = from[1];
    projectiles.prev_z[i] = from[2];
    projectiles.pos_x[i] = to[0];
    projectiles.pos_y[i] = to[1];
    projectiles.pos_z[i] = to[2];
    projectiles.age_sec[i] += dt;

    let delta = [to[0] - from[0], to[1] - from[1], to[2] - from[2]];
    Round {
        kind,
        team: projectiles.team[i],
        owner: projectiles.owner[i],
        source_id: projectiles.source_id[i],
        target_id: projectiles.target_id[i],
        hits_air: projectiles.hits_air[i] != 0,
        damage: projectiles.damage[i],
        splash_radius: projectiles.splash_radius[i].max(0.8),
        siege_mult: projectiles.siege_mult[i],
        from,
        to,
        delta,
        horiz_len: (delta[0] * delta[0] + delta[2] * delta[2]).sqrt(),
        vel_x: projectiles.vel_x[i],
        vel_z: projectiles.vel_z[i],
    }
}

#[derive(Clone, Copy)]
struct GroundHit {
    /// Fraction of the tick's stretch.
    t: f32,
    ground_y: f32,
}

/// Swept-segment terrain & bridge-deck impact check so fast shells (up to 4.4 tiles/tick)
/// never tunnel through bridge decks, seawalls, or ridge crests between tick endpoints!
fn find_ground_hit(round: &Round, terrain: &TerrainGrid) -> Option<GroundHit> {
    let max_x = terrain.width as f32 - 1.0;
    let max_z = terrain.height as f32 - 1.0;
    let ground_at = |t: f32| {
        let x = (round.from[0] + round.delta[0] * t).clamp(0.0, max_x);
        let z = (round.from[2] + round.delta[2] * t).clamp(0.0, max_z);
        terrain.sample_height(x, z)
    };

    let steps = (round.horiz_len / 0.35).ceil().clamp(1.0, 20.0) as u32;
    let mut prev_t = 0.0_f32;
    let mut prev_clear = round.from[1] - ground_at(0.0);
    for s in 1..=steps {
        let t = (s as f32) / (steps as f32);
        let clear = round.from[1] + round.delta[1] * t - ground_at(t);
        if clear <= 0.0 {
            let hit_t = if prev_clear <= 0.0 {
                prev_t
            } else if (prev_clear - clear) > 1e-5 {
                (prev_t + (t - prev_t) * (prev_clear / (prev_clear - clear))).clamp(0.0, 1.0)
            } else {
                t
            };
            return Some(GroundHit {
                t: hit_t,
                ground_y: ground_at(hit_t),
            });
        }
        prev_t = t;
        prev_clear = clear;
    }
    None
}

/// Adds a cloud, in place of the one closest to its end if there are too many.
fn add_smoke_cloud(vars: &SmokeVars, smoke_clouds: &mut Vec<SmokeCloud>, at: [f32; 3]) {
    if smoke_clouds.len() >= MAX_SMOKE_CLOUDS {
        let mut oldest_idx = 0usize;
        let mut min_rem = f32::INFINITY;
        for (ci, c) in smoke_clouds.iter().enumerate() {
            if c.remaining_sec < min_rem {
                min_rem = c.remaining_sec;
                oldest_idx = ci;
            }
        }
        smoke_clouds.remove(oldest_idx);
    }
    smoke_clouds.push(SmokeCloud {
        x: at[0],
        z: at[2],
        radius: vars.cloud_radius,
        remaining_sec: vars.cloud_time,
        max_duration_sec: vars.cloud_time,
    });
}

impl Round {
    /// Smoke canisters and tracers that are only for show do no damage and hit nothing.
    fn is_live(&self) -> bool {
        self.kind != ProjectileKind::SmokeShell && self.damage > 0.0
    }

    /// The direction that the hit on unit `ui` comes from, which decides the armor it meets.
    fn incoming_direction(
        &self,
        units: &UnitStore,
        ui: usize,
        at: [f32; 3],
        is_direct: bool,
    ) -> (f32, f32) {
        let dx = at[0] - units.pos_x[ui];
        let dz = at[2] - units.pos_z[ui];
        if is_direct || dx * dx + dz * dz <= 1e-4 {
            (-self.vel_x, -self.vel_z)
        } else {
            (dx, dz)
        }
    }
}

/// The nearest thing found so far along a round's stretch.
struct Nearest(Option<(f32, Struck)>);

impl Nearest {
    fn offer(&mut self, t: Option<f32>, struck: Struck) {
        if let Some(t) = t {
            if self.0.is_none_or(|(best, _)| t < best) {
                self.0 = Some((t, struck));
            }
        }
    }
}

impl Battlefield<'_> {
    /// The first unit or building in the way of the round, and the fraction of its stretch.
    fn find_entity_hit(&self, round: &Round, ground_y: f32) -> Option<(f32, Struck)> {
        let (units, buildings) = (&*self.units, &*self.buildings);
        let [ox, _, oz] = round.from;
        let [dx, _, dz] = round.delta;
        let mid_x = (ox + round.to[0]) * 0.5;
        let mid_z = (oz + round.to[2]) * 0.5;
        let query_r = round.horiz_len * 0.5 + 1.8;
        let can_hit = |ui: usize| {
            units.ids[ui] != round.source_id && (units.flags[ui] & UNIT_FLAG_ALIVE) != 0
        };
        let mut nearest = Nearest(None);

        if round.hits_air {
            let query_r = query_r.max(self.vars.helicopter.fuze_radius + 1.5);
            self.spatial.for_each_air_unit(mid_x, mid_z, query_r, |ui| {
                if !can_hit(ui) || (units.pos_y[ui] - round.to[1]).abs() > 2.2 {
                    return;
                }
                let is_enemy = units.team[ui] != round.team;
                let r = if is_enemy && round.kind.has_proximity_fuze() {
                    self.vars.helicopter.fuze_radius
                } else {
                    1.35
                };
                let (ux, uz) = (units.pos_x[ui], units.pos_z[ui]);
                let t = seg_circle_hit_2d(ox, oz, dx, dz, ux, uz, r);
                nearest.offer(t, Struck::Unit(ui));
            });
            return nearest.0;
        }

        // Artillery comes down steeply from 60 tiles up. These checks ignore height, so without
        // this limit it would go off above whatever it passes over.
        let is_below =
            |y: f32| round.kind != ProjectileKind::ArtilleryShell || round.to[1] <= ground_y + y;
        if is_below(2.0) {
            self.spatial
                .for_each_ground_unit(mid_x, mid_z, query_r, |ui| {
                    let kind = UnitKind::from_u8(units.kind[ui]).unwrap_or(UnitKind::Infantry);
                    let is_foot = matches!(kind, UnitKind::Infantry | UnitKind::Engineer);
                    if !can_hit(ui) || (is_foot && round.kind.flies_over_foot()) {
                        return;
                    }
                    let r = kind.radius() + 0.45;
                    let (ux, uz) = (units.pos_x[ui], units.pos_z[ui]);
                    let t = ray_circle_2d(ox, oz, dx, dz, ux, uz, r);
                    nearest.offer(t, Struck::Unit(ui));
                });
        }
        if is_below(3.0) {
            let source_garrison_id = units
                .index_of(round.source_id)
                .map_or(0, |ui| units.garrison_building_id[ui]);
            self.spatial.for_each_building(
                mid_x,
                mid_z,
                query_r + MAX_BUILDING_HALF_EXTENT,
                |bi| {
                    if buildings.ids[bi] != source_garrison_id
                        && (buildings.flags[bi] & BLDG_FLAG_ALIVE) != 0
                        && BuildingKind::from_u8(buildings.kind[bi])
                            .is_some_and(BuildingKind::is_solid)
                    {
                        let t = seg_building_hit_2d(buildings, bi, 0.12, [ox, oz], [dx, dz]);
                        nearest.offer(t, Struck::Building(bi));
                    }
                },
            );
        }
        nearest.0
    }

    /// Enemy rounds passing close by pin units down, except artillery that is still high up.
    fn suppress_flyby(&mut self, round: &Round, ground_y: f32) {
        if round.kind == ProjectileKind::ArtilleryShell && round.to[1] > ground_y + 12.0 {
            return;
        }
        let scale = (round.horiz_len / (self.vars.suppression.radius * 2.0)).clamp(0.10, 0.50);
        let (amount, _) = round.kind.suppression(self.vars);
        self.suppress_along(
            [round.from[0], round.from[2]],
            [round.to[0], round.to[2]],
            round.team,
            round.hits_air,
            amount * scale,
            self.vars.suppression.radius,
        );
    }

    /// Damages everything in the splash radius, **friend or foe**. What was struck directly takes
    /// full damage. For the rest it falls off with the distance from the hull or wall.
    fn detonate(
        &mut self,
        round: &Round,
        at: [f32; 3],
        struck: Option<Struck>,
        scrap: &mut ScrapStore,
    ) {
        self.splash_units(round, at, struck);
        if !round.hits_air {
            self.splash_buildings(round, at, struck);
            if round.kind.destroys_scrap() {
                self.splash_scrap(round, at, scrap);
            }
        }
        let (amount, radius) = round.kind.suppression(self.vars);
        let point = [at[0], at[2]];
        self.suppress_along(point, point, round.team, round.hits_air, amount, radius);
        self.show_impact(at, round.splash_radius, round);
    }

    fn splash_units(&mut self, round: &Round, at: [f32; 3], struck: Option<Struck>) {
        let spatial = self.spatial;
        let splash = round.splash_radius;
        let hit_unit = |ui: usize| {
            let is_direct = struck == Some(Struck::Unit(ui));
            let falloff = if is_direct {
                1.0
            } else {
                let units = &*self.units;
                let hull_r = UnitKind::from_u8(units.kind[ui]).map_or(0.5, |k| k.radius());
                let d = splash_distance(at, units.pos_x[ui], units.pos_z[ui], hull_r);
                if d > splash {
                    return;
                }
                round.kind.splash_falloff(self.vars, d / splash, 0.70)
            };
            self.report_unit_hit(
                ui,
                round.team,
                round.source_id,
                KillCause::from_projectile(round.kind),
            );
            let (dx, dz) = round.incoming_direction(self.units, ui, at, is_direct);
            let target_team = self.units.team[ui];
            let target_kind = self.units.kind[ui];
            let target_heading = self.units.hull_heading[ui];
            let target_x = self.units.pos_x[ui];
            let target_z = self.units.pos_z[ui];
            let damage = round.damage * falloff;
            let applied =
                apply_ordnance_unit_damage(self.vars, self.units, ui, damage, round.kind, dx, dz);
            if applied > 0.0 && round.team != target_team && target_team != NEUTRAL_ID {
                let tt = target_team as usize;
                if tt < 2
                    && target_kind == UnitKind::Tank as u8
                    && matches!(
                        round.kind,
                        ProjectileKind::TankShell
                            | ProjectileKind::Bazooka
                            | ProjectileKind::HeliRocket
                    )
                {
                    match tank_armor_zone(target_heading, dx, dz) {
                        Some(0) => {
                            self.counters.tank_hits_front[tt] += 1;
                            self.counters.tank_dmg_front[tt] += applied;
                        }
                        Some(1) => {
                            self.counters.tank_hits_side[tt] += 1;
                            self.counters.tank_dmg_side[tt] += applied;
                        }
                        Some(2) => {
                            self.counters.tank_hits_rear[tt] += 1;
                            self.counters.tank_dmg_rear[tt] += applied;
                        }
                        _ => {}
                    }
                }
                let at_team = round.team as usize;
                if at_team < 2 {
                    if let Some(si) = self.units.index_of(round.source_id) {
                        let sx = self.units.pos_x[si];
                        let sz = self.units.pos_z[si];
                        let shot_dist = (target_x - sx).hypot(target_z - sz);
                        let vision = UnitKind::from_u8(self.units.kind[si])
                            .map_or(30.0, |k| self.vars.unit(k).vision);
                        if shot_dist > vision + 1.0 {
                            self.counters.spotter_assisted_hits[at_team] += 1;
                            self.counters.spotter_assisted_dmg[at_team] += applied;
                        }
                    }
                }
            }
        };
        if round.hits_air {
            spatial.for_each_air_unit(at[0], at[2], splash + 1.5, hit_unit);
        } else {
            spatial.for_each_ground_unit(at[0], at[2], splash + 1.5, hit_unit);
        }
    }

    fn splash_buildings(&mut self, round: &Round, at: [f32; 3], struck: Option<Struck>) {
        let spatial = self.spatial;
        let splash = round.splash_radius;
        let search_r = splash + MAX_BUILDING_HALF_EXTENT.max(12.0);
        spatial.for_each_building(at[0], at[2], search_r, |bi| {
            let buildings = &*self.buildings;
            let kind = BuildingKind::from_u8(buildings.kind[bi]).unwrap_or(BuildingKind::Barracks);
            if (buildings.flags[bi] & BLDG_FLAG_ALIVE) == 0 || kind.is_indestructible() {
                return;
            }
            if kind.is_bridge() {
                // Intact bridges take deck-wide splash; ruined bridges only if partially reconstructed
                let is_ruined = (buildings.flags[bi] & BLDG_FLAG_RUINED) != 0;
                if is_ruined && buildings.hp[bi] <= 0.0 {
                    return;
                }
                let bridge_idx = buildings.look[bi] as usize;
                let Some(bridge) = self.terrain.bridges.get(bridge_idx) else {
                    return;
                };
                let d = bridge.distance_to_deck(at[0], at[2]);
                if d > splash {
                    return;
                }
                let falloff = if d <= 0.01 || struck == Some(Struck::Building(bi)) {
                    1.0
                } else {
                    round.kind.splash_falloff(self.vars, d / splash, 0.65)
                };
                self.report_building_hit(bi, round.team);
                let damage = round.damage * round.siege_mult * falloff;
                damage_building(self.buildings, bi, damage, round.team, round.owner, self.fx);
                return;
            }
            let falloff = if struck == Some(Struck::Building(bi)) {
                1.0
            } else {
                let wall_r = longest_side(buildings, bi) * 0.45;
                let d = splash_distance(at, buildings.pos_x[bi], buildings.pos_z[bi], wall_r);
                if d > splash {
                    return;
                }
                round.kind.splash_falloff(self.vars, d / splash, 0.65)
            };
            self.report_building_hit(bi, round.team);
            let damage = round.damage * round.siege_mult * falloff;
            damage_building(self.buildings, bi, damage, round.team, round.owner, self.fx);
            let blast = round.damage * falloff;
            self.blast_garrison(bi, blast, round.kind, round.team, round.source_id);
        });
    }

    fn splash_scrap(&mut self, round: &Round, at: [f32; 3], scrap: &mut ScrapStore) {
        let splash = round.splash_radius;
        self.spatial.for_each_scrap(at[0], at[2], splash, |si| {
            if (scrap.flags[si] & SCRAP_FLAG_ACTIVE) != 0
                && splash_distance(at, scrap.pos_x[si], scrap.pos_z[si], 0.0) <= splash * 0.85
            {
                scrap.flags[si] &= !SCRAP_FLAG_ACTIVE;
                self.counters.scrap_destroyed += 1;
            }
        });
    }

    fn show_impact(&mut self, at: [f32; 3], radius: f32, round: &Round) {
        self.fx.impacts.push(ImpactEvent {
            pos: at,
            radius,
            kind: round.kind,
            team: round.team,
            is_building_collapse: false,
            building_kind: 0,
            footprint: [0, 0],
        });
    }
}

/// Distance on the ground from a detonation to the edge of something of radius `r` at `(x, z)`.
fn splash_distance(at: [f32; 3], x: f32, z: f32, r: f32) -> f32 {
    (((x - at[0]).powi(2) + (z - at[2]).powi(2)).sqrt() - r).max(0.0)
}
