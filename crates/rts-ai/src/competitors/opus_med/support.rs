//! Factory docking: battered Tanks are repaired to full for a fraction of their price.

use std::collections::BTreeMap;

use rts_sim::types::{BuildingKind, UnitKind};
use rts_sim::PlayerCommand;

use super::geom::*;
use super::memory::TacticalMemory;
use crate::observe::{BotObservation, ObservedUnit};

#[derive(Debug, Clone, Default)]
pub struct SupportState {
    /// Tanks heading to / docked inside a Factory for repair (`id -> tick sent`).
    pub docking: BTreeMap<u32, u32>,
}

impl SupportState {
    /// Sends the nearest battered Tank to a free Factory: 70 HP/s to full beats losing 400 credits.
    /// Between fights even lightly damaged reserve Tanks go: a full repair costs 18% of a new one.
    pub fn dock_tanks(
        &mut self,
        obs: &BotObservation<'_>,
        mem: &TacticalMemory,
        out: &mut Vec<PlayerCommand>,
    ) {
        let tick = obs.tick;
        self.docking.retain(|id, sent| {
            obs.my_units.iter().any(|u| {
                u.id == *id
                    && (u.is_docked() || (u.hp < u.max_hp - 1.0 && tick.saturating_sub(*sent) < 20 * 45))
            })
        });
        let factories = || {
            obs.my_buildings.iter().filter(|b| b.kind == BuildingKind::Factory && b.is_complete())
        };
        if self.docking.len() >= factories().count() {
            return;
        }
        let quiet = !enemy_fighters(obs).any(|e| within(e, mem.home(obs), 75.0));
        let worn = |u: &ObservedUnit| {
            let share = if quiet && !mem.is_attacker(u.id) { mem.params.dock_hp } else { 0.4 };
            !u.is_docked() && u.hp < u.max_hp * share
        };
        let candidates = of_kind(&obs.my_units, UnitKind::Tank)
            .filter(|u| worn(u) && !self.docking.contains_key(&u.id))
            .filter_map(|u| {
                let f = nearest(factories().filter(|f| !f.is_repairing_unit()), u)?;
                within(f, u, 50.0).then_some((u.id, f.id, d2(f, u)))
            });
        if let Some((unit, building_id, _)) = best(candidates, |c| c.2) {
            self.docking.insert(unit, tick);
            out.push(PlayerCommand::RepairAtBuilding {
                player_id: obs.player_id,
                unit_ids: vec![unit],
                building_id,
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
                | PlayerCommand::AttackEntity { unit_ids, .. }
                | PlayerCommand::Stop { unit_ids, .. } => unit_ids,
                _ => return true,
            };
            ids.retain(|id| !self.docking.contains_key(id));
            !ids.is_empty()
        });
    }
}
