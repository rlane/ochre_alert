//! Where to put a building.

use rts_sim::types::BuildingKind;

use crate::observe::BotObservation;

use super::economy::Economy;
use super::intel::Intel;
use super::orders::dist;

fn site_is_clear(obs: &BotObservation<'_>, kind: BuildingKind, cx: f32, cz: f32) -> bool {
    if !crate::planner::is_valid_build_site_with_spacing(obs, kind, cx, cz, 3.0) {
        return false;
    }
    let (fx, fz) = kind.footprint();
    let (hx, hz) = (i32::from(fx) / 2, i32::from(fz) / 2);
    let (bx, bz) = (cx.floor() as i32, cz.floor() as i32);
    let terrain = obs.terrain;
    let sdf_ok = terrain.river_sdf.len() == terrain.cells.len();
    // One extra tile all round keeps exits open.
    for dz in -hz - 1..=hz + 1 {
        for dx in -hx - 1..=hx + 1 {
            let (ix, iz) = (bx + dx, bz + dz);
            if ix < 4 || iz < 4 || ix >= obs.map_width as i32 - 4 || iz >= obs.map_height as i32 - 4
            {
                return false;
            }
            let cell = terrain.cell_at(ix as u32, iz as u32);
            if !cell.is_buildable() {
                return false;
            }
            if sdf_ok && terrain.river_sdf[terrain.index(ix as u32, iz as u32)] < 0.8 {
                return false;
            }
        }
    }
    true
}

impl Economy {
    pub(super) fn find_site(
        &self,
        obs: &BotObservation<'_>,
        intel: &Intel,
        kind: BuildingKind,
    ) -> Option<(f32, f32)> {
        let (hx, hz) = intel.home();
        let (ex, ez) = intel.enemy_anchor(obs);
        let toward = (ez - hz).atan2(ex - hx);
        // Barracks forward, everything else tucked behind.
        let base = if kind == BuildingKind::Barracks {
            toward
        } else {
            toward + std::f32::consts::PI
        };
        for ring in 1..=28 {
            let r = 3.0 + ring as f32 * 3.2;
            for step in 0..28 {
                let turn = ((step + 1) / 2) as f32 * if step % 2 == 0 { 1.0 } else { -1.0 };
                let a = base + turn * std::f32::consts::TAU / 28.0;
                let x = (hx + a.cos() * r).floor() + 0.5;
                let z = (hz + a.sin() * r).floor() + 0.5;
                let failed = self
                    .failed_sites
                    .iter()
                    .any(|&(fx, fz)| dist(fx, fz, x, z) < 4.0);
                if !failed && site_is_clear(obs, kind, x, z) {
                    return Some((x, z));
                }
            }
        }
        None
    }

    /// Any legal site within reach, for when [`Self::find_site`] has none: with many allies on a wooded
    /// map, the good ground near the base is soon taken. Looks close to the builder, who can then go on to
    /// the next site quickly if a teammate gets there first. Teammates start in different directions.
    pub(super) fn find_any_site(
        obs: &BotObservation<'_>,
        (near_x, near_z): (f32, f32),
        kind: BuildingKind,
    ) -> Option<(f32, f32)> {
        const SPACING: f32 = 2.5;
        let first_angle = f32::from(obs.player_id) * 2.4;
        (2..48).find_map(|ring| {
            let r = ring as f32 * SPACING;
            let steps = (r * std::f32::consts::TAU / SPACING).ceil();
            (0..steps as u32).find_map(|step| {
                let a = first_angle + step as f32 / steps * std::f32::consts::TAU;
                let x = (near_x + a.cos() * r).floor() + 0.5;
                let z = (near_z + a.sin() * r).floor() + 0.5;
                crate::planner::is_valid_build_site(obs, kind, x, z).then_some((x, z))
            })
        })
    }
}
