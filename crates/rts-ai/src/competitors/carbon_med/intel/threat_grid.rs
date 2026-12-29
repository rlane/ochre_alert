//! Spatial threat queries for anti-air Bazooka avoidance, armor safety, and anti-crush triggers.

use rts_sim::types::{ProjectileKind, UnitKind};
use rts_sim::vars::DefaultStats;

use crate::competitors::carbon_med::intel::enemy_tracker::EnemyTracker;
use crate::observe::BotObservation;

#[derive(Debug, Clone, Copy, serde::Serialize, serde::Deserialize)]
struct ThreatSource {
    x: f32,
    z: f32,
    range: f32,
    weight: f32,
}

/// Exact + coarse spatial threat evaluator built from live enemy sightings & gunfire noises.
#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct ThreatGrid {
    air_threats: Vec<ThreatSource>,
    tank_threats: Vec<ThreatSource>,
    enemy_tanks: Vec<(f32, f32, f32)>, // (x, z, hp_frac)
    enemy_inf_clusters: Vec<(f32, f32, usize)>,
}

impl ThreatGrid {
    pub fn update(&mut self, obs: &BotObservation<'_>, tracker: &EnemyTracker) {
        self.air_threats.clear();
        self.tank_threats.clear();
        self.enemy_tanks.clear();
        self.enemy_inf_clusters.clear();

        let mut inf_pts: Vec<(f32, f32, bool)> = Vec::new();
        for e in &obs.enemy_units {
            match e.kind {
                UnitKind::Infantry => {
                    let is_aa_ready = e.is_fortified() || e.is_garrisoned() || !e.is_moving();
                    if is_aa_ready {
                        // Bazooka AA range = 31t (+up to 20% in towers -> 37t); stay conservative.
                        let range = if e.is_garrisoned() { 36.0 } else { 33.0 };
                        let wt = if e.is_fortified() || e.is_garrisoned() {
                            1.5
                        } else {
                            0.9
                        };
                        self.air_threats.push(ThreatSource {
                            x: e.x,
                            z: e.z,
                            range,
                            weight: wt,
                        });
                        self.tank_threats.push(ThreatSource {
                            x: e.x,
                            z: e.z,
                            range: 32.5,
                            weight: 0.75 * wt,
                        });
                    }
                    inf_pts.push((e.x, e.z, e.is_fortified() || e.is_garrisoned()));
                }
                UnitKind::Tank => {
                    self.enemy_tanks.push((e.x, e.z, e.hp / e.max_hp.max(1.0)));
                    self.tank_threats.push(ThreatSource {
                        x: e.x,
                        z: e.z,
                        range: 49.0,
                        weight: 2.2,
                    });
                }
                UnitKind::Helicopter => {
                    if e.rocket_count > 0 || !e.is_low_ammo() {
                        self.air_threats.push(ThreatSource {
                            x: e.x,
                            z: e.z,
                            range: 32.0,
                            weight: 1.6,
                        });
                        self.tank_threats.push(ThreatSource {
                            x: e.x,
                            z: e.z,
                            range: 31.0,
                            weight: 1.4,
                        });
                    }
                }
                UnitKind::Engineer => {}
            }
        }

        // Factor recent shroud sightings at reduced decay weight for AA safety.
        for s in tracker.recent_units.values() {
            if obs.enemy_units.iter().any(|e| e.id == s.id) {
                continue;
            }
            let age_f = (obs.tick.saturating_sub(s.last_seen_tick) as f32) / 240.0;
            let w = (1.0 - age_f).max(0.2);
            match s.kind {
                UnitKind::Infantry if s.stationary || s.fortified_or_garr => {
                    self.air_threats.push(ThreatSource {
                        x: s.x,
                        z: s.z,
                        range: 33.0,
                        weight: 0.7 * w,
                    });
                }
                UnitKind::Tank => {
                    self.tank_threats.push(ThreatSource {
                        x: s.x,
                        z: s.z,
                        range: 48.0,
                        weight: 1.2 * w,
                    });
                }
                _ => {}
            }
        }

        // Factor recent gunfire noises (Bazooka / HeliRocket / TankShell) heard in fog.
        for n in &tracker.recent_noises {
            match n.kind {
                ProjectileKind::Bazooka | ProjectileKind::HeliRocket => {
                    self.air_threats.push(ThreatSource {
                        x: n.x,
                        z: n.z,
                        range: 32.0,
                        weight: 0.85,
                    });
                }
                ProjectileKind::TankShell => {
                    self.tank_threats.push(ThreatSource {
                        x: n.x,
                        z: n.z,
                        range: 48.0,
                        weight: 1.0,
                    });
                }
                _ => {}
            }
        }

        // Build simple greedy infantry cluster centroids (for Artillery / Tank engagement checks).
        for &(x, z, _fort) in &inf_pts {
            if let Some(c) = self
                .enemy_inf_clusters
                .iter_mut()
                .find(|c| (c.0 - x).hypot(c.1 - z) <= 10.0)
            {
                let k = c.2 as f32;
                c.0 = (c.0 * k + x) / (k + 1.0);
                c.1 = (c.1 * k + z) / (k + 1.0);
                c.2 += 1;
            } else {
                self.enemy_inf_clusters.push((x, z, 1));
            }
        }
    }

