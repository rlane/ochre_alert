//! Engineer jobs: flee, build, assist, repair, Derricks, salvage.

use std::collections::BTreeSet;

use rts_sim::types::{BuildingKind, UnitKind};
use rts_sim::vars::DefaultStats;

use crate::apm::CommandPriority;
use crate::observe::{BotObservation, ObservedBuilding, ObservedUnit};

use super::economy::{Economy, Job};
use super::intel::Intel;
use super::orders::{dist, Orders};

/// Derricks worth sending Engineers to, nearest first.
pub(super) fn derrick_targets<'a>(obs: &'a BotObservation<'_>, intel: &Intel) -> Vec<&'a ObservedBuilding> {
    if intel.hot {
        return Vec::new();
    }
    let (hx, hz) = intel.home();
    let (ex, ez) = intel.enemy_anchor(obs);
    let mut out: Vec<&ObservedBuilding> = obs
        .oil_derricks
        .iter()
        .filter(|d| {
            if d.team == obs.team_id
                || intel.enemy_strength_near(obs, d.x, d.z, 26.0) > 0.0
                || intel.sites.values().any(|s| dist(s.x, s.z, d.x, d.z) < 34.0)
            {
                return false;
            }
            let ours_side = dist(hx, hz, d.x, d.z) <= dist(ex, ez, d.x, d.z) * 1.05;
            let escorted = obs
                .my_units
                .iter()
                .filter(|u| u.kind != UnitKind::Engineer && dist(u.x, u.z, d.x, d.z) < 24.0)
                .count()
                >= 3;
            ours_side || escorted
        })
        .collect();
    out.sort_by(|a, b| dist(a.x, a.z, hx, hz).total_cmp(&dist(b.x, b.z, hx, hz)));
    out
}

