//! Optional, strictly FoW-fair shared utility helpers for `rts-ai` competitors.
//!
//! Competitors are free to use any subset of these utilities (or roll their own) so
//! they can spend their LOC budget on distinct strategy, macro, and micro rather than
//! duplicating APM admission, shadow-queue accounting, and fair build-site validation.
//!
//! Every helper here strictly obeys Fog of War (never reads `terrain.building_occ` or
//! `terrain.fow`) and respects the 120 APM / <= 6 burst-per-second cap.

use std::collections::HashMap;

use rts_sim::types::{BuildingKind, PlayerCommand, TerrainCell, UnitKind};

use crate::apm::{ApmLimiter, CommandPriority};
use crate::observe::{BotObservation, ObservedBuilding};

/// Squared Euclidean distance between two 2D world points.
#[inline]
pub fn dist_sq(x0: f32, z0: f32, x1: f32, z1: f32) -> f32 {
    let dx = x1 - x0;
    let dz = z1 - z0;
    dx * dx + dz * dz
}

/// Euclidean distance between two 2D world points.
#[inline]
pub fn dist(x0: f32, z0: f32, x1: f32, z1: f32) -> f32 {
    dist_sq(x0, z0, x1, z1).sqrt()
}

/// Clamps world coordinates safely inside the playable map interior (`margin` tiles from edges).
#[inline]
pub fn clamp_to_map(obs: &BotObservation<'_>, x: f32, z: f32, margin: f32) -> (f32, f32) {
    let max_x = (obs.map_width as f32 - margin).max(margin);
    let max_z = (obs.map_height as f32 - margin).max(margin);
    (x.clamp(margin, max_x), z.clamp(margin, max_z))
}

/// Estimates the mirrored opponent home position across the map center (exact on symmetric 1v1 maps).
#[inline]
pub fn mirrored_enemy_home(obs: &BotObservation<'_>, home_x: f32, home_z: f32) -> (f32, f32) {
    let ex = (obs.map_width as f32 - home_x).clamp(8.0, obs.map_width as f32 - 8.0);
    let ez = (obs.map_height as f32 - home_z).clamp(8.0, obs.map_height as f32 - 8.0);
    (ex, ez)
}

/// Moves `distance` tiles from `(from_x, from_z)` toward `(to_x, to_z)`, clamped to map interior.
#[inline]
pub fn point_toward(
    obs: &BotObservation<'_>,
    from_x: f32,
    from_z: f32,
    to_x: f32,
    to_z: f32,
    distance: f32,
) -> (f32, f32) {
    let dx = to_x - from_x;
    let dz = to_z - from_z;
    let len = (dx * dx + dz * dz).sqrt();
    if len < 1e-4 {
        return clamp_to_map(obs, from_x, from_z, 4.0);
    }
    clamp_to_map(
        obs,
        from_x + (dx / len) * distance,
        from_z + (dz / len) * distance,
        4.0,
    )
}

/// Strictly FoW-fair build site validator.
///
/// Checks only static terrain cells (`Open | Road`), map edge margins (`>= 5` tiles),
/// and clearance against currently observed buildings (own, ally, enemy, civilian, and
/// oil derricks) — NEVER reading `terrain.building_occ`.
pub fn fair_is_valid_build_site(
    obs: &BotObservation<'_>,
    kind: BuildingKind,
    cx: f32,
    cz: f32,
    extra_clearance: f32,
) -> bool {
    let (fx, fz) = kind.footprint();
    let half_x = (fx as i32) / 2;
    let half_z = (fz as i32) / 2;
    let bx = cx.floor() as i32;
    let bz = cz.floor() as i32;
    let w = obs.map_width as i32;
    let h = obs.map_height as i32;

    let span_x = (fx as i32 - half_x - 1).max(half_x);
    let span_z = (fz as i32 - half_z - 1).max(half_z);
    for dz in -half_z..=span_z {
        let iz = bz + dz;
        if iz < 5 || iz >= h - 5 {
            return false;
        }
        for dx in -half_x..=span_x {
            let ix = bx + dx;
            if ix < 5 || ix >= w - 5 {
                return false;
            }
            let cell = obs.terrain.cell_at(ix as u32, iz as u32);
            if !matches!(cell, TerrainCell::Open | TerrainCell::Road) {
                return false;
            }
        }
    }

    let my_rad = (fx.max(fz) as f32) * 0.5;
    let clear = |list: &[ObservedBuilding]| -> bool {
        for b in list {
            let b_rad = (b.footprint_x.max(b.footprint_z) as f32) * 0.5;
            let min_dist = my_rad + b_rad + extra_clearance;
            if dist_sq(b.x, b.z, cx, cz) < min_dist * min_dist {
                return false;
            }
        }
        true
    };

    clear(&obs.my_buildings)
        && clear(&obs.ally_buildings)
        && clear(&obs.enemy_buildings)
        && clear(&obs.civilian_buildings)
        && clear(&obs.oil_derricks)
}

