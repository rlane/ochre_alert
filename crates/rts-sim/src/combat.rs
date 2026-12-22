//! Two-tier ballistics (swept-ray small arms + multi-tick physical ordnance),
//! distance-based dispersion, full friendly fire, tank crush, and splash damage.

use crate::fow::FowSystem;
use crate::soa::{BuildingStore, ProjectileSpawn, ProjectileStore, ScrapStore, UnitStore};
use crate::spatial::SpatialHash;
use crate::terrain::TerrainGrid;
use crate::types::{
    is_pos_in_smoke, BuildingKind, FireBallisticEvent, ImpactEvent, MechanicsCounters, PlayerState,
    ProjectileKind, ShotFxEvent, SmokeCloud, TacticalAlertEvent, TerrainCell, UnitDeathEvent,
    UnitKind, UnitOrder, WorldFxQueue, ALERT_KIND_BUILDING_UNDER_ATTACK,
    ALERT_KIND_UNIT_UNDER_ATTACK, ARTILLERY_SUPPRESSION_AMOUNT, ARTILLERY_SUPPRESSION_RADIUS,
    ARTILLERY_VS_FORTIFIED_INF_MULT, BLDG_FLAG_ALIVE, COVER_DAMAGE_MULT, FORTIFY_DAMAGE_MULT,
    HELI_HOVER_ALTITUDE, MAX_SMOKE_CLOUDS, MIN_COVER_FORTIFY_DAMAGE_MULT, NEUTRAL_ID,
    PROJ_FLAG_IMPACTED, SCRAP_FLAG_ACTIVE, SIM_TICK_DT, SMOKE_CLOSE_VISION_RADIUS,
    SMOKE_CLOUD_DURATION_SEC, SMOKE_CLOUD_RADIUS, STEALTH_FIRE_REVEAL_SEC,
    SUPPRESSION_BULLET_AMOUNT, SUPPRESSION_FLAG_THRESHOLD, SUPPRESSION_HOLD_SEC,
    SUPPRESSION_RADIUS, SUPPRESSION_ROCKET_AMOUNT, SUPPRESSION_SPREAD_INCREASE_MAX,
    SUPPRESSION_TANK_RELOAD_INCREASE_MAX, SUPPRESSION_TANK_SHELL_AMOUNT, TANK_BASE_RELOAD_SEC,
    TANK_EMPTY_RACK_RELOAD_SPEED, UNIT_FLAG_ALIVE, UNIT_FLAG_DOCKED, UNIT_FLAG_FORTIFIED,
    UNIT_FLAG_FORTIFYING, UNIT_FLAG_GARRISONED, UNIT_FLAG_HOLD_FIRE, UNIT_FLAG_LOW_AMMO,
    UNIT_FLAG_MOVING, UNIT_FLAG_REVEALED, UNIT_FLAG_SHOOTING, UNIT_FLAG_STEALTH,
    UNIT_FLAG_SUPPRESSED,
};

/// Weapon range constants (tiles).
pub const INF_RIFLE_RANGE: f32 = 16.0;
pub const INF_BAZOOKA_RANGE: f32 = 28.0;
pub const INF_BAZOOKA_UNFORTIFIED_WAIT_SEC: f32 = 3.0;
pub const TANK_CANNON_RANGE: f32 = 54.0;
pub const TANK_SHELL_SPEED: f32 = 88.0;
pub const TANK_SHELL_GRAVITY: f32 = 18.0;
pub const HELI_GUN_RANGE: f32 = 17.0;
pub const HELI_ROCKET_RANGE: f32 = 21.0;

/// Returns `true` if building `bi` belongs to `team` OR is a neutral Civilian Building
/// currently garrisoned by at least one alive unit of `team`.
#[inline]
pub fn is_friendly_building(
    buildings: &BuildingStore,
    units: &UnitStore,
    bi: usize,
    team: u8,
) -> bool {
    if buildings.team[bi] == team {
        return true;
    }
    if buildings.team[bi] == NEUTRAL_ID && !buildings.garrison_units[bi].is_empty() {
        return buildings.garrison_units[bi].iter().any(|&uid| {
            units.index_of(uid).is_some_and(|ui| {
                (units.flags[ui] & UNIT_FLAG_ALIVE) != 0 && units.team[ui] == team
            })
        });
    }
    false
}

/// Additional anti-fortified resistance applied to Tank shells hitting fortified Infantry
/// on top of base `FORTIFY_DAMAGE_MULT` (`0.34 * 0.28 ~= 0.095x` raw tank shell damage).
pub const TANK_SHELL_VS_FORTIFIED_INF_MULT: f32 = 0.28;

/// Directional Tank armor damage multipliers relative to hull facing:
/// - Front (`|angle| <= 45°`): `0.65x` (strong front glacis)
/// - Sides (`45° < |angle| <= 135°`): `1.15x`
/// - Rear (`|angle| > 135°`): `1.65x` (vulnerable engine deck)
pub const TANK_ARMOR_FRONT_MULT: f32 = 0.65;
pub const TANK_ARMOR_SIDE_MULT: f32 = 1.15;
pub const TANK_ARMOR_REAR_MULT: f32 = 1.65;

/// Computes directional armor damage multiplier for an incoming hit vector `(incoming_dx, incoming_dz)`
/// pointing from target Tank center toward the projectile's incoming direction, relative to `hull_heading`.
#[inline]
pub fn tank_directional_armor_mult(hull_heading: f32, incoming_dx: f32, incoming_dz: f32) -> f32 {
    if incoming_dx * incoming_dx + incoming_dz * incoming_dz < 1e-6 {
        return 1.0;
    }
    let incoming_ang = incoming_dz.atan2(incoming_dx);
    let abs_ang = crate::types::wrap_angle(incoming_ang - hull_heading).abs();
    if abs_ang <= std::f32::consts::FRAC_PI_4 {
        TANK_ARMOR_FRONT_MULT
    } else if abs_ang <= 3.0 * std::f32::consts::FRAC_PI_4 {
        TANK_ARMOR_SIDE_MULT
    } else {
        TANK_ARMOR_REAR_MULT
    }
}

/// Explosive splash radii (tiles, toned down ~25% to curb excessive AoE while keeping direct hits strong).
pub const BAZOOKA_SPLASH_RADIUS: f32 = 1.35;
pub const TANK_SPLASH_RADIUS: f32 = 2.00;
pub const HELI_ROCKET_SPLASH_RADIUS: f32 = 2.05;

/// Proximity fuze radius (tiles) when a Helicopter air-to-air rocket passes near an enemy Helicopter.
pub const HELI_AIR_PROXIMITY_FUZE_RADIUS: f32 = 1.80;

/// Non-direct AoE splash damage multiplier (direct hits remain 1.0x).
pub const SPLASH_DAMAGE_MULT: f32 = 0.75;

/// Helicopter nose alignment firing cones (radians):
/// - Rockets require nose alignment within 5% (`<= ±9°` = `0.15707964 rad`).
/// - Chin gun requires nose alignment within 25% (`<= ±22.5°` = `0.3926991 rad`).
pub const HELI_ROCKET_MAX_AIM_RAD: f32 = 0.157_079_64;
pub const HELI_GUN_MAX_AIM_RAD: f32 = std::f32::consts::FRAC_PI_8;

/// Off-axis strafe/reverse speed multiplier for Helicopters based on cosine of angle
/// between movement direction and `hull_heading` (`1.0` forward, `0.55` sideways, `0.45` reverse).
#[inline]
pub fn helicopter_strafe_speed_mult(move_heading: f32, hull_heading: f32) -> f32 {
    let c = crate::types::wrap_angle(move_heading - hull_heading).cos();
    if c >= 0.0 {
        0.55 + 0.45 * c
    } else {
        0.55 + 0.10 * c
    }
}

/// Exact local Infantry weapon muzzle tip offset matching `web/src/renderer/geometries.ts`
/// (`+X` forward, `+Z` right, `+Y` up with Three.js `rotation.y = -hull_heading`).
pub const INF_MUZZLE_FWD: f32 = 0.94;
pub const INF_MUZZLE_RIGHT: f32 = 0.22;
pub const INF_MUZZLE_HEIGHT: f32 = 0.56;

/// Computes world-space Infantry rifle/bazooka muzzle tip position for a given heading `h`.
#[inline]
pub fn infantry_muzzle_world_pos(px: f32, py: f32, pz: f32, heading: f32) -> [f32; 3] {
    let ch = heading.cos();
    let sh = heading.sin();
    [
        px + ch * INF_MUZZLE_FWD - sh * INF_MUZZLE_RIGHT,
        py + INF_MUZZLE_HEIGHT,
        pz + sh * INF_MUZZLE_FWD + ch * INF_MUZZLE_RIGHT,
    ]
}

/// Distance-based angular spread formula from DESIGN.md Section 4:
/// `SpreadAngle(d) = theta_base + k * (d / r_max)^p + theta_move`.
#[inline]
pub fn spread_angle(
    distance: f32,
    max_range: f32,
    theta_base: f32,
    k: f32,
    p: f32,
    moving: bool,
    theta_move: f32,
) -> f32 {
    let ratio = (distance / max_range.max(1.0)).clamp(0.0, 1.0);
    theta_base + k * ratio.powf(p) + if moving { theta_move } else { 0.0 }
}

