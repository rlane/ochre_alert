//! Combined-arms unit micro-controllers (Engineer, Infantry, Tank, Helicopter).
//!
//! Strictly consumes FoW-filtered [`BotObservation`] and emits validated [`PlayerCommand`]s.

use std::collections::{BTreeMap, BTreeSet};

use rts_sim::vars::{defaults, DefaultStats};
use rts_sim::types::{BuildingKind, PlayerCommand, UnitKind, NEUTRAL_ID};

use crate::genome::BotGenome;
use crate::observe::{BotObservation, ObservedBuilding, ObservedUnit};
use super::rush::{mirrored_home, update_rush, RushPhase};
use super::planner::{desired_next_building, find_build_site, pick_exploration_target, TechFocus};

/// Tracks an in-flight `BuildOrder` (remember: site is NOT reserved until Engineer arrives!).
#[derive(Debug, Clone, Copy)]
pub struct PendingBuild {
    pub engineer_id: u32,
    pub kind: BuildingKind,
    pub x: f32,
    pub z: f32,
    pub issued_tick: u32,
}

/// Tank cannons reach 54 tiles; leave a little slack for target movement.
const FOCUS_R: f32 = 52.0;
/// Where attacking Tanks park relative to a visible ground enemy.
pub const TANK_STANDOFF: f32 = 38.0;
/// A wave only turns aside for enemies this close to it.
const WAVE_REACH: f32 = 70.0;
/// Infantry dig in once armor or air comes within Bazooka reach.
const DIG_IN_R: f32 = 25.0;
/// Fortified Bazookas reach 28 tiles.
const KITE_R: f32 = 30.0;
/// Infantry lead: they see 27 tiles, so this spots targets for the 54-tile cannons.
const SCREEN_LEAD: f32 = 14.0;

/// Persistent tactical memory for a single bot across decision ticks.
#[derive(Debug, Clone, Default)]
pub struct TacticalMemory {
    /// Tunable constants (see `genes.rs`).
    pub params: super::genes::Params,
    pub home_pos: Option<(f32, f32)>,
    pub pending_build: Option<PendingBuild>,
    pub build_retry_count: u32,
    pub rallied_buildings: Vec<u32>,
    /// Helicopters currently returning to / reloading at a friendly Helipad.
    pub reloading_helis: BTreeSet<u32>,
    /// Last-seen positions of enemy production buildings (remembered even in shroud).
    pub remembered_enemy_buildings: Vec<(f32, f32)>,
    /// Civilian building IDs recently observed firing garrisoned enemy shots (`id -> last_seen_tick`).
    pub contested_civ_buildings: BTreeMap<u32, u32>,
    /// Committed exploration/attack sector so armies don't oscillate mid-march.
    pub committed_sector: Option<(f32, f32, u32)>,
    /// Units already released into an active combined-arms assault wave (newly built units stage first!).
    pub committed_attackers: BTreeSet<u32>,
    pub wave_state_tick: u32,
    /// Cooldown tick per unit ID to avoid spamming redundant orders every tick.
    pub last_order_tick: BTreeMap<u32, u32>,
    /// Synchronized group-order ticks for Infantry & Tank formations (prevents staggered 1-unit Move spam!).
    pub last_inf_group_cmd_tick: u32,
    pub last_tank_group_cmd_tick: u32,
    pub scout_phase: u32,
    /// FoW-fair threat memory: last sighting of every enemy combat unit (`id -> sighting`).
    pub enemy_seen: BTreeMap<u32, SeenEnemy>,
    /// Tick until which no new assault wave may be committed (after a tactical retreat).
    pub retreat_until: u32,
    /// Number of tactical retreats performed (raises the next wave's required power margin).
    pub retreats: u32,
    /// Tick of our last Engineer `QueueUnit` (queued units are invisible until spawned).
    pub last_eng_queue_tick: u32,
    /// Combat power of our own combat units lost so far.
    pub my_lost_value: f32,
    /// Estimated combat power of enemy combat units we destroyed (FoW-fair kill detection).
    pub enemy_killed_value: f32,
    /// Booked kills by unit id, reversed if the "dead" unit shows up again.
    pub booked_kills: BTreeMap<u32, f32>,
    pub my_units_prev: BTreeMap<u32, UnitKind>,
    /// Combat power our teammates lost (kills are booked for the whole team, so losses must be).
    pub ally_lost_value: f32,
    pub ally_units_prev: BTreeMap<u32, UnitKind>,
    /// Early Infantry timing-attack state (see `rush.rs`).
    pub rush: RushPhase,
    /// Garrisons are emptied (and stay empty) until this tick after a wave launches.
    pub no_garrison_until: u32,
    /// Infantry exploring our half for Oil Derricks (one per flank) and their current goals.
    /// Slot 2 is the watcher posted outside the enemy base.
    pub scouts: [Option<u32>; 3],
    pub watchers_sent: u32,
    /// Dug-in lookouts ahead of the home Tank line.
    pub pickets: [super::pickets::Picket; 2],
    /// The wave has formed up outside the enemy base and may go in; tick its head arrived there.
    pub wave_formed: bool,
    pub wave_head_tick: Option<u32>,
    /// Trade balance (our losses minus kills) when the wave launched.
    pub launch_balance: f32,
    /// Houses the enemy was seen shooting from: id -> (x, z, occupants, last seen tick).
    pub nests: BTreeMap<u32, (f32, f32, usize, u32)>,
    pub scout_goals: [Option<(f32, f32)>; 2],
    /// Current forced target of each razing / Engineer-hunting rusher.
    pub rush_jobs: BTreeMap<u32, u32>,
    /// Last focus-fire target ordered per Tank.
    pub tank_targets: BTreeMap<u32, u32>,
    pub rush_sweep: u32,
    pub rush_sweep_tick: u32,
    /// Engineer -> Oil Derrick capture assignments.
    pub derrick_jobs: BTreeMap<u32, u32>,
}

/// Last-known sighting of an enemy unit (strictly from `obs.enemy_units`).
#[derive(Debug, Clone, Copy)]
pub struct SeenEnemy {
    pub kind: UnitKind,
    pub x: f32,
    pub z: f32,
    pub tick: u32,
    pub fortified: bool,
}

/// Rough combat-power weight of a unit kind (Infantry = 1.0).
#[inline]
pub fn unit_power(kind: UnitKind) -> f32 {
    match kind {
        UnitKind::Engineer => 0.0,
        UnitKind::Infantry => 1.0,
        UnitKind::Tank => 4.2,
        UnitKind::Helicopter => 4.0,
    }
}

impl TacticalMemory {
    /// Symmetric-economy prior on the enemy team's current army power: both sides earn the same
    /// income, so it is roughly our team's army plus our losses minus what we have killed.
    pub fn enemy_army_prior(&self, obs: &BotObservation<'_>) -> f32 {
        let my_value: f32 = obs
            .my_units
            .iter()
            .chain(obs.ally_units.iter())
            .filter(|u| u.kind != UnitKind::Engineer)
            .map(|u| unit_power(u.kind))
            .sum();
        (my_value + self.my_lost_value + self.ally_lost_value - self.enemy_killed_value).max(0.0)
    }

    pub fn enemy_power_est(&self, tick: u32) -> f32 {
        self.enemy_seen
            .values()
            .filter(|s| tick.saturating_sub(s.tick) <= 1400)
            .map(|s| unit_power(s.kind) * if s.fortified { 1.4 } else { 1.0 })
            .sum()
    }

    /// Count of remembered enemy units of `kind` seen within the last ~70 seconds.
    pub fn enemy_count_est(&self, tick: u32, kind: UnitKind) -> usize {
        self.enemy_seen
            .values()
            .filter(|s| s.kind == kind && tick.saturating_sub(s.tick) <= 1400)
            .count()
    }

    /// Enemy power (live + sightings in the last 10s) within `r` tiles of `(x, z)`.
    pub fn enemy_power_near(&self, tick: u32, x: f32, z: f32, r: f32) -> f32 {
        self.enemy_seen
            .values()
            .filter(|s| tick.saturating_sub(s.tick) <= 200 && dist_sq(s.x, s.z, x, z) < r * r)
            .map(|s| unit_power(s.kind) * if s.fortified { 1.6 } else { 1.0 })
            .sum()
    }
}

