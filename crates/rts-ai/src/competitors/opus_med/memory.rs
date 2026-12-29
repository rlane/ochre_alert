//! What the bot remembers between decisions, refreshed from each fog-filtered observation.

use std::collections::{BTreeMap, BTreeSet};

use rts_sim::types::{BuildingKind, FowState, PlayerCommand, UnitKind};

use super::geom::*;
use super::orders::command_unit_ids;
use super::plans::Playbook;
use super::targets::pick_exploration_target;
use super::waves::{base_raided, closing};
use crate::narrator::WaveCall;
use crate::observe::BotObservation;

/// A wave only turns aside for enemies this close to it.
pub const WAVE_REACH: f32 = 70.0;

/// Where the creeping army stands: share of the way to the map center.
const CREEP: f32 = 0.82;
/// It keeps this far from the enemy base, whose Tanks park 20 tiles in front and reach 48.
const CAMP_GAP: f32 = 112.0;
/// The same while the rival's Tanks are at the midfield rather than parked at home.
const CONTEST_GAP: f32 = 80.0;
/// Own Tanks from which on it leaves the base: rivals who attack at all have come by then.
const CREEP_TANKS: usize = 30;
/// The same against a rival whose Tanks take the midfield early and would shell us at home from there.
const CONTEST_TANKS: usize = 7;
/// Estimated enemy army, as a multiple of ours, from which a lone player gives up the midfield.
const OUTMATCHED: f32 = 1.4;
/// A lone player holds the midfield until this tick, and goes home if no rival Tank came out by then.
const CONTEST_UNTIL: u32 = 7200;

/// An in-flight `BuildOrder` (the site is not reserved until the Engineer arrives).
#[derive(Debug, Clone, Copy, serde::Serialize, serde::Deserialize)]
pub struct PendingBuild {
    pub engineer_id: u32,
    pub kind: BuildingKind,
    pub x: f32,
    pub z: f32,
    pub issued_tick: u32,
}

/// Last-known sighting of an enemy unit (strictly from `obs.enemy_units`).
#[derive(Debug, Clone, Copy, serde::Serialize, serde::Deserialize)]
pub struct SeenEnemy {
    pub kind: UnitKind,
    pub x: f32,
    pub z: f32,
    pub tick: u32,
    pub hp: f32,
    pub fortified: bool,
}

