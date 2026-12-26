//! Priority-aware command queue with APM-gated memory side effects.
//!
//! Ensures tactical memory (`pending_build`, `reloading_helis`, `docking_tanks`,
//! `rallied_buildings`, `last_order_tick`, pings, support timers) is ONLY mutated
//! when the paired command is actually admitted by [`ApmLimiter`].

use rts_sim::PlayerCommand;

use crate::apm::{ApmLimiter, CommandPriority};

use super::memory::{
    EngRole, HeliRole, InfRole, PendingBuild, StrategicMode, TacticalMemory, TankRole,
};

/// Deferred state update applied only if its command passes the 80 APM / 6 burst gate.
#[derive(Debug, Clone)]
pub enum CmdEffect {
    None,
    PendingBuild(PendingBuild, u32),
    RallyBuilding(u32),
    UnitOrders(Vec<u32>),
    EngRole(u32, EngRole, Option<u32>),
    InfOrders(Vec<u32>, Option<InfRole>),
    TankOrders(Vec<u32>, Option<TankRole>, Option<(f32, f32)>),
    TankDock(u32),
    HeliOrders(Vec<u32>, Option<HeliRole>),
    HeliReload(Vec<u32>),
    ArtillerySent,
    SmokeSent,
    PingSent,
    TransportLaunch { heli_id: u32, drop_pos: (f32, f32) },
    ModeShift(StrategicMode),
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
    match eff {
        CmdEffect::None => {}
        CmdEffect::PendingBuild(pb, eng_id) => {
            mem.pending_build = Some(pb);
            mem.last_order_tick.insert(eng_id, tick);
            mem.eng_roles.insert(eng_id, EngRole::Build);
        }
        CmdEffect::RallyBuilding(bid) => {
            if !mem.rallied_buildings.contains(&bid) {
                mem.rallied_buildings.push(bid);
            }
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
        CmdEffect::InfOrders(ids, role) => {
            for id in ids {
                mem.last_order_tick.insert(id, tick);
                if let Some(r) = role {
                    mem.inf_roles.insert(id, r);
                }
            }
        }
        CmdEffect::TankOrders(ids, role, aim) => {
            for id in ids {
                mem.last_order_tick.insert(id, tick);
                if let Some(r) = role {
                    mem.tank_roles.insert(id, r);
                }
                if let Some(pt) = aim {
                    mem.tank_aim.insert(id, pt);
                }
            }
        }
        CmdEffect::TankDock(tid) => {
            mem.docking_tanks.insert(tid, tick);
            mem.tank_roles.insert(tid, TankRole::Docking);
            mem.last_order_tick.insert(tid, tick);
        }
        CmdEffect::HeliOrders(ids, role) => {
            for id in ids {
                mem.last_order_tick.insert(id, tick);
                if let Some(r) = role {
                    mem.heli_roles.insert(id, r);
                }
            }
        }
        CmdEffect::HeliReload(ids) => {
            for id in ids {
                mem.reloading_helis.insert(id);
                mem.heli_roles.insert(id, HeliRole::Reload);
                mem.last_order_tick.insert(id, tick);
            }
        }
        CmdEffect::ArtillerySent => {
            mem.last_arty_tick = tick;
            mem.arty_save_until = 0;
            if let PlayerCommand::ArtilleryCall { x, z, .. } = cmd {
                mem.last_arty_pos = Some((*x, *z));
            }
        }
        CmdEffect::SmokeSent => {
            mem.last_smoke_tick = tick;
        }
        CmdEffect::PingSent => {
            mem.last_ping_tick = tick;
        }
        CmdEffect::TransportLaunch { heli_id, drop_pos } => {
            mem.transport_drop.insert(heli_id, drop_pos);
            mem.heli_roles.insert(heli_id, HeliRole::Transport);
            mem.last_transport_tick = tick;
            mem.last_order_tick.insert(heli_id, tick);
        }
        CmdEffect::ModeShift(mode) => {
            mem.mode = mode;
            mem.mode_since_tick = tick;
        }
    }
}
