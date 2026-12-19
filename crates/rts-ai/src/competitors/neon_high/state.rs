//! Deterministic tactical memory, shadow production tracking, enemy intel, and terrain cache
//! for Gemini Neon High (`neon-high`).
//!
//! Strictly FoW-compliant: only consumes `BotObservation` and static terrain queries.

use std::collections::{BTreeMap, BTreeSet};

use rts_sim::types::{BuildingKind, FowState, PlayerCommand, TerrainCell, UnitKind, HELI_MAX_ROCKETS};

use crate::observe::BotObservation;

/// Tracks an in-flight `BuildOrder` (site is NOT reserved or paid until Engineer arrives!).
#[derive(Debug, Clone, Copy)]
pub struct PendingBuild {
    pub engineer_id: u32,
    pub kind: BuildingKind,
    pub x: f32,
    pub z: f32,
    pub issued_tick: u32,
}

/// FoW-derived strategic intelligence about the opponent's composition & posture.
#[derive(Debug, Clone, Default)]
pub struct EnemyIntel {
    pub enemy_inf_rush: bool,
    pub enemy_has_armor: bool,
    pub enemy_has_air: bool,
    pub enemy_inf_peak: usize,
    pub enemy_inf_near_base: usize,
    pub enemy_tanks_near_base: usize,
    pub enemy_air_near_base: usize,
    pub enemy_total_near_base: usize,
    pub ally_under_attack: bool,
    pub own_under_attack: bool,
    pub own_bldg_taking_heavy_dmg: bool,
}

/// Persistent deterministic tactical memory for a single `neon_high` bot.
#[derive(Debug, Clone, Default)]
pub struct TacticalMemory {
    pub home_pos: Option<(f32, f32)>,
    pub pending_build: Option<PendingBuild>,
    /// Pre-selected T2 build site so Engineers pre-stage BEFORE credits reach threshold.
    pub prestaged_site: Option<(BuildingKind, f32, f32)>,
    pub build_retry_count: u32,
    pub rallied_buildings: BTreeSet<u32>,
    /// Shadow production queue per own building ID to know exact queued counts per `UnitKind`.
    pub shadow_queues: BTreeMap<u32, Vec<UnitKind>>,
    /// Helicopters currently returning to / reloading at a friendly Helipad.
    pub reloading_helis: BTreeSet<u32>,
    /// Last-seen positions of enemy production buildings (remembered in shroud).
    pub remembered_enemy_buildings: Vec<(f32, f32)>,
    /// Civilian building IDs recently observed firing garrisoned enemy shots or under siege.
    pub contested_civ_buildings: BTreeMap<u32, u32>,
    /// Committed exploration/attack sector so armies don't oscillate mid-march.
    pub committed_sector: Option<(f32, f32, u32)>,
    /// Units released into an active combined-arms assault wave.
    pub committed_attackers: BTreeSet<u32>,
    pub wave_state_tick: u32,
    /// Cooldown tick per unit ID to prevent redundant order spam.
    pub last_order_tick: BTreeMap<u32, u32>,
    /// Last move target issued per unit ID (for redundant-move deduplication).
    pub last_move_target: BTreeMap<u32, (f32, f32)>,
    /// Dedicated early scout Infantry ID (reveals enemy base & build order).
    pub scout_unit_id: Option<u32>,
    pub early_scout_sent: bool,
    pub scout_phase: u32,
    /// Latches true once we commit to banking for our first Helipad so 1 dead unit doesn't thrash it.
    pub saving_helipad_latch: bool,
    /// Cached Forest ambush tiles near home facing map center (`(x, z)`).
    pub home_forest_spots: Vec<(f32, f32)>,
    pub forest_cache_anchor: Option<(f32, f32)>,
    /// Latest FoW-derived strategic enemy assessment.
    pub intel: EnemyIntel,
}

