//! Shared macro building placement, production queue helpers, home-crisis detection,
//! and credit reservation ledger used by Generals to adjudicate Lieutenant `SupportRequest`s.

use rts_sim::types::{BuildingKind, FowState, MapPingKind, UnitKind};
use rts_sim::vars::{defaults, DefaultStats};
use rts_sim::PlayerCommand;

use crate::competitors::carbon_med::interface::{
    BuildMandate, OrderIntent, OrderPriority, SupportAdjudicationContext, SupportDecision,
    SupportRequest,
};
use crate::geo::find_build_site;
use crate::observe::BotObservation;

pub fn pick_base_build_site(
    obs: &BotObservation<'_>, home: (f32, f32), enemy_home: (f32, f32), kind: BuildingKind,
) -> Option<(f32, f32)> {
    let (dx, dz) = (home.0 - enemy_home.0, home.1 - enemy_home.1);
    let len = dx.hypot(dz).max(1.0);
    let ax = (home.0 + (dx / len) * 6.0).clamp(10.0, obs.map_width as f32 - 10.0);
    let az = (home.1 + (dz / len) * 6.0).clamp(10.0, obs.map_height as f32 - 10.0);
    find_build_site(obs, kind, ax, az, home.0, home.1, 64.0, 2.5)
}

pub fn push_mandate(
    obs: &BotObservation<'_>, home: (f32, f32), enemy_home: (f32, f32), kind: BuildingKind,
    desired_builders: u8, pre_stage: bool, urgent: bool, mandates: &mut Vec<BuildMandate>,
    reserved: &mut f32, reason: &mut &'static str, tag: &'static str,
) -> bool {
    let cost = kind.credit_cost() as f32;
    *reserved = cost;
    *reason = tag;
    let pre_stage = pre_stage || obs.economy.credits >= cost * if urgent { 0.52 } else { 0.68 };
    let urgent = urgent || obs.economy.credits >= cost * 0.88;
    let Some((x, z)) = pick_base_build_site(obs, home, enemy_home, kind) else { return false };
    mandates.push(BuildMandate { kind, x, z, desired_builders, pre_stage, urgent });
    true
}

pub fn count_my_buildings(obs: &BotObservation<'_>, kind: BuildingKind) -> usize {
    obs.my_buildings.iter().filter(|b| b.kind == kind).count()
}

pub fn count_my_units_and_queued(obs: &BotObservation<'_>, kind: UnitKind) -> usize {
    let live = obs.my_units.iter().filter(|u| u.kind == kind).count();
    let queued: usize = obs.my_buildings.iter().filter(|b| match kind {
        UnitKind::Tank => b.kind == BuildingKind::Factory,
        UnitKind::Helicopter => b.kind == BuildingKind::Helipad,
        _ => false,
    }).map(|b| b.queue_len).sum();
    live + queued
}

pub fn count_live_units(obs: &BotObservation<'_>, kind: UnitKind) -> usize {
    obs.my_units.iter().filter(|u| u.kind == kind).count()
}

pub fn brk_queue_len(obs: &BotObservation<'_>) -> usize {
    obs.my_buildings.iter().filter(|b| b.kind == BuildingKind::Barracks).map(|b| b.queue_len).sum()
}

/// Detects an active threat attacking own (or besieged 2v2 ally) production buildings.
/// Returns the centroid of the attackers closest to a threatened building.
pub fn home_defense_crisis(obs: &BotObservation<'_>) -> Option<(f32, f32)> {
    let mut best: Option<(f32, (f32, f32))> = None;
    for b in obs.my_buildings.iter().chain(obs.ally_buildings.iter()) {
        if !b.kind.is_production() { continue; }
        let is_own = b.owner == obs.player_id;
        let near: Vec<_> = obs.enemy_units.iter()
            .filter(|e| e.kind != UnitKind::Engineer && (e.x - b.x).hypot(e.z - b.z) <= if is_own { 58.0 } else { 46.0 })
            .collect();
        let val: f32 = near.iter().map(|e| e.kind.credit_cost() as f32).sum();
        let close_cnt = near.iter().filter(|e| (e.x - b.x).hypot(e.z - b.z) <= 46.0).count();
        let score = val * if is_own { 1.0 } else { 0.85 };
        if (val >= 220.0 || close_cnt >= 3) && best.is_none_or(|x| score > x.0) {
            let n = near.len() as f32;
            let cx = near.iter().map(|e| e.x).sum::<f32>() / n;
            let cz = near.iter().map(|e| e.z).sum::<f32>() / n;
            best = Some((score, (cx, cz)));
        }
    }
    best.map(|x| x.1)
}

#[allow(clippy::too_many_arguments)]
pub fn queue_at_best_building(
    obs: &BotObservation<'_>, player_id: u8, bkind: BuildingKind, ukind: UnitKind,
    max_queue_len: usize, priority: OrderPriority, intents: &mut Vec<OrderIntent>, tag: &'static str,
) -> bool {
    let Some(b) = obs.my_buildings.iter()
        .filter(|b| b.kind == bkind && b.queue_len < max_queue_len)
        .min_by_key(|b| (usize::from(!b.is_complete()), b.queue_len))
    else { return false };
    intents.push(OrderIntent::from_general(
        priority, PlayerCommand::QueueUnit { player_id, building_id: b.id, kind: ukind }, tag,
    ));
    true
}