/// Deterministic symmetric pseudo-random float in `[-1.0, 1.0]`.
#[inline]
fn det_signed(seed_a: u32, seed_b: u32) -> f32 {
    let mut h = (seed_a as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
        ^ (seed_b as u64).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    h ^= h >> 30;
    h = h.wrapping_mul(0x94D0_49BB_1331_11EB);
    h ^= h >> 31;
    let u = ((h & 0xFFFF) as f32) / 32767.5;
    u - 1.0
}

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

/// Detailed output of per-unit combat target acquisition & fire planning.
#[derive(Debug, Clone, Copy)]
pub struct PlannedCombat {
    pub aim_angle: f32,
    pub action: Option<FireAction>,
    /// True when the unit has a valid in-range target with ready weapon cooldown,
    /// but held fire strictly due to `is_shot_safe_from_friendly_fire`.
    pub lof_blocked: bool,
}

/// Computes 1st-order ballistic velocity lead `(lead_angle, lead_dist, flight_t)` clamped to `max_lead` tiles.
#[inline]
#[allow(clippy::too_many_arguments)]
fn compute_ballistic_lead(
    px: f32,
    pz: f32,
    tx: f32,
    tz: f32,
    tvx: f32,
    tvz: f32,
    dist: f32,
    proj_speed: f32,
    max_lead: f32,
    min_flight_t: f32,
    max_flight_t: f32,
) -> (f32, f32, f32) {
    let est_t = (dist / proj_speed).clamp(min_flight_t, max_flight_t);
    let mut lx = tvx * est_t;
    let mut lz = tvz * est_t;
    let lead_sq = lx * lx + lz * lz;
    if lead_sq > max_lead * max_lead {
        let scale = max_lead / lead_sq.sqrt();
        lx *= scale;
        lz *= scale;
    }
    let ax = tx + lx;
    let az = tz + lz;
    let ldx = ax - px;
    let ldz = az - pz;
    let ldist = (ldx * ldx + ldz * ldz).sqrt().max(0.1);
    let flight_t = (ldist / proj_speed).clamp(min_flight_t, max_flight_t);
    (ldz.atan2(ldx), ldist, flight_t)
}

/// Detailed read-only target acquisition returning aim angle, optional fire action, and LOF-blocked status.
#[allow(clippy::too_many_arguments)]
pub fn acquire_and_plan_fire_detailed(
    i: usize,
    tick: u32,
    units: &UnitStore,
    buildings: &BuildingStore,
    spatial: &SpatialHash,
    fow: &FowSystem,
    terrain: Option<&TerrainGrid>,
    smoke_clouds: &[SmokeCloud],
    forced_target_id: u32,
) -> Option<PlannedCombat> {
    let flags = units.flags[i];
    if (flags & UNIT_FLAG_ALIVE) == 0 || (flags & UNIT_FLAG_DOCKED) != 0 {
        return None;
    }
    let kind = UnitKind::from_u8(units.kind[i])?;
    if kind == UnitKind::Engineer {
        return None;
    }
    // #10: Infantry cannot shoot (rifle or bazooka) while actively fortifying or unfortifying!
    if kind == UnitKind::Infantry && (flags & UNIT_FLAG_FORTIFYING) != 0 {
        return None;
    }

    let hold_fire = (flags & UNIT_FLAG_HOLD_FIRE) != 0;
    if hold_fire && forced_target_id == 0 {
        return None;
    }

    let my_team = units.team[i];
    let my_owner = units.owner[i];
    let my_id = units.ids[i];
    let px = units.pos_x[i];
    let py = units.pos_y[i];
    let pz = units.pos_z[i];
    let is_moving = (flags & UNIT_FLAG_MOVING) != 0;
    let is_fortified = (flags & UNIT_FLAG_FORTIFIED) != 0;
    let is_garrisoned = (flags & UNIT_FLAG_GARRISONED) != 0;
    let stationary_sec = units.stationary_sec.get(i).copied().unwrap_or(0.0);
    // Fortified or garrisoned Infantry fire Bazookas immediately (0.0s);
    // unfortified ground Infantry fire Bazookas once stationary for >= 3.0s.
    let can_use_bazooka = is_fortified
        || is_garrisoned
        || (!is_moving && stationary_sec >= INF_BAZOOKA_UNFORTIFIED_WAIT_SEC - 1e-3);
    let rockets = units.rocket_count[i];
    let supp = units
        .suppression
        .get(i)
        .copied()
        .unwrap_or(0.0)
        .clamp(0.0, 1.0);
    let supp_spread_mult = 1.0 + SUPPRESSION_SPREAD_INCREASE_MAX * supp;

    let max_range = match kind {
        UnitKind::Infantry => {
            if can_use_bazooka {
                INF_BAZOOKA_RANGE.max(INF_RIFLE_RANGE)
            } else {
                INF_RIFLE_RANGE
            }
        }
        UnitKind::Tank => TANK_CANNON_RANGE,
        UnitKind::Helicopter => {
            if rockets > 0 {
                HELI_ROCKET_RANGE
            } else {
                HELI_GUN_RANGE
            }
        }
        UnitKind::Engineer => return None,
    };

    // Target candidate: (score, tx, ty, tz, tvx, tvz, is_air, is_armor_or_bldg, is_explicit)
    type Candidate = (f32, f32, f32, f32, f32, f32, bool, bool, bool);
    // Deferred LOF candidate: collect all in-range enemies cheaply, sort by score ascending,
    // and evaluate `is_shot_safe_from_friendly_fire` lazily stopping at the very first safe target!
    // Eliminates O(N^2) LOF checks in 120-unit dense clusters (tick-101985 perf fix).
    #[derive(Clone, Copy)]
    struct RawCandidate {
        cand: Candidate,
        dist: f32,
        est_spread: f32,
        est_splash: f32,
        is_ray: bool,
    }
    let mut best_safe: Option<Candidate> = None;
    let mut best_unsafe: Option<Candidate> = None;
    let mut raw_candidates: Vec<RawCandidate> = Vec::with_capacity(16);

    let push_candidate = |raw_candidates: &mut Vec<RawCandidate>,
                          tx: f32,
                          ty: f32,
                          tz: f32,
                          tvx: f32,
                          tvz: f32,
                          is_air: bool,
                          is_armor_or_bldg: bool,
                          is_explicit: bool,
                          prio: f32| {
        let dx = tx - px;
        let dz = tz - pz;
        let d_sq = dx * dx + dz * dz;
        if d_sq > max_range * max_range || d_sq < 0.01 {
            return;
        }
        if kind == UnitKind::Tank && is_air {
            return;
        }
        if kind == UnitKind::Helicopter && is_air && rockets == 0 {
            return;
        }
        let heli_use_rockets = rockets > 0 && (is_air || is_armor_or_bldg || is_explicit);
        if kind == UnitKind::Helicopter
            && !heli_use_rockets
            && d_sq > HELI_GUN_RANGE * HELI_GUN_RANGE
        {
            return;
        }
        let inf_use_bazooka = kind == UnitKind::Infantry && (is_armor_or_bldg || is_air);
        if inf_use_bazooka && (!can_use_bazooka || d_sq > INF_BAZOOKA_RANGE * INF_BAZOOKA_RANGE) {
            return;
        }
        if kind == UnitKind::Infantry
            && !inf_use_bazooka
            && d_sq > INF_RIFLE_RANGE * INF_RIFLE_RANGE
        {
            return;
        }
        let score = d_sq / prio;
        let dist = d_sq.sqrt();
        let (est_spread, est_splash, is_ray) = match kind {
            UnitKind::Infantry => {
                if is_armor_or_bldg || is_air {
                    (
                        spread_angle(dist, INF_BAZOOKA_RANGE, 0.025, 0.09, 1.5, is_moving, 0.05)
                            * if is_fortified { 0.75 } else { 1.0 }
                            * supp_spread_mult,
                        BAZOOKA_SPLASH_RADIUS,
                        false,
                    )
                } else {
                    (
                        spread_angle(dist, INF_RIFLE_RANGE, 0.02, 0.08, 1.4, is_moving, 0.06)
                            * if is_fortified { 0.72 } else { 1.0 }
                            * supp_spread_mult,
                        0.0_f32,
                        true,
                    )
                }
            }
            UnitKind::Tank => (
                spread_angle(dist, TANK_CANNON_RANGE, 0.015, 0.10, 1.8, is_moving, 0.09)
                    * supp_spread_mult,
                TANK_SPLASH_RADIUS,
                false,
            ),
            UnitKind::Helicopter => {
                if heli_use_rockets {
                    (
                        spread_angle(dist, HELI_ROCKET_RANGE, 0.02, 0.07, 1.5, is_moving, 0.035)
                            * supp_spread_mult,
                        HELI_ROCKET_SPLASH_RADIUS,
                        false,
                    )
                } else {
                    (
                        spread_angle(dist, HELI_GUN_RANGE, 0.025, 0.08, 1.4, is_moving, 0.04)
                            * supp_spread_mult,
                        0.0_f32,
                        true,
                    )
                }
            }
            UnitKind::Engineer => return,
        };
        raw_candidates.push(RawCandidate {
            cand: (
                score,
                tx,
                ty,
                tz,
                tvx,
                tvz,
                is_air,
                is_armor_or_bldg,
                is_explicit,
            ),
            dist,
            est_spread,
            est_splash,
            is_ray,
        });
    };

    let eval_raw_batch = |raw_candidates: &mut Vec<RawCandidate>,
                          best_safe: &mut Option<Candidate>,
                          best_unsafe: &mut Option<Candidate>| {
        if raw_candidates.is_empty() {
            return;
        }
        raw_candidates.sort_unstable_by(|a, b| a.cand.0.total_cmp(&b.cand.0));
        // Cap LOF checks in massive blobs: after checking the top 14 closest/highest-priority
        // targets (all blocked by allies), hold fire cleanly instead of scanning 100+ distant ones.
        for rc in raw_candidates.iter().take(14) {
            if let Some(bs) = *best_safe {
                if rc.cand.0 >= bs.0 {
                    break;
                }
            }
            let safe = is_shot_safe_from_friendly_fire(
                i,
                my_team,
                kind,
                px,
                pz,
                rc.cand.1,
                rc.cand.3,
                rc.dist,
                rc.cand.6,
                rc.est_spread,
                rc.est_splash,
                rc.is_ray,
                units,
                buildings,
                spatial,
            );
            if safe {
                *best_safe = Some(rc.cand);
                break;
            } else if best_unsafe.is_none_or(|b| rc.cand.0 < b.0) {
                *best_unsafe = Some(rc.cand);
            }
        }
        raw_candidates.clear();
    };

    // Smoke visibility & engagement rule:
    // Whenever EITHER shooter OR target is inside an active smoke cloud, require
    // `dist(shooter, target) <= SMOKE_CLOSE_VISION_RADIUS` (3.5 tiles) so units in smoke
    // are only visible to and can only engage units very close to them.
    let has_smoke = !smoke_clouds.is_empty();
    let shooter_in_smoke = has_smoke && is_pos_in_smoke(smoke_clouds, px, pz);
    let smoke_close_r_sq = SMOKE_CLOSE_VISION_RADIUS * SMOKE_CLOSE_VISION_RADIUS;
    let unit_scan_range = if shooter_in_smoke {
        max_range.min(SMOKE_CLOSE_VISION_RADIUS)
    } else {
        max_range
    };

    let can_engage_unit = |ti: usize| -> bool {
        let tf = units.flags[ti];
        if (tf & UNIT_FLAG_ALIVE) == 0 || (tf & UNIT_FLAG_DOCKED) != 0 {
            return false;
        }
        if units.team[ti] == my_team {
            return false;
        }
        if has_smoke {
            let tx = units.pos_x[ti];
            let tz = units.pos_z[ti];
            let target_in_smoke = is_pos_in_smoke(smoke_clouds, tx, tz);
            if shooter_in_smoke || target_in_smoke {
                let dx = tx - px;
                let dz = tz - pz;
                if dx * dx + dz * dz > smoke_close_r_sq {
                    return false;
                }
                let stealthed = (tf & (UNIT_FLAG_STEALTH | UNIT_FLAG_GARRISONED)) != 0;
                return !(stealthed && (tf & UNIT_FLAG_REVEALED) == 0);
            }
        }
        fow.is_unit_visible_to_team(units, ti, my_team)
    };

    let can_engage_building = |bi: usize| -> bool {
        let bx = buildings.pos_x[bi];
        let bz = buildings.pos_z[bi];
        if has_smoke {
            let target_in_smoke = is_pos_in_smoke(smoke_clouds, bx, bz);
            if shooter_in_smoke || target_in_smoke {
                let dx = bx - px;
                let dz = bz - pz;
                let br = (buildings.footprint_x[bi].max(buildings.footprint_z[bi]) as f32) * 0.5;
                let edge_dist = (dx * dx + dz * dz).sqrt() - br;
                return edge_dist <= SMOKE_CLOSE_VISION_RADIUS;
            }
        }
        fow.is_live_visible(my_team, bx, bz)
    };

    // 1. Forced attack target if valid and visible
    if forced_target_id != 0 {
        if let Some(ti) = units.index_of(forced_target_id) {
            if can_engage_unit(ti) {
                let tk = UnitKind::from_u8(units.kind[ti]).unwrap_or(UnitKind::Infantry);
                push_candidate(
                    &mut raw_candidates,
                    units.pos_x[ti],
                    units.pos_y[ti] + if tk.is_air() { 0.0 } else { 0.5 },
                    units.pos_z[ti],
                    units.vel_x[ti],
                    units.vel_z[ti],
                    tk.is_air(),
                    tk == UnitKind::Tank,
                    true,
                    4.0,
                );
            }
        } else if let Some(bi) = buildings.index_of(forced_target_id) {
            let bkind = BuildingKind::from_u8(buildings.kind[bi]).unwrap_or(BuildingKind::Barracks);
            if !bkind.is_indestructible()
                && (buildings.flags[bi] & BLDG_FLAG_ALIVE) != 0
                && buildings.team[bi] != my_team
                && can_engage_building(bi)
            {
                push_candidate(
                    &mut raw_candidates,
                    buildings.pos_x[bi],
                    buildings.pos_y[bi] + 1.2,
                    buildings.pos_z[bi],
                    0.0,
                    0.0,
                    false,
                    true,
                    true,
                    3.0,
                );
            }
        }
        eval_raw_batch(&mut raw_candidates, &mut best_safe, &mut best_unsafe);
    }

    // 2. Scan nearby air units (fortified/garrisoned Infantry AA Bazookas; loaded Helicopters intercept air!)
    if !hold_fire
        && best_safe.is_none()
        && ((kind == UnitKind::Infantry && can_use_bazooka)
            || (kind == UnitKind::Helicopter && rockets > 0))
    {
        spatial.for_each_air_unit(px, pz, unit_scan_range, |ti| {
            if ti == i || !can_engage_unit(ti) {
                return;
            }
            let prio = if kind == UnitKind::Infantry { 2.4 } else { 1.8 };
            push_candidate(
                &mut raw_candidates,
                units.pos_x[ti],
                units.pos_y[ti],
                units.pos_z[ti],
                units.vel_x[ti],
                units.vel_z[ti],
                true,
                false,
                false,
                prio,
            );
        });
        eval_raw_batch(&mut raw_candidates, &mut best_safe, &mut best_unsafe);
    }

    // 3. Scan nearby ground units
    if !hold_fire && best_safe.is_none() {
        spatial.for_each_ground_unit(px, pz, unit_scan_range, |ti| {
            if ti == i || !can_engage_unit(ti) {
                return;
            }
            let tk = UnitKind::from_u8(units.kind[ti]).unwrap_or(UnitKind::Infantry);
            let is_tank = tk == UnitKind::Tank;
            let prio = match (kind, is_tank) {
                (UnitKind::Infantry, true) => 2.2,
                (UnitKind::Helicopter, true) => 2.5,
                (UnitKind::Tank, false) => 1.6,
                _ => 1.3,
            };
            push_candidate(
                &mut raw_candidates,
                units.pos_x[ti],
                units.pos_y[ti] + 0.5,
                units.pos_z[ti],
                units.vel_x[ti],
                units.vel_z[ti],
                false,
                is_tank,
                false,
                prio,
            );
        });
        eval_raw_batch(&mut raw_candidates, &mut best_safe, &mut best_unsafe);
    }

    // 4. Scan enemy buildings (and garrisoned enemy civilian buildings!)
    if !hold_fire && best_safe.is_none() && (kind != UnitKind::Infantry || can_use_bazooka) {
        let bldg_scan_range = if shooter_in_smoke {
            max_range.min(SMOKE_CLOSE_VISION_RADIUS + 3.0)
        } else {
            max_range
        };
        spatial.for_each_building(px, pz, bldg_scan_range, |bi| {
            if (buildings.flags[bi] & BLDG_FLAG_ALIVE) == 0 {
                return;
            }
            let bkind = BuildingKind::from_u8(buildings.kind[bi]).unwrap_or(BuildingKind::Barracks);
            if bkind.is_indestructible() {
                return;
            }
            let bt = buildings.team[bi];
            if bt == my_team {
                return;
            }
            // Only shoot neutral civilian buildings if an enemy infantry garrison is revealed inside
            if bt == NEUTRAL_ID {
                let has_revealed_enemy = buildings.garrison_units[bi].iter().any(|&uid| {
                    units.index_of(uid).is_some_and(|ui| {
                        units.team[ui] != my_team && (units.flags[ui] & UNIT_FLAG_REVEALED) != 0
                    })
                });
                if !has_revealed_enemy {
                    return;
                }
            }
            if !can_engage_building(bi) {
                return;
            }
            let prio = if kind == UnitKind::Tank { 1.4 } else { 0.85 };
            push_candidate(
                &mut raw_candidates,
                buildings.pos_x[bi],
                buildings.pos_y[bi] + 1.4,
                buildings.pos_z[bi],
                0.0,
                0.0,
                false,
                true,
                false,
                prio,
            );
        });
        eval_raw_batch(&mut raw_candidates, &mut best_safe, &mut best_unsafe);
    }

    // If only unsafe (ally-blocked) targets exist, keep tracking aim, strictly HOLD FIRE,
    // and report `lof_blocked = true` whenever the weapon cooldown is ready!
    let Some((_, tx, ty, tz, tvx, tvz, target_air, target_armor, target_explicit)) = best_safe
    else {
        let (_, utx, _, utz, _, _, u_air, u_armor, u_explicit) = best_unsafe?;
        let udx = utx - px;
        let udz = utz - pz;
        let u_dist = (udx * udx + udz * udz).sqrt().max(0.1);
        let aim_angle = udz.atan2(udx);
        let weapon_ready = match kind {
            UnitKind::Infantry => {
                if u_armor || u_air {
                    can_use_bazooka && u_dist <= INF_BAZOOKA_RANGE && units.secondary_cd[i] <= 0.0
                } else {
                    units.weapon_cd[i] <= 0.0
                }
            }
            UnitKind::Tank => units.weapon_cd[i] <= 0.0,
            UnitKind::Helicopter => {
                let rocket_ready = rockets > 0
                    && (u_air || u_armor || u_explicit)
                    && u_dist <= HELI_ROCKET_RANGE
                    && units.secondary_cd[i] <= 0.0;
                let gun_ready = !u_air && u_dist <= HELI_GUN_RANGE && units.weapon_cd[i] <= 0.0;
                rocket_ready || gun_ready
            }
            UnitKind::Engineer => false,
        };
        return Some(PlannedCombat {
            aim_angle,
            action: None,
            lof_blocked: weapon_ready,
        });
    };
    let dx = tx - px;
    let dz = tz - pz;
    let dist = (dx * dx + dz * dz).sqrt().max(0.1);
    let aim_angle = dz.atan2(dx);

    // Check cooldowns and fire appropriate weapon
    match kind {
        UnitKind::Infantry => {
            // Garrisoned Infantry fire from just outside their civilian building perimeter
            // so outgoing tracers/bazookas never self-collide with the garrisoned structure;
            // open-field Infantry fire directly from the exact rendered weapon muzzle tip
            // oriented along `aim_angle` (which `step_combat` writes to `hull_heading` this tick).
            let garrison_muzzle = if units.garrison_building_id[i] != 0 {
                buildings
                    .index_of(units.garrison_building_id[i])
                    .map(|bi| {
                        (buildings.footprint_x[bi].max(buildings.footprint_z[bi]) as f32) * 0.5
                            + 0.45
                    })
                    .unwrap_or(0.6)
            } else {
                0.0
            };
            let [mx, my, mz] = if garrison_muzzle > 0.0 {
                [
                    px + aim_angle.cos() * garrison_muzzle,
                    py + 1.2,
                    pz + aim_angle.sin() * garrison_muzzle,
                ]
            } else {
                infantry_muzzle_world_pos(px, py, pz, aim_angle)
            };
            let base_muzzle_yaw = if dist > 1.25 {
                (tz - mz).atan2(tx - mx)
            } else {
                aim_angle
            };

            if target_armor || target_air {
                // Fortified/garrisoned close-range Bazooka (exclusive anti-armor, anti-building,
                // AND anti-air weapon; fires immediately without stop-to-sight delay!).
                if !can_use_bazooka || dist > INF_BAZOOKA_RANGE || units.secondary_cd[i] > 0.0 {
                    return Some(PlannedCombat {
                        aim_angle,
                        action: None,
                        lof_blocked: false,
                    });
                }
                let eff_dist = ((tx - mx).powi(2) + (tz - mz).powi(2)).sqrt().max(0.5);
                let (speed, yaw, flight_t, max_age_sec) = if target_air {
                    // Crisp ground-to-air Bazooka lead + fast 34 tiles/s rocket + 1.8-tile proximity fuze
                    // Lifetime comfortably covers >= 34.0 tiles (at 28t: ~43 tiles max range).
                    let air_speed = 34.0;
                    let (lead_aim, lead_dist, ft) = compute_ballistic_lead(
                        mx, mz, tx, tz, tvx, tvz, eff_dist, air_speed, 10.0, 0.08, 1.6,
                    );
                    let sp =
                        spread_angle(lead_dist, INF_BAZOOKA_RANGE, 0.015, 0.055, 1.5, false, 0.0)
                            * if is_fortified { 0.75 } else { 1.0 }
                            * supp_spread_mult;
                    (
                        air_speed,
                        lead_aim + det_signed(my_id, tick) * sp,
                        ft,
                        ft + 0.45,
                    )
                } else {
                    let gnd_speed = 26.0;
                    let sp = spread_angle(dist, INF_BAZOOKA_RANGE, 0.025, 0.09, 1.5, false, 0.0)
                        * if is_fortified { 0.75 } else { 1.0 }
                        * supp_spread_mult;
                    let ft = (eff_dist / gnd_speed).clamp(0.08, 1.8);
                    (
                        gnd_speed,
                        base_muzzle_yaw + det_signed(my_id, tick) * sp,
                        ft,
                        ft + 0.45,
                    )
                };
                let vy = (ty - my) / flight_t;
                let action = FireAction::SpawnOrdnance {
                    shooter_idx: i,
                    consume_rocket: false,
                    spawn: ProjectileSpawn {
                        x: mx,
                        y: my,
                        z: mz,
                        vx: yaw.cos() * speed,
                        vy,
                        vz: yaw.sin() * speed,
                        kind: ProjectileKind::Bazooka,
                        team: my_team,
                        owner: my_owner,
                        source_id: my_id,
                        damage: 68.0,
                        splash_radius: BAZOOKA_SPLASH_RADIUS,
                        siege_mult: 0.7,
                        hits_air: target_air,
                        max_age_sec,
                    },
                };
                Some(PlannedCombat {
                    aim_angle,
                    action: Some(action),
                    lof_blocked: false,
                })
            } else {
                // Swept-ray Rifle (ground Infantry & Engineers only; never engages Helicopters!)
                if units.weapon_cd[i] > 0.0 {
                    return Some(PlannedCombat {
                        aim_angle,
                        action: None,
                        lof_blocked: false,
                    });
                }
                let sp = spread_angle(dist, INF_RIFLE_RANGE, 0.02, 0.08, 1.4, is_moving, 0.06)
                    * if is_fortified { 0.72 } else { 1.0 }
                    * supp_spread_mult;
                let yaw = base_muzzle_yaw + det_signed(my_id, tick) * sp;
                let ray_len = (dist + 3.0).clamp(1.5, INF_RIFLE_RANGE + 2.0);
                let end_y = ty + 0.2;
                let dmg = 13.0;
                let action = FireAction::SweptRay {
                    shooter_idx: i,
                    origin: [mx, my, mz],
                    end: [mx + yaw.cos() * ray_len, end_y, mz + yaw.sin() * ray_len],
                    damage: dmg,
                    kind: ProjectileKind::RifleTracer,
                    team: my_team,
                    owner: my_owner,
                    hits_air: false,
                };
                Some(PlannedCombat {
                    aim_angle,
                    action: Some(action),
                    lof_blocked: false,
                })
            }
        }
        UnitKind::Tank => {
            // 1st-order ballistic velocity lead for moving targets (clamped to 8 tiles) at 2x shell speed (88 tiles/s)
            // Flight time comfortably covers 54.0+ tiles (`54.0 / 88.0 = 0.614s`, up to `1.10s` with lead/lob).
            let speed = TANK_SHELL_SPEED;
            let (lead_aim, lead_dist, _) =
                compute_ballistic_lead(px, pz, tx, tz, tvx, tvz, dist, speed, 8.0, 0.04, 1.10);
            // Require turret roughly aligned with lead aim before firing cannon
            let turret_err = crate::types::wrap_angle(lead_aim - units.turret_heading[i]).abs();
            if units.weapon_cd[i] > 0.0 || turret_err > 0.35 {
                return Some(PlannedCombat {
                    aim_angle: lead_aim,
                    action: None,
                    lof_blocked: false,
                });
            }
            let sp = spread_angle(
                lead_dist,
                TANK_CANNON_RANGE,
                0.015,
                0.10,
                1.8,
                is_moving,
                0.09,
            ) * supp_spread_mult;
            let yaw = lead_aim + det_signed(my_id, tick) * sp;
            let muzzle_offset = 1.2_f32;
            let mx = px + yaw.cos() * muzzle_offset;
            let muzzle_y = py + 0.95;
            let mz = pz + yaw.sin() * muzzle_offset;
            let gravity = TANK_SHELL_GRAVITY;

            // Exact horizontal distance from muzzle tip to predicted target impact point
            let eff_dist = (lead_dist - muzzle_offset).max(0.5);
            let mut eff_flight_t = (eff_dist / speed).clamp(0.03, 1.10);

            // Tank shells fly overhead Infantry/Engineers without direct body collision and detonate
            // on ground impact (splash) or direct Tank/Building collision: aim vertical arc directly
            // onto the exact terrain/bridge-deck elevation at the predicted impact point for foot targets!
            let aim_ty = if target_armor {
                ty
            } else if let Some(terr) = terrain {
                let max_x = (terr.width as f32 - 1.0).max(0.0);
                let max_z = (terr.height as f32 - 1.0).max(0.0);
                let target_ground_y =
                    terr.sample_height(tx.clamp(0.0, max_x), tz.clamp(0.0, max_z));
                let impact_x = (mx + yaw.cos() * eff_dist).clamp(0.0, max_x);
                let impact_z = (mz + yaw.sin() * eff_dist).clamp(0.0, max_z);
                // If yaw spread shifts the predicted impact point off a bridge railing or cliff lip
                // over water/low ground, keep elevation at the target's deck height so the gunner
                // never pitches downward into the approach short of the target!
                terr.sample_height(impact_x, impact_z).max(target_ground_y)
            } else {
                (ty - 0.5).max(0.0)
            };

            // Check intermediate non-cliff terrain samples along the flight chord so gentle rolling
            // rises never prematurely intercept a Tank shell aimed at a visible target on a slope.
            // Steep cliffs remain genuine cover (excluded from lob clearance).
            if let Some(terr) = terrain {
                let max_x = (terr.width as f32 - 1.0).max(0.0);
                let max_z = (terr.height as f32 - 1.0).max(0.0);
                for u in [0.20_f32, 0.40, 0.60, 0.80] {
                    let sx = (mx + yaw.cos() * eff_dist * u).clamp(0.0, max_x);
                    let sz = (mz + yaw.sin() * eff_dist * u).clamp(0.0, max_z);
                    if terr.cell_at_world(sx, sz) == TerrainCell::Cliff {
                        continue;
                    }
                    let ground_y = terr.sample_height(sx, sz);
                    let chord_y = muzzle_y * (1.0 - u) + aim_ty * u;
                    let excess = (ground_y + 0.25) - chord_y;
                    if excess > 0.0 && excess <= 1.6 {
                        let req_t = (2.0 * excess / (gravity * u * (1.0 - u))).sqrt();
                        eff_flight_t = eff_flight_t.max(req_t.min(1.05));
                    }
                }
            }

            let horiz_speed = (eff_dist / eff_flight_t).min(speed);
            // Exact discrete semi-implicit Euler vertical launch velocity matching
            // `step_ordnance_and_splash` (`vel_y -= g * dt; pos_y += vel_y * dt`):
            // after time T = N*dt, y(T) = y0 + vy*T - 0.5*g*T*(T + dt).
            let vy =
                (aim_ty - muzzle_y) / eff_flight_t + 0.5 * gravity * (eff_flight_t + SIM_TICK_DT);
            let max_age_sec = if target_armor {
                eff_flight_t + 0.30
            } else {
                eff_flight_t + 0.15
            };
            let action = FireAction::SpawnOrdnance {
                shooter_idx: i,
                consume_rocket: false,
                spawn: ProjectileSpawn {
                    x: mx,
                    y: muzzle_y,
                    z: mz,
                    vx: yaw.cos() * horiz_speed,
                    vy,
                    vz: yaw.sin() * horiz_speed,
                    kind: ProjectileKind::TankShell,
                    team: my_team,
                    owner: my_owner,
                    source_id: my_id,
                    damage: 98.0,
                    splash_radius: TANK_SPLASH_RADIUS,
                    siege_mult: 1.45,
                    hits_air: false,
                    max_age_sec,
                },
            };
            Some(PlannedCombat {
                aim_angle: lead_aim,
                action: Some(action),
                lof_blocked: false,
            })
        }
        UnitKind::Helicopter => {
            // 1st-order ballistic velocity lead for air-to-air rockets (clamped to 10 tiles)
            let rocket_speed = 34.0;
            let (eff_aim, rocket_dist, rocket_flight_t) = if target_air {
                compute_ballistic_lead(
                    px,
                    pz,
                    tx,
                    tz,
                    tvx,
                    tvz,
                    dist,
                    rocket_speed,
                    10.0,
                    0.08,
                    1.0,
                )
            } else {
                (aim_angle, dist, (dist / rocket_speed).clamp(0.08, 1.0))
            };
            let nose_err = crate::types::wrap_angle(eff_aim - units.hull_heading[i]).abs();
            // Smart Rocket Discipline: auto-fire rockets ONLY at Tanks, Enemy Helicopters, and
            // Buildings (or any explicit player `AttackEntity` target); chin gun handles Infantry/Engineers.
            let allow_rockets = target_air || target_armor || target_explicit;
            if rockets > 0
                && allow_rockets
                && dist <= HELI_ROCKET_RANGE
                && units.secondary_cd[i] <= 0.0
                && nose_err <= HELI_ROCKET_MAX_AIM_RAD
            {
                let sp = spread_angle(
                    rocket_dist,
                    HELI_ROCKET_RANGE,
                    0.02,
                    0.07,
                    1.5,
                    is_moving,
                    0.035,
                ) * supp_spread_mult;
                let yaw = eff_aim + det_signed(my_id, tick) * sp;
                let muzzle_y = py - 0.3;
                let vy = (ty - muzzle_y) / rocket_flight_t;
                let action = FireAction::SpawnOrdnance {
                    shooter_idx: i,
                    consume_rocket: true,
                    spawn: ProjectileSpawn {
                        x: px + yaw.cos() * 1.0,
                        y: muzzle_y,
                        z: pz + yaw.sin() * 1.0,
                        vx: yaw.cos() * rocket_speed,
                        vy,
                        vz: yaw.sin() * rocket_speed,
                        kind: ProjectileKind::HeliRocket,
                        team: my_team,
                        owner: my_owner,
                        source_id: my_id,
                        damage: 90.0,
                        splash_radius: HELI_ROCKET_SPLASH_RADIUS,
                        siege_mult: 1.15,
                        hits_air: target_air,
                        max_age_sec: rocket_flight_t + 0.3,
                    },
                };
                return Some(PlannedCombat {
                    aim_angle: eff_aim,
                    action: Some(action),
                    lof_blocked: false,
                });
            }

            // Infinite ground-only chin gun (strictly requires nose alignment within 25% = ±22.5°)
            let gun_nose_err = crate::types::wrap_angle(aim_angle - units.hull_heading[i]).abs();
            if !target_air
                && dist <= HELI_GUN_RANGE
                && units.weapon_cd[i] <= 0.0
                && gun_nose_err <= HELI_GUN_MAX_AIM_RAD
            {
                let sp = spread_angle(dist, HELI_GUN_RANGE, 0.025, 0.08, 1.4, is_moving, 0.04)
                    * supp_spread_mult;
                let yaw = aim_angle + det_signed(my_id, tick) * sp;
                let ray_len = (dist + 2.5).min(HELI_GUN_RANGE + 1.5);
                let action = FireAction::SweptRay {
                    shooter_idx: i,
                    origin: [px + yaw.cos() * 0.8, py - 0.35, pz + yaw.sin() * 0.8],
                    end: [px + yaw.cos() * ray_len, ty, pz + yaw.sin() * ray_len],
                    damage: 15.0,
                    kind: ProjectileKind::HeliGunTracer,
                    team: my_team,
                    owner: my_owner,
                    hits_air: false,
                };
                return Some(PlannedCombat {
                    aim_angle,
                    action: Some(action),
                    lof_blocked: false,
                });
            }

            Some(PlannedCombat {
                aim_angle: eff_aim,
                action: None,
                lof_blocked: false,
            })
        }
        UnitKind::Engineer => None,
    }
}

/// Fast spatial-hash friendly-fire discipline check before firing a weapon:
/// - Rejects explosive shots if any friendly unit or building sits within `splash_radius + radius + 0.35`.
/// - Rejects shots if any friendly unit or building sits inside the altitude-aware firing corridor
///   between shooter and target (accounting for spread & overshoot).
#[allow(clippy::too_many_arguments)]
fn is_shot_safe_from_friendly_fire(
    shooter_idx: usize,
    my_team: u8,
    shooter_kind: UnitKind,
    px: f32,
    pz: f32,
    tx: f32,
    tz: f32,
    dist: f32,
    target_air: bool,
    spread: f32,
    splash_radius: f32,
    is_ray: bool,
    units: &UnitStore,
    buildings: &BuildingStore,
    spatial: &SpatialHash,
) -> bool {
    let mut safe = true;
    let shooter_garrison_bid = units.garrison_building_id[shooter_idx];

    // 1. Explosive splash danger zone around target impact point (including near-side hull/wall
    //    detonation point `[target - 1.6*u, target]` so shells detonating on an enemy Tank's front
    //    armor or Building front wall never splash a friendly unit hugging its front face!).
    let ux = (tx - px) / dist.max(0.01);
    let uz = (tz - pz) / dist.max(0.01);
    if splash_radius > 0.01 {
        let near_pull = if !target_air && dist > 3.5 {
            1.65_f32
        } else {
            0.0
        };
        let near_x = tx - ux * near_pull;
        let near_z = tz - uz * near_pull;
        let query_r = splash_radius + near_pull + 1.8;
        let check_ally_splash = |ai: usize, safe_flag: &mut bool| {
            if !*safe_flag || ai == shooter_idx || units.team[ai] != my_team {
                return;
            }
            let af = units.flags[ai];
            if (af & UNIT_FLAG_ALIVE) == 0 || (af & UNIT_FLAG_GARRISONED) != 0 {
                return;
            }
            let ak = UnitKind::from_u8(units.kind[ai]).unwrap_or(UnitKind::Infantry);
            let danger_r = splash_radius + ak.radius() + 0.35;
            let danger_sq = danger_r * danger_r;
            let ax = units.pos_x[ai];
            let az = units.pos_z[ai];
            let d_sq = (ax - tx).powi(2) + (az - tz).powi(2);
            if d_sq < danger_sq {
                *safe_flag = false;
                return;
            }
            if near_pull > 0.0 {
                let d_near_sq = (ax - near_x).powi(2) + (az - near_z).powi(2);
                if d_near_sq < danger_sq {
                    *safe_flag = false;
                }
            }
        };
        if target_air {
            spatial.for_each_air_unit(tx, tz, query_r, |ai| check_ally_splash(ai, &mut safe));
        } else {
            spatial.for_each_ground_unit(tx, tz, query_r, |ai| check_ally_splash(ai, &mut safe));
        }
        if !safe {
            return false;
        }
        if !target_air {
            let b_margin = splash_radius + 0.35;
            let b_margin_sq = b_margin * b_margin;
            spatial.for_each_building(tx, tz, splash_radius + 3.5, |bi| {
                if !safe
                    || (buildings.flags[bi] & BLDG_FLAG_ALIVE) == 0
                    || buildings.ids[bi] == shooter_garrison_bid
                    || !is_friendly_building(buildings, units, bi, my_team)
                {
                    return;
                }
                let hx = (buildings.footprint_x[bi] as f32) * 0.5;
                let hz = (buildings.footprint_z[bi] as f32) * 0.5;
                let dx = ((tx - buildings.pos_x[bi]).abs() - hx).max(0.0);
                let dz = ((tz - buildings.pos_z[bi]).abs() - hz).max(0.0);
                if dx * dx + dz * dz < b_margin_sq {
                    safe = false;
                }
            });
            if !safe {
                return false;
            }
        }
    }

    // 2. Altitude-aware line-of-fire corridor check (tight segment AABB avoids scanning
    //    unrelated cells at long Tank ranges up to 54 tiles!)
    let max_t = if is_ray { dist + 1.5 } else { dist + 0.4 };
    let end_x = px + ux * max_t;
    let end_z = pz + uz * max_t;
    let corridor_pad = (max_t * (spread * 0.75) + 1.8).min(8.0);
    let aabb_min_x = px.min(end_x) - corridor_pad;
    let aabb_max_x = px.max(end_x) + corridor_pad;
    let aabb_min_z = pz.min(end_z) - corridor_pad;
    let aabb_max_z = pz.max(end_z) + corridor_pad;

    let shooter_air = shooter_kind.is_air();
    if !shooter_air && !target_air {
        // Ground-to-ground: check ground allies and friendly (or friendly-garrisoned) buildings along corridor
        spatial.for_each_ground_unit_aabb(aabb_min_x, aabb_max_x, aabb_min_z, aabb_max_z, |ai| {
            if !safe || ai == shooter_idx || units.team[ai] != my_team {
                return;
            }
            let af = units.flags[ai];
            if (af & UNIT_FLAG_ALIVE) == 0 || (af & UNIT_FLAG_GARRISONED) != 0 {
                return;
            }
            let ak = UnitKind::from_u8(units.kind[ai]).unwrap_or(UnitKind::Infantry);
            // Tank shells fly overhead friendly Infantry & Engineers mid-flight without direct-hit collision;
            // splash safety near the impact point is already enforced above!
            if shooter_kind == UnitKind::Tank
                && matches!(ak, UnitKind::Infantry | UnitKind::Engineer)
            {
                return;
            }
            let rx = units.pos_x[ai] - px;
            let rz = units.pos_z[ai] - pz;
            let t = rx * ux + rz * uz;
            if t <= 0.35 || t >= max_t {
                return;
            }
            let perp_x = rx - ux * t;
            let perp_z = rz - uz * t;
            let corridor = ak.radius() + t * (spread * 0.75) + 0.28;
            if perp_x * perp_x + perp_z * perp_z < corridor * corridor {
                safe = false;
            }
        });
        if !safe {
            return false;
        }
        if dist > 0.85 {
            let seg_len = (dist - 0.8).max(0.1);
            let seg_ox = px + ux * 0.4;
            let seg_oz = pz + uz * 0.4;
            let b_pad = corridor_pad + 3.0;
            spatial.for_each_building_aabb(
                px.min(tx) - b_pad,
                px.max(tx) + b_pad,
                pz.min(tz) - b_pad,
                pz.max(tz) + b_pad,
                |bi| {
                    if !safe
                        || (buildings.flags[bi] & BLDG_FLAG_ALIVE) == 0
                        || buildings.ids[bi] == shooter_garrison_bid
                        || !is_friendly_building(buildings, units, bi, my_team)
                    {
                        return;
                    }
                    let rx = buildings.pos_x[bi] - px;
                    let rz = buildings.pos_z[bi] - pz;
                    let t = (rx * ux + rz * uz).clamp(0.4, dist);
                    let spread_pad = (t * spread * 0.80).clamp(0.0, 1.5);
                    let pad = 0.45 + spread_pad;
                    let hx = (buildings.footprint_x[bi] as f32) * 0.5 + pad;
                    let hz = (buildings.footprint_z[bi] as f32) * 0.5 + pad;
                    if seg_aabb_hit_2d(
                        seg_ox,
                        seg_oz,
                        ux * seg_len,
                        uz * seg_len,
                        buildings.pos_x[bi] - hx,
                        buildings.pos_x[bi] + hx,
                        buildings.pos_z[bi] - hz,
                        buildings.pos_z[bi] + hz,
                    )
                    .is_some()
                    {
                        safe = false;
                    }
                },
            );
        }
    } else if !shooter_air && target_air {
        // Ground-to-air: ray climbs quickly above ground allies; reject only close muzzle blockers
        let muzzle_max_t = (dist * 0.30).min(3.5);
        spatial.for_each_ground_unit(px + ux * 1.8, pz + uz * 1.8, muzzle_max_t + 1.2, |ai| {
            if !safe || ai == shooter_idx || units.team[ai] != my_team {
                return;
            }
            let af = units.flags[ai];
            if (af & UNIT_FLAG_ALIVE) == 0 || (af & UNIT_FLAG_GARRISONED) != 0 {
                return;
            }
            let rx = units.pos_x[ai] - px;
            let rz = units.pos_z[ai] - pz;
            let t = rx * ux + rz * uz;
            if t <= 0.35 || t >= muzzle_max_t {
                return;
            }
            let perp_x = rx - ux * t;
            let perp_z = rz - uz * t;
            let ak = UnitKind::from_u8(units.kind[ai]).unwrap_or(UnitKind::Infantry);
            let corridor = ak.radius() + 0.25;
            if perp_x * perp_x + perp_z * perp_z < corridor * corridor {
                safe = false;
            }
        });
    } else if shooter_air && target_air {
        // Air-to-air: check friendly Helicopters in the corridor
        spatial.for_each_air_unit_aabb(aabb_min_x, aabb_max_x, aabb_min_z, aabb_max_z, |ai| {
            if !safe || ai == shooter_idx || units.team[ai] != my_team {
                return;
            }
            let af = units.flags[ai];
            if (af & UNIT_FLAG_ALIVE) == 0 {
                return;
            }
            let rx = units.pos_x[ai] - px;
            let rz = units.pos_z[ai] - pz;
            let t = rx * ux + rz * uz;
            if t <= 0.5 || t >= max_t {
                return;
            }
            let perp_x = rx - ux * t;
            let perp_z = rz - uz * t;
            let ak = UnitKind::from_u8(units.kind[ai]).unwrap_or(UnitKind::Helicopter);
            let corridor = ak.radius() + 0.45;
            if perp_x * perp_x + perp_z * perp_z < corridor * corridor {
                safe = false;
            }
        });
    } else {
        // Air-to-ground: check ground allies near the diving terminal zone (splash already checked above)
        let dive_min_t = (dist - 3.5).max(0.5);
        spatial.for_each_ground_unit(tx, tz, 4.5, |ai| {
            if !safe || ai == shooter_idx || units.team[ai] != my_team {
                return;
            }
            let af = units.flags[ai];
            if (af & UNIT_FLAG_ALIVE) == 0 || (af & UNIT_FLAG_GARRISONED) != 0 {
                return;
            }
            let rx = units.pos_x[ai] - px;
            let rz = units.pos_z[ai] - pz;
            let t = rx * ux + rz * uz;
            if t <= dive_min_t || t >= max_t {
                return;
            }
            let perp_x = rx - ux * t;
            let perp_z = rz - uz * t;
            let ak = UnitKind::from_u8(units.kind[ai]).unwrap_or(UnitKind::Infantry);
            let corridor = ak.radius() + 0.35;
            if perp_x * perp_x + perp_z * perp_z < corridor * corridor {
                safe = false;
            }
        });
    }

    safe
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
    for &action in actions {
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
                if shooter_idx >= units.len() || (units.flags[shooter_idx] & UNIT_FLAG_ALIVE) == 0 {
                    continue;
                }
                let shooter_id = units.ids[shooter_idx];
                let uk = UnitKind::from_u8(units.kind[shooter_idx]).unwrap_or(UnitKind::Infantry);
                units.weapon_cd[shooter_idx] = match uk {
                    UnitKind::Infantry => 0.45,
                    UnitKind::Helicopter => 0.35,
                    _ => 0.5,
                };
                units.flags[shooter_idx] |= UNIT_FLAG_SHOOTING;
                // Firing reveals stealthed infantry for 2.5 s (DESIGN.md Section 5)
                if (units.flags[shooter_idx] & (UNIT_FLAG_STEALTH | UNIT_FLAG_GARRISONED)) != 0 {
                    units.flags[shooter_idx] |= UNIT_FLAG_REVEALED;
                    units.reveal_timer[shooter_idx] = STEALTH_FIRE_REVEAL_SEC;
                }

                let final_end = resolve_swept_ray_hit(
                    shooter_id, team, owner, origin, end, damage, hits_air, units, buildings,
                    terrain, spatial, fx, counters,
                );
                fx.shots.push(ShotFxEvent {
                    origin,
                    end: final_end,
                    kind,
                    team,
                });
            }
            FireAction::SpawnOrdnance {
                shooter_idx,
                spawn,
                consume_rocket,
            } => {
                if shooter_idx >= units.len() || (units.flags[shooter_idx] & UNIT_FLAG_ALIVE) == 0 {
                    continue;
                }
                let uk = UnitKind::from_u8(units.kind[shooter_idx]).unwrap_or(UnitKind::Tank);
                match uk {
                    UnitKind::Tank => {
                        let base_cd = if units.ready_rack[shooter_idx] > 0 {
                            units.ready_rack[shooter_idx] -= 1;
                            TANK_BASE_RELOAD_SEC
                        } else {
                            TANK_BASE_RELOAD_SEC / TANK_EMPTY_RACK_RELOAD_SPEED
                        };
                        units.ready_rack_refill_sec[shooter_idx] = 0.0;
                        let supp = units.suppression[shooter_idx].clamp(0.0, 1.0);
                        units.weapon_cd[shooter_idx] =
                            base_cd * (1.0 + SUPPRESSION_TANK_RELOAD_INCREASE_MAX * supp);
                    }
                    UnitKind::Infantry => units.secondary_cd[shooter_idx] = 2.2,
                    UnitKind::Helicopter => {
                        if consume_rocket {
                            if units.rocket_count[shooter_idx] == 0 {
                                continue;
                            }
                            units.rocket_count[shooter_idx] -= 1;
                            counters.heli_rockets_fired += 1;
                            if units.rocket_count[shooter_idx] == 0 {
                                units.flags[shooter_idx] |= UNIT_FLAG_LOW_AMMO;
                            }
                        }
                        units.secondary_cd[shooter_idx] = 1.05;
                    }
                    UnitKind::Engineer => {}
                }
                units.flags[shooter_idx] |= UNIT_FLAG_SHOOTING;
                if (units.flags[shooter_idx] & (UNIT_FLAG_STEALTH | UNIT_FLAG_GARRISONED)) != 0 {
                    units.flags[shooter_idx] |= UNIT_FLAG_REVEALED;
                    units.reveal_timer[shooter_idx] = STEALTH_FIRE_REVEAL_SEC;
                }

                fx.ballistics.push(FireBallisticEvent {
                    origin: [spawn.x, spawn.y, spawn.z],
                    velocity: [spawn.vx, spawn.vy, spawn.vz],
                    kind: spawn.kind,
                    team: spawn.team,
                });
                projectiles.spawn_ordnance(spawn);
            }
        }
    }
}

