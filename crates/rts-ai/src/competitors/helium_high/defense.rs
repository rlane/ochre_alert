//! Shared FoW-safe rush and anti-air defence module used by all three `helium_high` plans.
//!
//! Recognises early mass-infantry waves (`siege`/`rush`) and massed Helicopter fleets
//! (`exp:gunship`) strictly from `BotObservation` and `hear()`, coordinates defensive
//! Infantry/Bazooka spending and fortifying, and exposes a `Visible`-only Artillery picker.
//! After the threat breaks, each plan returns to its own win condition.

use rts_sim::types::{FowState, PlayerCommand, ProjectileKind, UnitKind};

use crate::apm::CommandPriority;
use crate::observe::{BotObservation, ObservedUnit};

use super::cmd::{CmdEffect, CmdQueue};
use super::intel::nearest_enemy_combat;
use super::memory::TacticalMemory;

/// Snapshot of active rush and air threats derived from `BotObservation` + `TacticalMemory`.
#[derive(Debug, Clone, Copy)]
pub struct DefensePosture {
    pub rush_alert: bool,
    pub air_alert: bool,
    pub heavy_air: bool,
    pub enemy_inf_near: usize,
    pub enemy_heli_near: usize,
    pub enemy_tanks_near: usize,
    pub desired_inf: usize,
}

/// Evaluates whether the bot must temporarily shift resources to survive a rush or air fleet.
pub fn assess_defense(obs: &BotObservation<'_>, mem: &TacticalMemory, is_2v2: bool) -> DefensePosture {
    let (hx, hz) = mem.home(obs);
    let my_tanks = obs.my_units.iter().filter(|u| u.kind == UnitKind::Tank).count();
    let early = obs.tick < 210 * 20;
    let inf_radius = 78.0;
    let enemy_inf_near = obs
        .enemy_units
        .iter()
        .filter(|e| e.kind == UnitKind::Infantry && (e.x - hx).hypot(e.z - hz) < inf_radius)
        .count();
    let enemy_inf_total = obs
        .enemy_units
        .iter()
        .filter(|e| e.kind == UnitKind::Infantry)
        .count();
    let enemy_heli_near = obs
        .enemy_units
        .iter()
        .filter(|e| e.kind == UnitKind::Helicopter && (e.x - hx).hypot(e.z - hz) < 85.0)
        .count();
    let enemy_tanks_near = obs
        .enemy_units
        .iter()
        .filter(|e| e.kind == UnitKind::Tank && (e.x - hx).hypot(e.z - hz) < 72.0)
        .count();

    let my_inf = obs
        .my_units
        .iter()
        .filter(|u| u.kind == UnitKind::Infantry)
        .count();
    let dominated_wave = my_inf >= enemy_inf_total + 4 && enemy_inf_near < 3;
    let damaged_by_inf = early
        && obs.my_buildings.iter().any(|b| b.is_damaged())
        && enemy_inf_near >= 1;
    let noise_rush = obs.tick < 150 * 20
        && my_tanks < 1
        && mem.noises.iter().any(|n| {
            obs.tick.saturating_sub(n.heard_tick) <= 80
                && matches!(n.kind, ProjectileKind::RifleTracer | ProjectileKind::Bazooka)
                && (n.x - hx).hypot(n.z - hz) < 52.0
        });
    let rush_thresh = if is_2v2 { 10 } else { 5 };
    let raw_rush = !dominated_wave
        && ((early && (enemy_inf_total >= rush_thresh || enemy_inf_near >= 2 || noise_rush))
            || (my_tanks < 2 && enemy_inf_near >= 4)
            || damaged_by_inf);
    let rush_alert = raw_rush
        || (mem.rush_alert_until > obs.tick && my_tanks < 2 && !dominated_wave && obs.tick < 240 * 20);

    let air_alert = mem.seen_enemy_heli || enemy_heli_near > 0;
    let heavy_air = mem.enemy_heli_count_seen >= 2 || enemy_heli_near >= 2;

    let rush_floor = if rush_alert {
        let est = if is_2v2 {
            enemy_inf_near
                .max(enemy_inf_total / 2)
                .max(mem.enemy_inf_peak / 2)
        } else {
            enemy_inf_near
                .max(enemy_inf_total)
                .max(mem.enemy_inf_peak)
        };
        (est + 6).clamp(10, if is_2v2 { 18 } else { 22 })
    } else {
        0
    };
    let air_floor = if heavy_air {
        (my_tanks / 2 + 8).clamp(8, if is_2v2 { 12 } else { 14 })
    } else if air_alert {
        (my_tanks / 2 + 6).clamp(6, if is_2v2 { 10 } else { 12 })
    } else {
        0
    };

    DefensePosture {
        rush_alert,
        air_alert,
        heavy_air,
        enemy_inf_near,
        enemy_heli_near,
        enemy_tanks_near,
        desired_inf: rush_floor.max(air_floor),
    }
}

