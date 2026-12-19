//! Early mass-Infantry timing attack (1v1 / 2-team only).
//!
//! Factory-first openings bank 2,200 credits for ~4 minutes behind a 3-5 Infantry screen. We hit
//! that window with one cohesive 11+ Infantry wave that stands still to shoot (moving fire has
//! roughly twice the spread), kills the screen, then razes the Barracks with massed Bazookas.
//! If the wave is outgunned we pull back and play the normal Factory game.

use std::collections::BTreeMap;

use rts_sim::types::{PlayerCommand, UnitKind};
use rts_sim::FowState;

use super::tactics::{dist_sq, unit_power, TacticalMemory};
use crate::observe::{BotObservation, ObservedUnit};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RushPhase {
    #[default]
    Prep,
    Attack,
    Done,
}

/// Infantry needed before the first wave leaves home.
const LAUNCH_INF: usize = 17;
/// Latest launch tick (must land before the first enemy Tank) and the floor size for it.
const LAUNCH_TICK: u32 = 2900;
const LAUNCH_MIN: usize = 13;
/// Minimum reinforcement packet size.
const PACKET_INF: usize = 3;
/// Distance at which Infantry plant their feet and shoot. Rifle spread grows steeply with range:
/// ~57% of rounds hit at 12.5 tiles, nearly all of them at 8.
const HOLD_R: f32 = 8.5;

/// Enemy spawn estimate: 2-team maps are point-symmetric (public map knowledge, not scouting).
pub fn mirrored_home(obs: &BotObservation<'_>, home: (f32, f32)) -> (f32, f32) {
    let (w, h) = (obs.map_width as f32, obs.map_height as f32);
    (
        (w - home.0).clamp(8.0, w - 8.0),
        (h - home.1).clamp(8.0, h - 8.0),
    )
}

