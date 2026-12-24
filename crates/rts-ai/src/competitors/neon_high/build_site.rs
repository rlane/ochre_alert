//! Tech progression (`desired_next_building`) and crowded-map build-site search.

use rts_sim::types::{BuildingKind, UnitKind};
use rts_sim::vars::DefaultStats;

use crate::observe::BotObservation;
use super::helpers::{civ_rad, count_kind, dist_sq, has_complete, in_r, min_score};
use super::state::TacticalMemory;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TechFocus { ArmorFirst, AirFirst, Balanced }

impl TechFocus {
    pub fn for_player(player_id: u8) -> Self {
        match player_id % 3 { 0 => Self::ArmorFirst, 1 => Self::AirFirst, _ => Self::Balanced }
    }
}

pub fn desired_next_building(obs: &BotObservation<'_>, mem: &TacticalMemory, focus: TechFocus, allow_full_tech: bool) -> Option<(BuildingKind, f32)> {
    let (mut barracks, mut factories, mut helipads) = (0usize, 0usize, 0usize);
    for b in &obs.my_buildings {
        match b.kind { BuildingKind::Barracks => barracks += 1, BuildingKind::Factory => factories += 1, BuildingKind::Helipad => helipads += 1, _ => {} }
    }
    let cost_of = |k: BuildingKind| (k, k.credit_cost() as f32);
    if barracks == 0 { return Some(cost_of(BuildingKind::Barracks)); }
    if !has_complete(obs, BuildingKind::Barracks) { return None; }
    if !allow_full_tech { return (factories == 0).then(|| cost_of(BuildingKind::Factory)); }

    let my_tanks = count_kind(&obs.my_units, UnitKind::Tank) + mem.queued_count(UnitKind::Tank);
    let my_helis = count_kind(&obs.my_units, UnitKind::Helicopter) + mem.queued_count(UnitKind::Helicopter);
    let is_2v2 = mem.is_2v2();
    let eff_focus = if mem.is_large_team() { focus } else { TechFocus::ArmorFirst };
    let large_map = obs.map_width.max(obs.map_height) >= 300;
    let rich = mem.intel.owned_derricks >= 2;
    let cr = obs.economy.credits;

    let want_fac2 = factories == 1
        && ((mem.intel.owned_derricks >= 3 && my_tanks >= 5 && cr >= 1250.0)
            || (rich && my_tanks >= 5 && cr >= 1500.0)
            || (my_tanks >= 6 && cr >= 1750.0));
    let allow_t2_2 = if mem.saving_helipad_latch || (mem.intel.enemy_has_air && my_tanks >= 2) {
        true
    } else if is_2v2 && !mem.is_lead_2v2_slot(obs) {
        factories >= 2 && rich && my_tanks >= 6 && cr >= 1750.0
    } else {
        (factories >= 2 && large_map && mem.intel.owned_derricks >= 3 && my_tanks >= 7 && cr >= 1650.0)
            || (factories >= 2 && rich && my_tanks >= 8 && cr >= 1950.0)
    };

    match eff_focus {
        TechFocus::ArmorFirst | TechFocus::Balanced => {
            if factories == 0 { return Some(cost_of(BuildingKind::Factory)); }
            if helipads == 0 && mem.intel.enemy_has_air && allow_t2_2 { return Some(cost_of(BuildingKind::Helipad)); }
            if want_fac2 { return Some(cost_of(BuildingKind::Factory)); }
            if helipads == 0 && allow_t2_2 { return Some(cost_of(BuildingKind::Helipad)); }
        }
        TechFocus::AirFirst => {
            if helipads == 0 { return Some(cost_of(BuildingKind::Helipad)); }
            if factories == 0 && (my_helis >= 2 || cr >= 1800.0) { return Some(cost_of(BuildingKind::Factory)); }
        }
    }

    if factories < 2 && cr >= 2650.0 { return Some(cost_of(BuildingKind::Factory)); }
    if helipads < 2 && my_helis >= 2 && cr >= 2900.0 { return Some(cost_of(BuildingKind::Helipad)); }
    if barracks < 2 && cr >= 2950.0 { return Some(cost_of(BuildingKind::Barracks)); }
    None
}

#[inline]
fn signed_step(s: usize) -> f32 {
    if s == 0 { 0.0 } else if s % 2 == 1 { ((s + 1) / 2) as f32 } else { -((s / 2) as f32) }
}

