//! Game plans for Gemini Helium High (`helium_high`).
//! The arena or match picks one; see `crate::plan`.
//! `IronLine` preserves the bot's pre-Round-28 play exactly.

use crate::plan::Plan;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Playbook {
    /// Barracks -> Factory -> combined-arms Tank line with spotters and flank wings.
    #[default]
    IronLine,
    /// Mass Barracks, fortified Bazookas, Civilian garrisons, and early off-map Artillery.
    Bastion,
    /// Barracks + mass Engineers/Infantry raid outer Derricks with two flanking packs; no front line.
    OilRaids,
}

pub const PLANS: &[Plan] = &[
    Plan {
        name: "iron_line",
        summary: "Barracks into fast Factory, stealth spotters, and a combined-arms tank line",
    },
    Plan {
        name: "bastion",
        summary: "Mass barracks, fortified bazookas, and early artillery break waves before pushing",
    },
    Plan {
        name: "oil_raids",
        summary: "Infantry core guards base while split flank packs raid oil derricks, then collapse",
    },
];

impl Playbook {
    /// Converts a plan index (matching [`PLANS`]) into a [`Playbook`].
    pub fn from_index(plan: usize) -> Self {
        [Self::IronLine, Self::Bastion, Self::OilRaids]
            .get(plan)
            .copied()
            .unwrap_or_default()
    }

    /// Thought tag emitted on the first tick of a match so players can read the plan.
    pub fn thought_tag(self) -> &'static str {
        match self {
            Self::IronLine => "plan_iron_line",
            Self::Bastion => "plan_bastion",
            Self::OilRaids => "plan_oil_raids",
        }
    }
}

// --- Shared helpers for new plans (`Bastion`, `OilRaids`); `IronLine` does not call these. ---

use rts_sim::types::{BuildingKind, PlayerCommand, UnitKind};

use crate::apm::CommandPriority;
use crate::observe::{BotObservation, ObservedUnit};

use super::cmd::{CmdEffect, CmdQueue};
use super::intel::safe_staging_point;
use super::memory::{PendingBuild, TacticalMemory};

/// Counts own buildings of `kind` (complete or under construction).
#[inline]
pub fn count_b(obs: &BotObservation<'_>, kind: BuildingKind) -> usize {
    obs.my_buildings.iter().filter(|b| b.kind == kind).count()
}

/// Counts live own units of `kind`.
#[inline]
pub fn count_u(obs: &BotObservation<'_>, kind: UnitKind) -> usize {
    obs.my_units.iter().filter(|u| u.kind == kind).count()
}

/// Picks the closest non-docked, non-garrisoned Engineer to home for building placement.
pub fn pick_builder(obs: &BotObservation<'_>, mem: &TacticalMemory) -> Option<ObservedUnit> {
    let (hx, hz) = mem.home(obs);
    obs.my_units
        .iter()
        .filter(|u| u.kind == UnitKind::Engineer && !u.is_docked() && !u.is_garrisoned())
        .min_by(|a, b| {
            let score = |u: &ObservedUnit| {
                let d = (u.x - hx).hypot(u.z - hz);
                let pen = if mem.eng_roles.get(&u.id) == Some(&super::memory::EngRole::CaptureDerrick) { 26.0 } else { 0.0 };
                d + pen
            };
            score(a).total_cmp(&score(b))
        })
        .copied()
}

/// Short-range reverse (`<= 11t`) keeping `0.65x` front armor toward `threat_from`.
pub fn try_reverse_tank(
    obs: &BotObservation<'_>,
    mem: &TacticalMemory,
    field: &super::field::InfluenceField,
    tank: &ObservedUnit,
    queue: &mut CmdQueue,
) -> bool {
    let Some((fx, fz)) = field.threat_facing_from(tank.x, tank.z, 54.0) else { return false };
    if let Some(&(hx, hz)) = mem.tank_facing.get(&tank.id) {
        if hx * fx + hz * fz < 0.72 {
            return false;
        }
    }
    let (rx, rz) = obs.find_nearest_fair_passable(UnitKind::Tank, tank.x - fx * 9.5, tank.z - fz * 9.5, 5);
    let dist = (rx - tank.x).hypot(rz - tank.z);
    if !(2.0..=11.0).contains(&dist) {
        return false;
    }
    queue.push_sub(
        CommandPriority::CriticalSurvival,
        24,
        CmdEffect::TankOrders(vec![tank.id], Some(super::memory::TankRole::Reverse)),
        PlayerCommand::Move { player_id: obs.player_id, unit_ids: vec![tank.id], x: rx, z: rz, shift_queue: false },
    );
    true
}