/// Shared `t=0` `I, E, E` opening sequence and ongoing Engineer replenishment.
/// Returns `true` if it consumed the Barracks queue decision this tick.
#[allow(clippy::too_many_arguments)]
pub fn queue_opening_or_engineers(
    obs: &BotObservation<'_>, pid: u8, n_brk: usize, n_eng: usize, n_inf: usize,
    eng_cap: usize, brk_q: usize, saving_res: f32, intents: &mut Vec<OrderIntent>,
) -> bool {
    if n_brk == 0 { return false; }
    let is_2v2 = !obs.ally_units.is_empty() || !obs.ally_buildings.is_empty();
    let opening_done = n_eng >= 2 || obs.tick > 55 * 20;
    if !opening_done && brk_q == 0 && n_eng == 1 && n_inf == 0 {
        queue_at_best_building(obs, pid, BuildingKind::Barracks, UnitKind::Infantry, 3, OrderPriority::MacroCritical, intents, "q_open_scout");
        queue_at_best_building(obs, pid, BuildingKind::Barracks, UnitKind::Engineer, 3, OrderPriority::MacroCritical, intents, "q_open_eng1");
        let third = if is_2v2 { UnitKind::Infantry } else { UnitKind::Engineer };
        queue_at_best_building(obs, pid, BuildingKind::Barracks, third, 3, OrderPriority::MacroCritical, intents, "q_open_3rd");
        return true;
    }
    let eff_cap = if is_2v2 && obs.tick < 125 * 20 { eng_cap.min(2) } else { eng_cap };
    let has_open_brk = obs.my_buildings.iter().any(|b| b.kind == BuildingKind::Barracks && b.is_complete() && b.queue_len <= 1);
    let allow_eng = credits_allow_queue(obs.economy.credits, saving_res, UnitKind::Engineer, n_eng < 2)
        || (n_eng < 3 && obs.economy.credits >= 300.0 && obs.tick > 150 * 20 && saving_res < 1200.0)
        || (!obs.visible_scrap.is_empty() && n_eng < eff_cap && obs.economy.credits >= 240.0 && saving_res < 1100.0);
    if n_eng < eff_cap && has_open_brk && allow_eng {
        queue_at_best_building(obs, pid, BuildingKind::Barracks, UnitKind::Engineer, 2, OrderPriority::MacroCritical, intents, "q_eng");
        return true;
    }
    false
}

pub fn should_pause_queues_for_artillery(
    obs: &BotObservation<'_>,
    intel: &crate::competitors::carbon_med::intel::BattlefieldIntel,
    reserve_reason: &str,
) -> bool {
    obs.tick >= 105 * 20
        && !reserve_reason.ends_with("_1")
        && obs.economy.artillery_cooldown_sec <= 1.0
        && obs.economy.credits >= 520.0
        && intel.threat.best_artillery_target(obs, intel.map.home.0, intel.map.home.1, 500.0)
            .is_some_and(|(_, _, val)| val >= 380.0)
}

#[inline]
pub fn credits_allow_queue(credits: f32, reserve: f32, ukind: UnitKind, emergency: bool) -> bool {
    emergency || reserve <= 0.0 || credits - (ukind.credit_cost() as f32) >= reserve
}

#[inline]
pub fn credits_allow_queue_after(
    credits: f32, start_saving_at: f32, reserve: f32, ukind: UnitKind, emergency: bool,
) -> bool {
    emergency || reserve <= 0.0 || credits < start_saving_at || credits - (ukind.credit_cost() as f32) >= reserve
}

pub fn ally_recent_attack_ping(obs: &BotObservation<'_>, my_player_id: u8) -> Option<(f32, f32)> {
    obs.team_pings.iter()
        .find(|p| p.player_id != my_player_id && p.kind == MapPingKind::Attack && p.age_ticks <= 200)
        .map(|p| (p.x, p.z))
}

pub fn maybe_emit_team_ping(
    obs: &BotObservation<'_>, player_id: u8, kind: MapPingKind, x: f32, z: f32, intents: &mut Vec<OrderIntent>,
) {
    if (!obs.ally_buildings.is_empty() || !obs.ally_units.is_empty()) && obs.tick.is_multiple_of(420) {
        intents.push(OrderIntent::from_general(
            OrderPriority::Housekeeping, PlayerCommand::MapPing { player_id, kind, x, z }, "team_ping",
        ));
    }
}

