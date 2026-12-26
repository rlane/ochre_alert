//! Strictly FoW-safe battlefield analysis & targeting helpers for `helium_high`.
//!
//! Models the `ai3` balance accurately: 48t Tank cannons, 31t Bazookas, 6.5t/8.0t/18.0t
//! anti-stealth detection, short-range Tank reverse gear, and smoke occlusion.

use rts_sim::types::{BuildingKind, ProjectileKind, SmokeCloud, UnitKind};

use crate::observe::{BotObservation, ObservedBuilding, ObservedUnit};

use super::memory::TacticalMemory;

/// Weighted combat power estimate for a single unit (reflecting `ai3` balance).
#[inline]
pub fn unit_power(u: &ObservedUnit, vs_armor: bool) -> f32 {
    let hp_frac = (u.hp / u.max_hp.max(1.0)).clamp(0.15, 1.0);
    let base = match u.kind {
        UnitKind::Engineer => 0.0,
        UnitKind::Infantry => {
            let cover = if u.is_fortified() || u.is_garrisoned() {
                1.45
            } else {
                1.0
            };
            let bazooka = if vs_armor { 1.35 } else { 1.0 };
            1.15 * cover * bazooka
        }
        UnitKind::Tank => 5.4,
        UnitKind::Helicopter => {
            let ammo = if u.rocket_count == 0 { 0.35 } else { 1.0 };
            5.8 * ammo
        }
    };
    base * hp_frac
}

/// Computes `(my_power, team_power, visible_enemy_power, my_tanks, my_helis, enemy_tanks)`.
pub fn assess_forces(obs: &BotObservation<'_>) -> (f32, f32, f32, usize, usize, usize) {
    let enemy_tanks = obs
        .enemy_units
        .iter()
        .filter(|e| e.kind == UnitKind::Tank)
        .count();
    let my_tanks = obs
        .my_units
        .iter()
        .filter(|u| u.kind == UnitKind::Tank)
        .count();
    let my_helis = obs
        .my_units
        .iter()
        .filter(|u| u.kind == UnitKind::Helicopter)
        .count();

    let my_power: f32 = obs
        .my_units
        .iter()
        .filter(|u| !u.is_docked())
        .map(|u| unit_power(u, enemy_tanks > 0))
        .sum();
    let ally_power: f32 = obs
        .ally_units
        .iter()
        .filter(|u| !u.is_docked())
        .map(|u| unit_power(u, enemy_tanks > 0))
        .sum();
    let enemy_power: f32 = obs
        .enemy_units
        .iter()
        .map(|e| unit_power(e, my_tanks > 0))
        .sum();
    (my_power, my_power + ally_power * 0.90, enemy_power, my_tanks, my_helis, enemy_tanks)
}

/// Estimates friendly combat power (own + allied) around `(x, z)` within `radius`.
pub fn local_friendly_power(obs: &BotObservation<'_>, x: f32, z: f32, radius: f32) -> f32 {
    obs.my_units
        .iter()
        .chain(obs.ally_units.iter())
        .filter(|u| !u.is_docked() && u.kind != UnitKind::Engineer)
        .filter(|u| (u.x - x).hypot(u.z - z) <= radius)
        .map(|u| unit_power(u, true))
        .sum()
}

/// True if `(x, z)` is reasonably safe for an Engineer (low threat, not a fresh death spot, or strongly shielded).
pub fn is_safe_for_engineer(
    obs: &BotObservation<'_>,
    mem: &TacticalMemory,
    x: f32,
    z: f32,
    threat_radius: f32,
) -> bool {
    let threat = local_threat(obs, mem, x, z, threat_radius);
    let friendly = local_friendly_power(obs, x, z, threat_radius * 0.95);
    if mem.in_danger_zone(x, z, obs.tick, 30.0) && friendly < threat + 6.0 {
        return false;
    }
    if threat < 1.8 {
        return true;
    }
    friendly >= threat * 1.15 && threat < 14.0
}

