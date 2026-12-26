//! Army upkeep around the fighting: Tank repair docking and off-map artillery.

use rts_sim::types::{BuildingKind, FowState, UnitKind};

use crate::apm::CommandPriority;
use crate::observe::{BotObservation, ObservedUnit};

use super::army::Army;
use super::micro::{nearest, step};
use super::orders::{dist, Orders};

/// Tanks below this HP fraction dock in a Factory.
const DOCK_HP: f32 = 0.45;
/// A Tank due for repair reverses, rather than turns, while an enemy Tank is this close.
const BACK_OFF: f32 = 34.0;

impl Army {
    /// Hurt Tanks dock in an idle Factory (50 HP/s) and rejoin the strike once healed.
    pub(super) fn docking(&mut self, obs: &BotObservation<'_>, orders: &mut Orders) {
        let factories: Vec<_> = obs
            .my_buildings
            .iter()
            .filter(|b| b.kind == BuildingKind::Factory && b.is_complete())
            .collect();
        let tanks: Vec<&ObservedUnit> = obs
            .my_units
            .iter()
            .filter(|u| u.kind == UnitKind::Tank)
            .collect();
        let striking = !self.strike.is_empty();
        let mut rejoin = Vec::new();
        self.healing.retain(|id| {
            let Some(t) = tanks.iter().find(|t| t.id == *id) else {
                return false;
            };
            let healed = !t.is_docked() && t.hp >= t.max_hp * 0.97;
            if healed && striking {
                rejoin.push(*id);
            }
            !healed && !factories.is_empty()
        });
        self.strike.extend(rejoin);
        if factories.is_empty() {
            return;
        }
        // Worst hurt first; one patient per Factory.
        let mut hurt: Vec<&&ObservedUnit> = tanks
            .iter()
            .filter(|t| !t.is_docked() && t.hp < t.max_hp * DOCK_HP && !self.healing.contains(&t.id))
            .collect();
        hurt.sort_by(|a, b| a.hp.total_cmp(&b.hp));
        for t in hurt {
            if self.healing.len() >= factories.len() {
                break;
            }
            let Some(f) = factories
                .iter()
                .filter(|f| !f.is_repairing_unit())
                .min_by(|a, b| dist(a.x, a.z, t.x, t.z).total_cmp(&dist(b.x, b.z, t.x, t.z)))
            else {
                break;
            };
            if dist(f.x, f.z, t.x, t.z) < 170.0 {
                self.healing.insert(t.id);
            }
        }
        for t in &tanks {
            if self.healing.contains(&t.id) && !t.is_docked() {
                // Turning for home in front of their guns shows the rear: back off first.
                if let Some((a, _)) = nearest(obs, t.x, t.z, BACK_OFF, |e| e.kind == UnitKind::Tank) {
                    let (x, z) = step(t.x, t.z, a.x, a.z, -11.0);
                    orders.move_to(obs, CommandPriority::CriticalSurvival, &[*t], x, z);
                } else if let Some(f) = factories
                    .iter()
                    .min_by(|a, b| dist(a.x, a.z, t.x, t.z).total_cmp(&dist(b.x, b.z, t.x, t.z)))
                {
                    orders.dock(obs, &[*t], f.id);
                }
            }
        }
    }

    /// Spend idle cash on an off-map strike against a dug-in cluster we can see.
    pub(super) fn artillery(&mut self, obs: &BotObservation<'_>, orders: &mut Orders) {
        if obs.economy.artillery_cooldown_sec > 0.0
            || obs.economy.credits < 1800.0
            || obs.tick < self.last_strike_call + 400
            || !obs
                .my_buildings
                .iter()
                .any(|b| b.kind == BuildingKind::Factory && b.is_complete())
        {
            return;
        }
        let mut best: Option<(f32, f32, f32)> = None;
        for c in &obs.enemy_units {
            if c.kind == UnitKind::Engineer || obs.fow_at(c.x, c.z) != FowState::Visible {
                continue;
            }
            let score: f32 = obs
                .enemy_units
                .iter()
                .filter(|e| dist(e.x, e.z, c.x, c.z) < 5.0)
                .map(|e| match e.kind {
                    UnitKind::Infantry if e.is_fortified() || !e.is_moving() => 1.0,
                    UnitKind::Tank if !e.is_moving() => 2.5,
                    _ => 0.0,
                })
                .sum();
            let safe = obs
                .my_units
                .iter()
                .all(|u| dist(u.x, u.z, c.x, c.z) > 16.0);
            if safe && score >= 5.0 && best.is_none_or(|b| score > b.2) {
                best = Some((c.x, c.z, score));
            }
        }
        if let Some((x, z, _)) = best {
            orders.artillery(obs, x, z);
            self.last_strike_call = obs.tick;
        }
    }
}
