//! Priority-aware command buffer with exact APM side-effect gating.
//!
//! Ensures tactical memory (`pending_build`, `reloading_helis`, `rallied_buildings`,
//! `last_order_tick`) is ONLY updated for commands actually admitted by [`ApmLimiter`].

use rts_sim::PlayerCommand;

use crate::apm::{ApmLimiter, CommandPriority};
use super::tactics::{PendingBuild, TacticalMemory};

/// Side effect applied to [`TacticalMemory`] only if the paired command is admitted.
#[derive(Debug, Clone)]
pub enum CmdEffect {
    None,
    PendingBuild(PendingBuild, u32),
    ReloadHelis(Vec<u32>),
    RallyBuilding(u32),
    UnitOrders(Vec<u32>),
    InfGroup(Vec<u32>),
    TankGroup(Vec<u32>),
    EngRole(u32, EngRole),
}

/// What a friendly Engineer was last ordered to do (used to preempt scrap salvage for urgent repair/build).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EngRole {
    Build,
    Repair,
    Salvage,
    CaptureDerrick,
    Retreat,
    Stage,
    AutoMode,
}

#[derive(Debug, Clone)]
pub struct PendingCmd {
    pub priority: CommandPriority,
    pub sub_prio: u8,
    pub effect: CmdEffect,
    pub cmd: PlayerCommand,
}

/// Collects candidate commands tagged with priority and deferred memory side effects.
#[derive(Debug, Default)]
pub struct CmdQueue {
    items: Vec<PendingCmd>,
}

impl CmdQueue {
    pub fn new() -> Self {
        Self { items: Vec::new() }
    }

    #[inline]
    pub fn push(&mut self, priority: CommandPriority, effect: CmdEffect, cmd: PlayerCommand) {
        self.push_sub(priority, 128, effect, cmd);
    }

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

    /// Stable-sorts by `(priority, sub_prio)`, admits up to `apm.available_budget(tick)`,
    /// and applies deferred [`CmdEffect`]s ONLY for admitted commands.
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
        let dropped = total - take_n;

        let mut to_admit = Vec::with_capacity(take_n);
        let mut effects = Vec::with_capacity(take_n);
        for item in self.items.into_iter().take(take_n) {
            effects.push(item.effect);
            to_admit.push((item.priority, item.cmd));
        }

        let admitted = apm.admit_prioritized(tick, to_admit);
        // Count the candidates filtered out before calling `admit_prioritized`.
        apm.total_dropped += dropped as u64;

        for eff in effects.into_iter().take(admitted.len()) {
            match eff {
                CmdEffect::None => {}
                CmdEffect::PendingBuild(pb, eng_id) => {
                    mem.pending_build = Some(pb);
                    mem.last_order_tick.insert(eng_id, tick);
                    mem.eng_roles.insert(eng_id, EngRole::Build);
                }
                CmdEffect::ReloadHelis(ids) => {
                    for id in ids {
                        mem.reloading_helis.insert(id);
                        mem.last_order_tick.insert(id, tick);
                    }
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
                CmdEffect::InfGroup(ids) => {
                    for id in ids {
                        mem.last_order_tick.insert(id, tick);
                    }
                    mem.last_inf_group_cmd_tick = tick;
                }
                CmdEffect::TankGroup(ids) => {
                    for id in ids {
                        mem.last_order_tick.insert(id, tick);
                    }
                    mem.last_tank_group_cmd_tick = tick;
                }
                CmdEffect::EngRole(eid, role) => {
                    mem.eng_roles.insert(eid, role);
                    mem.last_order_tick.insert(eid, tick);
                }
            }
        }

        admitted
    }
}