#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct TacticalMemory {
    /// Tunable constants (see `genes.rs`).
    pub params: super::genes::Params,
    /// The game plan of this match.
    pub playbook: Playbook,
    pub siege: super::siege::Siege,
    /// An early crowd of enemy Infantry, and what became of it.
    pub rush: super::rush::Rush,
    pub home_pos: Option<(f32, f32)>,
    pub pending_build: Option<PendingBuild>,
    pub build_retry_count: u32,
    pub rallied_buildings: Vec<u32>,
    /// Last-seen positions of enemy production buildings (kept in shroud).
    pub remembered_enemy_buildings: Vec<(f32, f32)>,
    /// Civilian buildings that recently housed enemy shooters (`id -> last_seen_tick`).
    pub contested_civ_buildings: BTreeMap<u32, u32>,
    /// Committed exploration sector (x, z, set tick), so armies don't oscillate mid-march.
    pub committed_sector: Option<(f32, f32, u32)>,
    /// Units released into the active assault wave (new units stage first).
    pub committed_attackers: BTreeSet<u32>,
    /// Tick of the last wave launch, reinforcement or retreat.
    pub wave_state_tick: u32,
    /// Tick of the last order given to each unit.
    pub last_order_tick: BTreeMap<u32, u32>,
    pub last_inf_group_cmd_tick: u32,
    pub last_tank_group_cmd_tick: u32,
    pub scout_phase: u32,
    /// Last sighting of every enemy unit.
    pub enemy_seen: BTreeMap<u32, SeenEnemy>,
    /// No new assault wave before this tick (after a retreat).
    pub retreat_until: u32,
    /// The home army waits at the forward line.
    pub forward: bool,
    /// A lone player's waiting army stands just short of the midfield.
    pub creeping: bool,
    /// The rival of a duel brought Tanks to the midfield early.
    pub armor_met: bool,
    /// The midfield is worth fighting for: it is still early, or the rival's Tanks came for it.
    pub contested: bool,
    /// Retreats so far (raises the next wave's required power margin).
    pub retreats: u32,
    /// Numbers behind the latest attack or fall-back decision (for `thoughts.rs` only).
    pub wave_call: WaveCall,
    /// Tick of our last Engineer `QueueUnit` (queued units are invisible until spawned).
    pub last_eng_queue_tick: u32,
    pub engs_ordered: u32,
    /// Combat power we lost, our teammates lost, and we destroyed (kills are booked for the team).
    pub my_lost_value: f32,
    pub ally_lost_value: f32,
    pub enemy_killed_value: f32,
    /// Booked kills by unit id, reversed if the "dead" unit shows up again.
    pub booked_kills: BTreeMap<u32, f32>,
    pub my_units_prev: BTreeMap<u32, UnitKind>,
    pub ally_units_prev: BTreeMap<u32, UnitKind>,
    /// Garrisons stay empty until this tick after a wave launches.
    pub no_garrison_until: u32,
    /// Infantry exploring our half for Oil Derricks and the goals of all scouts.
    pub scouts: [Option<u32>; 2],
    pub scout_goals: BTreeMap<u32, (f32, f32)>,
    /// Dug-in lookouts ahead of the home Tank line.
    pub pickets: [super::pickets::Picket; super::pickets::SLOTS],
    /// Hidden lookout beside the enemy camp.
    pub spy: super::spy::Spy,
    /// Where our lookouts last saw the enemy army parked.
    pub camp_mark: Option<(f32, f32)>,
    /// Last tick with a parked enemy army in view of nobody but our lookouts.
    pub siege_seen: Option<u32>,
    /// Last tick with a crowd of standing or dug-in enemy soldiers in view.
    pub nest_seen: Option<u32>,
    /// Where and when we last called for artillery.
    pub barrage: Option<((f32, f32), u32)>,
    /// Helicopters on their way to or on a Helipad.
    pub reloading_helis: BTreeSet<u32>,
    /// Every Helicopter we ever had.
    pub helis_built: BTreeSet<u32>,
    /// Last focus-fire target ordered per Tank.
    pub tank_targets: BTreeMap<u32, u32>,
    /// Engineer -> Oil Derrick capture assignments.
    pub derrick_jobs: BTreeMap<u32, u32>,
    /// Infantry that cover an Engineer at a Derrick on the enemy half.
    pub escorts: BTreeSet<u32>,
    /// No Engineer raids an enemy Derrick before this tick (after one was lost on a job).
    pub raid_after: u32,
    /// Enemy cannons heard firing out of the fog.
    pub guns: Vec<super::guns::Gun>,
    /// Tick of the last order that sent our wave around the side (for `thoughts.rs` only).
    pub flanked: Option<u32>,
    /// The two-sided attack of a lone player's wave.
    pub pincer: Option<super::flank::Pincer>,
    /// Latest charge at unseen guns: tick, our healthy Tanks, their guns (for `thoughts.rs` only).
    pub charge: Option<(u32, f32, usize)>,
}

/// Adds up the combat power of units present in `prev` but gone now, and updates `prev`.
fn book_losses(prev: &mut BTreeMap<u32, UnitKind>, now: BTreeMap<u32, UnitKind>, lost: &mut f32) {
    for (_, k) in prev.iter().filter(|(id, _)| !now.contains_key(id)) {
        *lost += unit_power(*k);
    }
    *prev = now;
}

impl TacticalMemory {
    pub fn home(&self, obs: &BotObservation<'_>) -> (f32, f32) {
        self.home_pos.unwrap_or((obs.map_width as f32 * 0.5, obs.map_height as f32 * 0.5))
    }

    pub fn is_attacker(&self, unit_id: u32) -> bool {
        self.committed_attackers.contains(&unit_id)
    }

    /// On scout or picket duty, so not part of the army.
    pub fn is_detached(&self, unit_id: u32) -> bool {
        self.scouts.contains(&Some(unit_id))
            || self.escorts.contains(&unit_id)
            || self.siege.crew.contains(&unit_id)
            || self.spy.unit == Some(unit_id) || self.pickets.iter().any(|p| p.unit == Some(unit_id))
    }

    /// Ticks since the unit's last order.
    pub fn since(&self, obs: &BotObservation<'_>, unit_id: u32) -> u32 {
        obs.tick.saturating_sub(self.last_order_tick.get(&unit_id).copied().unwrap_or(0))
    }

