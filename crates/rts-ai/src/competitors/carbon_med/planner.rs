//! Macro economy planner, adaptive tech & defense scheduler, building placement, and FoW recon
//! for **Gemini Carbon Medium** (`carbon-med`).
//!
//! Strictly consumes [`BotObservation`] and static terrain queries (zero FoW/maphack violations).

use rts_sim::vars::{DefaultStats};
use rts_sim::terrain::footprint_tile_bounds;
use rts_sim::types::{BuildingKind, FowState, MapPingKind, PlayerCommand, TerrainCell, UnitKind};

use crate::apm::CommandPriority;
use crate::genome::BotGenome;
use crate::observe::BotObservation;

use super::genes::Params;
use super::tactics::{PrioritizedCmd, RememberedBuilding, TacticalMemory};

/// Desired tech opening / mid-game focus.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TechFocus {
    ArmorFirst,
    AirFirst,
    Balanced,
}

impl TechFocus {
    pub fn for_player(player_id: u8) -> Self {
        match player_id % 3 {
            0 => Self::ArmorFirst,
            1 => Self::AirFirst,
            _ => Self::Balanced,
        }
    }
}

/// Counts friendly buildings by kind (including in-progress foundations).
#[derive(Debug, Clone, Copy, Default)]
pub struct BuildingCounts {
    pub barracks: usize,
    pub complete_barracks: usize,
    pub factories: usize,
    pub complete_factories: usize,
    pub helipads: usize,
    pub complete_helipads: usize,
    pub ally_factories: usize,
    pub ally_helipads: usize,
}

impl BuildingCounts {
    pub fn from_obs(obs: &BotObservation<'_>, mem: &TacticalMemory) -> Self {
        let mut c = Self::default();
        for b in &obs.my_buildings {
            match b.kind {
                BuildingKind::Barracks => {
                    c.barracks += 1;
                    if b.is_complete() {
                        c.complete_barracks += 1;
                    }
                }
                BuildingKind::Factory => {
                    c.factories += 1;
                    if b.is_complete() {
                        c.complete_factories += 1;
                    }
                }
                BuildingKind::Helipad => {
                    c.helipads += 1;
                    if b.is_complete() {
                        c.complete_helipads += 1;
                    }
                }
                _ => {}
            }
        }
        if let Some(pb) = mem.pending_build {
            let foundation_already_counted = obs.my_buildings.iter().any(|b| {
                b.kind == pb.kind
                    && (b.x - pb.x).powi(2) + (b.z - pb.z).powi(2) < 9.0 * 9.0
            });
            if !foundation_already_counted {
                match pb.kind {
                    BuildingKind::Barracks => c.barracks += 1,
                    BuildingKind::Factory => c.factories += 1,
                    BuildingKind::Helipad => c.helipads += 1,
                    _ => {}
                }
            }
        }
        for b in &obs.ally_buildings {
            match b.kind {
                BuildingKind::Factory => c.ally_factories += 1,
                BuildingKind::Helipad => c.ally_helipads += 1,
                _ => {}
            }
        }
        c
    }
}

/// Returns `(distinct_ally_count, my_rank_among_team)` from visible team entities.
pub fn team_role_info(obs: &BotObservation<'_>) -> (usize, usize) {
    let mut mask = 0u64;
    for u in &obs.ally_units {
        if u.owner < 64 && u.owner != obs.player_id {
            mask |= 1u64 << u.owner;
        }
    }
    for b in &obs.ally_buildings {
        if b.owner < 64 && b.owner != obs.player_id {
            mask |= 1u64 << b.owner;
        }
    }
    let allies = mask.count_ones() as usize;
    let lower_mask = if obs.player_id > 0 && obs.player_id < 64 {
        mask & ((1u64 << obs.player_id) - 1)
    } else {
        0
    };
    let my_slot = lower_mask.count_ones() as usize;
    (allies, my_slot)
}

/// Determines the next production building this bot wants to construct.
///
/// IMPORTANT: `BuildOrder` in `rts-sim` checks `credits >= cost` upon Engineer arrival (`<= 5.2` tiles)
/// and silently drops the order if credits are even 1 cr short! Therefore `min_credits_to_dispatch`
/// is always the exact `credit_cost()`, while `micro_engineers` pre-stages the Engineer via `Move`
/// 100 cr early so construction begins on the exact tick credits reach `cost` with 0% failures!
pub fn desired_next_building(
    obs: &BotObservation<'_>,
    mem: &TacticalMemory,
    focus: TechFocus,
    allow_full_tech: bool,
    genome: &BotGenome,
    for_savings: bool,
) -> Option<(BuildingKind, f32)> {
    let mut bc = BuildingCounts::from_obs(obs, mem);
    if for_savings {
        if let Some(pb) = mem.pending_build {
            let foundation_spawned = obs.my_buildings.iter().any(|b| {
                b.kind == pb.kind
                    && (b.x - pb.x).powi(2) + (b.z - pb.z).powi(2) < 9.0 * 9.0
            });
            if !foundation_spawned {
                match pb.kind {
                    BuildingKind::Barracks => bc.barracks = bc.barracks.saturating_sub(1),
                    BuildingKind::Factory => bc.factories = bc.factories.saturating_sub(1),
                    BuildingKind::Helipad => bc.helipads = bc.helipads.saturating_sub(1),
                    _ => {}
                }
            }
        }
    }

    let (distinct_allies, team_slot) = team_role_info(obs);
    let is_big_team = distinct_allies >= 3;
    let is_2v2 = distinct_allies == 1 || distinct_allies == 2;

    // 1. Opening structure: every player opens Barracks first; team T2 roles specialize via focus after Barracks.
    if bc.barracks == 0 {
        return Some((BuildingKind::Barracks, BuildingKind::Barracks.credit_cost() as f32));
    }

    if bc.complete_barracks == 0 {
        return None;
    }

    if !allow_full_tech {
        if bc.factories == 0 {
            return Some((BuildingKind::Factory, BuildingKind::Factory.credit_cost() as f32));
        }
        return None;
    }

    let my_tanks = obs
        .my_units
        .iter()
        .filter(|u| u.kind == UnitKind::Tank)
        .count();
    let ally_tanks = obs
        .ally_units
        .iter()
        .filter(|u| u.kind == UnitKind::Tank)
        .count();
    let enemy_air = mem.enemy_has_active_air(obs.tick);

    // Second T2 & Scaling eligibility:
    // - NEVER freeze our first Factory at t=300s in ground armor wars (1v1 OR 2v2!) to bank
    //   $2,000 for a blind Helipad (`HoldFire` Forest spotters provide invisible 27t spotting for $80,
    //   and in 2v2 enemy teams field 15-23 Bazooka Infantry that shred $650 Helis!).
    // - Build Helipad immediately as 2nd T2 ONLY vs enemy Air (or 4v4+ big-team air wing); in ground
    //   1v1 & 2v2 wars, scale into a 2nd Factory FIRST (doubling Tank output + enabling continuous
    //   70 HP/s Dock Repair without pausing production!), then add a Helipad from late-game surplus!
    let want_helipad_now = if is_2v2 {
        // In 2v2, ONLY ONE teammate (`team_slot == 1`, or `team_slot == 0` if ally has 0 buildings)
        // builds the counter-air Helipad when enemy Air appears (`bc.ally_helipads == 0`), so Teammate 0
        // keeps pumping uninterrupted 54t Tanks!
        let my_counter_air_role =
            bc.ally_helipads == 0 && (team_slot == 1 || obs.ally_buildings.is_empty());
        (enemy_air && my_counter_air_role)
            || (bc.factories >= 2 && my_tanks >= 6 && obs.economy.credits >= 1850.0)
    } else if is_big_team {
        (team_slot == 1 && my_tanks >= 3) || enemy_air || obs.economy.credits >= 1600.0
    } else {
        enemy_air
            || (bc.factories >= 2 && my_tanks >= 6 && obs.economy.credits >= 1650.0)
            || obs.economy.credits >= 2450.0
    };

    let effective_focus = if !is_big_team && genome.forced_focus.is_none() {
        let _ = ally_tanks;
        TechFocus::ArmorFirst
    } else {
        focus
    };

    match effective_focus {
        TechFocus::ArmorFirst | TechFocus::Balanced => {
            if bc.factories == 0 {
                return Some((BuildingKind::Factory, BuildingKind::Factory.credit_cost() as f32));
            }
            if bc.complete_factories == 0 {
                return None;
            }
            if bc.helipads == 0 && want_helipad_now && enemy_air {
                return Some((BuildingKind::Helipad, BuildingKind::Helipad.credit_cost() as f32));
            }
        }
        TechFocus::AirFirst => {
            if bc.helipads == 0 {
                return Some((BuildingKind::Helipad, BuildingKind::Helipad.credit_cost() as f32));
            }
            if bc.factories == 0 && (my_tanks == 0 || want_helipad_now || obs.economy.credits >= 1200.0) {
                return Some((BuildingKind::Factory, BuildingKind::Factory.credit_cost() as f32));
            }
        }
    }

    // 3. Mid/Late-game 2nd Factory & surplus scaling (latched via `mem.saving_second_factory` so
    //    single-Factory $400 Tank queues never deadlock below $1,150 on 2-3 Oil Derricks!)
    if bc.factories < 2
        && bc.complete_factories >= 1
        && (mem.saving_second_factory
            || (my_tanks >= 4 && obs.economy.credits >= 1150.0)
            || obs.economy.credits >= 1550.0)
    {
        return Some((BuildingKind::Factory, BuildingKind::Factory.credit_cost() as f32));
    }
    if bc.helipads == 0 && want_helipad_now {
        return Some((BuildingKind::Helipad, BuildingKind::Helipad.credit_cost() as f32));
    }
    if obs.economy.credits >= 2500.0 && bc.helipads < 2 && enemy_air {
        return Some((BuildingKind::Helipad, BuildingKind::Helipad.credit_cost() as f32));
    }
    if obs.economy.credits >= 2200.0 && bc.barracks < 2 {
        return Some((BuildingKind::Barracks, BuildingKind::Barracks.credit_cost() as f32));
    }

    None
}