/// Physical swept line-segment raycast with terrain/building/unit obstruction and **full friendly fire**.
#[allow(clippy::too_many_arguments)]
fn resolve_swept_ray_hit(
    shooter_id: u32,
    shooter_team: u8,
    shooter_owner: u8,
    origin: [f32; 3],
    end: [f32; 3],
    damage: f32,
    hits_air: bool,
    units: &mut UnitStore,
    buildings: &mut BuildingStore,
    terrain: &TerrainGrid,
    spatial: &SpatialHash,
    fx: &mut WorldFxQueue,
    counters: &mut MechanicsCounters,
) -> [f32; 3] {
    let dx = end[0] - origin[0];
    let dy = end[1] - origin[1];
    let dz = end[2] - origin[2];
    let len_sq = dx * dx + dz * dz;
    if len_sq < 1e-4 {
        return end;
    }

    let mut best_t = 1.0_f32;
    let mut hit_unit: Option<usize> = None;
    let mut hit_bldg: Option<usize> = None;

    // 1. Terrain cliff obstruction along ray (for ground rays)
    if !hits_air {
        let steps = (len_sq.sqrt() * 0.5).ceil().clamp(2.0, 16.0) as u32;
        for s in 1..steps {
            let t = (s as f32) / (steps as f32);
            let sx = origin[0] + dx * t;
            let sy = origin[1] + dy * t;
            let sz = origin[2] + dz * t;
            if terrain.cell_at_world(sx, sz) == TerrainCell::Cliff
                && terrain.sample_height(sx, sz) > sy + 0.6
            {
                best_t = t;
                break;
            }
        }
    }

    let min_rx = origin[0].min(end[0]);
    let max_rx = origin[0].max(end[0]);
    let min_rz = origin[2].min(end[2]);
    let max_rz = origin[2].max(end[2]);

    // 2. Building obstruction (ground rays) — exact footprint AABB
    if !hits_air {
        spatial.for_each_building_aabb(
            min_rx - 3.5,
            max_rx + 3.5,
            min_rz - 3.5,
            max_rz + 3.5,
            |bi| {
                if (buildings.flags[bi] & BLDG_FLAG_ALIVE) == 0 {
                    return;
                }
                let hx = (buildings.footprint_x[bi] as f32) * 0.5;
                let hz = (buildings.footprint_z[bi] as f32) * 0.5;
                if let Some(t) = seg_aabb_hit_2d(
                    origin[0],
                    origin[2],
                    dx,
                    dz,
                    buildings.pos_x[bi] - hx,
                    buildings.pos_x[bi] + hx,
                    buildings.pos_z[bi] - hz,
                    buildings.pos_z[bi] + hz,
                ) {
                    if t > 0.02 && t < best_t {
                        best_t = t;
                        hit_bldg = Some(bi);
                        hit_unit = None;
                    }
                }
            },
        );
    }

    // 3. Unit hit check (checks BOTH friendly and enemy -> full friendly fire!)
    let mut check_unit = |ui: usize| {
        if units.ids[ui] == shooter_id || (units.flags[ui] & UNIT_FLAG_ALIVE) == 0 {
            return;
        }
        let uk = UnitKind::from_u8(units.kind[ui]).unwrap_or(UnitKind::Infantry);
        let r = uk.radius() + 0.35;
        if let Some(t) = ray_circle_2d(
            origin[0],
            origin[2],
            dx,
            dz,
            units.pos_x[ui],
            units.pos_z[ui],
            r,
        ) {
            if t > 0.02 && t < best_t {
                best_t = t;
                hit_unit = Some(ui);
                hit_bldg = None;
            }
        }
    };

    if hits_air {
        spatial.for_each_air_unit_aabb(
            min_rx - 2.0,
            max_rx + 2.0,
            min_rz - 2.0,
            max_rz + 2.0,
            &mut check_unit,
        );
    } else {
        spatial.for_each_ground_unit_aabb(
            min_rx - 2.0,
            max_rx + 2.0,
            min_rz - 2.0,
            max_rz + 2.0,
            &mut check_unit,
        );
    }

    if let Some(ui) = hit_unit {
        if units.team[ui] == shooter_team {
            counters.friendly_fire_hits += 1;
        } else if units.team[ui] != NEUTRAL_ID {
            fx.alerts.push(TacticalAlertEvent {
                pos: [units.pos_x[ui], units.pos_y[ui], units.pos_z[ui]],
                alert_kind: ALERT_KIND_UNIT_UNDER_ATTACK,
                team: units.team[ui],
                player_id: units.owner[ui],
            });
        }
        apply_unit_damage(units, ui, damage);
    } else if let Some(bi) = hit_bldg {
        let bkind = BuildingKind::from_u8(buildings.kind[bi]).unwrap_or(BuildingKind::Barracks);
        if !bkind.is_indestructible() {
            if is_friendly_building(buildings, units, bi, shooter_team) {
                counters.friendly_fire_hits += 1;
            } else if buildings.team[bi] != NEUTRAL_ID {
                fx.alerts.push(TacticalAlertEvent {
                    pos: [
                        buildings.pos_x[bi],
                        buildings.pos_y[bi],
                        buildings.pos_z[bi],
                    ],
                    alert_kind: ALERT_KIND_BUILDING_UNDER_ATTACK,
                    team: buildings.team[bi],
                    player_id: buildings.owner[bi],
                });
            }
            damage_building(buildings, bi, damage * 0.5, shooter_team, shooter_owner, fx);
        }
    }

    let final_end = [
        origin[0] + dx * best_t,
        origin[1] + dy * best_t,
        origin[2] + dz * best_t,
    ];

    // Apply proximity-weighted bullet/tracer suppression along the actual ray segment (even on misses!)
    apply_suppression_segment(
        origin[0],
        origin[2],
        final_end[0],
        final_end[2],
        shooter_team,
        hits_air,
        SUPPRESSION_BULLET_AMOUNT,
        units,
        buildings,
        spatial,
    );

    final_end
}