impl Economy {
    pub(super) fn engineers(
        &mut self,
        obs: &BotObservation<'_>,
        intel: &Intel,
        orders: &mut Orders,
        wanted: Option<BuildingKind>,
    ) {
        let mut free: Vec<&ObservedUnit> = obs
            .my_units
            .iter()
            .filter(|u| u.kind == UnitKind::Engineer)
            .collect();
        let (rx, rz) = intel.along_axis(obs, -10.0);

        // 1. Get out of harm's way.
        free.retain(|e| {
            let threatened = intel.danger(obs, e.x, e.z, 18.0);
            if threatened {
                orders.move_to(obs, CommandPriority::CriticalSurvival, &[*e], rx, rz);
            }
            !threatened
        });

        // 2. Construction job.
        if let Some(job) = self.job {
            let started = obs
                .my_buildings
                .iter()
                .any(|b| b.kind == job.kind && dist(b.x, b.z, job.x, job.z) < 6.0);
            let builder = obs.my_units.iter().find(|u| u.id == job.builder);
            let rejected = builder.is_some_and(|b| {
                orders.build_sent_at(b.id).is_some_and(|sent| {
                    obs.tick.saturating_sub(sent) > 30 && !b.is_busy && !b.is_working()
                })
            });
            let blocked =
                !started && !crate::planner::is_valid_build_site(obs, job.kind, job.x, job.z);
            if started || builder.is_none() || rejected || blocked || wanted != Some(job.kind) {
                if rejected || blocked {
                    self.failed_sites.push((job.x, job.z));
                }
                orders.forget(job.builder);
                self.job = None;
            }
        }
        // A builder forced to flee hands the job to someone who is not.
        if let Some(job) = self.job {
            if !free.is_empty() && !free.iter().any(|u| u.id == job.builder) {
                orders.forget(job.builder);
                self.job = None;
            }
        }
        if self.job.is_none() {
            if let Some(kind) = wanted {
                let builder_at = free.first().map_or(intel.home(), |e| (e.x, e.z));
                let site = self
                    .find_site(obs, intel, kind)
                    .or_else(|| Self::find_any_site(obs, builder_at, kind));
                if let Some((x, z)) = site {
                    if let Some(b) = free.iter().min_by(|a, b| {
                        let cost = |e: &&&ObservedUnit| {
                            dist(e.x, e.z, x, z) + if e.is_working() { 40.0 } else { 0.0 }
                        };
                        cost(a).total_cmp(&cost(b))
                    })
                    {
                        self.job = Some(Job {
                            kind,
                            x,
                            z,
                            builder: b.id,
                        });
                    }
                }
            }
        }
        if let Some(job) = self.job {
            if let Some(i) = free.iter().position(|u| u.id == job.builder) {
                let cost = f32::from(job.kind.credit_cost());
                let away = cost - obs.economy.credits;
                // Walk over shortly before the money is there.
                if orders.build_sent_at(job.builder).is_some() {
                    // Never overwrite a BuildOrder in flight.
                    free.remove(i);
                } else if away <= 0.0 {
                    let b = free.remove(i);
                    orders.build(obs, b, job.kind, job.x, job.z);
                } else if away <= 450.0 {
                    // Hold the builder at the site well before the money arrives.
                    let b = free.remove(i);
                    let (sx, sz) =
                        obs.find_nearest_fair_passable(UnitKind::Engineer, job.x, job.z + 4.0, 5);
                    orders.move_to(obs, CommandPriority::TacticalMicro, &[b], sx, sz);
                }
            }
        }

        // 3. Speed up foundations (two extra hands at most).
        if let Some(f) = obs.my_buildings.iter().find(|b| !b.is_complete()) {
            free.sort_by(|a, b| dist(a.x, a.z, f.x, f.z).total_cmp(&dist(b.x, b.z, f.x, f.z)));
            let n = free
                .iter()
                .take(2)
                .filter(|u| dist(u.x, u.z, f.x, f.z) < 45.0)
                .count();
            let crew: Vec<&ObservedUnit> = free.drain(..n).collect();
            orders.work(obs, &crew, f.id);
        }

        // 4. Stacked repair of damaged production, worst first.
        let damaged = obs
            .my_buildings
            .iter()
            .filter(|b| b.is_complete() && b.hp < b.max_hp * 0.92)
            .min_by(|a, b| a.hp.total_cmp(&b.hp));
        if let Some(d) = damaged {
            free.sort_by(|a, b| dist(a.x, a.z, d.x, d.z).total_cmp(&dist(b.x, b.z, d.x, d.z)));
            let n = free.len().min(3);
            let crew: Vec<&ObservedUnit> = free.drain(..n).collect();
            orders.work(obs, &crew, d.id);
        }

        // 5. Oil Derricks: two Engineers each.
        for d in derrick_targets(obs, intel) {
            if free.is_empty() {
                break;
            }
            free.sort_by(|a, b| dist(a.x, a.z, d.x, d.z).total_cmp(&dist(b.x, b.z, d.x, d.z)));
            let n = free.len().min(2);
            let crew: Vec<&ObservedUnit> = free.drain(..n).collect();
            orders.work(obs, &crew, d.id);
        }

        // 6. Salvage, then wait at the rear.
        let (hx, hz) = intel.home();
        let (ex, ez) = intel.enemy_anchor(obs);
        let mut claimed = BTreeSet::new();
        for e in free {
            let pile = obs
                .visible_scrap
                .iter()
                .filter(|s| {
                    !claimed.contains(&s.id)
                        && intel.enemy_strength_near(obs, s.x, s.z, 24.0) == 0.0
                        && (dist(hx, hz, s.x, s.z) < dist(ex, ez, s.x, s.z) * 0.8
                            || obs.my_units.iter().any(|u| {
                                u.kind == UnitKind::Tank && dist(u.x, u.z, s.x, s.z) < 24.0
                            }))
                })
                .max_by(|a, b| {
                    let worth = |x: f32, z: f32, v: u16| f32::from(v) / (dist(e.x, e.z, x, z) + 25.0);
                    worth(a.x, a.z, a.credit_value).total_cmp(&worth(b.x, b.z, b.credit_value))
                });
            if let Some(s) = pile {
                claimed.insert(s.id);
                orders.salvage(obs, e, s.id, s.x, s.z);
            } else if dist(e.x, e.z, rx, rz) > 16.0 && !e.is_busy {
                orders.move_to(obs, CommandPriority::Housekeeping, &[e], rx, rz);
            }
        }
    }
}
