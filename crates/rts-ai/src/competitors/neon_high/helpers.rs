//! Shared math, observation queries, and `PlayerCommand` builders for `neon_high`.

use rts_sim::types::{BuildingKind, MapPingKind, PlayerCommand, UnitKind};

use crate::apm::CommandPriority;
use crate::observe::{BotObservation, ObservedBuilding, ObservedUnit};

pub type CmdVec = Vec<(CommandPriority, PlayerCommand)>;

#[inline]
pub fn dist_sq(ax: f32, az: f32, bx: f32, bz: f32) -> f32 {
    let (dx, dz) = (ax - bx, az - bz);
    dx * dx + dz * dz
}

#[inline]
pub fn dist(ax: f32, az: f32, bx: f32, bz: f32) -> f32 {
    dist_sq(ax, az, bx, bz).sqrt()
}

#[inline]
pub fn in_r(ax: f32, az: f32, bx: f32, bz: f32, r: f32) -> bool {
    dist_sq(ax, az, bx, bz) < r * r
}

#[inline]
pub fn in_r_le(ax: f32, az: f32, bx: f32, bz: f32, r: f32) -> bool {
    dist_sq(ax, az, bx, bz) <= r * r
}

#[inline]
pub fn hp_frac(hp: f32, max_hp: f32) -> f32 {
    hp / max_hp.max(1.0)
}

#[inline]
pub fn clamp_pos(obs: &BotObservation<'_>, x: f32, z: f32, m: f32) -> (f32, f32) {
    (x.clamp(m, obs.map_width as f32 - m), z.clamp(m, obs.map_height as f32 - m))
}

#[inline]
#[allow(clippy::too_many_arguments)]
pub fn step_along(obs: &BotObservation<'_>, ox: f32, oz: f32, dx: f32, dz: f32, min_d: f32, len: f32, m: f32) -> (f32, f32) {
    let d = (dx * dx + dz * dz).sqrt().max(min_d);
    clamp_pos(obs, ox + (dx / d) * len, oz + (dz / d) * len, m)
}

#[inline]
pub fn civ_rad(c: &ObservedBuilding) -> f32 {
    (c.footprint_x.max(c.footprint_z) as f32) * 0.5
}

#[inline]
pub fn has_complete(obs: &BotObservation<'_>, kind: BuildingKind) -> bool {
    obs.my_buildings.iter().any(|b| b.kind == kind && b.is_complete())
}

#[inline]
pub fn count_kind(units: &[ObservedUnit], kind: UnitKind) -> usize {
    units.iter().filter(|u| u.kind == kind).count()
}

#[inline]
pub fn team_units<'a>(obs: &'a BotObservation<'a>) -> impl Iterator<Item = &'a ObservedUnit> {
    obs.my_units.iter().chain(obs.ally_units.iter())
}

#[inline]
pub fn team_bldgs<'a>(obs: &'a BotObservation<'a>) -> impl Iterator<Item = &'a ObservedBuilding> {
    obs.my_buildings.iter().chain(obs.ally_buildings.iter())
}

#[inline]
pub fn min_score<T, I: Iterator<Item = T>>(it: I, mut score: impl FnMut(&T) -> f32) -> Option<T> {
    it.min_by(|a, b| score(a).total_cmp(&score(b)))
}

#[inline]
pub fn enemy_in_threat_r(e: &ObservedUnit, x: f32, z: f32, tank_r: f32, heli_r: f32, inf_r: f32) -> bool {
    let r = match e.kind {
        UnitKind::Tank => tank_r,
        UnitKind::Helicopter => heli_r,
        UnitKind::Infantry => inf_r,
        UnitKind::Engineer => return false,
    };
    in_r(e.x, e.z, x, z, r)
}

#[inline]
pub fn push_move(out: &mut CmdVec, p: CommandPriority, pid: u8, unit_ids: Vec<u32>, x: f32, z: f32) {
    out.push((p, PlayerCommand::Move { player_id: pid, unit_ids, x, z, shift_queue: false }));
}