impl TacticalMemory {
    /// Updates `home_pos`, prunes dead units/reloads, and refreshes remembered enemy structures.
    pub fn refresh(&mut self, obs: &BotObservation<'_>, genome: &BotGenome) {
        // 1. Anchor home_pos to our own Barracks/Factory/Helipad, or starting/respawned Engineer, or teammate Barracks.
        if let Some(b) = obs.my_buildings.first() {
            self.home_pos = Some((b.x, b.z));
        } else if self.home_pos.is_none() || obs.my_units.iter().any(|u| u.kind == UnitKind::Engineer) {
            if let Some(eng) = obs.my_units.iter().find(|u| u.kind == UnitKind::Engineer) {
                // If we lost all buildings and respawned at a teammate Barracks, re-anchor!
                if obs.my_buildings.is_empty() || self.home_pos.is_none() {
                    self.home_pos = Some((eng.x, eng.z));
                }
            } else if let Some(ally_b) = obs.ally_buildings.first() {
                self.home_pos = Some((ally_b.x, ally_b.z));
            }
        }

        // 2. Clear pending_build once the foundation appears nearby, or if Engineer died / timed out
        if let Some(pb) = self.pending_build {
            let eng_alive = obs.my_units.iter().any(|u| u.id == pb.engineer_id);
            let foundation_spawned = obs.my_buildings.iter().any(|b| {
                b.kind == pb.kind && dist_sq(b.x, b.z, pb.x, pb.z) < 9.0 * 9.0
            });
            // A builder still walking to a distant site keeps its order.
            let age = obs.tick.saturating_sub(pb.issued_tick);
            let walking = obs.my_units.iter().any(|u| u.id == pb.engineer_id && u.is_moving());
            let timed_out = age > 900 || (age > 220 && !walking);
            if foundation_spawned {
                self.pending_build = None;
                self.build_retry_count = 0;
            } else if !eng_alive || timed_out {
                self.pending_build = None;
                self.build_retry_count = self.build_retry_count.wrapping_add(1);
            }
        }

        // 3. Prune reloading_helis once reloaded to full rockets or destroyed
        self.reloading_helis.retain(|&hid| {
            obs.my_units
                .iter()
                .find(|u| u.id == hid)
                .is_some_and(|u| u.rocket_count < defaults().helicopter.max_rockets)
        });

        // 3b. Drop Derrick jobs of dead Engineers.
        self.derrick_jobs.retain(|id, _| obs.my_units.iter().any(|u| u.id == *id));

        // 4. Prune dead units from last_order_tick periodically
        if obs.tick.is_multiple_of(100) {
            let alive: BTreeSet<u32> = obs.my_units.iter().map(|u| u.id).collect();
            self.last_order_tick.retain(|id, _| alive.contains(id));
        }

        // 4b. Threat memory: record every visible enemy unit; forget stale / disproven sightings.
        for e in &obs.enemy_units {
            if let Some(p) = self.booked_kills.remove(&e.id) {
                self.enemy_killed_value -= p;
            }
            self.enemy_seen.insert(
                e.id,
                SeenEnemy {
                    kind: e.kind,
                    x: e.x,
                    z: e.z,
                    tick: obs.tick,
                    fortified: e.is_fortified() || e.is_garrisoned(),
                },
            );
        }
        let now = obs.tick;
        // Kill detection: a recently-seen enemy whose last spot is still in live vision next to
        // our forces has almost certainly died -> book the kill and drop it from threat memory.
        let mut killed: Vec<u32> = Vec::new();
        for (&id, s) in &self.enemy_seen {
            if s.tick == now || now.saturating_sub(s.tick) > 24 || s.kind == UnitKind::Engineer {
                continue;
            }
            // The spot and its surroundings must be in live vision, otherwise the unit may simply
            // have stepped back into the fog.
            let in_plain_view = [(0.0, 0.0), (3.5, 0.0), (-3.5, 0.0), (0.0, 3.5), (0.0, -3.5)]
                .iter()
                .all(|(dx, dz)| obs.fow_at(s.x + dx, s.z + dz) == rts_sim::FowState::Visible);
            if !in_plain_view {
                continue;
            }
            let near_ours = obs
                .my_units
                .iter()
                .chain(obs.ally_units.iter())
                .any(|u| u.kind != UnitKind::Engineer && dist_sq(u.x, u.z, s.x, s.z) < 26.0 * 26.0);
            if near_ours {
                killed.push(id);
            }
        }
        for id in killed {
            if let Some(s) = self.enemy_seen.remove(&id) {
                self.enemy_killed_value += unit_power(s.kind);
                self.booked_kills.insert(id, unit_power(s.kind));
            }
        }
        // Own combat losses (exact).
        let mut cur: BTreeMap<u32, UnitKind> = BTreeMap::new();
        for u in &obs.my_units {
            cur.insert(u.id, u.kind);
        }
        for (id, k) in &self.my_units_prev {
            if *k != UnitKind::Engineer && !cur.contains_key(id) {
                self.my_lost_value += unit_power(*k);
            }
        }
        self.my_units_prev = cur;
        let ally: BTreeMap<u32, UnitKind> = obs.ally_units.iter().map(|u| (u.id, u.kind)).collect();
        for (id, k) in &self.ally_units_prev {
            if !ally.contains_key(id) {
                self.ally_lost_value += unit_power(*k);
            }
        }
        self.ally_units_prev = ally;
        self.enemy_seen.retain(|_, s| {
            let age = now.saturating_sub(s.tick);
            if age > 2400 {
                return false;
            }
            // Last-seen spot is in live vision but the unit is gone (moved or died): decay faster.
            if age > 60 && !s.kind.is_air() && obs.fow_at(s.x, s.z) == rts_sim::FowState::Visible {
                return age <= 400;
            }
            true
        });

        // 5. Record visible enemy production buildings in memory, and remove cleared ones in live vision
        for eb in &obs.enemy_buildings {
            if eb.kind.is_production()
                && !self
                    .remembered_enemy_buildings
                    .iter()
                    .any(|&(rx, rz)| dist_sq(rx, rz, eb.x, eb.z) < 8.0 * 8.0)
            {
                self.remembered_enemy_buildings.push((eb.x, eb.z));
            }
        }
        self.remembered_enemy_buildings.retain(|&(rx, rz)| {
            // Keep if outside live vision (shrouded) or if an enemy building is still visibly there
            if obs.fow_at(rx, rz) != rts_sim::FowState::Visible {
                return true;
            }
            obs.enemy_buildings
                .iter()
                .any(|eb| eb.kind.is_production() && dist_sq(eb.x, eb.z, rx, rz) < 9.0 * 9.0)
        });

        // 5b. Track civilian buildings observed housing revealed enemy fire or already under
        //     allied urban demolition (100% FoW-fair: only uses visible enemy fire & visible HP!)
        for e in &obs.enemy_units {
            if e.is_garrisoned() {
                if let Some(civ) = obs
                    .civilian_buildings
                    .iter()
                    .find(|c| c.team != obs.team_id && dist_sq(e.x, e.z, c.x, c.z) < 6.5 * 6.5)
                {
                    self.contested_civ_buildings.insert(civ.id, obs.tick);
                }
            }
        }
        // (Damage alone proves nothing: whole waves used to stop and shell empty ruins.)
        self.contested_civ_buildings.retain(|&cid, seen_tick| {
            obs.tick.saturating_sub(*seen_tick) <= 500
                && obs
                    .civilian_buildings
                    .iter()
                    .any(|c| c.id == cid && c.team != obs.team_id)
        });

        // 6. Advance committed exploration sector only once actually scouted/cleared or timed out
        if let Some((sx, sz, set_tick)) = self.committed_sector {
            let cleared = obs.fow_at(sx, sz) == rts_sim::FowState::Visible
                && !obs
                    .enemy_buildings
                    .iter()
                    .any(|eb| eb.kind.is_production() && dist_sq(eb.x, eb.z, sx, sz) < 26.0 * 26.0)
                && !obs
                    .enemy_units
                    .iter()
                    .any(|eu| dist_sq(eu.x, eu.z, sx, sz) < 22.0 * 22.0);
            let timed_out = obs.tick.saturating_sub(set_tick) > 450;
            if cleared || timed_out {
                self.committed_sector = None;
                self.scout_phase = self.scout_phase.wrapping_add(1);
            }
        }
        if self.committed_sector.is_none() {
            let (hx, hz) = self.home(obs);
            let (nx, nz) = pick_exploration_target(
                obs,
                hx,
                hz,
                &self.remembered_enemy_buildings,
                self.scout_phase,
                false,
            );
            self.committed_sector = Some((nx, nz, obs.tick));
        }

        // 7. Power-aware wave commit + tactical retreat (FoW-fair threat memory).
        //    Never commit the base defense just because a scout poked us, never trickle units
        //    into a superior defended position, and pull a losing wave back home to regroup.
        let _ = genome;
        update_rush(obs, self);
        if self.rush != RushPhase::Done {
            return;
        }
        let alive_ids: BTreeSet<u32> = obs.my_units.iter().map(|u| u.id).collect();
        self.committed_attackers.retain(|id| alive_ids.contains(id));

        let mut reserve_ids: Vec<u32> = Vec::new();
        let mut reserve_power = 0.0_f32;
        let mut committed_power = 0.0_f32;
        let (mut csx, mut csz, mut ccnt) = (0.0_f32, 0.0_f32, 0usize);
        for u in &obs.my_units {
            if u.is_garrisoned()
                || self.scouts.contains(&Some(u.id))
                || self.pickets.iter().any(|p| p.unit == Some(u.id))
            {
                continue;
            }
            let hp_frac = (u.hp / u.max_hp.max(1.0)).clamp(0.0, 1.0);
            let p = match u.kind {
                UnitKind::Infantry => 1.0,
                UnitKind::Tank => unit_power(UnitKind::Tank) * (0.4 + 0.6 * hp_frac),
                UnitKind::Helicopter if u.rocket_count > 0 => {
                    unit_power(UnitKind::Helicopter) * (0.4 + 0.6 * hp_frac)
                }
                _ => continue,
            };
            if self.committed_attackers.contains(&u.id) {
                committed_power += p;
                csx += u.x;
                csz += u.z;
                ccnt += 1;
            } else {
                reserve_ids.push(u.id);
                reserve_power += p;
            }
        }
        let (hx, hz) = self.home(obs);

        let has_factory = obs
            .my_buildings
            .iter()
            .any(|b| b.kind == BuildingKind::Factory && b.is_complete());
        let has_helipad = obs
            .my_buildings
            .iter()
            .any(|b| b.kind == BuildingKind::Helipad && b.is_complete());
        let has_t2 = has_factory || has_helipad;
        let near_cap = (obs.economy.unit_count as usize) * 4 >= (obs.economy.unit_cap as usize) * 3;
        let enemy_power = self.enemy_power_est(obs.tick);
        let margin = 1.15 + 0.1 * (self.retreats.min(2) as f32);
        let base_need = if has_t2 { self.params.launch_power } else { 12.0 };
        // The symmetric-economy prior fades the longer we wait, so it can delay but never lock us.
        let waited = obs.tick.saturating_sub(self.wave_state_tick);
        // Attacking a defended base at parity loses badly, so early on demand a real edge; winning
        // a fight at home lowers the prior and releases the counter-attack at once.
        let prior_factor = self.params.prior_margin - 0.3 * (waited as f32 / 3600.0).min(1.0);
        // Late game the symmetric prior overstates a broken enemy (it ignores their lost
        // buildings/income) and stalls the close-out into a timeout: bound it by what we see.
        let mut prior_need = self.enemy_army_prior(obs) * prior_factor;
        if obs.tick > 9600 {
            // An army we simply have not seen lately is not a broken one, until time runs short.
            let floor = if obs.tick > 15600 { 0.0 } else { self.enemy_army_prior(obs) * 0.9 };
            prior_need = prior_need.min((enemy_power * 1.6 + 8.0).max(floor));
        }
        // Teams launch together: sightings cover both rivals, so weigh them against both armies.
        let ally_power: f32 = obs
            .ally_units
            .iter()
            .filter(|u| !u.is_garrisoned())
            .map(|u| unit_power(u.kind))
            .sum();
        let team = !obs.ally_units.is_empty() || !obs.ally_buildings.is_empty();
        let base_need = if team { base_need * self.params.team_power_scale } else { base_need };
        let need = (enemy_power * margin + 2.0).max(base_need).max(prior_need);
        let ally_calls = obs.team_pings.iter().any(|p| {
            p.player_id != obs.player_id
                && p.kind == rts_sim::types::MapPingKind::Attack
                && p.age_ticks < 240
        });

        // 7a. Tactical retreat: the committed wave is outgunned near its centroid (or has been
        //     whittled down far below a viable strike force) -> regroup at home.
        if ccnt > 0 {
            let cx = csx / ccnt as f32;
            let cz = csz / ccnt as f32;
            let far_from_home = dist_sq(cx, cz, hx, hz) > 45.0 * 45.0;
            let local_enemy = self.enemy_power_near(obs.tick, cx, cz, 45.0);
            let local_mine: f32 = obs
                .my_units
                .iter()
                .chain(obs.ally_units.iter())
                .filter(|u| !u.is_garrisoned() && dist_sq(u.x, u.z, cx, cz) < 42.0 * 42.0)
                .map(|u| unit_power(u.kind) * (0.4 + 0.6 * (u.hp / u.max_hp.max(1.0)).clamp(0.0, 1.0)))
                .sum();
            // Walking away hands over the wreck field and takes free hits, so only a clear
            // disadvantage justifies it; hold a little longer over salvage or close to home.
            let salvage: f32 = obs
                .visible_scrap
                .iter()
                .filter(|s| dist_sq(s.x, s.z, cx, cz) < 20.0 * 20.0)
                .map(|s| s.credit_value as f32)
                .sum();
            let mut tolerance = self.params.retreat_ratio;
            if salvage >= 300.0 {
                tolerance += 0.1;
            }
            if !far_from_home {
                tolerance += 0.1;
            }
            let outgunned = local_enemy > local_mine * tolerance + 1.0;
            let depleted = committed_power + reserve_power * 0.5 + ally_power < need * 0.55;
            if outgunned || depleted {
                for id in std::mem::take(&mut self.committed_attackers) {
                    self.last_order_tick.remove(&id);
                }
                self.retreat_until = obs.tick + if outgunned && far_from_home { 400 } else { 200 };
                if outgunned && far_from_home {
                    self.retreats = self.retreats.saturating_add(1);
                }
                self.wave_state_tick = obs.tick;
                return;
            }
        }

        if obs.tick < self.retreat_until || reserve_ids.is_empty() {
            return;
        }
        // Never launch a new wave while our own base is still being raided: defend first.
        let base_raided = obs.enemy_units.iter().any(|e| {
            e.kind != UnitKind::Engineer
                && obs
                    .my_buildings
                    .iter()
                    .any(|b| b.kind.is_production() && dist_sq(e.x, e.z, b.x, b.z) < 40.0 * 40.0)
        });
        if base_raided && committed_power <= 0.0 {
            return;
        }

        let total_power = reserve_power + committed_power + ally_power;

        let reserve_tanks = obs
            .my_units
            .iter()
            .filter(|u| u.kind == UnitKind::Tank && !self.committed_attackers.contains(&u.id))
            .count();
        let go = if committed_power > 0.0 {
            // Reinforce an active wave only in meaningful packets (no lone-unit trickle).
            total_power >= need * 0.8 && reserve_power >= 9.0
        } else if !has_t2 {
            // Pre-tech the Infantry timing attack is our only offensive; after it we hold and tech.
            false
        } else {
            (reserve_tanks >= self.params.launch_tanks - team as usize && total_power >= need)
                || (ally_calls && reserve_tanks >= 2 && total_power >= need * 0.8)
                || (near_cap && total_power >= (enemy_power * 1.1 + 3.0).max(need * 0.8))
                || (waited >= 2400
                    && obs.tick > 14400
                    && reserve_tanks + 1 >= (self.params.launch_tanks - team as usize).max(3)
                    && total_power >= need * 0.85)
                // Clearly ahead on trades: press before the rival rebuilds.
                || (reserve_tanks >= 3
                    && self.enemy_killed_value > self.my_lost_value + self.ally_lost_value + 6.0
                    && total_power >= 15.0
                    && total_power >= (enemy_power * margin + 2.0).max(self.enemy_army_prior(obs)))
        };
        if go {
            if committed_power <= 0.0 {
                self.no_garrison_until = obs.tick + 600;
            }
            for id in reserve_ids {
                self.committed_attackers.insert(id);
            }
            self.wave_state_tick = obs.tick;
        }
    }

    #[inline]
    pub fn is_attacker(&self, unit_id: u32) -> bool {
        self.committed_attackers.contains(&unit_id)
    }

    /// Mean position of the committed wave.
    fn wave_center(&self, obs: &BotObservation<'_>) -> Option<(f32, f32)> {
        let (mut x, mut z, mut n) = (0.0_f32, 0.0_f32, 0.0_f32);
        for u in obs.my_units.iter().filter(|u| self.committed_attackers.contains(&u.id)) {
            x += u.x;
            z += u.z;
            n += 1.0;
        }
        (n > 0.0).then(|| (x / n, z / n))
    }

    /// Nearest ground enemy near the wave that slipped out of sight within the last 5 seconds.
    fn recent_contact(&self, obs: &BotObservation<'_>) -> Option<(f32, f32)> {
        let (cx, cz) = self.wave_center(obs)?;
        self.enemy_seen
            .values()
            .filter(|s| matches!(s.kind, UnitKind::Tank | UnitKind::Infantry))
            .filter(|s| obs.tick.saturating_sub(s.tick) <= 100)
            .map(|s| (dist_sq(s.x, s.z, cx, cz), s.x, s.z))
            .filter(|s| s.0 < WAVE_REACH * WAVE_REACH)
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|s| (s.1, s.2))
    }

    /// Our team's army is clearly larger than what the enemy can have left.
    fn ahead(&self, obs: &BotObservation<'_>) -> bool {
        let ours: f32 =
            obs.my_units.iter().chain(obs.ally_units.iter()).map(|u| unit_power(u.kind)).sum();
        self.enemy_army_prior(obs) < ours * self.params.press_ratio
    }

    /// Forward staging point toward map center from home base.
    pub fn staging_point(&self, obs: &BotObservation<'_>, staging_dist: f32) -> (f32, f32) {
        let (hx, hz) = self.home(obs);
        let cx = obs.map_width as f32 * 0.5;
        let cz = obs.map_height as f32 * 0.5;
        let dx = cx - hx;
        let dz = cz - hz;
        let d = (dx * dx + dz * dz).sqrt().max(1.0);
        let sx = (hx + (dx / d) * staging_dist).clamp(8.0, obs.map_width as f32 - 8.0);
        let sz = (hz + (dz / d) * staging_dist).clamp(8.0, obs.map_height as f32 - 8.0);
        obs.find_nearest_fair_passable(UnitKind::Tank, sx, sz, 10)
    }

    pub fn home(&self, obs: &BotObservation<'_>) -> (f32, f32) {
        self.home_pos
            .unwrap_or((obs.map_width as f32 * 0.5, obs.map_height as f32 * 0.5))
    }
}