/// Snaps a building center coordinate so even footprints (`4x4` Barracks/Helipad) land on whole
/// numbers (`x.0` -> exact `4x4` tiles) and odd footprints (`5x5` Factory) land on half-tiles
/// (`x.5` -> exact `5x5` tiles) after `ca370cd` exact `footprint_tile_bounds` checking.
#[inline]
pub fn snap_build_center(coord: f32, footprint: u8) -> f32 {
    if footprint.is_multiple_of(2) {
        coord.round()
    } else {
        coord.floor() + 0.5
    }
}

/// Checks if a building footprint centered at `(cx, cz)` is clear of impassable terrain,
/// riverbanks (`is_terrain_passable` with 1-tile safety ring ensures `river_sdf >= 0.75`!),
/// bridges, and all observed buildings (`+2.6` tile egress buffer).
pub fn is_valid_build_site(
    obs: &BotObservation<'_>,
    kind: BuildingKind,
    cx: f32,
    cz: f32,
) -> bool {
    if !crate::planner::is_valid_build_site_with_spacing(obs, kind, cx, cz, 2.6) {
        return false;
    }

    let (fx, fz) = kind.footprint();
    let (min_x, max_x, min_z, max_z) = footprint_tile_bounds(cx, cz, fx, fz);
    let w = obs.map_width as i32;
    let h = obs.map_height as i32;

    // Extra 1-tile riverbank/cliff safety ring around exact footprint
    for iz in (min_z - 1)..=(max_z + 1) {
        if iz < 4 || iz >= h - 4 {
            return false;
        }
        for ix in (min_x - 1)..=(max_x + 1) {
            if ix < 4 || ix >= w - 4 {
                return false;
            }
            let wx = ix as f32 + 0.5;
            let wz = iz as f32 + 0.5;
            if !obs.terrain.is_terrain_passable(UnitKind::Tank, wx, wz) {
                if iz >= min_z && iz <= max_z && ix >= min_x && ix <= max_x {
                    return false;
                }
                let c = obs.terrain.cell_at(ix as u32, iz as u32);
                if matches!(c, TerrainCell::Water | TerrainCell::Cliff | TerrainCell::Bridge) {
                    return false;
                }
            }
        }
    }

    // Never place on a bridge approach
    for br in &obs.terrain.bridges {
        let mx = (br.x0 + br.x1) * 0.5;
        let mz = (br.z0 + br.z1) * 0.5;
        let half_len = (((br.x1 - br.x0).powi(2) + (br.z1 - br.z0).powi(2)).sqrt() * 0.5) + 6.0;
        if (cx - mx).powi(2) + (cz - mz).powi(2) < half_len * half_len {
            return false;
        }
    }

    // Never pick a build site occupied by our own fortified units, enemy units, or a teammate
    // Engineer actively walking to place a simultaneous 2v2 foundation (< 7.5t keep-out!)
    let clear_of_ally_builder = !obs.ally_units.iter().any(|a| {
        a.kind == UnitKind::Engineer
            && (a.x - cx).powi(2) + (a.z - cz).powi(2) < 7.8 * 7.8
            && !obs.ally_buildings.iter().any(|ab| {
                ab.is_complete() && (a.x - ab.x).powi(2) + (a.z - ab.z).powi(2) < 7.0 * 7.0
            })
    });
    clear_of_ally_builder
        && !obs.my_units.iter().any(|u| {
            (u.is_fortified() || u.is_fortifying())
                && (u.x - cx).abs() <= (fx as f32 * 0.5 + 1.4)
                && (u.z - cz).abs() <= (fz as f32 * 0.5 + 1.4)
        })
        && !obs.enemy_units.iter().any(|e| {
            (e.x - cx).abs() <= (fx as f32 * 0.5 + 2.0)
                && (e.z - cz).abs() <= (fz as f32 * 0.5 + 2.0)
        })
}

/// Relaxed engine-legal placement check used as a crowded-map fallback (`AlpineVillage`,
/// `UrbanDesert`, large team games) when every preferred 2.6-tile-buffered site is blocked:
/// enforces `.is_buildable()` (`Open` or `Crops`), `river_sdf >= 0.75`, `4`-tile Forest clearance,
/// `6.55`-tile same-team production keep-out, and `1.2`-tile non-production clearance.
pub fn is_valid_build_site_relaxed(
    obs: &BotObservation<'_>,
    kind: BuildingKind,
    cx: f32,
    cz: f32,
) -> bool {
    if !crate::planner::is_valid_build_site_with_spacing(obs, kind, cx, cz, 1.2) {
        return false;
    }
    let (fx, fz) = kind.footprint();
    let clear_of_ally_builder = !obs.ally_units.iter().any(|a| {
        a.kind == UnitKind::Engineer
            && (a.x - cx).powi(2) + (a.z - cz).powi(2) < 6.8 * 6.8
            && !obs.ally_buildings.iter().any(|ab| {
                ab.is_complete() && (a.x - ab.x).powi(2) + (a.z - ab.z).powi(2) < 7.0 * 7.0
            })
    });
    clear_of_ally_builder
        && !obs.enemy_units.iter().any(|e| {
            (e.x - cx).abs() <= (fx as f32 * 0.5 + 1.5)
                && (e.z - cz).abs() <= (fz as f32 * 0.5 + 1.5)
        })
}

