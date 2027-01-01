//! Factory docking: battered Tanks are repaired to full for a fraction of their price.

use std::collections::BTreeMap;

use rts_sim::types::{BuildingKind, PlayerCommand, UnitKind};

use super::geom::*;
use super::memory::TacticalMemory;
use crate::observe::{BotObservation, ObservedUnit};

/// Tanks this close to a Factory dock for repair.
const DOCK_R: f32 = 50.0;
/// Badly hurt Tanks of an army at the midfield or on the attack come from this far.
const FRONT_R: f32 = 150.0;
/// Health share below which they leave the front.
const FRONT_HP: f32 = 0.5;

#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct SupportState {
    /// Tanks heading to / docked inside a Factory for repair (`id -> tick sent`).
    pub docking: BTreeMap<u32, u32>,
}

impl SupportState {
    /// Sends the nearest battered Tank to a free Factory: 50 HP/s to full beats losing 400 credits.
    /// Between fights even lightly damaged reserve Tanks go: a full repair costs 25% of a new one.
    pub fn dock_tanks(&mut self, obs: &BotObservation<'_>, mem: &TacticalMemory, out: &mut Vec<PlayerCommand>) {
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
        // One may drive up while another is being repaired: the way from the front is long.
        let far = mem.creeping || !mem.committed_attackers.is_empty();
        if self.docking.len() >= factories().count() + far as usize {
            return;
        }
        let quiet = !enemy_fighters(obs).any(|e| within(e, mem.home(obs), 75.0));
        let worn = |u: &ObservedUnit| {
            let share = if quiet && !mem.is_attacker(u.id) { mem.params.dock_hp } else if far { FRONT_HP } else { 0.4 };
            !u.is_docked() && u.hp < u.max_hp * share
        };
        let candidates = of_kind(&obs.my_units, UnitKind::Tank)
            .filter(|u| worn(u) && !self.docking.contains_key(&u.id))
            .filter_map(|u| {
                let f = nearest(factories().filter(|f| far || !f.is_repairing_unit()), u)?;
                let hurt = far && u.hp < u.max_hp * FRONT_HP;
                within(f, u, if hurt { FRONT_R } else { DOCK_R }).then_some((u.id, f.id, d2(f, u)))
            });
        if let Some((unit, building_id, _)) = best(candidates, |c| c.2) {
            self.docking.insert(unit, tick);
            let (player_id, unit_ids, shift_queue) = (obs.player_id, vec![unit], false);
            out.push(PlayerCommand::RepairAtBuilding { player_id, unit_ids, building_id, shift_queue });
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