/// Estimates local enemy threat value around `(x, z)` within `radius` (FoW-visible + fresh gunfire).
pub fn local_threat(
    obs: &BotObservation<'_>,
    mem: &TacticalMemory,
    x: f32,
    z: f32,
    radius: f32,
) -> f32 {
    let mut sum = 0.0_f32;
    for e in &obs.enemy_units {
        if e.kind == UnitKind::Engineer {
            continue;
        }
        let d = (e.x - x).hypot(e.z - z);
        if d <= radius {
            sum += unit_power(e, true) * (1.0 - (d / (radius * 1.4)).min(0.5));
        }
    }
    for n in &mem.noises {
        let age = obs.tick.saturating_sub(n.heard_tick);
        if age > 100 {
            continue;
        }
        let d = (n.x - x).hypot(n.z - z);
        if d <= radius {
            let w = match n.kind {
                ProjectileKind::TankShell => 4.2,
                ProjectileKind::HeliRocket => 3.5,
                ProjectileKind::Bazooka => 1.5,
                ProjectileKind::RifleTracer | ProjectileKind::HeliGunTracer => 0.8,
                _ => 0.0,
            };
            sum += w * 0.65;
        }
    }
    sum
}

/// Finds the best focus-fire target for a weapon group centered at `(cx, cz)` within `max_range`.
pub fn pick_focus_target(
    obs: &BotObservation<'_>,
    cx: f32,
    cz: f32,
    max_range: f32,
    prefer_armor: bool,
) -> Option<u32> {
    let mut best: Option<(f32, u32)> = None;
    for e in &obs.enemy_units {
        let d = (e.x - cx).hypot(e.z - cz);
        if d > max_range {
            continue;
        }
        let hp_frac = (e.hp / e.max_hp.max(1.0)).clamp(0.05, 1.0);
        let type_score = match e.kind {
            UnitKind::Tank => {
                if prefer_armor {
                    26.0
                } else {
                    14.0
                }
            }
            UnitKind::Helicopter => {
                if prefer_armor {
                    18.0
                } else {
                    24.0
                }
            }
            UnitKind::Engineer => 14.5,
            UnitKind::Infantry => {
                if e.is_fortified() || e.is_garrisoned() {
                    if prefer_armor {
                        // Tanks deal only 0.095x dmg to fortified Infantry — never waste shells when armor is in range!
                        1.2
                    } else {
                        5.5
                    }
                } else if prefer_armor {
                    7.5
                } else {
                    11.0
                }
            }
        };
        // Reward finishing damaged high-value units without letting low-HP fortified Infantry steal cannon volleys!
        let finish_mult = if prefer_armor && e.kind == UnitKind::Infantry && (e.is_fortified() || e.is_garrisoned()) {
            0.2
        } else {
            1.0
        };
        let finish_bonus = (1.0 - hp_frac) * 9.0 * finish_mult;
        let dist_pen = d * 0.05;
        let score = type_score + finish_bonus - dist_pen;
        if best.is_none_or(|b| score > b.0) {
            best = Some((score, e.id));
        }
    }
    if best.is_some() {
        return best.map(|b| b.1);
    }
    // Otherwise target visible enemy production buildings in range.
    let mut best_b: Option<(f32, u32)> = None;
    for b in &obs.enemy_buildings {
        if !b.kind.is_production() {
            continue;
        }
        let d = (b.x - cx).hypot(b.z - cz);
        if d > max_range + 4.0 {
            continue;
        }
        let prio = match b.kind {
            BuildingKind::Factory => 15.0,
            BuildingKind::Helipad => 13.0,
            _ => 10.0,
        };
        let score = prio + (1.0 - b.hp / b.max_hp.max(1.0)) * 5.0 - d * 0.12;
        if best_b.is_none_or(|x| score > x.0) {
            best_b = Some((score, b.id));
        }
    }
    best_b.map(|b| b.1)
}