/// Runs Engineer micro: construction, cooperative teammate build/repair, 50% scrap salvage, auto-mode.
pub fn micro_engineers(
    obs: &BotObservation<'_>,
    mem: &mut TacticalMemory,
    focus: TechFocus,
    allow_full_tech: bool,
    genome: &BotGenome,
    out_cmds: &mut Vec<PlayerCommand>,
) {
    let engineers: Vec<ObservedUnit> = obs
        .my_units
        .iter()
        .copied()
        .filter(|u| u.kind == UnitKind::Engineer)
        .collect();
    if engineers.is_empty() {
        return;
    }

    let (home_x, home_z) = mem.home(obs);
    let mut assigned: BTreeSet<u32> = BTreeSet::new();
    let mut claimed_scrap: BTreeSet<u32> = BTreeSet::new();
    if let Some(pb) = mem.pending_build {
        assigned.insert(pb.engineer_id);
    }

    // 1. Construct needed production building (Barracks -> Factory -> Helipad)
    //    Early-fail detection: the sim silently drops a BuildOrder whose Engineer arrives before
    //    we can afford it (or on a blocked site). An idle builder means the order is gone.
    if let Some(pb) = mem.pending_build {
        let builder_idle = engineers
            .iter()
            .find(|e| e.id == pb.engineer_id)
            .is_some_and(|e| !e.is_busy && !e.is_moving());
        if builder_idle && obs.tick.saturating_sub(pb.issued_tick) > 24 {
            mem.pending_build = None;
            if obs.economy.credits >= pb.kind.credit_cost() as f32 {
                mem.build_retry_count = mem.build_retry_count.wrapping_add(1);
            }
        }
    }
    if mem.pending_build.is_none() {
        if let Some((bkind, _)) = desired_next_building(
            obs,
            focus,
            allow_full_tech,
            genome,
            mem.enemy_count_est(obs.tick, UnitKind::Helicopter),
        ) {
            let cost = bkind.credit_cost() as f32;
            if obs.economy.credits >= cost - 320.0 {
                if let Some(builder) = engineers
                    .iter()
                    .filter(|e| !assigned.contains(&e.id))
                    .min_by(|a, b| {
                        let ba = a.is_working() as u8;
                        let bb = b.is_working() as u8;
                        ba.cmp(&bb).then_with(|| {
                            dist_sq(a.x, a.z, home_x, home_z)
                                .total_cmp(&dist_sq(b.x, b.z, home_x, home_z))
                        })
                    })
                {
                    if let Some((bx, bz)) = find_build_site(
                        obs,
                        bkind,
                        home_x,
                        home_z,
                        obs.player_id,
                        mem.build_retry_count,
                    ) {
                        // Dispatch so the Engineer arrives just as we can afford it.
                        let travel_s = dist_sq(builder.x, builder.z, bx, bz).sqrt() / 3.6;
                        let travel_credits = (travel_s - 1.5).max(0.0) * 10.0 * 0.85;
                        if obs.economy.credits + travel_credits < cost {
                            // keep saving
                        } else {
                        out_cmds.push(PlayerCommand::BuildOrder {
                            player_id: obs.player_id,
                            engineer_id: builder.id,
                            kind: bkind,
                            x: bx,
                            z: bz,
                            shift_queue: false,
                        });
                        mem.pending_build = Some(PendingBuild {
                            engineer_id: builder.id,
                            kind: bkind,
                            x: bx,
                            z: bz,
                            issued_tick: obs.tick,
                        });
                        mem.last_order_tick.insert(builder.id, obs.tick);
                        assigned.insert(builder.id);
                        }
                    }
                }
            }
        }
    }

    // 2. Cooperative assist on incomplete friendly OR teammate buildings + repair damaged structures
    let mut repair_targets: Vec<&ObservedBuilding> = obs
        .my_buildings
        .iter()
        .chain(obs.ally_buildings.iter())
        .filter(|b| !b.is_complete() || b.is_damaged())
        .collect();
    repair_targets.sort_by(|a, b| {
        // Prioritize incomplete own buildings, then damaged own, then teammate incomplete/damaged
        let score = |x: &ObservedBuilding| -> f32 {
            let own_bonus = if x.owner == obs.player_id { 0.0 } else { 18.0 };
            let inc_bonus = if !x.is_complete() { 0.0 } else { 10.0 };
            let hp_pct = (x.hp / x.max_hp.max(1.0)) * 20.0;
            own_bonus + inc_bonus + hp_pct
        };
        score(a).total_cmp(&score(b))
    });

    // 1b. Engineer preservation: any Engineer with hostile combat units bearing down flees
    //     (unless our local force clearly dominates), so we stop bleeding 100 cr Engineers.
    for eng in &engineers {
        let mut tx = 0.0_f32;
        let mut tz = 0.0_f32;
        let mut n = 0usize;
        let mut enemy_local = 0.0_f32;
        for e in &obs.enemy_units {
            if e.kind == UnitKind::Engineer {
                continue;
            }
            let r = if e.kind == UnitKind::Tank { 22.0 } else { 15.0 };
            if dist_sq(e.x, e.z, eng.x, eng.z) < r * r {
                tx += e.x;
                tz += e.z;
                n += 1;
                enemy_local += unit_power(e.kind);
            }
        }
        if n == 0 {
            continue;
        }
        let my_local: f32 = obs
            .my_units
            .iter()
            .chain(obs.ally_units.iter())
            .filter(|u| dist_sq(u.x, u.z, eng.x, eng.z) < 16.0 * 16.0)
            .map(|u| unit_power(u.kind))
            .sum();
        if my_local >= enemy_local * 2.0 + 1.0 {
            continue;
        }
        let since = obs
            .tick
            .saturating_sub(mem.last_order_tick.get(&eng.id).copied().unwrap_or(0));
        if since >= 16 {
            let ex = tx / n as f32;
            let ez = tz / n as f32;
            let ax = eng.x - ex;
            let az = eng.z - ez;
            let ad = (ax * ax + az * az).sqrt().max(0.5);
            // Blend "away from threat" with "toward home" (if home is not where the threat is).
            let (mut dx, mut dz) = (ax / ad, az / ad);
            let hx = home_x - eng.x;
            let hz = home_z - eng.z;
            let hd = (hx * hx + hz * hz).sqrt();
            if hd > 12.0 && (hx * dx + hz * dz) / hd > -0.2 {
                dx = dx * 0.6 + (hx / hd) * 0.4;
                dz = dz * 0.6 + (hz / hd) * 0.4;
            }
            let rx = (eng.x + dx * 16.0).clamp(6.0, obs.map_width as f32 - 6.0);
            let rz = (eng.z + dz * 16.0).clamp(6.0, obs.map_height as f32 - 6.0);
            let (fx, fz) = obs.find_nearest_fair_passable(UnitKind::Engineer, rx, rz, 8);
            out_cmds.push(PlayerCommand::Move {
                player_id: obs.player_id,
                unit_ids: vec![eng.id],
                x: fx,
                z: fz,
                shift_queue: false,
            });
            mem.last_order_tick.insert(eng.id, obs.tick);
        }
        assigned.insert(eng.id);
    }

    for (eng_idx, eng) in engineers.iter().enumerate() {
        if assigned.contains(&eng.id) {
            continue;
        }
        // Let currently working Engineers finish unless idle
        if eng.is_working() {
            assigned.insert(eng.id);
            continue;
        }

        // 2a. Emergency retreat for exposed Engineers away from home base!
        let eng_since = obs
            .tick
            .saturating_sub(mem.last_order_tick.get(&eng.id).copied().unwrap_or(0));
        if genome.strategy_version >= 1 && dist_sq(eng.x, eng.z, home_x, home_z) > 20.0 * 20.0 {
            let enemy_threat_close = obs.enemy_units.iter().any(|e| {
                e.kind != UnitKind::Engineer && dist_sq(e.x, e.z, eng.x, eng.z) < 17.5 * 17.5
            });
            if enemy_threat_close {
                if eng_since >= 15 {
                    let (rx, rz) = obs.find_nearest_fair_passable(UnitKind::Engineer, home_x, home_z, 8);
                    out_cmds.push(PlayerCommand::Move {
                        player_id: obs.player_id,
                        unit_ids: vec![eng.id],
                        x: rx,
                        z: rz,
                        shift_queue: false,
                    });
                    mem.last_order_tick.insert(eng.id, obs.tick);
                }
                assigned.insert(eng.id);
                continue;
            }
        }

        // Check nearby incomplete or damaged friendly/teammate building
        let repair_r2 = genome.repair_search_radius * genome.repair_search_radius;
        if let Some(target) = repair_targets
            .iter()
            .find(|b| dist_sq(eng.x, eng.z, b.x, b.z) <= repair_r2)
        {
            if (!eng.is_busy && eng_since >= 35) || eng_since >= 70 {
                out_cmds.push(PlayerCommand::RepairOrAssist {
                    player_id: obs.player_id,
                    engineer_ids: vec![eng.id],
                    building_id: target.id,
                    shift_queue: false,
                });
                mem.last_order_tick.insert(eng.id, obs.tick);
            }
            assigned.insert(eng.id);
            continue;
        }

        // 2b. Pre-stage spare Engineer beside an in-flight BuildOrder for instant 1.7x cooperative build!
        if genome.strategy_version >= 1 {
            if let Some(pb) = mem.pending_build {
                if dist_sq(eng.x, eng.z, pb.x, pb.z) > 7.5 * 7.5 && (!eng.is_busy || eng_since >= 40) {
                    let (sx, sz) = obs.find_nearest_fair_passable(UnitKind::Engineer, pb.x, pb.z, 6);
                    out_cmds.push(PlayerCommand::Move {
                        player_id: obs.player_id,
                        unit_ids: vec![eng.id],
                        x: sx,
                        z: sz,
                        shift_queue: false,
                    });
                    mem.last_order_tick.insert(eng.id, obs.tick);
                    assigned.insert(eng.id);
                    continue;
                }
            }
        }

        // 2c. Oil Derricks on our half: +1 cr/s each, permanently. Jobs persist until captured.
        if let Some(&did) = mem.derrick_jobs.get(&eng.id) {
            let open = obs.oil_derricks.iter().any(|d| d.id == did && d.team != obs.team_id);
            if open && (eng.is_busy || eng_since < 30) {
                assigned.insert(eng.id);
                continue;
            }
            mem.derrick_jobs.remove(&eng.id);
        }
        let big_scrap_near = obs.visible_scrap.iter().any(|s| {
            s.credit_value >= 150 && dist_sq(s.x, s.z, eng.x, eng.z) < 40.0 * 40.0
        });
        // The last free Engineer stays home once the Factory is nearly affordable.
        let needed_for_factory = obs.economy.credits >= 1700.0
            && obs.my_buildings.iter().any(|b| b.kind == BuildingKind::Barracks && b.is_complete())
            && !obs.my_buildings.iter().any(|b| b.kind == BuildingKind::Factory)
            && engineers
                .iter()
                .all(|o| o.id == eng.id || mem.derrick_jobs.contains_key(&o.id));
        if !big_scrap_near && mem.pending_build.is_none() && !needed_for_factory {
            if let Some(d) = pick_derrick(obs, mem, eng) {
                out_cmds.push(PlayerCommand::RepairOrAssist {
                    player_id: obs.player_id,
                    engineer_ids: vec![eng.id],
                    building_id: d,
                    shift_queue: false,
                });
                mem.derrick_jobs.insert(eng.id, d);
                mem.last_order_tick.insert(eng.id, obs.tick);
                assigned.insert(eng.id);
                continue;
            }
        }

        // 3. Reclaim visible 50% vehicle/aircraft scrap (strictly avoid hostile combat units!)
        let scrap_r2 = genome.scrap_search_radius * genome.scrap_search_radius;
        let best_scrap = obs
            .visible_scrap
            .iter()
            .filter(|s| {
                if claimed_scrap.contains(&s.id) {
                    return false;
                }
                let d2 = dist_sq(eng.x, eng.z, s.x, s.z);
                if d2 > scrap_r2 {
                    return false;
                }
                // Contested piles are fair game while our own troops clearly hold the ground there.
                let held: f32 = obs
                    .my_units
                    .iter()
                    .filter(|u| dist_sq(u.x, u.z, s.x, s.z) < 15.0 * 15.0)
                    .map(|u| unit_power(u.kind))
                    .sum();
                // Tank shells reach 54 tiles, so a wreck field stays deadly long after the rush.
                let contested = mem.enemy_power_near(obs.tick, s.x, s.z, 40.0);
                let danger_unit = if held >= 4.0 && held > contested * 1.5 {
                    false
                } else if contested >= 4.0 {
                    true
                } else if genome.strategy_version >= 1 {
                    obs.enemy_units.iter().any(|e| {
                        e.kind != UnitKind::Engineer && dist_sq(e.x, e.z, s.x, s.z) < 22.0 * 22.0
                    })
                } else {
                    obs.enemy_units.iter().any(|e| {
                        e.kind == UnitKind::Tank && dist_sq(e.x, e.z, s.x, s.z) < 10.0 * 10.0
                    })
                };
                let bldg_rad = if genome.strategy_version >= 1 { 18.0 } else { 11.0 };
                let near_enemy_bldg = obs
                    .enemy_buildings
                    .iter()
                    .any(|b| b.kind.is_production() && dist_sq(b.x, b.z, s.x, s.z) < bldg_rad * bldg_rad);
                !danger_unit && !near_enemy_bldg
            })
            .min_by(|a, b| {
                let sa = dist_sq(eng.x, eng.z, a.x, a.z) / (a.credit_value.max(20) as f32);
                let sb = dist_sq(eng.x, eng.z, b.x, b.z) / (b.credit_value.max(20) as f32);
                sa.total_cmp(&sb)
            });

        if let Some(scrap) = best_scrap {
            claimed_scrap.insert(scrap.id);
            if (!eng.is_busy && eng_since >= 35) || eng_since >= 65 {
                out_cmds.push(PlayerCommand::CollectScrap {
                    player_id: obs.player_id,
                    engineer_ids: vec![eng.id],
                    scrap_id: scrap.id,
                    x: scrap.x,
                    z: scrap.z,
                    radius: 44.0,
                    shift_queue: false,
                });
                mem.last_order_tick.insert(eng.id, obs.tick);
            }
            assigned.insert(eng.id);
            continue;
        }

        // 4. Enable Auto-Repair + safe-zone Area Scrap Reclaim
        let (cx, cz, rec_rad) = if genome.strategy_version >= 1 {
            // Keep auto-reclaim centered safely near our own base / front perimeter instead of
            // pulling unarmed Engineers into deep enemy-held mid-map!
            let rx = (home_x * 0.80 + (obs.map_width as f32 * 0.5) * 0.20)
                .clamp(8.0, obs.map_width as f32 - 8.0);
            let rz = (home_z * 0.80 + (obs.map_height as f32 * 0.5) * 0.20)
                .clamp(8.0, obs.map_height as f32 - 8.0);
            (rx, rz, 42.0)
        } else {
            let rx = (home_x * 0.35 + (obs.map_width as f32 * 0.5) * 0.65)
                .clamp(8.0, obs.map_width as f32 - 8.0);
            let rz = (home_z * 0.35 + (obs.map_height as f32 * 0.5) * 0.65)
                .clamp(8.0, obs.map_height as f32 - 8.0);
            (rx, rz, 64.0)
        };
        if !eng.auto_mode_enabled {
            out_cmds.push(PlayerCommand::EngineerAutoMode {
                player_id: obs.player_id,
                engineer_ids: vec![eng.id],
                auto_repair: true,
                auto_reclaim: true,
                reclaim_center_x: cx,
                reclaim_center_z: cz,
                reclaim_radius: rec_rad,
            });
            mem.last_order_tick.insert(eng.id, obs.tick);
            continue;
        }

        // 5. Legacy v0 mid-map Engineer staging (disabled in v1+ to stop suicide-Engineer bleeding!)
        if genome.strategy_version == 0
            && eng_idx >= 1
            && mem.pending_build.is_none()
            && !eng.is_busy
            && eng_since >= 80
            && dist_sq(eng.x, eng.z, cx, cz) > 28.0 * 28.0
            && !obs
                .enemy_units
                .iter()
                .any(|e| !e.kind.is_air() && dist_sq(e.x, e.z, cx, cz) < 18.0 * 18.0)
        {
            let (sx, sz) = obs.find_nearest_fair_passable(UnitKind::Engineer, cx, cz, 10);
            out_cmds.push(PlayerCommand::Move {
                player_id: obs.player_id,
                unit_ids: vec![eng.id],
                x: sx,
                z: sz,
                shift_queue: false,
            });
            mem.last_order_tick.insert(eng.id, obs.tick);
        } else if genome.strategy_version >= 1
            && !eng.is_busy
            && eng_since >= 90
            && dist_sq(eng.x, eng.z, home_x, home_z) > 24.0 * 24.0
        {
            // Return idle Engineers home after finishing distant salvage so they stay safe & ready to build/repair
            let (sx, sz) = obs.find_nearest_fair_passable(UnitKind::Engineer, home_x, home_z, 8);
            out_cmds.push(PlayerCommand::Move {
                player_id: obs.player_id,
                unit_ids: vec![eng.id],
                x: sx,
                z: sz,
                shift_queue: false,
            });
            mem.last_order_tick.insert(eng.id, obs.tick);
        }
    }
}