    /// Emits a command and stamps every unit it addresses.
    pub fn issue(&mut self, obs: &BotObservation<'_>, out: &mut Vec<PlayerCommand>, cmd: PlayerCommand) {
        self.last_order_tick.extend(command_unit_ids(&cmd).into_iter().map(|id| (id, obs.tick)));
        out.push(cmd);
    }

    /// Symmetric-economy prior on the enemy team's current army power: both sides earn the same
    /// income, so it is roughly our team's army plus our losses minus what we have killed.
    pub fn enemy_army_prior(&self, obs: &BotObservation<'_>) -> f32 {
        let ours = power_sum(friends(obs).filter(|u| u.kind != UnitKind::Engineer));
        (ours + self.my_lost_value + self.ally_lost_value - self.enemy_killed_value).max(0.0)
    }

    /// Power of enemies seen within the last ~70 seconds.
    pub fn enemy_power_est(&self, tick: u32) -> f32 {
        self.enemy_seen
            .values()
            .filter(|s| tick.saturating_sub(s.tick) <= 1400)
            .map(|s| unit_power(s.kind) * if s.fortified { 1.4 } else { 1.0 })
            .sum()
    }

    /// Number of enemy units of `kind` seen within the last ~70 seconds.
    pub fn enemy_count_est(&self, tick: u32, kind: UnitKind) -> usize {
        self.enemy_seen.values().filter(|s| s.kind == kind && tick.saturating_sub(s.tick) <= 1400).count()
    }

    /// Enemy power (live + sightings in the last 10s) within `r` tiles of `p`.
    pub fn enemy_power_near(&self, tick: u32, p: impl Pos, r: f32) -> f32 {
        let p = p.pos();
        self.enemy_seen
            .values()
            .filter(|s| tick.saturating_sub(s.tick) <= 200 && within(s, p, r))
            .map(|s| unit_power(s.kind) * if s.fortified { 1.6 } else { 1.0 })
            .sum()
    }

    /// Whether a unit at `p` is still on its way home from a lost battle.
    pub fn falls_back(&self, obs: &BotObservation<'_>, p: impl Pos) -> bool {
        obs.tick < self.retreat_until && d2(p, self.home(obs)) > 45.0 * 45.0
    }

    /// Mean position of the committed wave.
    pub fn wave_center(&self, obs: &BotObservation<'_>) -> Option<(f32, f32)> {
        centroid(obs.my_units.iter().filter(|u| self.is_attacker(u.id)))
    }

    /// Nearest ground enemy near the wave that slipped out of sight within the last 5 seconds.
    pub fn recent_contact(&self, obs: &BotObservation<'_>) -> Option<(f32, f32)> {
        let center = self.wave_center(obs)?;
        let seen = self
            .enemy_seen
            .values()
            .filter(|s| matches!(s.kind, UnitKind::Tank | UnitKind::Infantry))
            .filter(|s| obs.tick.saturating_sub(s.tick) <= 100 && within(s, center, WAVE_REACH));
        nearest(seen, center).map(|s| s.pos())
    }

    /// Where the army waits: close to home, or toward the midfield while `creeping` or `forward`.
    pub fn staging_point(&self, obs: &BotObservation<'_>) -> (f32, f32) {
        let home = self.home(obs);
        let edge = obs.map_width.min(obs.map_height) as f32 * 0.22;
        let dir = (obs.map_width as f32 * 0.5 - home.0, obs.map_height as f32 * 0.5 - home.1);
        let d = dist(dir, (0.0, 0.0)).max(1.0);
        let lead = if self.creeping {
            let gap = if self.contested { CONTEST_GAP } else { CAMP_GAP };
            (d * CREEP).min(d * 2.0 - gap).max(20.0)
        } else if self.forward {
            (d - edge).max(20.0)
        } else {
            20.0
        };
        passable(obs, UnitKind::Tank, clamp_map(obs, along(home, dir, d, lead), 8.0), 10)
    }