/// Finds the highest-value visible enemy cluster center within `cluster_radius` for Artillery.
pub fn best_artillery_target(
    obs: &BotObservation<'_>,
    min_value: f32,
    cluster_radius: f32,
) -> Option<(f32, f32, f32)> {
    let mut anchors: Vec<(f32, f32)> = Vec::new();
    for e in &obs.enemy_units {
        if e.kind != UnitKind::Engineer {
            anchors.push((e.x, e.z));
        }
    }
    for b in &obs.enemy_buildings {
        if b.kind.is_production() {
            anchors.push((b.x, b.z));
        }
    }
    let mut best: Option<(f32, f32, f32)> = None;
    for (ax, az) in anchors {
        if obs.fow_at(ax, az) == rts_sim::types::FowState::Unexplored {
            continue;
        }
        // Never drop artillery on top of our own or allied units!
        let friendly_near = obs
            .my_units
            .iter()
            .chain(obs.ally_units.iter())
            .filter(|u| (u.x - ax).hypot(u.z - az) < 10.5)
            .count();
        if friendly_near >= 2 {
            continue;
        }

        let mut val = 0.0_f32;
        for e in &obs.enemy_units {
            if (e.x - ax).hypot(e.z - az) <= cluster_radius {
                let unit_cr = match e.kind {
                    UnitKind::Tank => 420.0,
                    UnitKind::Infantry => {
                        if e.is_fortified() || e.is_garrisoned() {
                            125.0
                        } else {
                            85.0
                        }
                    }
                    UnitKind::Engineer => 110.0,
                    UnitKind::Helicopter => 0.0,
                };
                // Reward stationary/fortified clumps AND slow-moving Tank columns (8.0t splash × 6 shells + 65% suppression!).
                let hit_prob = if e.is_fortified() || e.is_garrisoned() || !e.is_moving() {
                    1.0
                } else {
                    0.82
                };
                val += unit_cr * hit_prob;
            }
        }
        for b in &obs.enemy_buildings {
            if b.kind.is_production() && (b.x - ax).hypot(b.z - az) <= cluster_radius + 2.0 {
                val += match b.kind {
                    BuildingKind::Factory => 650.0,
                    BuildingKind::Helipad => 520.0,
                    _ => 420.0,
                };
            }
        }
        if val >= min_value && best.is_none_or(|b| val > b.0) {
            best = Some((val, ax, az));
        }
    }
    best.map(|(v, x, z)| (x, z, v))
}

/// Checks if a straight segment `a -> b` passes through any active smoke cloud (`7.0t` radius).
pub fn segment_blocked_by_smoke(
    smoke: &[SmokeCloud],
    ax: f32,
    az: f32,
    bx: f32,
    bz: f32,
) -> bool {
    let abx = bx - ax;
    let abz = bz - az;
    let len_sq = abx * abx + abz * abz;
    if len_sq < 1e-4 {
        return false;
    }
    for c in smoke {
        if c.remaining_sec <= 0.5 {
            continue;
        }
        let t = (((c.x - ax) * abx + (c.z - az) * abz) / len_sq).clamp(0.0, 1.0);
        let px = ax + abx * t;
        let pz = az + abz * t;
        if (px - c.x).hypot(pz - c.z) <= c.radius {
            return true;
        }
    }
    false
}

/// Computes the nearest enemy unit threatening `(x, z)`.
pub fn nearest_enemy_combat(
    obs: &BotObservation<'_>,
    x: f32,
    z: f32,
    max_dist: f32,
) -> Option<(ObservedUnit, f32)> {
    obs.enemy_units
        .iter()
        .filter(|e| e.kind != UnitKind::Engineer)
        .map(|&e| (e, (e.x - x).hypot(e.z - z)))
        .filter(|&(_, d)| d <= max_dist)
        .min_by(|a, b| a.1.total_cmp(&b.1))
}

