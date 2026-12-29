//! Central 80-APM order arbiter with pre-validation (0 rejections), deduplication,
//! hysteresis, emergency budget reservation, and per-Lieutenant feedback routing.

use std::collections::{BTreeMap, VecDeque};

use rts_sim::types::{BuildingKind, FowState, UnitKind, NEUTRAL_ID};
use rts_sim::vars::{defaults, DefaultStats};
use rts_sim::PlayerCommand;

use crate::apm::{ApmLimiter, APM_WINDOW_TICKS, BURST_WINDOW_TICKS, MAX_APM, MAX_BURST_PER_SEC};
use crate::competitors::carbon_med::interface::{
    LieutenantId, OrderFeedback, OrderIntent, OrderPriority, OrderSource, SupportDecision,
    SupportRequest,
};
use crate::observe::{BotObservation, ObservedUnit};
use crate::planner::is_valid_build_site_with_spacing;

const EMERGENCY_BURST_RESERVE: usize = 1;
const EMERGENCY_WINDOW_RESERVE: usize = 6;

#[derive(Debug, Clone, Copy, serde::Serialize, serde::Deserialize)]
struct SentRecord {
    tick: u32,
    kind: u8,
    tx: f32,
    tz: f32,
    facing: f32,
    target_id: u32,
}

impl SentRecord {
    fn new(tick: u32, kind: u8, tx: f32, tz: f32, target_id: u32) -> Self {
        Self { tick, kind, tx, tz, facing: 0.0, target_id }
    }
    fn with_facing(tick: u32, kind: u8, tx: f32, tz: f32, facing: f32) -> Self {
        Self { tick, kind, tx, tz, facing, target_id: 0 }
    }
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct OrderArbiter {
    pub apm: ApmLimiter,
    sent_ticks: VecDeque<u32>,
    unit_last: BTreeMap<u32, SentRecord>,
    bldg_last: BTreeMap<u32, SentRecord>,
    last_ping_tick: Option<u32>,
    last_arty_tick: Option<u32>,
    last_smoke_tick: Option<u32>,
}

impl Default for OrderArbiter {
    fn default() -> Self {
        Self {
            apm: ApmLimiter::default(),
            sent_ticks: VecDeque::with_capacity(MAX_APM as usize + 8),
            unit_last: BTreeMap::new(),
            bldg_last: BTreeMap::new(),
            last_ping_tick: None,
            last_arty_tick: None,
            last_smoke_tick: None,
        }
    }
}

pub struct ArbiterOutcome {
    pub emitted: Vec<PlayerCommand>,
    pub feedback_by_lt: BTreeMap<LieutenantId, OrderFeedback>,
}

impl OrderArbiter {
    pub fn adjudicate(
        &mut self,
        obs: &BotObservation<'_>,
        mut intents: Vec<OrderIntent>,
        support_outcomes: Vec<(SupportRequest, SupportDecision)>,
    ) -> ArbiterOutcome {
        let tick = obs.tick;
        let mut feedback: BTreeMap<LieutenantId, OrderFeedback> = BTreeMap::new();
        for (req, dec) in support_outcomes {
            feedback.entry(req.requester()).or_default().support_outcomes.push((req, dec));
        }
        intents.sort_by_key(|i| i.priority);

        let mut rem_credits = obs.economy.credits;
        let mut rem_supply = obs.remaining_supply();
        let mut queued_per_bldg: BTreeMap<u32, usize> = BTreeMap::new();
        let (mut arty_sent, mut smoke_sent, mut ping_sent) = (false, false, false);
        let mut ordered_units: BTreeMap<u32, ()> = BTreeMap::new();
        let mut emitted = Vec::with_capacity(self.apm.available_budget(tick));
        let mut used_this_tick = 0usize;
        let (window_avail, burst_avail) = self.split_available(tick);

        for intent in intents {
            let is_critical = matches!(
                intent.priority,
                OrderPriority::EmergencySurvival | OrderPriority::MacroCritical
            );
            let burst_left = burst_avail.saturating_sub(used_this_tick);
            let window_left = window_avail.saturating_sub(used_this_tick);
            let blocked = burst_left == 0
                || window_left == 0
                || (!is_critical
                    && (burst_left <= EMERGENCY_BURST_RESERVE
                        || window_left <= EMERGENCY_WINDOW_RESERVE));
            if blocked {
                if let OrderSource::Lieutenant(lid) = intent.source {
                    feedback.entry(lid).or_default().deferred_apm_cmds += 1;
                }
                continue;
            }
            let Some(cmd) = self.prevalidate_and_dedup(
                obs, &intent.cmd, &mut rem_credits, &mut rem_supply, &mut queued_per_bldg,
                &mut arty_sent, &mut smoke_sent, &mut ping_sent, &mut ordered_units,
            ) else {
                continue;
            };
            if self.apm.try_consume(tick) {
                self.sent_ticks.push_back(tick);
                self.record_sent(tick, &cmd);
                emitted.push(cmd);
                used_this_tick += 1;
                if let OrderSource::Lieutenant(lid) = intent.source {
                    feedback.entry(lid).or_default().executed_cmds += 1;
                }
            } else if let OrderSource::Lieutenant(lid) = intent.source {
                feedback.entry(lid).or_default().deferred_apm_cmds += 1;
            }
        }
        if tick.is_multiple_of(400) {
            self.unit_last.retain(|_, r| tick.saturating_sub(r.tick) < 1200);
            self.bldg_last.retain(|_, r| tick.saturating_sub(r.tick) < 1200);
        }
        ArbiterOutcome { emitted, feedback_by_lt: feedback }
    }

