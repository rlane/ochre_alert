//! When the army leaves home, gets reinforced, and breaks off.

use rts_sim::types::{BuildingKind, MapPingKind, PlayerCommand, UnitKind};

use super::geom::*;
use super::memory::TacticalMemory;
use super::plans::Playbook;
use super::targets::pick_ground_combat_target;
use crate::narrator::{WaveCall, WaveReason};
use crate::observe::{BotObservation, ObservedUnit};

/// Combat power floor for a wave (Infantry = 1, Tank = 4.2).
const LAUNCH_POWER: f32 = 16.0;

/// A broken rush is a reason to strike until this tick; later the rival has an army again.
const STRIKE_BACK: u32 = 9600;

/// From this tick on a lost battle costs no more than running out of time: attack at even odds, and stay.
const LAST_CALL: u32 = 21000;

/// From this tick on `gunline` stops waiting once its side is this many times as strong as the rival.
const PRESS_FROM: u32 = 9000;
const PRESS_LEAD: f32 = 1.3;

/// Share of the enemy power in sight that both armies need for one to follow the other.
const FOLLOW_ODDS: f32 = 0.85;

/// Enemy fighters stand next to our production.
pub fn base_raided(obs: &BotObservation<'_>) -> bool {
    enemy_fighters(obs).any(|e| production(&obs.my_buildings).any(|b| within(e, b, 40.0)))
}

/// The last 75 seconds of a match with the official limit of 25 minutes.
pub fn closing(obs: &BotObservation<'_>) -> bool {
    (28500..30000).contains(&obs.tick)
}

/// Tanks lose fighting power with their health.
fn scaled_power(u: &ObservedUnit) -> f32 {
    unit_power(u.kind) * (0.4 + 0.6 * (u.hp / u.max_hp.max(1.0)).clamp(0.0, 1.0))
}

/// A teammate pinged an attack less than `max_age` ticks ago.
pub fn ally_attacks(obs: &BotObservation<'_>, max_age: u32) -> bool {
    obs.team_pings
        .iter()
        .any(|p| p.player_id != obs.player_id && p.kind == MapPingKind::Attack && p.age_ticks < max_age)
}

/// Our army split into the committed wave and the reserve at home.
#[derive(Default)]
struct Forces<'a> {
    wave: Vec<&'a ObservedUnit>,
    wave_power: f32,
    reserve_ids: Vec<u32>,
    reserve_power: f32,
    ally_power: f32,
}

impl TacticalMemory {
    /// Commits the reserve only with a power advantage, never trickles units into a superior
    /// position, and pulls a losing wave back home.
    pub fn update_wave(&mut self, obs: &BotObservation<'_>) {
        self.committed_attackers.retain(|id| obs.my_units.iter().any(|u| u.id == *id));
        // Too late to arrive and win: whoever is not at the enemy base yet goes to hold the center.
        if closing(obs) && production(&obs.enemy_buildings).next().is_none() {
            self.committed_attackers.clear();
            return;
        }
        let f = self.muster(obs);
        let need = self.launch_need(obs);
        if self.break_off(obs, &f, need) || obs.tick < self.retreat_until || f.reserve_ids.is_empty() {
            return;
        }
        if self.should_launch(obs, &f, need) {
            let total = f.reserve_power + f.wave_power + f.ally_power;
            let reason = if total >= need { WaveReason::WaveReady } else { WaveReason::PressingBelowTarget };
            self.wave_call = WaveCall { reason, ours: total, against: Some(need) };
            if f.wave_power <= 0.0 {
                self.no_garrison_until = obs.tick + 600;
            }
            self.committed_attackers.extend(f.reserve_ids);
            self.wave_state_tick = obs.tick;
        }
    }

    /// Sorts our fighting units into wave and reserve.
    fn muster<'a>(&self, obs: &'a BotObservation<'_>) -> Forces<'a> {
        // Teams launch together: sightings cover both rivals, so weigh them against both armies.
        let ally_power = power_sum(obs.ally_units.iter().filter(|u| !u.is_garrisoned())) + self.siege.crew.len() as f32;
        let mut f = Forces { ally_power: ally_power + self.escort_power(obs), ..Forces::default() };
        for u in obs.my_units.iter().filter(|u| !u.is_garrisoned() && !self.is_detached(u.id)) {
            let p = match u.kind {
                UnitKind::Infantry => 1.0,
                UnitKind::Tank => scaled_power(u),
                _ => continue,
            };
            if self.is_attacker(u.id) {
                f.wave_power += p;
                f.wave.push(u);
            } else {
                f.reserve_ids.push(u.id);
                f.reserve_power += p;
            }
        }
        f
    }

    /// What goes along with a wave of a lone flyer without being part of it: its Helicopters, and the soldiers
    /// in houses, who come out at the launch. `enemy_army_prior` counts them, so our side has to as well.
    fn escort_power(&self, obs: &BotObservation<'_>) -> f32 {
        if self.playbook != Playbook::Airstrike || has_team(obs) {
            return 0.0;
        }
        let home = self.home(obs);
        power_sum(obs.my_units.iter().filter(|u| {
            u.kind.is_air() || (u.is_garrisoned() && !self.is_detached(u.id) && within(*u, home, 50.0))
        }))
    }