/// Places `kind` near home with a distance guard so `find_build_site` never walks across the map.
pub fn try_place_building(
    obs: &BotObservation<'_>,
    mem: &TacticalMemory,
    kind: BuildingKind,
    cost: f32,
    budget: &mut f32,
    queue: &mut CmdQueue,
) -> Option<f32> {
    if *budget < cost {
        return None;
    }
    let eng = pick_builder(obs, mem)?;
    let (hx, hz) = mem.home(obs);
    let (ex, ez) = mem.enemy_anchor(obs);
    let site = crate::geo::find_build_site(obs, kind, hx, hz, ex, ez, 48.0, 2.55)
        .filter(|&(bx, bz)| (bx - hx).hypot(bz - hz) <= 56.0)
        .or_else(|| {
            crate::geo::find_build_site(obs, kind, hx, hz, ex, ez, 72.0, 2.0)
                .filter(|&(bx, bz)| (bx - hx).hypot(bz - hz) <= 80.0)
        })?;
    let pb = PendingBuild { kind, x: site.0, z: site.1, eng_id: eng.id, issued_tick: obs.tick };
    queue.push_sub(
        CommandPriority::MacroProduction,
        0,
        CmdEffect::PendingBuild(pb, eng.id),
        PlayerCommand::BuildOrder {
            player_id: obs.player_id,
            engineer_id: eng.id,
            kind,
            x: site.0,
            z: site.1,
            shift_queue: false,
        },
    );
    *budget -= cost;
    Some(cost)
}

/// Queues up to `max_want` units across matching buildings (queue depth `<= 2`).
#[allow(clippy::too_many_arguments)]
pub fn queue_units(
    obs: &BotObservation<'_>,
    bldg_kind: BuildingKind,
    unit: UnitKind,
    max_want: usize,
    cost: f32,
    sup: usize,
    sub_prio: u8,
    prod_budget: &mut f32,
    total_budget: &mut f32,
    rem_sup: &mut usize,
    queue: &mut CmdQueue,
) {
    let mut queued = 0usize;
    for b in &obs.my_buildings {
        if b.kind != bldg_kind || b.queue_len >= 2 || queued >= max_want {
            continue;
        }
        if *prod_budget >= cost && *rem_sup >= sup {
            queue.push_sub(
                CommandPriority::MacroProduction,
                sub_prio,
                CmdEffect::None,
                PlayerCommand::QueueUnit { player_id: obs.player_id, building_id: b.id, kind: unit },
            );
            *prod_budget -= cost;
            *total_budget -= cost;
            *rem_sup = rem_sup.saturating_sub(sup);
            queued += 1;
        }
    }
}

/// Sets default rallies for newly built production buildings.
pub fn plan_basic_rallies(obs: &BotObservation<'_>, mem: &TacticalMemory, frac: f32, queue: &mut CmdQueue) {
    let home = mem.home(obs);
    let enemy = mem.enemy_anchor(obs);
    let stage = safe_staging_point(obs, home, enemy, frac);
    for b in &obs.my_buildings {
        if !b.kind.is_production() || mem.rallied_buildings.contains(&b.id) {
            continue;
        }
        let (rx, rz) = if b.kind == BuildingKind::Helipad {
            stage
        } else {
            obs.find_nearest_fair_passable(UnitKind::Tank, stage.0, stage.1, 10)
        };
        queue.push_sub(
            CommandPriority::Housekeeping,
            200,
            CmdEffect::RallyBuilding(b.id, stage),
            PlayerCommand::SetRally { player_id: obs.player_id, building_id: b.id, x: rx, z: rz },
        );
    }
}

