//! Forward pickets. Cannons reach 54 tiles but Tanks see 30, so an army waiting at home is shelled
//! out of the fog by anyone who brings a spotter. Two dug-in Infantry ahead of the Tank line see
//! the attackers first and let our cannons open fire at full range.

use rts_sim::types::{PlayerCommand, UnitKind};

use super::rush::mirrored_home;
use super::tactics::{dist_sq, TacticalMemory};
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
    let d = dist_sq(home.0, home.1, foe.0, foe.1).sqrt().max(1.0);
    let (ux, uz) = ((foe.0 - home.0) / d, (foe.1 - home.1) / d);
    let stage = mem.staging_point(obs, 20.0);
    let (w, h) = (obs.map_width as f32, obs.map_height as f32);

    for slot in 0..mem.pickets.len() {
        let side = if slot == 0 { SPREAD } else { -SPREAD };
        let lead = mem.params.picket_lead.min(d * 0.45);
        let (px, pz) = obs.find_nearest_fair_passable(
            UnitKind::Infantry,
            (stage.0 + ux * lead - uz * side).clamp(6.0, w - 6.0),
            (stage.1 + uz * lead + ux * side).clamp(6.0, h - 6.0),
            8,
        );
        if let Some(id) = mem.pickets[slot].unit {
            if !obs.my_units.iter().any(|u| u.id == id) {
                mem.pickets[slot] = Picket { unit: None, lost_at: obs.tick, tries: 0 };
            }
        }
        if mem.pickets[slot].unit.is_none() {
            let lost_at = mem.pickets[slot].lost_at;
            if lost_at > 0 && obs.tick.saturating_sub(lost_at) < REPLACE_TICKS {
                continue;
            }
            mem.pickets[slot].unit = obs
                .my_units
                .iter()
                .filter(|u| u.kind == UnitKind::Infantry && !u.is_garrisoned())
                .filter(|u| !mem.is_attacker(u.id) && !mem.scouts.contains(&Some(u.id)))
                .filter(|u| mem.pickets.iter().all(|p| p.unit != Some(u.id)))
                .min_by(|a, b| {
                    dist_sq(a.x, a.z, px, pz).total_cmp(&dist_sq(b.x, b.z, px, pz))
                })
                .map(|u| u.id);
        }
        let unit = mem.pickets[slot].unit;
        let Some(u) = obs.my_units.iter().find(|u| Some(u.id) == unit) else { continue };
        let since = obs.tick.saturating_sub(mem.last_order_tick.get(&u.id).copied().unwrap_or(0));
        let off = dist_sq(u.x, u.z, px, pz);
        let enemy_close = obs
            .enemy_units
            .iter()
            .any(|e| e.kind != UnitKind::Engineer && dist_sq(e.x, e.z, u.x, u.z) < 22.0 * 22.0);
        if u.is_fortified() || u.is_fortifying() {
            // Dug in: only a post that moved far away (new home) is worth walking to.
            if off < 20.0 * 20.0 || enemy_close || mem.pickets[slot].tries >= 4 {
                continue;
            }
        } else if off < 4.0 * 4.0 || enemy_close || (!u.is_moving() && off < 9.0 * 9.0) || (!u.is_moving() && mem.pickets[slot].tries >= 4)
        {
            if since >= 20 {
                out.push(PlayerCommand::Fortify {
                    player_id: obs.player_id,
                    unit_ids: vec![u.id],
                    enable: Some(true),
                    shift_queue: false,
                });
                mem.last_order_tick.insert(u.id, obs.tick);
            }
            continue;
        }
        if since >= 200 || (!u.is_moving() && since >= 40) {
            out.push(PlayerCommand::Move {
                player_id: obs.player_id,
                unit_ids: vec![u.id],
                x: px,
                z: pz,
                shift_queue: false,
            });
            mem.last_order_tick.insert(u.id, obs.tick);
            mem.pickets[slot].tries = mem.pickets[slot].tries.saturating_add(1);
        }
    }
}
