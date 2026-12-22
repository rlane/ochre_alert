//! Data-oriented Structure-of-Arrays (SoA) entity stores with O(1) ID lookup
//! and swap-remove compaction for 20 Hz multi-core simulation.

use std::collections::{HashMap, VecDeque};

use serde::{Deserialize, Serialize};

use crate::types::{
    BuildingKind, ProductionQueue, ProjectileKind, UnitKind, UnitOrder, BLDG_FLAG_ALIVE,
    BLDG_FLAG_UNDER_CONSTRUCTION, PROJ_FLAG_ACTIVE, SCRAP_FLAG_ACTIVE, TANK_READY_RACK_MAX,
    UNIT_FLAG_ALIVE,
};

/// Contiguous SoA storage for all mobile units (Engineer, Infantry, Tank, Helicopter).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct UnitStore {
    pub ids: Vec<u32>,
    pub kind: Vec<u8>,
    pub team: Vec<u8>,
    pub owner: Vec<u8>,

    pub pos_x: Vec<f32>,
    pub pos_y: Vec<f32>,
    pub pos_z: Vec<f32>,
    pub vel_x: Vec<f32>,
    pub vel_z: Vec<f32>,

    pub hull_heading: Vec<f32>,
    pub turret_heading: Vec<f32>,

    pub hp: Vec<f32>,
    pub max_hp: Vec<f32>,
    pub flags: Vec<u32>,
    pub rocket_count: Vec<u8>,

    // Navigation & Phase 0/1 orders
    pub target_x: Vec<f32>,
    pub target_z: Vec<f32>,
    pub home_x: Vec<f32>,
    pub home_z: Vec<f32>,
    pub phase: Vec<f32>,
    pub has_manual_order: Vec<u8>,
    pub order_queue: Vec<VecDeque<UnitOrder>>,

    // Combat, stance, stealth, garrison, engineer & helipad timers
    pub weapon_cd: Vec<f32>,
    pub secondary_cd: Vec<f32>,
    /// Suppression meter (`0.0..=1.0`) built up by nearby enemy shots & ordnance.
    #[serde(default)]
    pub suppression: Vec<f32>,
    /// Brief hold timer (seconds) after enemy fire before `suppression` decays.
    #[serde(default)]
    pub suppression_hold_sec: Vec<f32>,
    /// Internal Tank 4-shell ready rack count (`0..=4`, initialized to `4`).
    #[serde(default)]
    pub ready_rack: Vec<u8>,
    /// Idle non-firing accumulator (seconds) replenishing Tank `ready_rack` every `3.5 s`.
    #[serde(default)]
    pub ready_rack_refill_sec: Vec<f32>,
    /// Seconds elapsed since this unit last took damage (Infantry passively regenerate after 10.0 s).
    #[serde(default)]
    pub time_since_damaged: Vec<f32>,
    /// Consecutive seconds this unit has been stationary (`speed <= 0.25`, not fortifying).
    /// Unfortified ground Infantry can fire Bazookas once `stationary_sec >= 3.0`.
    #[serde(default)]
    pub stationary_sec: Vec<f32>,
    /// `1` after a unit has arrived at a `FormationSlot` destination (cleared on non-formation orders).
    /// Allows stopped formation Tanks to smoothly recenter turrets to forward hull facing after 3.0 s.
    #[serde(default)]
    pub formation_arrived: Vec<u8>,
    pub fortify_timer: Vec<f32>,
    pub fortify_target: Vec<u8>, // 0 = unfortified, 1 = fortified
    pub reveal_timer: Vec<f32>,
    pub garrison_building_id: Vec<u32>,
    /// Building entity ID (`Factory` or `Helipad`) this unit is currently docked inside (`0` if not docked).
    #[serde(default)]
    pub docked_building_id: Vec<u32>,
    /// Last combat target aim angle in radians (used to detect Helicopter retreat `> 90°` from target).
    #[serde(default)]
    pub last_combat_aim: Vec<f32>,
    /// `1` while a Helicopter is executing a retreat Move/Formation order (`> 90°` away from combat target),
    /// releasing nose-lock so it turns forward and flees at full `10.5` speed.
    #[serde(default)]
    pub heli_retreat_mode: Vec<u8>,
    pub auto_repair: Vec<u8>,
    pub auto_reclaim: Vec<u8>,
    pub reclaim_center_x: Vec<f32>,
    pub reclaim_center_z: Vec<f32>,
    pub reclaim_radius: Vec<f32>,
    pub salvage_progress: Vec<f32>,
    pub reload_progress: Vec<f32>,

    // Pathing & steering telemetry / crowd-arrival tracking
    #[serde(default)]
    pub prev_heading_delta: Vec<f32>,
    #[serde(default)]
    pub heading_flip_ticks: Vec<u8>,
    #[serde(default)]
    pub progress_anchor_x: Vec<f32>,
    #[serde(default)]
    pub progress_anchor_z: Vec<f32>,
    #[serde(default)]
    pub stuck_ticks: Vec<u16>,
    /// Ticks since this unit last acquired/engaged a combat target (Tanks center turret at >= 100 ticks / 5.0 s).
    #[serde(default)]
    pub no_target_ticks: Vec<u16>,

    // Transient continuous per-tick motion telemetry (not serialized into checkpoints; resettable)
    #[serde(skip)]
    pub motion_start_x: Vec<f32>,
    #[serde(skip)]
    pub motion_start_z: Vec<f32>,
    #[serde(skip)]
    pub motion_arc_len: Vec<f32>,
    #[serde(skip)]
    pub heading_hist: Vec<[f32; 10]>,
    #[serde(skip)]
    pub heading_hist_len: Vec<u8>,
    #[serde(skip)]
    pub heading_hist_head: Vec<u8>,
    #[serde(skip)]
    pub on_bridge: Vec<u8>,
    #[serde(skip)]
    pub bridge_entry_x: Vec<f32>,
    #[serde(skip)]
    pub bridge_entry_z: Vec<f32>,
    /// Persistent lateral flank commitment (`+1` left, `-1` right, `0` none) when bypassing a friendly wall.
    #[serde(default)]
    pub wall_bypass_side: Vec<i8>,
    /// Remaining ticks to hold `wall_bypass_side` while rounding the corner of a friendly wall.
    #[serde(default)]
    pub wall_bypass_ticks: Vec<u8>,
    /// Actual post-separation displacement X/Z from the previous tick (anti-vibration reversal detector).
    #[serde(default)]
    pub prev_disp_x: Vec<f32>,
    #[serde(default)]
    pub prev_disp_z: Vec<f32>,
    /// Accumulated tick-to-tick oscillation / pinch-cancellation counter (`0..=30`).
    #[serde(default)]
    pub osc_ticks: Vec<u8>,
    /// Committed pinch-escape heading in radians when peeling cleanly out of a multi-contact corner.
    #[serde(default)]
    pub escape_heading: Vec<f32>,
    /// Remaining ticks to hold `escape_heading` before re-evaluating direct pathing.
    #[serde(default)]
    pub escape_ticks: Vec<u8>,
    /// Cooldown ticks to hold cleanly settled (`vel = 0`) when completely boxed in with 0 open escape paths.
    #[serde(default)]
    pub osc_settle_ticks: Vec<u8>,

    #[serde(skip)]
    id_to_index: HashMap<u32, usize>,
}

