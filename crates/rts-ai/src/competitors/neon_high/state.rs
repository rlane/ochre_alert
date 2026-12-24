//! Deterministic tactical memory, shadow production tracking, enemy intel, and terrain cache
//! for Gemini Neon High (`neon-high`).
//!
//! Strictly FoW-compliant: only consumes `BotObservation` and static terrain queries.

use std::collections::{BTreeMap, BTreeSet};

use rts_sim::vars::{defaults};
use rts_sim::types::{
    is_pos_in_smoke, BuildingKind, FowState, MapPingKind, PlayerCommand, TerrainCell, UnitKind,
    NEUTRAL_ID,
};

use crate::observe::BotObservation;
use super::genes::Params;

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
    pub enemy_rush_advancing: bool,
    pub rush_repelled: bool,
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
    pub has_unowned_derrick: bool,
    pub owned_derricks: usize,
    /// World coordinates of an Oil Derrick currently being captured by an enemy team.
    pub enemy_capturing_derrick: Option<(f32, f32)>,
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
    /// Tanks/Helicopters currently walking to or docked inside a Factory/Helipad for 100% HP repair.
    pub docking_units: BTreeSet<u32>,
    /// High-value visible ArtilleryCall target `(x, z, score)` computed this tick (for macro reserve).
    pub pending_artillery_target: Option<(f32, f32, f32)>,
    /// Tick when we started reserving credits for an Artillery strike (caps reserve at 22s).
    pub artillery_reserve_start_tick: Option<u32>,
    /// Last tick we emitted an ArtilleryCall, SmokeCall, or team MapPing (dedup/rate-limit).
    pub last_artillery_tick: u32,
    pub last_smoke_tick: u32,
    pub last_ping_tick: u32,
    /// Number of perimeter observers dispatched (allows 1 replacement if observer #1 dies early!).
    pub perimeter_obs_dispatches: u8,
    /// Active teammate Defend ping target `(x, z)` if any teammate called for help.
    pub ally_defend_ping: Option<(f32, f32)>,
    /// Active teammate Attack ping target `(x, z)` for 2v2 synchronized double-team pushes.
    pub ally_attack_ping: Option<(f32, f32)>,
    /// Distinct teammate `player_id`s observed via `obs.ally_units` / `obs.ally_buildings` (exact team size).
    pub seen_ally_players: BTreeSet<u8>,
    /// Last explicit `AttackEntity` target per unit ID (cuts redundant focus-fire APM churn).
    pub last_attack_target: BTreeMap<u32, u32>,
    /// Last-seen positions of enemy production buildings (remembered in shroud).
    pub remembered_enemy_buildings: Vec<(f32, f32)>,
    /// FoW-observed scrap piles remembered across shroud (`scrap_id -> (x, z, credit_value, seen_tick)`).
    pub remembered_scrap: BTreeMap<u32, (f32, f32, u32, u32)>,
    /// Civilian building IDs recently observed firing garrisoned enemy shots or under siege.
    pub contested_civ_buildings: BTreeMap<u32, u32>,
    /// Previous tick's HP for our own units & buildings (strictly FoW-fair ambush/hidden-bunker detection).
    pub prev_my_unit_hp: BTreeMap<u32, f32>,
    pub prev_my_bldg_hp: BTreeMap<u32, f32>,
    /// Own building IDs recently taking weapon damage (`bldg_id -> until_tick`).
    pub bldg_under_fire_until: BTreeMap<u32, u32>,
    /// Committed exploration/attack sector so armies don't oscillate mid-march.
    pub committed_sector: Option<(f32, f32, u32)>,
    /// Units released into an active combined-arms assault wave.
    pub committed_attackers: BTreeSet<u32>,
    pub wave_state_tick: u32,
    /// Cooldown tick after a Lanchester wave abort/regroup before releasing the next push.
    pub regroup_until_tick: u32,
    /// Sticky pullback window per wounded Tank (`tank_id -> hold_back_until_tick`).
    pub wounded_retreat_until: BTreeMap<u32, u32>,
    /// Post-kite hold window for perimeter observers (`unit_id -> hold_until_tick`) to prevent yo-yoing.
    pub obs_kite_until: BTreeMap<u32, u32>,
    /// Cooldown tick per unit ID to prevent redundant order spam.
    pub last_order_tick: BTreeMap<u32, u32>,
    /// Last move target issued per unit ID (for redundant-move deduplication).
    pub last_move_target: BTreeMap<u32, (f32, f32)>,
    /// Dedicated early scout Infantry IDs (dual-flank sweep in 1v1 discovers ALL 2-5 natural Derricks!).
    pub scout_unit_id: Option<u32>,
    pub scout_waypoint_idx: usize,
    pub early_scout_sent: bool,
    pub scout_unit_id_2: Option<u32>,
    pub scout_waypoint_idx_2: usize,
    pub early_scout_2_sent: bool,
    /// Kiting enemy-base perimeter observers (early rush detection + guard pressure, 0 macro delay).
    pub perimeter_obs_1: Option<u32>,
    pub perimeter_obs_1_sent: bool,
    pub perimeter_obs_2: Option<u32>,
    pub perimeter_obs_2_sent: bool,
    /// Rolling 25s window of unique visible enemy Infantry IDs (`id -> last_seen_tick`).
    pub recent_enemy_inf_seen: BTreeMap<u32, u32>,
    /// Rolling 25s window of unique visible enemy Engineer IDs (`id -> last_seen_tick`).
    pub recent_enemy_eng_seen: BTreeMap<u32, u32>,
    /// Unique own Tank IDs ever seen alive (permanently unlocks 3rd/4th Eng & 5-6 Inf screen).
    pub seen_own_tank_ids: BTreeSet<u32>,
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
    pub fn refresh(&mut self, obs: &BotObservation<'_>, params: &Params) {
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
            // If Engineer stopped being busy after >= 12 ticks without spawning a foundation,
            // the BuildOrder failed on arrival (blocked or low credits) -> retry immediately!
            // Round 8: Never time out a walking Engineer at 9s (180t) when returning from a
            // distant Oil Derrick on 256/320 maps — allow up to 480 ticks while actively moving!
            let eng_moving = eng.is_some_and(|e| e.is_busy || e.is_moving() || e.is_working());
            let failed_early = elapsed >= 12 && !eng_moving;
            let timed_out = if eng_moving { elapsed > 480 } else { elapsed > 180 };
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

        // 4. Prune reloading_helis & docking_units once full or destroyed.
        let alive_ids: BTreeSet<u32> = obs.my_units.iter().map(|u| u.id).collect();
        self.reloading_helis.retain(|&hid| {
            obs.my_units
                .iter()
                .find(|u| u.id == hid)
                .is_some_and(|u| u.rocket_count < defaults().helicopter.max_rockets)
        });
        self.docking_units.retain(|&uid| {
            obs.my_units.iter().find(|u| u.id == uid).is_some_and(|u| {
                if u.is_docked() {
                    true
                } else {
                    match u.kind {
                        UnitKind::Tank => u.hp < u.max_hp * 0.94,
                        UnitKind::Helicopter => {
                            u.hp < u.max_hp * 0.94 || u.rocket_count < defaults().helicopter.max_rockets
                        }
                        _ => false,
                    }
                }
            })
        });
        // Track distinct teammate player IDs (exact 1v1 vs 2v2 vs 3v3+ detection all game!)
        for u in &obs.ally_units {
            if u.owner != obs.player_id {
                self.seen_ally_players.insert(u.owner);
            }
        }
        for b in &obs.ally_buildings {
            if b.owner != obs.player_id {
                self.seen_ally_players.insert(b.owner);
            }
        }

        // Check recent teammate Defend & Attack pings (strictly team-isolated in `obs.team_pings`)
        self.ally_defend_ping = obs
            .team_pings
            .iter()
            .filter(|p| {
                p.player_id != obs.player_id
                    && p.kind == MapPingKind::Defend
                    && p.age_ticks <= 240
            })
            .min_by_key(|p| p.age_ticks)
            .map(|p| (p.x, p.z));
        self.ally_attack_ping = obs
            .team_pings
            .iter()
            .filter(|p| {
                p.player_id != obs.player_id
                    && p.kind == MapPingKind::Attack
                    && p.age_ticks <= 220
            })
            .min_by_key(|p| p.age_ticks)
            .map(|p| (p.x, p.z));
        if let Some(sid) = self.scout_unit_id {
            if !alive_ids.contains(&sid) {
                self.scout_unit_id = None;
            }
        }
        if let Some(sid) = self.scout_unit_id_2 {
            if !alive_ids.contains(&sid) {
                self.scout_unit_id_2 = None;
            }
        }
        if let Some(oid) = self.perimeter_obs_1 {
            if !alive_ids.contains(&oid) {
                self.perimeter_obs_1 = None;
            }
        }
        if let Some(oid) = self.perimeter_obs_2 {
            if !alive_ids.contains(&oid) {
                self.perimeter_obs_2 = None;
            }
        }
        for u in &obs.my_units {
            if u.kind == UnitKind::Tank {
                self.seen_own_tank_ids.insert(u.id);
            }
        }

        // 5. Prune dead units from order caches periodically.
        if obs.tick % 80 == 0 {
            self.last_order_tick.retain(|id, _| alive_ids.contains(id));
            self.last_move_target.retain(|id, _| alive_ids.contains(id));
            self.last_attack_target.retain(|id, _| alive_ids.contains(id));
            self.wounded_retreat_until
                .retain(|id, until| alive_ids.contains(id) && *until > obs.tick);
            self.obs_kite_until
                .retain(|id, until| alive_ids.contains(id) && *until > obs.tick);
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

        // 6b. Remember FoW-visible scrap across shroud (strictly FoW-fair: only records seen
        //     `obs.visible_scrap` and prunes immediately once the tile is visible again & empty).
        for s in &obs.visible_scrap {
            self.remembered_scrap
                .insert(s.id, (s.x, s.z, s.credit_value as u32, obs.tick));
        }
        self.remembered_scrap.retain(|&sid, val| {
            let (sx, sz, _, seen_tick) = *val;
            if obs.tick.saturating_sub(seen_tick) > 1600 {
                return false;
            }
            if obs.fow_at(sx, sz) == FowState::Visible {
                obs.visible_scrap.iter().any(|s| s.id == sid)
            } else {
                true
            }
        });

        // 7. Track enemy-occupied contested civilian buildings (strictly FoW-fair).
        //    Round 11: NEVER flag empty civilian skyscrapers on UrbanDesert just because stray
        //    splash dropped HP below 92%! Only flag when garrisoned enemies are seen OR one of our
        //    units/buildings takes unexplained rifle/bazooka damage (>= 11 HP) nearby!
        for e in &obs.enemy_units {
            if e.is_garrisoned() {
                if let Some(civ) = obs.civilian_buildings.iter().find(|c| {
                    let rad = (c.footprint_x.max(c.footprint_z) as f32) * 0.5 + 3.5;
                    c.team != obs.team_id && dist_sq(e.x, e.z, c.x, c.z) < rad * rad
                }) {
                    self.contested_civ_buildings.insert(civ.id, obs.tick);
                }
            }
        }
        // Strictly FoW-fair hidden-garrison detection: if one of our own units loses >=11 HP
        // (catches a single 13-dmg rifle shot in 0.30s!) near a non-friendly civilian building
        // with no visible enemy explaining it, flag that civilian building as contested!
        for u in &obs.my_units {
            if let Some(&prev_hp) = self.prev_my_unit_hp.get(&u.id) {
                let dmg_taken = prev_hp - u.hp;
                if dmg_taken >= 11.0 {
                    let visible_explainer = obs.enemy_units.iter().any(|e| match e.kind {
                        UnitKind::Tank => dist_sq(u.x, u.z, e.x, e.z) < 54.5 * 54.5,
                        UnitKind::Helicopter => dist_sq(u.x, u.z, e.x, e.z) < 22.0 * 22.0,
                        UnitKind::Infantry => {
                            !e.is_garrisoned() && dist_sq(u.x, u.z, e.x, e.z) < 28.5 * 28.5
                        }
                        UnitKind::Engineer => false,
                    });
                    if !visible_explainer {
                        if let Some(civ) = obs
                            .civilian_buildings
                            .iter()
                            .filter(|c| {
                                let rad = (c.footprint_x.max(c.footprint_z) as f32) * 0.5;
                                let r = 28.5 + rad;
                                c.team != obs.team_id && dist_sq(u.x, u.z, c.x, c.z) < r * r
                            })
                            .min_by(|a, b| {
                                dist_sq(u.x, u.z, a.x, a.z)
                                    .total_cmp(&dist_sq(u.x, u.z, b.x, b.z))
                            })
                        {
                            self.contested_civ_buildings.insert(civ.id, obs.tick);
                        }
                    }
                }
            }
        }
        self.prev_my_unit_hp.clear();
        for u in &obs.my_units {
            self.prev_my_unit_hp.insert(u.id, u.hp);
        }
        // Track own buildings taking live weapon damage (catches incomplete Factory sniper raids!)
        for b in &obs.my_buildings {
            if let Some(&prev_hp) = self.prev_my_bldg_hp.get(&b.id) {
                if prev_hp - b.hp >= 8.0 {
                    self.bldg_under_fire_until.insert(b.id, obs.tick + 80);
                    let visible_explainer = obs.enemy_units.iter().any(|e| match e.kind {
                        UnitKind::Tank => dist_sq(b.x, b.z, e.x, e.z) < 56.0 * 56.0,
                        UnitKind::Helicopter => dist_sq(b.x, b.z, e.x, e.z) < 24.0 * 24.0,
                        UnitKind::Infantry => {
                            !e.is_garrisoned() && dist_sq(b.x, b.z, e.x, e.z) < 30.0 * 30.0
                        }
                        UnitKind::Engineer => false,
                    });
                    if !visible_explainer {
                        if let Some(civ) = obs
                            .civilian_buildings
                            .iter()
                            .filter(|c| {
                                let rad = (c.footprint_x.max(c.footprint_z) as f32) * 0.5;
                                let r = 30.0 + rad;
                                c.team != obs.team_id && dist_sq(b.x, b.z, c.x, c.z) < r * r
                            })
                            .min_by(|a, b0| {
                                dist_sq(b.x, b.z, a.x, a.z)
                                    .total_cmp(&dist_sq(b.x, b.z, b0.x, b0.z))
                            })
                        {
                            self.contested_civ_buildings.insert(civ.id, obs.tick);
                        }
                    }
                }
            }
        }
        self.prev_my_bldg_hp.clear();
        for b in &obs.my_buildings {
            self.prev_my_bldg_hp.insert(b.id, b.hp);
        }
        self.bldg_under_fire_until
            .retain(|id, until| my_bldg_ids.contains(id) && *until > obs.tick);
        self.contested_civ_buildings.retain(|&cid, seen_tick| {
            obs.tick.saturating_sub(*seen_tick) <= 500
                && obs
                    .civilian_buildings
                    .iter()
                    .any(|c| c.id == cid && c.team != obs.team_id)
        });

        // 8. Refresh EnemyIntel from current FoW observations.
        self.update_enemy_intel(obs);

        // 9. Advance committed exploration sector when cleared or timed out (scaled by map size
        //    so armies crossing 320x320 maps don't change destination mid-march every 21s!).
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
            let sector_timeout = if obs.map_width.max(obs.map_height) >= 300 {
                1400
            } else if obs.map_width.max(obs.map_height) >= 240 {
                950
            } else {
                680
            };
            let timed_out = obs.tick.saturating_sub(set_tick) > sector_timeout;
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
        let factory_count = obs
            .my_buildings
            .iter()
            .filter(|b| b.kind == BuildingKind::Factory && b.is_complete())
            .count();
        let alive_tanks_now = obs.my_units.iter().filter(|u| u.kind == UnitKind::Tank).count();
        let alive_inf_now = obs.my_units.iter().filter(|u| u.kind == UnitKind::Infantry).count();
        if has_helipad
            || self.intel.own_under_attack
            || self.intel.own_bldg_taking_heavy_dmg
            || (!self.intel.enemy_has_air && (factory_count < 2 || alive_tanks_now < 5 || alive_inf_now < 3))
        {
            self.saving_helipad_latch = false;
        } else if factory_count >= 1 {
            let large_map = obs.map_width.max(obs.map_height) >= 300;
            // Round 10: Latch Helipad immediately vs Enemy Air, otherwise only AFTER 2nd Factory!
            if (self.intel.enemy_has_air && alive_tanks_now >= 2 && obs.economy.credits >= 1000.0)
                || (factory_count >= 2
                    && large_map
                    && self.intel.owned_derricks >= 3
                    && alive_tanks_now >= 7
                    && alive_inf_now >= 4
                    && obs.economy.credits >= 1500.0)
                || (factory_count >= 2
                    && self.intel.owned_derricks >= 2
                    && alive_tanks_now >= 8
                    && alive_inf_now >= 4
                    && obs.economy.credits >= 1750.0)
            {
                self.saving_helipad_latch = true;
            }
        }

        // 10. Coordinated combined-arms wave release (never trickle 1-by-1!).
        self.update_wave_commitment(obs, &alive_ids, params);

        // 11. Scan FoW-visible battlefield for prime ArtilleryCall targets (strictly FowState::Visible,
        //     zero friendly fire within 18.5t) so macro planner & support controller coordinate cleanly.
        self.refresh_artillery_target(obs);
    }

    fn refresh_artillery_target(&mut self, obs: &BotObservation<'_>) {
        let has_factory = obs
            .my_buildings
            .iter()
            .any(|b| b.kind == BuildingKind::Factory && b.is_complete());
        if !has_factory || obs.economy.artillery_cooldown_sec > 2.0 {
            self.pending_artillery_target = None;
            self.artillery_reserve_start_tick = None;
            return;
        }

        // Candidate centers: visible enemy production buildings, contested civilian bunkers,
        // fortified enemy Infantry, and clustered enemy Tanks.
        let mut candidates: Vec<(f32, f32)> = Vec::new();
        for eb in &obs.enemy_buildings {
            if eb.kind.is_production() && obs.fow_at(eb.x, eb.z) == FowState::Visible {
                candidates.push((eb.x, eb.z));
            }
        }
        for c in &obs.civilian_buildings {
            if c.team != obs.team_id
                && self.contested_civ_buildings.contains_key(&c.id)
                && obs.fow_at(c.x, c.z) == FowState::Visible
            {
                candidates.push((c.x, c.z));
            }
        }
        for e in &obs.enemy_units {
            if matches!(e.kind, UnitKind::Infantry | UnitKind::Tank)
                && (e.is_fortified() || e.is_garrisoned() || !e.is_moving())
                && obs.fow_at(e.x, e.z) == FowState::Visible
                && !candidates
                    .iter()
                    .any(|&(cx, cz)| dist_sq(cx, cz, e.x, e.z) < 7.5 * 7.5)
            {
                candidates.push((e.x, e.z));
            }
        }

        let mut best: Option<(f32, f32, f32)> = None;
        for (cx, cz) in candidates {
            // Strict friendly-fire safety: ZERO friendly/ally units within 17.5t or buildings within 18.5t!
            let friendly_in_blast = obs
                .my_units
                .iter()
                .chain(obs.ally_units.iter())
                .any(|u| !u.is_docked() && dist_sq(u.x, u.z, cx, cz) < 17.5 * 17.5)
                || obs
                    .my_buildings
                    .iter()
                    .chain(obs.ally_buildings.iter())
                    .any(|b| dist_sq(b.x, b.z, cx, cz) < 18.5 * 18.5);
            if friendly_in_blast {
                continue;
            }

            let mut score = 0.0_f32;
            let mut fort_inf = 0usize;
            let mut static_tanks = 0usize;
            let mut prod_bldgs = 0usize;
            for eb in &obs.enemy_buildings {
                if eb.kind.is_production() && dist_sq(eb.x, eb.z, cx, cz) <= 14.5 * 14.5 {
                    let hp_bonus = if eb.hp < eb.max_hp * 0.45 { 1.15 } else { 1.0 };
                    score += match eb.kind {
                        BuildingKind::Factory => 360.0 * hp_bonus,
                        BuildingKind::Helipad => 310.0 * hp_bonus,
                        _ => 250.0 * hp_bonus,
                    };
                    prod_bldgs += 1;
                }
            }
            for c in &obs.civilian_buildings {
                if c.team != obs.team_id
                    && self.contested_civ_buildings.contains_key(&c.id)
                    && dist_sq(c.x, c.z, cx, cz) <= 13.5 * 13.5
                {
                    score += 240.0;
                }
            }
            for e in &obs.enemy_units {
                let d2 = dist_sq(e.x, e.z, cx, cz);
                if d2 > 14.0 * 14.0 {
                    continue;
                }
                match e.kind {
                    UnitKind::Infantry => {
                        if e.is_fortified() || e.is_garrisoned() {
                            score += 185.0;
                            fort_inf += 1;
                        } else if !e.is_moving() {
                            score += 105.0;
                        } else {
                            score += 55.0;
                        }
                    }
                    UnitKind::Tank => {
                        if !e.is_moving() || is_pos_in_smoke(&obs.smoke_clouds, e.x, e.z) {
                            score += 240.0;
                            static_tanks += 1;
                        } else {
                            score += 110.0;
                        }
                    }
                    UnitKind::Engineer => {
                        score += if e.is_working() { 150.0 } else { 85.0 };
                    }
                    UnitKind::Helicopter => {}
                }
            }

            // Bonus for multi-building or fortified-wall clusters (stationary targets where
            // 15s warning flare STILL delivers massive guaranteed value!)
            if prod_bldgs >= 2 {
                score += 180.0;
            }
            if fort_inf >= 4 {
                score += 140.0;
            }
            if static_tanks >= 3 {
                score += 120.0;
            }

            // Require genuinely high stationary value (lower threshold when we already float $1,000!)
            let min_score = if obs.economy.credits >= 980.0 { 460.0 } else { 540.0 };
            if score >= min_score && best.is_none_or(|b| score > b.2) {
                best = Some((cx, cz, score));
            }
        }

        self.pending_artillery_target = best;
        let alive_tanks = obs
            .my_units
            .iter()
            .filter(|u| u.kind == UnitKind::Tank && !u.is_docked())
            .count();
        let team_alive_tanks = alive_tanks
            + obs
                .ally_units
                .iter()
                .filter(|u| u.kind == UnitKind::Tank && !u.is_docked())
                .count();
        let alive_inf = obs
            .my_units
            .iter()
            .filter(|u| u.kind == UnitKind::Infantry)
            .count();
        let enough_tanks_arty = alive_inf >= 5
            && ((alive_tanks >= 7 && !self.is_2v2())
                || (self.is_2v2() && alive_tanks >= 5 && team_alive_tanks >= 12));
        if let Some((_, _, sc)) = best {
            // Round 11: NEVER freeze Factory/Barracks mid-fight saving $1,000 for Artillery!
            // Only top off the last $120 (`credits >= 880`) when we already hold a dominant Tank
            // & Infantry core (`>= 7` Tanks 1v1 / `>= 12` team Tanks 2v2)!
            let near_ready = obs.economy.credits >= 880.0 && enough_tanks_arty && sc >= 540.0;
            if near_ready
                && !self.intel.own_under_attack
                && obs.economy.artillery_cooldown_sec <= 0.0
            {
                let start = *self.artillery_reserve_start_tick.get_or_insert(obs.tick);
                if obs.tick.saturating_sub(start) > 240 {
                    self.artillery_reserve_start_tick = None;
                }
            } else {
                self.artillery_reserve_start_tick = None;
            }
        } else {
            self.artillery_reserve_start_tick = None;
        }
    }

    fn update_enemy_intel(&mut self, obs: &BotObservation<'_>) {
        let mut vis_inf = 0usize;
        let mut inf_near = 0usize;
        let mut inf_on_our_half = 0usize;
        let mut tanks_near = 0usize;
        let mut air_near = 0usize;
        let mut ally_threat = false;
        let (hx, hz) = self.home(obs);
        let (ox, oz) = self.mirrored_enemy_corner(obs);

        for e in &obs.enemy_units {
            match e.kind {
                UnitKind::Infantry => {
                    vis_inf += 1;
                    self.recent_enemy_inf_seen.insert(e.id, obs.tick);
                    let dh = dist_sq(hx, hz, e.x, e.z).sqrt();
                    let do_ = dist_sq(ox, oz, e.x, e.z).sqrt();
                    if dh + 8.0 < do_ {
                        inf_on_our_half += 1;
                    }
                }
                UnitKind::Tank => self.intel.enemy_has_armor = true,
                UnitKind::Helicopter => self.intel.enemy_has_air = true,
                UnitKind::Engineer => {
                    self.recent_enemy_eng_seen.insert(e.id, obs.tick);
                }
            }
            let near_own = obs.my_buildings.iter().any(|b| {
                let r = if e.kind == UnitKind::Tank {
                    58.0
                } else if e.kind.is_air() {
                    54.0
                } else {
                    48.0
                };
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

        // Rolling 25-second unique enemy Infantry & Engineer counts:
        // Stage 1 (`enemy_inf_rush`): real rush signature (>=8 Inf, or >=7 Inf with <=1 Eng,
        //   or >=10 Inf, or >=4 crossing midfield/near base) — ZERO false alarms vs champion_v3 (3E/5-7I)!
        // Stage 2 (`enemy_rush_advancing`): Infantry actually crossing onto our half (>=4) or
        //   threatening our base (>=3) — defeats opus_med's Rush-Fake Trap without freezing Derricks!
        self.recent_enemy_inf_seen
            .retain(|_, seen_tick| obs.tick.saturating_sub(*seen_tick) <= 500);
        self.recent_enemy_eng_seen
            .retain(|_, seen_tick| obs.tick.saturating_sub(*seen_tick) <= 500);
        let recent_inf = self.recent_enemy_inf_seen.len().max(vis_inf);
        let recent_eng = self.recent_enemy_eng_seen.len();
        if recent_inf > self.intel.enemy_inf_peak {
            self.intel.enemy_inf_peak = recent_inf;
        }
        let has_factory_intel = obs
            .my_buildings
            .iter()
            .any(|b| b.kind == BuildingKind::Factory && b.is_complete());
        // Round 9/11: Scale early rush thresholds by team size & map size so 2v2 normal macro
        // or 4 scouts crossing a small 192x192 map NEVER false-trigger an Infantry-rush panic!
        let ts = self.team_size().max(1);
        let small_map_intel = obs.map_width.min(obs.map_height) <= 210;
        let half_thresh = if small_map_intel { 5 * ts } else { 4 * ts };
        self.intel.enemy_rush_advancing = !has_factory_intel
            && !self.intel.enemy_has_armor
            && obs.tick < 4800
            && (inf_on_our_half >= half_thresh || inf_near >= 3 * ts);
        if !self.intel.enemy_has_armor
            && obs.tick < 4800
            && ((obs.tick < 2400 && recent_inf >= 5 * ts && recent_eng <= ts)
                || (obs.tick < 2400 && recent_inf >= 8 * ts)
                || recent_inf >= 9 * ts
                || inf_near >= 4 * ts
                || inf_on_our_half >= half_thresh)
        {
            self.intel.enemy_inf_rush = true;
        }
        // Track rush repel/stabilization so we NEVER deadlock Factory after surviving an early rush
        // (or when opus_med aborts its rush-fake after seeing our 8-9 fortified wall!).
        if self.intel.enemy_inf_rush {
            let my_inf_alive = obs
                .my_units
                .iter()
                .filter(|u| u.kind == UnitKind::Infantry)
                .count();
            let small_map = obs.map_width.min(obs.map_height) <= 210;
            let peak_per_player = self.intel.enemy_inf_peak.div_ceil(ts);
            let inf_near_per_player = inf_near.div_ceil(ts);
            let stage1_wall = if peak_per_player >= 10 {
                ((peak_per_player * 2 / 3) + 2).clamp(10, 13)
            } else if self.is_2v2() {
                7
            } else if small_map {
                9
            } else {
                8
            };
            let barracks_healthy = obs
                .my_buildings
                .iter()
                .any(|b| b.kind == BuildingKind::Barracks && b.is_complete() && b.hp > b.max_hp * 0.55);
            if self.intel.enemy_has_armor {
                self.intel.rush_repelled = true;
            } else if self.intel.enemy_rush_advancing
                && (my_inf_alive < if self.is_2v2() { 9 } else { 12 } || inf_near_per_player >= 10)
                && obs.tick < 4400
            {
                self.intel.rush_repelled = false;
            } else if (!self.intel.enemy_rush_advancing
                && inf_near == 0
                && my_inf_alive >= stage1_wall)
                || (my_inf_alive >= if self.is_2v2() { 10 } else { 13 }
                    && inf_near_per_player < 9
                    && barracks_healthy
                    && obs.economy.credits >= 1400.0)
                || (obs.tick >= 3800 && inf_near_per_player < 6 && my_inf_alive >= 8 && barracks_healthy)
                || (obs.tick >= 3400 && inf_near == 0 && my_inf_alive >= 8)
            {
                self.intel.rush_repelled = true;
            }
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

        self.intel.has_unowned_derrick = obs.oil_derricks.iter().any(|d| d.team != obs.team_id);
        self.intel.owned_derricks = obs
            .oil_derricks
            .iter()
            .filter(|d| d.team == obs.team_id)
            .count();
        let (hx, hz) = self.home(obs);
        self.intel.enemy_capturing_derrick = obs
            .oil_derricks
            .iter()
            .filter(|d| {
                d.is_capturing()
                    && d.garrison_count != obs.team_id
                    && d.garrison_count != NEUTRAL_ID
            })
            .min_by(|a, b| dist_sq(hx, hz, a.x, a.z).total_cmp(&dist_sq(hx, hz, b.x, b.z)))
            .map(|d| (d.x, d.z));
    }

    fn update_wave_commitment(
        &mut self,
        obs: &BotObservation<'_>,
        alive_ids: &BTreeSet<u32>,
        params: &Params,
    ) {
        self.committed_attackers.retain(|id| alive_ids.contains(id));
        let (hx, hz) = self.home(obs);

        // 1. Lanchester Wave Abort & Survivor Recall:
        //    If our forward wave is locally outgunned (or collapsed to a lone Tank far from home),
        //    pull survivors back to staging to merge with fresh reinforcements instead of wiping
        //    and donating 400-600 cr of Tank scrap!
        if !self.committed_attackers.is_empty() {
            let mut atk_x = 0.0_f32;
            let mut atk_z = 0.0_f32;
            let mut atk_n = 0usize;
            let mut atk_tanks = 0usize;
            let mut atk_helis = 0usize;
            for u in &obs.my_units {
                if !self.committed_attackers.contains(&u.id) || u.is_garrisoned() || u.is_docked() {
                    continue;
                }
                match u.kind {
                    UnitKind::Tank => {
                        atk_x += u.x;
                        atk_z += u.z;
                        atk_n += 1;
                        atk_tanks += 1;
                    }
                    UnitKind::Helicopter if u.rocket_count > 0 => {
                        atk_x += u.x;
                        atk_z += u.z;
                        atk_n += 1;
                        atk_helis += 1;
                    }
                    UnitKind::Infantry => {
                        atk_x += u.x;
                        atk_z += u.z;
                        atk_n += 1;
                    }
                    _ => {}
                }
            }
            if atk_n > 0 {
                let cx = atk_x / atk_n as f32;
                let cz = atk_z / atk_n as f32;
                let forward_dist_sq = dist_sq(hx, hz, cx, cz);
                if forward_dist_sq > 50.0 * 50.0 {
                    let finishing_enemy_bldg = obs.enemy_buildings.iter().any(|b| {
                        b.kind.is_production()
                            && b.hp < b.max_hp * 0.45
                            && dist_sq(b.x, b.z, cx, cz) < 34.0 * 34.0
                    });
                    if !finishing_enemy_bldg {
                        let mut my_pwr = 0.0_f32;
                        for u in &obs.my_units {
                            if u.is_garrisoned() || u.is_docked() || dist_sq(u.x, u.z, cx, cz) > 52.0 * 52.0 {
                                continue;
                            }
                            let hpf = (u.hp / u.max_hp.max(1.0)).clamp(0.25, 1.0);
                            my_pwr += match u.kind {
                                UnitKind::Tank => 4.5 * hpf,
                                UnitKind::Helicopter if u.rocket_count > 0 => 4.2 * hpf,
                                UnitKind::Infantry => 1.0 * hpf,
                                _ => 0.0,
                            };
                        }
                        // Count teammate forces within 74t so 2v2 dual-lane advances don't
                        // falsely abort when Lead arrives 2-3s before Wing!
                        for u in &obs.ally_units {
                            if u.is_garrisoned() || u.is_docked() || dist_sq(u.x, u.z, cx, cz) > 74.0 * 74.0 {
                                continue;
                            }
                            let hpf = (u.hp / u.max_hp.max(1.0)).clamp(0.25, 1.0);
                            my_pwr += match u.kind {
                                UnitKind::Tank => 4.5 * hpf,
                                UnitKind::Helicopter if u.rocket_count > 0 => 4.2 * hpf,
                                UnitKind::Infantry => 1.0 * hpf,
                                _ => 0.0,
                            };
                        }
                        let mut en_pwr = 0.0_f32;
                        let mut en_heavy = 0usize;
                        for e in &obs.enemy_units {
                            if dist_sq(e.x, e.z, cx, cz) > 54.0 * 54.0 {
                                continue;
                            }
                            let hpf = (e.hp / e.max_hp.max(1.0)).clamp(0.25, 1.0);
                            let w = match e.kind {
                                UnitKind::Tank => {
                                    en_heavy += 1;
                                    4.5 * hpf
                                }
                                UnitKind::Helicopter => {
                                    en_heavy += 1;
                                    3.8 * hpf
                                }
                                UnitKind::Infantry => {
                                    (if e.is_fortified() || e.is_garrisoned() { 1.1 } else { 0.8 })
                                        * hpf
                                }
                                UnitKind::Engineer => 0.0,
                            };
                            en_pwr += w;
                        }
                        // Round 6: Tanks outrange Infantry 54t vs 28t! NEVER abort a multi-Tank
                        // siege wave just because enemy Infantry are guarding a base with 0 Tanks!
                        let enemy_has_heavy_counter = en_heavy > 0;
                        let in_enemy_base = obs.enemy_buildings.iter().any(|b| {
                            b.kind.is_production() && dist_sq(b.x, b.z, cx, cz) < 58.0 * 58.0
                        });
                        if in_enemy_base && enemy_has_heavy_counter {
                            en_pwr += 1.8;
                        }
                        let wave_retreat_ratio = params.wave_retreat_ratio;
                        let thresh = if in_enemy_base {
                            (wave_retreat_ratio - 0.10).max(0.75)
                        } else {
                            wave_retreat_ratio
                        };
                        let lone_tank_exposed = atk_tanks == 1
                            && atk_helis == 0
                            && atk_n <= 2
                            && en_heavy >= 2
                            && forward_dist_sq > 58.0 * 58.0;
                        if (enemy_has_heavy_counter && en_pwr > my_pwr * thresh) || lone_tank_exposed {
                            self.committed_attackers.clear();
                            self.regroup_until_tick = obs.tick + params.regroup_ticks;
                            self.wave_state_tick = obs.tick;
                            return;
                        }
                    }
                }
            }
        }

        let mut reserve_ids: Vec<u32> = Vec::new();
        let mut reserve_power = 0usize;
        let mut reserve_tanks = 0usize;
        let mut reserve_helis = 0usize;
        let mut reserve_inf = 0usize;

        for u in &obs.my_units {
            if self.committed_attackers.contains(&u.id)
                || u.is_garrisoned()
                || u.is_docked()
                || self.docking_units.contains(&u.id)
                || self.scout_unit_id == Some(u.id)
                || self.scout_unit_id_2 == Some(u.id)
                || self.perimeter_obs_1 == Some(u.id)
                || self.perimeter_obs_2 == Some(u.id)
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
        let in_regroup_cd = obs.tick < self.regroup_until_tick;

        let release_for_ally_defense = (self.intel.ally_under_attack || self.ally_defend_ping.is_some())
            && !self.intel.own_under_attack
            && (reserve_tanks >= 2 || reserve_power >= 5);

        // Round 9 2v2 Sync: if our teammate launched a push (Attack ping or >=3 forward Tanks),
        // release our hammer immediately with 2+ Tanks (or 1 Tank + 4 Inf) to double-team 2v1!
        let ally_pushing_forward = self.is_2v2()
            && (self.ally_attack_ping.is_some()
                || obs
                    .ally_units
                    .iter()
                    .filter(|u| {
                        u.kind == UnitKind::Tank
                            && !u.is_docked()
                            && dist_sq(u.x, u.z, hx, hz) > 55.0 * 55.0
                    })
                    .count()
                    >= 4);

        let release_wave = if !has_t2 {
            // Reset wave timer pre-T2 so `waited_long` NEVER fires the exact tick Factory completes
            // and suicides our defensive Infantry wall with 0 Tanks!
            self.wave_state_tick = obs.tick;
            release_for_ally_defense || (near_cap && reserve_power >= 5)
        } else if in_regroup_cd && !release_for_ally_defense && !near_cap {
            false
        } else {
            let base_safe_to_push =
                self.intel.enemy_tanks_near_base == 0 && self.intel.enemy_inf_near_base < 4;
            let enemy_air_only = self.intel.enemy_has_air && !self.intel.enemy_has_armor;
            let large_map = obs.map_width.max(obs.map_height) >= 300;
            // Round 11: ALWAYS mass a real Lanchester hammer (5-6 Tanks in 1v1, 5-6 each in 2v2)
            // instead of launching 3 Tanks blind at t=240s into the enemy's 5-Tank base defense!
            let min_wave_tanks = if large_map {
                params.strike_min_tanks + 1
            } else {
                params.strike_min_tanks
            };
            let sync_2v2_push = ally_pushing_forward
                && (reserve_tanks >= 3 || (reserve_tanks >= 2 && reserve_inf >= 4) || reserve_helis >= 2);
            let first_wave_ready = if enemy_air_only {
                (reserve_inf >= 7 && reserve_tanks >= 1)
                    || (reserve_inf >= 6 && reserve_tanks >= 2)
                    || reserve_inf >= 10
                    || (reserve_helis >= 2 && reserve_inf >= 4)
            } else {
                sync_2v2_push
                    || (reserve_tanks >= min_wave_tanks && (reserve_inf >= 3 || reserve_helis >= 1))
                    || reserve_tanks >= (min_wave_tanks + 1)
                    || (self.intel.enemy_inf_rush
                        && !self.intel.enemy_has_armor
                        && obs.tick < 6000
                        && reserve_tanks >= 3
                        && reserve_inf >= 8)
            };
            release_for_ally_defense
                || (base_safe_to_push && first_wave_ready)
                || (base_safe_to_push && reserve_power >= 20 && (reserve_tanks >= min_wave_tanks || reserve_helis >= 2))
                || (base_safe_to_push
                    && ((committed_tanks_alive >= 5
                        && (reserve_tanks >= 1 || reserve_inf >= 2 || reserve_helis >= 1))
                        || (committed_tanks_alive >= 4 && reserve_tanks >= 2)))
                || (near_cap && reserve_power >= 4)
                || (base_safe_to_push && waited_long && (reserve_tanks >= min_wave_tanks || reserve_helis >= 2))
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
                PlayerCommand::CollectScrap {
                    engineer_ids, x, z, ..
                } => {
                    for &id in engineer_ids {
                        self.last_order_tick.insert(id, tick);
                        self.last_move_target.insert(id, (*x, *z));
                    }
                }
                PlayerCommand::RepairOrAssist { engineer_ids, .. }
                | PlayerCommand::RepairUnit { engineer_ids, .. }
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
                PlayerCommand::RepairAtBuilding { unit_ids, .. } => {
                    for &id in unit_ids {
                        self.docking_units.insert(id);
                        self.committed_attackers.remove(&id);
                        self.last_order_tick.insert(id, tick);
                        self.last_attack_target.remove(&id);
                    }
                }
                PlayerCommand::EjectDocked { .. } => {
                    // Any ejected unit will be cleanly released from docking_units next refresh
                }
                PlayerCommand::ArtilleryCall { .. } => {
                    self.last_artillery_tick = tick;
                    self.artillery_reserve_start_tick = None;
                    self.pending_artillery_target = None;
                }
                PlayerCommand::SmokeCall { .. } => {
                    self.last_smoke_tick = tick;
                }
                PlayerCommand::MapPing { .. } => {
                    self.last_ping_tick = tick;
                }
                PlayerCommand::HoldFire { unit_ids, .. } => {
                    for &id in unit_ids {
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
                        self.last_attack_target.remove(&id);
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
                        self.last_attack_target.remove(&id);
                    }
                }
                PlayerCommand::AttackEntity {
                    unit_ids,
                    target_id,
                    ..
                } => {
                    for &id in unit_ids {
                        self.last_order_tick.insert(id, tick);
                        self.last_attack_target.insert(id, *target_id);
                    }
                }
                PlayerCommand::Fortify { unit_ids, .. }
                | PlayerCommand::Garrison { unit_ids, .. }
                | PlayerCommand::Stop { unit_ids, .. } => {
                    for &id in unit_ids {
                        self.last_order_tick.insert(id, tick);
                        self.last_attack_target.remove(&id);
                    }
                }
                _ => {}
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

    #[inline]
    pub fn team_size(&self) -> usize {
        1 + self.seen_ally_players.len()
    }

    #[inline]
    pub fn is_2v2(&self) -> bool {
        self.seen_ally_players.len() == 1
    }

    #[inline]
    pub fn is_large_team(&self) -> bool {
        self.seen_ally_players.len() >= 2
    }

    /// True if we are the lower `player_id` in a 2v2 duo (deterministic lead/wing role split).
    #[inline]
    pub fn is_lead_2v2_slot(&self, obs: &BotObservation<'_>) -> bool {
        self.seen_ally_players
            .iter()
            .next()
            .is_none_or(|&aid| obs.player_id < aid)
    }

    pub fn home(&self, obs: &BotObservation<'_>) -> (f32, f32) {
        self.home_pos
            .unwrap_or((obs.map_width as f32 * 0.5, obs.map_height as f32 * 0.5))
    }

    /// Forward staging point between home base and map center (or enemy direction).
    /// In 2v2, offsets lead vs wing laterally (`±9.5t`) so both friendly armies form a wide front
    /// with minimal friendly-fire / bridge jamming!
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
        let fx = dx / d;
        let fz = dz / d;
        let lat = if self.is_2v2() {
            if self.is_lead_2v2_slot(obs) { 9.5 } else { -9.5 }
        } else {
            0.0
        };
        let sx = (hx + fx * staging_dist - fz * lat).clamp(8.0, obs.map_width as f32 - 8.0);
        let sz = (hz + fz * staging_dist + fx * lat).clamp(8.0, obs.map_height as f32 - 8.0);
        obs.find_nearest_fair_passable(UnitKind::Tank, sx, sz, 10)
    }

    /// Static-terrain-guided 6-point scout sweep of OUR HALF of the map so EVERY natural Oil
    /// Derrick (2-5 on our half across AlpineVillage, UrbanDesert, Farmland!) is discovered fast.
    /// `flip_flank` mirrors the sweep order so a 2nd scout sweeps the opposite flank simultaneously!
    pub fn natural_scout_waypoints(&self, obs: &BotObservation<'_>, flip_flank: bool) -> [(f32, f32); 6] {
        let (hx, hz) = self.home(obs);
        let (ox, oz) = self.mirrored_enemy_corner(obs);
        let cx = obs.map_width as f32 * 0.5;
        let cz = obs.map_height as f32 * 0.5;
        let w = obs.map_width as i32;
        let h = obs.map_height as i32;
        let map_min = obs.map_width.min(obs.map_height) as f32;

        // 1. Find highest walkable hilltop on our half of the map
        let max_hill_r = (map_min * 0.44).max(80.0);
        let max_hill_r2 = max_hill_r * max_hill_r;
        let mut best_hill: Option<(f32, f32, f32)> = None;
        for iz in (12..h - 12).step_by(4) {
            for ix in (12..w - 12).step_by(4) {
                let fx = ix as f32 + 0.5;
                let fz = iz as f32 + 0.5;
                let dh2 = dist_sq(hx, hz, fx, fz);
                if dh2 < 30.0 * 30.0 || dh2 > max_hill_r2 {
                    continue;
                }
                let do2 = dist_sq(ox, oz, fx, fz);
                if dh2 > do2 * 0.90 {
                    continue;
                }
                if !obs.terrain.is_terrain_passable(UnitKind::Engineer, fx, fz) {
                    continue;
                }
                let elev = obs.terrain.sample_height(fx, fz);
                let score = elev * 14.0 - dh2.sqrt() * 0.06;
                if best_hill.is_none_or(|b| score > b.0) {
                    best_hill = Some((score, fx, fz));
                }
            }
        }
        let wp1 = best_hill
            .map(|(_, x, z)| (x, z))
            .unwrap_or_else(|| {
                let rx = (hx * 0.55 + cx * 0.45).clamp(12.0, obs.map_width as f32 - 12.0);
                let rz = (hz * 0.55 + cz * 0.45).clamp(12.0, obs.map_height as f32 - 12.0);
                obs.find_nearest_fair_passable(UnitKind::Infantry, rx, rz, 8)
            });

        let to_cx = cx - hx;
        let to_cz = cz - hz;
        let to_len = (to_cx * to_cx + to_cz * to_cz).sqrt().max(1.0);
        let fwd_x = to_cx / to_len;
        let fwd_z = to_cz / to_len;
        let perp_x = -fwd_z;
        let perp_z = fwd_x;
        let wp1_dot = (wp1.0 - cx) * perp_x + (wp1.1 - cz) * perp_z;
        let base_s1 = if wp1_dot >= 0.0 { -1.0 } else { 1.0 };
        let mut s1 = if self.is_2v2() && !self.is_lead_2v2_slot(obs) {
            -base_s1
        } else {
            base_s1
        };
        if flip_flank {
            s1 = -s1;
        }

        // Round 11 Full-Half Sweep (covers near flank, wide map-edge pockets like UrbanDesert's
        // edge Derricks, outer flank, and center-half hilltop!):
        let mk_wp = |bx: f32, bz: f32| {
            let rx = bx.clamp(14.0, obs.map_width as f32 - 14.0);
            let rz = bz.clamp(14.0, obs.map_height as f32 - 14.0);
            obs.find_nearest_fair_passable(UnitKind::Infantry, rx, rz, 10)
        };
        let near_fwd = (map_min * 0.25).clamp(34.0, 84.0);
        let near_lat = (map_min * 0.175).clamp(24.0, 58.0);
        let near_a = mk_wp(
            hx + fwd_x * near_fwd + perp_x * s1 * near_lat,
            hz + fwd_z * near_fwd + perp_z * s1 * near_lat,
        );
        let near_b = mk_wp(
            hx + fwd_x * near_fwd - perp_x * s1 * near_lat,
            hz + fwd_z * near_fwd - perp_z * s1 * near_lat,
        );
        let edge_fwd = (map_min * 0.16).clamp(22.0, 56.0);
        let edge_lat = (map_min * 0.34).clamp(46.0, 108.0);
        let edge_a = mk_wp(
            hx + fwd_x * edge_fwd + perp_x * s1 * edge_lat,
            hz + fwd_z * edge_fwd + perp_z * s1 * edge_lat,
        );
        let flank_back = (map_min * 0.08).clamp(14.0, 30.0);
        let flank_lat = (map_min * 0.36).clamp(52.0, 114.0);
        let outer_a = mk_wp(
            cx - fwd_x * flank_back + perp_x * s1 * flank_lat,
            cz - fwd_z * flank_back + perp_z * s1 * flank_lat,
        );
        let outer_b = mk_wp(
            cx - fwd_x * flank_back - perp_x * s1 * flank_lat,
            cz - fwd_z * flank_back - perp_z * s1 * flank_lat,
        );

        // Sweep near flank first (catches inner Derricks immediately), then outer edge & flanks!
        [near_a, edge_a, outer_a, wp1, near_b, outer_b]
    }

    /// Safe perimeter observation post ~26 tiles short of the mirrored opposite corner
    /// (inside 48t of enemy base, outside Barracks rifles) with optional lateral offset.
    /// Round 7: Prefers a Forest tile within 11 tiles of the watch point so a Hold-Fire observer
    /// gains `3.2t` stealth detection while maintaining `27.0t` radar vision over the enemy base!
    pub fn perimeter_watch_point(&self, obs: &BotObservation<'_>, lateral_offset: f32) -> (f32, f32) {
        let (hx, hz) = self.home(obs);
        let (ox, oz) = self.mirrored_enemy_corner(obs);
        let dx = ox - hx;
        let dz = oz - hz;
        let len = (dx * dx + dz * dz).sqrt().max(1.0);
        let fx = dx / len;
        let fz = dz / len;
        let px = -fz;
        let pz = fx;
        let dist = (len - 29.0).max(20.0);
        let rx = (hx + fx * dist + px * lateral_offset).clamp(12.0, obs.map_width as f32 - 12.0);
        let rz = (hz + fz * dist + pz * lateral_offset).clamp(12.0, obs.map_height as f32 - 12.0);

        // Scan nearby static Forest (preferred) or Crops (Farmland cover!) tiles
        let bx = rx.floor() as i32;
        let bz = rz.floor() as i32;
        let w = obs.map_width as i32;
        let h = obs.map_height as i32;
        let mut best_cover: Option<(f32, f32, f32)> = None;
        for iz in (bz - 10).max(6)..=(bz + 10).min(h - 6) {
            for ix in (bx - 10).max(6)..=(bx + 10).min(w - 6) {
                let cell = obs.terrain.cell_at(ix as u32, iz as u32);
                let cover_pen = match cell {
                    TerrainCell::Forest => 0.0,
                    TerrainCell::Crops => 6.0,
                    _ => continue,
                };
                let cx = ix as f32 + 0.5;
                let cz = iz as f32 + 0.5;
                let d_opp = dist_sq(cx, cz, ox, oz).sqrt();
                if !(22.0..=38.0).contains(&d_opp) {
                    continue;
                }
                let d_ref = dist_sq(cx, cz, rx, rz).sqrt();
                let score = d_ref + (d_opp - 29.0).abs() * 0.45 + cover_pen;
                if best_cover.is_none_or(|b| score < b.0) {
                    best_cover = Some((score, cx, cz));
                }
            }
        }
        if let Some((_, fx0, fz0)) = best_cover {
            return (fx0, fz0);
        }
        obs.find_nearest_fair_passable(UnitKind::Infantry, rx, rz, 10)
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
            let cell = obs.terrain.cell_at(ix as u32, iz as u32);
            let cover_pen = match cell {
                TerrainCell::Forest => 0.0,
                TerrainCell::Crops => 8.0,
                _ => continue,
            };
            let fx = ix as f32 + 0.5;
            let fz = iz as f32 + 0.5;
            let d = d2.sqrt();
            // Prefer cover tiles on the forward arc facing map center (dot > 0.10)
            let dot = ((fx - hx) * dir_x + (fz - hz) * dir_z) / d;
            if dot < 0.10 {
                continue;
            }
            // Prefer ideal ~18-tile distance from home and well aligned toward center (Forest > Crops)
            let score = (d - 18.0).abs() - dot * 10.0 + cover_pen;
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
