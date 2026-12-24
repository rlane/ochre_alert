//! When the army leaves home, gets reinforced, and breaks off.

use rts_sim::types::{BuildingKind, MapPingKind, PlayerCommand, UnitKind};

use super::geom::*;
use super::memory::TacticalMemory;
use super::targets::pick_ground_combat_target;
use crate::observe::{BotObservation, ObservedUnit};

/// Tanks and Helicopters lose fighting power with their health.
fn scaled_power(u: &ObservedUnit) -> f32 {
    unit_power(u.kind) * (0.4 + 0.6 * (u.hp / u.max_hp.max(1.0)).clamp(0.0, 1.0))
}

/// A teammate pinged an attack less than `max_age` ticks ago.
pub fn ally_attacks(obs: &BotObservation<'_>, max_age: u32) -> bool {
    obs.team_pings
        .iter()
        .any(|p| p.player_id != obs.player_id && p.kind == MapPingKind::Attack && p.age_ticks < max_age)
}

impl TacticalMemory {
    /// Commits the reserve only with a power advantage, never trickles units into a superior
    /// position, and pulls a losing wave back home.
    pub fn update_wave(&mut self, obs: &BotObservation<'_>) {
        self.committed_attackers.retain(|id| obs.my_units.iter().any(|u| u.id == *id));

        let mut reserve_ids: Vec<u32> = Vec::new();
        let mut reserve_power = 0.0_f32;
        let mut committed_power = 0.0_f32;
        let mut wave: Vec<&ObservedUnit> = Vec::new();
        for u in obs.my_units.iter().filter(|u| !u.is_garrisoned() && !self.is_detached(u.id)) {
            let p = match u.kind {
                UnitKind::Infantry => 1.0,
                UnitKind::Tank => scaled_power(u),
                UnitKind::Helicopter if u.rocket_count > 0 => scaled_power(u),
                _ => continue,
            };
            if self.is_attacker(u.id) {
                committed_power += p;
                wave.push(u);
            } else {
                reserve_ids.push(u.id);
                reserve_power += p;
            }
        }

        let team = has_team(obs);
        let has_t2 = has_complete(obs, BuildingKind::Factory) || has_complete(obs, BuildingKind::Helipad);
        let near_cap = (obs.economy.unit_count as usize) * 4 >= (obs.economy.unit_cap as usize) * 3;
        let enemy_power = self.enemy_power_est(obs.tick);
        let prior = self.enemy_army_prior(obs);
        let margin = 1.15 + 0.1 * (self.retreats.min(2) as f32);
        // Attacking a defended base at parity loses badly, so early on demand a real edge over the
        // symmetric-economy prior. It fades while we wait: it can delay a wave but never lock it.
        let waited = obs.tick.saturating_sub(self.wave_state_tick);
        let mut prior_need =
            prior * (self.params.prior_margin - 0.3 * (waited as f32 / 3600.0).min(1.0));
        // Late game the prior overstates a broken enemy (it ignores lost buildings and income):
        // bound it by sightings. An army merely unseen is not broken, until time runs short.
        if obs.tick > 9600 {
            let floor = if obs.tick > 15600 { 0.0 } else { prior * 0.9 };
            prior_need = prior_need.min((enemy_power * 1.6 + 8.0).max(floor));
        }
        // Teams launch together: sightings cover both rivals, so weigh them against both armies.
        let ally_power = power_sum(obs.ally_units.iter().filter(|u| !u.is_garrisoned()));
        let base_need = if has_t2 { self.params.launch_power } else { 12.0 };
        let base_need = if team { base_need * self.params.team_power_scale } else { base_need };
        let need = (enemy_power * margin + 2.0).max(base_need).max(prior_need);

        // Retreat when the wave is outgunned where it stands, or whittled down.
        if let Some(center) = centroid(wave.iter().copied()) {
            let far_from_home = d2(center, self.home(obs)) > 45.0 * 45.0;
            let local_enemy = self.enemy_power_near(obs.tick, center, 45.0);
            let local_mine: f32 = friends(obs)
                .filter(|u| !u.is_garrisoned() && within(u, center, 42.0))
                .map(scaled_power)
                .sum();
            // Walking away hands over the wreck field and takes free hits, so only a clear
            // disadvantage justifies it; hold a little longer over salvage or close to home.
            let salvage: f32 = obs
                .visible_scrap
                .iter()
                .filter(|s| within(s, center, 20.0))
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
                let routed = outgunned && far_from_home;
                self.retreat_until = obs.tick + if routed { 400 } else { 200 };
                self.retreats = self.retreats.saturating_add(routed as u32);
                self.wave_state_tick = obs.tick;
                return;
            }
        }

        if obs.tick < self.retreat_until || reserve_ids.is_empty() {
            return;
        }
        // Never launch a new wave while our own base is still being raided: defend first.
        let base_raided =
            enemy_fighters(obs).any(|e| production(&obs.my_buildings).any(|b| within(e, b, 40.0)));
        if base_raided && committed_power <= 0.0 {
            return;
        }

        let total_power = reserve_power + committed_power + ally_power;
        let reserve_tanks =
            of_kind(&obs.my_units, UnitKind::Tank).filter(|u| !self.is_attacker(u.id)).count();
        let launch_tanks = self.params.launch_tanks - team as usize;
        let go = if committed_power > 0.0 {
            // Reinforce an active wave only in meaningful packets (no lone-unit trickle).
            total_power >= need * 0.8 && reserve_power >= 9.0
        } else if !has_t2 {
            false
        } else {
            (reserve_tanks >= launch_tanks && total_power >= need)
                || (ally_attacks(obs, 240) && reserve_tanks >= 2 && total_power >= need * 0.8)
                || (near_cap && total_power >= (enemy_power * 1.1 + 3.0).max(need * 0.8))
                || (waited >= 2400
                    && obs.tick > 14400
                    && reserve_tanks + 1 >= launch_tanks.max(3)
                    && total_power >= need * 0.85)
                // Clearly ahead on trades: press before the rival rebuilds.
                || (reserve_tanks >= 3
                    && self.enemy_killed_value > self.my_lost_value + self.ally_lost_value + 6.0
                    && total_power >= 15.0
                    && total_power >= (enemy_power * margin + 2.0).max(prior))
        };
        if go {
            if committed_power <= 0.0 {
                self.no_garrison_until = obs.tick + 600;
            }
            self.committed_attackers.extend(reserve_ids);
            self.wave_state_tick = obs.tick;
        }
    }
}

/// Tells teammates where our wave is going (and that it is going at all).
pub fn ping_wave(obs: &BotObservation<'_>, mem: &TacticalMemory, out: &mut Vec<PlayerCommand>) {
    let fresh = obs.team_pings.iter().any(|p| p.player_id == obs.player_id && p.age_ticks < 200);
    if !has_team(obs) || mem.committed_attackers.len() < 3 || fresh {
        return;
    }
    let (x, z) = pick_ground_combat_target(obs, mem, true, true);
    out.push(PlayerCommand::MapPing { player_id: obs.player_id, kind: MapPingKind::Attack, x, z });
}