/// Advances the rush state machine and (re)assigns `committed_attackers` while it is running.
pub fn update_rush(obs: &BotObservation<'_>, mem: &mut TacticalMemory) {
    if mem.rush == RushPhase::Done {
        return;
    }
    let has_allies = !obs.ally_units.is_empty() || !obs.ally_buildings.is_empty();
    let has_t2 = obs.my_units.iter().any(|u| u.kind == UnitKind::Tank);
    if has_allies || obs.team_count != 2 || has_t2 {
        finish(obs, mem, false);
        return;
    }
    let alive: Vec<u32> = obs.my_units.iter().map(|u| u.id).collect();
    mem.committed_attackers.retain(|id| alive.contains(id));
    let home = mem.home(obs);
    let reserve: Vec<u32> = obs
        .my_units
        .iter()
        .filter(|u| u.kind == UnitKind::Infantry && !mem.committed_attackers.contains(&u.id) && !mem.scouts.contains(&Some(u.id)))
        .map(|u| u.id)
        .collect();
    // Raiders near home get a small guard detail; they never hold back the whole army.
    // One or two units hovering at a distance are observers, not a raid: they get no guards.
    let within = |r: f32| -> f32 {
        obs.enemy_units
            .iter()
            .filter(|e| dist_sq(e.x, e.z, home.0, home.1) < r * r)
            .map(|e| unit_power(e.kind))
            .sum()
    };
    let outer = within(48.0);
    let raid_power = if outer >= 3.0 { outer } else { within(17.0) };
    let strikers = release_strikers(obs, &reserve, home, raid_power);

    match mem.rush {
        RushPhase::Prep => {
            // Enemy armor or air is already out, or they massed as well: the window is gone.
            if mem.enemy_count_est(obs.tick, UnitKind::Tank)
                + mem.enemy_count_est(obs.tick, UnitKind::Helicopter) / 2
                > 0
                || obs.tick > 3600
            {
                finish(obs, mem, false);
                return;
            }
            let seen = mem.enemy_count_est(obs.tick, UnitKind::Infantry);
            // Our watcher sees a real garrison forming: keep the army and tech instead. The rival
            // has sunk as much into static Infantry as we did.
            let walled = seen >= if obs.tick < 2000 { 6 } else { 8 };
            // Same if they clearly watched us mass up and we have no eyes left on their answer.
            if obs.tick < 2400 && outer > 0.0 {
                mem.rush_observed = true;
            }
            let blind = mem.rush_observed && mem.watchers_sent > 0 && mem.scouts[2].is_none();
            if (walled && reserve.len() < seen * 2 + 2) || blind {
                finish(obs, mem, false);
                return;
            }
            let floor = if obs.tick >= LAUNCH_TICK { LAUNCH_MIN } else { LAUNCH_INF };
            if strikers.len() >= floor.max(seen + seen / 2 + 1) {
                mem.committed_attackers.extend(strikers);
                mem.rush = RushPhase::Attack;
            }
        }
        RushPhase::Attack => {
            let front = front_units(obs, mem);
            let mine: f32 = front.iter().map(|u| 0.4 + 0.6 * u.hp / u.max_hp.max(1.0)).sum();
            let (fx, fz) = centroid(&front).unwrap_or(home);
            let hostile: f32 = mem
                .enemy_seen
                .values()
                .filter(|s| {
                    obs.tick.saturating_sub(s.tick) <= 100
                        && dist_sq(s.x, s.z, fx, fz) < 28.0 * 28.0
                })
                .map(|s| unit_power(s.kind) * if s.fortified { 1.8 } else { 1.0 })
                .sum();
            // The watcher keeps counting: turn around before walking into a wall we cannot break.
            let foe = mirrored_home(obs, home);
            let wall: f32 = mem
                .enemy_seen
                .values()
                .filter(|s| {
                    obs.tick.saturating_sub(s.tick) <= 400
                        && dist_sq(s.x, s.z, foe.0, foe.1) < 36.0 * 36.0
                })
                .map(|s| unit_power(s.kind) * if s.fortified { 1.8 } else { 1.0 })
                .sum();
            let hostile = if dist_sq(fx, fz, foe.0, foe.1) > 32.0 * 32.0 {
                hostile.max(wall)
            } else {
                hostile
            };
            if front.is_empty() || hostile > mine * 1.15 + 1.0 {
                finish(obs, mem, true);
                return;
            }
            if strikers.len() >= PACKET_INF {
                mem.committed_attackers.extend(strikers);
            }
        }
        RushPhase::Done => {}
    }
}

/// Reserve Infantry free to attack: everyone except the guard detail nearest to home. Empty when
/// the raid is a real attack, which the whole reserve should meet at home.
fn release_strikers(
    obs: &BotObservation<'_>,
    reserve: &[u32],
    home: (f32, f32),
    raid_power: f32,
) -> Vec<u32> {
    if raid_power > reserve.len() as f32 * 0.4 {
        return Vec::new();
    }
    let guards = (raid_power * 1.6).ceil() as usize;
    let mut units: Vec<&ObservedUnit> =
        obs.my_units.iter().filter(|u| reserve.contains(&u.id)).collect();
    units.sort_by(|a, b| {
        dist_sq(a.x, a.z, home.0, home.1)
            .total_cmp(&dist_sq(b.x, b.z, home.0, home.1))
            .then(a.id.cmp(&b.id))
    });
    units.into_iter().skip(guards).map(|u| u.id).collect()
}

fn finish(obs: &BotObservation<'_>, mem: &mut TacticalMemory, failed: bool) {
    if failed {
        for id in std::mem::take(&mut mem.committed_attackers) {
            mem.last_order_tick.remove(&id);
        }
        mem.retreat_until = obs.tick + 400;
    }
    mem.wave_state_tick = obs.tick;
    mem.rush = RushPhase::Done;
}