    fn split_available(&mut self, tick: u32) -> (usize, usize) {
        while self.sent_ticks.front().is_some_and(|&f| tick.saturating_sub(f) >= APM_WINDOW_TICKS) {
            self.sent_ticks.pop_front();
        }
        let window_avail = (MAX_APM as usize).saturating_sub(self.sent_ticks.len());
        let burst_used = self.sent_ticks.iter().rev()
            .take_while(|&&t| tick.saturating_sub(t) < BURST_WINDOW_TICKS).count();
        (window_avail, MAX_BURST_PER_SEC.saturating_sub(burst_used))
    }

    fn claim_units(
        &self,
        obs: &BotObservation<'_>,
        ordered_units: &mut BTreeMap<u32, ()>,
        unit_ids: &[u32],
        pred: impl Fn(&ObservedUnit) -> bool,
        dup: Option<(u8, f32, f32, u32, f32, u32)>,
        mark_ordered: bool,
    ) -> Option<Vec<u32>> {
        let tick = obs.tick;
        let ids: Vec<u32> = unit_ids.iter().copied().filter(|&uid| {
            let Some(u) = obs.my_units.iter().find(|u| u.id == uid) else { return false };
            if !pred(u) || (mark_ordered && ordered_units.contains_key(&uid)) { return false; }
            dup.is_none_or(|(k, tx, tz, tid, tol, gap)| !self.is_dup(uid, k, tx, tz, tid, tick, tol, gap))
        }).collect();
        if ids.is_empty() { return None; }
        if mark_ordered {
            for &uid in &ids { ordered_units.insert(uid, ()); }
        }
        Some(ids)
    }

    fn mark_units(&mut self, ids: &[u32], rec: SentRecord) {
        for &u in ids { self.unit_last.insert(u, rec); }
    }

