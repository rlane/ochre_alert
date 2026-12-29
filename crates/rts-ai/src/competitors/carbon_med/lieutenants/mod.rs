//! Specialized tactical Lieutenant implementations & compact command constructors.

pub mod airlift_drop;
pub mod armored_line;
pub mod flank_raider;
pub mod gunship_wing;
pub mod pioneer;
pub mod qrf_defense;
pub mod recon_ambush;
pub mod trench_siege;

use rts_sim::types::{BuildingKind, UnitKind};
use rts_sim::vars::DefaultStats;
use rts_sim::PlayerCommand;

use crate::competitors::carbon_med::interface::{
    Lieutenant, LieutenantId, LieutenantOutput, LieutenantReport, MissionStatus, OrderIntent,
    OrderPriority,
};
use crate::observe::{BotObservation, ObservedUnit};

/// Serializable snapshot of any concrete [`Lieutenant`].
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub enum LieutenantState {
    Pioneer(pioneer::PioneerLieutenant),
    FlankRaider(flank_raider::FlankRaiderLieutenant),
    GunshipWing(gunship_wing::GunshipWingLieutenant),
    ReconAmbush(recon_ambush::ReconAmbushLieutenant),
    QrfDefense(qrf_defense::QrfDefenseLieutenant),
    ArmoredLine(armored_line::ArmoredLineLieutenant),
    AirliftDrop(airlift_drop::AirliftDropLieutenant),
    TrenchSiege(trench_siege::TrenchSiegeLieutenant),
}

impl LieutenantState {
    pub fn into_boxed(self) -> Box<dyn Lieutenant> {
        match self {
            Self::Pioneer(lt) => Box::new(lt),
            Self::FlankRaider(lt) => Box::new(lt),
            Self::GunshipWing(lt) => Box::new(lt),
            Self::ReconAmbush(lt) => Box::new(lt),
            Self::QrfDefense(lt) => Box::new(lt),
            Self::ArmoredLine(lt) => Box::new(lt),
            Self::AirliftDrop(lt) => Box::new(lt),
            Self::TrenchSiege(lt) => Box::new(lt),
        }
    }
}

pub fn resolve_units(obs: &BotObservation<'_>, ids: &[u32]) -> Vec<ObservedUnit> {
    ids.iter().filter_map(|&id| obs.my_units.iter().find(|u| u.id == id).copied()).collect()
}

pub fn centroid(units: &[ObservedUnit]) -> Option<(f32, f32)> {
    (!units.is_empty()).then(|| {
        let n = units.len() as f32;
        (units.iter().map(|u| u.x).sum::<f32>() / n, units.iter().map(|u| u.z).sum::<f32>() / n)
    })
}

pub fn combat_value(units: &[ObservedUnit]) -> f32 {
    units.iter()
        .filter(|u| u.kind != UnitKind::Engineer)
        .map(|u| u.kind.credit_cost() as f32 * (0.35 + 0.65 * (u.hp / u.max_hp.max(1.0))))
        .sum()
}

pub fn nearest_enemy(
    obs: &BotObservation<'_>, x: f32, z: f32, max_dist: f32, pred: impl Fn(&ObservedUnit) -> bool,
) -> Option<(ObservedUnit, f32)> {
    obs.enemy_units.iter()
        .filter(|e| pred(e))
        .map(|&e| (e, (e.x - x).hypot(e.z - z)))
        .filter(|&(_, d)| d <= max_dist)
        .min_by(|a, b| a.1.total_cmp(&b.1))
}