/// Shared Engineer micro for `AirCav` and `OilRaids` (retreat, build assist, Derricks, scrap).
pub fn micro_plan_engineers(
    obs: &BotObservation<'_>,
    mem: &mut TacticalMemory,
    field: &super::field::InfluenceField,
    prefer_helipad: bool,
    spread_derricks: bool,
    queue: &mut CmdQueue,
) {
    let home = mem.home(obs);
    let unfinished = obs
        .my_buildings
        .iter()
        .filter(|b| b.kind.is_production() && !b.is_complete())
        .min_by_key(|b| match (prefer_helipad, b.kind) {
            (true, BuildingKind::Helipad) => 0,
            (true, BuildingKind::Barracks) => 1,
            (false, BuildingKind::Barracks) => 0,
            _ => 2,
        })
        .copied();
    let damaged = obs
        .my_buildings
        .iter()
        .filter(|b| b.kind.is_production() && b.is_complete() && b.is_damaged() && field.threat_at(b.x, b.z) < 6.0)
        .min_by(|a, b| (a.hp / a.max_hp.max(1.0)).total_cmp(&(b.hp / b.max_hp.max(1.0))))
        .copied();
    let engs: Vec<_> = obs
        .my_units
        .iter()
        .filter(|u| u.kind == UnitKind::Engineer && !u.is_docked() && !u.is_garrisoned())
        .copied()
        .collect();
    let fac_done = obs.my_buildings.iter().any(|b| b.kind == BuildingKind::Factory && b.is_complete());
    let my_derricks = obs.oil_derricks.iter().filter(|d| d.team == obs.team_id).count();
    let mut builders = 0usize;
    let mut claimed: Vec<u32> = Vec::new();
    for eng in engs {
        if mem.pending_build.is_some_and(|pb| pb.eng_id == eng.id)
            || queue.has_build_order_for(eng.id)
        {
            continue;
        }
        // `50t` Tank cannon retreat buffer prevents `eng_lost = 14..24` spikes!
        let near_combat = super::intel::nearest_enemy_combat(obs, eng.x, eng.z, 50.0);
        let exposed = near_combat.is_some_and(|(_, d)| d < 32.0)
            || (field.threat_at(eng.x, eng.z) > 1.8 && field.safety_at(eng.x, eng.z) < 2.2);
        if exposed {
            if mem.ready(eng.id, obs.tick, 22) {
                let d = super::field::dir_norm(eng.x, eng.z, home.0, home.1);
                let (rx, rz) = obs.find_nearest_fair_passable(UnitKind::Engineer, eng.x + d.0 * 18.0, eng.z + d.1 * 18.0, 8);
                queue.push_sub(CommandPriority::CriticalSurvival, 20, CmdEffect::EngRole(eng.id, super::memory::EngRole::Retreat, None), PlayerCommand::Move { player_id: obs.player_id, unit_ids: vec![eng.id], x: rx, z: rz, shift_queue: false });
            }
            continue;
        }
        if !mem.ready(eng.id, obs.tick, 58) {
            continue;
        }
        if let Some(b) = unfinished {
            if builders < 2 && (b.x - eng.x).hypot(b.z - eng.z) < 62.0 {
                builders += 1;
                if !(eng.is_working() && mem.eng_targets.get(&eng.id) == Some(&b.id)) {
                    queue.push_sub(CommandPriority::MacroProduction, 28, CmdEffect::EngRole(eng.id, super::memory::EngRole::Build, Some(b.id)), PlayerCommand::RepairOrAssist { player_id: obs.player_id, engineer_ids: vec![eng.id], building_id: b.id, shift_queue: false });
                }
                continue;
            }
        }
        if let Some(b) = damaged {
            if builders < 1 && (b.x - eng.x).hypot(b.z - eng.z) < 58.0 {
                builders += 1;
                if !(eng.is_working() && mem.eng_targets.get(&eng.id) == Some(&b.id)) {
                    queue.push_sub(CommandPriority::MacroProduction, 32, CmdEffect::EngRole(eng.id, super::memory::EngRole::Repair, Some(b.id)), PlayerCommand::RepairOrAssist { player_id: obs.player_id, engineer_ids: vec![eng.id], building_id: b.id, shift_queue: false });
                }
                continue;
            }
        }
        // Salvage safe Tank/Heli scrap early once economy is rolling (`+1000 cr/match`).
        let safe_scrap = obs
            .visible_scrap
            .iter()
            .filter(|s| super::intel::is_safe_for_engineer(obs, mem, s.x, s.z, 36.0))
            .min_by(|a, b| (a.x - eng.x).hypot(a.z - eng.z).total_cmp(&(b.x - eng.x).hypot(b.z - eng.z)));
        let scrap_first = (fac_done || my_derricks >= 2)
            && safe_scrap.is_some_and(|s| (s.x - eng.x).hypot(s.z - eng.z) < 56.0);
        if scrap_first {
            if let Some(s) = safe_scrap {
                queue.push_sub(CommandPriority::Housekeeping, 148, CmdEffect::EngRole(eng.id, super::memory::EngRole::Salvage, None), PlayerCommand::CollectScrap { player_id: obs.player_id, engineer_ids: vec![eng.id], scrap_id: s.id, x: s.x, z: s.z, radius: 28.0, shift_queue: false });
                continue;
            }
        }
        let derrick = if spread_derricks {
            obs.oil_derricks
                .iter()
                .filter(|d| d.team != obs.team_id && super::intel::is_safe_for_engineer(obs, mem, d.x, d.z, 40.0) && !claimed.contains(&d.id))
                .min_by(|a, b| (a.x - eng.x).hypot(a.z - eng.z).total_cmp(&(b.x - eng.x).hypot(b.z - eng.z)))
                .copied()
                .or_else(|| super::intel::best_derrick_for_engineer(obs, mem, &eng))
        } else {
            super::intel::best_derrick_for_engineer(obs, mem, &eng)
        };
        if let Some(d) = derrick {
            if super::intel::is_safe_for_engineer(obs, mem, d.x, d.z, 40.0) {
                claimed.push(d.id);
                if !(eng.is_working() && mem.eng_targets.get(&eng.id) == Some(&d.id)) {
                    queue.push_sub(CommandPriority::ArmyMovement, 88, CmdEffect::EngRole(eng.id, super::memory::EngRole::CaptureDerrick, Some(d.id)), PlayerCommand::RepairOrAssist { player_id: obs.player_id, engineer_ids: vec![eng.id], building_id: d.id, shift_queue: false });
                }
                continue;
            }
        }
        if let Some(s) = safe_scrap {
            queue.push_sub(CommandPriority::Housekeeping, 160, CmdEffect::EngRole(eng.id, super::memory::EngRole::Salvage, None), PlayerCommand::CollectScrap { player_id: obs.player_id, engineer_ids: vec![eng.id], scrap_id: s.id, x: s.x, z: s.z, radius: 28.0, shift_queue: false });
            continue;
        }
        // Early game: probe laterally if fewer than 2 Derricks are revealed; otherwise safe auto-repair/reclaim at home!
        if obs.tick < 110 * 20 && obs.oil_derricks.len() < 2 {
            let wp = super::intel::pick_scout_waypoint(obs, home, mem.enemy_anchor(obs), eng.id as usize);
            queue.push_sub(CommandPriority::Housekeeping, 190, CmdEffect::EngRole(eng.id, super::memory::EngRole::CaptureDerrick, None), PlayerCommand::Move { player_id: obs.player_id, unit_ids: vec![eng.id], x: wp.0, z: wp.1, shift_queue: false });
        } else if mem.eng_roles.get(&eng.id) != Some(&super::memory::EngRole::AutoMode) {
            queue.push_sub(
                CommandPriority::Housekeeping,
                195,
                CmdEffect::EngRole(eng.id, super::memory::EngRole::AutoMode, None),
                PlayerCommand::EngineerAutoMode {
                    player_id: obs.player_id,
                    engineer_ids: vec![eng.id],
                    auto_repair: true,
                    auto_reclaim: true,
                    reclaim_center_x: home.0,
                    reclaim_center_z: home.1,
                    reclaim_radius: 52.0,
                },
            );
        }
    }
}
