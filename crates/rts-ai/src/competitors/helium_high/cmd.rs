//! Priority-aware command queue with APM-gated memory side effects.
//!
//! Ensures tactical memory (`pending_build`, `reloading_helis`, `docking_tanks`,
//! `rallied_buildings`, `last_order_tick`, pings, support timers) is ONLY mutated
//! when the paired command is actually admitted by [`ApmLimiter`].

use rts_sim::PlayerCommand;

use crate::apm::{ApmLimiter, CommandPriority};

use super::memory::{EngRole, PendingBuild, TacticalMemory, TankRole};

/// Deferred state update applied only if its command passes the 80 APM / 6 burst gate.
#[derive(Debug, Clone)]
pub enum CmdEffect {
    None,
    PendingBuild(PendingBuild, u32),
    RallyBuilding(u32, (f32, f32)),
    UnitOrders(Vec<u32>),
    EngRole(u32, EngRole, Option<u32>),
    InfGroupMove(Vec<u32>),
    TankOrders(Vec<u32>, Option<TankRole>),
    TankGroupMove(Vec<u32>, Option<TankRole>),
    TankFocus(Vec<u32>),
    TankDock(u32),
    HeliReload(Vec<u32>),
    ArtillerySent,
    PingSent(u32),
    TransportLaunch { heli_id: u32, drop_pos: (f32, f32) },
    TransportDone(u32),
}

/// Candidate command awaiting priority sort and APM admission.
#[derive(Debug, Clone)]
pub struct PendingCmd {
    pub priority: CommandPriority,
    pub sub_prio: u8,
    pub effect: CmdEffect,
    pub cmd: PlayerCommand,
}

/// Collects candidate commands for a single decision tick.
#[derive(Debug, Default)]
pub struct CmdQueue {
    items: Vec<PendingCmd>,
}

impl CmdQueue {
    /// Creates an empty command buffer.
    pub fn new() -> Self {
        Self { items: Vec::new() }
    }

    /// Enqueues a command with default intra-tier ordering (`sub_prio = 128`).
    #[inline]
    pub fn push(&mut self, priority: CommandPriority, effect: CmdEffect, cmd: PlayerCommand) {
        self.push_sub(priority, 128, effect, cmd);
    }

    /// Enqueues a command with explicit intra-tier priority (smaller fires first).
    #[inline]
    pub fn push_sub(
        &mut self,
        priority: CommandPriority,
        sub_prio: u8,
        effect: CmdEffect,
        cmd: PlayerCommand,
    ) {
        self.items.push(PendingCmd {
            priority,
            sub_prio,
            effect,
            cmd,
        });
    }

    /// True if a `BuildOrder` for `eng_id` is already queued in this tick's buffer.
    #[inline]
    pub fn has_build_order_for(&self, eng_id: u32) -> bool {
        self.items
            .iter()
            .any(|it| matches!(it.effect, CmdEffect::PendingBuild(_, id) if id == eng_id))
    }

    /// Sorts by `(priority, sub_prio)`, admits up to the remaining APM budget, and
    /// applies side effects strictly for admitted commands.
    pub fn flush(
        mut self,
        tick: u32,
        apm: &mut ApmLimiter,
        mem: &mut TacticalMemory,
    ) -> Vec<PlayerCommand> {
        if self.items.is_empty() {
            return Vec::new();
        }
        self.items.sort_by_key(|it| (it.priority, it.sub_prio));

        let budget = apm.available_budget(tick);
        let total = self.items.len();
        let take_n = budget.min(total);
        let pre_dropped = total - take_n;

        let mut to_admit = Vec::with_capacity(take_n);
        let mut effects = Vec::with_capacity(take_n);
        for item in self.items.into_iter().take(take_n) {
            effects.push(item.effect);
            to_admit.push((item.priority, item.cmd));
        }

        let admitted = apm.admit_prioritized(tick, to_admit);
        apm.total_dropped += pre_dropped as u64;

        for (eff, cmd) in effects.into_iter().zip(admitted.iter()) {
            apply_effect(eff, cmd, tick, mem);
        }
        admitted
    }
}

/// Applies a single admitted command's deferred memory mutation.
fn apply_effect(eff: CmdEffect, cmd: &PlayerCommand, tick: u32, mem: &mut TacticalMemory) {
    if matches!(cmd, PlayerCommand::QueueUnit { kind: rts_sim::types::UnitKind::Engineer, .. }) {
        mem.eng_queued_ticks.push(tick);
    }
    match eff {
        CmdEffect::None => {}
        CmdEffect::PendingBuild(pb, eng_id) => {
            mem.pending_build = Some(pb);
            mem.last_order_tick.insert(eng_id, tick);
            mem.eng_roles.insert(eng_id, EngRole::Build);
            mem.eng_targets.remove(&eng_id); // Free any Derrick this builder previously claimed!
        }
        CmdEffect::RallyBuilding(bid, pos) => {
            if !mem.rallied_buildings.contains(&bid) {
                mem.rallied_buildings.push(bid);
            }
            mem.last_rally_pos = Some(pos);
            mem.last_rally_refresh_tick = tick;
        }
        CmdEffect::UnitOrders(ids) => {
            for id in ids {
                mem.last_order_tick.insert(id, tick);
            }
        }
        CmdEffect::EngRole(eid, role, target_bldg) => {
            mem.eng_roles.insert(eid, role);
            mem.last_order_tick.insert(eid, tick);
            if let Some(bid) = target_bldg {
                mem.eng_targets.insert(eid, bid);
            } else {
                mem.eng_targets.remove(&eid);
            }
        }
        CmdEffect::InfGroupMove(ids) => {
            mem.last_inf_group_tick = tick;
            for id in ids {
                mem.last_order_tick.insert(id, tick);
            }
        }
        CmdEffect::TankOrders(ids, role) => {
            for id in ids {
                mem.last_order_tick.insert(id, tick);
                if let Some(r) = role {
                    mem.tank_roles.insert(id, r);
                }
            }
        }
        CmdEffect::TankGroupMove(ids, role) => {
            mem.last_tank_group_tick = tick;
            for id in ids {
                mem.last_order_tick.insert(id, tick);
                if let Some(r) = role {
                    mem.tank_roles.insert(id, r);
                }
            }
        }
        CmdEffect::TankFocus(ids) => {
            mem.last_focus_tick = tick;
            for id in ids {
                mem.last_order_tick.insert(id, tick);
            }
        }
        CmdEffect::TankDock(tid) => {
            mem.docking_tanks.insert(tid, tick);
            mem.tank_roles.insert(tid, TankRole::Docking);
            mem.last_order_tick.insert(tid, tick);
        }
        CmdEffect::HeliReload(ids) => {
            for id in ids {
                mem.reloading_helis.insert(id);
                mem.last_order_tick.insert(id, tick);
            }
        }
        CmdEffect::ArtillerySent => {
            mem.last_arty_tick = tick;
            mem.arty_save_until = 0;
        }
        CmdEffect::PingSent(scrap_id) => {
            mem.last_ping_tick = tick;
            if scrap_id != 0 {
                mem.last_ping_scrap_id = scrap_id;
            }
        }
        CmdEffect::TransportLaunch { heli_id, drop_pos } => {
            mem.transport_drop.insert(heli_id, drop_pos);
            mem.last_transport_tick = tick;
            mem.last_order_tick.insert(heli_id, tick);
        }
        CmdEffect::TransportDone(heli_id) => {
            mem.transport_drop.remove(&heli_id);
            mem.last_order_tick.insert(heli_id, tick);
        }
    }
}
