//! Forward pickets. Cannons reach 54 tiles but Tanks see 30, so an army waiting at home is shelled
//! out of the fog by anyone who brings a spotter. Two dug-in Infantry ahead of the Tank line see
//! the attackers first and let our cannons open fire at full range.

use rts_sim::types::{PlayerCommand, UnitKind};

use super::geom::*;
use super::memory::TacticalMemory;
use super::orders::{fortify, move_to};
use crate::observe::BotObservation;

/// Sideways distance of each picket from the line between the two bases.
const SPREAD: f32 = 13.0;
/// Pause before a lost picket is replaced.
const REPLACE_TICKS: u32 = 300;

#[derive(Debug, Clone, Copy, Default)]
pub struct Picket {
    pub unit: Option<u32>,
    pub lost_at: u32,
    /// Walking orders given; after a few the post counts as unreachable.
    pub tries: u8,
}

pub fn micro_pickets(obs: &BotObservation<'_>, mem: &mut TacticalMemory, out: &mut Vec<PlayerCommand>) {
    let has_tank = obs.my_units.iter().any(|u| u.kind == UnitKind::Tank);
    if obs.team_count != 2 || !has_tank || obs.my_buildings.is_empty() {
        mem.pickets = Default::default();
        return;
    }
    let home = mem.home(obs);
    let foe = mirrored_home(obs, home);
    let d = dist(home, foe).max(1.0);
    let (ux, uz) = ((foe.0 - home.0) / d, (foe.1 - home.1) / d);
    let stage = mem.staging_point(obs);
    let lead = mem.params.picket_lead.min(d * 0.45);

    for slot in 0..mem.pickets.len() {
        let side = if slot == 0 { SPREAD } else { -SPREAD };
        let post = (stage.0 + ux * lead - uz * side, stage.1 + uz * lead + ux * side);
        let post = passable(obs, UnitKind::Infantry, clamp_map(obs, post, 6.0), 8);
        let alive = |id: u32| obs.my_units.iter().any(|u| u.id == id);
        if mem.pickets[slot].unit.is_some_and(|id| !alive(id)) {
            mem.pickets[slot] = Picket { unit: None, lost_at: obs.tick, tries: 0 };
        }
        if mem.pickets[slot].unit.is_none() {
            let lost_at = mem.pickets[slot].lost_at;
            if lost_at > 0 && obs.tick.saturating_sub(lost_at) < REPLACE_TICKS {
                continue;
            }
            let free = of_kind(&obs.my_units, UnitKind::Infantry)
                .filter(|u| !u.is_garrisoned() && !mem.is_attacker(u.id) && !mem.is_detached(u.id));
            mem.pickets[slot].unit = nearest(free, post).map(|u| u.id);
        }
        let Picket { unit, tries, .. } = mem.pickets[slot];
        let Some(u) = obs.my_units.iter().find(|u| Some(u.id) == unit) else { continue };
        let since = mem.since(obs, u.id);
        let off = d2(u, post);
        let enemy_close = enemy_fighters(obs).any(|e| within(e, u, 22.0));
        if u.is_fortified() || u.is_fortifying() {
            // Dug in: only a post that moved far away (new home) is worth walking to.
            if off < 20.0 * 20.0 || enemy_close || tries >= 4 {
                continue;
            }
        } else if off < 4.0 * 4.0
            || enemy_close
            || (!u.is_moving() && (off < 9.0 * 9.0 || tries >= 4))
        {
            if since >= 20 {
                mem.issue(obs, out, fortify(obs, vec![u.id]));
            }
            continue;
        }
        if since >= 200 || (!u.is_moving() && since >= 40) {
            mem.issue(obs, out, move_to(obs, vec![u.id], post));
            mem.pickets[slot].tries = tries.saturating_add(1);
        }
    }
}