/// Our ground power standing within `r` of a point.
fn my_power_near(obs: &BotObservation<'_>, x: f32, z: f32, r: f32) -> f32 {
    obs.my_units
        .iter()
        .filter(|u| u.kind != UnitKind::Engineer && !u.kind.is_air())
        .filter(|u| dist_sq(u.x, u.z, x, z) < r * r)
        .map(|u| unit_power(u.kind))
        .sum()
}

/// Nearest enemy-held Derrick well outside the enemy base (1v1 only). Maps are point-symmetric,
/// so the mirror of each Derrick on our half that we have never seen is presumed theirs.
fn enemy_derrick_target(obs: &BotObservation<'_>, mem: &TacticalMemory) -> Option<(f32, f32)> {
    if obs.team_count != 2 || obs.tick < 3600 {
        return None;
    }
    let home = mem.home(obs);
    let foe = mirrored_home(obs, home);
    let (w, h) = (obs.map_width as f32, obs.map_height as f32);
    let seen = obs
        .oil_derricks
        .iter()
        .filter(|d| d.team != obs.team_id && d.team != NEUTRAL_ID)
        .map(|d| (d.x, d.z));
    let mirrored = obs
        .oil_derricks
        .iter()
        .filter(|d| dist_sq(d.x, d.z, home.0, home.1) < dist_sq(d.x, d.z, foe.0, foe.1))
        .map(|d| (w - d.x, h - d.z))
        .filter(|m| obs.oil_derricks.iter().all(|d| dist_sq(d.x, d.z, m.0, m.1) > 8.0 * 8.0));
    seen.chain(mirrored)
        .filter(|d| dist_sq(d.0, d.1, foe.0, foe.1) > 50.0 * 50.0)
        // Raids stay on our side of the enemy's reach; a far corner strings the wave out.
        .filter(|d| dist_sq(d.0, d.1, home.0, home.1) < dist_sq(d.0, d.1, foe.0, foe.1) * 1.2)
        .filter(|d| {
            obs.enemy_buildings
                .iter()
                .all(|b| !b.kind.is_production() || dist_sq(b.x, b.z, d.0, d.1) > 40.0 * 40.0)
        })
        .min_by(|a, b| {
            dist_sq(a.0, a.1, home.0, home.1).total_cmp(&dist_sq(b.0, b.1, home.0, home.1))
        })
}

/// Nearest uncaptured, unclaimed, currently safe Oil Derrick: on our half, or anywhere our
/// troops clearly hold the ground.
fn pick_derrick(obs: &BotObservation<'_>, mem: &TacticalMemory, eng: &ObservedUnit) -> Option<u32> {
    let home = mem.home(obs);
    let foe = mirrored_home(obs, home);
    let held = |d: &ObservedBuilding| {
        let mine = my_power_near(obs, d.x, d.z, 18.0);
        mine >= 4.0 && mine > 2.0 * mem.enemy_power_near(obs.tick, d.x, d.z, 26.0)
    };
    obs.oil_derricks
        .iter()
        .filter(|d| d.team != obs.team_id)
        .filter(|d| !mem.derrick_jobs.iter().any(|(e, j)| *j == d.id && *e != eng.id))
        .filter(|d| {
            obs.team_count != 2
                || dist_sq(d.x, d.z, home.0, home.1) <= dist_sq(d.x, d.z, foe.0, foe.1) * 1.1
                || (dist_sq(d.x, d.z, foe.0, foe.1) > 50.0 * 50.0 && held(d))
        })
        .filter(|d| {
            held(d) || !mem.enemy_seen.values().any(|s| {
                s.kind != UnitKind::Engineer
                    && obs.tick.saturating_sub(s.tick) < 300
                    && dist_sq(s.x, s.z, d.x, d.z) < 26.0 * 26.0
            })
        })
        .min_by(|a, b| {
            // Leave a Derrick to the teammate whose Engineer is closer to it.
            let cost = |d: &ObservedBuilding| {
                let mine = dist_sq(d.x, d.z, eng.x, eng.z).sqrt();
                let ally = obs.ally_units.iter().any(|u| {
                    u.kind == UnitKind::Engineer && dist_sq(u.x, u.z, d.x, d.z).sqrt() < mine
                });
                mine + if ally { 60.0 } else { 0.0 }
            };
            cost(a).total_cmp(&cost(b))
        })
        .map(|d| d.id)
}

/// Known Derricks on our half that are neither ours nor assigned to an Engineer yet.
pub fn open_derricks(obs: &BotObservation<'_>, mem: &TacticalMemory) -> usize {
    let home = mem.home(obs);
    let foe = mirrored_home(obs, home);
    obs.oil_derricks
        .iter()
        .filter(|d| d.team != obs.team_id && !mem.derrick_jobs.values().any(|j| *j == d.id))
        .filter(|d| {
            obs.team_count != 2
                || dist_sq(d.x, d.z, home.0, home.1) <= dist_sq(d.x, d.z, foe.0, foe.1) * 1.1
        })
        .count()
}