    /// Moves the waiting army to the midfield when time runs out, since units near the center count
    /// then, unless the base needs it. Standing there earlier lost more battles than it won ground.
    fn update_line(&mut self, obs: &BotObservation<'_>) {
        let hurt = production(&obs.my_buildings).any(|b| b.is_complete() && hp_frac(b) < 0.9);
        let calm = !hurt && !base_raided(obs);
        self.forward = closing(obs) && calm;
        // Teams wait at home: contesting the midfield cost them more games than it won.
        let tanks = of_kind(&obs.my_units, UnitKind::Tank).count();
        let opening = obs.tick < CONTEST_UNTIL && obs.team_count == 2 && !has_team(obs);
        self.armor_met |= opening && self.armor_out(obs);
        self.contested = opening || self.armor_met;
        let (from, slack) = if self.contested { (CONTEST_TANKS, 1) } else { (CREEP_TANKS, 4) };
        let enough = tanks >= if self.creeping { from - slack } else { from };
        // A beaten army that walks back out in threes is shelled in threes: rebuild at home first.
        let ours = power_sum(friends(obs).filter(|u| u.kind != UnitKind::Engineer));
        let outmatched = self.enemy_army_prior(obs) > ours * OUTMATCHED + 2.0;
        // Marching out against more Tanks than we have loses the first battle, and the game with it.
        // An army already out there stays: turning its back under fire costs even more.
        let rivals = self.enemy_seen.values();
        let rivals = rivals.filter(|s| s.kind == UnitKind::Tank && obs.tick.saturating_sub(s.tick) <= 800);
        let outnumbered = !self.creeping && rivals.count() > tanks;
        self.creeping =
            !has_team(obs) && calm && enough && !outmatched && !outnumbered && obs.tick >= self.retreat_until && self.lies_in_wait(obs);
    }

    /// Whether enemy Tanks were seen or heard well outside their own camp.
    fn armor_out(&self, obs: &BotObservation<'_>) -> bool {
        let home = self.home(obs);
        let foe = mirrored_home(obs, home);
        let out = |p: (f32, f32)| dist(p, foe) > dist(home, foe) * 0.3;
        self.guns.iter().any(|g| out(g.at))
            || self.enemy_seen.values().any(|s| s.kind == UnitKind::Tank && out(s.pos()))
    }

    /// Updates everything above from the current observation, then decides on waves.
    pub fn refresh(&mut self, obs: &BotObservation<'_>) {
        // Home is our first building, else a (respawned) Engineer, else a teammate's base.
        if let Some(b) = obs.my_buildings.first() {
            self.home_pos = Some(b.pos());
        } else if let Some(eng) = of_kind(&obs.my_units, UnitKind::Engineer).next() {
            self.home_pos = Some(eng.pos());
        } else if self.home_pos.is_none() {
            self.home_pos = obs.ally_buildings.first().map(|b| b.pos());
        }

        if let Some(pb) = self.pending_build {
            let builder = obs.my_units.iter().find(|u| u.id == pb.engineer_id);
            let age = obs.tick.saturating_sub(pb.issued_tick);
            // A builder still walking to a distant site keeps its order.
            let timed_out = age > 900 || (age > 220 && !builder.is_some_and(|u| u.is_moving()));
            if obs.my_buildings.iter().any(|b| b.kind == pb.kind && within(b, (pb.x, pb.z), 9.0)) {
                self.pending_build = None;
                self.build_retry_count = 0;
            } else if builder.is_none() || timed_out {
                self.pending_build = None;
                self.build_retry_count = self.build_retry_count.wrapping_add(1);
            }
        }

        let jobs = self.derrick_jobs.len();
        self.derrick_jobs.retain(|id, _| obs.my_units.iter().any(|u| u.id == *id));
        if self.derrick_jobs.len() < jobs {
            self.raid_after = obs.tick + 1200;
        }
        if obs.tick.is_multiple_of(100) {
            let alive: BTreeSet<u32> = obs.my_units.iter().map(|u| u.id).collect();
            self.last_order_tick.retain(|id, _| alive.contains(id));
        }

        self.track_enemies(obs);
        self.watch_rush(obs);
        self.track_guns(obs);
        self.track_buildings(obs);
        self.track_sector(obs);
        self.update_wave(obs);
        self.update_line(obs);
    }

