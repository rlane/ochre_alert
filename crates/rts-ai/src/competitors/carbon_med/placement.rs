//! Tech build-order selection and 4-pass crowded-map building placement resolver.

use rts_sim::terrain::footprint_tile_bounds;
use rts_sim::types::{BuildingKind, TerrainCell, UnitKind};
use rts_sim::vars::DefaultStats;
use crate::observe::BotObservation;
use super::memory::TacticalMemory;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TechFocus { ArmorFirst, AirFirst, Balanced }
impl TechFocus {
    pub fn for_player(player_id: u8) -> Self { match player_id % 3 { 0 => Self::ArmorFirst, 1 => Self::AirFirst, _ => Self::Balanced } }
}
#[derive(Debug, Clone, Copy, Default)]
pub struct BuildingCounts {
    pub barracks: usize, pub complete_barracks: usize, pub factories: usize, pub complete_factories: usize,
    pub helipads: usize, pub complete_helipads: usize, pub ally_factories: usize, pub ally_helipads: usize,
}

impl BuildingCounts {
    /// Tallies owned, completed, pending, and allied production buildings from observation and memory.
    pub fn from_obs(obs: &BotObservation<'_>, mem: &TacticalMemory) -> Self {
        let mut c = Self::default();
        for b in &obs.my_buildings {
            match b.kind {
                BuildingKind::Barracks => { c.barracks += 1; if b.is_complete() { c.complete_barracks += 1; } }
                BuildingKind::Factory => { c.factories += 1; if b.is_complete() { c.complete_factories += 1; } }
                BuildingKind::Helipad => { c.helipads += 1; if b.is_complete() { c.complete_helipads += 1; } }
                _ => {}
            }
        }
        if let Some(pb) = mem.pending_build.filter(|pb| !obs.my_buildings.iter().any(|b| b.kind == pb.kind && (b.x - pb.x).powi(2) + (b.z - pb.z).powi(2) < 9.0 * 9.0)) {
            match pb.kind { BuildingKind::Barracks => c.barracks += 1, BuildingKind::Factory => c.factories += 1, BuildingKind::Helipad => c.helipads += 1, _ => {} }
        }
        for b in &obs.ally_buildings {
            match b.kind { BuildingKind::Factory => c.ally_factories += 1, BuildingKind::Helipad => c.ally_helipads += 1, _ => {} }
        }
        c
    }
}

/// Returns `(distinct_ally_count, own_team_slot_index)` computed from visible allied owners.
pub fn team_role_info(obs: &BotObservation<'_>) -> (usize, usize) {
    let mut mask = 0u64;
    for u in &obs.ally_units { if u.owner < 64 && u.owner != obs.player_id { mask |= 1u64 << u.owner; } }
    for b in &obs.ally_buildings { if b.owner < 64 && b.owner != obs.player_id { mask |= 1u64 << b.owner; } }
    let lower_mask = if obs.player_id > 0 && obs.player_id < 64 { mask & ((1u64 << obs.player_id) - 1) } else { 0 };
    (mask.count_ones() as usize, lower_mask.count_ones() as usize)
}