/// Finds the safest Oil Derrick to capture next, preferring closer neutral/enemy ones
/// not already heavily contested or already claimed by an Engineer.
/// Splits 1 Engineer per Derrick in the opening so all home Derricks cap in parallel!
pub fn best_derrick_for_engineer(
    obs: &BotObservation<'_>,
    mem: &TacticalMemory,
    eng: &ObservedUnit,
) -> Option<ObservedBuilding> {
    let (hx, hz) = mem.home(obs);
    let (ex, ez) = mem.enemy_anchor(obs);

    let safe_unowned: Vec<ObservedBuilding> = obs
        .oil_derricks
        .iter()
        .filter(|d| d.team != obs.team_id)
        .filter(|d| {
            let threat = local_threat(obs, mem, d.x, d.z, 52.0);
            let danger = mem.in_danger_zone(d.x, d.z, obs.tick, 38.0);
            let friendly = local_friendly_power(obs, d.x, d.z, 46.0);
            // Never send an unescorted Engineer to steal an enemy-owned Derrick!
            if d.team != rts_sim::types::NEUTRAL_ID && friendly < 10.0 {
                return false;
            }
            if danger {
                friendly >= threat + 8.0 && threat < 5.0
            } else {
                threat < 1.0
            }
        })
        .copied()
        .collect();

    if safe_unowned.is_empty() {
        return None;
    }

    // Prefer 1 Engineer per safe Derrick whenever multiple unowned Derricks are available
    // (or in the first 3 minutes) so all 3 home wells capture simultaneously instead of doubling up!
    let max_per_derrick = if safe_unowned.len() >= 2 && obs.tick < 180 * 20 {
        1
    } else {
        2
    };

    let pick = |cap: usize| -> Option<ObservedBuilding> {
        safe_unowned
            .iter()
            .filter(|d| {
                let assigned = mem
                    .eng_targets
                    .iter()
                    .filter(|&(&eid, &bid)| eid != eng.id && bid == d.id)
                    .count();
                let ally_eng_near = obs
                    .ally_units
                    .iter()
                    .filter(|a| a.kind == UnitKind::Engineer && (a.x - d.x).hypot(a.z - d.z) < 9.0)
                    .count();
                assigned + ally_eng_near < cap
            })
            .min_by(|a, b| {
                let score = |d: &ObservedBuilding| {
                    let my_d = (d.x - eng.x).hypot(d.z - eng.z);
                    let home_d = (d.x - hx).hypot(d.z - hz);
                    let enemy_d = (d.x - ex).hypot(d.z - ez);
                    let steal_bonus = if d.team != rts_sim::types::NEUTRAL_ID {
                        -12.0
                    } else {
                        0.0
                    };
                    my_d + home_d * 0.25 - enemy_d * 0.08 + steal_bonus
                };
                score(a).total_cmp(&score(b))
            })
            .copied()
    };

    pick(max_per_derrick).or_else(|| {
        if obs.tick < 120 * 20 && safe_unowned.len() == 1 {
            pick(2)
        } else {
            None
        }
    })
}

/// Computes a safe staging point between our home and target, favoring Tank high ground.
pub fn safe_staging_point(
    obs: &BotObservation<'_>,
    home: (f32, f32),
    target: (f32, f32),
    frac: f32,
) -> (f32, f32) {
    let raw_x = home.0 + (target.0 - home.0) * frac;
    let raw_z = home.1 + (target.1 - home.1) * frac;
    let base = crate::geo::best_tank_ground(obs, raw_x, raw_z, 14.0);
    obs.find_nearest_fair_passable(UnitKind::Tank, base.0, base.1, 12)
}

/// Picks an unexplored sector target radiating outward from home for opening scouts.
/// Sweeps wide left/right flanks first so home-wing Oil Derricks are discovered by `t=45s`!
pub fn pick_scout_waypoint(
    obs: &BotObservation<'_>,
    home: (f32, f32),
    enemy_guess: (f32, f32),
    sector_idx: usize,
) -> (f32, f32) {
    let base_ang = (enemy_guess.1 - home.1).atan2(enemy_guess.0 - home.0);
    // Lateral wings FIRST (home Oil Derricks spawn ~55-90° off axis!), then center & deep flanks.
    let offsets = [1.05_f32, -1.05, 0.0, 1.55, -1.55, 0.55, -0.55];
    let ang = base_ang + offsets[sector_idx % offsets.len()];
    let max_d = (obs.map_width.max(obs.map_height) as f32) * 0.85;
    if let Some(p) = crate::geo::nearest_unexplored_in_sector(obs, home.0, home.1, ang, 0.52, 44.0, max_d) {
        return obs.find_nearest_fair_passable(UnitKind::Infantry, p.0, p.1, 10);
    }
    let mx = (home.0 + enemy_guess.0) * 0.5;
    let mz = (home.1 + enemy_guess.1) * 0.5;
    obs.find_nearest_fair_passable(UnitKind::Infantry, mx, mz, 14)
}

/// Returns the team's average combat unit centroid (own units only) if any exist.
pub fn army_centroid(obs: &BotObservation<'_>, kind_filter: Option<UnitKind>) -> Option<(f32, f32)> {
    let mut sx = 0.0_f32;
    let mut sz = 0.0_f32;
    let mut n = 0usize;
    for u in &obs.my_units {
        if u.is_docked() || u.kind == UnitKind::Engineer {
            continue;
        }
        if let Some(k) = kind_filter {
            if u.kind != k {
                continue;
            }
        }
        sx += u.x;
        sz += u.z;
        n += 1;
    }
    (n > 0).then(|| (sx / n as f32, sz / n as f32))
}