/// Runs Infantry micro: civilian building garrisoning, fortify vs tanks/frontlines, anti-air/anti-tank combat.
pub fn micro_infantry(
    obs: &BotObservation<'_>,
    mem: &mut TacticalMemory,
    genome: &BotGenome,
    out_cmds: &mut Vec<PlayerCommand>,
) {
    // A launching wave takes the garrisoned Infantry along (they never leave on their own).
    if obs.ally_units.is_empty() && mem.no_garrison_until == obs.tick + 600 {
        for c in &obs.civilian_buildings {
            if c.team == obs.team_id && c.garrison_count > 0 {
                out_cmds.push(PlayerCommand::Ungarrison {
                    player_id: obs.player_id,
                    building_id: c.id,
                });
            }
        }
    }
    let infantry: Vec<ObservedUnit> = obs
        .my_units
        .iter()
        .copied()
        .filter(|u| {
            u.kind == UnitKind::Infantry
                && !u.is_garrisoned()
                && !mem.scouts.contains(&Some(u.id))
                && !mem.pickets.iter().any(|p| p.unit == Some(u.id))
                && !(mem.rush == RushPhase::Attack && mem.is_attacker(u.id))
        })
        .collect();
    if infantry.is_empty() {
        return;
    }

    let (home_x, home_z) = mem.home(obs);
    let mut garrison_candidates: BTreeMap<u32, u8> = BTreeMap::new();
    for civ in &obs.civilian_buildings {
        if civ.hp > civ.max_hp * 0.35
            && (civ.team == NEUTRAL_ID || civ.team == obs.team_id)
            && civ.garrison_count < civ.kind.garrison_capacity()
        {
            let slots = civ.kind.garrison_capacity().saturating_sub(civ.garrison_count).min(3);
            garrison_candidates.insert(civ.id, slots);
        }
    }

    let mut fortified_count = infantry.iter().filter(|u| u.is_fortified() || u.is_fortifying()).count();
    // Teams keep a mobile reserve; a lone player digs the whole reserve in (check2v2 38% vs 13%).
    let team = !obs.ally_units.is_empty() || !obs.ally_buildings.is_empty();
    let (fort_ratio, fort_cap) = if team { (0.5, 8) } else { (genome.inf_fortify_max_ratio, 16) };
    let max_fortified =
        ((infantry.len() as f32 * fort_ratio).round() as usize).clamp(1, fort_cap);

    let mut attack_group: Vec<u32> = Vec::new();
    let mut staging_group: Vec<u32> = Vec::new();
    let mut fortify_on: Vec<u32> = Vec::new();
    let mut plant: Vec<u32> = Vec::new();
    let mut garrison_batches: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
    let mut inf_attack_batches: BTreeMap<u32, Vec<u32>> = BTreeMap::new();

    for inf in &infantry {
        let is_attacker = mem.is_attacker(inf.id);
        // Check nearest enemy Tank & nearest any enemy
        let nearest_tank_d2 = obs
            .enemy_units
            .iter()
            .filter(|e| e.kind == UnitKind::Tank)
            .map(|e| dist_sq(inf.x, inf.z, e.x, e.z))
            .min_by(f32::total_cmp);
        let nearest_enemy_d2 = obs
            .enemy_units
            .iter()
            .map(|e| dist_sq(inf.x, inf.z, e.x, e.z))
            .min_by(f32::total_cmp);

        let nearest_combat_d2 = obs
            .enemy_units
            .iter()
            .filter(|e| e.kind != UnitKind::Engineer)
            .map(|e| dist_sq(inf.x, inf.z, e.x, e.z))
            .min_by(f32::total_cmp);

        // 1. Fortify / Unfortify logic
        if inf.is_fortified() || inf.is_fortifying() {
            // Dug-in units only leave to follow a wave or when stranded far from home; the next
            // move order packs them up by itself.
            let enemy_nearby = nearest_enemy_d2.is_some_and(|d2| d2 < 30.0 * 30.0);
            let stranded = dist_sq(inf.x, inf.z, home_x, home_z) > 50.0 * 50.0;
            if enemy_nearby || inf.is_fortifying() || !(is_attacker || stranded) {
                continue;
            }
        }

        // Anti-armor & Anti-air fortify: only fortified Infantry fire Bazookas!
                // An advancing screen must keep up with its Tanks: it digs in late.
        let dig_r = if is_attacker { 15.0 } else { DIG_IN_R };
        let tank_closing = nearest_tank_d2.is_some_and(|d2| d2 < dig_r * dig_r);
        let heli_closing = obs.enemy_units.iter().any(|e| {
            e.kind == UnitKind::Helicopter && dist_sq(inf.x, inf.z, e.x, e.z) <= dig_r * dig_r
        });
        // Screen doctrine: once the wave meets resistance with cannons in support, the screen digs
        // in and spots while the Tanks shell from far outside return fire.
        let screen_hold = is_attacker
            && !team
            && nearest_combat_d2.is_some_and(|d2| d2 < 23.0 * 23.0)
            && obs
                .my_units
                .iter()
                .chain(obs.ally_units.iter())
                .filter(|t| t.kind == UnitKind::Tank && dist_sq(t.x, t.z, inf.x, inf.z) < 42.0 * 42.0)
                .count()
                >= 2;
        if tank_closing || heli_closing || screen_hold {
            fortify_on.push(inf.id);
            fortified_count += 1;
            continue;
        }
        // Tactical frontline fortify when defending (don't stall an active assault wave!)
        let frontline_hold = !is_attacker
            && nearest_enemy_d2.is_some_and(|d2| (9.0 * 9.0..=21.0 * 21.0).contains(&d2))
            && obs.enemy_units.iter().filter(|e| e.kind != UnitKind::Engineer).count() >= 3;
        // Proactive chokepoint/defensive fortify for 1-2 Infantry near staging/home
        let guard_fortify = !is_attacker
            && mem.rush == RushPhase::Done
            && (!team || (fortified_count < 2 && inf.id % 4 == 0))
            && dist_sq(inf.x, inf.z, home_x, home_z) > 12.0 * 12.0
            && dist_sq(inf.x, inf.z, home_x, home_z) < 42.0 * 42.0
            && !inf.is_moving();

        if (frontline_hold || guard_fortify) && fortified_count < max_fortified {
            fortify_on.push(inf.id);
            fortified_count += 1;
            continue;
        }

        // Plant and shoot: rifles are far more accurate standing still at close range.
        let in_close = obs.enemy_units.iter().any(|e| {
            let r = match e.kind {
                UnitKind::Infantry if !e.is_garrisoned() => 8.5,
                UnitKind::Tank => 10.5,
                _ => return false,
            };
            dist_sq(inf.x, inf.z, e.x, e.z) < r * r
        });
        if in_close {
            if inf.is_moving() {
                plant.push(inf.id);
            }
            continue;
        }

        // 2. Garrison nearby civilian buildings for cover + stealth ambush
        //    (avoid hijacking committed attackers that are actively marching on discovered enemy bases)
        let inf_last = mem.last_order_tick.get(&inf.id).copied().unwrap_or(0);
        let inf_since = obs.tick.saturating_sub(inf_last);
        let allow_garrison = !is_attacker
            && mem.rush == RushPhase::Done
            && obs.tick >= mem.no_garrison_until;
        let garr_range = if is_attacker {
            (genome.inf_garrison_range * 0.52).min(26.0)
        } else {
            genome.inf_garrison_range
        };
        if allow_garrison && (!inf.is_busy || !inf.is_moving()) && inf_since >= 160 {
            if let Some(civ) = obs
                .civilian_buildings
                .iter()
                .filter(|c| {
                    garrison_candidates.get(&c.id).copied().unwrap_or(0) > 0
                        && dist_sq(c.x, c.z, home_x, home_z) < 40.0 * 40.0
                        && dist_sq(inf.x, inf.z, c.x, c.z) < garr_range * garr_range
                })
                .min_by(|a, b| {
                    dist_sq(inf.x, inf.z, a.x, a.z).total_cmp(&dist_sq(inf.x, inf.z, b.x, b.z))
                })
            {
                if let Some(slots) = garrison_candidates.get_mut(&civ.id) {
                    *slots = slots.saturating_sub(1);
                }
                if genome.strategy_version >= 2 {
                    garrison_batches.entry(civ.id).or_default().push(inf.id);
                } else {
                    out_cmds.push(PlayerCommand::Garrison {
                        player_id: obs.player_id,
                        unit_ids: vec![inf.id],
                        building_id: civ.id,
                        shift_queue: false,
                    });
                }
                mem.last_order_tick.insert(inf.id, obs.tick);
                continue;
            }
        }

        // 2a. Anti-Air focus-fire: Infantry rifles deal 44.4 DPS vs Helicopters!
        if genome.strategy_version >= 2 {
            if let Some(heli_target) = obs
                .enemy_units
                .iter()
                .filter(|e| e.kind == UnitKind::Helicopter && dist_sq(inf.x, inf.z, e.x, e.z) < 26.0 * 26.0)
                .min_by(|a, b| {
                    let sa = a.hp + dist_sq(inf.x, inf.z, a.x, a.z).sqrt() * 4.0;
                    let sb = b.hp + dist_sq(inf.x, inf.z, b.x, b.z).sqrt() * 4.0;
                    sa.total_cmp(&sb)
                })
            {
                if (!inf.is_busy && inf_since >= 25) || inf_since >= 65 {
                    inf_attack_batches.entry(heli_target.id).or_default().push(inf.id);
                    mem.last_order_tick.insert(inf.id, obs.tick);
                }
                continue;
            }
        }

        // 2b. Focus-fire visible enemy production buildings with Bazookas ONLY when friendly Tanks
        //     are not already sieging it (keeps Infantry out of allied Tank splash & LoF corridors
        //     under smart friendly-fire avoidance!).
        if is_attacker && nearest_enemy_d2.is_none_or(|d2| d2 > 18.0 * 18.0) {
            if let Some(eb) = obs
                .enemy_buildings
                .iter()
                .filter(|b| {
                    if !b.kind.is_production() || dist_sq(inf.x, inf.z, b.x, b.z) >= 48.0 * 48.0 {
                        return false;
                    }
                    let allied_tanks_sieging = obs
                        .my_units
                        .iter()
                        .chain(obs.ally_units.iter())
                        .any(|a| a.kind == UnitKind::Tank && dist_sq(a.x, a.z, b.x, b.z) < 28.0 * 28.0);
                    !allied_tanks_sieging
                })
                .min_by(|a, b| {
                    dist_sq(inf.x, inf.z, a.x, a.z).total_cmp(&dist_sq(inf.x, inf.z, b.x, b.z))
                })
            {
                if (!inf.is_busy && inf_since >= 40) || inf_since >= 85 {
                    if genome.strategy_version >= 2 {
                        inf_attack_batches.entry(eb.id).or_default().push(inf.id);
                    } else {
                        out_cmds.push(PlayerCommand::AttackEntity {
                            player_id: obs.player_id,
                            unit_ids: vec![inf.id],
                            target_id: eb.id,
                            shift_queue: false,
                        });
                    }
                    mem.last_order_tick.insert(inf.id, obs.tick);
                }
                continue;
            }
        }

        // 2c. Clear explosive blast zone: if Infantry accidentally stepped within 6 tiles of an
        //     enemy production building while allied Tanks/Helicopters are sieging it, step back
        //     to bazooka standoff so allied ordnance can fire cleanly under smart FF avoidance!
        if let Some(eb) = obs.enemy_buildings.iter().find(|b| {
            b.kind.is_production()
                && dist_sq(inf.x, inf.z, b.x, b.z) < 6.5 * 6.5
                && obs
                    .my_units
                    .iter()
                    .chain(obs.ally_units.iter())
                    .any(|a| {
                        matches!(a.kind, UnitKind::Tank | UnitKind::Helicopter)
                            && dist_sq(a.x, a.z, b.x, b.z) < 28.0 * 28.0
                    })
        }) {
            if inf_since >= 25 {
                let (bx, bz) = siege_arc_point(obs, eb.x, eb.z, home_x, home_z, 11.5, true);
                out_cmds.push(PlayerCommand::Move {
                    player_id: obs.player_id,
                    unit_ids: vec![inf.id],
                    x: bx,
                    z: bz,
                    shift_queue: false,
                });
                mem.last_order_tick.insert(inf.id, obs.tick);
            }
            continue;
        }

        // 3. Collect mobile Infantry for coordinated attack wave or staging defense
        if (!inf.is_busy && inf_since >= 45) || inf_since >= 130 {
            if is_attacker {
                attack_group.push(inf.id);
            } else {
                staging_group.push(inf.id);
            }
        }
    }

    if !plant.is_empty() {
        for &id in &plant {
            mem.last_order_tick.insert(id, obs.tick);
        }
        out_cmds.push(PlayerCommand::Stop { player_id: obs.player_id, unit_ids: plant });
    }
    if !fortify_on.is_empty() {
        out_cmds.push(PlayerCommand::Fortify {
            player_id: obs.player_id,
            unit_ids: fortify_on,
            enable: Some(true),
            shift_queue: false,
        });
    }
    for (bid, uids) in garrison_batches {
        out_cmds.push(PlayerCommand::Garrison {
            player_id: obs.player_id,
            unit_ids: uids,
            building_id: bid,
            shift_queue: false,
        });
    }
    for (tid, uids) in inf_attack_batches {
        out_cmds.push(PlayerCommand::AttackEntity {
            player_id: obs.player_id,
            unit_ids: uids,
            target_id: tid,
            shift_queue: false,
        });
    }

    // With armor in the wave, Infantry are its screen: they hold a short way in front of the Tanks
    // and let the cannons out-range the enemy instead of charging a dug-in line.
    if !attack_group.is_empty() {
        let armor: Vec<&ObservedUnit> = obs
            .my_units
            .iter()
            .filter(|u| u.kind == UnitKind::Tank && mem.is_attacker(u.id))
            .collect();
        if armor.len() >= 2 {
            let n = armor.len() as f32;
            let ax = armor.iter().map(|u| u.x).sum::<f32>() / n;
            let az = armor.iter().map(|u| u.z).sum::<f32>() / n;
            let foe = obs
                .enemy_units
                .iter()
                .filter(|e| !e.kind.is_air() && e.kind != UnitKind::Engineer)
                .map(|e| (dist_sq(e.x, e.z, ax, az).sqrt(), e.x, e.z))
                .filter(|e| e.0 < 52.0)
                .min_by(|a, b| a.0.total_cmp(&b.0));
            if let Some((d, ex, ez)) = foe {
                let step = SCREEN_LEAD.min(d * 0.5) / d.max(1.0);
                let (x, z) = obs.find_nearest_fair_passable(
                    UnitKind::Infantry,
                    ax + (ex - ax) * step,
                    az + (ez - az) * step,
                    6,
                );
                let ids: Vec<u32> = std::mem::take(&mut attack_group);
                for &id in &ids {
                    mem.last_order_tick.insert(id, obs.tick);
                }
                out_cmds.push(PlayerCommand::FormationMove {
                    player_id: obs.player_id,
                    unit_ids: ids,
                    center_x: x,
                    center_z: z,
                    facing_rad: (ez - az).atan2(ex - ax),
                    spacing: genome.formation_spacing_inf,
                    shift_queue: false,
                });
            }
        }
    }

    // Infantry already standing at the objective with nothing in sight need no further order.
    let objective = pick_ground_combat_target(obs, mem, genome, false, true);
    if obs.enemy_units.is_empty() {
        attack_group.retain(|id| {
            infantry
                .iter()
                .find(|u| u.id == *id)
                .is_some_and(|u| dist_sq(u.x, u.z, objective.0, objective.1) > 7.0 * 7.0)
        });
    }
    if !attack_group.is_empty() {
        let (tx, tz) = objective;
        for &id in &attack_group {
            mem.last_order_tick.insert(id, obs.tick);
        }
        mem.last_inf_group_cmd_tick = obs.tick;
        // In v2+, fan Infantry into a spread combat concave against visible enemies to prevent
        // Tank splash wipes and eliminate friendly-fire line-of-fire blocking!
        if genome.strategy_version >= 2 && attack_group.len() >= 3 && !obs.enemy_units.is_empty() {
            let (cx, cz) = unit_group_centroid(&infantry, &attack_group, home_x, home_z);
            let dx = tx - cx;
            let dz = tz - cz;
            let d = (dx * dx + dz * dz).sqrt().max(1.0);
            let facing = dz.atan2(dx);
            // Position Infantry concave at ~11.5 tiles standoff when approaching close enemies
            let (fx, fz) = if d > 13.0 && d < 36.0 {
                let raw_x = (tx - (dx / d) * 11.5).clamp(5.0, obs.map_width as f32 - 5.0);
                let raw_z = (tz - (dz / d) * 11.5).clamp(5.0, obs.map_height as f32 - 5.0);
                obs.find_nearest_fair_passable(UnitKind::Infantry, raw_x, raw_z, 6)
            } else {
                (tx, tz)
            };
            out_cmds.push(PlayerCommand::FormationMove {
                player_id: obs.player_id,
                unit_ids: attack_group,
                center_x: fx,
                center_z: fz,
                facing_rad: facing,
                spacing: genome.formation_spacing_inf,
                shift_queue: false,
            });
        } else {
            out_cmds.push(PlayerCommand::Move {
                player_id: obs.player_id,
                unit_ids: attack_group,
                x: tx,
                z: tz,
                shift_queue: false,
            });
        }
    }
    let stage = pick_ground_combat_target(obs, mem, genome, false, false);
    drop_settled(obs, mem, &mut staging_group, stage, 9.0);
    if !staging_group.is_empty() {
        let (tx, tz) = stage;
        for &id in &staging_group {
            mem.last_order_tick.insert(id, obs.tick);
        }
        if staging_group.len() >= 3 && obs.enemy_units.is_empty() {
            let facing = (tz - home_z).atan2(tx - home_x);
            out_cmds.push(PlayerCommand::FormationMove {
                player_id: obs.player_id,
                unit_ids: staging_group,
                center_x: tx,
                center_z: tz,
                facing_rad: facing,
                spacing: genome.formation_spacing_inf,
                shift_queue: false,
            });
        } else {
            out_cmds.push(PlayerCommand::Move {
                player_id: obs.player_id,
                unit_ids: staging_group,
                x: tx,
                z: tz,
                shift_queue: false,
            });
        }
    }
}

