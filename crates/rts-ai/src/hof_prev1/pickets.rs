//! Forward pickets. Cannons reach 48 tiles but Tanks see 30, so an army waiting at home is shelled
//! out of the fog by anyone who brings a spotter. Two hidden Infantry ahead of the Tank line see
//! the attackers first and let our cannons open fire at full range.
//!
//! Unless a duel is fought over the midfield, four more soldiers (eight in teams) hide at the midline as outposts: they warn us early, and a few cheap units
//! standing there all game hold the forward ground while the Tanks wait at home.

use rts_sim::types::{PlayerCommand, TerrainCell, UnitKind};

use super::geom::*;
use super::memory::TacticalMemory;
use super::orders::{fortify, move_to};
use crate::observe::BotObservation;

/// Sideways distance of each picket from the line between the two bases.
const SPREAD: f32 = 13.0;
/// Pause before a lost picket is replaced.
const REPLACE_TICKS: u32 = 300;
/// Pause before a lost outpost is replaced: the post may be under watch.
const OUTPOST_TICKS: u32 = 900;
/// Slots below this number are pickets, the others outposts.
const PICKETS: usize = 2;
/// Pickets and outposts together, in teams and for a lone player, whose army itself creeps forward.
const SOLO_SLOTS: usize = 6;
pub const SLOTS: usize = 10;
/// How far along the line between the bases the outposts stand.
const OUTPOST_AT: f32 = 0.53;
/// How far from its post an outpost looks for a hiding place.
const COVER_R: i32 = 18;

#[derive(Debug, Clone, Copy, Default, serde::Serialize, serde::Deserialize)]
pub struct Picket {
    pub unit: Option<u32>,
    pub lost_at: u32,
    /// Walking orders given; after a few the post counts as unreachable.
    pub tries: u8,
    /// Told to hold its fire.
    pub silent: bool,
    /// Hiding place of an outpost, once chosen.
    pub cover: Option<(f32, f32)>,
}

/// Nearest forest or field to hide in that is no closer to `home` than to `foe`, else `at`.
fn hiding_place(obs: &BotObservation<'_>, home: (f32, f32), foe: (f32, f32), at: (f32, f32)) -> (f32, f32) {
    let spots = (-COVER_R..=COVER_R).step_by(2).flat_map(|x| (-COVER_R..=COVER_R).step_by(2).map(move |z| (x, z)));
    let spots = spots.filter_map(|(x, z)| {
        let p = clamp_map(obs, (at.0 + x as f32, at.1 + z as f32), 6.0);
        let penalty = match obs.terrain.cell_at_world(p.0, p.1) {
            TerrainCell::Forest => 0.0,
            TerrainCell::Crops => 12.0,
            _ => return None,
        };
        (d2(p, home) >= d2(p, foe) && obs.is_fair_passable(UnitKind::Infantry, p.0, p.1))
            .then(|| (dist(p, at) + penalty, p))
    });
    best(spots, |s| s.0).map_or_else(|| passable(obs, UnitKind::Infantry, at, 8), |s| s.1)
}

/// Outposts in the way of an army at the midfield only die there: they join the gun line instead.
fn release_outposts(obs: &BotObservation<'_>, mem: &mut TacticalMemory, out: &mut Vec<PlayerCommand>) {
    let outposts = &mut mem.pickets[PICKETS..];
    let unit_ids: Vec<u32> = outposts.iter().filter(|p| p.silent).filter_map(|p| p.unit).collect();
    outposts.fill(Picket::default());
    if !unit_ids.is_empty() {
        out.push(PlayerCommand::HoldFire { player_id: obs.player_id, unit_ids, enable: Some(false) });
    }
}

pub fn micro_pickets(obs: &BotObservation<'_>, mem: &mut TacticalMemory, out: &mut Vec<PlayerCommand>) {
    let has_tank = obs.my_units.iter().any(|u| u.kind == UnitKind::Tank);
    // Before the first Tank a single lookout halfway warns of a rush.
    let early = !has_tank;
    let foot = of_kind(&obs.my_units, UnitKind::Infantry).count();
    if obs.team_count != 2 || (early && foot < 5) || obs.my_buildings.is_empty() {
        mem.pickets = Default::default();
        return;
    }
    let home = mem.home(obs);
    let foe = mirrored_home(obs, home);
    let d = dist(home, foe).max(1.0);
    let (ux, uz) = ((foe.0 - home.0) / d, (foe.1 - home.1) / d);
    let stage = mem.staging_point(obs);
    let lead = if early { d * 0.4 } else { mem.params.picket_lead.min(d * 0.45) };
    // Teammates have nearly the same midline: their outposts take turns along it.
    let second = obs.ally_units.iter().any(|u| u.owner < obs.player_id);
    let (inner, gap) = if has_team(obs) { (if second { 40.0 } else { 18.0 }, 44.0) } else { (18.0, 26.0) };

    if mem.contested {
        release_outposts(obs, mem, out);
    }
    let slots = if early { 1 } else if mem.contested { PICKETS } else if has_team(obs) { SLOTS } else { SOLO_SLOTS };
    for slot in 0..slots {
        let side = if early { 0.0 } else if slot == 0 { SPREAD } else { -SPREAD };
        let outpost = slot >= PICKETS;
        let post = if outpost {
            // The second four stand between and beyond the first four.
            let outer = inner + gap * [0.0, 1.0, 0.5, 1.5][(slot - PICKETS) / 2];
            let (side, ahead) = (if slot % 2 == 0 { outer } else { -outer }, d * OUTPOST_AT);
            let at = (home.0 + ux * ahead - uz * side, home.1 + uz * ahead + ux * side);
            *mem.pickets[slot].cover.get_or_insert_with(|| hiding_place(obs, home, foe, clamp_map(obs, at, 6.0)))
        } else {
            let at = (stage.0 + ux * lead - uz * side, stage.1 + uz * lead + ux * side);
            // Hidden lookouts outlive those who dig in on open ground. The post moves with the line.
            let cover = &mut mem.pickets[slot].cover;
            *cover = cover.filter(|c| within(*c, at, COVER_R as f32 * 1.5 + 4.0));
            *cover.get_or_insert_with(|| hiding_place(obs, at, at, clamp_map(obs, at, 6.0)))
        };
        let hidden = outpost
            || matches!(obs.terrain.cell_at_world(post.0, post.1), TerrainCell::Forest | TerrainCell::Crops);
        let alive = |id: u32| obs.my_units.iter().any(|u| u.id == id);
        if mem.pickets[slot].unit.is_some_and(|id| !alive(id)) {
            mem.pickets[slot] = Picket { unit: None, lost_at: obs.tick, ..Picket::default() };
        }
        if mem.pickets[slot].unit.is_none() {
            let lost_at = mem.pickets[slot].lost_at;
            let pause = if outpost { OUTPOST_TICKS } else { REPLACE_TICKS };
            if lost_at > 0 && obs.tick.saturating_sub(lost_at) < pause {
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
        // A hidden lookout that fires gives itself away.
        if hidden && off < 6.0 * 6.0 && !mem.pickets[slot].silent {
            mem.pickets[slot].silent = true;
            let (player_id, unit_ids) = (obs.player_id, vec![u.id]);
            out.push(PlayerCommand::HoldFire { player_id, unit_ids, enable: Some(true) });
        }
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