pub fn pick_focus_target(
    obs: &BotObservation<'_>, cx: f32, cz: f32, max_range: f32, prefer_buildings: bool,
) -> Option<u32> {
    let best_u = obs.enemy_units.iter()
        .filter(|e| !e.is_docked() && (e.x - cx).hypot(e.z - cz) <= max_range)
        .map(|e| {
            let d = (e.x - cx).hypot(e.z - cz);
            let hp = e.hp / e.max_hp.max(1.0);
            let w = match e.kind {
                UnitKind::Helicopter => 0.55,
                UnitKind::Tank => 0.70,
                UnitKind::Engineer => 0.68,
                UnitKind::Infantry if e.is_fortified() || e.is_garrisoned() => 1.30,
                UnitKind::Infantry => 0.85,
            };
            ((d + 8.0) * (0.45 + 0.55 * hp) * w, e.id)
        })
        .min_by(|a, b| a.0.total_cmp(&b.0));
    if prefer_buildings || best_u.is_none() {
        let best_b = obs.enemy_buildings.iter()
            .filter(|b| b.kind.is_production() && !b.kind.is_indestructible() && (b.x - cx).hypot(b.z - cz) <= max_range + 4.0)
            .map(|b| (((b.x - cx).hypot(b.z - cz) + 6.0) * (0.5 + 0.5 * (b.hp / b.max_hp.max(1.0))), b.id))
            .min_by(|a, b| a.0.total_cmp(&b.0));
        if let Some((_, bid)) = best_b {
            if prefer_buildings || best_u.is_none() { return Some(bid); }
        }
    }
    best_u.map(|x| x.1)
}