/// Parameters for spawning a unit into [`UnitStore`].
#[derive(Debug, Clone, Copy)]
pub struct UnitSpawn {
    pub id: u32,
    pub kind: UnitKind,
    pub team: u8,
    pub owner: u8,
    pub pos_x: f32,
    pub pos_y: f32,
    pub pos_z: f32,
    pub heading: f32,
    pub target_x: f32,
    pub target_z: f32,
    pub rocket_count: u8,
    pub extra_flags: u32,
    pub phase: f32,
}

impl UnitStore {
    /// Kind-specific byte shown to clients: fortify progress (`0..=255`) for Infantry, rockets
    /// left for Helicopters.
    pub fn aux_byte(&self, i: usize) -> u8 {
        if self.kind[i] != crate::types::UnitKind::Infantry as u8 {
            return self.rocket_count[i];
        }
        let flags = self.flags[i];
        let progress = if (flags & crate::types::UNIT_FLAG_FORTIFYING) != 0 {
            if self.fortify_target[i] == 1 {
                1.0 - self.fortify_timer[i] / crate::types::FORTIFY_DIG_IN_SEC
            } else {
                self.fortify_timer[i] / crate::types::FORTIFY_PACK_UP_SEC
            }
        } else if (flags & crate::types::UNIT_FLAG_FORTIFIED) != 0 {
            1.0
        } else {
            0.0
        };
        (progress.clamp(0.0, 1.0) * 255.0).round() as u8
    }