/// Deterministic multi-pass search for a valid build site near `(anchor_x, anchor_z)`, skipping
/// previously rejected coordinates in `failed_sites` and falling back to an exact snapped grid scan
/// + relaxed spacing so crowded maps (`AlpineVillage`, `UrbanDesert`) never stall production!
pub fn find_build_site(
    obs: &BotObservation<'_>,
    kind: BuildingKind,
    anchor_x: f32,
    anchor_z: f32,
    player_id: u8,
    attempt_offset: u32,
    failed_sites: &[(f32, f32)],
) -> Option<(f32, f32)> {
    let map_cx = obs.map_width as f32 * 0.5;
    let map_cz = obs.map_height as f32 * 0.5;
    let toward_center = (map_cz - anchor_z).atan2(map_cx - anchor_x);
    let (distinct_allies, team_slot) = team_role_info(obs);
    let own_factories = obs
        .my_buildings
        .iter()
        .filter(|b| b.kind == BuildingKind::Factory)
        .count();

    let base_angle = if kind == BuildingKind::Factory && own_factories >= 1 {
        // Place 2nd Factory forward-lateral toward midfield to cut RepairAtBuilding round-trip travel!
        let side = if (team_slot + player_id as usize).is_multiple_of(2) {
            0.78
        } else {
            -0.78
        };
        toward_center + side + ((attempt_offset as f32) * 0.72)
    } else if matches!(kind, BuildingKind::Factory | BuildingKind::Helipad) {
        let away_ang = toward_center + std::f32::consts::PI;
        let slot_sign = if distinct_allies >= 1 && team_slot.is_multiple_of(2) {
            -1.0
        } else {
            1.0
        };
        let side = if kind == BuildingKind::Helipad {
            0.65 * slot_sign
        } else if distinct_allies >= 1 {
            0.85 * slot_sign
        } else {
            -0.35
        };
        away_ang + side + ((attempt_offset as f32) * 0.75)
    } else if obs.my_buildings.is_empty() && attempt_offset == 0 && obs.ally_units.len() < 3 {
        toward_center + ((player_id % 2) as f32 - 0.5) * 0.25
    } else {
        (toward_center + (player_id as f32) * 1.15 + (attempt_offset as f32) * 0.93)
            % std::f32::consts::TAU
    };

    let (fx, fz) = kind.footprint();
    let is_failed = |cx: f32, cz: f32| -> bool {
        failed_sites
            .iter()
            .any(|&(rx, rz)| (cx - rx).powi(2) + (cz - rz).powi(2) < 3.4 * 3.4)
    };

    if obs.my_buildings.is_empty() && attempt_offset == 0 {
        let sx = snap_build_center(anchor_x, fx);
        let sz = snap_build_center(anchor_z, fz);
        if !is_failed(sx, sz) && is_valid_build_site(obs, kind, sx, sz) {
            return Some((sx, sz));
        }
    }

    // Pass 1: Fast directional polar spiral with dense outer-ring angular sampling
    for ring in 1..=38 {
        let radius = if ring == 1 && obs.my_buildings.is_empty() {
            3.8
        } else {
            (ring as f32) * 3.0 + 1.0
        };
        let samples = (8 + ring * 3).min(64);
        for s in 0..samples {
            let step_idx = if s % 2 == 0 {
                (s / 2) as f32
            } else {
                -(((s + 1) / 2) as f32)
            };
            let ang = base_angle + step_idx * (std::f32::consts::TAU / (samples as f32));
            let cx = snap_build_center(anchor_x + ang.cos() * radius, fx);
            let cz = snap_build_center(anchor_z + ang.sin() * radius, fz);
            if !is_failed(cx, cz) && is_valid_build_site(obs, kind, cx, cz) {
                return Some((cx, cz));
            }
        }
    }

    // Pass 2 & 3: Exact snapped 2-tile Chebyshev perimeter scan (catches narrow street/forest pockets),
    // first with strict `is_valid_build_site`, then with `is_valid_build_site_relaxed` out to 96 tiles!
    let base_ix = snap_build_center(anchor_x, fx);
    let base_iz = snap_build_center(anchor_z, fz);
    for relaxed in [false, true] {
        let max_step = if relaxed { 48_i32 } else { 34_i32 };
        for r in 2..=max_step {
            let mut best_in_ring: Option<(f32, f32, f32)> = None;
            for dz in -r..=r {
                for dx in -r..=r {
                    if dx.abs() != r && dz.abs() != r {
                        continue;
                    }
                    let cx = base_ix + (dx * 2) as f32;
                    let cz = base_iz + (dz * 2) as f32;
                    if is_failed(cx, cz) {
                        continue;
                    }
                    let ok = if relaxed {
                        is_valid_build_site_relaxed(obs, kind, cx, cz)
                    } else {
                        is_valid_build_site(obs, kind, cx, cz)
                    };
                    if ok {
                        let d2 = (cx - anchor_x).powi(2) + (cz - anchor_z).powi(2);
                        if best_in_ring.is_none_or(|b| d2 < b.0) {
                            best_in_ring = Some((d2, cx, cz));
                        }
                    }
                }
            }
            if let Some((_, bx, bz)) = best_in_ring {
                return Some((bx, bz));
            }
        }
    }
    None
}

/// Crowded-map guaranteed build-site resolver: searches around `(anchor_x, anchor_z)` first, then
/// falls back to searching around the builder Engineer and surviving friendly buildings (and retries
/// ignoring stale `failed_sites` if every candidate was previously marked failed).
pub fn find_build_site_with_fallback(
    obs: &BotObservation<'_>,
    kind: BuildingKind,
    anchor_x: f32,
    anchor_z: f32,
    builder_pos: Option<(f32, f32)>,
    player_id: u8,
    attempt_offset: u32,
    failed_sites: &[(f32, f32)],
) -> Option<(f32, f32)> {
    if let Some(pt) = find_build_site(
        obs,
        kind,
        anchor_x,
        anchor_z,
        player_id,
        attempt_offset,
        failed_sites,
    ) {
        return Some(pt);
    }
    if let Some((ex, ez)) = builder_pos {
        if (ex - anchor_x).powi(2) + (ez - anchor_z).powi(2) > 9.0 * 9.0 {
            if let Some(pt) =
                find_build_site(obs, kind, ex, ez, player_id, attempt_offset, failed_sites)
            {
                return Some(pt);
            }
        }
    }
    for b in obs.my_buildings.iter().chain(obs.ally_buildings.iter()) {
        if (b.x - anchor_x).powi(2) + (b.z - anchor_z).powi(2) > 12.0 * 12.0 {
            if let Some(pt) =
                find_build_site(obs, kind, b.x, b.z, player_id, attempt_offset, failed_sites)
            {
                return Some(pt);
            }
        }
    }
    if !failed_sites.is_empty() {
        if let Some(pt) =
            find_build_site(obs, kind, anchor_x, anchor_z, player_id, attempt_offset, &[])
        {
            return Some(pt);
        }
        if let Some((ex, ez)) = builder_pos {
            return find_build_site(obs, kind, ex, ez, player_id, attempt_offset, &[]);
        }
    }
    None
}