/// Updates persistent rush and air-fleet latches inside [`TacticalMemory`].
pub fn update_defense_memory(obs: &BotObservation<'_>, mem: &mut TacticalMemory) {
    let tick = obs.tick;
    let (hx, hz) = mem.home(obs);
    let en_inf_all = obs
        .enemy_units
        .iter()
        .filter(|e| e.kind == UnitKind::Infantry)
        .count();
    let en_inf_near = obs
        .enemy_units
        .iter()
        .filter(|e| e.kind == UnitKind::Infantry && (e.x - hx).hypot(e.z - hz) < 76.0)
        .count();
    let en_helis = obs
        .enemy_units
        .iter()
        .filter(|e| e.kind == UnitKind::Helicopter)
        .count();

    if en_helis > mem.enemy_heli_count_seen {
        mem.enemy_heli_count_seen = en_helis;
    }
    if en_inf_all >= mem.enemy_inf_peak {
        mem.enemy_inf_peak = en_inf_all;
    } else if tick % 120 == 0 && mem.enemy_inf_peak > 0 && en_inf_near == 0 {
        mem.enemy_inf_peak = mem.enemy_inf_peak.saturating_sub(1);
    }

    let early = tick < 220 * 20;
    let inf_near_home = obs
        .enemy_units
        .iter()
        .any(|e| e.kind == UnitKind::Infantry && (e.x - hx).hypot(e.z - hz) < 62.0);
    let noise_near_home = mem.noises.iter().any(|n| {
        tick.saturating_sub(n.heard_tick) <= 100
            && matches!(n.kind, ProjectileKind::RifleTracer | ProjectileKind::Bazooka)
            && (n.x - hx).hypot(n.z - hz) < 56.0
    });
    let bldg_hit_by_inf = early && en_inf_near >= 1 && obs.my_buildings.iter().any(|b| b.is_damaged());

    let early_thresh = if mem.is_2v2 { 10 } else { 5 };
    if (early && (en_inf_all >= early_thresh || en_inf_near >= 2 || (inf_near_home && noise_near_home) || bldg_hit_by_inf))
        || en_inf_near >= 4
    {
        // Hold alert for 40s after the last rush sighting so we don't drop our guard between waves.
        mem.rush_alert_until = mem.rush_alert_until.max(tick + 800);
    }
}

/// Returns the position of the nearest enemy threatening any friendly production building.
pub fn threatened_building_enemy(obs: &BotObservation<'_>) -> Option<(f32, f32)> {
    let mut best: Option<(f32, f32, f32)> = None;
    for b in &obs.my_buildings {
        if !b.kind.is_production() {
            continue;
        }
        let urgency = if b.is_damaged() { -20.0 } else { 0.0 };
        for e in &obs.enemy_units {
            if e.kind == UnitKind::Engineer {
                continue;
            }
            let d = (e.x - b.x).hypot(e.z - b.z);
            if d <= 48.0 {
                let score = d + urgency;
                if best.is_none_or(|x| score < x.0) {
                    best = Some((score, e.x, e.z));
                }
            }
        }
    }
    best.map(|(_, x, z)| (x, z))
}

/// Returns the best home defence rally point facing the nearest threat.
pub fn defense_anchor(obs: &BotObservation<'_>, mem: &TacticalMemory) -> (f32, f32) {
    if let Some((ex, ez)) = threatened_building_enemy(obs) {
        return obs.find_nearest_fair_passable(UnitKind::Infantry, ex, ez, 8);
    }
    let home = mem.home(obs);
    if let Some((e, _)) = nearest_enemy_combat(obs, home.0, home.1, 78.0) {
        let d = super::field::dir_norm(home.0, home.1, e.x, e.z);
        return obs.find_nearest_fair_passable(
            UnitKind::Infantry,
            home.0 + d.0 * 12.0,
            home.1 + d.1 * 12.0,
            10,
        );
    }
    let enemy = mem.enemy_anchor(obs);
    let d = super::field::dir_norm(home.0, home.1, enemy.0, enemy.1);
    obs.find_nearest_fair_passable(UnitKind::Infantry, home.0 + d.0 * 14.0, home.1 + d.1 * 14.0, 10)
}