    pub fn with_capacity(cap: usize) -> Self {
        Self {
            ids: Vec::with_capacity(cap),
            kind: Vec::with_capacity(cap),
            team: Vec::with_capacity(cap),
            owner: Vec::with_capacity(cap),
            pos_x: Vec::with_capacity(cap),
            pos_y: Vec::with_capacity(cap),
            pos_z: Vec::with_capacity(cap),
            vel_x: Vec::with_capacity(cap),
            vel_z: Vec::with_capacity(cap),
            hull_heading: Vec::with_capacity(cap),
            turret_heading: Vec::with_capacity(cap),
            hp: Vec::with_capacity(cap),
            max_hp: Vec::with_capacity(cap),
            flags: Vec::with_capacity(cap),
            rocket_count: Vec::with_capacity(cap),
            target_x: Vec::with_capacity(cap),
            target_z: Vec::with_capacity(cap),
            home_x: Vec::with_capacity(cap),
            home_z: Vec::with_capacity(cap),
            phase: Vec::with_capacity(cap),
            has_manual_order: Vec::with_capacity(cap),
            order_queue: Vec::with_capacity(cap),
            weapon_cd: Vec::with_capacity(cap),
            secondary_cd: Vec::with_capacity(cap),
            suppression: Vec::with_capacity(cap),
            suppression_hold_sec: Vec::with_capacity(cap),
            ready_rack: Vec::with_capacity(cap),
            ready_rack_refill_sec: Vec::with_capacity(cap),
            time_since_damaged: Vec::with_capacity(cap),
            stationary_sec: Vec::with_capacity(cap),
            formation_arrived: Vec::with_capacity(cap),
            fortify_timer: Vec::with_capacity(cap),
            fortify_target: Vec::with_capacity(cap),
            reveal_timer: Vec::with_capacity(cap),
            garrison_building_id: Vec::with_capacity(cap),
            docked_building_id: Vec::with_capacity(cap),
            last_combat_aim: Vec::with_capacity(cap),
            heli_retreat_mode: Vec::with_capacity(cap),
            auto_repair: Vec::with_capacity(cap),
            auto_reclaim: Vec::with_capacity(cap),
            reclaim_center_x: Vec::with_capacity(cap),
            reclaim_center_z: Vec::with_capacity(cap),
            reclaim_radius: Vec::with_capacity(cap),
            salvage_progress: Vec::with_capacity(cap),
            reload_progress: Vec::with_capacity(cap),
            prev_heading_delta: Vec::with_capacity(cap),
            heading_flip_ticks: Vec::with_capacity(cap),
            progress_anchor_x: Vec::with_capacity(cap),
            progress_anchor_z: Vec::with_capacity(cap),
            stuck_ticks: Vec::with_capacity(cap),
            no_target_ticks: Vec::with_capacity(cap),
            motion_start_x: Vec::with_capacity(cap),
            motion_start_z: Vec::with_capacity(cap),
            motion_arc_len: Vec::with_capacity(cap),
            heading_hist: Vec::with_capacity(cap),
            heading_hist_len: Vec::with_capacity(cap),
            heading_hist_head: Vec::with_capacity(cap),
            on_bridge: Vec::with_capacity(cap),
            bridge_entry_x: Vec::with_capacity(cap),
            bridge_entry_z: Vec::with_capacity(cap),
            wall_bypass_side: Vec::with_capacity(cap),
            wall_bypass_ticks: Vec::with_capacity(cap),
            prev_disp_x: Vec::with_capacity(cap),
            prev_disp_z: Vec::with_capacity(cap),
            osc_ticks: Vec::with_capacity(cap),
            escape_heading: Vec::with_capacity(cap),
            escape_ticks: Vec::with_capacity(cap),
            osc_settle_ticks: Vec::with_capacity(cap),
            id_to_index: HashMap::with_capacity(cap),
        }
    }