/// Plans disciplined unit production (`QueueUnit`) and initial rally points (`SetRally`).
pub fn plan_production(
    obs: &BotObservation<'_>,
    mem: &mut TacticalMemory,
    focus: TechFocus,
    allow_heavy_production: bool,
    genome: &BotGenome,
    params: &Params,
    rally_target: (f32, f32),
    out_cmds: &mut Vec<PrioritizedCmd>,
) {
    let mut eng_count = 0usize;
    let mut inf_count = 0usize;
    let mut tank_count = 0usize;
    let mut heli_count = 0usize;

    for u in &obs.my_units {
        match u.kind {
            UnitKind::Engineer => eng_count += 1,
            UnitKind::Infantry => inf_count += 1,
            UnitKind::Tank => tank_count += 1,
            UnitKind::Helicopter => heli_count += 1,
        }
    }

    let pending_eng = usize::from(mem.has_pending_engineer(obs.tick));
    let mut effective_eng = eng_count + pending_eng;

    let mut barracks_queued = 0usize;
    let mut factory_queued = 0usize;
    let mut helipad_queued = 0usize;
    for b in &obs.my_buildings {
        match b.kind {
            BuildingKind::Barracks => barracks_queued += b.queue_len,
            BuildingKind::Factory => factory_queued += b.queue_len,
            BuildingKind::Helipad => helipad_queued += b.queue_len,
            _ => {}
        }
    }

    let effective_units = obs.effective_supply_used();
    let unit_cap = obs.economy.unit_cap as usize;

    // 1. Set rally point once on each newly completed production building
    for b in &obs.my_buildings {
        if !b.is_complete() || !b.kind.is_production() {
            continue;
        }
        if !mem.rallied_buildings.contains(&b.id) {
            let dx = rally_target.0 - b.x;
            let dz = rally_target.1 - b.z;
            let dist = (dx * dx + dz * dz).sqrt().max(1.0);
            let rx = (b.x + (dx / dist) * 8.5).clamp(5.0, obs.map_width as f32 - 5.0);
            let rz = (b.z + (dz / dist) * 8.5).clamp(5.0, obs.map_height as f32 - 5.0);
            out_cmds.push(PrioritizedCmd::new(
                CommandPriority::Housekeeping,
                PlayerCommand::SetRally {
                    player_id: obs.player_id,
                    building_id: b.id,
                    x: rx,
                    z: rz,
                },
            ));
        }
    }

    if effective_units >= unit_cap {
        return;
    }

    let bc = BuildingCounts::from_obs(obs, mem);
    let (distinct_allies, team_slot) = team_role_info(obs);
    let is_2v2 = distinct_allies == 1 || distinct_allies == 2;
    let is_big_team = distinct_allies >= 3;
    let has_factory = bc.complete_factories > 0;
    let has_helipad = bc.complete_helipads > 0;
    let has_t2 = has_factory || has_helipad;
    let enemy_air = mem.enemy_has_active_air(obs.tick);

    let ua_r2 = 42.0 * 42.0;
    let attackers_near_base = obs
        .enemy_units
        .iter()
        .filter(|e| {
            e.kind != UnitKind::Engineer
                && obs.my_buildings.iter().any(|b| {
                    b.kind.is_production() && (e.x - b.x).powi(2) + (e.z - b.z).powi(2) < ua_r2
                })
        })
        .count();
    let base_bldg_critical = obs
        .my_buildings
        .iter()
        .any(|b| b.kind.is_production() && b.is_complete() && b.hp < b.max_hp * 0.72);

    let serious_emergency = base_bldg_critical
        || attackers_near_base >= inf_count + tank_count * 2 + 1
        || (attackers_near_base >= 2 && inf_count + tank_count == 0)
        || (enemy_air && inf_count + heli_count * 2 < 5 && attackers_near_base >= 1);

    let (home_x, home_z) = mem.home(obs);
    // Proportional Round 6 anti-rush goal:
    // - Light rush / fake (`peak <= 8`): build 8-9 Fortified defenders while 3 Engineers capture
    //   BOTH natural Oil Derricks (+$500 + 6 cr/s!) and bank straight to Factory.
    // - Heavy mass-Infantry all-in (`peak >= 9` or `enemy_rush_advancing`, e.g. 18-29 Inf wave):
    //   scale Fortified defenders proportionally (`10..20` Inf) so we never bank 1,300 dead credits
    //   at 7 Inf while 28 rushers march on our 2,000-HP Barracks!
    let small_map = obs.map_width.min(obs.map_height) <= 210;
    let rush_team_div = (distinct_allies + 1).max(1);
    let raw_rush_est = mem
        .distinct_enemy_inf_recent()
        .max(mem.peak_pre_t2_enemy_inf)
        .max(mem.recent_enemy_inf);
    let rush_est = raw_rush_est.div_ceil(rush_team_div).max(attackers_near_base);
    let pre_t2_inf_goal = if enemy_air {
        7
    } else if mem.enemy_rush_advancing {
        let cap = if attackers_near_base >= 4 {
            if is_2v2 { 15 } else { 20 }
        } else if is_2v2 {
            13
        } else {
            18
        };
        let floor = if is_2v2 { 9 } else { 11 };
        ((rush_est * 4) / 5 + 3).clamp(floor, cap)
    } else if mem.enemy_rush_detected {
        // Stage-1 rush screen (enemy still at home, not yet advancing across midfield):
        // - Confirmed heavy mass-Infantry all-in (`rush_est >= 12` per player): build 10-13
        //   pre-fortified defenders (0.34x dmg = 35+ EHP).
        // - Moderate home screen (`rush_est < 12`): build 7-8 defenders so we NEVER over-delay our
        //   Factory against macro opponents who simply built 8-10 home guards!
        if rush_est >= 12 {
            let base_wall = if small_map { 10 } else { 9 };
            ((rush_est * 3) / 4 + 2).clamp(base_wall, 13)
        } else if small_map {
            7
        } else {
            6
        }
    } else {
        3
    };

    let mut budget = obs.economy.credits;

    // 2. Tech Savings Reservation:
    let saving_for_tech = if let Some((next_bldg, _)) =
        desired_next_building(obs, mem, focus, allow_heavy_production, genome, true)
    {
        if next_bldg == BuildingKind::Barracks {
            if bc.barracks == 0 && !has_t2 {
                0.0
            } else {
                next_bldg.credit_cost() as f32
            }
        } else if !has_t2 {
            let have_opening_screen = !mem.enemy_rush_advancing
                && effective_eng >= 2
                && (inf_count + barracks_queued.saturating_sub(pending_eng)) >= pre_t2_inf_goal;
            let min_lock_inf = if mem.enemy_rush_detected && rush_est >= 9 {
                9
            } else {
                3
            };
            let close_to_factory_lock = budget >= 1820.0
                && effective_eng >= 1
                && inf_count >= min_lock_inf
                && !mem.enemy_rush_advancing
                && attackers_near_base <= 1;
            let locked_in = budget >= 600.0
                && effective_eng >= 2
                && inf_count >= pre_t2_inf_goal
                && !mem.enemy_rush_advancing;
            let enemies_within_68 = obs
                .enemy_units
                .iter()
                .filter(|e| {
                    e.kind != UnitKind::Engineer
                        && (e.x - home_x).powi(2) + (e.z - home_z).powi(2) < 68.0 * 68.0
                })
                .count();
            let rush_repelled = mem.enemy_rush_detected
                && !mem.enemy_rush_advancing
                && enemies_within_68 <= 2
                && attackers_near_base == 0
                && inf_count >= 7;
            let rush_stabilized =
                effective_eng >= 1 && rush_repelled && !serious_emergency;
            if (have_opening_screen || close_to_factory_lock || locked_in || rush_stabilized)
                && !serious_emergency
            {
                next_bldg.credit_cost() as f32
            } else {
                0.0
            }
        } else if next_bldg == BuildingKind::Helipad && bc.helipads == 0 && !serious_emergency {
            let ready_big_team_air = is_big_team
                && team_slot == 1
                && tank_count >= 3
                && (budget >= 950.0 || (!enemy_air && tank_count >= 4) || inf_count >= 6);
            let pure_air_counter = enemy_air
                && (!is_2v2 || bc.ally_helipads == 0)
                && (mem.recent_enemy_tanks == 0
                    || budget >= 1150.0
                    || (tank_count >= 4 && factory_queued >= 1))
                && ((budget >= 750.0 && inf_count >= 4) || inf_count >= 7 || tank_count >= 3);
            let surplus_awacs_unlock = (bc.factories >= 2
                && tank_count >= 6
                && factory_queued >= 1
                && budget >= 1650.0)
                || budget >= 2350.0;
            if ready_big_team_air || pure_air_counter || surplus_awacs_unlock {
                next_bldg.credit_cost() as f32
            } else {
                0.0
            }
        } else if next_bldg == BuildingKind::Factory && bc.factories == 1 && !serious_emergency {
            // Reserve for 2nd Factory once our 2nd-Factory latch engages (5-7+ Tanks with 2-3+ Derricks
            // and armor advantage) OR when Factory #1 is actively training with >= 1150 cr!
            if mem.saving_second_factory
                || (factory_queued >= 1 && tank_count >= 4 && budget >= 1150.0)
                || budget >= 1780.0
            {
                next_bldg.credit_cost() as f32
            } else {
                0.0
            }
        } else if next_bldg == BuildingKind::Factory && bc.factories == 0 && has_helipad && !serious_emergency {
            if heli_count >= 3 || budget >= 1200.0 {
                next_bldg.credit_cost() as f32
            } else {
                0.0
            }
        } else {
            0.0
        }
    } else {
        0.0
    };

    let mut remaining_cap = unit_cap.saturating_sub(effective_units);
    let mut avail = if serious_emergency {
        budget
    } else {
        (budget - saving_for_tech).max(0.0)
    };

    // Against active enemy Helicopters when we have 0 Helicopters:
    // - Build an AA Bazooka screen before extra Tanks ONLY if enemy is pure Air (`recent_enemy_tanks == 0`)
    //   or we have < 3 Infantry! NEVER lock out Factory Tank production in combined Tank + Heli wars!
    let aa_rifle_floor = if mem.recent_enemy_tanks >= 1 {
        3
    } else {
        (mem.peak_enemy_air_seen * 2 + 4).clamp(7, 10)
    };
    let need_urgent_aa_rifles = enemy_air
        && heli_count == 0
        && ((inf_count + barracks_queued.saturating_sub(pending_eng)) < aa_rifle_floor
            || (mem.recent_enemy_tanks == 0 && tank_count + factory_queued >= 3));

    // Off-map support tactical charge window (Round 8 Zero-Freeze Discipline):
    // - NEVER freeze an empty Factory (`b.queue_len == 0`) for $1,000 Artillery (which previously
    //   stalled midgame Tank reinforcements for 45s and aborted at 3 Tanks with Arty=0!).
    // - Instead, hold ONLY the double-queue slot (`b.queue_len >= 1`) + excess Infantry when a live
    //   `FowState::Visible` Artillery target (`11.25t` tight scatter!) or multi-Tank Smoke blind is
    //   ready, maintaining ~100% continuous Factory #1 Tank uptime!
    let enemy_tanks_vis = obs
        .enemy_units
        .iter()
        .filter(|e| e.kind == UnitKind::Tank)
        .count();
    let enemy_static_fort_or_armor = obs
        .enemy_units
        .iter()
        .filter(|e| {
            !e.is_moving() && (e.kind == UnitKind::Tank || (e.kind == UnitKind::Infantry && e.is_fortified()))
        })
        .count();
    let wounded_tank_under_fire = obs.my_units.iter().any(|u| {
        u.kind == UnitKind::Tank
            && !u.is_docked()
            && u.hp < u.max_hp * 0.50
            && enemy_tanks_vis >= 1
    });
    let team_tanks = tank_count
        + obs
            .ally_units
            .iter()
            .filter(|u| u.kind == UnitKind::Tank && !u.is_docked())
            .count();
    let my_arty_slot = !is_2v2 || ((obs.tick / 1200) as usize + team_slot).is_multiple_of(2);
    let known_enemy_base =
        !obs.enemy_buildings.is_empty() || !mem.remembered_enemy_buildings.is_empty();
    let dominant_stalemate_arty = known_enemy_base
        && my_arty_slot
        && ((bc.complete_factories >= 2
            && tank_count >= 5
            && tank_count >= enemy_tanks_vis + 1)
            || (tank_count >= 7
                && tank_count >= enemy_tanks_vis + 3
                && obs.tick >= 8400)
            || (is_2v2
                && tank_count >= 4
                && team_tanks >= 8
                && team_tanks >= enemy_tanks_vis * 2 + 2
                && obs.tick >= 7200)
            || (tank_count >= 9 && tank_count >= enemy_tanks_vis * 2 + 3));
    let live_arty_target = obs
        .enemy_buildings
        .iter()
        .any(|b| b.kind.is_production() && obs.fow_at(b.x, b.z) == FowState::Visible)
        || enemy_static_fort_or_armor >= 4
        || dominant_stalemate_arty;
    let want_arty_charge = has_t2
        && !serious_emergency
        && my_arty_slot
        && saving_for_tech <= 0.0
        && budget < 1030.0
        && obs.economy.artillery_cooldown_sec <= 0.0
        && ((tank_count >= 5 && factory_queued >= 1)
            || (tank_count >= 4 && budget >= 620.0)
            || (dominant_stalemate_arty && (budget >= 360.0 || (factory_queued >= 1 && tank_count >= 6))))
        && (tank_count >= mem.recent_enemy_tanks || (is_2v2 && team_tanks >= mem.recent_enemy_tanks + 2))
        && live_arty_target;
    let want_smoke_charge = has_t2
        && !serious_emergency
        && saving_for_tech <= 0.0
        && !want_arty_charge
        && budget >= 410.0
        && budget < 530.0
        && obs.economy.smoke_cooldown_sec <= 0.0
        && tank_count >= 3
        && tank_count >= enemy_tanks_vis
        && (wounded_tank_under_fire
            || (tank_count >= 4 && (enemy_tanks_vis >= 2 || (enemy_tanks_vis >= 1 && enemy_static_fort_or_armor >= 3))));
    let support_ability_reserve = if want_arty_charge {
        1000.0
    } else if want_smoke_charge {
        500.0
    } else {
        0.0
    };

    let max_heavy_q = if allow_heavy_production { 2 } else { 1 };
    let target_helis = if !allow_heavy_production {
        1
    } else if enemy_air || (is_big_team && team_slot == 1) || !has_factory {
        ((unit_cap as f32 * 0.28 / UnitKind::Helicopter.supply_cost() as f32).round() as usize)
            .clamp(3, 14)
    } else {
        // Against ground AA Bazookas: keep at most 1-2 AWACS/flank Gunships so credits & supply
        // pour into 54-range Tanks + $1,000 Artillery instead of feeding 325-cr Heli scrap!
        if bc.factories >= 2 && tank_count >= 7 { 2 } else { 1 }
    };
    let target_tanks = if allow_heavy_production {
        ((unit_cap as f32 * 0.66 / UnitKind::Tank.supply_cost() as f32).round() as usize)
            .clamp(6, 30)
    } else {
        2
    };

    let mut need_reserve_heli = false;
    let mut need_reserve_tank = false;

    // 3a. Helipad production
    for b in &obs.my_buildings {
        if remaining_cap < UnitKind::Helicopter.supply_cost() as usize
            || !b.is_complete()
            || b.kind != BuildingKind::Helipad
            || b.queue_len >= max_heavy_q
        {
            continue;
        }
        let eff_helis = heli_count + helipad_queued;
        if eff_helis < target_helis {
            let cost = UnitKind::Helicopter.credit_cost() as f32;
            let want_heli_prio = enemy_air
                || !has_factory
                || (is_big_team && team_slot == 1 && eff_helis < 4)
                || (eff_helis == 0 && tank_count >= 5 && factory_queued >= 1);
            let heli_budget = if b.queue_len >= 1 {
                (avail - support_ability_reserve).max(0.0)
            } else {
                avail
            };
            if heli_budget >= cost && want_heli_prio {
                out_cmds.push(PrioritizedCmd::new(
                    CommandPriority::MacroProduction,
                    PlayerCommand::QueueUnit {
                        player_id: obs.player_id,
                        building_id: b.id,
                        kind: UnitKind::Helicopter,
                    },
                ));
                avail = (avail - cost).max(0.0);
                budget -= cost;
                helipad_queued += 1;
                remaining_cap -= UnitKind::Helicopter.supply_cost() as usize;
            } else if want_heli_prio && enemy_air && b.queue_len == 0 && saving_for_tech <= 0.0 {
                need_reserve_heli = true;
            }
        }
    }

    // Reserve $100 to replace dead Engineers whenever T2 is online with < 2 Engineers and an active
    // Barracks so Factory Tank queues NEVER starve us at 0-1 Engineers for the rest of the match!
    let free_respawn_soon = effective_eng == 0
        && obs.economy.engineer_respawn_timer > 0.0
        && obs.economy.engineer_respawn_timer <= 6.0;
    let urgent_eng_reserve = if has_t2
        && bc.complete_barracks >= 1
        && !free_respawn_soon
        && (effective_eng == 0 || (effective_eng == 1 && tank_count >= 2))
    {
        UnitKind::Engineer.credit_cost() as f32
    } else {
        0.0
    };

    // 3b. Factory production
    if !need_urgent_aa_rifles {
        for b in &obs.my_buildings {
            if remaining_cap < UnitKind::Tank.supply_cost() as usize
                || !b.is_complete()
                || b.kind != BuildingKind::Factory
                || b.queue_len >= max_heavy_q
            {
                continue;
            }
            let eff_tanks = tank_count + factory_queued;
            if eff_tanks < target_tanks {
                let cost = UnitKind::Tank.credit_cost() as f32;
                let yield_to_heli = need_reserve_heli
                    && enemy_air
                    && heli_count + helipad_queued == 0
                    && eff_tanks >= 2;
                let actively_rebuilding_lost_barracks = bc.barracks == 0
                    && has_t2
                    && effective_eng >= 1
                    && (tank_count >= 2 || budget >= 650.0)
                    && !serious_emergency;
                let yield_to_emergency_eng =
                    urgent_eng_reserve > 0.0 && budget < cost + urgent_eng_reserve && tank_count >= 2;
                // Only pause an empty Factory for Helipad when enemy is PURE Air (`recent_enemy_tanks == 0`)
                // OR we already banked `>= 1,200 cr` with `>= 3` active Tanks!
                let actively_banking_counter_air_pad = enemy_air
                    && bc.helipads == 0
                    && saving_for_tech >= 1900.0
                    && tank_count >= 3
                    && (mem.recent_enemy_tanks == 0 || budget >= 1200.0)
                    && !serious_emergency;
                let actively_banking_second_factory = mem.saving_second_factory
                    && bc.factories == 1
                    && saving_for_tech >= 2100.0
                    && tank_count >= 3
                    && (tank_count >= params.second_factory_tanks || budget >= 1050.0)
                    && !serious_emergency;
                let brief_ability_finish_hold = (want_smoke_charge && budget >= 410.0 && tank_count >= enemy_tanks_vis + 1)
                    || (want_arty_charge
                        && (dominant_stalemate_arty
                            || (bc.complete_factories >= 2 && budget >= 700.0 && tank_count >= 5)
                            || (budget >= 860.0 && tank_count >= 6 && tank_count >= enemy_tanks_vis + 2)));
                let non_blocking_idle_exempt = b.queue_len == 0
                    && budget >= cost
                    && !actively_rebuilding_lost_barracks
                    && !yield_to_emergency_eng
                    && !actively_banking_counter_air_pad
                    && !actively_banking_second_factory
                    && !brief_ability_finish_hold
                    && (saving_for_tech <= 0.0
                        || budget >= saving_for_tech + cost
                        || budget + 380.0 < saving_for_tech);
                let eff_avail = (avail - support_ability_reserve - urgent_eng_reserve).max(0.0);
                if (eff_avail >= cost || non_blocking_idle_exempt) && !yield_to_heli {
                    out_cmds.push(PrioritizedCmd::new(
                        CommandPriority::MacroProduction,
                        PlayerCommand::QueueUnit {
                            player_id: obs.player_id,
                            building_id: b.id,
                            kind: UnitKind::Tank,
                        },
                    ));
                    avail = (avail - cost).max(0.0);
                    budget -= cost;
                    factory_queued += 1;
                    remaining_cap -= UnitKind::Tank.supply_cost() as usize;
                } else if b.queue_len <= 1 && (saving_for_tech <= 0.0 || b.queue_len == 0) && !yield_to_heli {
                    need_reserve_tank = true;
                }
            }
        }
    }

    // Dynamic combined-arms Infantry screen (NOTE: Tank train time is 12.0s = ~120-145 cr!):
    // - Before our first 2 Tanks have ever been queued/spawned (`!opening_armor_secured`), keep
    //   `emergency_inf_floor = 3` so Tank #1 and Tank #2 hit the board with ZERO delay!
    // - Once `opening_armor_secured` (`mem.seen_own_tank_ids.len() >= 2` or `tank_count + factory_queued >= 2`),
    //   permanently unlock our 5-8 Infantry combined-arms screen & 3rd Engineer (NEVER re-deadlocking
    //   back to 3 Infantry if we trade down to 1 Tank!).
    let opening_armor_secured =
        mem.seen_own_tank_ids.len() >= 2 || (tank_count + factory_queued >= 2) || heli_count >= 2;
    let emergency_inf_floor = if enemy_air && mem.recent_enemy_tanks == 0 {
        (mem.peak_enemy_air_seen * 2 + 3).clamp(7, 10)
    } else if enemy_air {
        5
    } else if has_factory && opening_armor_secured {
        if mem.recent_enemy_inf >= 7 { 6 } else { 5 }
    } else {
        3
    };
    let desired_inf_screen = if enemy_air && mem.recent_enemy_tanks == 0 {
        (mem.peak_enemy_air_seen * 2 + 3).clamp(7, 11)
    } else if enemy_air {
        (mem.peak_enemy_air_seen + 5).clamp(6, 8)
    } else if has_factory && opening_armor_secured {
        let screen_min = 6.min(params.infantry_screen_cap);
        let by_tanks = (tank_count + 4).clamp(screen_min, params.infantry_screen_cap);
        let by_enemy = if mem.recent_enemy_inf >= 7 {
            8.min(params.infantry_screen_cap)
        } else {
            screen_min
        };
        by_tanks.max(by_enemy)
    } else {
        3
    };

    // CRITICAL R9/R10 FIX: When our Factory is EMPTY (`factory_queued == 0`) and waiting for $400 to start
    // a Tank whenever enemy ground armor is present (`!enemy_air || mem.recent_enemy_tanks >= 1`),
    // NEVER let `emergency_inf_floor = 5..7` drop `heavy_reserve` to 0.0!
    // Conversely, when Factory is ALREADY busy training (`factory_queued >= 1`), let Barracks top up
    // our 6-10 Infantry screen immediately (and keep >= 4 Infantry alive even while saving for 2nd Factory!).
    let eff_inf_now = inf_count + barracks_queued.saturating_sub(pending_eng);
    let empty_factory_tank_priority = has_factory
        && (!enemy_air || mem.recent_enemy_tanks >= 1)
        && factory_queued == 0
        && need_reserve_tank;
    let min_inf_before_heavy_reserve = if empty_factory_tank_priority {
        if (serious_emergency && tank_count == 0) || enemy_air {
            3
        } else {
            2
        }
    } else {
        emergency_inf_floor
    };
    let heavy_reserve = if allow_heavy_production && eff_inf_now >= min_inf_before_heavy_reserve {
        if need_reserve_heli
            && (heli_count == 0 || factory_queued > 0 || (is_big_team && team_slot == 1))
        {
            UnitKind::Helicopter.credit_cost() as f32
        } else if need_reserve_tank {
            if factory_queued == 0 {
                UnitKind::Tank.credit_cost() as f32
            } else if opening_armor_secured && eff_inf_now < desired_inf_screen {
                // Factory is actively building a Tank (12.0s) -> allow Barracks to top up our 6-10 Inf screen!
                0.0
            } else {
                260.0
            }
        } else if need_reserve_heli {
            UnitKind::Helicopter.credit_cost() as f32
        } else {
            0.0
        }
    } else {
        0.0
    };

    let min_screen_during_t2_scaling = has_factory
        && opening_armor_secured
        && saving_for_tech > 0.0
        && budget < 1850.0
        && !empty_factory_tank_priority
        && eff_inf_now < 4
        && budget >= UnitKind::Infantry.credit_cost() as f32;
    let mut inf_avail = if min_screen_during_t2_scaling {
        (avail - heavy_reserve)
            .max(UnitKind::Infantry.credit_cost() as f32)
            .min(budget)
    } else {
        (avail
            - heavy_reserve
            - if eff_inf_now >= 4 {
                support_ability_reserve
            } else {
                0.0
            })
        .max(0.0)
    };

    // 4. Barracks Engineers & Infantry (3rd Field Engineer permanently unlocked once opening 2 Tanks are secured!)
    let opp_x = (obs.map_width as f32 - home_x).clamp(16.0, obs.map_width as f32 - 16.0);
    let opp_z = (obs.map_height as f32 - home_z).clamp(16.0, obs.map_height as f32 - 16.0);
    let capturable_derricks = obs
        .oil_derricks
        .iter()
        .filter(|d| {
            if d.team == obs.team_id {
                return false;
            }
            let dh = (d.x - home_x).powi(2) + (d.z - home_z).powi(2);
            let do_sq = (d.x - opp_x).powi(2) + (d.z - opp_z).powi(2);
            dh <= do_sq * 1.08
        })
        .count();
    let owned_derricks = obs
        .oil_derricks
        .iter()
        .filter(|d| d.team == obs.team_id)
        .count();
    let barracks_camped = attackers_near_base >= 3 && inf_count + tank_count * 2 < 4;

    let own_half_derricks_total = obs
        .oil_derricks
        .iter()
        .filter(|d| {
            let dh = (d.x - home_x).powi(2) + (d.z - home_z).powi(2);
            let do_sq = (d.x - opp_x).powi(2) + (d.z - opp_z).powi(2);
            dh <= do_sq * 1.08
        })
        .count();

    // Round 11 Multi-Derrick Economy (4-12 Derricks on AlpineVillage / UrbanDesert / Farmland!):
    // - In 1v1 on 2+ Derrick/side maps, a 3rd pre-T2 Engineer ($100) captures our 2nd/3rd natural Derrick
    //   for +$250 instant bounty (+$150 immediate profit!) + +3.0 cr/s!
    // - In 2v2 (`is_2v2`), 4 team Engineers already capture 3 natural Derricks + co-op build dual 180s
    //   Factories; we then immediately scale to 3-4 Engineers per player (`6-8` team Engineers) post-T2!
    let want_pre_t2_third_eng = !is_2v2
        && !has_t2
        && !serious_emergency
        && (!mem.enemy_rush_advancing || inf_count >= 8)
        && inf_count >= 2
        && owned_derricks < 3
        && (if small_map {
            own_half_derricks_total >= 2 && capturable_derricks >= 1
        } else {
            capturable_derricks >= 1 || (owned_derricks < 2 && obs.tick < 1800)
        })
        && budget < 1800.0;

    let desired_engs = if !allow_heavy_production || barracks_camped {
        1
    } else if has_t2
        && opening_armor_secured
        && (capturable_derricks >= 1
            || !obs.visible_scrap.is_empty()
            || owned_derricks >= 3
            || bc.factories >= 2)
    {
        params.max_field_engineers
    } else if want_pre_t2_third_eng
        || (has_t2 && (opening_armor_secured || base_bldg_critical))
    {
        // Post-T2 always maintain >= 3 Engineers: 1 Home-Guard/Builder + 1 Field Tank Medic + 1-2 Derrick/Scrap!
        3
    } else {
        2
    };

    let max_inf = if !allow_heavy_production {
        4
    } else if has_t2 {
        // Round 8/9 Eco Discipline: Only surge to 16 AA Infantry against PURE Air (`recent_enemy_tanks == 0`);
        // against combined Tank + Heli armies, cap Infantry at 8-9 so Factory never starves!
        if enemy_air && mem.recent_enemy_tanks == 0 {
            16
        } else if (bc.factories >= 2 && budget >= 850.0) || mem.recent_enemy_inf >= 14 {
            params.infantry_screen_cap + 1
        } else if enemy_air {
            9
        } else {
            let screen_min = 6.min(params.infantry_screen_cap);
            desired_inf_screen.clamp(screen_min, params.infantry_screen_cap)
        }
    } else if serious_emergency || mem.enemy_rush_advancing {
        if saving_for_tech > 0.0 && !serious_emergency {
            pre_t2_inf_goal
        } else {
            pre_t2_inf_goal.max(19)
        }
    } else {
        pre_t2_inf_goal
    };

    let max_barracks_q =
        if has_t2 || serious_emergency || mem.enemy_rush_detected || enemy_air {
            2
        } else {
            1
        };

    let helis_over_barracks = obs
        .enemy_units
        .iter()
        .filter(|e| {
            e.kind == UnitKind::Helicopter
                && obs.my_buildings.iter().any(|b| {
                    b.kind == BuildingKind::Barracks && (e.x - b.x).powi(2) + (e.z - b.z).powi(2) < 23.0 * 23.0
                })
        })
        .count();
    let hold_for_aa_batch = helis_over_barracks >= 2 && inf_count == 0 && inf_avail < 160.0;

    for b in &obs.my_buildings {
        if remaining_cap == 0
            || !b.is_complete()
            || b.kind != BuildingKind::Barracks
            || b.queue_len >= max_barracks_q
        {
            continue;
        }

        // Opening order: Inf #1 (flank +1 Derrick scout, t=25s) -> Eng #2 -> Inf #2 (flank -1 Derrick
        // scout -> enemy observer) -> Eng #3 ($100 for 2nd Derrick +$250 bounty!) -> Inf #3!
        let eff_inf = inf_count + barracks_queued.saturating_sub(pending_eng);
        let want_scout_inf_first = !has_t2
            && !mem.enemy_rush_advancing
            && !serious_emergency
            && ((effective_eng == 1 && eff_inf == 0) || (effective_eng == 2 && eff_inf < 2));

        // Never spend $100 replacing Engineer #2/#3 out of an empty Factory's $400 Tank fund,
        // and never pay $100 when 0 Engineers are alive and the free auto-respawn is <= 6.0s away!
        let free_respawn_imminent = effective_eng == 0
            && obs.economy.engineer_respawn_timer > 0.0
            && obs.economy.engineer_respawn_timer <= 6.0;
        let eng_cost = UnitKind::Engineer.credit_cost() as f32;
        let can_afford_eng = if free_respawn_imminent {
            false
        } else if effective_eng == 0 || (has_t2 && effective_eng < 2) {
            budget >= eng_cost
        } else if has_t2
            && effective_eng < desired_engs
            && support_ability_reserve <= 0.0
            && (capturable_derricks >= 1 || !obs.visible_scrap.is_empty() || tank_count >= 2)
        {
            budget >= eng_cost
                && ((factory_queued >= 1 && (effective_eng < 3 || budget >= eng_cost + 40.0))
                    || budget >= UnitKind::Tank.credit_cost() as f32 + eng_cost)
        } else if empty_factory_tank_priority {
            (avail - heavy_reserve - support_ability_reserve).max(0.0) >= eng_cost
        } else if !has_t2 && effective_eng < desired_engs {
            budget >= eng_cost && (saving_for_tech <= 0.0 || budget < 1800.0)
        } else {
            (avail - heavy_reserve - support_ability_reserve).max(0.0) >= eng_cost
        };

        if !want_scout_inf_first
            && effective_eng < desired_engs
            && remaining_cap >= UnitKind::Engineer.supply_cost() as usize
            && can_afford_eng
            && b.queue_len == 0
        {
            out_cmds.push(PrioritizedCmd::new(
                CommandPriority::MacroProduction,
                PlayerCommand::QueueUnit {
                    player_id: obs.player_id,
                    building_id: b.id,
                    kind: UnitKind::Engineer,
                },
            ));
            budget -= eng_cost;
            avail = (avail - eng_cost).max(0.0);
            inf_avail = (inf_avail - eng_cost).max(0.0);
            effective_eng += 1;
            barracks_queued += 1;
            remaining_cap -= UnitKind::Engineer.supply_cost() as usize;
            continue;
        }

        let eff_inf = inf_count + barracks_queued.saturating_sub(pending_eng);
        let inf_cost = UnitKind::Infantry.credit_cost() as f32;
        if eff_inf < max_inf
            && remaining_cap >= UnitKind::Infantry.supply_cost() as usize
            && inf_avail >= inf_cost
            && !hold_for_aa_batch
        {
            out_cmds.push(PrioritizedCmd::new(
                CommandPriority::MacroProduction,
                PlayerCommand::QueueUnit {
                    player_id: obs.player_id,
                    building_id: b.id,
                    kind: UnitKind::Infantry,
                },
            ));
            budget -= inf_cost;
            avail = (avail - inf_cost).max(0.0);
            inf_avail -= inf_cost;
            barracks_queued += 1;
            remaining_cap -= UnitKind::Infantry.supply_cost() as usize;
        }
    }
}

