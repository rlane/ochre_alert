//! Stealth spotters: `HoldFire` Infantry spread well ahead of the holding line, preferably in
//! cover, so that the cannons behind them get to use their whole range.

use rts_sim::types::{TerrainCell, UnitKind};

use crate::apm::CommandPriority;
use crate::observe::{BotObservation, ObservedUnit};

use super::army::Army;
use super::intel::Intel;
use super::orders::{dist, Orders};

/// Sideways offsets of the picket posts from the holding line's axis.
const POSTS: [f32; 4] = [-7.0, 7.0, -22.0, 22.0];
/// How far ahead of the holding line the pickets wait.
const AHEAD: f32 = 22.0;
/// Infantry left with the Tanks as the close screen.
const CLOSE_SCREEN: usize = 3;
/// A picket with an enemy this close stops hiding and rejoins the fight.
const DISCOVERED: f32 = 17.0;

/// Nearest forest or crop tile within a few tiles, else the point itself.
pub(super) fn cover_near(obs: &BotObservation<'_>, x: f32, z: f32) -> (f32, f32) {
    let covered = |x: f32, z: f32| {
        matches!(
            obs.terrain.cell_at_world(x, z),
            TerrainCell::Forest | TerrainCell::Crops
        )
    };
    for r in 0..8_i32 {
        for dz in -r..=r {
            for dx in -r..=r {
                let (tx, tz) = (x + dx as f32, z + dz as f32);
                if (dx.abs() == r || dz.abs() == r) && tx > 3.0 && tz > 3.0 && covered(tx, tz) {
                    return (tx, tz);
                }
            }
        }
    }
    (x, z)
}

/// World position of one post ahead of the holding line.
fn post(obs: &BotObservation<'_>, intel: &Intel, line: (f32, f32), side: f32) -> (f32, f32) {
    let (hx, hz) = intel.home();
    let (ex, ez) = intel.enemy_anchor(obs);
    let len = dist(hx, hz, ex, ez).max(1.0);
    let (dx, dz) = ((ex - hx) / len, (ez - hz) / len);
    let x = (line.0 + dx * AHEAD - dz * side).clamp(5.0, obs.map_width as f32 - 5.0);
    let z = (line.1 + dz * AHEAD + dx * side).clamp(5.0, obs.map_height as f32 - 5.0);
    let (x, z) = cover_near(obs, x, z);
    obs.find_nearest_fair_passable(UnitKind::Infantry, x, z, 8)
}

impl Army {
    /// Mans the posts from the reserve and returns everyone who is not on picket duty.
    pub(super) fn pickets<'a>(
        &mut self,
        obs: &BotObservation<'_>,
        intel: &Intel,
        orders: &mut Orders,
        reserve: Vec<&'a ObservedUnit>,
        line: (f32, f32),
        active: bool,
    ) -> Vec<&'a ObservedUnit> {
        let exposed = |u: &ObservedUnit| {
            obs.enemy_units
                .iter()
                .any(|e| e.kind != UnitKind::Engineer && dist(e.x, e.z, u.x, u.z) < DISCOVERED)
        };
        let foot = reserve.iter().filter(|u| u.kind == UnitKind::Infantry).count();
        let wanted = if active {
            foot.saturating_sub(CLOSE_SCREEN).min(POSTS.len())
        } else {
            0
        };
        self.picket
            .retain(|id| reserve.iter().any(|u| u.id == *id && !exposed(u)));
        while self.picket.len() > wanted {
            self.picket.pop();
        }
        for u in &reserve {
            if self.picket.len() >= wanted {
                break;
            }
            if u.kind == UnitKind::Infantry
                && !u.is_fortified()
                && !u.is_garrisoned()
                && !self.picket.contains(&u.id)
                && !exposed(u)
            {
                self.picket.push(u.id);
            }
        }
        for (slot, id) in self.picket.iter().enumerate() {
            if let Some(u) = reserve.iter().find(|u| u.id == *id) {
                let (x, z) = post(obs, intel, line, POSTS[slot % POSTS.len()]);
                if dist(u.x, u.z, x, z) > 5.0 {
                    orders.move_to(obs, CommandPriority::ArmyMovement, &[*u], x, z);
                }
            }
        }
        // Pickets hide; anyone who has left a post shoots again.
        let (quiet, loud): (Vec<&ObservedUnit>, Vec<&ObservedUnit>) = obs
            .my_units
            .iter()
            .filter(|u| u.kind == UnitKind::Infantry)
            .filter(|u| u.is_hold_fire() != self.picket.contains(&u.id))
            .partition(|u| !u.is_hold_fire());
        orders.hold_fire(obs, &quiet, true);
        orders.hold_fire(obs, &loud, false);
        reserve
            .into_iter()
            .filter(|u| !self.picket.contains(&u.id))
            .collect()
    }
}