/// Runs Tank micro: crush unfortified Infantry/Engineers, siege enemy buildings & contested towns, push to victory.
pub fn micro_tanks(
    obs: &BotObservation<'_>,
    mem: &mut TacticalMemory,
    genome: &BotGenome,
    out_cmds: &mut Vec<PlayerCommand>,
) {
    let tanks: Vec<ObservedUnit> = obs
        .my_units
        .iter()
        .copied()
        .filter(|u| u.kind == UnitKind::Tank)
        .collect();
    if tanks.is_empty() {
        return;
    }

    let (home_x, home_z) = mem.home(obs);
    let mut attack_tanks: Vec<u32> = Vec::new();
    let mut staging_tanks: Vec<u32> = Vec::new();
    let mut tank_attack_batches: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
    let mut pledged: BTreeMap<u32, f32> = BTreeMap::new();
    // Tanks backing off from Bazookas leave together on one order.
    let mut kiters: Vec<u32> = Vec::new();
    let mut kite_vec = (0.0_f32, 0.0_f32);

    for tank in &tanks {
        let is_attacker = mem.is_attacker(tank.id);
        let last = mem.last_order_tick.get(&tank.id).copied().unwrap_or(0);
        let tank_since = obs.tick.saturating_sub(last);

        // 0. Line rotation: a battered Tank trades places with fresher armor. It backs straight away
        //    from everything that can currently hit it, then keeps shelling from the second row.
        if tank.hp < 220.0 && tank_since >= 14 {
            let fresh = tanks
                .iter()
                .filter(|o| o.hp > tank.hp + 150.0 && dist_sq(o.x, o.z, tank.x, tank.z) < 400.0)
                .count();
            let (mut rx, mut rz, mut shooters) = (0.0_f32, 0.0_f32, 0usize);
            for e in &obs.enemy_units {
                let reach = match e.kind {
                    UnitKind::Tank => 21.0,
                    UnitKind::Infantry => 15.0,
                    _ => continue,
                };
                let d = dist_sq(tank.x, tank.z, e.x, e.z).sqrt();
                if d < reach {
                    rx += (tank.x - e.x) / d.max(0.5);
                    rz += (tank.z - e.z) / d.max(0.5);
                    shooters += 1;
                }
            }
            let n = (rx * rx + rz * rz).sqrt();
            if fresh > 0 && shooters > 0 && n > 0.1 {
                let (x, z) = obs.find_nearest_fair_passable(
                    UnitKind::Tank,
                    tank.x + rx / n * 7.0,
                    tank.z + rz / n * 7.0,
                    5,
                );
                out_cmds.push(PlayerCommand::Move {
                    player_id: obs.player_id,
                    unit_ids: vec![tank.id],
                    x,
                    z,
                    shift_queue: false,
                });
                mem.last_order_tick.insert(tank.id, obs.tick);
                continue;
            }
        }

        // 1. Opportunistic Tank Crush on nearby unfortified enemy Infantry or Engineers.
        //    In v2+: NEVER suicide-dive a lone/damaged Tank 34 tiles into a Bazooka swarm!
        let max_crush_r = if genome.strategy_version >= 2 {
            genome.tank_crush_radius.min(14.5)
        } else {
            genome.tank_crush_radius
        };
        let crush_r2 = max_crush_r * max_crush_r;
        let can_safely_crush = genome.strategy_version < 2 || tank.hp >= tank.max_hp * 0.50;
        let crush_victim = if can_safely_crush {
            obs.enemy_units
                .iter()
                .filter(|e| {
                    let d2 = dist_sq(tank.x, tank.z, e.x, e.z);
                    if !matches!(e.kind, UnitKind::Infantry | UnitKind::Engineer)
                        || e.is_fortified()
                        || (e.is_fortifying() && d2 >= 8.5 * 8.5)
                        || e.is_garrisoned()
                        || d2 >= crush_r2
                        || !obs.terrain.is_terrain_passable(UnitKind::Tank, e.x, e.z)
                    {
                        return false;
                    }
                    if genome.strategy_version >= 2 {
                        let hostile_inf_around = obs
                            .enemy_units
                            .iter()
                            .filter(|o| {
                                o.kind == UnitKind::Infantry
                                    && !o.is_garrisoned()
                                    && dist_sq(o.x, o.z, e.x, e.z) < 14.0 * 14.0
                            })
                            .count();
                        let friendly_tanks_near = obs
                            .my_units
                            .iter()
                            .chain(obs.ally_units.iter())
                            .filter(|a| {
                                a.kind == UnitKind::Tank
                                    && dist_sq(a.x, a.z, tank.x, tank.z) < 16.0 * 16.0
                            })
                            .count();
                        // Avoid diving into 3+ Bazooka Infantry unless backed by multiple Tanks
                        // Out-ranging Bazookas beats driving into them: only loners get run over.
                        if hostile_inf_around >= 2 || (hostile_inf_around == 1 && friendly_tanks_near < 1) {
                            return false;
                        }
                    }
                    !obs.enemy_buildings.iter().any(|eb| {
                        eb.kind.is_production()
                            && dist_sq(e.x, e.z, eb.x, eb.z) < 5.5 * 5.5
                            && obs
                                .my_units
                                .iter()
                                .chain(obs.ally_units.iter())
                                .filter(|a| {
                                    a.kind == UnitKind::Tank
                                        && dist_sq(a.x, a.z, eb.x, eb.z) < 26.0 * 26.0
                                })
                                .count()
                                >= 2
                    })
                })
                .min_by(|a, b| {
                    let sa = dist_sq(tank.x, tank.z, a.x, a.z).sqrt()
                        * if a.kind == UnitKind::Engineer { 0.78 } else { 1.0 };
                    let sb = dist_sq(tank.x, tank.z, b.x, b.z).sqrt()
                        * if b.kind == UnitKind::Engineer { 0.78 } else { 1.0 };
                    sa.total_cmp(&sb)
                })
        } else {
            None
        };

        if let Some(victim) = crush_victim {
            let dx = victim.x - tank.x;
            let dz = victim.z - tank.z;
            let d = (dx * dx + dz * dz).sqrt().max(0.5);
            let retrack_cd = 16;
            if tank_since >= retrack_cd {
                let mut target = (victim.x, victim.z);
                for over in [2.5_f32, 1.4, 0.8] {
                    let ox = (victim.x + (dx / d) * over).clamp(4.0, obs.map_width as f32 - 4.0);
                    let oz = (victim.z + (dz / d) * over).clamp(4.0, obs.map_height as f32 - 4.0);
                    if obs.terrain.is_terrain_passable(UnitKind::Tank, ox, oz) {
                        target = (ox, oz);
                        break;
                    }
                }
                out_cmds.push(PlayerCommand::Move {
                    player_id: obs.player_id,
                    unit_ids: vec![tank.id],
                    x: target.0,
                    z: target.1,
                    shift_queue: false,
                });
                mem.last_order_tick.insert(tank.id, obs.tick);
            }
            continue;
        }

        // 1a. Anti-Bazooka Kiting (v2+): Tank cannon range is 24.0 vs Bazooka 13.0!
        //     If 2+ enemy Infantry (or fortified Infantry, or when damaged) are inside 14.5 tiles,
        //     reverse out to 19.5-tile standoff so our cannon shells them for FREE!
        if genome.strategy_version >= 2 {
            let near_base = dist_sq(tank.x, tank.z, home_x, home_z) < 34.0 * 34.0;
            let mut threat_sum_x = 0.0_f32;
            let mut threat_sum_z = 0.0_f32;
            let mut close_inf_cnt = 0usize;
            let mut has_fort_close = false;
            for e in &obs.enemy_units {
                if e.kind == UnitKind::Infantry && !e.is_garrisoned() {
                    // Bazookas reach 28 tiles but only from a planted shooter.
                    let r = if e.is_fortified() && !near_base { KITE_R } else { 17.0 };
                    if dist_sq(tank.x, tank.z, e.x, e.z) < r * r {
                        threat_sum_x += e.x;
                        threat_sum_z += e.z;
                        close_inf_cnt += 1;
                        if e.is_fortified() {
                            has_fort_close = true;
                        }
                    }
                }
            }
            // Backing off in a Tank duel throws away the accuracy of a stationary gun.
            let duel = obs
                .enemy_units
                .iter()
                .any(|e| e.kind == UnitKind::Tank && dist_sq(tank.x, tank.z, e.x, e.z) < 48.0 * 48.0);
            let should_kite = close_inf_cnt >= if duel { 4 } else { 2 }
                || (!duel && close_inf_cnt >= 1 && (has_fort_close || tank.hp < tank.max_hp * 0.75));
            if should_kite {
                if tank_since >= 40 {
                    kiters.push(tank.id);
                    let n = close_inf_cnt as f32;
                    kite_vec.0 += tank.x - threat_sum_x / n;
                    kite_vec.1 += tank.z - threat_sum_z / n;
                }
                continue;
            }
        }

        // 1b. Clear explosive blast zone: if a Tank accidentally parked inside the splash zone
        //     (< 6 tiles) of an enemy production building while allies are sieging it, back off
        //     to clean cannon standoff (24-tile range) so allied Tanks & Helis can fire freely!
        if let Some(eb) = obs.enemy_buildings.iter().find(|b| {
            b.kind.is_production()
                && dist_sq(tank.x, tank.z, b.x, b.z) < 6.0 * 6.0
                && obs
                    .my_units
                    .iter()
                    .chain(obs.ally_units.iter())
                    .any(|a| {
                        a.id != tank.id
                            && matches!(a.kind, UnitKind::Tank | UnitKind::Helicopter)
                            && dist_sq(a.x, a.z, b.x, b.z) < 28.0 * 28.0
                    })
        }) {
            if tank_since >= 20 {
                let (bx, bz) = siege_arc_point(obs, eb.x, eb.z, home_x, home_z, genome.tank_siege_standoff, false);
                out_cmds.push(PlayerCommand::Move {
                    player_id: obs.player_id,
                    unit_ids: vec![tank.id],
                    x: bx,
                    z: bz,
                    shift_queue: false,
                });
                mem.last_order_tick.insert(tank.id, obs.tick);
            }
            continue;
        }

        // 1c. Synchronized focus fire. Shells are pledged across the whole platoon: pile onto the
        //     target that dies in the fewest volleys, spill over once it is already doomed. At most
        //     one Tank per Engineer, and only while no enemy armor is shooting back.
        let armor_close = obs
            .enemy_units
            .iter()
            .any(|e| e.kind == UnitKind::Tank && dist_sq(tank.x, tank.z, e.x, e.z) < 50.0 * 50.0);
        let mut pick: Option<(f32, &ObservedUnit)> = None;
        for e in &obs.enemy_units {
            let d = dist_sq(tank.x, tank.z, e.x, e.z).sqrt();
            let done = pledged.get(&e.id).copied().unwrap_or(0.0);
            let cost = match e.kind {
                UnitKind::Tank if d < FOCUS_R => {
                    let guns = tanks
                        .iter()
                        .filter(|t| dist_sq(t.x, t.z, e.x, e.z) < FOCUS_R * FOCUS_R)
                        .count()
                        .max(1) as f32;
                    let doomed = if done >= e.hp { 20.0 } else { 0.0 };
                    (e.hp / 98.0).ceil() / guns * 4.0 + d * 0.12 + doomed
                }
                UnitKind::Engineer if d < 40.0 && !armor_close && done <= 0.0 => {
                    d * 0.12 + if e.is_working() { 0.0 } else { 6.0 }
                }
                _ => continue,
            };
            if pick.is_none_or(|p| cost < p.0) {
                pick = Some((cost, e));
            }
        }
        if let Some((_, target)) = pick {
            *pledged.entry(target.id).or_insert(0.0) += 98.0;
            let d = dist_sq(tank.x, tank.z, target.x, target.z).sqrt();
            // Already parked with the right target as the nearest one: stationary auto-fire is
            // more accurate than the walk-in an attack order would trigger.
            let nearest_is_target = !obs.enemy_units.iter().any(|o| {
                o.id != target.id
                    && !o.kind.is_air()
                    && dist_sq(o.x, o.z, tank.x, tank.z) < d * d
            });
            if !tank.is_moving() && !tank.is_busy && d < 50.0 && nearest_is_target {
                continue;
            }
            let retarget = mem.tank_targets.get(&tank.id) != Some(&target.id);
            if (retarget && tank_since >= 12) || tank_since >= 70 {
                tank_attack_batches.entry(target.id).or_default().push(tank.id);
                mem.tank_targets.insert(tank.id, target.id);
                mem.last_order_tick.insert(tank.id, obs.tick);
            }
            continue;
        }

        // 2. Direct siege focus-fire on enemy production building from cannon standoff
        let enemy_tank_near = obs
            .enemy_units
            .iter()
            .any(|e| e.kind == UnitKind::Tank && dist_sq(tank.x, tank.z, e.x, e.z) < 50.0 * 50.0);
        let close_inf_near = obs.enemy_units.iter().any(|e| {
            e.kind == UnitKind::Infantry
                && !e.is_garrisoned()
                && dist_sq(tank.x, tank.z, e.x, e.z) < 24.0 * 24.0
        });
        let siege_bldg = obs
            .enemy_buildings
            .iter()
            .filter(|b| {
                let finishing_blow = b.hp < b.max_hp * 0.45;
                let enemy_tank_guarding = obs.enemy_units.iter().any(|e| {
                    e.kind == UnitKind::Tank && dist_sq(e.x, e.z, b.x, b.z) < 18.0 * 18.0
                });
                b.kind.is_production()
                    && (is_attacker || dist_sq(tank.x, tank.z, b.x, b.z) < 48.0 * 48.0)
                    && (finishing_blow || (!enemy_tank_near && !close_inf_near && !enemy_tank_guarding))
            })
            .min_by(|a, b| {
                let sa = dist_sq(tank.x, tank.z, a.x, a.z).sqrt() + (a.hp / a.max_hp.max(1.0)) * 30.0;
                let sb = dist_sq(tank.x, tank.z, b.x, b.z).sqrt() + (b.hp / b.max_hp.max(1.0)) * 30.0;
                sa.total_cmp(&sb)
            });

        if let Some(bldg) = siege_bldg {
            if (!tank.is_busy && tank_since >= 40) || tank_since >= 85 {
                if genome.strategy_version >= 2 {
                    tank_attack_batches.entry(bldg.id).or_default().push(tank.id);
                } else {
                    out_cmds.push(PlayerCommand::AttackEntity {
                        player_id: obs.player_id,
                        unit_ids: vec![tank.id],
                        target_id: bldg.id,
                        shift_queue: false,
                    });
                }
                mem.last_order_tick.insert(tank.id, obs.tick);
            }
            continue;
        }

        // 3. Demolish contested / enemy-garrisoned civilian buildings from 18-tile cannon standoff
        if !enemy_tank_near && !close_inf_near {
            let contested_civ = obs
                .civilian_buildings
                .iter()
                .filter(|c| {
                    if c.team == obs.team_id {
                        return false;
                    }
                    mem.contested_civ_buildings.contains_key(&c.id)
                        && dist_sq(tank.x, tank.z, c.x, c.z) < 50.0 * 50.0
                })
                .min_by(|a, b| {
                    let ga = if mem.contested_civ_buildings.contains_key(&a.id) {
                        0.0
                    } else {
                        22.0
                    };
                    let gb = if mem.contested_civ_buildings.contains_key(&b.id) {
                        0.0
                    } else {
                        22.0
                    };
                    let sa = dist_sq(tank.x, tank.z, a.x, a.z).sqrt() * 0.65
                        + (a.hp / a.max_hp.max(1.0)) * 45.0
                        + ga;
                    let sb = dist_sq(tank.x, tank.z, b.x, b.z).sqrt() * 0.65
                        + (b.hp / b.max_hp.max(1.0)) * 45.0
                        + gb;
                    sa.total_cmp(&sb)
                });

            if let Some(civ) = contested_civ {
                if (!tank.is_busy && tank_since >= 35) || tank_since >= 65 {
                    if genome.strategy_version >= 2 {
                        tank_attack_batches.entry(civ.id).or_default().push(tank.id);
                    } else {
                        out_cmds.push(PlayerCommand::AttackEntity {
                            player_id: obs.player_id,
                            unit_ids: vec![tank.id],
                            target_id: civ.id,
                            shift_queue: false,
                        });
                    }
                    mem.last_order_tick.insert(tank.id, obs.tick);
                }
                continue;
            }
        }

        // In v2+, if a Tank is already stationary inside optimal cannon standoff (15.5..22.5 tiles)
        // of a visible ground enemy, let it fire stationary (3x accuracy!) instead of walking closer!
        if genome.strategy_version >= 2 && !tank.is_moving() {
            let in_sweet_spot = obs.enemy_units.iter().any(|e| {
                if e.kind.is_air() || e.is_fortified() || e.is_garrisoned() {
                    return false;
                }
                let d2 = dist_sq(tank.x, tank.z, e.x, e.z);
                (18.0 * 18.0..=50.0 * 50.0).contains(&d2)
            });
            if in_sweet_spot {
                continue;
            }
        }

        if (!tank.is_busy && tank_since >= 45) || tank_since >= 130 {
            if is_attacker {
                attack_tanks.push(tank.id);
            } else {
                staging_tanks.push(tank.id);
            }
        }
    }

    if !kiters.is_empty() {
        let (cx, cz) = unit_group_centroid(&tanks, &kiters, home_x, home_z);
        let n = (kite_vec.0 * kite_vec.0 + kite_vec.1 * kite_vec.1).sqrt().max(0.5);
        let (x, z) = obs.find_nearest_fair_passable(
            UnitKind::Tank,
            (cx + kite_vec.0 / n * 12.0).clamp(5.0, obs.map_width as f32 - 5.0),
            (cz + kite_vec.1 / n * 12.0).clamp(5.0, obs.map_height as f32 - 5.0),
            6,
        );
        for &id in &kiters {
            mem.last_order_tick.insert(id, obs.tick);
        }
        out_cmds.push(PlayerCommand::Move {
            player_id: obs.player_id,
            unit_ids: kiters,
            x,
            z,
            shift_queue: false,
        });
    }
    for (tid, uids) in tank_attack_batches {
        out_cmds.push(PlayerCommand::AttackEntity {
            player_id: obs.player_id,
            unit_ids: uids,
            target_id: tid,
            shift_queue: false,
        });
    }

    if !attack_tanks.is_empty() {
        let (mut tx, mut tz) = pick_ground_combat_target(obs, mem, genome, true, true);
        let mut regrouping = false;
        // Leash: with nothing in sight, Tanks wait for the slower Infantry screen to catch up.
        let screen: Vec<&ObservedUnit> = obs
            .my_units
            .iter()
            .filter(|u| u.kind == UnitKind::Infantry && !u.is_garrisoned() && mem.is_attacker(u.id))
            .collect();
        let (lead_x, lead_z) = unit_group_centroid(&tanks, &attack_tanks, home_x, home_z);
        let contact = obs
            .enemy_units
            .iter()
            .any(|e| dist_sq(e.x, e.z, lead_x, lead_z) < 50.0 * 50.0)
            || obs
                .enemy_buildings
                .iter()
                .any(|b| dist_sq(b.x, b.z, lead_x, lead_z) < 30.0 * 30.0);
        // Team waves arrive together: whoever is ahead waits for the teammate's marching armor.
        let ally_marching = obs.team_pings.iter().any(|p| {
            p.player_id != obs.player_id
                && p.kind == rts_sim::types::MapPingKind::Attack
                && p.age_ticks < 280
        });
        let allies: Vec<&ObservedUnit> =
            obs.ally_units.iter().filter(|u| u.kind == UnitKind::Tank && !u.is_docked()).collect();
        if ally_marching && !contact && allies.len() >= 2 {
            let n = allies.len() as f32;
            let ax = allies.iter().map(|u| u.x).sum::<f32>() / n;
            let az = allies.iter().map(|u| u.z).sum::<f32>() / n;
            let mine = dist_sq(lead_x, lead_z, tx, tz).sqrt();
            let theirs = dist_sq(ax, az, tx, tz).sqrt();
            let gap = dist_sq(lead_x, lead_z, ax, az).sqrt();
            if mine + 8.0 < theirs && gap > 18.0 && gap < 110.0 {
                let (mx, mz) = ((lead_x + ax) * 0.5, (lead_z + az) * 0.5);
                (tx, tz) = obs.find_nearest_fair_passable(UnitKind::Tank, mx, mz, 8);
                regrouping = true;
            }
        }
        if screen.len() >= 3 && !contact && !regrouping {
            let n = screen.len() as f32;
            let sx = screen.iter().map(|u| u.x).sum::<f32>() / n;
            let sz = screen.iter().map(|u| u.z).sum::<f32>() / n;
            let (cx, cz) = unit_group_centroid(&tanks, &attack_tanks, home_x, home_z);
            let tank_left = dist_sq(cx, cz, tx, tz).sqrt();
            let inf_left = dist_sq(sx, sz, tx, tz).sqrt();
            if tank_left + 6.0 < inf_left && inf_left - tank_left < 70.0 {
                (tx, tz) = obs.find_nearest_fair_passable(UnitKind::Tank, sx, sz, 8);
                regrouping = true;
            }
        }
        for &id in &attack_tanks {
            mem.last_order_tick.insert(id, obs.tick);
        }
        mem.last_tank_group_cmd_tick = obs.tick;
        // In v2+, deploy attacking Tanks into a wide standoff FormationMove concave at ~19.5 tiles
        // from visible ground enemies (maximizes simultaneous LoF, eliminates move-fire spread,
        // and stays cleanly outside 13-tile Bazooka range!).
        let visible_ground_enemy = obs.enemy_units.iter().any(|e| !e.kind.is_air())
            || mem.recent_contact(obs).is_some();
        if genome.strategy_version >= 2 && visible_ground_enemy && !regrouping {
            let (cx, cz) = unit_group_centroid(&tanks, &attack_tanks, home_x, home_z);
            let dx = tx - cx;
            let dz = tz - cz;
            let d = (dx * dx + dz * dz).sqrt().max(1.0);
            let facing = dz.atan2(dx);
            let (fx, fz) = if d < 70.0 && d > TANK_STANDOFF {
                let raw_x = (tx - (dx / d) * TANK_STANDOFF).clamp(5.0, obs.map_width as f32 - 5.0);
                let raw_z = (tz - (dz / d) * TANK_STANDOFF).clamp(5.0, obs.map_height as f32 - 5.0);
                obs.find_nearest_fair_passable(UnitKind::Tank, raw_x, raw_z, 8)
            } else {
                (tx, tz)
            };
            if attack_tanks.len() >= 2 {
                out_cmds.push(PlayerCommand::FormationMove {
                    player_id: obs.player_id,
                    unit_ids: attack_tanks,
                    center_x: fx,
                    center_z: fz,
                    facing_rad: facing,
                    spacing: genome.formation_spacing_tank.max(4.0),
                    shift_queue: false,
                });
            } else {
                out_cmds.push(PlayerCommand::Move {
                    player_id: obs.player_id,
                    unit_ids: attack_tanks,
                    x: fx,
                    z: fz,
                    shift_queue: false,
                });
            }
        } else {
            out_cmds.push(PlayerCommand::Move {
                player_id: obs.player_id,
                unit_ids: attack_tanks,
                x: tx,
                z: tz,
                shift_queue: false,
            });
        }
    }
    let stage = pick_ground_combat_target(obs, mem, genome, true, false);
    drop_settled(obs, mem, &mut staging_tanks, stage, 11.0);
    if !staging_tanks.is_empty() {
        let (tx, tz) = stage;
        for &id in &staging_tanks {
            mem.last_order_tick.insert(id, obs.tick);
        }
        if staging_tanks.len() >= 3 && obs.enemy_units.is_empty() && obs.enemy_buildings.is_empty() {
            let facing = (tz - home_z).atan2(tx - home_x);
            out_cmds.push(PlayerCommand::FormationMove {
                player_id: obs.player_id,
                unit_ids: staging_tanks,
                center_x: tx,
                center_z: tz,
                facing_rad: facing,
                spacing: genome.formation_spacing_tank,
                shift_queue: false,
            });
        } else {
            out_cmds.push(PlayerCommand::Move {
                player_id: obs.player_id,
                unit_ids: staging_tanks,
                x: tx,
                z: tz,
                shift_queue: false,
            });
        }
    }
}