/// Chooses the next production building and credit threshold to construct or save toward.
pub fn desired_next_building(obs: &BotObservation<'_>, mem: &TacticalMemory, focus: TechFocus, allow_full_tech: bool, for_savings: bool) -> Option<(BuildingKind, f32)> {
    let mut bc = BuildingCounts::from_obs(obs, mem);
    if for_savings {
        if let Some(pb) = mem.pending_build.filter(|pb| !obs.my_buildings.iter().any(|b| b.kind == pb.kind && (b.x - pb.x).powi(2) + (b.z - pb.z).powi(2) < 9.0 * 9.0)) {
            match pb.kind {
                BuildingKind::Barracks => bc.barracks = bc.barracks.saturating_sub(1),
                BuildingKind::Factory => bc.factories = bc.factories.saturating_sub(1),
                BuildingKind::Helipad => bc.helipads = bc.helipads.saturating_sub(1),
                _ => {}
            }
        }
    }

    let (distinct_allies, team_slot) = team_role_info(obs);
    let (is_big_team, is_2v2) = (distinct_allies >= 3, distinct_allies == 1 || distinct_allies == 2);
    let cost_of = |k: BuildingKind| Some((k, k.credit_cost() as f32));

    if bc.barracks == 0 { return cost_of(BuildingKind::Barracks); }
    if bc.complete_barracks == 0 { return None; }
    if !allow_full_tech { return if bc.factories == 0 { cost_of(BuildingKind::Factory) } else { None }; }

    let (my_tanks, enemy_air) = (obs.my_units.iter().filter(|u| u.kind == UnitKind::Tank).count(), mem.enemy_has_active_air(obs.tick));
    let want_helipad_now = if is_2v2 {
        (enemy_air && bc.ally_helipads == 0 && (team_slot == 1 || obs.ally_buildings.is_empty())) || (bc.factories >= 2 && my_tanks >= 6 && obs.economy.credits >= 1850.0)
    } else if is_big_team {
        (team_slot == 1 && my_tanks >= 3) || enemy_air || obs.economy.credits >= 1600.0
    } else {
        enemy_air || (bc.factories >= 2 && my_tanks >= 6 && obs.economy.credits >= 1650.0) || obs.economy.credits >= 2450.0
    };

    match if !is_big_team { TechFocus::ArmorFirst } else { focus } {
        TechFocus::ArmorFirst | TechFocus::Balanced => {
            if bc.factories == 0 { return cost_of(BuildingKind::Factory); }
            if bc.complete_factories == 0 { return None; }
            if bc.helipads == 0 && want_helipad_now && enemy_air { return cost_of(BuildingKind::Helipad); }
        }
        TechFocus::AirFirst => {
            if bc.helipads == 0 { return cost_of(BuildingKind::Helipad); }
            if bc.factories == 0 && (my_tanks == 0 || want_helipad_now || obs.economy.credits >= 1200.0) { return cost_of(BuildingKind::Factory); }
        }
    }

    if bc.factories < 2 && bc.complete_factories >= 1 && (mem.saving_second_factory || obs.economy.credits >= 2250.0) {
        return cost_of(BuildingKind::Factory);
    }
    if (bc.helipads == 0 && want_helipad_now) || (obs.economy.credits >= 2500.0 && bc.helipads < 2 && enemy_air) { return cost_of(BuildingKind::Helipad); }
    if obs.economy.credits >= 2200.0 && bc.barracks < 2 { return cost_of(BuildingKind::Barracks); }
    None
}

#[inline] pub fn snap_build_center(coord: f32, footprint: u8) -> f32 { if footprint.is_multiple_of(2) { coord.round() } else { coord.floor() + 0.5 } }
fn clear_of_ally_builder(obs: &BotObservation<'_>, cx: f32, cz: f32, keepout: f32) -> bool {
    !obs.ally_units.iter().any(|a| a.kind == UnitKind::Engineer && (a.x - cx).powi(2) + (a.z - cz).powi(2) < keepout * keepout
        && !obs.ally_buildings.iter().any(|ab| ab.is_complete() && (a.x - ab.x).powi(2) + (a.z - ab.z).powi(2) < 7.0 * 7.0))
}