/// Picks the highest-value FoW-only exploration / attack sector when no enemies are currently visible.
pub fn pick_exploration_target(
    obs: &BotObservation<'_>,
    home_x: f32,
    home_z: f32,
    remembered_enemy_sites: &[RememberedBuilding],
    scout_phase: u32,
    for_air: bool,
) -> (f32, f32) {
    // Honor fresh teammate Attack pings in 2v2+ / coop skirmishes!
    if let Some(ping) = obs
        .team_pings
        .iter()
        .filter(|p| {
            p.player_id != obs.player_id && p.kind == MapPingKind::Attack && p.age_ticks <= 240
        })
        .min_by_key(|p| p.age_ticks)
    {
        return if for_air {
            (ping.x, ping.z)
        } else {
            obs.find_nearest_fair_passable(UnitKind::Tank, ping.x, ping.z, 10)
        };
    }

    if !remembered_enemy_sites.is_empty() {
        let best = remembered_enemy_sites
            .iter()
            .min_by(|a, b| {
                let kind_w = |k: BuildingKind| match k {
                    BuildingKind::Helipad => 0.0,
                    BuildingKind::Factory => 4.0,
                    BuildingKind::Barracks => 12.0,
                    _ => 25.0,
                };
                let da = ((a.x - home_x).powi(2) + (a.z - home_z).powi(2)).sqrt();
                let db = ((b.x - home_x).powi(2) + (b.z - home_z).powi(2)).sqrt();
                let sa = da * 0.45 + a.last_hp_ratio * 28.0 + kind_w(a.kind);
                let sb = db * 0.45 + b.last_hp_ratio * 28.0 + kind_w(b.kind);
                sa.total_cmp(&sb)
            })
            .unwrap();
        return (best.x, best.z);
    }

    let w = obs.map_width as f32;
    let h = obs.map_height as f32;

    let opp_x = (w - home_x).clamp(16.0, w - 16.0);
    let opp_z = (h - home_z).clamp(16.0, h - 16.0);
    let (fair_ox, fair_oz) = if for_air {
        (opp_x, opp_z)
    } else {
        obs.find_nearest_fair_passable(UnitKind::Tank, opp_x, opp_z, 12)
    };
    if obs.fow_at(fair_ox, fair_oz) == FowState::Unexplored {
        return (fair_ox, fair_oz);
    }

    // Sweep an 8-point ring (`22t` & `42t`) around `(opp_x, opp_z)` for Unexplored enemy base pockets
    // (2v2 twin bases & offset Factories!) BEFORE wandering to far map corners!
    for &ring_r in &[22.0_f32, 42.0] {
        for k in 0..8usize {
            let idx = (k + (scout_phase as usize) + (obs.player_id as usize)) % 8;
            let ang = (idx as f32) * (std::f32::consts::TAU / 8.0);
            let rx = (opp_x + ang.cos() * ring_r).clamp(12.0, w - 12.0);
            let rz = (opp_z + ang.sin() * ring_r).clamp(12.0, h - 12.0);
            let (fx, fz) = if for_air {
                (rx, rz)
            } else {
                obs.find_nearest_fair_passable(UnitKind::Tank, rx, rz, 10)
            };
            if obs.fow_at(fx, fz) == FowState::Unexplored {
                return (fx, fz);
            }
        }
    }

    if obs.team_count > 2 {
        for &(qx, qz) in &[
            (opp_x, home_z.clamp(16.0, h - 16.0)),
            (home_x.clamp(16.0, w - 16.0), opp_z),
        ] {
            let (fx, fz) = if for_air {
                (qx, qz)
            } else {
                obs.find_nearest_fair_passable(UnitKind::Tank, qx, qz, 12)
            };
            if obs.fow_at(fx, fz) == FowState::Unexplored {
                return (fx, fz);
            }
        }
    }

    let grid = 7usize;
    let mut best_candidate: Option<(f32, f32, f32)> = None;

    for gz in 0..grid {
        for gx in 0..grid {
            let raw_x = ((gx as f32 + 0.5) / (grid as f32)) * (w - 24.0) + 12.0;
            let raw_z = ((gz as f32 + 0.5) / (grid as f32)) * (h - 24.0) + 12.0;
            let (cx, cz) = if for_air {
                (raw_x, raw_z)
            } else if obs.terrain.is_terrain_passable(UnitKind::Tank, raw_x, raw_z) {
                (raw_x, raw_z)
            } else {
                let (nx, nz) = obs.find_nearest_fair_passable(UnitKind::Tank, raw_x, raw_z, 8);
                if !obs.terrain.is_terrain_passable(UnitKind::Tank, nx, nz) {
                    continue;
                }
                (nx, nz)
            };

            let fow = obs.fow_at(cx, cz);
            if fow == FowState::Visible {
                continue;
            }
            let dist_home = ((cx - home_x).powi(2) + (cz - home_z).powi(2)).sqrt();
            let dist_opp = ((cx - opp_x).powi(2) + (cz - opp_z).powi(2)).sqrt();
            let hash = ((gx * 7 + gz * 13 + (obs.player_id as usize) * 5 + (scout_phase as usize) * 3) % 11) as f32;
            let unexplored_bonus = if fow == FowState::Unexplored { 46.0 } else { 0.0 };
            let score = dist_home * 0.45 - dist_opp * 1.25 + unexplored_bonus + hash * 1.8;
            if best_candidate.is_none_or(|b| score > b.0) {
                best_candidate = Some((score, cx, cz));
            }
        }
    }

    if let Some((_, x, z)) = best_candidate {
        return (x, z);
    }

    (fair_ox, fair_oz)
}