/// Steps all physical projectiles with swept-segment collision (`prev -> next`),
/// radial splash damage (full friendly fire!), and scrap obliteration.
#[allow(clippy::too_many_arguments)]
pub fn step_ordnance_and_splash(
    projectiles: &mut ProjectileStore,
    units: &mut UnitStore,
    buildings: &mut BuildingStore,
    scrap: &mut ScrapStore,
    terrain: &TerrainGrid,
    spatial: &SpatialHash,
    fx: &mut WorldFxQueue,
    counters: &mut MechanicsCounters,
    smoke_clouds: &mut Vec<SmokeCloud>,
) -> bool {
    let dt = SIM_TICK_DT;
    let max_x = terrain.width as f32 - 1.0;
    let max_z = terrain.height as f32 - 1.0;
    let mut spawned_smoke = false;

    let mut i = 0;
    while i < projectiles.len() {
        let px0 = projectiles.pos_x[i];
        let py0 = projectiles.pos_y[i];
        let pz0 = projectiles.pos_z[i];
        projectiles.prev_x[i] = px0;
        projectiles.prev_y[i] = py0;
        projectiles.prev_z[i] = pz0;

        let pkind = ProjectileKind::from_u8(projectiles.kind[i]);
        if pkind == ProjectileKind::TankShell {
            projectiles.vel_y[i] -= TANK_SHELL_GRAVITY * dt;
        }

        let px1 = px0 + projectiles.vel_x[i] * dt;
        let py1 = py0 + projectiles.vel_y[i] * dt;
        let pz1 = pz0 + projectiles.vel_z[i] * dt;
        projectiles.pos_x[i] = px1;
        projectiles.pos_y[i] = py1;
        projectiles.pos_z[i] = pz1;
        projectiles.age_sec[i] += dt;

        let seg_dx = px1 - px0;
        let seg_dy = py1 - py0;
        let seg_dz = pz1 - pz0;
        let seg_horiz_len = (seg_dx * seg_dx + seg_dz * seg_dz).sqrt();

        let out_of_bounds = px1 < 0.0 || px1 > max_x || pz1 < 0.0 || pz1 > max_z;
        let expired = projectiles.age_sec[i] >= projectiles.max_age_sec[i];

        // Swept-segment terrain & bridge-deck impact check so fast shells (up to 4.4 tiles/tick)
        // never tunnel through bridge decks, seawalls, or ridge crests between tick endpoints!
        let mut ground_hit: Option<(f32, f32)> = None;
        {
            let steps = (seg_horiz_len / 0.35).ceil().clamp(1.0, 20.0) as u32;
            let mut prev_t = 0.0_f32;
            let mut prev_gy = terrain.sample_height(px0.clamp(0.0, max_x), pz0.clamp(0.0, max_z));
            let mut prev_clear = py0 - prev_gy;
            for s in 1..=steps {
                let st = (s as f32) / (steps as f32);
                let sx = (px0 + seg_dx * st).clamp(0.0, max_x);
                let sy = py0 + seg_dy * st;
                let sz = (pz0 + seg_dz * st).clamp(0.0, max_z);
                let gy = terrain.sample_height(sx, sz);
                let clear = sy - gy;
                if clear <= 0.0 {
                    let gt = if prev_clear <= 0.0 {
                        prev_t
                    } else if (prev_clear - clear) > 1e-5 {
                        (prev_t + (st - prev_t) * (prev_clear / (prev_clear - clear)))
                            .clamp(0.0, 1.0)
                    } else {
                        st
                    };
                    let gx = (px0 + seg_dx * gt).clamp(0.0, max_x);
                    let gz = (pz0 + seg_dz * gt).clamp(0.0, max_z);
                    let impact_gy = terrain.sample_height(gx, gz);
                    ground_hit = Some((gt, impact_gy));
                    break;
                }
                prev_t = st;
                prev_gy = gy;
                prev_clear = clear;
            }
        }
        let hit_ground = ground_hit.is_some();
        let ground_t = ground_hit.map(|(gt, _)| gt);
        let ground_y = ground_hit
            .map(|(_, gy)| gy)
            .unwrap_or_else(|| terrain.sample_height(px1.clamp(0.0, max_x), pz1.clamp(0.0, max_z)));

        // Smoke Barrage canisters: 0 damage, 0 suppression, no craters/fireballs;
        // on ground impact spawn a SmokeCloud (cap 64, evict oldest) + SmokeShell ImpactExplosion FX.
        if pkind == ProjectileKind::SmokeShell {
            if hit_ground || expired || out_of_bounds {
                if !out_of_bounds {
                    let t = ground_t.unwrap_or(1.0);
                    let ix = (px0 + seg_dx * t).clamp(0.0, max_x);
                    let iy = (py0 + seg_dy * t).max(ground_y);
                    let iz = (pz0 + seg_dz * t).clamp(0.0, max_z);
                    let team = projectiles.team[i];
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
                        x: ix,
                        z: iz,
                        radius: SMOKE_CLOUD_RADIUS,
                        remaining_sec: SMOKE_CLOUD_DURATION_SEC,
                        max_duration_sec: SMOKE_CLOUD_DURATION_SEC,
                    });
                    spawned_smoke = true;
                    fx.impacts.push(ImpactEvent {
                        pos: [ix, iy, iz],
                        radius: SMOKE_CLOUD_RADIUS,
                        kind: ProjectileKind::SmokeShell,
                        team,
                        is_building_collapse: false,
                        building_kind: 0,
                        footprint: [0, 0],
                    });
                }
                projectiles.swap_remove(i);
            } else {
                i += 1;
            }
            continue;
        }

        // Purely visual Phase 0 tracer (damage == 0)
        let dmg = projectiles.damage[i];
        if dmg <= 0.0 {
            if out_of_bounds || expired || hit_ground {
                projectiles.swap_remove(i);
            } else {
                i += 1;
            }
            continue;
        }

        let mid_x = (px0 + px1) * 0.5;
        let mid_z = (pz0 + pz1) * 0.5;
        let seg_r = seg_horiz_len * 0.5 + 1.8;
        let source_id = projectiles.source_id[i];
        let hits_air = projectiles.hits_air[i] != 0;

        let mut hit_t: Option<f32> = None;
        let mut hit_unit_idx: Option<usize> = None;
        let mut hit_bldg_idx: Option<usize> = None;

        // Swept segment vs air or ground units
        if hits_air {
            let proj_team = projectiles.team[i];
            let air_query_r = seg_r.max(HELI_AIR_PROXIMITY_FUZE_RADIUS + 1.5);
            spatial.for_each_air_unit(mid_x, mid_z, air_query_r, |ui| {
                if units.ids[ui] == source_id || (units.flags[ui] & UNIT_FLAG_ALIVE) == 0 {
                    return;
                }
                if (units.pos_y[ui] - py1).abs() > 2.2 {
                    return;
                }
                // 1.8-tile proximity fuze when a Heli rocket or AA Bazooka passes near an enemy Helicopter
                let hit_r = if matches!(pkind, ProjectileKind::HeliRocket | ProjectileKind::Bazooka)
                    && units.team[ui] != proj_team
                {
                    HELI_AIR_PROXIMITY_FUZE_RADIUS
                } else {
                    1.35
                };
                if let Some(t) = seg_circle_hit_2d(
                    px0,
                    pz0,
                    seg_dx,
                    seg_dz,
                    units.pos_x[ui],
                    units.pos_z[ui],
                    hit_r,
                ) {
                    if hit_t.is_none_or(|cur| t < cur) {
                        hit_t = Some(t);
                        hit_unit_idx = Some(ui);
                    }
                }
            });
        } else {
            // Artillery shells descend steeply from y = +62 tiles: skip high-altitude 2D ground
            // collision so they never detonate mid-air above units/buildings on their approach!
            let low_enough_unit = pkind != ProjectileKind::ArtilleryShell || py1 <= ground_y + 2.0;
            let low_enough_bldg = pkind != ProjectileKind::ArtilleryShell || py1 <= ground_y + 3.0;
            if low_enough_unit {
                spatial.for_each_ground_unit(mid_x, mid_z, seg_r, |ui| {
                    if units.ids[ui] == source_id || (units.flags[ui] & UNIT_FLAG_ALIVE) == 0 {
                        return;
                    }
                    let uk = UnitKind::from_u8(units.kind[ui]).unwrap_or(UnitKind::Infantry);
                    // Tank & Artillery shells skip direct body collision with Infantry & Engineers mid-flight
                    if matches!(
                        pkind,
                        ProjectileKind::TankShell | ProjectileKind::ArtilleryShell
                    ) && matches!(uk, UnitKind::Infantry | UnitKind::Engineer)
                    {
                        return;
                    }
                    let r = uk.radius() + 0.45;
                    if let Some(t) = ray_circle_2d(
                        px0,
                        pz0,
                        seg_dx,
                        seg_dz,
                        units.pos_x[ui],
                        units.pos_z[ui],
                        r,
                    ) {
                        if hit_t.is_none_or(|cur| t < cur) {
                            hit_t = Some(t);
                            hit_unit_idx = Some(ui);
                        }
                    }
                });
            }
            if low_enough_bldg {
                // #5: Exact 2D segment-vs-AABB building collision (expanded spatial query for 5x5 footprints)
                // so Tank shells & explosive ordnance NEVER pass through walls, corners, or interiors of ANY building!
                spatial.for_each_building(mid_x, mid_z, seg_r + 4.0, |bi| {
                    if (buildings.flags[bi] & BLDG_FLAG_ALIVE) == 0 {
                        return;
                    }
                    let hx = (buildings.footprint_x[bi] as f32) * 0.5 + 0.12;
                    let hz = (buildings.footprint_z[bi] as f32) * 0.5 + 0.12;
                    if let Some(t) = seg_aabb_hit_2d(
                        px0,
                        pz0,
                        seg_dx,
                        seg_dz,
                        buildings.pos_x[bi] - hx,
                        buildings.pos_x[bi] + hx,
                        buildings.pos_z[bi] - hz,
                        buildings.pos_z[bi] + hz,
                    ) {
                        if hit_t.is_none_or(|cur| t < cur) {
                            hit_t = Some(t);
                            hit_unit_idx = None;
                            hit_bldg_idx = Some(bi);
                        }
                    }
                });
            }
        }

        if hit_t.is_some() || hit_ground || expired || out_of_bounds {
            if !out_of_bounds {
                let t = match (hit_t, ground_t) {
                    (Some(ht), Some(gt)) => {
                        if gt < ht {
                            hit_unit_idx = None;
                            hit_bldg_idx = None;
                            gt
                        } else {
                            ht
                        }
                    }
                    (Some(ht), None) => ht,
                    (None, Some(gt)) => gt,
                    (None, None) => 1.0,
                };
                let ix = px0 + seg_dx * t;
                let iy = (py0 + seg_dy * t).max(ground_y);
                let iz = pz0 + seg_dz * t;
                let splash = projectiles.splash_radius[i].max(0.8);
                let siege_mult = projectiles.siege_mult[i];
                let team = projectiles.team[i];
                let owner = projectiles.owner[i];

                projectiles.flags[i] |= PROJ_FLAG_IMPACTED;

                // Radial splash damage with FULL FRIENDLY FIRE (direct hits deal 100% damage;
                // splash falloff is measured from target hull surface, matching building splash).
                if hits_air {
                    spatial.for_each_air_unit(ix, iz, splash + 1.5, |ui| {
                        let falloff = if hit_unit_idx == Some(ui) {
                            1.0
                        } else {
                            let ur = UnitKind::from_u8(units.kind[ui]).map_or(0.5, |k| k.radius());
                            let d = (((units.pos_x[ui] - ix).powi(2)
                                + (units.pos_z[ui] - iz).powi(2))
                            .sqrt()
                                - ur)
                                .max(0.0);
                            if d > splash {
                                return;
                            }
                            SPLASH_DAMAGE_MULT * (1.0 - (d / splash) * 0.70).max(0.25)
                        };
                        if units.team[ui] == team && units.ids[ui] != source_id {
                            counters.friendly_fire_hits += 1;
                        } else if units.team[ui] != team && units.team[ui] != NEUTRAL_ID {
                            fx.alerts.push(TacticalAlertEvent {
                                pos: [units.pos_x[ui], units.pos_y[ui], units.pos_z[ui]],
                                alert_kind: ALERT_KIND_UNIT_UNDER_ATTACK,
                                team: units.team[ui],
                                player_id: units.owner[ui],
                            });
                        }
                        // #18 (anti-fortified Tank shell resistance) & #19 (directional Tank armor)
                        let (inc_dx, inc_dz) = if hit_unit_idx == Some(ui) {
                            (-projectiles.vel_x[i], -projectiles.vel_z[i])
                        } else {
                            let sx = ix - units.pos_x[ui];
                            let sz = iz - units.pos_z[ui];
                            if sx * sx + sz * sz > 1e-4 {
                                (sx, sz)
                            } else {
                                (-projectiles.vel_x[i], -projectiles.vel_z[i])
                            }
                        };
                        apply_ordnance_unit_damage(units, ui, dmg * falloff, pkind, inc_dx, inc_dz);
                    });
                } else {
                    spatial.for_each_ground_unit(ix, iz, splash + 1.5, |ui| {
                        let falloff = if hit_unit_idx == Some(ui) {
                            1.0
                        } else {
                            let ur = UnitKind::from_u8(units.kind[ui]).map_or(0.5, |k| k.radius());
                            let d = (((units.pos_x[ui] - ix).powi(2)
                                + (units.pos_z[ui] - iz).powi(2))
                            .sqrt()
                                - ur)
                                .max(0.0);
                            if d > splash {
                                return;
                            }
                            if pkind == ProjectileKind::ArtilleryShell {
                                // Artillery: 100% core damage falling off linearly to 30% at 5.5-tile edge
                                (1.0 - (d / splash) * 0.70).max(0.30)
                            } else {
                                SPLASH_DAMAGE_MULT * (1.0 - (d / splash) * 0.70).max(0.25)
                            }
                        };
                        if units.team[ui] == team && units.ids[ui] != source_id {
                            counters.friendly_fire_hits += 1;
                        } else if units.team[ui] != team && units.team[ui] != NEUTRAL_ID {
                            fx.alerts.push(TacticalAlertEvent {
                                pos: [units.pos_x[ui], units.pos_y[ui], units.pos_z[ui]],
                                alert_kind: ALERT_KIND_UNIT_UNDER_ATTACK,
                                team: units.team[ui],
                                player_id: units.owner[ui],
                            });
                        }
                        // #18 (anti-fortified Tank shell resistance) & #19 (directional Tank armor)
                        let (inc_dx, inc_dz) = if hit_unit_idx == Some(ui) {
                            (-projectiles.vel_x[i], -projectiles.vel_z[i])
                        } else {
                            let sx = ix - units.pos_x[ui];
                            let sz = iz - units.pos_z[ui];
                            if sx * sx + sz * sz > 1e-4 {
                                (sx, sz)
                            } else {
                                (-projectiles.vel_x[i], -projectiles.vel_z[i])
                            }
                        };
                        apply_ordnance_unit_damage(units, ui, dmg * falloff, pkind, inc_dx, inc_dz);
                    });

                    spatial.for_each_building(ix, iz, splash + 3.0, |bi| {
                        if (buildings.flags[bi] & BLDG_FLAG_ALIVE) == 0 {
                            return;
                        }
                        let bkind = BuildingKind::from_u8(buildings.kind[bi])
                            .unwrap_or(BuildingKind::Barracks);
                        if bkind.is_indestructible() {
                            return;
                        }
                        let falloff = if hit_bldg_idx == Some(bi) {
                            1.0
                        } else {
                            let br = (buildings.footprint_x[bi].max(buildings.footprint_z[bi])
                                as f32)
                                * 0.45;
                            let d = (((buildings.pos_x[bi] - ix).powi(2)
                                + (buildings.pos_z[bi] - iz).powi(2))
                            .sqrt()
                                - br)
                                .max(0.0);
                            if d > splash {
                                return;
                            }
                            if pkind == ProjectileKind::ArtilleryShell {
                                (1.0 - (d / splash) * 0.70).max(0.30)
                            } else {
                                SPLASH_DAMAGE_MULT * (1.0 - (d / splash) * 0.65).max(0.25)
                            }
                        };
                        if is_friendly_building(buildings, units, bi, team) {
                            counters.friendly_fire_hits += 1;
                        } else if buildings.team[bi] != NEUTRAL_ID {
                            fx.alerts.push(TacticalAlertEvent {
                                pos: [
                                    buildings.pos_x[bi],
                                    buildings.pos_y[bi],
                                    buildings.pos_z[bi],
                                ],
                                alert_kind: ALERT_KIND_BUILDING_UNDER_ATTACK,
                                team: buildings.team[bi],
                                player_id: buildings.owner[bi],
                            });
                        }
                        damage_building(buildings, bi, dmg * siege_mult * falloff, team, owner, fx);
                    });

                    // Heavy explosives obliterate battlefield scrap piles (DESIGN.md Section 3)
                    if matches!(
                        pkind,
                        ProjectileKind::TankShell
                            | ProjectileKind::HeliRocket
                            | ProjectileKind::ArtilleryShell
                    ) {
                        spatial.for_each_scrap(ix, iz, splash, |si| {
                            if (scrap.flags[si] & SCRAP_FLAG_ACTIVE) == 0 {
                                return;
                            }
                            let d = ((scrap.pos_x[si] - ix).powi(2)
                                + (scrap.pos_z[si] - iz).powi(2))
                            .sqrt();
                            if d <= splash * 0.85 {
                                scrap.flags[si] &= !SCRAP_FLAG_ACTIVE;
                                counters.scrap_destroyed += 1;
                            }
                        });
                    }
                }

                let (base_supp, supp_radius) = match pkind {
                    ProjectileKind::ArtilleryShell => {
                        (ARTILLERY_SUPPRESSION_AMOUNT, ARTILLERY_SUPPRESSION_RADIUS)
                    }
                    ProjectileKind::TankShell => {
                        (SUPPRESSION_TANK_SHELL_AMOUNT, SUPPRESSION_RADIUS)
                    }
                    ProjectileKind::Bazooka | ProjectileKind::HeliRocket => {
                        (SUPPRESSION_ROCKET_AMOUNT, SUPPRESSION_RADIUS)
                    }
                    ProjectileKind::RifleTracer
                    | ProjectileKind::HeliGunTracer
                    | ProjectileKind::SmokeShell => (SUPPRESSION_BULLET_AMOUNT, SUPPRESSION_RADIUS),
                };
                apply_suppression_point(
                    ix,
                    iz,
                    team,
                    hits_air,
                    base_supp,
                    supp_radius,
                    units,
                    buildings,
                    spatial,
                );

                fx.impacts.push(ImpactEvent {
                    pos: [ix, iy, iz],
                    radius: splash,
                    kind: pkind,
                    team,
                    is_building_collapse: false,
                    building_kind: 0,
                    footprint: [0, 0],
                });
            }
            projectiles.swap_remove(i);
        } else {
            // Fly-by suppression from enemy ordnance passing nearby (skip high-altitude Artillery descent)
            if pkind != ProjectileKind::ArtilleryShell || py1 <= ground_y + 12.0 {
                let team = projectiles.team[i];
                let seg_len = (seg_dx * seg_dx + seg_dz * seg_dz).sqrt();
                let flyby_scale = (seg_len / (SUPPRESSION_RADIUS * 2.0)).clamp(0.10, 0.50);
                let base_supp = match pkind {
                    ProjectileKind::ArtilleryShell => ARTILLERY_SUPPRESSION_AMOUNT,
                    ProjectileKind::TankShell => SUPPRESSION_TANK_SHELL_AMOUNT,
                    ProjectileKind::Bazooka | ProjectileKind::HeliRocket => {
                        SUPPRESSION_ROCKET_AMOUNT
                    }
                    ProjectileKind::RifleTracer
                    | ProjectileKind::HeliGunTracer
                    | ProjectileKind::SmokeShell => SUPPRESSION_BULLET_AMOUNT,
                };
                apply_suppression_segment(
                    px0,
                    pz0,
                    px1,
                    pz1,
                    team,
                    hits_air,
                    base_supp * flyby_scale,
                    units,
                    buildings,
                    spatial,
                );
            }
            i += 1;
        }
    }
    spawned_smoke
}