    /// What we have seen of the enemy, plus a margin that grows with every rout.
    fn seen_need(&self, obs: &BotObservation<'_>) -> f32 {
        self.enemy_power_est(obs.tick) * (1.15 + 0.1 * (self.retreats.min(2) as f32)) + 2.0
    }

    /// From here on an even fight is better than running out of time.
    fn parity_tick(&self, obs: &BotObservation<'_>) -> u32 {
        if has_team(obs) { (self.params.team_parity_sec * 20.0) as u32 } else { 15600 }
    }

    /// Team power a wave needs before it may leave.
    fn launch_need(&self, obs: &BotObservation<'_>) -> f32 {
        let prior = self.enemy_army_prior(obs);
        // Attacking a defended base at parity loses badly, so early on demand a real edge over the
        // symmetric-economy prior. It fades while we wait: it can delay a wave but never lock it.
        let waited = obs.tick.saturating_sub(self.wave_state_tick);
        let mut prior_need =
            prior * (self.params.prior_margin - 0.3 * (waited as f32 / 3600.0).min(1.0));
        // Late game the prior overstates a broken enemy (it ignores lost buildings and income):
        // bound it by sightings. An army merely unseen is not broken; accept parity near the end.
        let parity = self.parity_tick(obs);
        if obs.tick > parity.min(9600) {
            let floor = prior * if obs.tick > parity { 0.9 } else { 1.2 };
            prior_need = prior_need.min((self.enemy_power_est(obs.tick) * 1.6 + 8.0).max(floor));
        }
        let base_need = if has_complete(obs, BuildingKind::Factory) { LAUNCH_POWER } else { 12.0 };
        let team_scale = if has_team(obs) { self.params.team_power_scale } else { 1.0 };
        self.seen_need(obs).max(base_need * team_scale).max(prior_need)
    }

    /// Calls the wave home when it is outgunned where it stands, or whittled down.
    fn break_off(&mut self, obs: &BotObservation<'_>, f: &Forces<'_>, need: f32) -> bool {
        let Some(center) = centroid(f.wave.iter().copied()) else { return false };
        let far_from_home = d2(center, self.home(obs)) > 45.0 * 45.0;
        let local_enemy = self.enemy_power_near(obs.tick, center, 45.0);
        let local_mine: f32 = friends(obs)
            .filter(|u| !u.is_garrisoned() && within(u, center, 42.0))
            .map(scaled_power)
            .sum();
        // Walking away hands over the wreck field and takes free hits, so only a clear
        // disadvantage justifies it; hold a little longer over salvage or close to home.
        let piles = obs.visible_scrap.iter().filter(|s| within(s, center, 20.0));
        let last_call = obs.tick >= LAST_CALL;
        let mut tolerance = self.params.retreat_ratio + if last_call { 0.5 } else { 0.0 };
        if piles.map(|s| s.credit_value as f32).sum::<f32>() >= 300.0 {
            tolerance += 0.1;
        }
        if !far_from_home {
            tolerance += 0.1;
        }
        let outgunned = local_enemy > local_mine * tolerance + 1.0;
        let remaining = f.wave_power + f.reserve_power * 0.5 + f.ally_power;
        // `need` carries launch margins: trading evenly with the enemy army is no reason to leave.
        // Nor is it one while the wave is winning where it stands.
        let pressed = !has_team(obs) || local_enemy > local_mine * 0.6;
        let depleted = !last_call && pressed && remaining < need * self.params.give_up && remaining < self.enemy_army_prior(obs) * 0.9;
        if !outgunned && !depleted {
            return false;
        }
        for id in std::mem::take(&mut self.committed_attackers) {
            self.last_order_tick.remove(&id);
        }
        self.wave_call = if outgunned {
            let reason = WaveReason::OutgunnedAtFront;
            WaveCall { reason, ours: local_mine, against: Some(local_enemy) }
        } else {
            WaveCall { reason: WaveReason::WaveDepleted, ours: remaining, against: Some(need * self.params.give_up) }
        };
        let routed = outgunned && far_from_home;
        self.retreat_until = obs.tick + if routed { 400 } else { 200 };
        self.retreats = self.retreats.saturating_add(routed as u32);
        self.wave_state_tick = obs.tick;
        true
    }

    /// Whether our side's army is `times` as strong as the rival's should be, and as what we have seen of it.
    fn leads_by(&self, obs: &BotObservation<'_>, times: f32) -> bool {
        let ours = power_sum(friends(obs).filter(|u| u.kind != UnitKind::Engineer));
        ours >= self.enemy_army_prior(obs).max(self.enemy_power_est(obs.tick)) * times
    }

