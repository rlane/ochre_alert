//! Off-map support abilities (`ArtilleryCall`, `SmokeCall`), emergency `EjectDocked`, and `MapPing`.

use rts_sim::types::{BuildingKind, FowState, MapPingKind, PlayerCommand, UnitKind};
use rts_sim::vars::defaults;

use crate::apm::CommandPriority;
use crate::observe::{BotObservation, ObservedUnit};
use super::genes::Params;
use super::geo::pick_ground_combat_target;
use super::helpers::{has_complete, in_r, push_ping, step_along, CmdVec};
use super::state::TacticalMemory;

pub fn micro_support_abilities(obs: &BotObservation<'_>, mem: &mut TacticalMemory, params: &Params, out_cmds: &mut CmdVec) {
    let (hx, hz) = mem.home(obs);
    let has_fac = has_complete(obs, BuildingKind::Factory);

    // 1. Emergency EjectDocked
    for b in obs.my_buildings.iter().filter(|b| b.is_complete() && b.is_repairing_unit()) {
        let docked = obs.my_units.iter().find(|u| u.is_docked() && in_r(u.x, u.z, b.x, b.z, 7.0));
        let sieged = obs.enemy_units.iter().any(|e| e.kind == UnitKind::Tank && in_r(e.x, e.z, b.x, b.z, 55.0));
        let crit = b.hp < b.max_hp * 0.45 || (sieged && b.hp < b.max_hp * 0.62);
        let overrun = docked.is_some_and(|u| u.kind == UnitKind::Tank && u.hp >= u.max_hp * 0.68 && (mem.intel.enemy_tanks_near_base >= 2 || mem.intel.enemy_inf_near_base >= 7));
        if crit || overrun {
            if let Some(u) = docked { mem.docking_units.remove(&u.id); }
            out_cmds.push((CommandPriority::CriticalSurvival, PlayerCommand::EjectDocked { player_id: obs.player_id, building_id: b.id }));
        }
    }

    // 2. Off-Map ArtilleryCall
    if has_fac && obs.economy.artillery_cooldown_sec <= 0.0 && obs.economy.credits >= defaults().artillery.cost && obs.tick.saturating_sub(mem.last_artillery_tick) >= 40 {
        if let Some((ax, az, _)) = mem.pending_artillery_target {
            if obs.fow_at(ax, az) == FowState::Visible {
                out_cmds.push((CommandPriority::TacticalMicro, PlayerCommand::ArtilleryCall { player_id: obs.player_id, x: ax, z: az }));
            }
        }
    }

    // 3. Off-Map SmokeCall (Case A: shield besieged own building; Case B: blind superior Tank cluster)
    if has_fac && obs.economy.smoke_cooldown_sec <= 0.0 && obs.economy.credits >= defaults().smoke.cost && obs.tick.saturating_sub(mem.last_smoke_tick) >= 40 {
        let already_smoked = |sx: f32, sz: f32| obs.smoke_clouds.iter().any(|c| c.remaining_sec > 5.0 && in_r(c.x, c.z, sx, sz, c.radius + 4.0));
        let mut smoke_cmd: Option<(CommandPriority, f32, f32)> = None;

        for b in obs.my_buildings.iter().filter(|b| b.is_complete() && b.kind.is_production() && b.hp < b.max_hp * 0.72) {
            let sieging: Vec<&ObservedUnit> = obs.enemy_units.iter().filter(|e| e.kind == UnitKind::Tank && in_r(e.x, e.z, b.x, b.z, 55.0)).collect();
            if sieging.len() >= 2 || (!sieging.is_empty() && b.hp < b.max_hp * 0.48) {
                let ex = sieging.iter().map(|e| e.x).sum::<f32>() / sieging.len() as f32;
                let ez = sieging.iter().map(|e| e.z).sum::<f32>() / sieging.len() as f32;
                let (sx, sz) = step_along(obs, b.x, b.z, ex - b.x, ez - b.z, 1.0, 9.5, 6.0);
                if obs.fow_at(sx, sz) != FowState::Unexplored && !already_smoked(sx, sz) {
                    smoke_cmd = Some((CommandPriority::CriticalSurvival, sx, sz));
                    break;
                }
            }
        }

        let retreat_smoke = obs.tick < mem.regroup_until_tick && obs.tick.saturating_sub(mem.last_abort_tick) <= 60;
        if smoke_cmd.is_none() && (obs.economy.credits >= 550.0 || (retreat_smoke && obs.economy.credits >= defaults().smoke.cost)) && mem.artillery_reserve_start_tick.is_none() {
            let my_tanks: Vec<&ObservedUnit> = obs.my_units.iter().filter(|u| u.kind == UnitKind::Tank && !u.is_docked()).collect();
            if my_tanks.len() >= 2 {
                for et in obs.enemy_units.iter().filter(|e| e.kind == UnitKind::Tank) {
                    if obs.fow_at(et.x, et.z) != FowState::Visible || already_smoked(et.x, et.z)
                        || obs.enemy_buildings.iter().any(|b| b.kind.is_production() && in_r(b.x, b.z, et.x, et.z, 26.0))
                    {
                        continue;
                    }
                    let my_near: Vec<&ObservedUnit> = my_tanks.iter().copied().filter(|t| in_r(t.x, t.z, et.x, et.z, 55.0)).collect();
                    if my_near.is_empty() || my_near.iter().any(|t| in_r(t.x, t.z, et.x, et.z, 12.0)) { continue; }
                    let en_cl = obs.enemy_units.iter().filter(|e| e.kind == UnitKind::Tank && in_r(e.x, e.z, et.x, et.z, 16.0)).count();
                    if en_cl >= my_near.len() + 1 || (obs.tick < mem.regroup_until_tick && en_cl >= 2) {
                        smoke_cmd = Some((CommandPriority::TacticalMicro, et.x, et.z));
                        break;
                    }
                }
            }
        }

        if let Some((prio, sx, sz)) = smoke_cmd {
            out_cmds.push((prio, PlayerCommand::SmokeCall { player_id: obs.player_id, x: sx, z: sz }));
        }
    }

    // 4. Team-only Map Pings (Defend home, Attack sync, or Repair = coordinated wave pullback)
    if (!obs.ally_buildings.is_empty() || !obs.ally_units.is_empty()) && obs.tick.saturating_sub(mem.last_ping_tick) >= 80 {
        if mem.intel.own_bldg_taking_heavy_dmg || mem.intel.enemy_tanks_near_base >= 2 {
            push_ping(out_cmds, obs.player_id, MapPingKind::Defend, hx, hz);
        } else if obs.tick.saturating_sub(mem.last_abort_tick) <= 24 && mem.committed_attackers.is_empty() {
            let (sx, sz) = mem.staging_point(obs, params, 18.0);
            push_ping(out_cmds, obs.player_id, MapPingKind::Repair, sx, sz);
        } else if obs.tick.saturating_sub(mem.wave_state_tick) <= 24
            && obs.my_units.iter().filter(|u| u.kind == UnitKind::Tank && mem.committed_attackers.contains(&u.id)).count() >= 5
        {
            let (tx, tz) = pick_ground_combat_target(obs, mem, params, true, true);
            push_ping(out_cmds, obs.player_id, MapPingKind::Attack, tx, tz);
        }
    }
}