    /// Enemy sightings, kill detection and both sides' losses.
    fn track_enemies(&mut self, obs: &BotObservation<'_>) {
        let now = obs.tick;
        for e in &obs.enemy_units {
            if let Some(p) = self.booked_kills.remove(&e.id) {
                self.enemy_killed_value -= p;
            }
            let fortified = e.is_fortified() || e.is_garrisoned();
            self.enemy_seen.insert(e.id, SeenEnemy { kind: e.kind, x: e.x, z: e.z, tick: now, hp: e.hp, fortified });
        }
        // An enemy that vanished while its last spot and the surroundings are in live vision has
        // almost certainly died, and so has a vehicle one shell from death. Infantry may just have
        // slipped into cover, so they only count close to our troops. Mistakes are reversed above.
        let visible = |x: f32, z: f32| obs.fow_at(x, z) == FowState::Visible;
        let around = |s: &SeenEnemy| {
            [(3.5, 0.0), (-3.5, 0.0), (0.0, 3.5), (0.0, -3.5)]
                .iter()
                .filter(|(dx, dz)| visible(s.x + dx, s.z + dz))
                .count()
        };
        let near_us = |s: &SeenEnemy, r: f32| {
            friends(obs).any(|u| u.kind != UnitKind::Engineer && within(u, s, r))
        };
        // Our shells land 8 seconds after the call, mostly far from our troops.
        let barrage = self.barrage.filter(|b| (150..340).contains(&now.saturating_sub(b.1)));
        let shelled = |s: &SeenEnemy| barrage.is_some_and(|b| within(s, b.0, 18.0));
        let killed: Vec<(u32, f32)> = self
            .enemy_seen
            .iter()
            .filter(|(_, s)| s.tick != now && now.saturating_sub(s.tick) <= 24)
            .filter(|(_, s)| match s.kind {
                UnitKind::Engineer => false,
                UnitKind::Infantry => visible(s.x, s.z) && around(s) == 4 && (near_us(s, 26.0) || shelled(s)),
                _ => (near_us(s, 56.0) || shelled(s)) && (s.hp < 110.0 || (visible(s.x, s.z) && around(s) >= 3)),
            })
            .map(|(id, s)| (*id, unit_power(s.kind)))
            .collect();
        for (id, power) in killed {
            self.enemy_seen.remove(&id);
            self.enemy_killed_value += power;
            self.booked_kills.insert(id, power);
        }
        let mine = obs.my_units.iter().map(|u| (u.id, u.kind)).collect();
        book_losses(&mut self.my_units_prev, mine, &mut self.my_lost_value);
        let ally = obs.ally_units.iter().map(|u| (u.id, u.kind)).collect();
        book_losses(&mut self.ally_units_prev, ally, &mut self.ally_lost_value);
        self.enemy_seen.retain(|_, s| {
            // A last-seen spot in live vision without the unit goes stale faster.
            let gone = |age: u32| age > 60 && !s.kind.is_air() && visible(s.x, s.z);
            let age = now.saturating_sub(s.tick);
            age <= 400 || (age <= 2400 && !gone(age))
        });
    }

    /// Enemy production sites and civilian houses used by enemy shooters.
    fn track_buildings(&mut self, obs: &BotObservation<'_>) {
        for eb in production(&obs.enemy_buildings) {
            if !self.remembered_enemy_buildings.iter().any(|r| within(*r, eb, 8.0)) {
                self.remembered_enemy_buildings.push(eb.pos());
            }
        }
        self.remembered_enemy_buildings.retain(|r| {
            obs.fow_at(r.0, r.1) != FowState::Visible
                || production(&obs.enemy_buildings).any(|eb| within(eb, *r, 9.0))
        });
        // Damage alone proves nothing: whole waves used to stop and shell empty ruins.
        let not_ours = || obs.civilian_buildings.iter().filter(|c| c.team != obs.team_id);
        for e in obs.enemy_units.iter().filter(|e| e.is_garrisoned()) {
            if let Some(civ) = not_ours().find(|c| within(e, c, 6.5)) {
                self.contested_civ_buildings.insert(civ.id, obs.tick);
            }
        }
        self.contested_civ_buildings
            .retain(|id, seen| obs.tick.saturating_sub(*seen) <= 500 && not_ours().any(|c| c.id == *id));
    }

    /// Advances the exploration sector once it is scouted and clear, or timed out.
    fn track_sector(&mut self, obs: &BotObservation<'_>) {
        if let Some((sx, sz, set_tick)) = self.committed_sector {
            let at = (sx, sz);
            let cleared = obs.fow_at(sx, sz) == FowState::Visible
                && !production(&obs.enemy_buildings).any(|b| within(b, at, 26.0))
                && !obs.enemy_units.iter().any(|u| within(u, at, 22.0));
            if cleared || obs.tick.saturating_sub(set_tick) > 450 {
                self.committed_sector = None;
                self.scout_phase = self.scout_phase.wrapping_add(1);
            }
        }
        if self.committed_sector.is_none() {
            let (x, z) = pick_exploration_target(obs, self, self.scout_phase);
            self.committed_sector = Some((x, z, obs.tick));
        }
    }
}