/// Selects up to `count` closest non-garrisoned Infantry to defend our production buildings.
pub fn select_home_guards(
    obs: &BotObservation<'_>,
    mem: &TacticalMemory,
    count: usize,
) -> Vec<u32> {
    if count == 0 {
        return Vec::new();
    }
    let home = mem.home(obs);
    let mut infs: Vec<(f32, u32)> = obs
        .my_units
        .iter()
        .filter(|u| u.kind == UnitKind::Infantry && !u.is_docked() && !u.is_garrisoned())
        .map(|u| ((u.x - home.0).hypot(u.z - home.1), u.id))
        .collect();
    infs.sort_by(|a, b| a.0.total_cmp(&b.0));
    infs.into_iter().take(count).map(|(_, id)| id).collect()
}

/// Returns true if an Infantry defender should dig in now against air, armor, or an incoming wave.
pub fn should_fortify_for_defense(
    obs: &BotObservation<'_>,
    inf: ObservedUnit,
    home: (f32, f32),
    posture: DefensePosture,
) -> bool {
    if inf.is_fortified() || inf.is_fortifying() || inf.is_garrisoned() {
        return false;
    }
    let heli_close = obs
        .enemy_units
        .iter()
        .any(|e| e.kind == UnitKind::Helicopter && (e.x - inf.x).hypot(e.z - inf.z) <= 38.0);
    if heli_close {
        return true;
    }
    let tank_close = obs
        .enemy_units
        .iter()
        .any(|e| e.kind == UnitKind::Tank && (e.x - inf.x).hypot(e.z - inf.z) <= 42.0);
    if tank_close {
        return true;
    }
    if posture.rush_alert {
        // Dig in before Rifles enter 16t so the 3.5s setup completes while still out of fire!
        let approaching_inf = obs
            .enemy_units
            .iter()
            .filter(|e| {
                let d = (e.x - inf.x).hypot(e.z - inf.z);
                e.kind == UnitKind::Infantry && (16.5..=34.0).contains(&d)
            })
            .count();
        let near_home = (inf.x - home.0).hypot(inf.z - home.1) < 58.0;
        let has_buddy = obs
            .my_units
            .iter()
            .any(|m| m.id != inf.id && m.kind == UnitKind::Infantry && (m.x - inf.x).hypot(m.z - inf.z) < 20.0);
        if approaching_inf >= 2 && (near_home || has_buddy) {
            return true;
        }
    }
    false
}

/// Picks the best defensive target for an Infantry/Bazooka unit (Heli > Tank > close Rifle).
pub fn pick_defense_target(obs: &BotObservation<'_>, inf: ObservedUnit) -> Option<u32> {
    let mut best: Option<(f32, u32)> = None;
    for e in &obs.enemy_units {
        let d = (e.x - inf.x).hypot(e.z - inf.z);
        let max_r = match e.kind {
            UnitKind::Helicopter | UnitKind::Tank => 31.5,
            UnitKind::Infantry | UnitKind::Engineer => 16.8,
        };
        if d > max_r {
            continue;
        }
        let hp_frac = (e.hp / e.max_hp.max(1.0)).clamp(0.05, 1.0);
        let base = match e.kind {
            UnitKind::Helicopter => 42.0,
            UnitKind::Tank => 30.0,
            UnitKind::Infantry => {
                if e.is_fortified() || e.is_garrisoned() {
                    12.0
                } else if d <= 16.5 {
                    // Prefer nearby open Infantry so AttackEntity switches back to rifles (0.45s).
                    32.0
                } else {
                    18.0
                }
            }
            UnitKind::Engineer => 9.0,
        };
        let score = base + (1.0 - hp_frac) * 14.0 - d * 0.15;
        if best.is_none_or(|b| score > b.0) {
            best = Some((score, e.id));
        }
    }
    best.map(|b| b.1)
}