    /// Anti-air danger score at `(x, z)` from ready Bazookas & enemy rocket Helicopters.
    pub fn air_danger_at(&self, x: f32, z: f32) -> f32 {
        let mut danger = 0.0_f32;
        for t in &self.air_threats {
            let d = (x - t.x).hypot(z - t.z);
            if d < t.range + 4.0 {
                let falloff = (1.0 - ((d - t.range + 6.0) / 10.0).clamp(0.0, 1.0)).max(0.25);
                danger += t.weight * falloff;
            }
        }
        danger
    }

    /// Maximum anti-air danger sampled along the straight flight segment `(x0,z0) -> (x1,z1)`.
    pub fn segment_air_danger(&self, x0: f32, z0: f32, x1: f32, z1: f32) -> f32 {
        let mut worst = 0.0_f32;
        for i in 1..=5 {
            let t = i as f32 / 5.0;
            let px = x0 + (x1 - x0) * t;
            let pz = z0 + (z1 - z0) * t;
            worst = worst.max(self.air_danger_at(px, pz));
        }
        worst
    }

    /// Ground anti-armor danger score at `(x, z)` from enemy Tanks, Bazookas, and Helicopters.
    pub fn tank_danger_at(&self, x: f32, z: f32) -> f32 {
        let mut danger = 0.0_f32;
        for t in &self.tank_threats {
            let d = (x - t.x).hypot(z - t.z);
            if d < t.range + 3.0 {
                let falloff = (1.0 - ((d - t.range + 8.0) / 11.0).clamp(0.0, 1.0)).max(0.2);
                danger += t.weight * falloff;
            }
        }
        danger
    }

    /// Returns distance to closest enemy Tank (used for immediate anti-crush Fortify).
    pub fn nearest_enemy_tank_dist(&self, x: f32, z: f32) -> Option<(f32, (f32, f32))> {
        self.enemy_tanks
            .iter()
            .map(|&(tx, tz, _)| ((x - tx).hypot(z - tz), (tx, tz)))
            .min_by(|a, b| a.0.total_cmp(&b.0))
    }

    /// Returns the densest enemy Infantry cluster `(x, z, count)` if any.
    pub fn densest_enemy_inf_cluster(&self) -> Option<(f32, f32, usize)> {
        self.enemy_inf_clusters
            .iter()
            .copied()
            .max_by_key(|c| c.2)
    }

    /// Finds the highest-value FoW-visible enemy target cluster within `max_dist` of `(ref_x, ref_z)`
    /// that has ZERO friendly/ally units within `13.0t` (preventing scatter/splash self-damage).
    /// Returns `(x, z, estimated_damage_value)`.
    pub fn best_artillery_target(
        &self,
        obs: &BotObservation<'_>,
        ref_x: f32,
        ref_z: f32,
        max_dist: f32,
    ) -> Option<(f32, f32, f32)> {
        let mut best: Option<(f32, f32, f32)> = None;
        let cands = self
            .enemy_inf_clusters
            .iter()
            .map(|&(x, z, _)| (x, z))
            .chain(
                obs.enemy_units
                    .iter()
                    .filter(|e| e.is_fortified() || e.is_garrisoned() || !e.is_moving())
                    .map(|e| (e.x, e.z)),
            );
        for (cx, cz) in cands {
            if (cx - ref_x).hypot(cz - ref_z) > max_dist {
                continue;
            }
            if obs
                .my_units
                .iter()
                .chain(obs.ally_units.iter())
                .any(|u| !u.kind.is_air() && (u.x - cx).hypot(u.z - cz) < 13.0)
            {
                continue;
            }
            let mut val = 0.0_f32;
            for e in &obs.enemy_units {
                if (e.x - cx).hypot(e.z - cz) > 8.5 {
                    continue;
                }
                val += match e.kind {
                    UnitKind::Infantry => {
                        80.0 * if e.is_fortified() || e.is_garrisoned() {
                            1.25
                        } else if !e.is_moving() {
                            1.0
                        } else {
                            0.45
                        }
                    }
                    UnitKind::Tank => 400.0 * if !e.is_moving() { 0.70 } else { 0.30 },
                    UnitKind::Engineer => 100.0 * 0.80,
                    UnitKind::Helicopter => 0.0,
                };
            }
            if obs
                .enemy_buildings
                .iter()
                .any(|b| b.kind.is_production() && (b.x - cx).hypot(b.z - cz) <= 9.0)
            {
                val += 160.0;
            }
            if val > 0.0 && best.is_none_or(|b| val > b.2) {
                best = Some((cx, cz, val));
            }
        }
        best
    }

    /// Total enemy ground/air threat around `(x, z)` within `radius`.
    pub fn local_enemy_danger(&self, obs: &BotObservation<'_>, x: f32, z: f32, radius: f32) -> f32 {
        let r_sq = radius * radius;
        obs.enemy_units
            .iter()
            .filter(|e| (e.x - x).powi(2) + (e.z - z).powi(2) <= r_sq)
            .map(|e| e.kind.credit_cost() as f32)
            .sum()
    }
}