impl TacticalMemory {
    /// Refreshes all FoW-visible state, shadow queues, enemy intel, and wave commitments.
    pub fn refresh(&mut self, obs: &BotObservation<'_>) {
        // 1. Anchor home_pos to own Barracks (preferred), else any own production building,
        //    else own Engineer, else teammate building (for eliminated-player respawn).
        if let Some(b) = obs
            .my_buildings
            .iter()
            .find(|b| b.kind == BuildingKind::Barracks)
            .or_else(|| obs.my_buildings.first())
        {
            self.home_pos = Some((b.x, b.z));
        } else if self.home_pos.is_none() || obs.my_buildings.is_empty() {
            if let Some(eng) = obs.my_units.iter().find(|u| u.kind == UnitKind::Engineer) {
                self.home_pos = Some((eng.x, eng.z));
            } else if let Some(ally_b) = obs.ally_buildings.first() {
                self.home_pos = Some((ally_b.x, ally_b.z));
            }
        }

        // 1b. Refresh cached Forest ambush positions near home facing map center.
        let (hx, hz) = self.home(obs);
        let need_forest_scan = self
            .forest_cache_anchor
            .is_none_or(|(fx, fz)| dist_sq(fx, fz, hx, hz) > 12.0 * 12.0);
        if need_forest_scan {
            self.forest_cache_anchor = Some((hx, hz));
            self.home_forest_spots = find_home_forest_spots(obs, hx, hz);
        }

        // 2. Sync shadow production queues with observed `b.queue_len`.
        let my_bldg_ids: BTreeSet<u32> = obs.my_buildings.iter().map(|b| b.id).collect();
        self.shadow_queues.retain(|id, _| my_bldg_ids.contains(id));
        self.rallied_buildings.retain(|id| my_bldg_ids.contains(id));
        for b in &obs.my_buildings {
            if let Some(q) = self.shadow_queues.get_mut(&b.id) {
                if q.len() > b.queue_len {
                    let completed = q.len() - b.queue_len;
                    q.drain(..completed);
                }
            }
        }

        // 3. Reconcile `pending_build` immediately if foundation spawned OR Engineer became idle!
        if let Some(pb) = self.pending_build {
            let eng = obs.my_units.iter().find(|u| u.id == pb.engineer_id);
            let foundation_spawned = obs.my_buildings.iter().any(|b| {
                b.kind == pb.kind && dist_sq(b.x, b.z, pb.x, pb.z) < 9.5 * 9.5
            });
            let elapsed = obs.tick.saturating_sub(pb.issued_tick);
            // If Engineer stopped being busy after >= 8 ticks without spawning a foundation,
            // the BuildOrder failed on arrival (blocked or low credits) -> retry immediately!
            let failed_early = elapsed >= 8 && eng.is_some_and(|e| !e.is_busy && !e.is_working());
            let timed_out = elapsed > 180;
            if foundation_spawned {
                self.pending_build = None;
                self.prestaged_site = None;
                self.build_retry_count = 0;
            } else if eng.is_none() || failed_early || timed_out {
                self.pending_build = None;
                self.prestaged_site = None;
                self.build_retry_count = self.build_retry_count.wrapping_add(1);
            }
        }

        // 4. Prune reloading_helis once full rockets or destroyed.
        let alive_ids: BTreeSet<u32> = obs.my_units.iter().map(|u| u.id).collect();
        self.reloading_helis.retain(|&hid| {
            obs.my_units
                .iter()
                .find(|u| u.id == hid)
                .is_some_and(|u| u.rocket_count < HELI_MAX_ROCKETS)
        });
        if let Some(sid) = self.scout_unit_id {
            if !alive_ids.contains(&sid) {
                self.scout_unit_id = None;
            }
        }

        // 5. Prune dead units from order caches periodically.
        if obs.tick % 80 == 0 {
            self.last_order_tick.retain(|id, _| alive_ids.contains(id));
            self.last_move_target.retain(|id, _| alive_ids.contains(id));
        }

        // 6. Track visible enemy production buildings in memory, prune cleared ones in live vision.
        for eb in &obs.enemy_buildings {
            if eb.kind.is_production()
                && !self
                    .remembered_enemy_buildings
                    .iter()
                    .any(|&(rx, rz)| dist_sq(rx, rz, eb.x, eb.z) < 8.0 * 8.0)
            {
                self.remembered_enemy_buildings.push((eb.x, eb.z));
            }
        }
        self.remembered_enemy_buildings.retain(|&(rx, rz)| {
            if obs.fow_at(rx, rz) != FowState::Visible {
                return true;
            }
            obs.enemy_buildings
                .iter()
                .any(|eb| eb.kind.is_production() && dist_sq(eb.x, eb.z, rx, rz) < 9.5 * 9.5)
        });

        // 7. Track enemy-occupied / damaged contested civilian buildings (strictly FoW-fair).
        for e in &obs.enemy_units {
            if e.is_garrisoned() {
                if let Some(civ) = obs
                    .civilian_buildings
                    .iter()
                    .find(|c| c.team != obs.team_id && dist_sq(e.x, e.z, c.x, c.z) < 6.5 * 6.5)
                {
                    self.contested_civ_buildings.insert(civ.id, obs.tick);
                }
            }
        }
        for c in &obs.civilian_buildings {
            if c.team != obs.team_id
                && c.hp < c.max_hp * 0.92
                && obs.fow_at(c.x, c.z) == FowState::Visible
            {
                self.contested_civ_buildings.insert(c.id, obs.tick);
            }
        }
        self.contested_civ_buildings.retain(|&cid, seen_tick| {
            obs.tick.saturating_sub(*seen_tick) <= 500
                && obs
                    .civilian_buildings
                    .iter()
                    .any(|c| c.id == cid && c.team != obs.team_id)
        });

        // 8. Refresh EnemyIntel from current FoW observations.
        self.update_enemy_intel(obs);

        // 9. Advance committed exploration sector when cleared or timed out.
        if let Some((sx, sz, set_tick)) = self.committed_sector {
            let cleared = obs.fow_at(sx, sz) == FowState::Visible
                && !obs
                    .enemy_buildings
                    .iter()
                    .any(|eb| eb.kind.is_production() && dist_sq(eb.x, eb.z, sx, sz) < 26.0 * 26.0)
                && !obs
                    .enemy_units
                    .iter()
                    .any(|eu| dist_sq(eu.x, eu.z, sx, sz) < 22.0 * 22.0);
            let timed_out = obs.tick.saturating_sub(set_tick) > 420;
            if cleared || timed_out {
                self.committed_sector = None;
                self.scout_phase = self.scout_phase.wrapping_add(1);
            }
        }
        if self.committed_sector.is_none() {
            let (nx, nz) = super::planner::pick_exploration_target(
                obs,
                hx,
                hz,
                &self.remembered_enemy_buildings,
                self.scout_phase,
                false,
            );
            self.committed_sector = Some((nx, nz, obs.tick));
        }

        let has_helipad = obs
            .my_buildings
            .iter()
            .any(|b| b.kind == BuildingKind::Helipad);
        if has_helipad || self.intel.own_under_attack || self.intel.own_bldg_taking_heavy_dmg {
            self.saving_helipad_latch = false;
        } else if obs.economy.credits >= 1150.0
            && obs
                .my_buildings
                .iter()
                .any(|b| b.kind == BuildingKind::Factory && b.is_complete())
        {
            let alive_tanks = obs.my_units.iter().filter(|u| u.kind == UnitKind::Tank).count();
            if alive_tanks >= 3 || (self.intel.enemy_has_air && alive_tanks >= 2) {
                self.saving_helipad_latch = true;
            }
        }

        // 10. Coordinated combined-arms wave release (never trickle 1-by-1!).
        self.update_wave_commitment(obs, &alive_ids);
    }