    pub fn rebuild_index(&mut self) {
        self.id_to_index.clear();
        self.id_to_index.reserve(self.ids.len());
        for (idx, &id) in self.ids.iter().enumerate() {
            self.id_to_index.insert(id, idx);
        }
        let n = self.ids.len();
        if self.suppression.len() != n {
            self.suppression.resize(n, 0.0);
        }
        if self.suppression_hold_sec.len() != n {
            self.suppression_hold_sec.resize(n, 0.0);
        }
        if self.ready_rack.len() != n {
            self.ready_rack.resize(n, TANK_READY_RACK_MAX);
        }
        if self.ready_rack_refill_sec.len() != n {
            self.ready_rack_refill_sec.resize(n, 0.0);
        }
        if self.time_since_damaged.len() != n {
            self.time_since_damaged.resize(n, 10.0);
        }
        if self.stationary_sec.len() != n {
            self.stationary_sec.resize(n, 0.0);
        }
        if self.formation_arrived.len() != n {
            self.formation_arrived.resize(n, 0);
        }
        if self.docked_building_id.len() != n {
            self.docked_building_id.resize(n, 0);
        }
        if self.last_combat_aim.len() != n {
            self.last_combat_aim.resize(n, 0.0);
        }
        if self.heli_retreat_mode.len() != n {
            self.heli_retreat_mode.resize(n, 0);
        }
        if self.prev_heading_delta.len() != n {
            self.prev_heading_delta.resize(n, 0.0);
        }
        if self.heading_flip_ticks.len() != n {
            self.heading_flip_ticks.resize(n, 0);
        }
        if self.progress_anchor_x.len() != n {
            self.progress_anchor_x = self.pos_x.clone();
        }
        if self.progress_anchor_z.len() != n {
            self.progress_anchor_z = self.pos_z.clone();
        }
        if self.stuck_ticks.len() != n {
            self.stuck_ticks.resize(n, 0);
        }
        if self.no_target_ticks.len() != n {
            self.no_target_ticks.resize(n, 100);
        }
        if self.motion_start_x.len() != n {
            self.motion_start_x = self.pos_x.clone();
        }
        if self.motion_start_z.len() != n {
            self.motion_start_z = self.pos_z.clone();
        }
        if self.motion_arc_len.len() != n {
            self.motion_arc_len.resize(n, 0.0);
        }
        if self.heading_hist.len() != n {
            self.heading_hist.resize(n, [0.0; 10]);
        }
        if self.heading_hist_len.len() != n {
            self.heading_hist_len.resize(n, 0);
        }
        if self.heading_hist_head.len() != n {
            self.heading_hist_head.resize(n, 0);
        }
        if self.on_bridge.len() != n {
            self.on_bridge.resize(n, 0);
        }
        if self.bridge_entry_x.len() != n {
            self.bridge_entry_x = self.pos_x.clone();
        }
        if self.bridge_entry_z.len() != n {
            self.bridge_entry_z = self.pos_z.clone();
        }
        if self.wall_bypass_side.len() != n {
            self.wall_bypass_side.resize(n, 0);
        }
        if self.wall_bypass_ticks.len() != n {
            self.wall_bypass_ticks.resize(n, 0);
        }
        if self.prev_disp_x.len() != n {
            self.prev_disp_x.resize(n, 0.0);
        }
        if self.prev_disp_z.len() != n {
            self.prev_disp_z.resize(n, 0.0);
        }
        if self.osc_ticks.len() != n {
            self.osc_ticks.resize(n, 0);
        }
        if self.escape_heading.len() != n {
            self.escape_heading.resize(n, 0.0);
        }
        if self.escape_ticks.len() != n {
            self.escape_ticks.resize(n, 0);
        }
        if self.osc_settle_ticks.len() != n {
            self.osc_settle_ticks.resize(n, 0);
        }
    }

    #[inline]
    pub fn len(&self) -> usize {
        self.ids.len()
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.ids.is_empty()
    }

    #[inline]
    pub fn index_of(&self, entity_id: u32) -> Option<usize> {
        self.id_to_index.get(&entity_id).copied()
    }

    pub fn spawn(&mut self, spec: UnitSpawn) -> usize {
        let idx = self.ids.len();
        let max_hp = spec.kind.max_hp();
        self.ids.push(spec.id);
        self.kind.push(spec.kind as u8);
        self.team.push(spec.team);
        self.owner.push(spec.owner);
        self.pos_x.push(spec.pos_x);
        self.pos_y.push(spec.pos_y);
        self.pos_z.push(spec.pos_z);
        self.vel_x.push(0.0);
        self.vel_z.push(0.0);
        self.hull_heading.push(spec.heading);
        self.turret_heading.push(spec.heading);
        self.hp.push(max_hp);
        self.max_hp.push(max_hp);
        self.flags.push(UNIT_FLAG_ALIVE | spec.extra_flags);
        self.rocket_count.push(spec.rocket_count);
        self.target_x.push(spec.target_x);
        self.target_z.push(spec.target_z);
        self.home_x.push(spec.pos_x);
        self.home_z.push(spec.pos_z);
        self.phase.push(spec.phase);
        self.has_manual_order.push(0);
        self.order_queue.push(VecDeque::new());
        self.weapon_cd.push(0.0);
        self.secondary_cd.push(0.0);
        self.suppression.push(0.0);
        self.suppression_hold_sec.push(0.0);
        self.ready_rack.push(TANK_READY_RACK_MAX);
        self.ready_rack_refill_sec.push(0.0);
        self.time_since_damaged.push(10.0);
        self.stationary_sec.push(0.0);
        self.formation_arrived.push(0);
        self.fortify_timer.push(0.0);
        self.fortify_target.push(0);
        self.reveal_timer.push(0.0);
        self.garrison_building_id.push(0);
        self.docked_building_id.push(0);
        self.last_combat_aim.push(spec.heading);
        self.heli_retreat_mode.push(0);
        self.auto_repair.push(0);
        self.auto_reclaim.push(0);
        self.reclaim_center_x.push(spec.pos_x);
        self.reclaim_center_z.push(spec.pos_z);
        self.reclaim_radius.push(24.0);
        self.salvage_progress.push(0.0);
        self.reload_progress.push(0.0);
        self.prev_heading_delta.push(0.0);
        self.heading_flip_ticks.push(0);
        self.progress_anchor_x.push(spec.pos_x);
        self.progress_anchor_z.push(spec.pos_z);
        self.stuck_ticks.push(0);
        self.no_target_ticks.push(100);
        self.motion_start_x.push(spec.pos_x);
        self.motion_start_z.push(spec.pos_z);
        self.motion_arc_len.push(0.0);
        self.heading_hist.push([0.0; 10]);
        self.heading_hist_len.push(0);
        self.heading_hist_head.push(0);
        self.on_bridge.push(0);
        self.bridge_entry_x.push(spec.pos_x);
        self.bridge_entry_z.push(spec.pos_z);
        self.wall_bypass_side.push(0);
        self.wall_bypass_ticks.push(0);
        self.prev_disp_x.push(0.0);
        self.prev_disp_z.push(0.0);
        self.osc_ticks.push(0);
        self.escape_heading.push(spec.heading);
        self.escape_ticks.push(0);
        self.osc_settle_ticks.push(0);
        self.id_to_index.insert(spec.id, idx);
        idx
    }