/// Applies a single proximity-weighted suppression pulse to enemy unit `ui`.
/// Fortified and Garrisoned Infantry receive `50%` less suppression buildup.
#[inline]
pub fn apply_suppression_pulse(
    units: &mut UnitStore,
    ui: usize,
    shooter_team: u8,
    base_amount: f32,
    dist: f32,
    max_radius: f32,
) {
    if dist > max_radius || base_amount <= 0.0 || units.team[ui] == shooter_team {
        return;
    }
    let flags = units.flags[ui];
    if (flags & UNIT_FLAG_ALIVE) == 0 || (flags & UNIT_FLAG_DOCKED) != 0 {
        return;
    }
    let weight = 0.25 + 0.75 * (1.0 - (dist / max_radius.max(0.1)).clamp(0.0, 1.0));
    let cover_mult = if units.kind[ui] == UnitKind::Infantry as u8
        && (flags & (UNIT_FLAG_FORTIFIED | UNIT_FLAG_GARRISONED)) != 0
    {
        0.50
    } else {
        1.0
    };
    let delta = base_amount * weight * cover_mult;
    if delta > 0.0 {
        let next = (units.suppression[ui] + delta).min(1.0);
        units.suppression[ui] = next;
        units.suppression_hold_sec[ui] = SUPPRESSION_HOLD_SEC;
        if next >= SUPPRESSION_FLAG_THRESHOLD {
            units.flags[ui] |= UNIT_FLAG_SUPPRESSED;
        }
    }
}