#[inline]
pub fn push_attack_move(out: &mut CmdVec, p: CommandPriority, pid: u8, unit_ids: Vec<u32>, x: f32, z: f32) {
    out.push((p, PlayerCommand::AttackMove { player_id: pid, unit_ids, x, z, shift_queue: false }));
}

#[inline]
#[allow(clippy::too_many_arguments)]
pub fn push_formation(out: &mut CmdVec, p: CommandPriority, pid: u8, unit_ids: Vec<u32>, cx: f32, cz: f32, facing_rad: f32, spacing: f32) {
    out.push((p, PlayerCommand::FormationMove { player_id: pid, unit_ids, center_x: cx, center_z: cz, facing_rad, spacing, shift_queue: false }));
}

#[inline]
pub fn push_attack(out: &mut CmdVec, p: CommandPriority, pid: u8, unit_ids: Vec<u32>, target_id: u32) {
    out.push((p, PlayerCommand::AttackEntity { player_id: pid, unit_ids, target_id, shift_queue: false }));
}

#[inline]
pub fn push_queue(out: &mut CmdVec, pid: u8, building_id: u32, kind: UnitKind) {
    out.push((CommandPriority::MacroProduction, PlayerCommand::QueueUnit { player_id: pid, building_id, kind }));
}

#[inline]
pub fn push_fortify(out: &mut CmdVec, p: CommandPriority, pid: u8, unit_ids: Vec<u32>) {
    out.push((p, PlayerCommand::Fortify { player_id: pid, unit_ids, enable: Some(true), shift_queue: false }));
}

#[inline]
pub fn push_hold_fire(out: &mut CmdVec, p: CommandPriority, pid: u8, unit_ids: Vec<u32>, enable: bool) {
    out.push((p, PlayerCommand::HoldFire { player_id: pid, unit_ids, enable: Some(enable) }));
}

#[inline]
pub fn push_dock(out: &mut CmdVec, p: CommandPriority, pid: u8, unit_ids: Vec<u32>, building_id: u32) {
    out.push((p, PlayerCommand::RepairAtBuilding { player_id: pid, unit_ids, building_id, shift_queue: false }));
}

#[inline]
pub fn push_repair_bldg(out: &mut CmdVec, p: CommandPriority, pid: u8, engineer_ids: Vec<u32>, building_id: u32) {
    out.push((p, PlayerCommand::RepairOrAssist { player_id: pid, engineer_ids, building_id, shift_queue: false }));
}

#[inline]
pub fn push_repair_unit(out: &mut CmdVec, pid: u8, engineer_ids: Vec<u32>, unit_id: u32) {
    out.push((CommandPriority::TacticalMicro, PlayerCommand::RepairUnit { player_id: pid, engineer_ids, unit_id, shift_queue: false }));
}

#[inline]
pub fn push_garrison(out: &mut CmdVec, pid: u8, unit_ids: Vec<u32>, building_id: u32) {
    out.push((CommandPriority::TacticalMicro, PlayerCommand::Garrison { player_id: pid, unit_ids, building_id, shift_queue: false }));
}

#[inline]
pub fn push_ungarrison(out: &mut CmdVec, p: CommandPriority, pid: u8, building_id: u32) {
    out.push((p, PlayerCommand::Ungarrison { player_id: pid, building_id }));
}

#[inline]
pub fn push_ping(out: &mut CmdVec, pid: u8, kind: MapPingKind, x: f32, z: f32) {
    out.push((CommandPriority::Housekeeping, PlayerCommand::MapPing { player_id: pid, kind, x, z }));
}

#[inline]
pub fn push_build(out: &mut CmdVec, pid: u8, engineer_id: u32, kind: BuildingKind, x: f32, z: f32) {
    out.push((CommandPriority::MacroProduction, PlayerCommand::BuildOrder { player_id: pid, engineer_id, kind, x, z, shift_queue: false }));
}

#[inline]
pub fn push_scrap(out: &mut CmdVec, pid: u8, eng_id: u32, scrap_id: u32, x: f32, z: f32) {
    out.push((CommandPriority::TacticalMicro, PlayerCommand::CollectScrap { player_id: pid, engineer_ids: vec![eng_id], scrap_id, x, z, radius: 24.0, shift_queue: false }));
}