/// The main body of the wave: committed Infantry within 26 tiles of its most crowded member, so a
/// straggler (or a scout rejoining from the front) is never mistaken for the army.
fn front_units(obs: &BotObservation<'_>, mem: &TacticalMemory) -> Vec<ObservedUnit> {
    let (ex, ez) = mirrored_home(obs, mem.home(obs));
    let committed: Vec<ObservedUnit> = obs
        .my_units
        .iter()
        .copied()
        .filter(|u| mem.committed_attackers.contains(&u.id))
        .collect();
    let crowd = |u: &ObservedUnit| {
        committed
            .iter()
            .filter(|o| dist_sq(o.x, o.z, u.x, u.z) < 16.0 * 16.0)
            .count()
    };
    let Some(lead) = committed
        .iter()
        .max_by(|a, b| {
            crowd(a)
                .cmp(&crowd(b))
                .then(dist_sq(b.x, b.z, ex, ez).total_cmp(&dist_sq(a.x, a.z, ex, ez)))
        })
        .copied()
    else {
        return Vec::new();
    };
    committed
        .into_iter()
        .filter(|u| dist_sq(u.x, u.z, lead.x, lead.z) < 26.0 * 26.0)
        .collect()
}

fn centroid(units: &[ObservedUnit]) -> Option<(f32, f32)> {
    if units.is_empty() {
        return None;
    }
    let n = units.len() as f32;
    Some((
        units.iter().map(|u| u.x).sum::<f32>() / n,
        units.iter().map(|u| u.z).sum::<f32>() / n,
    ))
}

/// Where the wave walks when nothing shootable is in view.
fn march_objective(obs: &BotObservation<'_>, mem: &mut TacticalMemory, from: (f32, f32)) -> (f32, f32) {
    if let Some(&(x, z)) = mem.remembered_enemy_buildings.iter().min_by(|a, b| {
        dist_sq(a.0, a.1, from.0, from.1).total_cmp(&dist_sq(b.0, b.1, from.0, from.1))
    }) {
        return (x, z);
    }
    // Sweep the enemy start area in widening rings until something turns up.
    let (ex, ez) = mirrored_home(obs, mem.home(obs));
    for _ in 0..24 {
        let step = mem.rush_sweep;
        let p = if step == 0 {
            (ex, ez)
        } else {
            let ring = 1 + (step - 1) / 8;
            let ang = ((step - 1) % 8) as f32 * std::f32::consts::FRAC_PI_4;
            let r = 24.0 * ring as f32;
            (
                (ex + ang.cos() * r).clamp(8.0, obs.map_width as f32 - 8.0),
                (ez + ang.sin() * r).clamp(8.0, obs.map_height as f32 - 8.0),
            )
        };
        let stale = obs.tick.saturating_sub(mem.rush_sweep_tick) > 500 && step > 0;
        if obs.fow_at(p.0, p.1) != FowState::Visible && !stale {
            return obs.find_nearest_fair_passable(UnitKind::Infantry, p.0, p.1, 8);
        }
        mem.rush_sweep = (step + 1) % 33;
        mem.rush_sweep_tick = obs.tick;
    }
    (ex, ez)
}