/// Executes urgent defensive micro (disable `HoldFire`, dig in, non-unpacking focus fire) for one Infantry.
/// Returns `true` if the unit was handled defensively this tick.
pub fn micro_defense_unit(
    obs: &BotObservation<'_>,
    mem: &TacticalMemory,
    inf: ObservedUnit,
    home: (f32, f32),
    posture: DefensePosture,
    queue: &mut CmdQueue,
) -> bool {
    let heli_near = obs
        .enemy_units
        .iter()
        .any(|e| e.kind == UnitKind::Helicopter && (e.x - inf.x).hypot(e.z - inf.z) <= 38.0);
    let rush_near = posture.rush_alert
        && obs
            .enemy_units
            .iter()
            .any(|e| e.kind == UnitKind::Infantry && (e.x - inf.x).hypot(e.z - inf.z) <= 38.0);
    if !heli_near && !rush_near {
        return false;
    }

    // Never leave HoldFire enabled when shooting down Helicopters or breaking a rush!
    if inf.is_hold_fire() && mem.ready(inf.id, obs.tick, 18) {
        queue.push_sub(
            CommandPriority::CriticalSurvival,
            26,
            CmdEffect::UnitOrders(vec![inf.id]),
            PlayerCommand::HoldFire {
                player_id: obs.player_id,
                unit_ids: vec![inf.id],
                enable: Some(false),
            },
        );
        return true;
    }
    if should_fortify_for_defense(obs, inf, home, posture) && mem.ready(inf.id, obs.tick, 22) {
        queue.push_sub(
            CommandPriority::CriticalSurvival,
            34,
            CmdEffect::UnitOrders(vec![inf.id]),
            PlayerCommand::Fortify {
                player_id: obs.player_id,
                unit_ids: vec![inf.id],
                enable: Some(true),
                shift_queue: false,
            },
        );
        return true;
    }
    if (inf.is_fortified() || inf.is_garrisoned()) && mem.ready(inf.id, obs.tick, 28) {
        if let Some(tid) = pick_defense_target(obs, inf) {
            queue.push_sub(
                CommandPriority::TacticalMicro,
                52,
                CmdEffect::UnitOrders(vec![inf.id]),
                PlayerCommand::AttackEntity {
                    player_id: obs.player_id,
                    unit_ids: vec![inf.id],
                    target_id: tid,
                    shift_queue: false,
                },
            );
            return true;
        }
    }
    false
}

/// Picks the highest-priority enemy production building (`Helipad` if `prefer_helipad`, else `Factory`/`Barracks`).
/// Returns `(building_id, x, z)` when currently visible, or `(0, x, z)` from memory.
pub fn pick_production_target(
    obs: &BotObservation<'_>,
    mem: &TacticalMemory,
    ref_pos: (f32, f32),
    prefer_helipad: bool,
) -> Option<(u32, f32, f32)> {
    use rts_sim::types::BuildingKind;
    let prio = |k: BuildingKind| match (prefer_helipad, k) {
        (true, BuildingKind::Helipad) => 0,
        (true, BuildingKind::Factory) => 1,
        (false, BuildingKind::Factory) => 0,
        (_, BuildingKind::Barracks) => 2,
        _ => 3,
    };
    if let Some(b) = obs
        .enemy_buildings
        .iter()
        .filter(|b| b.kind.is_production())
        .min_by(|a, b| {
            let sa = (prio(a.kind) as f32) * 35.0 + (a.x - ref_pos.0).hypot(a.z - ref_pos.1);
            let sb = (prio(b.kind) as f32) * 35.0 + (b.x - ref_pos.0).hypot(b.z - ref_pos.1);
            sa.total_cmp(&sb)
        })
    {
        return Some((b.id, b.x, b.z));
    }
    mem.remembered_enemy_buildings
        .iter()
        .filter(|b| b.kind.is_production())
        .min_by(|a, b| {
            let sa = (prio(a.kind) as f32) * 35.0 + (a.x - ref_pos.0).hypot(a.z - ref_pos.1);
            let sb = (prio(b.kind) as f32) * 35.0 + (b.x - ref_pos.0).hypot(b.z - ref_pos.1);
            sa.total_cmp(&sb)
        })
        .map(|b| (0, b.x, b.z))
}

