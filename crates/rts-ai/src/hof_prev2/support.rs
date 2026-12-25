//! Round 7 player-parity abilities: off-map Artillery strikes on stationary high-value targets
//! and Factory docking repairs for battered Tanks.

use std::collections::BTreeMap;

use rts_sim::types::{BuildingKind, FowState, UnitKind};
use rts_sim::PlayerCommand;

use crate::observe::BotObservation;

use super::tactics::dist_sq;

const ARTY_COST: f32 = 1000.0;
/// Expected value (credits) a strike must hit before we fire.
const ARTY_FIRE_VALUE: f32 = 650.0;
/// Expected value above which production pauses to bank the strike's cost.
const ARTY_SAVE_VALUE: f32 = 1000.0;
/// Our own units / buildings this close to the aim point veto the strike (scatter 11.25 + splash 5.5).
const FRIENDLY_CLEAR: f32 = 17.0;

/// Tanks currently heading to / docked inside a Factory for repair (`id -> tick sent`).
#[derive(Debug, Clone, Default)]
pub struct SupportState {
    pub docking: BTreeMap<u32, u32>,
    /// Best Artillery target found this decision (`x, z, value`).
    pub arty_target: Option<(f32, f32, f32)>,
    /// Smoke aim point found this decision (`x, z, value`).
    pub smoke_target: Option<(f32, f32, f32)>,
}

const SMOKE_COST: f32 = 500.0;
/// Threat value (enemy Tank = 1.0, dug-in Bazooka = 0.5) a cloud must blind before we pay for it.
const SMOKE_FIRE_VALUE: f32 = 3.0;

/// Smoke aim: blind enemy Tanks shelling our base / army from range, or dug-in Bazookas facing our
/// Tanks (anything in smoke only fights at 3.5t, so our Tanks keep shelling buildings outside it).
fn best_smoke_target(obs: &BotObservation<'_>) -> Option<(f32, f32, f32)> {
    let my_tanks: Vec<_> = obs
        .my_units
        .iter()
        .filter(|u| u.kind == UnitKind::Tank && !u.is_docked())
        .collect();
    let threat = |e: &crate::observe::ObservedUnit| -> f32 {
        match e.kind {
            UnitKind::Tank => {
                let near_base = obs
                    .my_buildings
                    .iter()
                    .any(|b| b.kind != BuildingKind::OilDerrick && dist_sq(b.x, b.z, e.x, e.z) < 56.0 * 56.0);
                let near_army = my_tanks.iter().any(|t| dist_sq(t.x, t.z, e.x, e.z) < 56.0 * 56.0);
                if near_base { 1.0 } else if near_army { 0.7 } else { 0.0 }
            }
            UnitKind::Infantry if e.is_fortified() || e.is_garrisoned() || !e.is_moving() => {
                if my_tanks.iter().any(|t| dist_sq(t.x, t.z, e.x, e.z) < 31.0 * 31.0) { 0.5 } else { 0.0 }
            }
            _ => 0.0,
        }
    };
    let mut best: Option<(f32, f32, f32)> = None;
    for c in &obs.enemy_units {
        if threat(c) <= 0.0 || obs.fow_at(c.x, c.z) == FowState::Unexplored {
            continue;
        }
        // Centre the cloud on the local threat cluster.
        let (mut sx, mut sz, mut v) = (0.0, 0.0, 0.0);
        for e in &obs.enemy_units {
            let w = threat(e);
            if w > 0.0 && dist_sq(e.x, e.z, c.x, c.z) < 9.0 * 9.0 {
                sx += e.x * w;
                sz += e.z * w;
                v += w;
            }
        }
        if v <= 0.0 {
            continue;
        }
        let (x, z) = (sx / v, sz / v);
        // Never blind our own Tanks or already-smoked ground.
        if my_tanks.iter().any(|t| dist_sq(t.x, t.z, x, z) < 10.0 * 10.0)
            || obs.smoke_clouds.iter().any(|s| dist_sq(s.x, s.z, x, z) < (s.radius + 3.0).powi(2))
        {
            continue;
        }
        if best.map_or(true, |(_, _, bv)| v > bv) {
            best = Some((x, z, v));
        }
    }
    best
}

fn enemy_unit_value(kind: UnitKind) -> f32 {
    match kind {
        UnitKind::Infantry => 80.0 * 0.85,
        UnitKind::Engineer => 100.0 * 0.85,
        UnitKind::Tank => 400.0 * 0.6,
        UnitKind::Helicopter => 0.0,
    }
}