pub fn ensure_qrf_transferred(
    obs: &BotObservation<'_>,
    roster: &mut crate::competitors::carbon_med::roster::LieutenantRoster,
    qrf_id: crate::competitors::carbon_med::interface::LieutenantId,
    donors: &[crate::competitors::carbon_med::interface::LieutenantId],
    home: (f32, f32),
    want: usize,
) {
    let have = roster.count_kind(obs, qrf_id, UnitKind::Infantry);
    if have >= want { return; }
    let mut cands: Vec<(f32, u32)> = donors.iter()
        .flat_map(|&lid| roster.units_of(lid).iter().copied())
        .filter_map(|uid| {
            let u = obs.my_units.iter().find(|u| u.id == uid && u.kind == UnitKind::Infantry && !u.is_docked())?;
            let d = (u.x - home.0).hypot(u.z - home.1);
            (d <= 115.0).then_some((d, uid))
        })
        .collect();
    cands.sort_by(|a, b| a.0.total_cmp(&b.0));
    for (_, uid) in cands.into_iter().take(want - have) {
        roster.assign(uid, qrf_id, obs.tick);
    }
}

pub fn set_production_rallies(
    obs: &BotObservation<'_>, player_id: u8, bkind: BuildingKind, rx: f32, rz: f32, intents: &mut Vec<OrderIntent>,
) {
    for b in obs.my_buildings.iter().filter(|b| b.kind == bkind) {
        intents.push(OrderIntent::from_general(
            OrderPriority::Housekeeping, PlayerCommand::SetRally { player_id, building_id: b.id, x: rx, z: rz }, "set_rally",
        ));
    }
}

pub fn adjudicate_with_ledger(
    ctx: &mut SupportAdjudicationContext<'_>,
    requests: &[SupportRequest],
    allow_smoke_during_reserve: bool,
    arty_value_mult: f32,
) -> Vec<(SupportRequest, SupportDecision)> {
    let mut outcomes = Vec::with_capacity(requests.len());
    let mut free_credits = (ctx.available_credits - ctx.reserved_credits).max(0.0);
    let (arty_cost, smoke_cost) = (defaults().artillery.cost, defaults().smoke.cost);
    let (mut approved_arty, mut approved_smoke) = (false, false);

    let mut ordered: Vec<_> = requests.iter().collect();
    ordered.sort_by(|a, b| {
        let u = |r: &SupportRequest| match r {
            SupportRequest::Artillery { urgency, .. } | SupportRequest::Smoke { urgency, .. } | SupportRequest::Reinforcements { urgency, .. } => *urgency,
        };
        u(b).total_cmp(&u(a))
    });

    for req in ordered {
        let decision = match *req {
            SupportRequest::Artillery { x, z, urgency, estimated_damage_value, reason, .. } => {
                let min_val = ctx.params.arty_min_value * arty_value_mult;
                let near_bldg_finish = ctx.reserved_credits >= 1400.0
                    && ctx.available_credits >= ctx.reserved_credits - 550.0;
                let midgame_override = ctx.obs.tick >= 105 * 20
                    && !ctx.reserve_reason.ends_with("_1")
                    && !near_bldg_finish
                    && estimated_damage_value >= min_val.max(340.0)
                    && ctx.available_credits >= arty_cost;
                if approved_arty || ctx.obs.economy.artillery_cooldown_sec > 0.1 || ctx.obs.fow_at(x, z) == FowState::Unexplored {
                    SupportDecision::DeclinedCooldownOrInvalid
                } else if estimated_damage_value < min_val && urgency < 0.94 {
                    SupportDecision::DeclinedLowValue
                } else if free_credits < arty_cost && !midgame_override && !(urgency >= 0.95 && ctx.available_credits >= arty_cost) {
                    SupportDecision::DeclinedCreditsReserved { needed_for: ctx.reserve_reason }
                } else {
                    approved_arty = true;
                    free_credits = (free_credits - arty_cost).max(0.0);
                    ctx.approved_intents.push(OrderIntent::from_general(
                        OrderPriority::LethalTactical,
                        PlayerCommand::ArtilleryCall { player_id: ctx.player_id, x, z },
                        reason,
                    ));
                    SupportDecision::Approved
                }
            }
            SupportRequest::Smoke { x, z, urgency, reason, .. } => {
                let can_spend = if allow_smoke_during_reserve && urgency >= 0.72 { ctx.available_credits >= smoke_cost } else { free_credits >= smoke_cost };
                if approved_smoke || ctx.obs.economy.smoke_cooldown_sec > 0.1 || ctx.obs.fow_at(x, z) == FowState::Unexplored {
                    SupportDecision::DeclinedCooldownOrInvalid
                } else if !can_spend {
                    SupportDecision::DeclinedCreditsReserved { needed_for: ctx.reserve_reason }
                } else {
                    approved_smoke = true;
                    free_credits = (free_credits - smoke_cost).max(0.0);
                    ctx.approved_intents.push(OrderIntent::from_general(
                        OrderPriority::LethalTactical,
                        PlayerCommand::SmokeCall { player_id: ctx.player_id, x, z },
                        reason,
                    ));
                    SupportDecision::Approved
                }
            }
            SupportRequest::Reinforcements { .. } => SupportDecision::Approved,
        };
        outcomes.push((req.clone(), decision));
    }
    outcomes
}
