//! Exclusive `UnitId -> LieutenantId` roster & lifecycle manager.

use std::collections::{BTreeMap, BTreeSet};

use rts_sim::types::UnitKind;

use crate::competitors::carbon_med::interface::{
    Directive, Lieutenant, LieutenantId, LieutenantReport, OrderFeedback,
};
use crate::competitors::carbon_med::lieutenants::LieutenantState;
use crate::observe::BotObservation;

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct RosterEntrySnapshot {
    pub id: LieutenantId,
    pub lt: LieutenantState,
    pub directive: Directive,
    pub assigned_units: Vec<u32>,
    pub feedback: OrderFeedback,
    pub last_report: Option<LieutenantReport>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct RosterSnapshot {
    pub next_id: u32,
    pub entries: Vec<RosterEntrySnapshot>,
    pub owner_map: BTreeMap<u32, LieutenantId>,
}

/// Entry stored for each active spawned Lieutenant.
pub struct RosterEntry {
    pub id: LieutenantId,
    pub role: &'static str,
    pub lt: Box<dyn Lieutenant>,
    pub directive: Directive,
    pub assigned_units: Vec<u32>,
    pub feedback: OrderFeedback,
    pub last_report: Option<LieutenantReport>,
}

/// Manages active Lieutenants and enforces exclusive unit ownership across them.
pub struct LieutenantRoster {
    next_id: u32,
    entries: BTreeMap<LieutenantId, RosterEntry>,
    owner_map: BTreeMap<u32, LieutenantId>,
}

impl Default for LieutenantRoster {
    fn default() -> Self {
        Self::new()
    }
}

impl LieutenantRoster {
    pub fn new() -> Self {
        Self {
            next_id: 1,
            entries: BTreeMap::new(),
            owner_map: BTreeMap::new(),
        }
    }

    /// Spawns a new Lieutenant with an initial directive and returns its unique handle.
    pub fn spawn(&mut self, lt: Box<dyn Lieutenant>, directive: Directive) -> LieutenantId {
        let id = LieutenantId(self.next_id);
        self.next_id = self.next_id.wrapping_add(1).max(1);
        let role = lt.role_name();
        self.entries.insert(
            id,
            RosterEntry {
                id,
                role,
                lt,
                directive,
                assigned_units: Vec::new(),
                feedback: OrderFeedback::default(),
                last_report: None,
            },
        );
        id
    }

    /// Removes a Lieutenant and returns its previously assigned units as unassigned.
    pub fn disband(&mut self, id: LieutenantId, tick: u32) -> Vec<u32> {
        let Some(mut entry) = self.entries.remove(&id) else {
            return Vec::new();
        };
        let released = std::mem::take(&mut entry.assigned_units);
        if !released.is_empty() {
            entry.lt.on_units_removed(&released, tick);
            for &uid in &released {
                if self.owner_map.get(&uid) == Some(&id) {
                    self.owner_map.remove(&uid);
                }
            }
        }
        released
    }

    /// Reconciles roster ownership against currently alive `obs.my_units`, notifying
    /// Lieutenants when units die or vanish.
    pub fn prune_dead(&mut self, obs: &BotObservation<'_>) {
        let alive: BTreeSet<u32> = obs.my_units.iter().map(|u| u.id).collect();
        let mut dead_by_lt: BTreeMap<LieutenantId, Vec<u32>> = BTreeMap::new();
        let mut dead_ids = Vec::new();
        for (&uid, &lid) in &self.owner_map {
            if !alive.contains(&uid) {
                dead_ids.push(uid);
                dead_by_lt.entry(lid).or_default().push(uid);
            }
        }
        for uid in dead_ids {
            self.owner_map.remove(&uid);
        }
        for (lid, removed) in dead_by_lt {
            if let Some(entry) = self.entries.get_mut(&lid) {
                entry.assigned_units.retain(|uid| !removed.contains(uid));
                entry.lt.on_units_removed(&removed, obs.tick);
            }
        }
    }

    /// Assigns `unit_id` exclusively to `target_id` (transferring away from any previous owner).
    pub fn assign(&mut self, unit_id: u32, target_id: LieutenantId, tick: u32) -> bool {
        if !self.entries.contains_key(&target_id) {
            return false;
        }
        if let Some(&prev) = self.owner_map.get(&unit_id) {
            if prev == target_id {
                return true;
            }
            if let Some(prev_entry) = self.entries.get_mut(&prev) {
                prev_entry.assigned_units.retain(|&u| u != unit_id);
                prev_entry.lt.on_units_removed(&[unit_id], tick);
            }
        }
        self.owner_map.insert(unit_id, target_id);
        if let Some(entry) = self.entries.get_mut(&target_id) {
            if !entry.assigned_units.contains(&unit_id) {
                entry.assigned_units.push(unit_id);
                entry.lt.on_units_assigned(&[unit_id], tick);
            }
        }
        true
    }

    /// Batch-assigns multiple units exclusively to `target_id`.
    pub fn assign_many(&mut self, unit_ids: &[u32], target_id: LieutenantId, tick: u32) {
        for &uid in unit_ids {
            self.assign(uid, target_id, tick);
        }
    }

    /// Updates a Lieutenant's current [`Directive`].
    pub fn set_directive(&mut self, id: LieutenantId, directive: Directive) {
        if let Some(entry) = self.entries.get_mut(&id) {
            entry.directive = directive;
        }
    }

    /// Returns the owning Lieutenant for `unit_id`, if any.
    pub fn owner_of(&self, unit_id: u32) -> Option<LieutenantId> {
        self.owner_map.get(&unit_id).copied()
    }

    /// Lists alive owned units of `kind` that are not currently assigned to any Lieutenant.
    pub fn unassigned_of_kind(&self, obs: &BotObservation<'_>, kind: UnitKind) -> Vec<u32> {
        obs.my_units
            .iter()
            .filter(|u| u.kind == kind && !self.owner_map.contains_key(&u.id))
            .map(|u| u.id)
            .collect()
    }

    /// Lists all alive owned unit IDs currently assigned to `id`.
    pub fn units_of(&self, id: LieutenantId) -> &[u32] {
        self.entries
            .get(&id)
            .map_or(&[], |e| e.assigned_units.as_slice())
    }

    /// Lists how many units of `kind` are assigned to `id`.
    pub fn count_kind(&self, obs: &BotObservation<'_>, id: LieutenantId, kind: UnitKind) -> usize {
        let Some(entry) = self.entries.get(&id) else {
            return 0;
        };
        entry
            .assigned_units
            .iter()
            .filter(|&&uid| obs.my_units.iter().any(|u| u.id == uid && u.kind == kind))
            .count()
    }

    /// Finds the first spawned Lieutenant matching `role`.
    pub fn find_by_role(&self, role: &str) -> Option<LieutenantId> {
        self.entries.values().find(|e| e.role == role).map(|e| e.id)
    }

    /// Returns all active Lieutenant IDs in deterministic order.
    pub fn ids(&self) -> Vec<LieutenantId> {
        self.entries.keys().copied().collect()
    }

    /// Reads the latest report submitted by `id`.
    pub fn report(&self, id: LieutenantId) -> Option<&LieutenantReport> {
        self.entries.get(&id).and_then(|e| e.last_report.as_ref())
    }

    /// Mutable access to entries (used by `Competitor::think_observation`).
    pub fn entries_mut(&mut self) -> impl Iterator<Item = &mut RosterEntry> {
        self.entries.values_mut()
    }

    /// Delivers feedback to a specific Lieutenant for the next tick.
    pub fn push_feedback(&mut self, id: LieutenantId, feedback: OrderFeedback) {
        if let Some(entry) = self.entries.get_mut(&id) {
            entry.feedback = feedback;
        }
    }

    pub fn to_snapshot(&self) -> RosterSnapshot {
        RosterSnapshot {
            next_id: self.next_id,
            entries: self
                .entries
                .values()
                .map(|e| RosterEntrySnapshot {
                    id: e.id,
                    lt: e.lt.to_state(),
                    directive: e.directive.clone(),
                    assigned_units: e.assigned_units.clone(),
                    feedback: e.feedback.clone(),
                    last_report: e.last_report.clone(),
                })
                .collect(),
            owner_map: self.owner_map.clone(),
        }
    }

    pub fn from_snapshot(snap: RosterSnapshot) -> Self {
        let entries = snap
            .entries
            .into_iter()
            .map(|e| {
                let lt = e.lt.into_boxed();
                let role = lt.role_name();
                let mut last_report = e.last_report;
                if let Some(ref mut r) = last_report {
                    r.role = role;
                }
                (
                    e.id,
                    RosterEntry {
                        id: e.id,
                        role,
                        lt,
                        directive: e.directive,
                        assigned_units: e.assigned_units,
                        feedback: e.feedback,
                        last_report,
                    },
                )
            })
            .collect();
        Self {
            next_id: snap.next_id,
            entries,
            owner_map: snap.owner_map,
        }
    }

    /// Returns `(total_mapped, total_in_entries)` for invariant unit tests.
    #[cfg(test)]
    pub fn ownership_counts(&self) -> (usize, usize) {
        let in_entries: usize = self.entries.values().map(|e| e.assigned_units.len()).sum();
        (self.owner_map.len(), in_entries)
    }
}