    fn update_enemy_intel(&mut self, obs: &BotObservation<'_>) {
        let mut vis_inf = 0usize;
        let mut inf_near = 0usize;
        let mut tanks_near = 0usize;
        let mut air_near = 0usize;
        let mut ally_threat = false;

        for e in &obs.enemy_units {
            match e.kind {
                UnitKind::Infantry => vis_inf += 1,
                UnitKind::Tank => self.intel.enemy_has_armor = true,
                UnitKind::Helicopter => self.intel.enemy_has_air = true,
                UnitKind::Engineer => {}
            }
            let near_own = obs.my_buildings.iter().any(|b| {
                let r = if e.kind.is_air() { 52.0 } else { 44.0 };
                dist_sq(e.x, e.z, b.x, b.z) < r * r
            });
            if near_own {
                match e.kind {
                    UnitKind::Infantry => inf_near += 1,
                    UnitKind::Tank => tanks_near += 1,
                    UnitKind::Helicopter => air_near += 1,
                    UnitKind::Engineer => {}
                }
            }
            if !ally_threat
                && obs.ally_buildings.iter().any(|b| {
                    b.kind.is_production() && dist_sq(e.x, e.z, b.x, b.z) < 46.0 * 46.0
                })
            {
                ally_threat = true;
            }
        }
        for eb in &obs.enemy_buildings {
            match eb.kind {
                BuildingKind::Factory => self.intel.enemy_has_armor = true,
                BuildingKind::Helipad => self.intel.enemy_has_air = true,
                _ => {}
            }
        }

        if vis_inf > self.intel.enemy_inf_peak {
            self.intel.enemy_inf_peak = vis_inf;
        }
        if obs.tick < 6000 && (vis_inf >= 6 || inf_near >= 4) {
            self.intel.enemy_inf_rush = true;
        }

        self.intel.enemy_inf_near_base = inf_near;
        self.intel.enemy_tanks_near_base = tanks_near;
        self.intel.enemy_air_near_base = air_near;
        self.intel.enemy_total_near_base = inf_near + tanks_near + air_near;
        self.intel.own_under_attack = self.intel.enemy_total_near_base > 0;
        self.intel.ally_under_attack = ally_threat;
        self.intel.own_bldg_taking_heavy_dmg = obs
            .my_buildings
            .iter()
            .any(|b| b.is_complete() && b.hp < b.max_hp * 0.72);
    }