/// 5-pass spiral & coarse-grid build-site search (never stalls on crowded maps).
#[allow(clippy::too_many_arguments)]
pub fn find_build_site_with_fallback(
    obs: &BotObservation<'_>,
    mem: &TacticalMemory,
    kind: BuildingKind,
    anchor_x: f32,
    anchor_z: f32,
    fallback_anchor: Option<(f32, f32)>,
    player_id: u8,
    attempt_offset: u32,
) -> Option<(f32, f32)> {
    let is_opening = kind == BuildingKind::Barracks && obs.my_buildings.is_empty();
    let ally_eng = is_opening
        .then(|| min_score(obs.ally_units.iter().filter(|u| u.kind == UnitKind::Engineer), |u| dist_sq(anchor_x, anchor_z, u.x, u.z)).map(|u| (u.x, u.z)))
        .flatten();

    let base_ang = if matches!(kind, BuildingKind::Factory | BuildingKind::Helipad) {
        let away = (anchor_z - obs.map_height as f32 * 0.5).atan2(anchor_x - obs.map_width as f32 * 0.5);
        let bias = if mem.is_2v2() { if mem.is_lead_2v2_slot(obs) { -0.55 } else { 0.55 } } else { 0.0 };
        away + bias + (attempt_offset as f32) * 0.75
    } else if let Some((ax, az)) = ally_eng {
        (anchor_z - az).atan2(anchor_x - ax) + (attempt_offset as f32) * 0.85
    } else {
        ((player_id as f32) * 1.618 + (attempt_offset as f32) * 0.93) % std::f32::consts::TAU
    };

    let clear_ally = |cx: f32, cz: f32| {
        !is_opening || obs.ally_units.iter().filter(|u| u.kind == UnitKind::Engineer).all(|u| !in_r(cx, cz, u.x, u.z, 11.5))
    };
    let safe_civ = |cx: f32, cz: f32| {
        kind == BuildingKind::Barracks || !obs.civilian_buildings.iter().any(|c| {
            c.team != obs.team_id && in_r(cx, cz, c.x, c.z, if mem.contested_civ_buildings.contains_key(&c.id) { 22.0 } else { 13.5 } + civ_rad(c))
        })
    };
    let snap = |v: f32| if kind == BuildingKind::Factory { v.floor() + 0.5 } else { v.round() };
    let def_sp = if matches!(kind, BuildingKind::Factory | BuildingKind::Helipad) { 2.9 } else { 2.5 };

    if is_opening && attempt_offset == 0 {
        for r in [2.6_f32, 3.8_f32] {
            for s in 0..8 {
                let ang = base_ang + signed_step(s) * (std::f32::consts::TAU / 8.0);
                let (cx, cz) = (snap(anchor_x + ang.cos() * r), snap(anchor_z + ang.sin() * r));
                if clear_ally(cx, cz) && crate::planner::is_valid_build_site_with_spacing(obs, kind, cx, cz, def_sp) {
                    return Some((cx, cz));
                }
            }
        }
    }

    let search = |ax: f32, az: f32, rings: usize, step: f32, sp: f32, avoid_civ: bool, check_ally: bool| {
        for ring in 1..=rings {
            let (r, samples) = ((ring as f32) * step, (8 + ring * 2).min(36));
            for s in 0..samples {
                let ang = base_ang + signed_step(s) * (std::f32::consts::TAU / (samples as f32));
                let (cx, cz) = (snap(ax + ang.cos() * r), snap(az + ang.sin() * r));
                if (ring > 4 || !check_ally || clear_ally(cx, cz))
                    && (!avoid_civ || safe_civ(cx, cz))
                    && crate::planner::is_valid_build_site_with_spacing(obs, kind, cx, cz, sp)
                {
                    return Some((cx, cz));
                }
            }
        }
        None
    };

    if let Some(p) = search(anchor_x, anchor_z, 18, 3.2, def_sp, true, true) { return Some(p); }
    if let Some(p) = search(anchor_x, anchor_z, 24, 3.4, def_sp, false, true) { return Some(p); }
    for sp in [1.4_f32, 0.5, 0.0] {
        if let Some(p) = search(anchor_x, anchor_z, 26, 3.0, sp, false, false) { return Some(p); }
    }
    if let Some((ex, ez)) = fallback_anchor {
        for sp in [1.8_f32, 0.5, 0.0] {
            if let Some(p) = search(ex, ez, 24, 3.0, sp, false, false) { return Some(p); }
        }
    }
    let mut best: Option<(f32, f32, f32)> = None;
    for iz in (8..obs.map_height as i32 - 8).step_by(6) {
        for ix in (8..obs.map_width as i32 - 8).step_by(6) {
            let (cx, cz) = (snap(ix as f32), snap(iz as f32));
            if crate::planner::is_valid_build_site_with_spacing(obs, kind, cx, cz, 0.0) {
                let d2 = dist_sq(anchor_x, anchor_z, cx, cz);
                if best.is_none_or(|b| d2 < b.0) { best = Some((d2, cx, cz)); }
            }
        }
    }
    best.map(|(_, x, z)| (x, z))
}
