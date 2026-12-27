//! FoW-safe coarse spatial Influence Map, Bayesian enemy power prior,
//! asymmetric Lanchester combat math, and `nok_nc` overkill-preventing focus fire.
//!
//! Built directly from `rts-sim/src/game_vars.toml` and `combat/damage.rs`:
//! - Tank front/side/rear: `0.65x` / `1.15x` / `1.65x`, cannon `48t` (`98` dmg, `2.4s` full / `3.0s` empty).
//! - Fortified Inf vs Tank: `0.095x` open / `0.078x` forest (`7.7–9.3` dmg!), skips `1.5s` `bazooka_wait`.
//! - Helicopter vs Tank: `85.7 DPS` (`12×90` rockets, `30t`), immune to Tank cannons & Rifles.
//! - High ground: `+5%` weapon range and `+2.0t` vision per tile above `y=1.0`.

use std::collections::BTreeMap;

use rts_sim::types::{ProjectileKind, UnitKind};

use crate::observe::{BotObservation, ObservedUnit};

use super::memory::TacticalMemory;

pub const GRID: usize = 16;
const CELLS: usize = GRID * GRID;

/// Per-tick coarse `16×16` tactical influence grid computed strictly from FoW observation + `hear()`.
#[derive(Debug, Clone)]
pub struct InfluenceField {
    pub cell_w: f32,
    pub cell_h: f32,
    /// Friendly (own + ally) projected firepower in each cell.
    pub friendly: [f32; CELLS],
    /// Enemy visible + heard gunfire projected threat in each cell.
    pub threat: [f32; CELLS],
    /// Total enemy threat vector summed relative to a query point.
    pub enemy_tank_count: usize,
    pub my_tank_count: usize,
    pub my_heli_count: usize,
    pub enemy_heli_count: usize,
    /// Estimated total enemy combat power using an economy/time Bayesian prior (prevents blind AllIn!).
    pub bayesian_enemy_power: f32,
    /// True count of visible + heard enemy threats for anti-flank awareness.
    pub threat_points: Vec<(f32, f32, f32)>,
}