/// Runs Helicopter micro: **manual return to friendly Helipad to reload rockets**,
/// air-to-air interception, anti-armor raids, and FoW recon sweeps.
pub fn micro_helicopters(
    obs: &BotObservation<'_>,
    mem: &mut TacticalMemory,
    genome: &BotGenome,
    out_cmds: &mut Vec<PlayerCommand>,
) {
    let helis: Vec<ObservedUnit> = obs
        .my_units
        .iter()
        .copied()
        .filter(|u| u.kind == UnitKind::Helicopter)
        .collect();
    if helis.is_empty() {
        return;
    }

    // All completed friendly + teammate Helipads (DESIGN.md: any friendly Helipad can reload!)
    let friendly_pads: Vec<&ObservedBuilding> = obs
        .my_buildings
        .iter()
        .chain(obs.ally_buildings.iter())
        .filter(|b| b.kind == BuildingKind::Helipad && b.is_complete())
        .collect();

    let (home_x, home_z) = mem.home(obs);

    for heli in &helis {
        // 1. MANDATORY MANUAL HELIPAD RELOAD: pull back after spending most of a salvo
        //    or taking anti-air fire after firing rockets so Helis survive the return trip!
        let needs_reload = heli.rocket_count <= genome.heli_reload_rockets
            || heli.is_low_ammo()
            || (heli.rocket_count < defaults().helicopter.max_rockets && heli.hp < heli.max_hp * genome.heli_retreat_hp_ratio);
        if needs_reload || mem.reloading_helis.contains(&heli.id) {
            if heli.rocket_count >= defaults().helicopter.max_rockets {
                mem.reloading_helis.remove(&heli.id);
            } else if !friendly_pads.is_empty() {
                let already_ordered = mem.reloading_helis.contains(&heli.id);
                let at_helipad = friendly_pads
                    .iter()
                    .any(|p| dist_sq(heli.x, heli.z, p.x, p.z) <= 4.8 * 4.8);
                let last = mem.last_order_tick.get(&heli.id).copied().unwrap_or(0);
                // NEVER interrupt a Helicopter that is already hovering on a Helipad completing its 4s reload!
                if !already_ordered || (!at_helipad && !heli.is_busy && obs.tick.saturating_sub(last) >= 180) {
                    // Prefer an unoccupied nearby Helipad, else nearest friendly Helipad
                    let pad = friendly_pads
                        .iter()
                        .min_by(|a, b| {
                            let pa = if a.is_reloading_heli() { 900.0 } else { 0.0 }
                                + dist_sq(heli.x, heli.z, a.x, a.z);
                            let pb = if b.is_reloading_heli() { 900.0 } else { 0.0 }
                                + dist_sq(heli.x, heli.z, b.x, b.z);
                            pa.total_cmp(&pb)
                        })
                        .copied()
                        .unwrap();
                    out_cmds.push(PlayerCommand::HelipadReload {
                        player_id: obs.player_id,
                        heli_ids: vec![heli.id],
                        helipad_id: pad.id,
                        shift_queue: false,
                    });
                    mem.reloading_helis.insert(heli.id);
                    mem.last_order_tick.insert(heli.id, obs.tick);
                }
                continue;
            }
        }

        // 2. Loaded Helicopter combat targeting:
        //    Priority: enemy Helicopters (air-to-air!) -> enemy Tanks/Engineers -> enemy production buildings -> recon -> Infantry
        let last = mem.last_order_tick.get(&heli.id).copied().unwrap_or(0);
        let heli_since = obs.tick.saturating_sub(last);
        if (heli.is_busy && heli_since < 40) || heli_since < 20 {
            continue;
        }

        let high_value_target = obs
            .enemy_units
            .iter()
            .filter(|e| {
                matches!(
                    e.kind,
                    UnitKind::Helicopter | UnitKind::Tank | UnitKind::Engineer
                ) || dist_sq(e.x, e.z, home_x, home_z) < 48.0 * 48.0
            })
            .min_by(|a, b| {
                let score = |e: &ObservedUnit| -> f32 {
                    let d = dist_sq(heli.x, heli.z, e.x, e.z).sqrt();
                    let mult = match e.kind {
                        UnitKind::Helicopter if heli.rocket_count > 0 => 0.45,
                        UnitKind::Tank => 0.55,
                        UnitKind::Engineer => 0.85,
                        UnitKind::Infantry => 1.5,
                        UnitKind::Helicopter => 99.0,
                    };
                    d * mult
                };
                score(a).total_cmp(&score(b))
            });

        if let Some(target) = high_value_target {
            let aa_near = genome.strategy_version >= 2
                && !target.kind.is_air()
                && heli.rocket_count > 0
                && obs.enemy_units.iter().any(|e| {
                    e.kind == UnitKind::Infantry && dist_sq(e.x, e.z, target.x, target.z) < 15.0 * 15.0
                });
            if aa_near {
                // Hover at 18.5-tile rocket standoff (outside 16-tile Infantry rifle range!)
                let dx = home_x - target.x;
                let dz = home_z - target.z;
                let d = (dx * dx + dz * dz).sqrt().max(1.0);
                let sx = (target.x + (dx / d) * genome.heli_standoff_dist)
                    .clamp(5.0, obs.map_width as f32 - 5.0);
                let sz = (target.z + (dz / d) * genome.heli_standoff_dist)
                    .clamp(5.0, obs.map_height as f32 - 5.0);
                out_cmds.push(PlayerCommand::Move {
                    player_id: obs.player_id,
                    unit_ids: vec![heli.id],
                    x: sx,
                    z: sz,
                    shift_queue: false,
                });
            } else {
                out_cmds.push(PlayerCommand::AttackEntity {
                    player_id: obs.player_id,
                    unit_ids: vec![heli.id],
                    target_id: target.id,
                    shift_queue: false,
                });
            }
            mem.last_order_tick.insert(heli.id, obs.tick);
            continue;
        }

        let best_bldg = obs
            .enemy_buildings
            .iter()
            .filter(|b| b.kind.is_production())
            .min_by(|a, b| {
                let sa = dist_sq(heli.x, heli.z, a.x, a.z).sqrt() + (a.hp / a.max_hp.max(1.0)) * 25.0;
                let sb = dist_sq(heli.x, heli.z, b.x, b.z).sqrt() + (b.hp / b.max_hp.max(1.0)) * 25.0;
                sa.total_cmp(&sb)
            });

        if let Some(bldg) = best_bldg {
            let aa_near = genome.strategy_version >= 2
                && heli.rocket_count > 0
                && obs.enemy_units.iter().any(|e| {
                    e.kind == UnitKind::Infantry && dist_sq(e.x, e.z, bldg.x, bldg.z) < 16.0 * 16.0
                });
            if aa_near {
                let dx = home_x - bldg.x;
                let dz = home_z - bldg.z;
                let d = (dx * dx + dz * dz).sqrt().max(1.0);
                let sx = (bldg.x + (dx / d) * genome.heli_standoff_dist)
                    .clamp(5.0, obs.map_width as f32 - 5.0);
                let sz = (bldg.z + (dz / d) * genome.heli_standoff_dist)
                    .clamp(5.0, obs.map_height as f32 - 5.0);
                out_cmds.push(PlayerCommand::Move {
                    player_id: obs.player_id,
                    unit_ids: vec![heli.id],
                    x: sx,
                    z: sz,
                    shift_queue: false,
                });
            } else {
                out_cmds.push(PlayerCommand::AttackEntity {
                    player_id: obs.player_id,
                    unit_ids: vec![heli.id],
                    target_id: bldg.id,
                    shift_queue: false,
                });
            }
            mem.last_order_tick.insert(heli.id, obs.tick);
            continue;
        }

        // 2b. Rocket-strike confirmed enemy-garrisoned / damaged contested civilian buildings
        //     from 21-tile rocket range (outside 16-tile Infantry rifle range!) to flush defenders.
        if heli.rocket_count > 3 {
            let best_civ = obs
                .civilian_buildings
                .iter()
                .filter(|c| {
                    c.team != obs.team_id
                        && mem.contested_civ_buildings.contains_key(&c.id)
                        && dist_sq(heli.x, heli.z, c.x, c.z) < 90.0 * 90.0
                })
                .min_by(|a, b| {
                    let sa = dist_sq(heli.x, heli.z, a.x, a.z).sqrt() * 0.6
                        + (a.hp / a.max_hp.max(1.0)) * 45.0;
                    let sb = dist_sq(heli.x, heli.z, b.x, b.z).sqrt() * 0.6
                        + (b.hp / b.max_hp.max(1.0)) * 45.0;
                    sa.total_cmp(&sb)
                });
            if let Some(civ) = best_civ {
                out_cmds.push(PlayerCommand::AttackEntity {
                    player_id: obs.player_id,
                    unit_ids: vec![heli.id],
                    target_id: civ.id,
                    shift_queue: false,
                });
                mem.last_order_tick.insert(heli.id, obs.tick);
                continue;
            }
        }

        // 3. Fast air recon sweep over unexplored/shrouded sectors when enemy base is not yet spotted
        //    (avoid suiciding into enemy anti-air Infantry while the enemy base is still unfound!)
        let (sx, sz) = pick_exploration_target(
            obs,
            home_x,
            home_z,
            &mem.remembered_enemy_buildings,
            mem.scout_phase.wrapping_add(heli.id),
            true,
        );
        out_cmds.push(PlayerCommand::Move {
            player_id: obs.player_id,
            unit_ids: vec![heli.id],
            x: sx,
            z: sz,
            shift_queue: false,
        });
        mem.last_order_tick.insert(heli.id, obs.tick);
    }
}