    pub fn swap_remove(&mut self, idx: usize) -> u32 {
        let removed_id = self.ids.swap_remove(idx);
        self.id_to_index.remove(&removed_id);
        self.kind.swap_remove(idx);
        self.team.swap_remove(idx);
        self.owner.swap_remove(idx);
        self.pos_x.swap_remove(idx);
        self.pos_y.swap_remove(idx);
        self.pos_z.swap_remove(idx);
        self.vel_x.swap_remove(idx);
        self.vel_z.swap_remove(idx);
        self.hull_heading.swap_remove(idx);
        self.turret_heading.swap_remove(idx);
        self.hp.swap_remove(idx);
        self.max_hp.swap_remove(idx);
        self.flags.swap_remove(idx);
        self.rocket_count.swap_remove(idx);
        self.target_x.swap_remove(idx);
        self.target_z.swap_remove(idx);
        self.home_x.swap_remove(idx);
        self.home_z.swap_remove(idx);
        self.phase.swap_remove(idx);
        self.has_manual_order.swap_remove(idx);
        self.order_queue.swap_remove(idx);
        self.weapon_cd.swap_remove(idx);
        self.secondary_cd.swap_remove(idx);
        self.suppression.swap_remove(idx);
        self.suppression_hold_sec.swap_remove(idx);
        self.ready_rack.swap_remove(idx);
        self.ready_rack_refill_sec.swap_remove(idx);
        self.time_since_damaged.swap_remove(idx);
        self.stationary_sec.swap_remove(idx);
        self.formation_arrived.swap_remove(idx);
        self.fortify_timer.swap_remove(idx);
        self.fortify_target.swap_remove(idx);
        self.reveal_timer.swap_remove(idx);
        self.garrison_building_id.swap_remove(idx);
        self.docked_building_id.swap_remove(idx);
        self.last_combat_aim.swap_remove(idx);
        self.heli_retreat_mode.swap_remove(idx);
        self.auto_repair.swap_remove(idx);
        self.auto_reclaim.swap_remove(idx);
        self.reclaim_center_x.swap_remove(idx);
        self.reclaim_center_z.swap_remove(idx);
        self.reclaim_radius.swap_remove(idx);
        self.salvage_progress.swap_remove(idx);
        self.reload_progress.swap_remove(idx);
        self.prev_heading_delta.swap_remove(idx);
        self.heading_flip_ticks.swap_remove(idx);
        self.progress_anchor_x.swap_remove(idx);
        self.progress_anchor_z.swap_remove(idx);
        self.stuck_ticks.swap_remove(idx);
        self.no_target_ticks.swap_remove(idx);
        self.motion_start_x.swap_remove(idx);
        self.motion_start_z.swap_remove(idx);
        self.motion_arc_len.swap_remove(idx);
        self.heading_hist.swap_remove(idx);
        self.heading_hist_len.swap_remove(idx);
        self.heading_hist_head.swap_remove(idx);
        self.on_bridge.swap_remove(idx);
        self.bridge_entry_x.swap_remove(idx);
        self.bridge_entry_z.swap_remove(idx);
        self.wall_bypass_side.swap_remove(idx);
        self.wall_bypass_ticks.swap_remove(idx);
        self.prev_disp_x.swap_remove(idx);
        self.prev_disp_z.swap_remove(idx);
        self.osc_ticks.swap_remove(idx);
        self.escape_heading.swap_remove(idx);
        self.escape_ticks.swap_remove(idx);
        self.osc_settle_ticks.swap_remove(idx);

        if idx < self.ids.len() {
            let moved_id = self.ids[idx];
            self.id_to_index.insert(moved_id, idx);
        }
        removed_id
    }
}