impl InfluenceField {
    /// Builds the `16×16` FoW-safe influence field for one decision tick.
    pub fn build(obs: &BotObservation<'_>, mem: &TacticalMemory, is_2v2: bool) -> Self {
        let cell_w = (obs.map_width as f32 / GRID as f32).max(1.0);
        let cell_h = (obs.map_height as f32 / GRID as f32).max(1.0);
        let mut friendly = [0.0_f32; CELLS];
        let mut threat = [0.0_f32; CELLS];
        let mut threat_points = Vec::with_capacity(obs.enemy_units.len() + mem.noises.len());

        let enemy_tank_count = obs.enemy_units.iter().filter(|e| e.kind == UnitKind::Tank).count();
        let my_tank_count = obs.my_units.iter().filter(|u| u.kind == UnitKind::Tank).count();
        let my_heli_count = obs.my_units.iter().filter(|u| u.kind == UnitKind::Helicopter).count();
        let enemy_heli_count = obs.enemy_units.iter().filter(|e| e.kind == UnitKind::Helicopter).count();

        for u in obs.my_units.iter().chain(obs.ally_units.iter()) {
            if u.is_docked() || u.kind == UnitKind::Engineer {
                continue;
            }
            let p = unit_lanchester_power(obs, u, enemy_tank_count > 0, enemy_heli_count > 0);
            splat(&mut friendly, u.x, u.z, p, 34.0, cell_w, cell_h);
        }

        let mut vis_enemy_pow = 0.0_f32;
        for e in &obs.enemy_units {
            if e.kind == UnitKind::Engineer {
                continue;
            }
            let p = unit_lanchester_power(obs, e, my_tank_count > 0, my_heli_count > 0);
            vis_enemy_pow += p;
            let rad = match e.kind {
                UnitKind::Tank => 48.0,
                UnitKind::Helicopter => 34.0,
                UnitKind::Infantry => 31.0,
                UnitKind::Engineer => 0.0,
            };
            splat(&mut threat, e.x, e.z, p, rad, cell_w, cell_h);
            threat_points.push((e.x, e.z, p));
        }

        // Include fresh unheard gunfire contacts (`hear()` gives exact shooter position!).
        for n in &mem.noises {
            let age = obs.tick.saturating_sub(n.heard_tick);
            if age > 100 {
                continue;
            }
            let decay = 1.0 - (age as f32 / 110.0);
            let (w, rad) = match n.kind {
                ProjectileKind::TankShell => (5.6 * decay, 52.0),
                ProjectileKind::HeliRocket => (5.4 * decay, 34.0),
                ProjectileKind::Bazooka => (2.4 * decay, 34.0),
                ProjectileKind::RifleTracer | ProjectileKind::HeliGunTracer => (1.1 * decay, 22.0),
                _ => (0.0, 0.0),
            };
            if w > 0.25 {
                splat(&mut threat, n.x, n.z, w, rad, cell_w, cell_h);
                threat_points.push((n.x, n.z, w));
            }
        }

        // Bayesian prior for unseen enemy economy/army (prevents blind AllIn like `exp:ambush` seed=108!).
        let elapsed_sec = obs.tick as f32 / 20.0;
        let team_scale = if is_2v2 { 2.0 } else { 1.0 };
        let obs_enemy_derricks = obs
            .oil_derricks
            .iter()
            .filter(|d| d.team != obs.team_id && d.team < obs.team_count)
            .count() as f32;
        let assumed_derricks = obs_enemy_derricks.max(if elapsed_sec > 120.0 { 2.5 * team_scale } else { 1.0 * team_scale });
        let income_rate = 10.0 * team_scale + assumed_derricks * if is_2v2 { 2.5 } else { 4.0 };
        // Combat build starts after Barracks + Factory (~155s); ~1 Tank ($400, 5.4 pow) every ~16s/fac.
        let est_army_cr = ((elapsed_sec - 145.0).max(0.0) * income_rate * 0.72).clamp(0.0, 14_000.0 * team_scale);
        let econ_prior = (est_army_cr / 400.0) * 5.2;
        let base_floor = ((10.0 + elapsed_sec * 0.032) * team_scale).min(56.0 * team_scale);
        let bayesian_enemy_power = vis_enemy_pow
            .max(mem.peak_enemy_power * 0.85)
            .max(econ_prior * 0.56)
            .max(base_floor);

        Self {
            cell_w,
            cell_h,
            friendly,
            threat,
            enemy_tank_count,
            my_tank_count,
            my_heli_count,
            enemy_heli_count,
            bayesian_enemy_power,
            threat_points,
        }
    }

    #[inline]
    fn idx(&self, x: f32, z: f32) -> usize {
        let cx = ((x / self.cell_w) as isize).clamp(0, GRID as isize - 1) as usize;
        let cz = ((z / self.cell_h) as isize).clamp(0, GRID as isize - 1) as usize;
        cz * GRID + cx
    }

    /// Net local safety (`friendly - threat`) at `(x, z)`.
    #[inline]
    pub fn safety_at(&self, x: f32, z: f32) -> f32 {
        let i = self.idx(x, z);
        self.friendly[i] - self.threat[i]
    }

    /// Raw threat intensity at `(x, z)` (includes visible units + fresh gunfire).
    #[inline]
    pub fn threat_at(&self, x: f32, z: f32) -> f32 {
        self.threat[self.idx(x, z)]
    }

