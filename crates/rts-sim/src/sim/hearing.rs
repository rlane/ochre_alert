//! Units hear gunfire from further away than they can see, through anything.

use super::World;
use crate::types::{Noise, UnitKind, NOISE_DURATION_TICKS, UNIT_FLAG_ALIVE, UNIT_FLAG_DOCKED};

impl World {
    pub(super) fn forget_old_noises(&mut self) {
        let now = self.tick;
        self.noises
            .retain(|noise| now.saturating_sub(noise.tick) < NOISE_DURATION_TICKS);
    }

    /// Finds out which teams hear the shots of this tick. A team listens with all its units on the
    /// ground, and pays no attention to shooters that it can see.
    pub(super) fn hear_gunfire(&mut self) {
        let gunfire = std::mem::take(&mut self.fx.gunfire);
        if gunfire.is_empty() {
            return;
        }
        let u = &self.units;
        let listeners: Vec<(u8, f32, f32)> = (0..u.len())
            .filter(|&i| {
                (u.flags[i] & (UNIT_FLAG_ALIVE | UNIT_FLAG_DOCKED)) == UNIT_FLAG_ALIVE
                    && u.kind[i] != UnitKind::Helicopter as u8
                    && u.team[i] < 32
            })
            .map(|i| (u.team[i], u.pos_x[i], u.pos_z[i]))
            .collect();
        let listening: u32 = listeners.iter().fold(0, |mask, l| mask | 1 << l.0);

        for (i, kind) in gunfire {
            let (shooter_id, team) = (self.units.ids[i], self.units.team[i]);
            let (x, z) = (self.units.pos_x[i], self.units.pos_z[i]);
            let range = self.vars.weapons.noise_of(kind);
            let others = listening & !1_u32.checked_shl(u32::from(team)).unwrap_or(0);
            let mut heard_by = 0_u32;
            for &(listener, lx, lz) in &listeners {
                if heard_by == others {
                    break;
                }
                if (lx - x).powi(2) + (lz - z).powi(2) <= range * range {
                    heard_by |= others & 1 << listener;
                }
            }
            for viewer in 0..32 {
                if heard_by & 1 << viewer != 0 && self.is_unit_visible_to_team(i, viewer) {
                    heard_by &= !(1 << viewer);
                }
            }

            let noise = Noise {
                shooter_id,
                kind,
                x,
                z,
                tick: self.tick,
                heard_by,
            };
            let is_same = |n: &Noise| n.shooter_id == shooter_id && n.kind == kind;
            // Firing again is no second noise.
            match self.noises.iter().position(is_same) {
                Some(at) if heard_by == 0 => {
                    self.noises.remove(at);
                }
                Some(at) => self.noises[at] = noise,
                None if heard_by == 0 => {}
                None => self.noises.push(noise),
            }
        }
    }

    /// What `team` has heard of its enemies within the last [`NOISE_DURATION_TICKS`].
    pub fn noises_heard_by(&self, team: u8) -> impl Iterator<Item = &Noise> {
        self.noises.iter().filter(move |n| n.is_heard_by(team))
    }
}
