//! Construction, production budgeting and Engineer jobs.

use std::collections::BTreeSet;

use rts_sim::vars::DefaultStats;
use rts_sim::types::{BuildingKind, UnitKind};

use crate::apm::CommandPriority;
use crate::observe::{BotObservation, ObservedBuilding, ObservedUnit};

use super::genes::Params;
use super::intel::{strength, Intel};
use super::orders::{dist, Orders};

/// Count the teammate's Infantry toward the shared screen (2v2).
const TEAM_SCREEN: bool = true;

#[derive(Clone, Copy)]
struct Job {
    kind: BuildingKind,
    x: f32,
    z: f32,
    builder: u32,
}

pub struct Economy {
    params: Params,
    job: Option<Job>,
    failed_sites: Vec<(f32, f32)>,
}

fn count(obs: &BotObservation<'_>, kind: BuildingKind) -> usize {
    obs.my_buildings.iter().filter(|b| b.kind == kind).count()
}

fn units(obs: &BotObservation<'_>, kind: UnitKind) -> usize {
    obs.my_units.iter().filter(|u| u.kind == kind).count()
}

/// Defenders wanted against the rush seen so far.
fn rush_screen(intel: &Intel) -> usize {
    if intel.hot {
        intel.rush_size.clamp(10, 14)
    } else {
        // Massing at home: keep a solid screen and the money flowing.
        7
    }
}

/// Enemy strength close to our production and how much of ours is there to meet it.
fn base_pressure(obs: &BotObservation<'_>) -> (f32, f32) {
    let near = |u: &ObservedUnit| {
        obs.my_buildings
            .iter()
            .any(|b| dist(u.x, u.z, b.x, b.z) < 36.0)
    };
    let enemy = obs.enemy_units.iter().filter(|u| near(u)).map(strength).sum();
    let ours = obs.my_units.iter().filter(|u| near(u)).map(strength).sum();
    (enemy, ours)
}