    /// Weighted direction toward the dominant threat cluster around `(x, z)` within `max_dist`
    /// so Tanks always square `0.65x` front armor toward actual flankers (e.g. `exp:flanker`!).
    pub fn threat_facing_from(&self, x: f32, z: f32, max_dist: f32) -> Option<(f32, f32)> {
        let mut wx = 0.0_f32;
        let mut wz = 0.0_f32;
        let mut total = 0.0_f32;
        for &(tx, tz, p) in &self.threat_points {
            let d = (tx - x).hypot(tz - z);
            if d > 0.5 && d <= max_dist {
                let w = p / (d * 0.08 + 1.0);
                wx += ((tx - x) / d) * w;
                wz += ((tz - z) / d) * w;
                total += w;
            }
        }
        if total < 0.5 || wx.hypot(wz) < 1e-3 {
            return None;
        }
        let len = wx.hypot(wz);
        Some((wx / len, wz / len))
    }

    /// True if an enemy threat lies strongly off-axis (> 55° off `expected_dir`) — flanker alert!
    pub fn off_axis_flanker(&self, x: f32, z: f32, expected_dir: (f32, f32), max_dist: f32) -> Option<(f32, f32)> {
        let mut best: Option<(f32, f32, f32)> = None;
        for &(tx, tz, p) in &self.threat_points {
            let dx = tx - x;
            let dz = tz - z;
            let d = dx.hypot(dz);
            if d < 1.0 || d > max_dist || p < 3.5 {
                continue;
            }
            let dot = (dx * expected_dir.0 + dz * expected_dir.1) / d;
            if dot < 0.55 && best.is_none_or(|b| p > b.0) {
                best = Some((p, tx, tz));
            }
        }
        best.map(|(_, tx, tz)| (tx, tz))
    }
}

/// Asymmetric Lanchester combat value derived from `game_vars.toml` + elevation bonus.
#[inline]
pub fn unit_lanchester_power(
    obs: &BotObservation<'_>,
    u: &ObservedUnit,
    enemy_has_armor: bool,
    enemy_has_air: bool,
) -> f32 {
    let hp_frac = (u.hp / u.max_hp.max(1.0)).clamp(0.15, 1.0);
    let elev = (obs.terrain.sample_height(u.x, u.z) - 1.0).max(0.0);
    let hg_mult = 1.0 + elev * 0.08;
    let base = match u.kind {
        UnitKind::Engineer => 0.0,
        UnitKind::Infantry => {
            // Fortified/garrisoned Bazookas take 0.078-0.095x Tank dmg and deal 68 dmg (30.9 DPS)!
            let cover = if u.is_fortified() || u.is_garrisoned() { 1.95 } else { 1.0 };
            let matchup = if enemy_has_armor || enemy_has_air { 1.45 } else { 1.0 };
            1.15 * cover * matchup
        }
        UnitKind::Tank => 5.4,
        UnitKind::Helicopter => {
            let ammo = if u.rocket_count == 0 { 0.30 } else { 1.0 };
            let air_edge = if enemy_has_armor { 1.25 } else { 1.0 };
            6.2 * ammo * air_edge
        }
    };
    base * hp_frac.sqrt() * hg_mult
}

/// Splat value `w` smoothly onto the `16×16` grid within `radius`.
#[inline]
fn splat(grid: &mut [f32; CELLS], x: f32, z: f32, w: f32, radius: f32, cw: f32, ch: f32) {
    let rx = (radius / cw).ceil() as isize;
    let rz = (radius / ch).ceil() as isize;
    let cx = (x / cw) as isize;
    let cz = (z / ch) as isize;
    let r_sq = radius * radius;
    for iz in (cz - rz).max(0)..=(cz + rz).min(GRID as isize - 1) {
        let py = (iz as f32 + 0.5) * ch;
        for ix in (cx - rx).max(0)..=(cx + rx).min(GRID as isize - 1) {
            let px = (ix as f32 + 0.5) * cw;
            let d_sq = (px - x).powi(2) + (py - z).powi(2);
            if d_sq <= r_sq {
                let falloff = 1.0 - (d_sq.sqrt() / radius) * 0.65;
                grid[iz as usize * GRID + ix as usize] += w * falloff;
            }
        }
    }
}