pub fn is_valid_build_site(obs: &BotObservation<'_>, kind: BuildingKind, cx: f32, cz: f32) -> bool {
    if !crate::planner::is_valid_build_site_with_spacing(obs, kind, cx, cz, 2.6) { return false; }
    let (fx, fz) = kind.footprint();
    let (min_x, max_x, min_z, max_z) = footprint_tile_bounds(cx, cz, fx, fz);
    let (w, h) = (obs.map_width as i32, obs.map_height as i32);

    for iz in (min_z - 1)..=(max_z + 1) {
        if iz < 4 || iz >= h - 4 { return false; }
        for ix in (min_x - 1)..=(max_x + 1) {
            if ix < 4 || ix >= w - 4 { return false; }
            if !obs.terrain.is_terrain_passable(UnitKind::Tank, ix as f32 + 0.5, iz as f32 + 0.5)
                && ((iz >= min_z && iz <= max_z && ix >= min_x && ix <= max_x)
                    || matches!(obs.terrain.cell_at(ix as u32, iz as u32), TerrainCell::Water | TerrainCell::Cliff | TerrainCell::Bridge))
            { return false; }
        }
    }
    for br in &obs.terrain.bridges {
        let ((mx, mz), hl) = (((br.x0 + br.x1) * 0.5, (br.z0 + br.z1) * 0.5), (((br.x1 - br.x0).powi(2) + (br.z1 - br.z0).powi(2)).sqrt() * 0.5) + 6.0);
        if (cx - mx).powi(2) + (cz - mz).powi(2) < hl * hl { return false; }
    }
    clear_of_ally_builder(obs, cx, cz, 7.8)
        && !obs.my_units.iter().any(|u| (u.is_fortified() || u.is_fortifying()) && (u.x - cx).abs() <= (fx as f32 * 0.5 + 1.4) && (u.z - cz).abs() <= (fz as f32 * 0.5 + 1.4))
        && !obs.enemy_units.iter().any(|e| if e.kind == UnitKind::Engineer { (e.x - cx).abs() <= (fx as f32 * 0.5 + 2.0) && (e.z - cz).abs() <= (fz as f32 * 0.5 + 2.0) } else { (e.x - cx).powi(2) + (e.z - cz).powi(2) < 18.5 * 18.5 })
}

pub fn is_valid_build_site_relaxed(obs: &BotObservation<'_>, kind: BuildingKind, cx: f32, cz: f32) -> bool {
    let (fx, fz) = kind.footprint();
    crate::planner::is_valid_build_site_with_spacing(obs, kind, cx, cz, 1.2)
        && clear_of_ally_builder(obs, cx, cz, 6.8)
        && !obs.enemy_units.iter().any(|e| if e.kind == UnitKind::Engineer { (e.x - cx).abs() <= (fx as f32 * 0.5 + 1.5) && (e.z - cz).abs() <= (fz as f32 * 0.5 + 1.5) } else { (e.x - cx).powi(2) + (e.z - cz).powi(2) < 13.5 * 13.5 })
}