    fn update_wave_commitment(&mut self, obs: &BotObservation<'_>, alive_ids: &BTreeSet<u32>) {
        self.committed_attackers.retain(|id| alive_ids.contains(id));

        let mut reserve_ids: Vec<u32> = Vec::new();
        let mut reserve_power = 0usize;
        let mut reserve_tanks = 0usize;
        let mut reserve_helis = 0usize;
        let mut reserve_inf = 0usize;

        for u in &obs.my_units {
            if self.committed_attackers.contains(&u.id)
                || u.is_garrisoned()
                || self.scout_unit_id == Some(u.id)
            {
                continue;
            }
            match u.kind {
                UnitKind::Infantry => {
                    reserve_ids.push(u.id);
                    reserve_power += 1;
                    reserve_inf += 1;
                }
                UnitKind::Tank => {
                    reserve_ids.push(u.id);
                    reserve_power += 3;
                    reserve_tanks += 1;
                }
                UnitKind::Helicopter if u.rocket_count > 0 => {
                    reserve_ids.push(u.id);
                    reserve_power += 3;
                    reserve_helis += 1;
                }
                _ => {}
            }
        }

        let has_factory = obs
            .my_buildings
            .iter()
            .any(|b| b.kind == BuildingKind::Factory && b.is_complete());
        let has_helipad = obs
            .my_buildings
            .iter()
            .any(|b| b.kind == BuildingKind::Helipad && b.is_complete());
        let has_t2 = has_factory || has_helipad;

        let committed_tanks_alive = obs
            .my_units
            .iter()
            .filter(|u| u.kind == UnitKind::Tank && self.committed_attackers.contains(&u.id))
            .count();

        let near_cap = (obs.economy.unit_count as usize) * 4 >= (obs.economy.unit_cap as usize) * 3;
        let waited_long = obs.tick.saturating_sub(self.wave_state_tick) >= 540;

        // CRITICAL ANTI-TRICKLE & SCRAP-PRESERVATION RULE:
        // Never send a weak 2-Tank wave into an enemy base to die and donate 400-600 cr of scrap!
        // Hold for a decisive 3-Tank (+ Infantry) timing wave that:
        //   (a) catches any enemy 2-Tank attack on OUR side of the map for +400 cr free scrap, and
        //   (b) overwhelms enemy defenders + Engineers when we counter-push!
        let release_for_ally_defense = self.intel.ally_under_attack
            && !self.intel.own_under_attack
            && (reserve_tanks >= 2 || reserve_power >= 5);

        let release_wave = if !has_t2 {
            // Pre-Factory discipline: hold opening Infantry defensively at home/forest/garrison
            // until Factory completes, unless we massed a huge 10+ Infantry push or near cap.
            release_for_ally_defense || reserve_inf >= 10 || (near_cap && reserve_power >= 5)
        } else {
            let base_safe_to_push =
                self.intel.enemy_tanks_near_base == 0 && self.intel.enemy_inf_near_base < 4;
            let enemy_air_only = self.intel.enemy_has_air && !self.intel.enemy_has_armor;
            let first_wave_ready = if enemy_air_only {
                // Against pure Air, ALWAYS push with a lethal AA Infantry umbrella (7+ Inf)
                // so enemy Helicopters explode if they try to snipe our Tanks!
                (reserve_inf >= 7 && reserve_tanks >= 1)
                    || (reserve_inf >= 6 && reserve_tanks >= 2)
                    || reserve_inf >= 10
                    || (reserve_helis >= 2 && reserve_inf >= 4)
            } else {
                (reserve_tanks >= 3 && (reserve_inf >= 2 || reserve_helis >= 1))
                    || reserve_tanks >= 4
            };
            release_for_ally_defense
                || (base_safe_to_push && first_wave_ready)
                || (base_safe_to_push && reserve_power >= 12 && (reserve_tanks >= 2 || reserve_helis >= 2))
                || (base_safe_to_push && committed_tanks_alive >= 2 && (reserve_tanks >= 1 && reserve_power >= 4))
                || (base_safe_to_push && committed_tanks_alive >= 3 && reserve_power >= 4)
                || (near_cap && reserve_power >= 4)
                || (base_safe_to_push && waited_long && (reserve_tanks >= 2 || reserve_power >= 9))
        };

        if release_wave && !reserve_ids.is_empty() {
            for id in reserve_ids {
                self.committed_attackers.insert(id);
            }
            self.wave_state_tick = obs.tick;
        }
    }