#[inline]
pub fn lt_move(id: LieutenantId, p: OrderPriority, pid: u8, unit_ids: Vec<u32>, x: f32, z: f32, tag: &'static str) -> OrderIntent {
    OrderIntent::from_lt(id, p, PlayerCommand::Move { player_id: pid, unit_ids, x, z, shift_queue: false }, tag)
}
#[inline]
#[allow(clippy::too_many_arguments)]
pub fn lt_form(id: LieutenantId, p: OrderPriority, pid: u8, unit_ids: Vec<u32>, cx: f32, cz: f32, facing: f32, spacing: f32, depth: usize, tag: &'static str) -> OrderIntent {
    let sp = rts_sim::formation::encode_player_formation_spacing(spacing, depth, false);
    OrderIntent::from_lt(id, p, PlayerCommand::FormationMove { player_id: pid, unit_ids, center_x: cx, center_z: cz, facing_rad: facing, spacing: sp, shift_queue: false }, tag)
}
#[inline]
pub fn lt_attack(id: LieutenantId, p: OrderPriority, pid: u8, unit_ids: Vec<u32>, target_id: u32, tag: &'static str) -> OrderIntent {
    OrderIntent::from_lt(id, p, PlayerCommand::AttackEntity { player_id: pid, unit_ids, target_id, shift_queue: false }, tag)
}
#[inline]
pub fn lt_fortify(id: LieutenantId, p: OrderPriority, pid: u8, unit_ids: Vec<u32>, enable: bool, tag: &'static str) -> OrderIntent {
    OrderIntent::from_lt(id, p, PlayerCommand::Fortify { player_id: pid, unit_ids, enable: Some(enable), shift_queue: false }, tag)
}
#[inline]
pub fn lt_hold_fire(id: LieutenantId, p: OrderPriority, pid: u8, unit_ids: Vec<u32>, enable: bool, tag: &'static str) -> OrderIntent {
    OrderIntent::from_lt(id, p, PlayerCommand::HoldFire { player_id: pid, unit_ids, enable: Some(enable) }, tag)
}
#[inline]
pub fn lt_garrison(id: LieutenantId, p: OrderPriority, pid: u8, unit_ids: Vec<u32>, building_id: u32, tag: &'static str) -> OrderIntent {
    OrderIntent::from_lt(id, p, PlayerCommand::Garrison { player_id: pid, unit_ids, building_id, shift_queue: false }, tag)
}
#[inline]
pub fn lt_ungarrison(id: LieutenantId, p: OrderPriority, pid: u8, building_id: u32, tag: &'static str) -> OrderIntent {
    OrderIntent::from_lt(id, p, PlayerCommand::Ungarrison { player_id: pid, building_id }, tag)
}
#[inline]
pub fn lt_repair_bldg(id: LieutenantId, p: OrderPriority, pid: u8, engineer_ids: Vec<u32>, building_id: u32, tag: &'static str) -> OrderIntent {
    OrderIntent::from_lt(id, p, PlayerCommand::RepairOrAssist { player_id: pid, engineer_ids, building_id, shift_queue: false }, tag)
}
#[inline]
pub fn lt_repair_unit(id: LieutenantId, p: OrderPriority, pid: u8, engineer_ids: Vec<u32>, unit_id: u32, tag: &'static str) -> OrderIntent {
    OrderIntent::from_lt(id, p, PlayerCommand::RepairUnit { player_id: pid, engineer_ids, unit_id, shift_queue: false }, tag)
}
#[inline]
pub fn lt_scrap(id: LieutenantId, p: OrderPriority, pid: u8, engineer_ids: Vec<u32>, x: f32, z: f32, radius: f32, tag: &'static str) -> OrderIntent {
    OrderIntent::from_lt(id, p, PlayerCommand::CollectScrap { player_id: pid, engineer_ids, scrap_id: 0, x, z, radius, shift_queue: false }, tag)
}
#[inline]
#[allow(clippy::too_many_arguments)]
pub fn lt_scrap_id(id: LieutenantId, p: OrderPriority, pid: u8, engineer_ids: Vec<u32>, scrap_id: u32, x: f32, z: f32, tag: &'static str) -> OrderIntent {
    OrderIntent::from_lt(id, p, PlayerCommand::CollectScrap { player_id: pid, engineer_ids, scrap_id, x, z, radius: 16.0, shift_queue: false }, tag)
}
#[inline]
pub fn lt_build(id: LieutenantId, p: OrderPriority, pid: u8, engineer_id: u32, kind: BuildingKind, x: f32, z: f32, tag: &'static str) -> OrderIntent {
    OrderIntent::from_lt(id, p, PlayerCommand::BuildOrder { player_id: pid, engineer_id, kind, x, z, shift_queue: false }, tag)
}
#[inline]
pub fn lt_reload_heli(id: LieutenantId, p: OrderPriority, pid: u8, heli_ids: Vec<u32>, tag: &'static str) -> OrderIntent {
    OrderIntent::from_lt(id, p, PlayerCommand::HelipadReload { player_id: pid, heli_ids, helipad_id: 0, shift_queue: false }, tag)
}
#[inline]
pub fn lt_dock_repair(id: LieutenantId, p: OrderPriority, pid: u8, unit_ids: Vec<u32>, tag: &'static str) -> OrderIntent {
    OrderIntent::from_lt(id, p, PlayerCommand::RepairAtBuilding { player_id: pid, unit_ids, building_id: 0, shift_queue: false }, tag)
}
#[inline]
pub fn lt_eject(id: LieutenantId, p: OrderPriority, pid: u8, building_id: u32, tag: &'static str) -> OrderIntent {
    OrderIntent::from_lt(id, p, PlayerCommand::EjectDocked { player_id: pid, building_id }, tag)
}
#[inline]
pub fn lt_load(id: LieutenantId, p: OrderPriority, pid: u8, unit_ids: Vec<u32>, target_id: u32, tag: &'static str) -> OrderIntent {
    OrderIntent::from_lt(id, p, PlayerCommand::LoadTransport { player_id: pid, unit_ids, target_id, shift_queue: false }, tag)
}
#[inline]
pub fn lt_unload(id: LieutenantId, p: OrderPriority, pid: u8, unit_ids: Vec<u32>, x: f32, z: f32, tag: &'static str) -> OrderIntent {
    OrderIntent::from_lt(id, p, PlayerCommand::UnloadTransport { player_id: pid, unit_ids, here: false, x, z, shift_queue: false }, tag)
}
pub fn idle_output(id: LieutenantId, role: &'static str, intents: Vec<OrderIntent>, support_requests: Vec<crate::competitors::carbon_med::interface::SupportRequest>, status: MissionStatus, local_enemy_value: f32, needs_reinforcements: Option<(UnitKind, usize)>) -> LieutenantOutput {
    LieutenantOutput {
        intents, support_requests,
        report: LieutenantReport { id, role, assigned_count: 0, combat_ready_value: 0.0, centroid: None, status, local_enemy_value, needs_reinforcements },
    }
}