pub fn find_build_site(obs: &BotObservation<'_>, kind: BuildingKind, anchor_x: f32, anchor_z: f32, player_id: u8, attempt_offset: u32, failed_sites: &[(f32, f32)]) -> Option<(f32, f32)> {
    let toward_center = (obs.map_height as f32 * 0.5 - anchor_z).atan2(obs.map_width as f32 * 0.5 - anchor_x);
    let (distinct_allies, team_slot) = team_role_info(obs);
    let own_factories = obs.my_buildings.iter().filter(|b| b.kind == BuildingKind::Factory).count();

    let base_angle = if kind == BuildingKind::Factory && own_factories >= 1 {
        toward_center + (if (team_slot + player_id as usize).is_multiple_of(2) { 0.78 } else { -0.78 }) + ((attempt_offset as f32) * 0.72)
    } else if matches!(kind, BuildingKind::Factory | BuildingKind::Helipad) {
        let near_threat = obs.enemy_units.iter().filter(|e| e.kind != UnitKind::Engineer && (e.x - anchor_x).powi(2) + (e.z - anchor_z).powi(2) < 62.0 * 62.0)
            .min_by(|a, b| ((a.x - anchor_x).powi(2) + (a.z - anchor_z).powi(2)).total_cmp(&((b.x - anchor_x).powi(2) + (b.z - anchor_z).powi(2))));
        let away_ang = near_threat.map(|e| (anchor_z - e.z).atan2(anchor_x - e.x)).unwrap_or(toward_center + std::f32::consts::PI);
        let slot_sign = if distinct_allies >= 1 && team_slot.is_multiple_of(2) { -1.0 } else { 1.0 };
        let side = if near_threat.is_some() { 0.0 } else if kind == BuildingKind::Helipad { 0.65 * slot_sign } else if distinct_allies >= 1 { 0.85 * slot_sign } else { -0.35 };
        away_ang + side + ((attempt_offset as f32) * 0.75)
    } else if obs.my_buildings.is_empty() && attempt_offset == 0 && obs.ally_units.len() < 3 {
        toward_center + ((player_id % 2) as f32 - 0.5) * 0.25
    } else {
        (toward_center + (player_id as f32) * 1.15 + (attempt_offset as f32) * 0.93) % std::f32::consts::TAU
    };

    let (fx, fz) = kind.footprint();
    let is_failed = |cx: f32, cz: f32| failed_sites.iter().any(|&(rx, rz)| (cx - rx).powi(2) + (cz - rz).powi(2) < 3.4 * 3.4);

    if obs.my_buildings.is_empty() && attempt_offset == 0 {
        let (sx, sz) = (snap_build_center(anchor_x, fx), snap_build_center(anchor_z, fz));
        if !is_failed(sx, sz) && is_valid_build_site(obs, kind, sx, sz) { return Some((sx, sz)); }
    }
    for ring in 1..=38 {
        let (radius, samples) = (if ring == 1 && obs.my_buildings.is_empty() { 3.8 } else { (ring as f32) * 3.0 + 1.0 }, (8 + ring * 3).min(64));
        for s in 0..samples {
            let step_idx = if s % 2 == 0 { (s / 2) as f32 } else { -(((s + 1) / 2) as f32) };
            let ang = base_angle + step_idx * (std::f32::consts::TAU / (samples as f32));
            let (cx, cz) = (snap_build_center(anchor_x + ang.cos() * radius, fx), snap_build_center(anchor_z + ang.sin() * radius, fz));
            if !is_failed(cx, cz) && is_valid_build_site(obs, kind, cx, cz) { return Some((cx, cz)); }
        }
    }

    let (base_ix, base_iz) = (snap_build_center(anchor_x, fx), snap_build_center(anchor_z, fz));
    for relaxed in [false, true] {
        for r in 2..=(if relaxed { 48_i32 } else { 34_i32 }) {
            let mut best_in_ring: Option<(f32, f32, f32)> = None;
            for dz in -r..=r {
                for dx in -r..=r {
                    if dx.abs() != r && dz.abs() != r { continue; }
                    let (cx, cz) = (base_ix + (dx * 2) as f32, base_iz + (dz * 2) as f32);
                    if !is_failed(cx, cz) && if relaxed { is_valid_build_site_relaxed(obs, kind, cx, cz) } else { is_valid_build_site(obs, kind, cx, cz) } {
                        let d2 = (cx - anchor_x).powi(2) + (cz - anchor_z).powi(2);
                        if best_in_ring.is_none_or(|b| d2 < b.0) { best_in_ring = Some((d2, cx, cz)); }
                    }
                }
            }
            if let Some((_, bx, bz)) = best_in_ring { return Some((bx, bz)); }
        }
    }
    None
}

#[allow(clippy::too_many_arguments)]
pub fn find_build_site_with_fallback(obs: &BotObservation<'_>, kind: BuildingKind, ax: f32, az: f32, builder_pos: Option<(f32, f32)>, pid: u8, off: u32, failed: &[(f32, f32)]) -> Option<(f32, f32)> {
    if let Some(pt) = find_build_site(obs, kind, ax, az, pid, off, failed) { return Some(pt); }
    if let Some((ex, ez)) = builder_pos.filter(|&(ex, ez)| (ex - ax).powi(2) + (ez - az).powi(2) > 9.0 * 9.0) {
        if let Some(pt) = find_build_site(obs, kind, ex, ez, pid, off, failed) { return Some(pt); }
    }
    for b in obs.my_buildings.iter().chain(obs.ally_buildings.iter()) {
        if (b.x - ax).powi(2) + (b.z - az).powi(2) > 12.0 * 12.0 {
            if let Some(pt) = find_build_site(obs, kind, b.x, b.z, pid, off, failed) { return Some(pt); }
        }
    }
    if !failed.is_empty() {
        if let Some(pt) = find_build_site(obs, kind, ax, az, pid, off, &[]) { return Some(pt); }
        if let Some((ex, ez)) = builder_pos { return find_build_site(obs, kind, ex, ez, pid, off, &[]); }
    }
    None
}