/// Deterministic spiral search for a strictly FoW-fair build site near `(anchor_x, anchor_z)`.
///
/// `preferred_angle` biases the search direction (e.g. away from center for T2 tech buildings
/// or toward the frontline for forward Barracks). `attempt_offset` rotates the search on retry.
pub fn fair_find_build_site(
    obs: &BotObservation<'_>,
    kind: BuildingKind,
    anchor_x: f32,
    anchor_z: f32,
    preferred_angle: f32,
    attempt_offset: u32,
    extra_clearance: f32,
) -> Option<(f32, f32)> {
    let base_angle = preferred_angle + (attempt_offset as f32) * 0.78;
    for ring in 1..=14 {
        let radius = (ring as f32) * 3.3;
        let samples = (8 + ring * 2).min(24);
        for s in 0..samples {
            let ang = base_angle + (s as f32) * (std::f32::consts::TAU / (samples as f32));
            let cx = (anchor_x + ang.cos() * radius).floor() + 0.5;
            let cz = (anchor_z + ang.sin() * radius).floor() + 0.5;
            if fair_is_valid_build_site(obs, kind, cx, cz, extra_clearance) {
                return Some((cx, cz));
            }
        }
    }
    None
}

/// Scans static terrain elevation around `(center_x, center_z)` within `radius` tiles
/// and returns up to `max_points` well-separated passable high-ground vantage coordinates
/// (sorted highest elevation first).
///
/// Useful for staging Infantry/Tanks on hills (`+20%` range and `+15%` damage when
/// elevation advantage `>= 1.5`). Uses only static `terrain.height_at` and fair passability.
pub fn find_high_ground_waypoints(
    obs: &BotObservation<'_>,
    center_x: f32,
    center_z: f32,
    radius: f32,
    min_spacing: f32,
    max_points: usize,
) -> Vec<(f32, f32, f32)> {
    if max_points == 0 {
        return Vec::new();
    }
    let step = 4.0_f32;
    let r = radius.clamp(4.0, 96.0);
    let min_x = (center_x - r).max(6.0);
    let max_x = (center_x + r).min(obs.map_width as f32 - 6.0);
    let min_z = (center_z - r).max(6.0);
    let max_z = (center_z + r).min(obs.map_height as f32 - 6.0);
    let r_sq = r * r;

    let mut candidates: Vec<(f32, f32, f32)> = Vec::new();
    let mut z = min_z;
    while z <= max_z {
        let mut x = min_x;
        while x <= max_x {
            if dist_sq(x, z, center_x, center_z) <= r_sq
                && obs.is_fair_passable(UnitKind::Tank, x, z)
            {
                let h = obs.terrain.height_at(x as u32, z as u32);
                candidates.push((x, z, h));
            }
            x += step;
        }
        z += step;
    }

    // Sort highest elevation first, breaking ties by proximity to center
    candidates.sort_by(|a, b| {
        b.2.total_cmp(&a.2).then_with(|| {
            dist_sq(a.0, a.1, center_x, center_z).total_cmp(&dist_sq(b.0, b.1, center_x, center_z))
        })
    });

    let spacing_sq = min_spacing * min_spacing;
    let mut picked: Vec<(f32, f32, f32)> = Vec::with_capacity(max_points);
    for cand in candidates {
        if picked.len() >= max_points {
            break;
        }
        if picked
            .iter()
            .all(|p| dist_sq(p.0, p.1, cand.0, cand.1) >= spacing_sq)
        {
            picked.push(cand);
        }
    }
    picked
}