/// During the build-up one Infantry watches the enemy base from a distance, so the launch decision
/// rests on what the rival actually fields. It steps back from anything that could shoot it.
fn watch_enemy_base(
    obs: &BotObservation<'_>,
    mem: &mut TacticalMemory,
    home: (f32, f32),
    foe: (f32, f32),
    out: &mut Vec<PlayerCommand>,
) {
    if mem.rush == RushPhase::Done || obs.team_count != 2 {
        mem.scouts[2] = None;
        return;
    }
    let alive = mem.scouts[2].and_then(|id| obs.my_units.iter().find(|u| u.id == id));
    if alive.is_none() && (mem.watchers_sent >= 2 || mem.rush == RushPhase::Attack) {
        mem.scouts[2] = None;
        return;
    }
    // The first Infantry looks for Derricks; the next one watches.
    let pick = || {
        obs.my_units.iter().find(|u| {
            u.kind == UnitKind::Infantry && !u.is_fortified() && !mem.scouts.contains(&Some(u.id))
        })
    };
    let Some(w) = alive.or_else(|| mem.scouts[0].and_then(|_| pick())).copied() else { return };
    if mem.scouts[2] != Some(w.id) {
        mem.scouts[2] = Some(w.id);
        mem.watchers_sent += 1;
    }
    let since = obs
        .tick
        .saturating_sub(mem.last_order_tick.get(&w.id).copied().unwrap_or(0));
    let (mut ax, mut az, mut close) = (0.0_f32, 0.0_f32, false);
    for e in obs.enemy_units.iter().filter(|e| e.kind != UnitKind::Engineer) {
        let d = dist_sq(e.x, e.z, w.x, w.z).sqrt().max(0.5);
        if d < 18.5 {
            ax += (w.x - e.x) / d;
            az += (w.z - e.z) / d;
            close = true;
        }
    }
    let (gx, gz, wait) = if close {
        let n = (ax * ax + az * az).sqrt().max(0.1);
        (w.x + ax / n * 9.0, w.z + az / n * 10.0, 26)
    } else {
        let d = dist_sq(home.0, home.1, foe.0, foe.1).sqrt().max(1.0);
        // Stand off to the side of the approach lane, where defenders rally, not on top of it.
        let (ux, uz) = ((home.0 - foe.0) / d, (home.1 - foe.1) / d);
        let (w_map, h_map) = (obs.map_width as f32, obs.map_height as f32);
        let spot = |sgn: f32| {
            let (c, s) = (1.2_f32.cos(), 1.2_f32.sin() * sgn);
            (foe.0 + (ux * c - uz * s) * 25.0, foe.1 + (ux * s + uz * c) * 25.0)
        };
        let room = |p: (f32, f32)| p.0.min(w_map - p.0).min(p.1).min(h_map - p.1);
        let (a, b) = (spot(1.0), spot(-1.0));
        let (px, pz) = if room(a) >= room(b) { a } else { b };
        if dist_sq(w.x, w.z, px, pz) < 16.0 {
            return;
        }
        (px, pz, if w.is_moving() { 160 } else { 30 })
    };
    if since < wait {
        return;
    }
    let (x, z) = obs.find_nearest_fair_passable(UnitKind::Infantry, gx, gz, 6);
    out.push(PlayerCommand::Move {
        player_id: obs.player_id,
        unit_ids: vec![w.id],
        x,
        z,
        shift_queue: false,
    });
    mem.last_order_tick.insert(w.id, obs.tick);
}