/// Expected strike value at `(cx, cz)`, or `None` when friendlies would be hit.
fn strike_value(obs: &BotObservation<'_>, cx: f32, cz: f32) -> Option<f32> {
    let clear2 = FRIENDLY_CLEAR * FRIENDLY_CLEAR;
    if obs
        .my_buildings
        .iter()
        .chain(obs.ally_buildings.iter())
        .any(|b| dist_sq(b.x, b.z, cx, cz) < (FRIENDLY_CLEAR + 3.0) * (FRIENDLY_CLEAR + 3.0))
    {
        return None;
    }
    let mut penalty = 0.0;
    for u in obs.my_units.iter().chain(obs.ally_units.iter()) {
        if u.is_docked() || u.kind == UnitKind::Helicopter {
            continue;
        }
        if dist_sq(u.x, u.z, cx, cz) < clear2 {
            penalty += match u.kind {
                UnitKind::Tank => 300.0,
                _ => 90.0,
            };
        }
    }
    if penalty > 150.0 {
        return None;
    }
    let mut value = -penalty;
    for e in &obs.enemy_units {
        let d2 = dist_sq(e.x, e.z, cx, cz);
        if d2 > 49.0 {
            continue;
        }
        // The 15 s warning is invisible to the foe, but mobile units wander off anyway.
        let stay = if e.is_fortified() || e.is_fortifying() || e.is_garrisoned() {
            1.0
        } else if !e.is_moving() {
            0.45
        } else {
            0.12
        };
        let near = if d2 < 16.0 { 1.0 } else { 0.7 };
        value += enemy_unit_value(e.kind) * stay * near;
    }
    for b in &obs.enemy_buildings {
        if b.hp <= 0.0 || b.kind == BuildingKind::OilDerrick {
            continue;
        }
        let d2 = dist_sq(b.x, b.z, cx, cz);
        if d2 > 36.0 {
            continue;
        }
        let w = match b.kind {
            BuildingKind::Barracks | BuildingKind::Factory | BuildingKind::Helipad => 0.75,
            _ => 0.35,
        };
        // Finishing blows on a weakened production building are worth the most.
        let finish = if b.hp < 1100.0 { 1.4 } else { 1.0 };
        value += b.hp.min(1100.0) * w * finish;
    }
    Some(value)
}

/// Picks the best Visible artillery aim point among enemy units and buildings.
fn best_arty_target(obs: &BotObservation<'_>) -> Option<(f32, f32, f32)> {
    let mut best: Option<(f32, f32, f32)> = None;
    let candidates = obs
        .enemy_units
        .iter()
        .filter(|e| e.kind != UnitKind::Helicopter)
        .map(|e| (e.x, e.z))
        .chain(
            obs.enemy_buildings
                .iter()
                .filter(|b| b.hp > 0.0 && b.kind != BuildingKind::OilDerrick)
                .map(|b| (b.x, b.z)),
        );
    for (x, z) in candidates {
        if obs.fow_at(x, z) != FowState::Visible {
            continue;
        }
        if let Some(v) = strike_value(obs, x, z) {
            if best.map_or(true, |(_, _, bv)| v > bv) {
                best = Some((x, z, v));
            }
        }
    }
    best
}

impl SupportState {
    /// Credits production must leave untouched this decision (banking for a strike).
    pub fn plan(&mut self, obs: &BotObservation<'_>) -> f32 {
        // Never touch the Factory fund: strikes only once heavy production is running.
        let has_factory = obs
            .my_buildings
            .iter()
            .any(|b| b.kind == BuildingKind::Factory && b.is_complete());
        self.arty_target = if has_factory && obs.tick >= 20 * 330 {
            best_arty_target(obs)
        } else {
            None
        };
        self.smoke_target = if has_factory && obs.economy.smoke_cooldown_sec <= 0.0 {
            best_smoke_target(obs).filter(|t| t.2 >= SMOKE_FIRE_VALUE)
        } else {
            None
        };
        let mut reserve = match self.arty_target {
            Some((_, _, v))
                if v >= ARTY_SAVE_VALUE
                    && obs.economy.artillery_cooldown_sec <= 4.0
                    && obs.economy.credits >= 350.0 =>
            {
                ARTY_COST
            }
            _ => 0.0,
        };
        // (A standing fund cost ~5 Tanks/game: 33.7% vs hof:r5_opus fast. Bank only on a live target.)
        if self.smoke_target.is_some() {
            reserve += SMOKE_COST;
        }
        reserve
    }