/// Contiguous SoA storage for production structures and destructible civilian buildings.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct BuildingStore {
    pub ids: Vec<u32>,
    pub kind: Vec<u8>,
    pub team: Vec<u8>,
    pub owner: Vec<u8>,
    pub pos_x: Vec<f32>,
    pub pos_y: Vec<f32>,
    pub pos_z: Vec<f32>,
    pub hp: Vec<f32>,
    pub max_hp: Vec<f32>,
    pub build_progress: Vec<f32>,
    pub garrison_count: Vec<u8>,
    pub flags: Vec<u16>,
    pub footprint_x: Vec<u8>,
    pub footprint_z: Vec<u8>,
    pub queue: Vec<ProductionQueue>,
    pub garrison_units: Vec<Vec<u32>>,
    pub reloading_heli_id: Vec<u32>,
    pub engineers_working: Vec<u8>,
    /// Team currently channeling capture on an `OilDerrick` (`NEUTRAL_ID` = 255 = none).
    #[serde(default)]
    pub capture_team: Vec<u8>,
    /// Normalized capture progress (`0.0..=1.0`) for `capture_team` on an `OilDerrick`.
    #[serde(default)]
    pub capture_progress: Vec<f32>,
    /// Ticks remaining before abandoned capture progress begins decaying back to `0.0`.
    #[serde(default)]
    pub capture_hold_ticks: Vec<u16>,

    #[serde(skip)]
    id_to_index: HashMap<u32, usize>,
}

impl BuildingStore {
    pub fn with_capacity(cap: usize) -> Self {
        Self {
            ids: Vec::with_capacity(cap),
            kind: Vec::with_capacity(cap),
            team: Vec::with_capacity(cap),
            owner: Vec::with_capacity(cap),
            pos_x: Vec::with_capacity(cap),
            pos_y: Vec::with_capacity(cap),
            pos_z: Vec::with_capacity(cap),
            hp: Vec::with_capacity(cap),
            max_hp: Vec::with_capacity(cap),
            build_progress: Vec::with_capacity(cap),
            garrison_count: Vec::with_capacity(cap),
            flags: Vec::with_capacity(cap),
            footprint_x: Vec::with_capacity(cap),
            footprint_z: Vec::with_capacity(cap),
            queue: Vec::with_capacity(cap),
            garrison_units: Vec::with_capacity(cap),
            reloading_heli_id: Vec::with_capacity(cap),
            engineers_working: Vec::with_capacity(cap),
            capture_team: Vec::with_capacity(cap),
            capture_progress: Vec::with_capacity(cap),
            capture_hold_ticks: Vec::with_capacity(cap),
            id_to_index: HashMap::with_capacity(cap),
        }
    }

    #[inline]
    pub fn len(&self) -> usize {
        self.ids.len()
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.ids.is_empty()
    }

    #[inline]
    pub fn index_of(&self, entity_id: u32) -> Option<usize> {
        self.id_to_index.get(&entity_id).copied()
    }