/// Assigns `nok_nc` (no-overkill) focus-fire targets to engaged Tanks so 6 Tanks don't waste
/// 5 shells (`490 dmg`) on a 12-HP dying hull! Returns grouped `(target_id, tank_ids)` pairs.
pub fn assign_no_overkill_targets(
    obs: &BotObservation<'_>,
    engaged: &[ObservedUnit],
    prefer_armor: bool,
    max_range: f32,
) -> Vec<(u32, Vec<u32>)> {
    let mut rem_hp: BTreeMap<u32, f32> = obs
        .enemy_units
        .iter()
        .map(|e| (e.id, e.hp))
        .collect();
    let mut groups: BTreeMap<u32, Vec<u32>> = BTreeMap::new();

    for tank in engaged {
        let mut best: Option<(f32, u32)> = None;
        for e in &obs.enemy_units {
            let d = (e.x - tank.x).hypot(e.z - tank.z);
            if d > max_range {
                continue;
            }
            let r_hp = rem_hp.get(&e.id).copied().unwrap_or(0.0);
            if r_hp <= 0.0 && best.is_some() {
                continue; // Doomed target — switch to the next live threat!
            }
            let hp_frac = (r_hp.max(1.0) / e.max_hp.max(1.0)).clamp(0.05, 1.0);
            let type_score = match e.kind {
                UnitKind::Tank => if prefer_armor { 28.0 } else { 14.0 },
                UnitKind::Helicopter => continue, // Tank cannons cannot hit airborne Helicopters!
                UnitKind::Engineer => 15.0,
                UnitKind::Infantry => {
                    if e.is_fortified() || e.is_garrisoned() {
                        if prefer_armor { 1.0 } else { 6.0 }
                    } else if prefer_armor {
                        7.5
                    } else {
                        11.5
                    }
                }
            };
            let doomed_pen = if r_hp <= 0.0 { -25.0 } else { 0.0 };
            let finish_mult = if prefer_armor && e.kind == UnitKind::Infantry && (e.is_fortified() || e.is_garrisoned()) {
                0.2
            } else {
                1.0
            };
            let score = type_score + (1.0 - hp_frac) * 10.0 * finish_mult - d * 0.14 + doomed_pen;
            if best.is_none_or(|b| score > b.0) {
                best = Some((score, e.id));
            }
        }
        let target_id = best.map(|b| b.1).or_else(|| {
            // Fall back to enemy production buildings strictly within max_range (no +4t leash!).
            obs.enemy_buildings
                .iter()
                .filter(|b| b.kind.is_production() && (b.x - tank.x).hypot(b.z - tank.z) <= max_range)
                .min_by(|a, b| (a.x - tank.x).hypot(a.z - tank.z).total_cmp(&(b.x - tank.x).hypot(b.z - tank.z)))
                .map(|b| b.id)
        });
        if let Some(tid) = target_id {
            if let Some(hp) = rem_hp.get_mut(&tid) {
                // Conservative expected damage per Tank shell (between 0.65x front=63.7 and 1.15x side=112.7).
                *hp -= 78.0;
            }
            groups.entry(tid).or_default().push(tank.id);
        }
    }

    let mut out: Vec<(u32, Vec<u32>)> = groups.into_iter().collect();
    out.sort_by_key(|(_, ids)| std::cmp::Reverse(ids.len()));
    out.truncate(3);
    out
}

/// Computes normalized vector from `(from_x, from_z)` toward `(to_x, to_z)`, defaulting to `(1, 0)`.
#[inline]
pub fn dir_norm(from_x: f32, from_z: f32, to_x: f32, to_z: f32) -> (f32, f32) {
    let dx = to_x - from_x;
    let dz = to_z - from_z;
    let len = dx.hypot(dz);
    if len < 1e-3 { (1.0, 0.0) } else { (dx / len, dz / len) }
}
