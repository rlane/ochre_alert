//! Capturing oil derricks.

use super::Crews;
use crate::sim::World;
use crate::types::{
    BuildingKind, CreditPopupEvent, TacticalAlertEvent, ALERT_KIND_DERRICK_CAPTURED,
    BLDG_FLAG_ALIVE, BLDG_FLAG_CAPTURING, CREDIT_SOURCE_DERRICK_BOUNTY, MAX_PLAYERS, MAX_TEAMS,
    NEUTRAL_ID, OIL_DERRICK_CAPTURE_BOUNTY, OIL_DERRICK_CAPTURE_DECAY_PER_SEC,
    OIL_DERRICK_CAPTURE_HOLD_TICKS, OIL_DERRICK_CAPTURE_SEC,
};

/// The engineers capturing one derrick, by team.
#[derive(Clone, Default)]
pub(super) struct DerrickCrew {
    engineers: [u8; MAX_TEAMS],
    last_owner: [u8; MAX_TEAMS],
    /// Bit mask of the players who contribute.
    owners: [u32; MAX_TEAMS],
}

impl DerrickCrew {
    pub(super) fn add(&mut self, team: u8, owner: u8) {
        let t = team as usize;
        if t >= MAX_TEAMS {
            return;
        }
        self.engineers[t] = self.engineers[t].saturating_add(1);
        self.last_owner[t] = owner;
        if (owner as usize) < MAX_PLAYERS {
            self.owners[t] |= 1u32 << owner;
        }
    }

    /// The team with the most engineers, how many it has, and how many the runner-up has.
    fn strongest(&self, holder: u8) -> (u8, u8, u8) {
        let mut best_team = NEUTRAL_ID;
        let mut best = 0u8;
        let mut second = 0u8;
        for (t, &count) in self.engineers.iter().enumerate() {
            if count == 0 || (t as u8) == holder {
                continue;
            }
            if count > best {
                second = best;
                best = count;
                best_team = t as u8;
            } else if count > second {
                second = count;
            }
        }
        (best_team, best, second)
    }
}

impl World {
    /// Progress goes to the team with the most engineers. It holds while contested and for a while
    /// after everyone has left, then decays.
    pub(super) fn step_derrick_capture(&mut self, crews: &Crews, dt: f32) {
        let mut any_captured = false;
        let nobody = DerrickCrew::default();
        for bi in 0..self.buildings.len() {
            if (self.buildings.flags[bi] & BLDG_FLAG_ALIVE) == 0
                || self.buildings.kind[bi] != BuildingKind::OilDerrick as u8
            {
                continue;
            }
            let crew = crews.derricks.get(bi).unwrap_or(&nobody);
            let (team, engineers, rivals) = crew.strongest(self.buildings.team[bi]);

            if engineers > rivals {
                let delta = ((engineers - rivals) as f32 * dt) / OIL_DERRICK_CAPTURE_SEC;
                self.advance_capture(bi, team, delta);
                if self.buildings.capture_team[bi] == team
                    && self.buildings.capture_progress[bi] >= 1.0 - 1e-6
                {
                    self.finish_capture(bi, team, crew);
                    any_captured = true;
                }
            } else if engineers > 0 {
                self.buildings.capture_hold_ticks[bi] = OIL_DERRICK_CAPTURE_HOLD_TICKS;
            } else {
                self.decay_capture(bi, dt);
            }

            if self.buildings.capture_team[bi] != NEUTRAL_ID
                && self.buildings.capture_progress[bi] > 0.0
            {
                self.buildings.flags[bi] |= BLDG_FLAG_CAPTURING;
            } else {
                self.buildings.flags[bi] &= !BLDG_FLAG_CAPTURING;
            }
        }

        if any_captured {
            self.refresh_team_derrick_incomes();
        }
    }

    fn advance_capture(&mut self, bi: usize, team: u8, delta: f32) {
        let capturing_team = self.buildings.capture_team[bi];
        let progress = self.buildings.capture_progress[bi];
        if capturing_team != NEUTRAL_ID && capturing_team != team && progress > 0.0 {
            // Another team's progress has to be undone first.
            let left = progress - delta;
            if left <= 0.0 {
                self.buildings.capture_team[bi] = team;
                self.buildings.capture_progress[bi] = (-left).min(1.0);
            } else {
                self.buildings.capture_progress[bi] = left;
            }
        } else {
            self.buildings.capture_team[bi] = team;
            self.buildings.capture_progress[bi] = (progress + delta).min(1.0);
        }
        self.buildings.capture_hold_ticks[bi] = OIL_DERRICK_CAPTURE_HOLD_TICKS;
    }

    fn decay_capture(&mut self, bi: usize, dt: f32) {
        if self.buildings.capture_progress[bi] <= 0.0 {
            self.buildings.capture_team[bi] = NEUTRAL_ID;
        } else if self.buildings.capture_hold_ticks[bi] > 0 {
            self.buildings.capture_hold_ticks[bi] -= 1;
        } else {
            let decayed = (self.buildings.capture_progress[bi]
                - OIL_DERRICK_CAPTURE_DECAY_PER_SEC * dt)
                .max(0.0);
            self.buildings.capture_progress[bi] = decayed;
            if decayed <= 0.0 {
                self.buildings.capture_team[bi] = NEUTRAL_ID;
            }
        }
    }

    /// Hands the derrick over, pays the bounty and alerts both teams.
    fn finish_capture(&mut self, bi: usize, team: u8, crew: &DerrickCrew) {
        let prev_team = self.buildings.team[bi];
        let last_owner = crew.last_owner[team as usize];
        self.buildings.team[bi] = team;
        self.buildings.owner[bi] = last_owner;
        self.buildings.capture_team[bi] = NEUTRAL_ID;
        self.buildings.capture_progress[bi] = 0.0;
        self.buildings.capture_hold_ticks[bi] = 0;
        self.counters.derricks_captured = self.counters.derricks_captured.saturating_add(1);

        // The contributing players share the bounty equally.
        let mask = crew.owners[team as usize];
        if mask == 0 {
            self.pay_derrick_bounty(bi, last_owner, OIL_DERRICK_CAPTURE_BOUNTY);
        } else {
            let share = OIL_DERRICK_CAPTURE_BOUNTY / (mask.count_ones() as f32);
            for pid in (0..MAX_PLAYERS as u8).filter(|pid| (mask & (1u32 << pid)) != 0) {
                self.pay_derrick_bounty(bi, pid, share);
            }
        }

        self.alert_derrick_captured(bi, team);
        if prev_team != NEUTRAL_ID && prev_team != team {
            self.alert_derrick_captured(bi, prev_team);
        }
    }

    fn pay_derrick_bounty(&mut self, bi: usize, player_id: u8, amount: f32) {
        if let Some(ps) = self.players.get_mut(player_id as usize) {
            ps.credits += amount;
        }
        self.fx.credit_popups.push(CreditPopupEvent {
            pos: [
                self.buildings.pos_x[bi],
                self.buildings.pos_y[bi] + 2.5,
                self.buildings.pos_z[bi],
            ],
            amount,
            player_id,
            team: self.buildings.team[bi],
            source: CREDIT_SOURCE_DERRICK_BOUNTY,
        });
    }

    fn alert_derrick_captured(&mut self, bi: usize, team: u8) {
        self.fx.alerts.push(TacticalAlertEvent {
            pos: [
                self.buildings.pos_x[bi],
                self.buildings.pos_y[bi],
                self.buildings.pos_z[bi],
            ],
            alert_kind: ALERT_KIND_DERRICK_CAPTURED,
            team,
            player_id: NEUTRAL_ID,
        });
    }
}