    #[allow(clippy::too_many_arguments)]
    fn prevalidate_and_dedup(
        &self,
        obs: &BotObservation<'_>,
        cmd: &PlayerCommand,
        rem_credits: &mut f32,
        rem_supply: &mut usize,
        queued_per_bldg: &mut BTreeMap<u32, usize>,
        arty_sent: &mut bool,
        smoke_sent: &mut bool,
        ping_sent: &mut bool,
        ordered_units: &mut BTreeMap<u32, ()>,
    ) -> Option<PlayerCommand> {
        let tick = obs.tick;
        let (mw, mh) = (obs.map_width as f32, obs.map_height as f32);
        let find_u = |id: u32| obs.my_units.iter().find(|u| u.id == id);

        match cmd {
            PlayerCommand::QueueUnit { player_id, building_id, kind } => {
                let b = obs.my_buildings.iter().find(|b| b.id == *building_id)?;
                let ok = matches!(
                    (b.kind, *kind),
                    (BuildingKind::Barracks, UnitKind::Infantry | UnitKind::Engineer)
                        | (BuildingKind::Factory, UnitKind::Tank)
                        | (BuildingKind::Helipad, UnitKind::Helicopter)
                );
                let q_extra = queued_per_bldg.get(building_id).copied().unwrap_or(0);
                let (cost, sup) = (kind.credit_cost() as f32, kind.supply_cost() as usize);
                if !ok || b.queue_len + q_extra >= 8 || *rem_credits < cost || *rem_supply < sup {
                    return None;
                }
                *rem_credits -= cost;
                *rem_supply = rem_supply.saturating_sub(sup);
                *queued_per_bldg.entry(*building_id).or_default() += 1;
                Some(PlayerCommand::QueueUnit { player_id: *player_id, building_id: *building_id, kind: *kind })
            }
            PlayerCommand::BuildOrder { player_id, engineer_id, kind, x, z, shift_queue } => {
                let cost = kind.credit_cost() as f32;
                let eng = find_u(*engineer_id)?;
                let (cx, cz) = (x.clamp(4.0, mw - 4.0), z.clamp(4.0, mh - 4.0));
                if !kind.is_production() || *rem_credits < cost || eng.kind != UnitKind::Engineer
                    || ordered_units.contains_key(engineer_id)
                    || !is_valid_build_site_with_spacing(obs, *kind, cx, cz, 2.5)
                    || self.is_dup(*engineer_id, 1, cx, cz, 0, tick, 3.0, 60)
                { return None; }
                *rem_credits -= cost;
                ordered_units.insert(*engineer_id, ());
                Some(PlayerCommand::BuildOrder { player_id: *player_id, engineer_id: *engineer_id, kind: *kind, x: cx, z: cz, shift_queue: *shift_queue })
            }
            PlayerCommand::ArtilleryCall { player_id, x, z } => {
                let (cx, cz) = (x.clamp(2.0, mw - 2.0), z.clamp(2.0, mh - 2.0));
                if *arty_sent || obs.economy.artillery_cooldown_sec > 0.05 || *rem_credits < defaults().artillery.cost
                    || self.last_arty_tick.is_some_and(|lt| tick.saturating_sub(lt) < 40)
                    || obs.fow_at(cx, cz) == FowState::Unexplored
                { return None; }
                *rem_credits -= defaults().artillery.cost;
                *arty_sent = true;
                Some(PlayerCommand::ArtilleryCall { player_id: *player_id, x: cx, z: cz })
            }
            PlayerCommand::SmokeCall { player_id, x, z } => {
                let (cx, cz) = (x.clamp(2.0, mw - 2.0), z.clamp(2.0, mh - 2.0));
                if *smoke_sent || obs.economy.smoke_cooldown_sec > 0.05 || *rem_credits < defaults().smoke.cost
                    || self.last_smoke_tick.is_some_and(|lt| tick.saturating_sub(lt) < 40)
                    || obs.fow_at(cx, cz) == FowState::Unexplored
                { return None; }
                *rem_credits -= defaults().smoke.cost;
                *smoke_sent = true;
                Some(PlayerCommand::SmokeCall { player_id: *player_id, x: cx, z: cz })
            }
            PlayerCommand::MapPing { player_id, kind, x, z } => {
                if *ping_sent || self.last_ping_tick.is_some_and(|lt| tick.saturating_sub(lt) < 42) { return None; }
                *ping_sent = true;
                Some(PlayerCommand::MapPing { player_id: *player_id, kind: *kind, x: x.clamp(2.0, mw - 2.0), z: z.clamp(2.0, mh - 2.0) })
            }
            PlayerCommand::Move { player_id, unit_ids, x, z, shift_queue } => {
                let ids = self.claim_units(obs, ordered_units, unit_ids, |_| true, Some((2, *x, *z, 0, 2.5, 22)), true)?;
                Some(PlayerCommand::Move { player_id: *player_id, unit_ids: ids, x: x.clamp(2.0, mw - 2.0), z: z.clamp(2.0, mh - 2.0), shift_queue: *shift_queue })
            }
            PlayerCommand::FormationMove { player_id, unit_ids, center_x, center_z, facing_rad, spacing, shift_queue } => {
                let ids = self.claim_units(obs, ordered_units, unit_ids, |_| true, None, true)?;
                let all_dup = ids.iter().all(|&uid| {
                    let turned = self.unit_last.get(&uid).is_some_and(|p| rts_sim::types::wrap_angle(p.facing - *facing_rad).abs() > 0.32);
                    !turned && self.is_dup(uid, 3, *center_x, *center_z, 0, tick, 3.0, 26)
                });
                if all_dup {
                    for &uid in &ids { ordered_units.remove(&uid); }
                    return None;
                }
                Some(PlayerCommand::FormationMove { player_id: *player_id, unit_ids: ids, center_x: center_x.clamp(3.0, mw - 3.0), center_z: center_z.clamp(3.0, mh - 3.0), facing_rad: *facing_rad, spacing: *spacing, shift_queue: *shift_queue })
            }
            PlayerCommand::AttackMove { player_id, unit_ids, x, z, shift_queue } => {
                let ids = self.claim_units(obs, ordered_units, unit_ids, |_| true, Some((4, *x, *z, 0, 3.0, 24)), true)?;
                Some(PlayerCommand::AttackMove { player_id: *player_id, unit_ids: ids, x: x.clamp(2.0, mw - 2.0), z: z.clamp(2.0, mh - 2.0), shift_queue: *shift_queue })
            }
            PlayerCommand::AttackEntity { player_id, unit_ids, target_id, shift_queue } => {
                let valid = obs.enemy_units.iter().any(|e| e.id == *target_id)
                    || obs.enemy_buildings.iter().any(|b| b.id == *target_id && !b.kind.is_indestructible())
                    || obs.civilian_buildings.iter().any(|b| b.id == *target_id && b.team != obs.team_id && b.team != NEUTRAL_ID);
                if !valid { return None; }
                let ids = self.claim_units(obs, ordered_units, unit_ids, |_| true, Some((5, 0.0, 0.0, *target_id, 0.0, 18)), true)?;
                Some(PlayerCommand::AttackEntity { player_id: *player_id, unit_ids: ids, target_id: *target_id, shift_queue: *shift_queue })
            }
            PlayerCommand::Fortify { player_id, unit_ids, enable, shift_queue } => {
                let want = *enable;
                let ids = self.claim_units(obs, ordered_units, unit_ids, |u| {
                    if u.kind != UnitKind::Infantry || u.is_garrisoned() || u.is_docked() { return false; }
                    match want {
                        Some(true) => !u.is_fortified() && !u.is_fortifying() && !self.is_dup(u.id, 6, 1.0, 0.0, 0, tick, 0.1, 45),
                        Some(false) => (u.is_fortified() || u.is_fortifying()) && !self.is_dup(u.id, 6, 0.0, 0.0, 0, tick, 0.1, 45),
                        None => true,
                    }
                }, None, true)?;
                Some(PlayerCommand::Fortify { player_id: *player_id, unit_ids: ids, enable: want, shift_queue: *shift_queue })
            }
            PlayerCommand::HoldFire { player_id, unit_ids, enable } => {
                let want = *enable;
                let ids = self.claim_units(obs, ordered_units, unit_ids, |u| u.kind == UnitKind::Infantry && want.is_none_or(|w| u.is_hold_fire() != w), None, false)?;
                Some(PlayerCommand::HoldFire { player_id: *player_id, unit_ids: ids, enable: want })
            }
            PlayerCommand::Garrison { player_id, unit_ids, building_id, shift_queue } => {
                let valid_b = obs.civilian_buildings.iter().any(|b| b.id == *building_id && (b.team == NEUTRAL_ID || b.team == obs.team_id) && b.hp > b.max_hp * 0.30);
                if !valid_b { return None; }
                let ids = self.claim_units(obs, ordered_units, unit_ids, |u| u.kind.can_garrison() && !u.is_garrisoned() && !u.is_docked(), Some((7, 0.0, 0.0, *building_id, 0.0, 40)), true)?;
                Some(PlayerCommand::Garrison { player_id: *player_id, unit_ids: ids, building_id: *building_id, shift_queue: *shift_queue })
            }
            PlayerCommand::Ungarrison { player_id, building_id } => {
                let valid = obs.civilian_buildings.iter().any(|b| b.id == *building_id && b.team == obs.team_id && b.garrison_count > 0);
                if !valid || self.bldg_last.get(building_id).is_some_and(|r| r.kind == 8 && tick.saturating_sub(r.tick) < 30) { return None; }
                Some(PlayerCommand::Ungarrison { player_id: *player_id, building_id: *building_id })
            }
            PlayerCommand::RepairOrAssist { player_id, engineer_ids, building_id, shift_queue } => {
                let valid_b = obs.my_buildings.iter().chain(obs.ally_buildings.iter()).any(|b| b.id == *building_id)
                    || obs.oil_derricks.iter().any(|b| b.id == *building_id)
                    || obs.civilian_buildings.iter().any(|b| b.id == *building_id && b.team == obs.team_id);
                if !valid_b { return None; }
                let ids = self.claim_units(obs, ordered_units, engineer_ids, |u| u.kind == UnitKind::Engineer && !u.is_docked() && !u.is_garrisoned(), Some((9, 0.0, 0.0, *building_id, 0.0, 50)), true)?;
                Some(PlayerCommand::RepairOrAssist { player_id: *player_id, engineer_ids: ids, building_id: *building_id, shift_queue: *shift_queue })
            }
            PlayerCommand::RepairUnit { player_id, engineer_ids, unit_id, shift_queue } => {
                if !obs.my_units.iter().chain(obs.ally_units.iter()).any(|u| u.id == *unit_id && u.kind == UnitKind::Tank && !u.is_docked()) { return None; }
                let ids = self.claim_units(obs, ordered_units, engineer_ids, |u| u.kind == UnitKind::Engineer && !u.is_docked() && !u.is_garrisoned(), Some((10, 0.0, 0.0, *unit_id, 0.0, 35)), true)?;
                Some(PlayerCommand::RepairUnit { player_id: *player_id, engineer_ids: ids, unit_id: *unit_id, shift_queue: *shift_queue })
            }
            PlayerCommand::CollectScrap { player_id, engineer_ids, scrap_id, x, z, radius, shift_queue } => {
                if *scrap_id != 0 && !obs.visible_scrap.iter().any(|s| s.id == *scrap_id) { return None; }
                let ids = self.claim_units(obs, ordered_units, engineer_ids, |u| u.kind == UnitKind::Engineer && !u.is_docked() && !u.is_garrisoned(), Some((11, *x, *z, *scrap_id, 6.0, 140)), true)?;
                Some(PlayerCommand::CollectScrap { player_id: *player_id, engineer_ids: ids, scrap_id: *scrap_id, x: x.clamp(2.0, mw - 2.0), z: z.clamp(2.0, mh - 2.0), radius: radius.clamp(6.0, 64.0), shift_queue: *shift_queue })
            }
            PlayerCommand::EngineerAutoMode { player_id, engineer_ids, auto_repair, auto_reclaim, reclaim_center_x, reclaim_center_z, reclaim_radius } => {
                let ids = self.claim_units(obs, ordered_units, engineer_ids, |u| u.kind == UnitKind::Engineer && !u.auto_mode_enabled, None, false)?;
                Some(PlayerCommand::EngineerAutoMode { player_id: *player_id, engineer_ids: ids, auto_repair: *auto_repair, auto_reclaim: *auto_reclaim, reclaim_center_x: *reclaim_center_x, reclaim_center_z: *reclaim_center_z, reclaim_radius: reclaim_radius.clamp(8.0, 64.0) })
            }
            PlayerCommand::HelipadReload { player_id, heli_ids, helipad_id, shift_queue } => {
                let has_pad = obs.my_buildings.iter().chain(obs.ally_buildings.iter()).any(|b| b.kind == BuildingKind::Helipad && b.is_complete() && (*helipad_id == 0 || b.id == *helipad_id));
                if !has_pad { return None; }
                let ids = self.claim_units(obs, ordered_units, heli_ids, |u| u.kind == UnitKind::Helicopter && !u.is_docked(), Some((12, 0.0, 0.0, *helipad_id, 0.0, 40)), true)?;
                Some(PlayerCommand::HelipadReload { player_id: *player_id, heli_ids: ids, helipad_id: *helipad_id, shift_queue: *shift_queue })
            }
            PlayerCommand::RepairAtBuilding { player_id, unit_ids, building_id, shift_queue } => {
                let ids = self.claim_units(obs, ordered_units, unit_ids, |u| {
                    !u.is_docked() && matches!(u.kind, UnitKind::Tank | UnitKind::Helicopter)
                        && (u.hp < u.max_hp * 0.96 || (u.kind == UnitKind::Helicopter && u.rocket_count < 12))
                }, Some((13, 0.0, 0.0, *building_id, 0.0, 50)), true)?;
                Some(PlayerCommand::RepairAtBuilding { player_id: *player_id, unit_ids: ids, building_id: *building_id, shift_queue: *shift_queue })
            }
            PlayerCommand::EjectDocked { player_id, building_id } => {
                obs.my_buildings.iter().any(|b| b.id == *building_id && (b.is_repairing_unit() || b.is_reloading_heli()))
                    .then_some(PlayerCommand::EjectDocked { player_id: *player_id, building_id: *building_id })
            }
            PlayerCommand::LoadTransport { player_id, unit_ids, target_id, shift_queue } => {
                if find_u(*target_id).is_none_or(|u| u.kind != UnitKind::Helicopter || u.is_docked())
                    || self.is_dup(*target_id, 14, 0.0, 0.0, *target_id, tick, 0.0, 60)
                { return None; }
                let ids = self.claim_units(obs, ordered_units, unit_ids, |u| !u.is_docked() && !u.is_garrisoned(), None, false)?;
                Some(PlayerCommand::LoadTransport { player_id: *player_id, unit_ids: ids, target_id: *target_id, shift_queue: *shift_queue })
            }
            PlayerCommand::UnloadTransport { player_id, unit_ids, here, x, z, shift_queue } => {
                let ids = self.claim_units(obs, ordered_units, unit_ids, |u| u.kind == UnitKind::Helicopter && u.passengers > 0 && !u.is_docked(), Some((15, *x, *z, 0, 3.0, 45)), false)?;
                Some(PlayerCommand::UnloadTransport { player_id: *player_id, unit_ids: ids, here: *here, x: x.clamp(3.0, mw - 3.0), z: z.clamp(3.0, mh - 3.0), shift_queue: *shift_queue })
            }
            PlayerCommand::SetRally { player_id, building_id, x, z } => {
                if !obs.my_buildings.iter().any(|b| b.id == *building_id)
                    || self.bldg_last.get(building_id).is_some_and(|p| p.kind == 16 && (p.tx - *x).hypot(p.tz - *z) < 8.0)
                { return None; }
                Some(PlayerCommand::SetRally { player_id: *player_id, building_id: *building_id, x: x.clamp(4.0, mw - 4.0), z: z.clamp(4.0, mh - 4.0) })
            }
            PlayerCommand::Stop { player_id, unit_ids } => {
                let ids = self.claim_units(obs, ordered_units, unit_ids, |_| true, None, false)?;
                Some(PlayerCommand::Stop { player_id: *player_id, unit_ids: ids })
            }
            PlayerCommand::CancelQueue { .. } => None,
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn is_dup(&self, uid: u32, kind: u8, tx: f32, tz: f32, target_id: u32, tick: u32, pos_tol: f32, min_gap_ticks: u32) -> bool {
        let Some(prev) = self.unit_last.get(&uid) else { return false };
        if prev.kind != kind || tick.saturating_sub(prev.tick) >= min_gap_ticks { return false; }
        if target_id != 0 || prev.target_id != 0 { prev.target_id == target_id } else { (prev.tx - tx).hypot(prev.tz - tz) <= pos_tol }
    }

    fn record_sent(&mut self, tick: u32, cmd: &PlayerCommand) {
        match cmd {
            PlayerCommand::BuildOrder { engineer_id, x, z, .. } => { self.unit_last.insert(*engineer_id, SentRecord::new(tick, 1, *x, *z, 0)); }
            PlayerCommand::Move { unit_ids, x, z, .. } => self.mark_units(unit_ids, SentRecord::new(tick, 2, *x, *z, 0)),
            PlayerCommand::FormationMove { unit_ids, center_x, center_z, facing_rad, .. } => self.mark_units(unit_ids, SentRecord::with_facing(tick, 3, *center_x, *center_z, *facing_rad)),
            PlayerCommand::AttackMove { unit_ids, x, z, .. } => self.mark_units(unit_ids, SentRecord::new(tick, 4, *x, *z, 0)),
            PlayerCommand::AttackEntity { unit_ids, target_id, .. } => self.mark_units(unit_ids, SentRecord::new(tick, 5, 0.0, 0.0, *target_id)),
            PlayerCommand::Fortify { unit_ids, enable, .. } => self.mark_units(unit_ids, SentRecord::new(tick, 6, if enable == &Some(false) { 0.0 } else { 1.0 }, 0.0, 0)),
            PlayerCommand::Garrison { unit_ids, building_id, .. } => self.mark_units(unit_ids, SentRecord::new(tick, 7, 0.0, 0.0, *building_id)),
            PlayerCommand::Ungarrison { building_id, .. } => { self.bldg_last.insert(*building_id, SentRecord::new(tick, 8, 0.0, 0.0, 0)); }
            PlayerCommand::RepairOrAssist { engineer_ids, building_id, .. } => self.mark_units(engineer_ids, SentRecord::new(tick, 9, 0.0, 0.0, *building_id)),
            PlayerCommand::RepairUnit { engineer_ids, unit_id, .. } => self.mark_units(engineer_ids, SentRecord::new(tick, 10, 0.0, 0.0, *unit_id)),
            PlayerCommand::CollectScrap { engineer_ids, scrap_id, x, z, .. } => self.mark_units(engineer_ids, SentRecord::new(tick, 11, *x, *z, *scrap_id)),
            PlayerCommand::HelipadReload { heli_ids, helipad_id, .. } => self.mark_units(heli_ids, SentRecord::new(tick, 12, 0.0, 0.0, *helipad_id)),
            PlayerCommand::RepairAtBuilding { unit_ids, building_id, .. } => self.mark_units(unit_ids, SentRecord::new(tick, 13, 0.0, 0.0, *building_id)),
            PlayerCommand::LoadTransport { target_id, .. } => { self.unit_last.insert(*target_id, SentRecord::new(tick, 14, 0.0, 0.0, *target_id)); }
            PlayerCommand::UnloadTransport { unit_ids, x, z, .. } => self.mark_units(unit_ids, SentRecord::new(tick, 15, *x, *z, 0)),
            PlayerCommand::SetRally { building_id, x, z, .. } => { self.bldg_last.insert(*building_id, SentRecord::new(tick, 16, *x, *z, 0)); }
            PlayerCommand::ArtilleryCall { .. } => self.last_arty_tick = Some(tick),
            PlayerCommand::SmokeCall { .. } => self.last_smoke_tick = Some(tick),
            PlayerCommand::MapPing { .. } => self.last_ping_tick = Some(tick),
            _ => {}
        }
    }
}
