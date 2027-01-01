//! Team games: a pair of dug-in rifles stays at each captured Derrick that lies on our side.

use rts_sim::types::UnitKind;

use crate::observe::{BotObservation, ObservedUnit};

use super::army::Army;
use super::intel::Intel;
use super::orders::{dist, Orders};

/// Rifles left at a Derrick, and the fewest rifles that can spare any.
const PAIR: usize = 2;
const SPARE_FROM: usize = 16;
/// Derricks this close to home are covered by the army itself.
const NEAR_HOME: f32 = 30.0;

impl Army {
    /// Mans our Derricks and returns the units that are free for everything else.
    pub(super) fn guard_derricks<'a>(
        &mut self,
        obs: &BotObservation<'_>,
        intel: &Intel,
        orders: &mut Orders,
        group: Vec<&'a ObservedUnit>,
    ) -> Vec<&'a ObservedUnit> {
        if self.solo {
            return group;
        }
        let (hx, hz) = intel.home();
        // Each teammate looks after the Derricks nearer to its own base.
        let ours: Vec<(u32, f32, f32)> = obs
            .oil_derricks
            .iter()
            .filter(|d| d.team == obs.team_id && dist(d.x, d.z, hx, hz) > NEAR_HOME)
            .filter(|d| {
                let mine = dist(d.x, d.z, hx, hz);
                obs.ally_buildings.iter().all(|b| dist(d.x, d.z, b.x, b.z) >= mine - 6.0)
            })
            .map(|d| (d.id, d.x, d.z))
            .collect();
        self.guards.retain(|unit, post| {
            group.iter().any(|u| u.id == *unit) && ours.iter().any(|d| d.0 == *post)
        });
        let rifle = |u: &&ObservedUnit| u.kind == UnitKind::Infantry && !u.is_garrisoned();
        let rifles = group.iter().copied().filter(rifle).count();
        for &(post, x, z) in &ours {
            let held = self.guards.values().filter(|&&p| p == post).count();
            if held >= PAIR || rifles < SPARE_FROM + self.guards.len() {
                continue;
            }
            let mut near: Vec<&ObservedUnit> = group
                .iter()
                .copied()
                .filter(rifle)
                .filter(|u| !self.guards.contains_key(&u.id))
                .collect();
            near.sort_by(|a, b| dist(a.x, a.z, x, z).total_cmp(&dist(b.x, b.z, x, z)));
            for u in near.into_iter().take(PAIR - held) {
                self.guards.insert(u.id, post);
            }
        }
        let (manned, free): (Vec<&ObservedUnit>, Vec<&ObservedUnit>) =
            group.into_iter().partition(|u| self.guards.contains_key(&u.id));
        let (ex, ez) = intel.enemy_anchor(obs);
        for &(post, x, z) in &ours {
            let pair: Vec<&ObservedUnit> = manned
                .iter()
                .copied()
                .filter(|u| self.guards.get(&u.id) == Some(&post))
                .collect();
            let len = dist(x, z, ex, ez).max(1.0);
            let (gx, gz) = (x + (ex - x) / len * 5.0, z + (ez - z) / len * 5.0);
            let (gx, gz) = obs.find_nearest_fair_passable(UnitKind::Infantry, gx, gz, 8);
            let (away, there): (Vec<&ObservedUnit>, Vec<&ObservedUnit>) =
                pair.into_iter().partition(|u| dist(u.x, u.z, gx, gz) > 6.0);
            if !away.is_empty() {
                orders.march(obs, &away, gx, gz);
            }
            let dig: Vec<&ObservedUnit> = there
                .into_iter()
                .filter(|u| !u.is_fortified() && !u.is_fortifying())
                .collect();
            if !dig.is_empty() {
                orders.fortify(obs, &dig, true);
            }
        }
        free
    }
}