    pub fn rebuild_index(&mut self) {
        self.id_to_index.clear();
        self.id_to_index.reserve(self.ids.len());
        for (idx, &id) in self.ids.iter().enumerate() {
            self.id_to_index.insert(id, idx);
        }
        let n = self.ids.len();
        if self.capture_team.len() < n {
            self.capture_team.resize(n, crate::types::NEUTRAL_ID);
        }
        if self.capture_progress.len() < n {
            self.capture_progress.resize(n, 0.0);
        }
        if self.capture_hold_ticks.len() < n {
            self.capture_hold_ticks.resize(n, 0);
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn spawn(
        &mut self,
        id: u32,
        kind: BuildingKind,
        team: u8,
        owner: u8,
        pos_x: f32,
        pos_y: f32,
        pos_z: f32,
        build_progress: f32,
        extra_flags: u16,
    ) -> usize {
        let idx = self.ids.len();
        let max_hp = kind.max_hp();
        let (fx, fz) = kind.footprint();
        let clamped_progress = build_progress.clamp(0.0, 1.0);
        let mut flags = BLDG_FLAG_ALIVE | extra_flags;
        if clamped_progress < 1.0 {
            flags |= BLDG_FLAG_UNDER_CONSTRUCTION;
        }
        self.ids.push(id);
        self.kind.push(kind as u8);
        self.team.push(team);
        self.owner.push(owner);
        self.pos_x.push(pos_x);
        self.pos_y.push(pos_y);
        self.pos_z.push(pos_z);
        self.hp.push(max_hp * clamped_progress.clamp(0.05, 1.0));
        self.max_hp.push(max_hp);
        self.build_progress.push(clamped_progress);
        self.garrison_count.push(0);
        self.flags.push(flags);
        self.footprint_x.push(fx);
        self.footprint_z.push(fz);
        let door_dir = if team == 1 { -1.0_f32 } else { 1.0_f32 };
        let default_rally_x = match kind {
            BuildingKind::Barracks => pos_x + door_dir * 3.6,
            BuildingKind::Factory => pos_x + door_dir * 5.0,
            _ => pos_x + door_dir * ((fx as f32) * 0.5 + 1.8),
        };
        self.queue.push(ProductionQueue {
            items: Vec::new(),
            progress_sec: 0.0,
            rally_x: default_rally_x,
            rally_z: pos_z,
        });
        self.garrison_units.push(Vec::new());
        self.reloading_heli_id.push(0);
        self.engineers_working.push(0);
        self.capture_team.push(crate::types::NEUTRAL_ID);
        self.capture_progress.push(0.0);
        self.capture_hold_ticks.push(0);
        self.id_to_index.insert(id, idx);
        idx
    }

    pub fn swap_remove(&mut self, idx: usize) -> u32 {
        let removed_id = self.ids.swap_remove(idx);
        self.id_to_index.remove(&removed_id);
        self.kind.swap_remove(idx);
        self.team.swap_remove(idx);
        self.owner.swap_remove(idx);
        self.pos_x.swap_remove(idx);
        self.pos_y.swap_remove(idx);
        self.pos_z.swap_remove(idx);
        self.hp.swap_remove(idx);
        self.max_hp.swap_remove(idx);
        self.build_progress.swap_remove(idx);
        self.garrison_count.swap_remove(idx);
        self.flags.swap_remove(idx);
        self.footprint_x.swap_remove(idx);
        self.footprint_z.swap_remove(idx);
        self.queue.swap_remove(idx);
        self.garrison_units.swap_remove(idx);
        self.reloading_heli_id.swap_remove(idx);
        self.engineers_working.swap_remove(idx);
        self.capture_team.swap_remove(idx);
        self.capture_progress.swap_remove(idx);
        self.capture_hold_ticks.swap_remove(idx);

        if idx < self.ids.len() {
            let moved_id = self.ids[idx];
            self.id_to_index.insert(moved_id, idx);
        }
        removed_id
    }
}

/// Contiguous SoA storage for salvageable battlefield scrap piles (50% unit wreckage).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ScrapStore {
    pub ids: Vec<u32>,
    pub pos_x: Vec<f32>,
    pub pos_y: Vec<f32>,
    pub pos_z: Vec<f32>,
    pub rotation: Vec<f32>,
    pub credit_value: Vec<u16>,
    pub source_kind: Vec<u8>,
    pub flags: Vec<u8>,

    #[serde(skip)]
    id_to_index: HashMap<u32, usize>,
}

impl ScrapStore {
    pub fn with_capacity(cap: usize) -> Self {
        Self {
            ids: Vec::with_capacity(cap),
            pos_x: Vec::with_capacity(cap),
            pos_y: Vec::with_capacity(cap),
            pos_z: Vec::with_capacity(cap),
            rotation: Vec::with_capacity(cap),
            credit_value: Vec::with_capacity(cap),
            source_kind: Vec::with_capacity(cap),
            flags: Vec::with_capacity(cap),
            id_to_index: HashMap::with_capacity(cap),
        }
    }

    #[inline]
    pub fn len(&self) -> usize {
        self.ids.len()
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.ids.is_empty()
    }

    #[inline]
    pub fn index_of(&self, entity_id: u32) -> Option<usize> {
        self.id_to_index.get(&entity_id).copied()
    }