    /// Updates shadow queues, pending_build, rally cache, and order ticks strictly for
    /// commands that actually passed `ApmLimiter`! Zero state desync under APM pressure.
    pub fn record_admitted_commands(&mut self, tick: u32, admitted: &[PlayerCommand]) {
        for cmd in admitted {
            match cmd {
                PlayerCommand::QueueUnit {
                    building_id, kind, ..
                } => {
                    self.shadow_queues
                        .entry(*building_id)
                        .or_default()
                        .push(*kind);
                }
                PlayerCommand::SetRally { building_id, .. } => {
                    self.rallied_buildings.insert(*building_id);
                }
                PlayerCommand::BuildOrder {
                    engineer_id,
                    kind,
                    x,
                    z,
                    ..
                } => {
                    self.pending_build = Some(PendingBuild {
                        engineer_id: *engineer_id,
                        kind: *kind,
                        x: *x,
                        z: *z,
                        issued_tick: tick,
                    });
                    self.last_order_tick.insert(*engineer_id, tick);
                }
                PlayerCommand::RepairOrAssist { engineer_ids, .. }
                | PlayerCommand::CollectScrap { engineer_ids, .. }
                | PlayerCommand::EngineerAutoMode { engineer_ids, .. } => {
                    for &id in engineer_ids {
                        self.last_order_tick.insert(id, tick);
                    }
                }
                PlayerCommand::HelipadReload { heli_ids, .. } => {
                    for &id in heli_ids {
                        self.reloading_helis.insert(id);
                        self.last_order_tick.insert(id, tick);
                    }
                }
                PlayerCommand::Move {
                    unit_ids, x, z, ..
                }
                | PlayerCommand::AttackMove {
                    unit_ids, x, z, ..
                } => {
                    for &id in unit_ids {
                        self.last_order_tick.insert(id, tick);
                        self.last_move_target.insert(id, (*x, *z));
                    }
                }
                PlayerCommand::FormationMove {
                    unit_ids,
                    center_x,
                    center_z,
                    ..
                } => {
                    for &id in unit_ids {
                        self.last_order_tick.insert(id, tick);
                        self.last_move_target.insert(id, (*center_x, *center_z));
                    }
                }
                PlayerCommand::AttackEntity { unit_ids, .. }
                | PlayerCommand::Fortify { unit_ids, .. }
                | PlayerCommand::Garrison { unit_ids, .. }
                | PlayerCommand::Stop { unit_ids, .. } => {
                    for &id in unit_ids {
                        self.last_order_tick.insert(id, tick);
                    }
                }
                PlayerCommand::Ungarrison { .. } | PlayerCommand::CancelQueue { .. } => {}
            }
        }
    }

    /// Counts units of `kind` currently in our shadow queues across all own buildings.
    pub fn queued_count(&self, kind: UnitKind) -> usize {
        self.shadow_queues
            .values()
            .flat_map(|q| q.iter())
            .filter(|&&k| k == kind)
            .count()
    }

    #[inline]
    pub fn is_attacker(&self, unit_id: u32) -> bool {
        self.committed_attackers.contains(&unit_id)
    }

    #[inline]
    pub fn ticks_since_order(&self, tick: u32, unit_id: u32) -> u32 {
        tick.saturating_sub(self.last_order_tick.get(&unit_id).copied().unwrap_or(0))
    }

    #[inline]
    pub fn moved_near_recently(&self, unit_id: u32, x: f32, z: f32, tol: f32) -> bool {
        self.last_move_target
            .get(&unit_id)
            .is_some_and(|&(lx, lz)| dist_sq(lx, lz, x, z) <= tol * tol)
    }