/// Returns `(building_id, x, z)` when our army should rush to destroy the enemy's last
/// undefended production building(s) instead of staging, retreating, or chasing stray units.
pub fn pick_finish_target(
    obs: &BotObservation<'_>,
    mem: &TacticalMemory,
) -> Option<(u32, f32, f32)> {
    let home = mem.home(obs);
    let (bid, bx, bz) = pick_production_target(obs, mem, home, false)?;
    let my_inf = obs.my_units.iter().filter(|u| u.kind == UnitKind::Infantry && !u.is_docked()).count();
    let my_tanks = obs.my_units.iter().filter(|u| u.kind == UnitKind::Tank && !u.is_docked()).count();
    let my_helis = obs.my_units.iter().filter(|u| u.kind == UnitKind::Helicopter && !u.is_docked()).count();
    let (my_pow, team_pow, enemy_pow, _, _, enemy_tanks) = super::intel::assess_forces(obs);
    let eval_pow = if mem.is_2v2 { team_pow } else { my_pow };
    let vis_prod = obs.enemy_buildings.iter().filter(|b| b.kind.is_production()).count();
    let known_prod = vis_prod.max(mem.remembered_enemy_buildings.iter().filter(|b| b.kind.is_production()).count());
    let en_inf_near = obs.enemy_units.iter().filter(|e| e.kind == UnitKind::Infantry && (e.x - bx).hypot(e.z - bz) <= 42.0).count();
    let en_tanks_near = obs.enemy_units.iter().filter(|e| e.kind == UnitKind::Tank && (e.x - bx).hypot(e.z - bz) <= 64.0).count();
    let en_helis = obs.enemy_units.iter().filter(|e| e.kind == UnitKind::Helicopter).count();

    let almost_dead = known_prod <= 2 && enemy_tanks == 0 && en_helis == 0 && (my_inf >= 10 || my_tanks >= 3 || my_helis >= 2);
    let crushed_near = en_tanks_near == 0 && (
        (my_inf >= 10 && en_inf_near * 2 <= my_inf)
            || (my_tanks >= 3 && eval_pow >= enemy_pow * 2.0 + 10.0)
            || (my_tanks >= 6 && eval_pow >= enemy_pow * 1.6)
    );
    let overwhelm_last = known_prod <= 1
        && en_tanks_near <= 1
        && en_helis == 0
        && ((my_inf >= 22 && my_inf >= en_inf_near * 2 + 12)
            || (my_tanks >= 4 && eval_pow >= enemy_pow * 2.4 + 12.0));
    let one_left_close = vis_prod == 1 && bid != 0 && (
        obs.my_units.iter().filter(|u| u.kind != UnitKind::Engineer && !u.is_docked() && (u.x - bx).hypot(u.z - bz) <= 48.0).count() >= 6
            && en_tanks_near <= usize::from(my_tanks >= 4 || my_inf >= 24)
            && (my_inf >= en_inf_near + 3 || my_tanks >= 2)
    );
    (almost_dead || crushed_near || overwhelm_last || one_left_close).then_some((bid, bx, bz))
}

/// Finds the highest-value **currently `Visible`** cluster for Artillery (8.5t scatter, zero FF!).
/// Strongly rewards fortified trench lines (`0.75x` vs Artillery = instant kill on 80 HP Infantry).
pub fn visible_artillery_target(
    obs: &BotObservation<'_>,
    min_value: f32,
    cluster_radius: f32,
) -> Option<(f32, f32, f32)> {
    let mut best: Option<(f32, f32, f32)> = None;
    for anchor in &obs.enemy_units {
        if anchor.kind == UnitKind::Engineer || anchor.kind == UnitKind::Helicopter {
            continue;
        }
        let (ax, az) = (anchor.x, anchor.z);
        if obs.fow_at(ax, az) != FowState::Visible {
            continue;
        }
        // Zero friendly fire: never call Artillery within 9.5t of any friendly unit.
        let friend_near = obs
            .my_units
            .iter()
            .chain(obs.ally_units.iter())
            .any(|u| (u.x - ax).hypot(u.z - az) < 9.5);
        if friend_near {
            continue;
        }
        let mut val = 0.0_f32;
        for e in &obs.enemy_units {
            if e.kind == UnitKind::Helicopter || (e.x - ax).hypot(e.z - az) > cluster_radius {
                continue;
            }
            let unit_val = match e.kind {
                UnitKind::Tank => 420.0,
                UnitKind::Infantry => {
                    if e.is_fortified() || e.is_garrisoned() {
                        160.0
                    } else if !e.is_moving() {
                        115.0
                    } else {
                        75.0
                    }
                }
                UnitKind::Engineer => 100.0,
                UnitKind::Helicopter => 0.0,
            };
            val += unit_val;
        }
        for b in &obs.enemy_buildings {
            if b.kind.is_production() && (b.x - ax).hypot(b.z - az) <= cluster_radius + 2.0 {
                val += 520.0;
            }
        }
        if val >= min_value && best.is_none_or(|b| val > b.0) {
            best = Some((val, ax, az));
        }
    }
    best.map(|(v, x, z)| (x, z, v))
}