/// Chooses the main ground objective (defend base -> visible enemy unit/building -> FoW exploration).
fn pick_ground_combat_target(
    obs: &BotObservation<'_>,
    mem: &TacticalMemory,
    genome: &BotGenome,
    prefer_buildings: bool,
    is_attacker: bool,
) -> (f32, f32) {
    let (home_x, home_z) = mem.home(obs);

    let mass_near = obs
        .enemy_units
        .iter()
        .filter(|e| dist_sq(e.x, e.z, home_x, home_z) < 52.0 * 52.0)
        .map(|e| unit_power(e.kind))
        .sum::<f32>()
        >= 4.0;
    // 1. Defend own & teammate production buildings if any enemy is threatening our bases!
    if let Some(threat) = obs
        .enemy_units
        .iter()
        .filter(|e| {
            if prefer_buildings && e.kind.is_air() {
                return false;
            }
            // Chasing one or two distant observers only burns APM and pulls the army apart.
            let reach = if mass_near { 52.0_f32 } else { 27.0 };
            if dist_sq(e.x, e.z, home_x, home_z) < reach * reach {
                return true;
            }
            genome.strategy_version >= 1
                && obs
                    .ally_buildings
                    .iter()
                    .any(|b| b.kind.is_production() && dist_sq(e.x, e.z, b.x, b.z) < 46.0 * 46.0)
        })
        .min_by(|a, b| {
            dist_sq(a.x, a.z, home_x, home_z).total_cmp(&dist_sq(b.x, b.z, home_x, home_z))
        })
    {
        return (threat.x, threat.z);
    }

    // 1b. If staging for a coordinated wave and base is safe, mass at forward staging point
    if !is_attacker {
        // Chase Engineers off Derricks on our half (ours or ones they are capturing).
        let foe = mirrored_home(obs, (home_x, home_z));
        if let Some(thief) = obs.enemy_units.iter().find(|e| {
            e.kind == UnitKind::Engineer
                && dist_sq(e.x, e.z, home_x, home_z) < dist_sq(e.x, e.z, foe.0, foe.1)
                && obs.oil_derricks.iter().any(|d| dist_sq(d.x, d.z, e.x, e.z) < 9.0 * 9.0)
        }) {
            return (thief.x, thief.z);
        }
        // (A reserve-army Derrick raid was tried in R6: it bled the army, -21..-54 Elo vs R5.)
        return mem.staging_point(obs, genome.staging_dist);
    }

    // Teammates rank targets from the same anchor, so both armies converge on one of them.
    let own_home = (home_x, home_z);
    let (home_x, home_z) = team_anchor(obs, own_home);

    // 2. Attack visible enemy production buildings (spread Tanks on a wide center firing arc
    //    and send Infantry to flank wings so Infantry never stand inside Tank LoF corridors!)
    if prefer_buildings {
        if let Some(eb) = obs
            .enemy_buildings
            .iter()
            .filter(|b| b.kind.is_production())
            .min_by(|a, b| {
                dist_sq(a.x, a.z, home_x, home_z).total_cmp(&dist_sq(b.x, b.z, home_x, home_z))
            })
        {
            return siege_arc_point(obs, eb.x, eb.z, home_x, home_z, genome.tank_siege_standoff, false);
        }
    }

    // 3. Engage nearest visible enemy unit (ground-only for Tanks).
    //    If that enemy unit is hugging an enemy production building (e.g. repairing Engineer),
    //    hold at clean weapon standoff so allies never flood the building's splash danger zone!
    let wave = mem.wave_center(obs);
    if let Some(enemy) = obs
        .enemy_units
        .iter()
        .filter(|e| !prefer_buildings || !e.kind.is_air())
        .filter(|e| wave.is_none_or(|c| dist_sq(e.x, e.z, c.0, c.1) < WAVE_REACH * WAVE_REACH))
        .min_by(|a, b| {
            dist_sq(a.x, a.z, home_x, home_z).total_cmp(&dist_sq(b.x, b.z, home_x, home_z))
        })
    {
        if let Some(eb) = obs
            .enemy_buildings
            .iter()
            .find(|b| b.kind.is_production() && dist_sq(enemy.x, enemy.z, b.x, b.z) < 9.5 * 9.5)
        {
            return if prefer_buildings {
                siege_arc_point(obs, eb.x, eb.z, home_x, home_z, genome.tank_siege_standoff, false)
            } else {
                siege_arc_point(obs, eb.x, eb.z, home_x, home_z, genome.inf_flank_standoff + 0.5, true)
            };
        }
        if prefer_buildings && enemy.is_garrisoned() {
            if let Some(civ) = obs
                .civilian_buildings
                .iter()
                .find(|c| c.team != obs.team_id && dist_sq(enemy.x, enemy.z, c.x, c.z) < 6.5 * 6.5)
            {
                return siege_arc_point(obs, civ.x, civ.z, home_x, home_z, genome.tank_siege_standoff + 0.5, false);
            }
        }
        return (enemy.x, enemy.z);
    }

    // 4. Visible enemy buildings for Infantry: flank on the wings at bazooka standoff
    if let Some(eb) = obs
        .enemy_buildings
        .iter()
        .filter(|b| b.kind.is_production())
        .min_by(|a, b| {
            dist_sq(a.x, a.z, home_x, home_z).total_cmp(&dist_sq(b.x, b.z, home_x, home_z))
        })
    {
        return siege_arc_point(obs, eb.x, eb.z, home_x, home_z, genome.inf_flank_standoff, true);
    }

    let (home_x, home_z) = own_home;
    // 4b. Enemy-held Oil Derricks outside their base: each is +3 cr/s for them and, once our
    //     Engineers recapture it, +3 cr/s and a $250 bounty for us.
    // Clearly ahead, the wave skips them and finishes the game.
    if let Some(p) = mem.recent_contact(obs) {
        return p;
    }
    let ahead = mem.ahead(obs);
    if let Some(d) = enemy_derrick_target(obs, mem).filter(|_| !ahead) {
        return siege_arc_point(obs, d.0, d.1, home_x, home_z, 6.0, !prefer_buildings);
    }

    // 5. Push remembered enemy building or committed FoW exploration sector
    // Stop short of a remembered building: Tanks see it from there and out-range its defenders.
    let near = if prefer_buildings { 27.0 } else { 20.0 };
    if let Some(&(rx, rz)) = mem.remembered_enemy_buildings.first() {
        return siege_arc_point(obs, rx, rz, home_x, home_z, near, false);
    }
    // Two-team maps are point-symmetric, so their base stands opposite ours until proven otherwise.
    let foe = mirrored_home(obs, own_home);
    if obs.team_count == 2 && obs.fow_at(foe.0, foe.1) == rts_sim::FowState::Unexplored {
        return siege_arc_point(obs, foe.0, foe.1, home_x, home_z, near, false);
    }
    if let Some((sx, sz, _)) = mem.committed_sector {
        return (sx, sz);
    }
    pick_exploration_target(
        obs,
        home_x,
        home_z,
        &mem.remembered_enemy_buildings,
        mem.scout_phase,
        false,
    )
}

/// Mean of all team production buildings (identical for both teammates); own home without allies.
fn team_anchor(obs: &BotObservation<'_>, home: (f32, f32)) -> (f32, f32) {
    if obs.ally_buildings.is_empty() {
        return home;
    }
    let (mut x, mut z, mut n) = (0.0_f32, 0.0_f32, 0.0_f32);
    for b in obs.my_buildings.iter().chain(obs.ally_buildings.iter()) {
        if b.kind.is_production() {
            x += b.x;
            z += b.z;
            n += 1.0;
        }
    }
    if n > 0.0 { (x / n, z / n) } else { home }
}

/// Units already standing at the staging point need no order; the rest wait for a shared one
/// (at most one staging move per unit kind every 2 seconds).
fn drop_settled(
    obs: &BotObservation<'_>,
    mem: &mut TacticalMemory,
    ids: &mut Vec<u32>,
    at: (f32, f32),
    r: f32,
) {
    ids.retain(|id| {
        obs.my_units
            .iter()
            .find(|u| u.id == *id)
            .is_some_and(|u| dist_sq(u.x, u.z, at.0, at.1) > r * r)
    });
    let tick = if r < 10.0 { &mut mem.last_inf_group_cmd_tick } else { &mut mem.last_tank_group_cmd_tick };
    if ids.is_empty() {
        return;
    }
    if obs.tick.saturating_sub(*tick) < 40 {
        ids.clear();
    } else {
        *tick = obs.tick;
    }
}

/// Tells teammates where our wave is going (and that it is going at all).
pub fn ping_wave(obs: &BotObservation<'_>, mem: &TacticalMemory, genome: &BotGenome, out: &mut Vec<PlayerCommand>) {
    if obs.ally_buildings.is_empty() && obs.ally_units.is_empty() {
        return;
    }
    let fresh = obs
        .team_pings
        .iter()
        .any(|p| p.player_id == obs.player_id && p.age_ticks < 200);
    if mem.committed_attackers.len() < 3 || fresh {
        return;
    }
    let (x, z) = pick_ground_combat_target(obs, mem, genome, true, true);
    out.push(PlayerCommand::MapPing {
        player_id: obs.player_id,
        kind: rts_sim::types::MapPingKind::Attack,
        x,
        z,
    });
}

/// Computes a per-player standoff siege point on a clean firing concave around `(bx, bz)`
/// so allied units never stack inside explosive splash radii or block each other's lines of fire.
/// When `flank_wings` is true (Infantry), positions units on the outer flanks so Tanks hold a
/// clear center firing corridor.
fn siege_arc_point(
    obs: &BotObservation<'_>,
    bx: f32,
    bz: f32,
    home_x: f32,
    home_z: f32,
    standoff: f32,
    flank_wings: bool,
) -> (f32, f32) {
    let base_ang = (home_z - bz).atan2(home_x - bx);
    let offset = if flank_wings {
        let side = if obs.player_id.is_multiple_of(2) {
            1.0
        } else {
            -1.0
        };
        let wing_slot = ((obs.player_id as usize / 2) % 4) as f32;
        side * (1.15 + wing_slot * 0.24)
    } else {
        // Spread Tanks across [-1.02, +1.02] radians along the center firing concave
        let slot = ((obs.player_id as usize) % 7) as f32 - 3.0;
        slot * 0.34
    };
    let min_dist_sq = (standoff * 0.72).powi(2);
    let max_x = obs.map_width as f32 - 6.0;
    let max_z = obs.map_height as f32 - 6.0;
    // Try primary arc angle, mirrored angle (for map-edge buildings), then interior base_ang
    for cand_ang in [base_ang + offset, base_ang - offset, base_ang] {
        let raw_x = (bx + cand_ang.cos() * standoff).clamp(6.0, max_x);
        let raw_z = (bz + cand_ang.sin() * standoff).clamp(6.0, max_z);
        if dist_sq(raw_x, raw_z, bx, bz) >= min_dist_sq {
            return obs.find_nearest_fair_passable(UnitKind::Tank, raw_x, raw_z, 8);
        }
    }
    let raw_x = (bx + base_ang.cos() * standoff).clamp(6.0, max_x);
    let raw_z = (bz + base_ang.sin() * standoff).clamp(6.0, max_z);
    obs.find_nearest_fair_passable(UnitKind::Tank, raw_x, raw_z, 8)
}

#[inline]
pub fn dist_sq(ax: f32, az: f32, bx: f32, bz: f32) -> f32 {
    let dx = ax - bx;
    let dz = az - bz;
    dx * dx + dz * dz
}

fn unit_group_centroid(
    units: &[ObservedUnit],
    ids: &[u32],
    fallback_x: f32,
    fallback_z: f32,
) -> (f32, f32) {
    let mut sx = 0.0_f32;
    let mut sz = 0.0_f32;
    let mut cnt = 0usize;
    for u in units {
        if ids.contains(&u.id) {
            sx += u.x;
            sz += u.z;
            cnt += 1;
        }
    }
    if cnt > 0 {
        (sx / cnt as f32, sz / cnt as f32)
    } else {
        (fallback_x, fallback_z)
    }
}