    /// Whether the army still waits for the rival's wave to break on our spotted gun line. A teammate
    /// who has left is not left alone.
    pub fn lies_in_wait(&self, obs: &BotObservation<'_>) -> bool {
        // The other plans are already at the enemy's door.
        if self.playbook != Playbook::Gunline {
            return false;
        }
        let hold = if has_team(obs) { self.params.team_hold_sec } else { self.params.hold_sec };
        let lead = self.enemy_killed_value - self.my_lost_value - self.ally_lost_value;
        // Once both sides have an army, a lead counts by its share of ours: waiting lets a beaten rival rebuild.
        let ahead = obs.tick >= PRESS_FROM && lead > 0.0 && self.leads_by(obs, PRESS_LEAD);
        // A broken rush leaves the rival with little: that is the moment to strike.
        !self.rush.broken && (obs.tick as f32) < hold * 20.0 && lead < self.params.strike_edge && !ahead
            && obs.tick < LAST_CALL && !ally_attacks(obs, 240)
    }

    /// Whether the reserve leaves now, as a new wave or to reinforce the active one.
    fn should_launch(&self, obs: &BotObservation<'_>, f: &Forces<'_>, need: f32) -> bool {
        let total = f.reserve_power + f.wave_power + f.ally_power;
        if f.wave_power > 0.0 {
            // Reinforce an active wave only in meaningful packets (no lone-unit trickle).
            return total >= need * 0.8 && f.reserve_power >= 9.0;
        }
        // Their rush died at our door: go with the first Tanks, before they have rebuilt. (On foot alone
        // we were thrown back.) A straggler or two must not hold us up.
        let sides = if has_team(obs) { 2.0 } else { 1.0 };
        let strikes = self.playbook == Playbook::Gunline && self.rush.broken && obs.tick < STRIKE_BACK;
        if strikes
            && of_kind(&obs.my_units, UnitKind::Tank).count() >= 2
            && self.enemy_power_near(obs.tick, self.home(obs), 60.0) <= 2.0 * sides
            && total >= self.seen_need(obs).max(self.enemy_army_prior(obs) * 1.2).max(12.0 * sides)
        {
            return true;
        }
        // Never launch a new wave while our own base is still being raided: defend first.
        if base_raided(obs) || !has_complete(obs, BuildingKind::Factory) {
            return false;
        }
        if self.lies_in_wait(obs) {
            return false;
        }
        let tanks = of_kind(&obs.my_units, UnitKind::Tank).filter(|u| !self.is_attacker(u.id)).count();
        // Tanks each player brings along at least.
        let launch_tanks = if has_team(obs) { 5 } else { 6 };
        let near_cap = (obs.economy.unit_count as usize) * 4 >= (obs.economy.unit_cap as usize) * 3;
        let waited = obs.tick.saturating_sub(self.wave_state_tick);
        let press_margin = if has_team(obs) { self.params.press_margin } else { 1.3 };
        (tanks >= launch_tanks && total >= need)
            || (obs.tick >= LAST_CALL
                && tanks >= 3
                && total >= self.enemy_power_est(obs.tick).max(self.enemy_army_prior(obs) * 0.85))
            // Half an army loses alone: follow a teammate who has left, unless what we have seen is far stronger.
            // The teammate weighed both armies already, and a second opinion split them by minutes.
            || (ally_attacks(obs, 240)
                && tanks >= 2
                // Otherwise `break_off` would call the wave back at once.
                && (total >= need * self.params.give_up || total >= self.enemy_army_prior(obs) * 0.9)
                && total >= self.enemy_power_est(obs.tick) * FOLLOW_ODDS)
            || (near_cap && total >= (self.enemy_power_est(obs.tick) * 1.1 + 3.0).max(need * 0.8))
            || (waited >= 2400
                && obs.tick > 14400
                && tanks + 1 >= launch_tanks
                && total >= need * 0.85)
            // Clearly ahead on trades: press before the rival rebuilds. (The lone flyer kills Engineers and
            // soldiers early, which says little about their Tanks.)
            || (tanks >= if self.playbook == Playbook::Airstrike && !has_team(obs) { 6 } else { 3 }
                && self.enemy_killed_value > self.my_lost_value + self.ally_lost_value + 6.0
                && total >= 15.0
                && total >= self.seen_need(obs).max(self.enemy_army_prior(obs) * press_margin))
    }
}

/// Tells teammates where our wave is going (and that it is going at all).
pub fn ping_wave(obs: &BotObservation<'_>, mem: &TacticalMemory, out: &mut Vec<PlayerCommand>) {
    let fresh = obs.team_pings.iter().any(|p| p.player_id == obs.player_id && p.age_ticks < 200);
    if !has_team(obs) || (mem.committed_attackers.len() < 3 && mem.siege.crew.len() < 6) || fresh {
        return;
    }
    let (x, z) = pick_ground_combat_target(obs, mem, true, true);
    out.push(PlayerCommand::MapPing { player_id: obs.player_id, kind: MapPingKind::Attack, x, z });
}