    pub fn rebuild_index(&mut self) {
        self.id_to_index.clear();
        self.id_to_index.reserve(self.ids.len());
        for (idx, &id) in self.ids.iter().enumerate() {
            self.id_to_index.insert(id, idx);
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn spawn(
        &mut self,
        id: u32,
        pos_x: f32,
        pos_y: f32,
        pos_z: f32,
        rotation: f32,
        source_kind: UnitKind,
    ) -> usize {
        let idx = self.ids.len();
        self.ids.push(id);
        self.pos_x.push(pos_x);
        self.pos_y.push(pos_y);
        self.pos_z.push(pos_z);
        self.rotation.push(rotation);
        self.credit_value.push(source_kind.scrap_value());
        self.source_kind.push(source_kind as u8);
        self.flags.push(SCRAP_FLAG_ACTIVE);
        self.id_to_index.insert(id, idx);
        idx
    }

    pub fn swap_remove(&mut self, idx: usize) -> u32 {
        let removed_id = self.ids.swap_remove(idx);
        self.id_to_index.remove(&removed_id);
        self.pos_x.swap_remove(idx);
        self.pos_y.swap_remove(idx);
        self.pos_z.swap_remove(idx);
        self.rotation.swap_remove(idx);
        self.credit_value.swap_remove(idx);
        self.source_kind.swap_remove(idx);
        self.flags.swap_remove(idx);

        if idx < self.ids.len() {
            let moved_id = self.ids[idx];
            self.id_to_index.insert(moved_id, idx);
        }
        removed_id
    }
}

/// Contiguous SoA storage for active physical ordnance and short-lived tracers.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ProjectileStore {
    pub pos_x: Vec<f32>,
    pub pos_y: Vec<f32>,
    pub pos_z: Vec<f32>,
    pub prev_x: Vec<f32>,
    pub prev_y: Vec<f32>,
    pub prev_z: Vec<f32>,
    pub vel_x: Vec<f32>,
    pub vel_y: Vec<f32>,
    pub vel_z: Vec<f32>,
    pub kind: Vec<u8>,
    pub team: Vec<u8>,
    pub owner: Vec<u8>,
    pub source_id: Vec<u32>,
    pub damage: Vec<f32>,
    pub splash_radius: Vec<f32>,
    pub siege_mult: Vec<f32>,
    pub hits_air: Vec<u8>,
    pub flags: Vec<u16>,
    pub age_sec: Vec<f32>,
    pub max_age_sec: Vec<f32>,
}

/// Full specification for spawning physical ordnance.
#[derive(Debug, Clone, Copy)]
pub struct ProjectileSpawn {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub vx: f32,
    pub vy: f32,
    pub vz: f32,
    pub kind: ProjectileKind,
    pub team: u8,
    pub owner: u8,
    pub source_id: u32,
    pub damage: f32,
    pub splash_radius: f32,
    pub siege_mult: f32,
    pub hits_air: bool,
    pub max_age_sec: f32,
}

impl ProjectileStore {
    pub fn with_capacity(cap: usize) -> Self {
        Self {
            pos_x: Vec::with_capacity(cap),
            pos_y: Vec::with_capacity(cap),
            pos_z: Vec::with_capacity(cap),
            prev_x: Vec::with_capacity(cap),
            prev_y: Vec::with_capacity(cap),
            prev_z: Vec::with_capacity(cap),
            vel_x: Vec::with_capacity(cap),
            vel_y: Vec::with_capacity(cap),
            vel_z: Vec::with_capacity(cap),
            kind: Vec::with_capacity(cap),
            team: Vec::with_capacity(cap),
            owner: Vec::with_capacity(cap),
            source_id: Vec::with_capacity(cap),
            damage: Vec::with_capacity(cap),
            splash_radius: Vec::with_capacity(cap),
            siege_mult: Vec::with_capacity(cap),
            hits_air: Vec::with_capacity(cap),
            flags: Vec::with_capacity(cap),
            age_sec: Vec::with_capacity(cap),
            max_age_sec: Vec::with_capacity(cap),
        }
    }

    #[inline]
    pub fn len(&self) -> usize {
        self.pos_x.len()
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.pos_x.is_empty()
    }

    /// Spawns a purely visual tracer (used by Phase 0 demo mode).
    #[allow(clippy::too_many_arguments)]
    pub fn spawn(
        &mut self,
        x: f32,
        y: f32,
        z: f32,
        vx: f32,
        vy: f32,
        vz: f32,
        kind: ProjectileKind,
        team: u8,
        max_age_sec: f32,
    ) {
        self.spawn_ordnance(ProjectileSpawn {
            x,
            y,
            z,
            vx,
            vy,
            vz,
            kind,
            team,
            owner: 255,
            source_id: 0,
            damage: 0.0,
            splash_radius: 0.0,
            siege_mult: 1.0,
            hits_air: false,
            max_age_sec,
        });
    }

    pub fn spawn_ordnance(&mut self, s: ProjectileSpawn) {
        self.pos_x.push(s.x);
        self.pos_y.push(s.y);
        self.pos_z.push(s.z);
        self.prev_x.push(s.x);
        self.prev_y.push(s.y);
        self.prev_z.push(s.z);
        self.vel_x.push(s.vx);
        self.vel_y.push(s.vy);
        self.vel_z.push(s.vz);
        self.kind.push(s.kind as u8);
        self.team.push(s.team);
        self.owner.push(s.owner);
        self.source_id.push(s.source_id);
        self.damage.push(s.damage);
        self.splash_radius.push(s.splash_radius);
        self.siege_mult.push(s.siege_mult);
        self.hits_air.push(if s.hits_air { 1 } else { 0 });
        self.flags.push(PROJ_FLAG_ACTIVE);
        self.age_sec.push(0.0);
        self.max_age_sec.push(s.max_age_sec);
    }

    pub fn swap_remove(&mut self, idx: usize) {
        self.pos_x.swap_remove(idx);
        self.pos_y.swap_remove(idx);
        self.pos_z.swap_remove(idx);
        self.prev_x.swap_remove(idx);
        self.prev_y.swap_remove(idx);
        self.prev_z.swap_remove(idx);
        self.vel_x.swap_remove(idx);
        self.vel_y.swap_remove(idx);
        self.vel_z.swap_remove(idx);
        self.kind.swap_remove(idx);
        self.team.swap_remove(idx);
        self.owner.swap_remove(idx);
        self.source_id.swap_remove(idx);
        self.damage.swap_remove(idx);
        self.splash_radius.swap_remove(idx);
        self.siege_mult.swap_remove(idx);
        self.hits_air.swap_remove(idx);
        self.flags.swap_remove(idx);
        self.age_sec.swap_remove(idx);
        self.max_age_sec.swap_remove(idx);
    }
}