/// Two Infantry sweep our own half, one on each side of the home-to-center axis, to uncover Oil
/// Derricks early. High ground and unexplored interior cells come first.
pub fn scout_home_half(obs: &BotObservation<'_>, mem: &mut TacticalMemory, out: &mut Vec<PlayerCommand>) {
    let home = mem.home(obs);
    let foe = mirrored_home(obs, home);
    watch_enemy_base(obs, mem, home, foe, out);
    let ours = |x: f32, z: f32| dist_sq(x, z, home.0, home.1) <= dist_sq(x, z, foe.0, foe.1) * 0.95;
    let known = obs.oil_derricks.iter().filter(|d| ours(d.x, d.z)).count();
    if obs.team_count != 2 || known >= 2 || obs.tick > 8000 || obs.my_buildings.is_empty() {
        mem.scouts[0] = None;
        mem.scouts[1] = None;
        return;
    }
    let (w, h) = (obs.map_width as f32, obs.map_height as f32);
    let axis = (foe.0 - home.0, foe.1 - home.1);
    let side = |x: f32, z: f32| axis.0 * (z - home.1) - axis.1 * (x - home.0);
    for slot in 0..2 {
        let alive = mem.scouts[slot].and_then(|id| obs.my_units.iter().find(|u| u.id == id));
        let scout = alive.or_else(|| {
            obs.my_units.iter().find(|u| {
                u.kind == UnitKind::Infantry
                    && !u.is_garrisoned()
                    && !u.is_fortified()
                    && !mem.committed_attackers.contains(&u.id)
                    && !mem.scouts.contains(&Some(u.id))
            })
        });
        let Some(s) = scout.copied() else {
            mem.scouts[slot] = None;
            continue;
        };
        mem.scouts[slot] = Some(s.id);
        let since = obs
            .tick
            .saturating_sub(mem.last_order_tick.get(&s.id).copied().unwrap_or(0));
        let goal_seen = mem.scout_goals[slot]
            .is_none_or(|g| obs.fow_at(g.0, g.1) != FowState::Unexplored);
        if since < 20 || (s.is_moving() && since < 300 && !goal_seen) {
            continue;
        }
        let want_left = slot == 0;
        let mut best: Option<(f32, f32, f32)> = None;
        let mut gz = 20.0;
        while gz < h - 18.0 {
            let mut gx = 20.0;
            while gx < w - 18.0 {
                if ours(gx, gz)
                    && obs.fow_at(gx, gz) == FowState::Unexplored
                    && obs.terrain.is_terrain_passable(UnitKind::Infantry, gx, gz)
                {
                    let hill = obs.terrain.sample_height(gx, gz) > 2.0;
                    let off_side = (side(gx, gz) > 0.0) != want_left;
                    let score = dist_sq(gx, gz, s.x, s.z).sqrt()
                        + dist_sq(gx, gz, w * 0.5, h * 0.5).sqrt() * 0.4
                        - if hill { 30.0 } else { 0.0 }
                        + if off_side { 90.0 } else { 0.0 };
                    if best.is_none_or(|b| score < b.0) {
                        best = Some((score, gx, gz));
                    }
                }
                gx += 8.0;
            }
            gz += 8.0;
        }
        mem.scout_goals[slot] = best.map(|b| (b.1, b.2));
        if let Some((_, x, z)) = best {
            out.push(PlayerCommand::Move {
                player_id: obs.player_id,
                unit_ids: vec![s.id],
                x,
                z,
                shift_queue: false,
            });
            mem.last_order_tick.insert(s.id, obs.tick);
        } else {
            mem.scouts[slot] = None;
        }
    }
}