/// Tracks pending `QueueUnit` orders issued in the current or immediately preceding tick
/// before `obs.my_buildings[..].queue_len` and `obs.economy.credits` reflect them.
///
/// Prevents the classic "shadow queue" bug where a bot over-queues units across multiple
/// production buildings or burns tech-savings credits on duplicate queue commands.
#[derive(Debug, Clone, Default)]
pub struct ShadowQueueTracker {
    /// Building ID -> `(pending_count, last_issued_tick)`
    pending_by_building: HashMap<u32, (usize, u32)>,
    /// Credits reserved by `QueueUnit` orders emitted on the current decision tick.
    reserved_credits: f32,
    /// Unit slots reserved by `QueueUnit` orders emitted on the current decision tick.
    reserved_units: usize,
    last_tick: u32,
}

impl ShadowQueueTracker {
    /// Synchronizes tracker state at the start of a new decision tick.
    /// Expires stale entries older than `expiry_ticks` (e.g. 12 ticks) or for dead buildings.
    pub fn begin_tick(&mut self, obs: &BotObservation<'_>, expiry_ticks: u32) {
        self.reserved_credits = 0.0;
        self.reserved_units = 0;
        self.last_tick = obs.tick;
        self.pending_by_building.retain(|&bid, &mut (cnt, t)| {
            cnt > 0
                && obs.tick.saturating_sub(t) <= expiry_ticks
                && obs.my_buildings.iter().any(|b| b.id == bid)
        });
    }

    /// Returns effective queue length for `building` (observed `queue_len` + pending in-flight).
    pub fn effective_queue_len(&self, building: &ObservedBuilding) -> usize {
        let pending = self
            .pending_by_building
            .get(&building.id)
            .map(|(c, _)| *c)
            .unwrap_or(0);
        building.queue_len + pending
    }

    /// Available credits after subtracting credits reserved earlier on this tick.
    #[inline]
    pub fn available_credits(&self, obs: &BotObservation<'_>) -> f32 {
        (obs.economy.credits - self.reserved_credits).max(0.0)
    }

    /// Effective unit count (`max(economy.unit_count, my_units.len()) + observed_queues + reserved`).
    pub fn effective_unit_count(&self, obs: &BotObservation<'_>) -> usize {
        let obs_queued: usize = obs.my_buildings.iter().map(|b| b.queue_len).sum();
        (obs.economy.unit_count as usize).max(obs.my_units.len()) + obs_queued + self.reserved_units
    }

    /// Records a newly queued unit at `building_id` (deducting its credit cost and unit slot).
    pub fn record_queue(&mut self, building_id: u32, kind: UnitKind, tick: u32) {
        let entry = self.pending_by_building.entry(building_id).or_insert((0, tick));
        entry.0 += 1;
        entry.1 = tick;
        self.reserved_credits += kind.credit_cost() as f32;
        self.reserved_units += 1;
    }

    /// Clears pending shadow count for a building once observed queue grows or command is dropped.
    pub fn clear_building(&mut self, building_id: u32) {
        self.pending_by_building.remove(&building_id);
    }
}

/// Prioritized command buffer that preserves insertion tags so callers know *exactly*
/// which commands survived `ApmLimiter` admission and which were dropped.
///
/// Using this eliminates APM-drop cooldown desync bugs (where a bot marks a unit as
/// "ordered" or "building" even though `ApmLimiter` dropped the command).
#[derive(Debug, Clone)]
pub struct PrioritizedCommandQueue<T = u32> {
    items: Vec<(CommandPriority, usize, T, PlayerCommand)>,
}

impl<T> Default for PrioritizedCommandQueue<T> {
    fn default() -> Self {
        Self { items: Vec::new() }
    }
}

impl<T> PrioritizedCommandQueue<T> {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn push(&mut self, priority: CommandPriority, tag: T, cmd: PlayerCommand) {
        let seq = self.items.len();
        self.items.push((priority, seq, tag, cmd));
    }

