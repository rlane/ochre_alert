//! Helicopter micro: reload at a Helipad, strike, and scout.

use rts_sim::types::{BuildingKind, PlayerCommand, UnitKind};
use rts_sim::vars::defaults;

use super::geom::*;
use super::memory::TacticalMemory;
use super::orders::{attack, move_to};
use super::targets::pick_exploration_target;
use crate::observe::{BotObservation, ObservedBuilding, ObservedUnit};

/// Rocket range from which Infantry rifles cannot answer.
const STANDOFF: f32 = 18.5;

pub fn micro_helicopters(obs: &BotObservation<'_>, mem: &mut TacticalMemory, out: &mut Vec<PlayerCommand>) {
    let home = mem.home(obs);
    let max_rockets = defaults().helicopter.max_rockets;
    // Any friendly Helipad can reload, including the teammate's.
    let pads = || {
        obs.my_buildings
            .iter()
            .chain(obs.ally_buildings.iter())
            .filter(|b| b.kind == BuildingKind::Helipad && b.is_complete())
    };
    let infantry_near = |p: (f32, f32), r: f32| {
        of_kind(&obs.enemy_units, UnitKind::Infantry).any(|e| within(e, p, r))
    };

    for heli in of_kind(&obs.my_units, UnitKind::Helicopter) {
        let since = mem.since(obs, heli.id);
        let ordered = mem.reloading_helis.contains(&heli.id);
        let needs_reload = ordered
            || heli.rocket_count <= 2
            || heli.is_low_ammo()
            || (heli.rocket_count < max_rockets && heli.hp < heli.max_hp * 0.78);
        // Prefer an unoccupied nearby Helipad.
        let pad = best(pads(), |p| if p.is_reloading_heli() { 900.0 } else { 0.0 } + d2(heli, p));
        if let Some(pad) = pad.filter(|_| needs_reload && heli.rocket_count < max_rockets) {
            // Never interrupt a Helicopter that is reloading above a Helipad.
            let at_pad = pads().any(|p: &ObservedBuilding| d2(heli, p) <= 4.8 * 4.8);
            if !ordered || (!at_pad && !heli.is_busy && since >= 180) {
                mem.reloading_helis.insert(heli.id);
                let order = PlayerCommand::HelipadReload {
                    player_id: obs.player_id,
                    heli_ids: vec![heli.id],
                    helipad_id: pad.id,
                    shift_queue: false,
                };
                mem.issue(obs, out, order);
            }
            continue;
        }
        if (heli.is_busy && since < 40) || since < 20 {
            continue;
        }

        let armed = heli.rocket_count > 0;
        let score = |e: &&ObservedUnit| {
            let weight = match e.kind {
                UnitKind::Helicopter if armed => 0.45,
                UnitKind::Tank => 0.55,
                UnitKind::Engineer => 0.85,
                UnitKind::Infantry => 1.5,
                UnitKind::Helicopter => 99.0,
            };
            dist(heli, e) * weight
        };
        let units =
            obs.enemy_units.iter().filter(|e| e.kind != UnitKind::Infantry || within(e, home, 48.0));
        let building = || best(production(&obs.enemy_buildings), |b| dist(heli, b) + hp_frac(b) * 25.0);
        let house = || {
            let contested = obs.civilian_buildings.iter().filter(|c| {
                heli.rocket_count > 3
                    && c.team != obs.team_id
                    && mem.contested_civ_buildings.contains_key(&c.id)
                    && within(heli, c, 90.0)
            });
            best(contested, |c| dist(heli, c) * 0.6 + hp_frac(c) * 45.0)
        };
        // (target id, position, whether Infantry guard it); then recon when nothing is in view.
        let target = best(units, score)
            .map(|e| (e.id, e.pos(), !e.kind.is_air() && infantry_near(e.pos(), 15.0)))
            .or_else(|| building().map(|b| (b.id, b.pos(), infantry_near(b.pos(), 16.0))))
            .or_else(|| house().map(|c| (c.id, c.pos(), false)));
        let order = match target {
            Some((_, at, true)) if armed => {
                let dir = (home.0 - at.0, home.1 - at.1);
                let p = along(at, dir, dist(home, at).max(1.0), STANDOFF);
                move_to(obs, vec![heli.id], clamp_map(obs, p, 5.0))
            }
            Some((id, _, _)) => attack(obs, vec![heli.id], id),
            None => {
                let phase = mem.scout_phase.wrapping_add(heli.id);
                move_to(obs, vec![heli.id], pick_exploration_target(obs, mem, phase, true))
            }
        };
        mem.issue(obs, out, order);
    }
}