/// Shortest squared 2D distance from point `(px, pz)` to line segment `(ax, az) -> (bx, bz)`.
#[inline]
fn point_to_segment_dist_sq_2d(px: f32, pz: f32, ax: f32, az: f32, bx: f32, bz: f32) -> f32 {
    let dx = bx - ax;
    let dz = bz - az;
    let len_sq = dx * dx + dz * dz;
    let t = if len_sq > 1e-6 {
        (((px - ax) * dx + (pz - az) * dz) / len_sq).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let cx = ax + dx * t;
    let cz = az + dz * t;
    let ex = px - cx;
    let ez = pz - cz;
    ex * ex + ez * ez
}

/// Applies proximity-weighted suppression to enemy units near segment `(ax, az) -> (bx, bz)`.
#[allow(clippy::too_many_arguments)]
fn apply_suppression_segment(
    ax: f32,
    az: f32,
    bx: f32,
    bz: f32,
    shooter_team: u8,
    hits_air: bool,
    base_amount: f32,
    units: &mut UnitStore,
    buildings: &BuildingStore,
    spatial: &SpatialHash,
) {
    let pad = SUPPRESSION_RADIUS + 0.5;
    let min_x = ax.min(bx) - pad;
    let max_x = ax.max(bx) + pad;
    let min_z = az.min(bz) - pad;
    let max_z = az.max(bz) + pad;
    let r_sq = SUPPRESSION_RADIUS * SUPPRESSION_RADIUS;

    if hits_air {
        spatial.for_each_air_unit_aabb(min_x, max_x, min_z, max_z, |ui| {
            if units.team[ui] == shooter_team {
                return;
            }
            let d_sq =
                point_to_segment_dist_sq_2d(units.pos_x[ui], units.pos_z[ui], ax, az, bx, bz);
            if d_sq <= r_sq {
                apply_suppression_pulse(
                    units,
                    ui,
                    shooter_team,
                    base_amount,
                    d_sq.sqrt(),
                    SUPPRESSION_RADIUS,
                );
            }
        });
    } else {
        spatial.for_each_ground_unit_aabb(min_x, max_x, min_z, max_z, |ui| {
            if units.team[ui] == shooter_team {
                return;
            }
            let d_sq =
                point_to_segment_dist_sq_2d(units.pos_x[ui], units.pos_z[ui], ax, az, bx, bz);
            if d_sq <= r_sq {
                apply_suppression_pulse(
                    units,
                    ui,
                    shooter_team,
                    base_amount,
                    d_sq.sqrt(),
                    SUPPRESSION_RADIUS,
                );
            }
        });
        spatial.for_each_building_aabb(min_x - 2.5, max_x + 2.5, min_z - 2.5, max_z + 2.5, |bi| {
            if (buildings.flags[bi] & BLDG_FLAG_ALIVE) == 0
                || buildings.garrison_units[bi].is_empty()
            {
                return;
            }
            let br = (buildings.footprint_x[bi].max(buildings.footprint_z[bi]) as f32) * 0.45;
            let max_d = SUPPRESSION_RADIUS + br;
            let d_sq = point_to_segment_dist_sq_2d(
                buildings.pos_x[bi],
                buildings.pos_z[bi],
                ax,
                az,
                bx,
                bz,
            );
            if d_sq <= max_d * max_d {
                let d = (d_sq.sqrt() - br).max(0.0);
                for &uid in &buildings.garrison_units[bi] {
                    if let Some(ui) = units.index_of(uid) {
                        apply_suppression_pulse(
                            units,
                            ui,
                            shooter_team,
                            base_amount,
                            d,
                            SUPPRESSION_RADIUS,
                        );
                    }
                }
            }
        });
    }
}

/// Applies proximity-weighted suppression to enemy units near detonation point `(ix, iz)`.
#[allow(clippy::too_many_arguments)]
fn apply_suppression_point(
    ix: f32,
    iz: f32,
    shooter_team: u8,
    hits_air: bool,
    base_amount: f32,
    supp_radius: f32,
    units: &mut UnitStore,
    buildings: &BuildingStore,
    spatial: &SpatialHash,
) {
    let query_r = supp_radius + 0.5;
    let r_sq = supp_radius * supp_radius;
    if hits_air {
        spatial.for_each_air_unit(ix, iz, query_r, |ui| {
            if units.team[ui] == shooter_team {
                return;
            }
            let dx = units.pos_x[ui] - ix;
            let dz = units.pos_z[ui] - iz;
            let d_sq = dx * dx + dz * dz;
            if d_sq <= r_sq {
                apply_suppression_pulse(
                    units,
                    ui,
                    shooter_team,
                    base_amount,
                    d_sq.sqrt(),
                    supp_radius,
                );
            }
        });
    } else {
        spatial.for_each_ground_unit(ix, iz, query_r, |ui| {
            if units.team[ui] == shooter_team {
                return;
            }
            let dx = units.pos_x[ui] - ix;
            let dz = units.pos_z[ui] - iz;
            let d_sq = dx * dx + dz * dz;
            if d_sq <= r_sq {
                apply_suppression_pulse(
                    units,
                    ui,
                    shooter_team,
                    base_amount,
                    d_sq.sqrt(),
                    supp_radius,
                );
            }
        });
        spatial.for_each_building(ix, iz, query_r + 2.5, |bi| {
            if (buildings.flags[bi] & BLDG_FLAG_ALIVE) == 0
                || buildings.garrison_units[bi].is_empty()
            {
                return;
            }
            let br = (buildings.footprint_x[bi].max(buildings.footprint_z[bi]) as f32) * 0.45;
            let max_d = supp_radius + br;
            let dx = buildings.pos_x[bi] - ix;
            let dz = buildings.pos_z[bi] - iz;
            let d_sq = dx * dx + dz * dz;
            if d_sq <= max_d * max_d {
                let d = (d_sq.sqrt() - br).max(0.0);
                for &uid in &buildings.garrison_units[bi] {
                    if let Some(ui) = units.index_of(uid) {
                        apply_suppression_pulse(
                            units,
                            ui,
                            shooter_team,
                            base_amount,
                            d,
                            supp_radius,
                        );
                    }
                }
            }
        });
    }
}

/// Applies damage to a unit respecting Fortified (`0.34`) and Forest/Garrison cover (`0.60`),
/// floored at `MIN_COVER_FORTIFY_DAMAGE_MULT` (`0.28`) when stacked.
/// Immediately disables `UNIT_FLAG_HOLD_FIRE` whenever `applied > 0.0`.
#[inline]
pub fn apply_unit_damage(units: &mut UnitStore, ui: usize, raw_damage: f32) {
    let flags = units.flags[ui];
    if (flags & UNIT_FLAG_ALIVE) == 0 {
        return;
    }
    let mut mult = 1.0_f32;
    if (flags & UNIT_FLAG_FORTIFIED) != 0 {
        mult *= FORTIFY_DAMAGE_MULT;
    }
    if (flags & (UNIT_FLAG_STEALTH | UNIT_FLAG_GARRISONED)) != 0 {
        mult *= COVER_DAMAGE_MULT;
    }
    mult = mult.max(MIN_COVER_FORTIFY_DAMAGE_MULT);
    let applied = raw_damage * mult;
    if applied > 0.0 {
        units.hp[ui] = (units.hp[ui] - applied).max(0.0);
        units.time_since_damaged[ui] = 0.0;
        units.flags[ui] &= !UNIT_FLAG_HOLD_FIRE;
    }
}

/// Applies ordnance damage to a unit with:
/// - Base fortify & cover multipliers (`apply_unit_damage` semantics)
/// - #18: Extra `0.28x` anti-fortified resistance when `ProjectileKind::TankShell` hits fortified Infantry (~`0.10x` raw!)
/// - #19: Directional Tank armor (`0.65x` front <= 45°, `1.15x` side, `1.65x` rear > 135°) for TankShell, Bazooka, and HeliRocket.
#[inline]
pub fn apply_ordnance_unit_damage(
    units: &mut UnitStore,
    ui: usize,
    raw_damage: f32,
    proj_kind: ProjectileKind,
    incoming_dx: f32,
    incoming_dz: f32,
) {
    let flags = units.flags[ui];
    if (flags & UNIT_FLAG_ALIVE) == 0 {
        return;
    }
    let mut mult = 1.0_f32;
    if (flags & UNIT_FLAG_FORTIFIED) != 0 {
        if proj_kind == ProjectileKind::ArtilleryShell {
            // Artillery punishes entrenched blobs (0.75x vs fortified Infantry instead of 0.34x * 0.28x!)
            mult *= ARTILLERY_VS_FORTIFIED_INF_MULT;
        } else {
            mult *= FORTIFY_DAMAGE_MULT;
        }
    }
    if (flags & (UNIT_FLAG_STEALTH | UNIT_FLAG_GARRISONED)) != 0 {
        mult *= COVER_DAMAGE_MULT;
    }
    mult = mult.max(MIN_COVER_FORTIFY_DAMAGE_MULT);

    // #18: Tank shells are very ineffective against fortified Infantry
    if proj_kind == ProjectileKind::TankShell
        && units.kind[ui] == UnitKind::Infantry as u8
        && (flags & UNIT_FLAG_FORTIFIED) != 0
    {
        mult *= TANK_SHELL_VS_FORTIFIED_INF_MULT;
    }

    // #19: Directional Tank armor for Tank shells, Bazookas, and Helicopter rockets
    if units.kind[ui] == UnitKind::Tank as u8
        && matches!(
            proj_kind,
            ProjectileKind::TankShell | ProjectileKind::Bazooka | ProjectileKind::HeliRocket
        )
    {
        mult *= tank_directional_armor_mult(units.hull_heading[ui], incoming_dx, incoming_dz);
    }

    let applied = raw_damage * mult;
    if applied > 0.0 {
        units.hp[ui] = (units.hp[ui] - applied).max(0.0);
        units.time_since_damaged[ui] = 0.0;
        units.flags[ui] &= !UNIT_FLAG_HOLD_FIRE;
    }
}

/// Tank crush check: moving Tanks instantly crush unfortified enemy Infantry & Engineers
/// and crush battlefield Scrap piles under their treads (DESIGN.md Sections 3 & 4).
pub fn resolve_tank_crush(
    units: &mut UnitStore,
    scrap: &mut ScrapStore,
    spatial: &SpatialHash,
    counters: &mut MechanicsCounters,
) {
    let mut crushed_units: Vec<usize> = Vec::new();
    let mut crushed_scrap: Vec<usize> = Vec::new();

    for ti in 0..units.len() {
        let flags = units.flags[ti];
        if (flags & UNIT_FLAG_ALIVE) == 0
            || units.kind[ti] != UnitKind::Tank as u8
            || (flags & UNIT_FLAG_MOVING) == 0
        {
            continue;
        }
        let tx = units.pos_x[ti];
        let tz = units.pos_z[ti];
        let t_team = units.team[ti];

        spatial.for_each_ground_unit(tx, tz, 1.3, |vi| {
            if vi == ti {
                return;
            }
            let vf = units.flags[vi];
            if (vf & UNIT_FLAG_ALIVE) == 0
                || (vf & (UNIT_FLAG_FORTIFIED | UNIT_FLAG_GARRISONED)) != 0
            {
                return;
            }
            if units.team[vi] == t_team {
                return;
            }
            let vk = units.kind[vi];
            if vk != UnitKind::Infantry as u8 && vk != UnitKind::Engineer as u8 {
                return;
            }
            let d_sq = (units.pos_x[vi] - tx).powi(2) + (units.pos_z[vi] - tz).powi(2);
            if d_sq <= 1.15 * 1.15 {
                crushed_units.push(vi);
            }
        });

        spatial.for_each_scrap(tx, tz, 1.2, |si| {
            if (scrap.flags[si] & SCRAP_FLAG_ACTIVE) == 0 {
                return;
            }
            let d_sq = (scrap.pos_x[si] - tx).powi(2) + (scrap.pos_z[si] - tz).powi(2);
            if d_sq <= 1.0 * 1.0 {
                crushed_scrap.push(si);
            }
        });
    }

    for vi in crushed_units {
        if units.hp[vi] > 0.0 {
            units.hp[vi] = 0.0;
            counters.tank_crushes += 1;
        }
    }
    for si in crushed_scrap {
        if (scrap.flags[si] & SCRAP_FLAG_ACTIVE) != 0 {
            scrap.flags[si] &= !SCRAP_FLAG_ACTIVE;
            counters.scrap_destroyed += 1;
        }
    }
}

/// Exact 2D slab intersection of segment `(ox, oz) + t*(dx, dz)` (`t in [0, 1]`) with AABB `[min_x, max_x] x [min_z, max_z]`.
/// Returns `Some(0.0)` when the segment origin is already inside the AABB, or the earliest entry `t in [0, 1]`.
#[inline]
#[allow(clippy::too_many_arguments)]
fn seg_aabb_hit_2d(
    ox: f32,
    oz: f32,
    dx: f32,
    dz: f32,
    min_x: f32,
    max_x: f32,
    min_z: f32,
    max_z: f32,
) -> Option<f32> {
    let mut tmin = 0.0_f32;
    let mut tmax = 1.0_f32;

    if dx.abs() < 1e-6 {
        if ox < min_x || ox > max_x {
            return None;
        }
    } else {
        let inv = 1.0 / dx;
        let mut t1 = (min_x - ox) * inv;
        let mut t2 = (max_x - ox) * inv;
        if t1 > t2 {
            std::mem::swap(&mut t1, &mut t2);
        }
        tmin = tmin.max(t1);
        tmax = tmax.min(t2);
        if tmin > tmax {
            return None;
        }
    }

    if dz.abs() < 1e-6 {
        if oz < min_z || oz > max_z {
            return None;
        }
    } else {
        let inv = 1.0 / dz;
        let mut t1 = (min_z - oz) * inv;
        let mut t2 = (max_z - oz) * inv;
        if t1 > t2 {
            std::mem::swap(&mut t1, &mut t2);
        }
        tmin = tmin.max(t1);
        tmax = tmax.min(t2);
        if tmin > tmax {
            return None;
        }
    }

    Some(tmin)
}

/// Closest-approach + entry intersection test for 2D segment `(ox,oz) + t*(dx,dz)` with circle `(cx,cz,r)`.
/// Handles both boundary crossings and segments lying wholly inside the proximity circle.
#[inline]
fn seg_circle_hit_2d(ox: f32, oz: f32, dx: f32, dz: f32, cx: f32, cz: f32, r: f32) -> Option<f32> {
    if let Some(t) = ray_circle_2d(ox, oz, dx, dz, cx, cz, r) {
        return Some(t);
    }
    let len_sq = dx * dx + dz * dz;
    let t = if len_sq > 1e-6 {
        (((cx - ox) * dx + (cz - oz) * dz) / len_sq).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let px = ox + dx * t;
    let pz = oz + dz * t;
    let d_sq = (px - cx).powi(2) + (pz - cz).powi(2);
    if d_sq <= r * r {
        Some(t)
    } else {
        None
    }
}

/// Computes closest intersection parameter `t in [0, 1]` of 2D segment `(ox,oz) + t*(dx,dz)` with circle `(cx,cz,r)`.
#[inline]
fn ray_circle_2d(ox: f32, oz: f32, dx: f32, dz: f32, cx: f32, cz: f32, r: f32) -> Option<f32> {
    let fx = ox - cx;
    let fz = oz - cz;
    let a = dx * dx + dz * dz;
    if a < 1e-6 {
        return None;
    }
    let b = 2.0 * (fx * dx + fz * dz);
    let c = fx * fx + fz * fz - r * r;
    let disc = b * b - 4.0 * a * c;
    if disc < 0.0 {
        return None;
    }
    let sqrt_d = disc.sqrt();
    let t1 = (-b - sqrt_d) / (2.0 * a);
    if (0.0..=1.0).contains(&t1) {
        return Some(t1);
    }
    let t2 = (-b + sqrt_d) / (2.0 * a);
    if (0.0..=1.0).contains(&t2) {
        return Some(t2);
    }
    None
}

/// Helper to remove dead buildings, handle Civilian Building collapse ejection (at 25% HP!),
/// remove dead units (spawning 50% scrap!), and clean inactive scrap piles.
/// Applies damage to a building and credits `attacker_player` if it destroys an enemy's.
fn damage_building(
    buildings: &mut BuildingStore,
    bi: usize,
    amount: f32,
    attacker_team: u8,
    attacker_player: u8,
    fx: &mut WorldFxQueue,
) {
    let was_standing = buildings.hp[bi] > 0.0;
    buildings.hp[bi] = (buildings.hp[bi] - amount).max(0.0);
    let is_enemy = buildings.team[bi] != NEUTRAL_ID && buildings.team[bi] != attacker_team;
    if was_standing && buildings.hp[bi] <= 0.0 && is_enemy {
        fx.building_kills.push(attacker_player);
    }
}

#[allow(clippy::too_many_arguments)]
pub fn cleanup_destroyed_entities(
    units: &mut UnitStore,
    buildings: &mut BuildingStore,
    scrap: &mut ScrapStore,
    terrain: &mut TerrainGrid,
    players: &mut [PlayerState],
    next_entity_id: &mut u32,
    fx: &mut WorldFxQueue,
    counters: &mut MechanicsCounters,
) {
    for pid in fx.building_kills.drain(..) {
        if let Some(p) = players.iter_mut().find(|p| p.player_id == pid) {
            p.buildings_destroyed += 1;
        }
    }

    // 1. Destroyed buildings (including Civilian Building collapse -> eject surviving Infantry at low HP!)
    let mut bi = 0;
    while bi < buildings.len() {
        let bkind = BuildingKind::from_u8(buildings.kind[bi]).unwrap_or(BuildingKind::Barracks);
        if bkind.is_indestructible()
            || (buildings.hp[bi] > 0.0 && (buildings.flags[bi] & BLDG_FLAG_ALIVE) != 0)
        {
            bi += 1;
            continue;
        }
        let bid = buildings.ids[bi];
        let bx = buildings.pos_x[bi];
        let by = buildings.pos_y[bi];
        let bz = buildings.pos_z[bi];
        let bteam = buildings.team[bi];
        let fp_x = buildings.footprint_x[bi];
        let fp_z = buildings.footprint_z[bi];

        terrain.set_building_footprint(bid, bx, bz, fp_x, fp_z, false);
        counters.buildings_destroyed += 1;

        // Release any queued unit supply reserved by this production building
        if !buildings.queue[bi].items.is_empty() {
            let queued_supply: u32 = buildings.queue[bi]
                .items
                .iter()
                .map(|k| k.supply_cost())
                .sum();
            let bowner = buildings.owner[bi] as usize;
            if let Some(ps) = players.get_mut(bowner) {
                ps.unit_count = ps.unit_count.saturating_sub(queued_supply as u16);
            }
            buildings.queue[bi].items.clear();
        }

        // Safely eject any Tank or Helicopter docked inside a destroyed Factory / Helipad
        // outside the rubble at its CURRENT HP (never deleted or trapped!).
        let docked_slot_uid = buildings.reloading_heli_id[bi];
        for ui in 0..units.len() {
            let is_docked_here = (units.flags[ui] & UNIT_FLAG_ALIVE) != 0
                && (units.docked_building_id[ui] == bid
                    || (docked_slot_uid != 0
                        && units.ids[ui] == docked_slot_uid
                        && (units.flags[ui] & UNIT_FLAG_DOCKED) != 0));
            if !is_docked_here {
                continue;
            }
            let uk = UnitKind::from_u8(units.kind[ui]).unwrap_or(UnitKind::Tank);
            let door_dir = if bteam == 1 { -1.0_f32 } else { 1.0_f32 };
            let raw_x = (bx + door_dir * ((fp_x as f32) * 0.5 + 2.2))
                .clamp(2.5, terrain.width as f32 - 2.5);
            let raw_z = bz.clamp(2.5, terrain.height as f32 - 2.5);
            let (ex, ez) = if uk.is_air() {
                (raw_x, raw_z)
            } else {
                terrain.find_nearest_footprint_passable(
                    uk,
                    raw_x,
                    raw_z,
                    uk.footprint_clearance_margin(),
                    10,
                )
            };
            let ground_y = terrain.sample_height(ex, ez);
            units.pos_x[ui] = ex;
            units.pos_z[ui] = ez;
            units.pos_y[ui] = if uk.is_air() {
                ground_y.max(0.0) + HELI_HOVER_ALTITUDE
            } else {
                ground_y
            };
            units.target_x[ui] = ex;
            units.target_z[ui] = ez;
            units.vel_x[ui] = 0.0;
            units.vel_z[ui] = 0.0;
            units.docked_building_id[ui] = 0;
            units.reload_progress[ui] = 0.0;
            units.flags[ui] &= !UNIT_FLAG_DOCKED;
            if matches!(
                units.order_queue[ui].front(),
                Some(UnitOrder::RepairAtBuilding { building_id }) if *building_id == bid
            ) || matches!(
                units.order_queue[ui].front(),
                Some(UnitOrder::HelipadReload { helipad_id }) if *helipad_id == bid
            ) {
                units.order_queue[ui].pop_front();
            }
        }

        if bkind.is_civilian() {
            counters.civilian_collapses += 1;
            let mut occupants = std::mem::take(&mut buildings.garrison_units[bi]);
            // Belt-and-suspenders: also catch any live unit whose garrison_building_id matches `bid`
            for ui in 0..units.len() {
                if (units.flags[ui] & UNIT_FLAG_ALIVE) != 0 && units.garrison_building_id[ui] == bid
                {
                    let uid = units.ids[ui];
                    if !occupants.contains(&uid) {
                        occupants.push(uid);
                    }
                }
            }
            for (slot, uid) in occupants.into_iter().enumerate() {
                if let Some(ui) = units.index_of(uid) {
                    let ang = (slot as f32) * 1.15;
                    let dist = 2.6 + ((slot / 6) as f32) * 1.5;
                    let raw_x = (bx + ang.cos() * dist).clamp(2.5, terrain.width as f32 - 2.5);
                    let raw_z = (bz + ang.sin() * dist).clamp(2.5, terrain.height as f32 - 2.5);
                    let (ex, ez) = terrain.find_nearest_footprint_passable(
                        UnitKind::Infantry,
                        raw_x,
                        raw_z,
                        UnitKind::Infantry.footprint_clearance_margin(),
                        8,
                    );
                    units.pos_x[ui] = ex;
                    units.pos_z[ui] = ez;
                    units.pos_y[ui] = terrain.sample_height(ex, ez);
                    units.garrison_building_id[ui] = 0;
                    units.flags[ui] &= !(UNIT_FLAG_GARRISONED | UNIT_FLAG_STEALTH);
                    // Surviving garrisoned Infantry ejected at low HP (25% max HP)
                    let eject_hp =
                        (units.max_hp[ui] * crate::types::COLLAPSE_EJECT_HP_RATIO).max(10.0);
                    units.hp[ui] = units.hp[ui].min(eject_hp);
                    units.time_since_damaged[ui] = 0.0;
                    units.flags[ui] &= !UNIT_FLAG_HOLD_FIRE;
                    counters.ejected_infantry += 1;
                }
            }
        }

        fx.impacts.push(ImpactEvent {
            pos: [bx, by + 1.0, bz],
            radius: (fp_x.max(fp_z) as f32) * 0.9,
            kind: ProjectileKind::TankShell,
            team: bteam,
            is_building_collapse: true,
            building_kind: bkind as u8,
            footprint: [fp_x, fp_z],
        });

        buildings.swap_remove(bi);
    }

    // 2. Dead units -> emit death FX, spawn 50% credit scrap wreckage & decrement owner unit_count
    let mut ui = 0;
    while ui < units.len() {
        if units.hp[ui] > 0.0 && (units.flags[ui] & UNIT_FLAG_ALIVE) != 0 {
            ui += 1;
            continue;
        }
        let kind = UnitKind::from_u8(units.kind[ui]).unwrap_or(UnitKind::Infantry);
        let owner = units.owner[ui] as usize;
        let team = units.team[ui];
        let px = units.pos_x[ui];
        let py = units.pos_y[ui];
        let pz = units.pos_z[ui];
        let heading = units.hull_heading[ui];
        let garrison_bid = units.garrison_building_id[ui];
        let uid = units.ids[ui];

        fx.unit_deaths.push(UnitDeathEvent {
            pos: [px, py, pz],
            heading,
            kind,
            team,
        });

        if garrison_bid != 0 {
            if let Some(bi) = buildings.index_of(garrison_bid) {
                buildings.garrison_units[bi].retain(|&id| id != uid);
                buildings.garrison_count[bi] = buildings.garrison_units[bi].len() as u8;
            }
        }

        let docked_bid = units.docked_building_id[ui];
        if docked_bid != 0 {
            if let Some(bi) = buildings.index_of(docked_bid) {
                if buildings.reloading_heli_id[bi] == uid {
                    buildings.reloading_heli_id[bi] = 0;
                }
            }
        }

        if let Some(ps) = players.get_mut(owner) {
            ps.unit_count = ps.unit_count.saturating_sub(kind.supply_cost() as u16);
            ps.units_lost += 1;
        }

        // Spawn 50% scrap wreckage ONLY for vehicles & aircraft (Tanks & Helicopters);
        // Infantry & Engineers drop 0 scrap.
        if kind.scrap_value() > 0 {
            let (sx, sz) = if terrain.is_terrain_passable(UnitKind::Infantry, px, pz) {
                (px, pz)
            } else {
                terrain.find_nearest_passable(UnitKind::Infantry, px, pz, 8)
            };
            let sy = terrain.sample_height(sx, sz);
            let sid = *next_entity_id;
            *next_entity_id = next_entity_id.wrapping_add(1).max(1);
            scrap.spawn(sid, sx, sy, sz, heading, kind);
            counters.scrap_spawned += 1;
        }

        units.swap_remove(ui);
    }

    // 3. Remove salvaged / obliterated scrap piles
    let mut si = 0;
    while si < scrap.len() {
        if (scrap.flags[si] & SCRAP_FLAG_ACTIVE) == 0 {
            scrap.swap_remove(si);
        } else {
            si += 1;
        }
    }
}