    /// Issues the Artillery strike (if any) and Factory dock orders for battered Tanks.
    pub fn act(&mut self, obs: &BotObservation<'_>, out: &mut Vec<PlayerCommand>) {
        let mut credits = obs.economy.credits;
        if let Some((x, z, v)) = self.smoke_target {
            if credits >= SMOKE_COST {
                if std::env::var("OPUS_DEBUG").is_ok() {
                    eprintln!("[opus smoke t={}] ({x:.0},{z:.0}) value={v:.1}", obs.tick / 20);
                }
                credits -= SMOKE_COST;
                out.push(PlayerCommand::SmokeCall { player_id: obs.player_id, x, z });
            }
        }
        // Stalemates: a cheaper bar once both armies have dug in.
        let fire_value = if obs.tick >= 20 * 600 { ARTY_FIRE_VALUE * 0.7 } else { ARTY_FIRE_VALUE };
        if let Some((x, z, v)) = self.arty_target {
            if v >= fire_value
                && obs.economy.artillery_cooldown_sec <= 0.0
                && credits >= ARTY_COST
            {
                if std::env::var("OPUS_DEBUG").is_ok() {
                    eprintln!("[opus arty t={}] ({x:.0},{z:.0}) value={v:.0}", obs.tick / 20);
                }
                out.push(PlayerCommand::ArtilleryCall { player_id: obs.player_id, x, z });
            }
        }

        // Factory docking: 70 HP/s to full beats losing a 400-credit Tank.
        let tick = obs.tick;
        self.docking.retain(|id, sent| {
            obs.my_units.iter().any(|u| {
                u.id == *id
                    && (u.is_docked()
                        || (u.hp < u.max_hp - 1.0 && tick.saturating_sub(*sent) < 20 * 45))
            })
        });
        let factories: Vec<_> = obs
            .my_buildings
            .iter()
            .filter(|b| b.kind == BuildingKind::Factory && b.is_complete())
            .collect();
        if factories.is_empty() {
            return;
        }
        let busy = self.docking.len();
        if busy >= factories.len() {
            return;
        }
        let candidate = obs
            .my_units
            .iter()
            .filter(|u| {
                u.kind == UnitKind::Tank
                    && !u.is_docked()
                    && u.hp < u.max_hp * 0.4
                    && !self.docking.contains_key(&u.id)
            })
            .filter_map(|u| {
                let f = factories
                    .iter()
                    .filter(|f| !f.is_repairing_unit())
                    .min_by(|a, b| {
                        dist_sq(a.x, a.z, u.x, u.z).total_cmp(&dist_sq(b.x, b.z, u.x, u.z))
                    })?;
                let d2 = dist_sq(f.x, f.z, u.x, u.z);
                (d2 < 50.0 * 50.0).then_some((u.id, f.id, d2))
            })
            .min_by(|a, b| a.2.total_cmp(&b.2));
        if let Some((uid, fid, _)) = candidate {
            if std::env::var("OPUS_DEBUG").is_ok() {
                eprintln!("[opus dock t={}] tank {uid} -> factory {fid}", tick / 20);
            }
            self.docking.insert(uid, tick);
            out.push(PlayerCommand::RepairAtBuilding {
                player_id: obs.player_id,
                unit_ids: vec![uid],
                building_id: fid,
                shift_queue: false,
            });
        }
    }

    /// Removes docking Tanks from every other order (any new order would eject / divert them).
    pub fn shield_docking(&self, cmds: &mut Vec<PlayerCommand>) {
        if self.docking.is_empty() {
            return;
        }
        cmds.retain_mut(|c| {
            let ids = match c {
                PlayerCommand::Move { unit_ids, .. }
                | PlayerCommand::FormationMove { unit_ids, .. }
                | PlayerCommand::AttackMove { unit_ids, .. }
                | PlayerCommand::AttackEntity { unit_ids, .. }
                | PlayerCommand::Stop { unit_ids, .. } => unit_ids,
                _ => return true,
            };
            ids.retain(|id| !self.docking.contains_key(id));
            !ids.is_empty()
        });
    }
}

/// Copy of `obs` with `reserve` credits hidden from production (banking for an Artillery strike).
pub fn with_reserve<'a>(obs: &BotObservation<'a>, reserve: f32) -> BotObservation<'a> {
    let mut economy = obs.economy;
    economy.credits = (economy.credits - reserve).max(0.0);
    BotObservation {
        tick: obs.tick,
        player_id: obs.player_id,
        team_id: obs.team_id,
        team_count: obs.team_count,
        map_width: obs.map_width,
        map_height: obs.map_height,
        terrain: obs.terrain,
        fow_grid: obs.fow_grid,
        fow_w: obs.fow_w,
        fow_h: obs.fow_h,
        economy,
        my_units: obs.my_units.clone(),
        ally_units: obs.ally_units.clone(),
        enemy_units: obs.enemy_units.clone(),
        my_buildings: obs.my_buildings.clone(),
        ally_buildings: obs.ally_buildings.clone(),
        enemy_buildings: obs.enemy_buildings.clone(),
        civilian_buildings: obs.civilian_buildings.clone(),
        oil_derricks: obs.oil_derricks.clone(),
        visible_scrap: obs.visible_scrap.clone(),
        smoke_clouds: obs.smoke_clouds.clone(),
        team_pings: obs.team_pings.clone(),
    }
}