    pub fn push_default_priority(&mut self, tag: T, cmd: PlayerCommand) {
        let prio = ApmLimiter::default_priority(&cmd);
        self.push(prio, tag, cmd);
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// Admits the highest-priority commands fitting within `apm` at `tick`.
    /// Returns `(admitted_commands, admitted_tags, dropped_tags)`.
    pub fn admit_with_tags(
        mut self,
        apm: &mut ApmLimiter,
        tick: u32,
    ) -> (Vec<PlayerCommand>, Vec<T>, Vec<T>) {
        if self.items.is_empty() {
            return (Vec::new(), Vec::new(), Vec::new());
        }
        // Stable sort by priority, preserving submission order within equal priority.
        self.items.sort_by_key(|(prio, seq, _, _)| (*prio, *seq));

        let budget = apm.available_budget(tick);
        let take_n = budget.min(self.items.len());
        let mut admitted_cmds = Vec::with_capacity(take_n);
        let mut admitted_tags = Vec::with_capacity(take_n);
        let mut dropped_tags = Vec::with_capacity(self.items.len().saturating_sub(take_n));

        let mut prioritized_cmds = Vec::with_capacity(self.items.len());
        for (idx, (prio, _, tag, cmd)) in self.items.into_iter().enumerate() {
            if idx < take_n {
                admitted_tags.push(tag);
            } else {
                dropped_tags.push(tag);
            }
            prioritized_cmds.push((prio, cmd));
        }
        // Delegate actual window/burst accounting & drop stats to ApmLimiter.
        admitted_cmds.extend(apm.admit_prioritized(tick, prioritized_cmds));
        (admitted_cmds, admitted_tags, dropped_tags)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rts_sim::types::MatchConfig;
    use rts_sim::World;

    #[test]
    fn prioritized_command_queue_reports_admitted_and_dropped_tags() {
        let mut apm = ApmLimiter::new(120, 2);
        let mut q = PrioritizedCommandQueue::new();
        q.push(
            CommandPriority::ArmyMovement,
            "move_1",
            PlayerCommand::Move {
                player_id: 0,
                unit_ids: vec![1],
                x: 10.0,
                z: 10.0,
                shift_queue: false,
            },
        );
        q.push(
            CommandPriority::CriticalSurvival,
            "reload_heli",
            PlayerCommand::HelipadReload {
                player_id: 0,
                heli_ids: vec![2],
                helipad_id: 10,
                shift_queue: false,
            },
        );
        q.push(
            CommandPriority::MacroProduction,
            "queue_inf",
            PlayerCommand::QueueUnit {
                player_id: 0,
                building_id: 11,
                kind: UnitKind::Infantry,
            },
        );

        let (cmds, admitted, dropped) = q.admit_with_tags(&mut apm, 100);
        assert_eq!(cmds.len(), 2);
        assert_eq!(admitted, vec!["reload_heli", "queue_inf"]);
        assert_eq!(dropped, vec!["move_1"]);
        assert_eq!(apm.total_emitted, 2);
        assert_eq!(apm.total_dropped, 1);
    }

    #[test]
    fn shadow_queue_tracker_reserves_credits_and_units() {
        let world = World::new_match(MatchConfig::skirmish_1v1(42));
        let obs = BotObservation::from_world(&world, 0, 0);
        let start_credits = obs.economy.credits;
        let start_units = obs.my_units.len();

        let mut tracker = ShadowQueueTracker::default();
        tracker.begin_tick(&obs, 12);
        assert_eq!(tracker.effective_unit_count(&obs), start_units);

        tracker.record_queue(99, UnitKind::Infantry, obs.tick);
        assert!(
            (tracker.available_credits(&obs)
                - (start_credits - UnitKind::Infantry.credit_cost() as f32).max(0.0))
            .abs()
                < 1e-3
        );
        assert_eq!(tracker.effective_unit_count(&obs), start_units + 1);
    }

    #[test]
    fn fair_build_site_and_high_ground_waypoints_work_on_real_map() {
        let world = World::new_match(MatchConfig::skirmish_1v1(101));
        let obs = BotObservation::from_world(&world, 0, 0);
        let eng = obs.my_units.first().expect("starting engineer");

        let site = fair_find_build_site(&obs, BuildingKind::Barracks, eng.x, eng.z, 0.0, 0, 2.5);
        assert!(site.is_some(), "should find a valid Barracks site near spawn");
        let (bx, bz) = site.unwrap();
        assert!(fair_is_valid_build_site(
            &obs,
            BuildingKind::Barracks,
            bx,
            bz,
            2.5
        ));

        let hills = find_high_ground_waypoints(
            &obs,
            obs.map_width as f32 * 0.5,
            obs.map_height as f32 * 0.5,
            60.0,
            10.0,
            4,
        );
        assert!(!hills.is_empty(), "should find passable elevation waypoints");
        for w in hills.windows(2) {
            assert!(w[0].2 >= w[1].2 - 1e-5, "waypoints must be sorted highest-first");
        }
    }
}