    pub fn home(&self, obs: &BotObservation<'_>) -> (f32, f32) {
        self.home_pos
            .unwrap_or((obs.map_width as f32 * 0.5, obs.map_height as f32 * 0.5))
    }

    /// Forward staging point between home base and map center (or enemy direction).
    pub fn staging_point(&self, obs: &BotObservation<'_>, staging_dist: f32) -> (f32, f32) {
        let (hx, hz) = self.home(obs);
        let (tx, tz) = self
            .remembered_enemy_buildings
            .first()
            .copied()
            .unwrap_or((obs.map_width as f32 * 0.5, obs.map_height as f32 * 0.5));
        let dx = tx - hx;
        let dz = tz - hz;
        let d = (dx * dx + dz * dz).sqrt().max(1.0);
        let sx = (hx + (dx / d) * staging_dist).clamp(8.0, obs.map_width as f32 - 8.0);
        let sz = (hz + (dz / d) * staging_dist).clamp(8.0, obs.map_height as f32 - 8.0);
        obs.find_nearest_fair_passable(UnitKind::Tank, sx, sz, 10)
    }

    /// Mirrored opposite quadrant across map center (natural enemy spawn region on symmetric maps).
    pub fn mirrored_enemy_corner(&self, obs: &BotObservation<'_>) -> (f32, f32) {
        let (hx, hz) = self.home(obs);
        let w = obs.map_width as f32;
        let h = obs.map_height as f32;
        let ox = (w - hx).clamp(16.0, w - 16.0);
        let oz = (h - hz).clamp(16.0, h - 16.0);
        obs.find_nearest_fair_passable(UnitKind::Infantry, ox, oz, 12)
    }
}

/// Scans static terrain around `(hx, hz)` toward map center for up to 4 well-spaced Forest tiles
/// where defensive Infantry gain stealth + 0.60x cover (which stacks with 0.34x Fortify = ~5x EHP!).
fn find_home_forest_spots(obs: &BotObservation<'_>, hx: f32, hz: f32) -> Vec<(f32, f32)> {
    let cx = obs.map_width as f32 * 0.5;
    let cz = obs.map_height as f32 * 0.5;
    let to_cx = cx - hx;
    let to_cz = cz - hz;
    let to_len = (to_cx * to_cx + to_cz * to_cz).sqrt().max(1.0);
    let dir_x = to_cx / to_len;
    let dir_z = to_cz / to_len;

    let mut candidates: Vec<(f32, f32, f32)> = Vec::new();
    let w = obs.map_width as i32;
    let h = obs.map_height as i32;
    let bx = hx.floor() as i32;
    let bz = hz.floor() as i32;

    for dz in (-28..=28).step_by(2) {
        let iz = bz + dz;
        if iz < 6 || iz >= h - 6 {
            continue;
        }
        for dx in (-28..=28).step_by(2) {
            let ix = bx + dx;
            if ix < 6 || ix >= w - 6 {
                continue;
            }
            let d2 = (dx * dx + dz * dz) as f32;
            if !(11.0 * 11.0..=28.0 * 28.0).contains(&d2) {
                continue;
            }
            if obs.terrain.cell_at(ix as u32, iz as u32) != TerrainCell::Forest {
                continue;
            }
            let fx = ix as f32 + 0.5;
            let fz = iz as f32 + 0.5;
            let d = d2.sqrt();
            // Prefer forest tiles on the forward arc facing map center (dot > 0.15)
            let dot = ((fx - hx) * dir_x + (fz - hz) * dir_z) / d;
            if dot < 0.10 {
                continue;
            }
            // Prefer ideal ~18-tile distance from home and well aligned toward center
            let score = (d - 18.0).abs() - dot * 10.0;
            candidates.push((score, fx, fz));
        }
    }

    candidates.sort_by(|a, b| a.0.total_cmp(&b.0));

    let mut chosen: Vec<(f32, f32)> = Vec::new();
    for (_, x, z) in candidates {
        if chosen.iter().all(|&(cx0, cz0)| dist_sq(x, z, cx0, cz0) >= 3.4 * 3.4) {
            chosen.push((x, z));
            if chosen.len() >= 4 {
                break;
            }
        }
    }
    chosen
}

#[inline]
pub fn dist_sq(ax: f32, az: f32, bx: f32, bz: f32) -> f32 {
    let dx = ax - bx;
    let dz = az - bz;
    dx * dx + dz * dz
}