/// Drives every committed rusher: plant-and-shoot, close on the screen, raze production, march.
pub fn micro_rush(obs: &BotObservation<'_>, mem: &mut TacticalMemory, out: &mut Vec<PlayerCommand>) {
    if mem.rush != RushPhase::Attack {
        return;
    }
    let squad: Vec<ObservedUnit> = obs
        .my_units
        .iter()
        .copied()
        .filter(|u| u.kind == UnitKind::Infantry && mem.committed_attackers.contains(&u.id))
        .collect();
    let front = front_units(obs, mem);
    let Some(fc) = centroid(&front) else { return };
    let objective = march_objective(obs, mem, fc);

    let mut stop: Vec<u32> = Vec::new();
    let mut march: Vec<u32> = Vec::new();
    let mut close_in: Vec<u32> = Vec::new();
    let mut unfort: Vec<u32> = Vec::new();
    let mut raze: BTreeMap<u32, Vec<u32>> = BTreeMap::new();

    // The whole front closes on one enemy (nearest to the group) so it fights as a body.
    let focus = obs
        .enemy_units
        .iter()
        .filter(|e| !e.kind.is_air() && !e.is_garrisoned())
        .filter(|e| dist_sq(e.x, e.z, fc.0, fc.1) < 36.0 * 36.0)
        .min_by(|a, b| {
            let s = |e: &ObservedUnit| {
                dist_sq(e.x, e.z, fc.0, fc.1).sqrt()
                    + if e.kind == UnitKind::Engineer { 12.0 } else { 0.0 }
            };
            s(a).total_cmp(&s(b))
        })
        .copied();

    // Razing every production building wins outright, so once we clearly outnumber the live
    // defenders only a covering party keeps shooting Infantry; everyone else shells the Barracks
    // and a fire team hunts the Engineers repairing it.
    let prod = obs
        .enemy_buildings
        .iter()
        .filter(|b| b.kind.is_production() && dist_sq(b.x, b.z, fc.0, fc.1) < 45.0 * 45.0)
        .min_by(|a, b| {
            let s = |b: &crate::observe::ObservedBuilding| {
                dist_sq(b.x, b.z, fc.0, fc.1).sqrt() + 20.0 * b.hp / b.max_hp.max(1.0)
            };
            s(a).total_cmp(&s(b))
        })
        .copied();
    // Garrisoned shooters are immune until their building collapses, but Bazookas bring a small
    // house down in seconds. Deal with any occupied one that covers the fight before razing.
    let nest = obs
        .enemy_units
        .iter()
        .filter(|e| e.is_garrisoned())
        .filter_map(|e| {
            obs.civilian_buildings
                .iter()
                .filter(|c| c.team != obs.team_id && dist_sq(c.x, c.z, e.x, e.z) < 7.0 * 7.0)
                .min_by(|a, b| {
                    dist_sq(a.x, a.z, e.x, e.z).total_cmp(&dist_sq(b.x, b.z, e.x, e.z))
                })
        })
        .filter(|c| dist_sq(c.x, c.z, fc.0, fc.1) < 24.0 * 24.0)
        .min_by(|a, b| a.hp.total_cmp(&b.hp).then(a.id.cmp(&b.id)))
        .map(|c| c.id);
    let mut demolishers: Vec<u32> = Vec::new();
    if nest.is_some() && front.len() >= 5 {
        let open = obs
            .enemy_units
            .iter()
            .filter(|e| {
                e.kind == UnitKind::Infantry
                    && !e.is_garrisoned()
                    && dist_sq(e.x, e.z, fc.0, fc.1) < 24.0 * 24.0
            })
            .count();
        let cover = (2 * open).min(front.len() / 2);
        demolishers = front
            .iter()
            .filter(|u| !u.is_fortified())
            .skip(cover)
            .map(|u| u.id)
            .collect();
    }
    let mut razers: Vec<u32> = Vec::new();
    let mut hunters: Vec<u32> = Vec::new();
    let mut eng_target = 0u32;
    if let Some(b) = prod.filter(|_| demolishers.is_empty()) {
        let defenders: Vec<&ObservedUnit> = obs
            .enemy_units
            .iter()
            .filter(|e| {
                e.kind != UnitKind::Engineer && dist_sq(e.x, e.z, fc.0, fc.1) < 30.0 * 30.0
            })
            .collect();
        let k = defenders.len();
        if front.len() >= 3 * k + 5 || (b.hp < b.max_hp * 0.4 && front.len() >= 4) {
            let cover = (3 * k + usize::from(k > 0)).min(front.len() / 2);
            let mut order: Vec<&ObservedUnit> = front.iter().filter(|u| !u.is_fortified()).collect();
            let threat_d = |u: &ObservedUnit| {
                defenders
                    .iter()
                    .map(|e| dist_sq(e.x, e.z, u.x, u.z))
                    .fold(f32::MAX, f32::min)
            };
            order.sort_by(|a, b| threat_d(a).total_cmp(&threat_d(b)).then(a.id.cmp(&b.id)));
            let mut rest: Vec<&ObservedUnit> = order.into_iter().skip(cover).collect();
            let eng = obs
                .enemy_units
                .iter()
                .filter(|e| e.kind == UnitKind::Engineer && dist_sq(e.x, e.z, b.x, b.z) < 8.5 * 8.5)
                .min_by_key(|e| e.id);
            if let Some(e) = eng {
                eng_target = e.id;
                rest.sort_by(|a, b| {
                    dist_sq(a.x, a.z, e.x, e.z).total_cmp(&dist_sq(b.x, b.z, e.x, e.z))
                });
                let n = (rest.len() / 2).min(4);
                hunters = rest.drain(..n).map(|u| u.id).collect();
            }
            razers = rest.iter().map(|u| u.id).collect();
        }
    }

    for u in &squad {
        let since = obs
            .tick
            .saturating_sub(mem.last_order_tick.get(&u.id).copied().unwrap_or(0));
        let near_enemy = obs
            .enemy_units
            .iter()
            .filter(|e| e.kind != UnitKind::Engineer && !e.is_garrisoned())
            .map(|e| dist_sq(e.x, e.z, u.x, u.z))
            .min_by(f32::total_cmp)
            .unwrap_or(f32::MAX);
        if u.is_fortified() {
            if near_enemy > 24.0 * 24.0 && since >= 40 {
                unfort.push(u.id);
            }
            continue;
        }
        let job = match prod {
            _ if demolishers.contains(&u.id) => nest,
            Some(b) if razers.contains(&u.id) => Some(b.id),
            _ if hunters.contains(&u.id) => Some(eng_target),
            _ => None,
        };
        if let Some(t) = job {
            let same = mem.rush_jobs.get(&u.id) == Some(&t) && u.is_busy;
            if !same || since >= 140 {
                raze.entry(t).or_default().push(u.id);
                mem.rush_jobs.insert(u.id, t);
            }
            continue;
        }
        mem.rush_jobs.remove(&u.id);
        if near_enemy <= HOLD_R * HOLD_R {
            if u.is_busy && since >= 10 {
                stop.push(u.id);
            }
            continue;
        }
        if let Some(f) = focus.filter(|f| dist_sq(f.x, f.z, u.x, u.z) < 40.0 * 40.0) {
            // An Engineer alone never distracts us from a Barracks in reach.
            let bldg_near = f.kind == UnitKind::Engineer
                && obs.enemy_buildings.iter().any(|b| b.kind.is_production());
            if !bldg_near {
                if since >= 30 || (!u.is_busy && since >= 12) {
                    close_in.push(u.id);
                }
                continue;
            }
        }
        let target = obs
            .enemy_buildings
            .iter()
            .filter(|b| b.kind.is_production() && dist_sq(b.x, b.z, u.x, u.z) < 60.0 * 60.0)
            .min_by(|a, b| {
                let s = |b: &crate::observe::ObservedBuilding| {
                    dist_sq(b.x, b.z, fc.0, fc.1).sqrt() + 20.0 * b.hp / b.max_hp.max(1.0)
                };
                s(a).total_cmp(&s(b))
            });
        if let Some(b) = target {
            if since >= 100 || (!u.is_busy && since >= 12) {
                raze.entry(b.id).or_default().push(u.id);
            }
            continue;
        }
        if since >= 120 || (!u.is_busy && since >= 20) {
            march.push(u.id);
        }
    }

    let player_id = obs.player_id;
    for ids in [&stop, &march, &close_in, &unfort].into_iter().chain(raze.values()) {
        for &id in ids {
            mem.last_order_tick.insert(id, obs.tick);
        }
    }
    if !stop.is_empty() {
        out.push(PlayerCommand::Stop { player_id, unit_ids: stop });
    }
    if let (false, Some(f)) = (close_in.is_empty(), focus) {
        out.push(PlayerCommand::Move {
            player_id,
            unit_ids: close_in,
            x: f.x,
            z: f.z,
            shift_queue: false,
        });
    }
    for (target_id, unit_ids) in raze {
        out.push(PlayerCommand::AttackEntity { player_id, unit_ids, target_id, shift_queue: false });
    }
    if !march.is_empty() {
        out.push(PlayerCommand::Move {
            player_id,
            unit_ids: march,
            x: objective.0,
            z: objective.1,
            shift_queue: false,
        });
    }
    if !unfort.is_empty() {
        out.push(PlayerCommand::Fortify {
            player_id,
            unit_ids: unfort,
            enable: Some(false),
            shift_queue: false,
        });
    }
}