/// Derricks worth sending Engineers to, nearest first.
fn derrick_targets<'a>(obs: &'a BotObservation<'_>, intel: &Intel) -> Vec<&'a ObservedBuilding> {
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

fn site_is_clear(obs: &BotObservation<'_>, kind: BuildingKind, cx: f32, cz: f32) -> bool {
    if !crate::planner::is_valid_build_site_with_spacing(obs, kind, cx, cz, 3.0) {
        return false;
    }
    let (fx, fz) = kind.footprint();
    let (hx, hz) = (i32::from(fx) / 2, i32::from(fz) / 2);
    let (bx, bz) = (cx.floor() as i32, cz.floor() as i32);
    let terrain = obs.terrain;
    let sdf_ok = terrain.river_sdf.len() == terrain.cells.len();
    // One extra tile all round keeps exits open.
    for dz in -hz - 1..=hz + 1 {
        for dx in -hx - 1..=hx + 1 {
            let (ix, iz) = (bx + dx, bz + dz);
            if ix < 4 || iz < 4 || ix >= obs.map_width as i32 - 4 || iz >= obs.map_height as i32 - 4
            {
                return false;
            }
            let cell = terrain.cell_at(ix as u32, iz as u32);
            if !cell.is_buildable() {
                return false;
            }
            if sdf_ok && terrain.river_sdf[terrain.index(ix as u32, iz as u32)] < 0.8 {
                return false;
            }
        }
    }
    true
}

impl Economy {
    pub fn new(params: Params) -> Self {
        Self {
            params,
            job: None,
            failed_sites: Vec::new(),
        }
    }

    fn find_site(
        &self,
        obs: &BotObservation<'_>,
        intel: &Intel,
        kind: BuildingKind,
    ) -> Option<(f32, f32)> {
        let (hx, hz) = intel.home();
        let (ex, ez) = intel.enemy_anchor(obs);
        let toward = (ez - hz).atan2(ex - hx);
        // Barracks forward, everything else tucked behind.
        let base = if kind == BuildingKind::Barracks {
            toward
        } else {
            toward + std::f32::consts::PI
        };
        for ring in 1..=28 {
            let r = 3.0 + ring as f32 * 3.2;
            for step in 0..28 {
                let turn = ((step + 1) / 2) as f32 * if step % 2 == 0 { 1.0 } else { -1.0 };
                let a = base + turn * std::f32::consts::TAU / 28.0;
                let x = (hx + a.cos() * r).floor() + 0.5;
                let z = (hz + a.sin() * r).floor() + 0.5;
                let failed = self
                    .failed_sites
                    .iter()
                    .any(|&(fx, fz)| dist(fx, fz, x, z) < 4.0);
                if !failed && site_is_clear(obs, kind, x, z) {
                    return Some((x, z));
                }
            }
        }
        None
    }

    /// Any legal site within reach, for when [`Self::find_site`] has none: with many allies on a wooded
    /// map, the good ground near the base is soon taken. Looks close to the builder, who can then go on to
    /// the next site quickly if a teammate gets there first. Teammates start in different directions.
    fn find_any_site(
        obs: &BotObservation<'_>,
        (near_x, near_z): (f32, f32),
        kind: BuildingKind,
    ) -> Option<(f32, f32)> {
        const SPACING: f32 = 2.5;
        let first_angle = f32::from(obs.player_id) * 2.4;
        (2..48).find_map(|ring| {
            let r = ring as f32 * SPACING;
            let steps = (r * std::f32::consts::TAU / SPACING).ceil();
            (0..steps as u32).find_map(|step| {
                let a = first_angle + step as f32 / steps * std::f32::consts::TAU;
                let x = (near_x + a.cos() * r).floor() + 0.5;
                let z = (near_z + a.sin() * r).floor() + 0.5;
                crate::planner::is_valid_build_site(obs, kind, x, z).then_some((x, z))
            })
        })
    }

    fn wanted_building(&self, obs: &BotObservation<'_>) -> Option<BuildingKind> {
        if count(obs, BuildingKind::Barracks) == 0 {
            return Some(BuildingKind::Barracks);
        }
        if !obs
            .my_buildings
            .iter()
            .any(|b| b.kind == BuildingKind::Barracks && b.is_complete())
        {
            return None;
        }
        let factories = count(obs, BuildingKind::Factory);
        let second = factories == 1
            && (obs.economy.credits >= 2500.0
                || (obs.economy.credits >= self.params.second_factory_bank && units(obs, UnitKind::Tank) >= 4));
        if factories == 0 || second {
            return Some(BuildingKind::Factory);
        }
        None
    }

    /// Credits production must leave untouched for the next building.
    fn reserve(
        &self,
        obs: &BotObservation<'_>,
        intel: &Intel,
        wanted: Option<BuildingKind>,
    ) -> f32 {
        let Some(kind) = wanted else {
            return 0.0;
        };
        let (pressure, defence) = base_pressure(obs);
        if pressure > defence + 1.0 {
            return 0.0;
        }
        // Under a rush the screen comes first; tech money is only set aside once it stands.
        if intel.rush && kind == BuildingKind::Factory {
            return if units(obs, UnitKind::Infantry) >= rush_screen(intel) && pressure <= defence * 0.6 {
                f32::from(kind.credit_cost())
            } else {
                0.0
            };
        }
        // The first Factory is saved for as soon as a minimal screen exists, or once a good part
        // of it is banked, so that losing a few Infantry never restarts the savings.
        let screen = units(obs, UnitKind::Infantry) >= 3 && units(obs, UnitKind::Engineer) >= 2;
        if kind != BuildingKind::Factory
            || count(obs, BuildingKind::Factory) > 0
            || screen
            || obs.economy.credits >= 650.0
        {
            f32::from(kind.credit_cost())
        } else {
            0.0
        }
    }

    pub fn run(&mut self, obs: &BotObservation<'_>, intel: &Intel, orders: &mut Orders) {
        let wanted = self.wanted_building(obs);
        let reserve = self.reserve(obs, intel, wanted);
        self.engineers(obs, intel, orders, wanted);
        self.production(obs, intel, orders, reserve);
    }

    fn production(
        &self,
        obs: &BotObservation<'_>,
        intel: &Intel,
        orders: &mut Orders,
        reserve: f32,
    ) {
        let mut remaining_supply = obs.remaining_supply();
        if remaining_supply == 0 {
            return;
        }
        let mut credits = obs.economy.credits;
        let has_factory = obs
            .my_buildings
            .iter()
            .any(|b| b.kind == BuildingKind::Factory && b.is_complete());
        let engineers = units(obs, UnitKind::Engineer) + orders.training_count(UnitKind::Engineer);
        let own_infantry = units(obs, UnitKind::Infantry) + orders.training_count(UnitKind::Infantry);
        // In team games the teammate's Infantry is part of the same screen.
        let ally_infantry = obs
            .ally_units
            .iter()
            .filter(|u| u.kind == UnitKind::Infantry)
            .count();
        let infantry = if TEAM_SCREEN { own_infantry + ally_infantry } else { own_infantry };
        // Two allied bots face two enemies: scale the screens by less than 2x.
        let team_scale = if TEAM_SCREEN && !obs.ally_units.is_empty() { self.params.team_screen_scale } else { 1.0 };
        let (pressure, defence) = base_pressure(obs);
        let banked = !has_factory && reserve > 0.0 && credits >= 2150.0 && pressure == 0.0;
        let tanks = units(obs, UnitKind::Tank) + orders.training_count(UnitKind::Tank);
        // Tanks #1 and #2 outrank extra Engineers and screen.
        let armor_first = has_factory && tanks < 2 && pressure <= defence;

        let targets = derrick_targets(obs, intel).len();
        let want_engineers = if intel.hot {
            2
        } else if armor_first {
            if targets > 0 { 3 } else { 2 }
        } else if targets > 0 && infantry >= 2 {
            2 + targets.min(2)
        } else if has_factory && credits > 700.0 {
            3
        } else {
            2
        };
        let screen = if intel.rush {
            rush_screen(intel)
        } else if armor_first {
            3
        } else if has_factory {
            self.params.screen_infantry
        } else {
            // Match what we have seen coming.
            (intel.enemy_strength().ceil() as usize + 1).clamp(3, 8)
        };

        // Factories first: a Tank is the best use of credits once a screen exists.
        let mut tank_fund = 0.0;
        for b in obs
            .my_buildings
            .iter()
            .filter(|b| b.kind == BuildingKind::Factory && b.is_complete())
        {
            if b.queue_len >= 2 {
                continue;
            }
            let cost = f32::from(UnitKind::Tank.credit_cost());
            // Saving for a second Factory must not idle the one we have.
            let spare = if b.queue_len == 0 {
                credits
            } else {
                credits - reserve
            };
            if spare >= cost
                && remaining_supply >= UnitKind::Tank.supply_cost() as usize
                && (infantry >= 3 || pressure == 0.0)
            {
                orders.train(obs, b.id, UnitKind::Tank);
                credits -= cost;
                remaining_supply -= UnitKind::Tank.supply_cost() as usize;
            } else if b.queue_len == 0 {
                tank_fund = cost;
            }
        }

        for b in obs
            .my_buildings
            .iter()
            .filter(|b| b.kind == BuildingKind::Barracks && b.is_complete())
        {
            // Early insurance against a mass-Infantry opener; a confirmed rush gets all spare cash.
            let hedge = !has_factory
                && ((obs.tick < 3200 && (infantry as f32) < team_scale * (self.params.hedge_infantry
                        + if intel.enemy_infantry() >= 4 * if obs.ally_units.is_empty() { 1 } else { 2 } { 3 } else { 0 }) as f32)
                    || (intel.rush && obs.tick < 4400 && (infantry as f32) < team_scale * 16.0 && credits >= 400.0));
            let depth = if intel.rush && hedge { 3 } else if intel.hot || hedge { 2 } else { 1 };
            if banked || b.queue_len >= depth {
                continue;
            }
            let eng_cost = f32::from(UnitKind::Engineer.credit_cost());
            if engineers < want_engineers && (engineers == 0 || infantry >= 1 || engineers < 2) {
                let held = if armor_first && engineers >= 2 {
                    reserve + 400.0
                } else {
                    reserve
                };
                if credits >= eng_cost
                    && remaining_supply >= UnitKind::Engineer.supply_cost() as usize
                    && (engineers < 2 || credits - held >= eng_cost)
                {
                    orders.train(obs, b.id, UnitKind::Engineer);
                    credits -= eng_cost;
                    remaining_supply -= UnitKind::Engineer.supply_cost() as usize;
                }
                continue;
            }
            let cost = f32::from(UnitKind::Infantry.credit_cost());
            let free = credits - reserve;
            let core = (infantry as f32) < team_scale * screen as f32 && (free >= cost || (pressure > 0.0 && credits >= cost));
            // A base being overrun has no use for savings.
            let dying = pressure > defence + 1.0 && credits >= cost;
            let tank_saving = if has_factory { 400.0 } else { 0.0 };
            let surplus = own_infantry < self.params.infantry_cap && infantry < self.params.infantry_cap.max(30) && free - tank_fund.max(tank_saving) >= cost + 200.0;
            let bare = own_infantry < 3 && credits >= cost;
            if (core || surplus || dying || bare || (hedge && credits >= cost))
                && remaining_supply >= UnitKind::Infantry.supply_cost() as usize
            {
                orders.train(obs, b.id, UnitKind::Infantry);
                credits -= cost;
                remaining_supply -= UnitKind::Infantry.supply_cost() as usize;
            }
        }
    }

    fn engineers(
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
