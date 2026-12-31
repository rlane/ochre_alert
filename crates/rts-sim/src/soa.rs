//! Data-oriented Structure-of-Arrays (SoA) entity stores with O(1) ID lookup
//! and swap-remove compaction for 20 Hz multi-core simulation.

use std::collections::{HashMap, VecDeque};

use serde::{Deserialize, Serialize};

use crate::civilian::Look;
use crate::types::{
    BuildingKind, ProductionQueue, ProjectileKind, UnitKind, UnitOrder, BLDG_FLAG_ALIVE,
    BLDG_FLAG_UNDER_CONSTRUCTION, HELI_AUX_PASSENGERS_SHIFT, HELI_HOVER_ALTITUDE,
    HELI_LANDED_ALTITUDE, MAX_PASSENGERS, MAX_ROCKETS, PROJ_FLAG_ACTIVE, SCRAP_FLAG_ACTIVE,
    UNIT_FLAG_ALIVE,
};
use crate::vars::GameVars;

/// Declares a Structure-of-Arrays store: one `Vec` per column, all the same length.
///
/// Each column is written once, as
///
/// ```text
/// pub name: Type = value_for_a_new_row;
/// ```
///
/// and the macro generates the struct field, `with_capacity`, the spawn function, and removal.
/// To add a column, add that one line. The value can use the spawn function's arguments and any
/// `let` from its setup block.
///
/// Checkpoints store the columns by name, in the order written here. A column that a checkpoint
/// may lack (`#[serde(default)]` for one added later, `#[serde(skip)]` for one never saved) must
/// also say how to fill it after loading:
///
/// - `, missing = value` uses the same value for every row
/// - `, missing_from = other_column` copies another column
///
/// `by_id: name` adds an entity ID to row index lookup, and needs a column called `ids`.
macro_rules! soa_store {
    (
        $(#[$meta:meta])*
        pub struct $Store:ident $(by_id: $index:ident)? {
            $(
                $(#[$col_meta:meta])*
                pub $col:ident: $ty:ty = $value:expr
                    $(, missing = $missing:expr)?
                    $(, missing_from = $missing_from:ident)?;
            )*
        }

        $(#[$spawn_meta:meta])*
        pub fn $spawn:ident($($arg:ident: $arg_ty:ty),* $(,)?) { $($setup:tt)* }
    ) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Default, Serialize, Deserialize)]
        pub struct $Store {
            $( $(#[$col_meta])* pub $col: Vec<$ty>, )*
            $( #[serde(skip)] $index: HashMap<u32, usize>, )?
        }

        impl $Store {
            pub fn with_capacity(cap: usize) -> Self {
                Self {
                    $( $col: Vec::with_capacity(cap), )*
                    $( $index: HashMap::with_capacity(cap), )?
                }
            }

            $(#[$spawn_meta])*
            pub fn $spawn(&mut self, $($arg: $arg_ty),*) -> usize {
                let idx = self.len();
                $($setup)*
                $( self.$col.push($value); )*
                $( self.$index.insert(self.ids[idx], idx); )?
                idx
            }

            /// Fills the columns a loaded checkpoint did not contain.
            pub fn fill_missing_columns(&mut self) {
                $(
                    $(
                        if self.$col.len() != self.len() {
                            self.$col.resize(self.len(), $missing);
                        }
                    )?
                    $(
                        if self.$col.len() != self.len() {
                            self.$col = self.$missing_from.clone();
                        }
                    )?
                )*
            }

            fn swap_remove_row(&mut self, idx: usize) {
                $( self.$col.swap_remove(idx); )*
            }

            fn column_lens(&self) -> Vec<(&'static str, usize)> {
                vec![ $( (stringify!($col), self.$col.len()), )* ]
            }

            pub fn validate_columns(&self, store_name: &str) -> Result<(), String> {
                let lens = self.column_lens();
                let expected = lens.first().map(|(_, n)| *n).unwrap_or(0);
                for (col, len) in lens {
                    if len != expected {
                        return Err(format!(
                            "{store_name}.{col} length {len} != expected {expected}"
                        ));
                    }
                }
                Ok(())
            }
        }

        $(
            impl $Store {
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
                    self.$index.get(&entity_id).copied()
                }

                /// Restores the ID lookup and unsaved columns after loading a checkpoint.
                pub fn rebuild_index(&mut self) {
                    self.$index = self.ids.iter().enumerate().map(|(i, &id)| (id, i)).collect();
                    self.fill_missing_columns();
                }

                /// Removes row `idx` by moving the last row into its place. Returns the removed ID.
                pub fn swap_remove(&mut self, idx: usize) -> u32 {
                    let removed_id = self.ids[idx];
                    self.swap_remove_row(idx);
                    self.$index.remove(&removed_id);
                    if let Some(&moved_id) = self.ids.get(idx) {
                        self.$index.insert(moved_id, idx);
                    }
                    removed_id
                }
            }
        )?
    };
}

/// Infantry weapon mode constants for `UnitStore::bazooka_state`.
pub const BAZOOKA_STATE_RIFLE: u8 = 0;
pub const BAZOOKA_STATE_BAZOOKA: u8 = 1;
pub const BAZOOKA_STATE_PACKING: u8 = 2;

soa_store! {
    /// Contiguous SoA storage for all mobile units (Engineer, Infantry, Tank, Helicopter).
    pub struct UnitStore by_id: id_to_index {
        pub ids: u32 = spec.id;
        pub kind: u8 = spec.kind as u8;
        pub team: u8 = spec.team;
        pub owner: u8 = spec.owner;

        pub pos_x: f32 = spec.pos_x;
        pub pos_y: f32 = spec.pos_y;
        pub pos_z: f32 = spec.pos_z;
        pub vel_x: f32 = 0.0;
        pub vel_z: f32 = 0.0;

        pub hull_heading: f32 = spec.heading;
        pub turret_heading: f32 = spec.heading;

        pub hp: f32 = max_hp;
        pub max_hp: f32 = max_hp;
        pub flags: u32 = UNIT_FLAG_ALIVE | spec.extra_flags;
        pub rocket_count: u8 = spec.rocket_count;

        // Navigation and orders
        pub target_x: f32 = spec.target_x;
        pub target_z: f32 = spec.target_z;
        pub phase: f32 = spec.phase;
        pub order_queue: VecDeque<UnitOrder> = VecDeque::new();

        // Combat, stance, stealth, garrison, engineer & helipad timers
        pub weapon_cd: f32 = 0.0;
        pub secondary_cd: f32 = 0.0;
        /// Seconds until this unit has reacted to having a target, and may fire.
        #[serde(default)]
        pub reaction_sec: f32 = 0.0, missing = 0.0;
        /// Seconds since this unit last had a target.
        #[serde(default)]
        pub no_target_sec: f32 = 60.0, missing = 60.0;
        /// Infantry weapon state: `BAZOOKA_STATE_{RIFLE,BAZOOKA,PACKING}`.
        #[serde(default)]
        pub bazooka_state: u8 = 0, missing = 0;
        /// Seconds remaining before stationary Infantry deploys its bazooka (`< 0` if inactive).
        #[serde(default)]
        pub bazooka_react_sec: f32 = -1.0, missing = -1.0;
        /// Seconds accumulated during the current laser-pointer bazooka aiming lock.
        #[serde(default)]
        pub bazooka_aim_sec: f32 = 0.0, missing = 0.0;
        /// Entity ID currently painted by this unit's bazooka laser (`0` if none).
        #[serde(default)]
        pub bazooka_aim_target_id: u32 = 0, missing = 0;
        /// Seconds remaining while packing the bazooka back to rifle state.
        #[serde(default)]
        pub bazooka_pack_sec: f32 = 0.0, missing = 0.0;
        /// Seconds remaining before idle stationary bazooka Infantry auto-stows to rifle (`< 0` if inactive).
        #[serde(default)]
        pub bazooka_stow_sec: f32 = -1.0, missing = -1.0;
        /// Enemy entity ID this shooter is currently engaging via spotting (`0` if direct or none).
        #[serde(default)]
        pub spot_target_id: u32 = 0, missing = 0;
        /// Friendly spotter entity ID assigned to direct/bracket this shooter's fire (`0` if unpaired).
        #[serde(default)]
        pub bracket_spotter_id: u32 = 0, missing = 0;
        /// Per-shooter indirect lay error offset `(x, z)` in world tiles.
        #[serde(default)]
        pub lay_bias_x: f32 = 0.0, missing = 0.0;
        #[serde(default)]
        pub lay_bias_z: f32 = 0.0, missing = 0.0;
        /// Number of observed fire-correction ("bracketing") steps applied to this shooter's lay.
        #[serde(default)]
        pub bracket_steps: u8 = 0, missing = 0;
        /// Target anchor position when bracketing started/reset.
        #[serde(default)]
        pub bracket_anchor_x: f32 = 0.0, missing = 0.0;
        #[serde(default)]
        pub bracket_anchor_z: f32 = 0.0, missing = 0.0;
        /// Shooter anchor position when bracketing started/reset.
        #[serde(default)]
        pub shooter_anchor_x: f32 = spec.pos_x, missing_from = pos_x;
        #[serde(default)]
        pub shooter_anchor_z: f32 = spec.pos_z, missing_from = pos_z;
        /// Last tick this shooter received a bracket correction.
        #[serde(default)]
        pub last_bracket_tick: u32 = 0, missing = 0;
        /// Last enemy target ID this shooter engaged with direct sight (for warm direct->spotted handoff).
        #[serde(default)]
        pub last_direct_target_id: u32 = 0, missing = 0;
        /// Last tick this shooter engaged `last_direct_target_id` with direct sight.
        #[serde(default)]
        pub last_direct_tick: u32 = 0, missing = 0;
        /// Suppression meter (`0.0..=1.0`) built up by nearby enemy shots & ordnance.
        #[serde(default)]
        pub suppression: f32 = 0.0, missing = 0.0;
        /// Brief hold timer (seconds) after enemy fire before `suppression` decays.
        #[serde(default)]
        pub suppression_hold_sec: f32 = 0.0, missing = 0.0;
        /// Shells in the Tank ready rack.
        #[serde(default)]
        pub ready_rack: u8 = vars.tank.ready_rack, missing = 4;
        /// Idle non-firing accumulator (seconds) replenishing Tank `ready_rack` every `3.5 s`.
        #[serde(default)]
        pub ready_rack_refill_sec: f32 = 0.0, missing = 0.0;
        /// Seconds elapsed since this unit last took damage (Infantry passively regenerate after 10.0 s).
        #[serde(default)]
        pub time_since_damaged: f32 = 10.0, missing = 10.0;
        /// Consecutive seconds this unit has been stationary (`speed <= 0.25`, not fortifying).
        #[serde(default)]
        pub stationary_sec: f32 = 0.0, missing = 0.0;
        /// `1` after a unit has arrived at a `FormationSlot` destination (cleared on non-formation orders).
        /// Allows stopped formation Tanks to smoothly recenter turrets to forward hull facing after 3.0 s.
        #[serde(default)]
        pub formation_arrived: u8 = 0, missing = 0;
        pub fortify_timer: f32 = 0.0;
        pub fortify_target: u8 = 0; // 0 = unfortified, 1 = fortified
        pub reveal_timer: f32 = 0.0;
        pub garrison_building_id: u32 = 0;
        /// Building entity ID (`Factory` or `Helipad`) this unit is currently docked inside (`0` if not docked).
        #[serde(default)]
        pub docked_building_id: u32 = 0, missing = 0;
        /// The helicopter that this unit is a passenger of (`0` if none).
        #[serde(default)]
        pub transport_id: u32 = 0, missing = 0;
        /// Units inside this helicopter.
        #[serde(default)]
        pub passengers: Vec<u32> = Vec::new(), missing = Vec::new();
        /// How far a helicopter has come down: `0` in the air, `1` on the ground.
        #[serde(default)]
        pub landing: f32 = 0.0, missing = 0.0;
        /// Seconds until the next passenger can get in or out of this helicopter.
        #[serde(default)]
        pub door_timer: f32 = 0.0, missing = 0.0;
        /// Last combat target aim angle in radians (used to detect Helicopter retreat `> 90°` from target).
        #[serde(default)]
        pub last_combat_aim: f32 = spec.heading, missing = 0.0;
        /// `1` while a Helicopter is executing a retreat Move/Formation order (`> 90°` away from combat target),
        /// releasing nose-lock so it turns forward and flees at full `10.5` speed.
        #[serde(default)]
        pub heli_retreat_mode: u8 = 0, missing = 0;
        /// [`crate::types::KillCause`] of the last damage this unit took (`0` = none yet).
        #[serde(default)]
        pub last_hit_cause: u8 = 0, missing = 0;
        /// Team that dealt the last damage this unit took (`NEUTRAL_ID` = none yet).
        #[serde(default)]
        pub last_hit_team: u8 = crate::types::NEUTRAL_ID, missing = crate::types::NEUTRAL_ID;
        pub auto_repair: u8 = 0;
        pub auto_reclaim: u8 = 0;
        pub reclaim_center_x: f32 = spec.pos_x;
        pub reclaim_center_z: f32 = spec.pos_z;
        pub reclaim_radius: f32 = 24.0;
        pub salvage_progress: f32 = 0.0;
        pub reload_progress: f32 = 0.0;

        // Pathing & steering telemetry / crowd-arrival tracking
        #[serde(default)]
        pub prev_heading_delta: f32 = 0.0, missing = 0.0;
        #[serde(default)]
        pub heading_flip_ticks: u8 = 0, missing = 0;
        #[serde(default)]
        pub progress_anchor_x: f32 = spec.pos_x, missing_from = pos_x;
        #[serde(default)]
        pub progress_anchor_z: f32 = spec.pos_z, missing_from = pos_z;
        #[serde(default)]
        pub stuck_ticks: u16 = 0, missing = 0;
        /// Closest the unit has been to its goal, and how long ago, see `detect_circling`.
        #[serde(default)]
        pub closest_to_goal: f32 = f32::MAX, missing = f32::MAX;
        #[serde(default)]
        pub circling_ticks: u16 = 0, missing = 0;
        /// Ticks since this unit last acquired/engaged a combat target (Tanks center turret at >= 100 ticks / 5.0 s).
        #[serde(default)]
        pub no_target_ticks: u16 = 100, missing = 100;

        // Transient continuous per-tick motion telemetry (not serialized into checkpoints; resettable)
        #[serde(skip)]
        pub motion_start_x: f32 = spec.pos_x, missing_from = pos_x;
        #[serde(skip)]
        pub motion_start_z: f32 = spec.pos_z, missing_from = pos_z;
        #[serde(skip)]
        pub motion_arc_len: f32 = 0.0, missing = 0.0;
        #[serde(skip)]
        pub heading_hist: [f32; 10] = [0.0; 10], missing = [0.0; 10];
        #[serde(skip)]
        pub heading_hist_len: u8 = 0, missing = 0;
        #[serde(skip)]
        pub heading_hist_head: u8 = 0, missing = 0;
        #[serde(skip)]
        pub on_bridge: u8 = 0, missing = 0;
        #[serde(skip)]
        pub bridge_entry_x: f32 = spec.pos_x, missing_from = pos_x;
        #[serde(skip)]
        pub bridge_entry_z: f32 = spec.pos_z, missing_from = pos_z;
        /// The way that steering chose last, as a unit vector. Units don't change it lightly.
        #[serde(default)]
        pub steer_x: f32 = 0.0, missing = 0.0;
        #[serde(default)]
        pub steer_z: f32 = 0.0, missing = 0.0;
        /// The velocity that the unit would like to have if nobody was in the way. Idle allies
        /// step aside for it.
        #[serde(default)]
        pub want_x: f32 = 0.0, missing = 0.0;
        #[serde(default)]
        pub want_z: f32 = 0.0, missing = 0.0;
        /// 0 for a unit under orders. One that makes way has one more than whom it does that for.
        #[serde(default)]
        pub way_rank: u8 = 0, missing = 0;
        /// Ticks since an idle unit last had to make way.
        #[serde(default)]
        pub calm_ticks: u8 = 0, missing = 0;
        /// Where an idle unit belongs, and returns to after it has made way.
        #[serde(default)]
        pub post_x: f32 = spec.pos_x, missing_from = pos_x;
        #[serde(default)]
        pub post_z: f32 = spec.pos_z, missing_from = pos_z;
        #[serde(default)]
        pub post_heading: f32 = spec.heading, missing_from = hull_heading;
    }

    pub fn spawn(vars: &GameVars, spec: UnitSpawn) {
        let max_hp = vars.unit(spec.kind).max_hp;
    }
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
    /// Whether unit `i` is a helicopter in the air. One on the ground is a target like a tank.
    #[inline]
    pub fn is_airborne(&self, i: usize) -> bool {
        self.kind[i] == UnitKind::Helicopter as u8 && self.landing[i] < 1.0
    }

    /// The height of helicopter `i` over ground of height `ground_y`.
    #[inline]
    pub(crate) fn flight_altitude(&self, i: usize, ground_y: f32, time_sec: f32) -> f32 {
        let hover =
            ground_y.max(0.0) + HELI_HOVER_ALTITUDE + 0.22 * (time_sec * 2.4 + self.phase[i]).sin();
        let landing = self.landing[i];
        if landing <= 0.0 {
            hover
        } else {
            hover + (ground_y.max(0.0) + HELI_LANDED_ALTITUDE - hover) * landing
        }
    }

    /// Kind-specific byte shown to clients: fortify progress (`0..=255`) for Infantry, rockets
    /// left and passengers for Helicopters: see [`split_heli_aux`](crate::types::split_heli_aux).
    pub fn aux_byte(&self, vars: &GameVars, i: usize) -> u8 {
        if self.kind[i] != UnitKind::Infantry as u8 {
            let passengers = self.passengers[i].len().min(MAX_PASSENGERS as usize) as u8;
            return self.rocket_count[i].min(MAX_ROCKETS)
                | (passengers << HELI_AUX_PASSENGERS_SHIFT);
        }
        let flags = self.flags[i];
        let progress = if (flags & crate::types::UNIT_FLAG_FORTIFYING) != 0 {
            if self.fortify_target[i] == 1 {
                1.0 - self.fortify_timer[i] / vars.infantry.fortify_time
            } else {
                self.fortify_timer[i] / vars.infantry.unfortify_time
            }
        } else if (flags & crate::types::UNIT_FLAG_FORTIFIED) != 0 {
            1.0
        } else {
            0.0
        };
        (progress.clamp(0.0, 1.0) * 255.0).round() as u8
    }
}

impl BuildingStore {
    /// Gives a civilian building its model, and with that its footprint.
    pub fn set_look(&mut self, i: usize, look: Look) {
        let Some(kind) = BuildingKind::from_u8(self.kind[i]) else {
            return;
        };
        self.look[i] = look.0;
        (self.footprint_x[i], self.footprint_z[i]) = look.footprint(kind);
    }
}

soa_store! {
    /// Contiguous SoA storage for production structures and destructible civilian buildings.
    pub struct BuildingStore by_id: id_to_index {
        pub ids: u32 = id;
        pub kind: u8 = kind as u8;
        pub team: u8 = team;
        pub owner: u8 = owner;
        pub pos_x: f32 = pos_x;
        pub pos_y: f32 = pos_y;
        pub pos_z: f32 = pos_z;
        pub hp: f32 = max_hp * clamped_progress.clamp(0.05, 1.0);
        pub max_hp: f32 = max_hp;
        pub build_progress: f32 = clamped_progress;
        pub garrison_count: u8 = 0;
        pub flags: u16 = flags;
        pub footprint_x: u8 = fx;
        pub footprint_z: u8 = fz;
        /// Model of a civilian building: see [`crate::civilian::Look`].
        #[serde(default)]
        pub look: u8 = 0, missing = 0;
        pub queue: ProductionQueue = ProductionQueue {
            items: Vec::new(),
            progress_sec: 0.0,
            rally_x: default_rally_x,
            rally_z: pos_z,
            has_custom_rally: false,
        };
        pub garrison_units: Vec<u32> = Vec::new();
        pub reloading_heli_id: u32 = 0;
        pub engineers_working: u8 = 0;
        /// Seconds since the building last took damage, counted up to 60.
        #[serde(default)]
        pub time_since_damaged: f32 = 60.0, missing = 60.0;
        /// Team currently channeling capture on an `OilDerrick` (`NEUTRAL_ID` = 255 = none).
        #[serde(default)]
        pub capture_team: u8 = crate::types::NEUTRAL_ID, missing = crate::types::NEUTRAL_ID;
        /// Normalized capture progress (`0.0..=1.0`) for `capture_team` on an `OilDerrick`.
        #[serde(default)]
        pub capture_progress: f32 = 0.0, missing = 0.0;
        /// Ticks remaining before abandoned capture progress begins decaying back to `0.0`.
        #[serde(default)]
        pub capture_hold_ticks: u16 = 0, missing = 0;
    }

    #[allow(clippy::too_many_arguments)]
    pub fn spawn(
        vars: &GameVars,
        id: u32,
        kind: BuildingKind,
        team: u8,
        owner: u8,
        pos_x: f32,
        pos_y: f32,
        pos_z: f32,
        build_progress: f32,
        extra_flags: u16,
    ) {
        let max_hp = vars.building(kind).max_hp;
        let (fx, fz) = kind.footprint();
        let clamped_progress = build_progress.clamp(0.0, 1.0);
        let mut flags = BLDG_FLAG_ALIVE | extra_flags;
        if clamped_progress < 1.0 {
            flags |= BLDG_FLAG_UNDER_CONSTRUCTION;
        }
        let door_dir = if team == 1 { -1.0_f32 } else { 1.0_f32 };
        let default_rally_x = match kind {
            BuildingKind::Barracks => pos_x + door_dir * 3.6,
            BuildingKind::Factory => pos_x + door_dir * 5.0,
            _ => pos_x + door_dir * ((fx as f32) * 0.5 + 1.8),
        };
    }
}

soa_store! {
    /// Contiguous SoA storage for salvageable battlefield scrap piles (unit wreckage).
    pub struct ScrapStore by_id: id_to_index {
        pub ids: u32 = id;
        pub pos_x: f32 = pos_x;
        pub pos_y: f32 = pos_y;
        pub pos_z: f32 = pos_z;
        pub rotation: f32 = rotation;
        pub credit_value: u16 = credit_value;
        pub source_kind: u8 = source_kind as u8;
        pub flags: u8 = SCRAP_FLAG_ACTIVE;
    }

    #[allow(clippy::too_many_arguments)]
    pub fn spawn(
        id: u32,
        pos_x: f32,
        pos_y: f32,
        pos_z: f32,
        rotation: f32,
        source_kind: UnitKind,
        credit_value: u16,
    ) {}
}

soa_store! {
    /// Contiguous SoA storage for active physical ordnance and short-lived tracers.
    pub struct ProjectileStore {
        pub pos_x: f32 = s.x;
        pub pos_y: f32 = s.y;
        pub pos_z: f32 = s.z;
        pub prev_x: f32 = s.x;
        pub prev_y: f32 = s.y;
        pub prev_z: f32 = s.z;
        pub vel_x: f32 = s.vx;
        pub vel_y: f32 = s.vy;
        pub vel_z: f32 = s.vz;
        pub kind: u8 = s.kind as u8;
        pub team: u8 = s.team;
        pub owner: u8 = s.owner;
        pub source_id: u32 = s.source_id;
        pub damage: f32 = s.damage;
        pub splash_radius: f32 = s.splash_radius;
        pub siege_mult: f32 = s.siege_mult;
        pub hits_air: u8 = if s.hits_air { 1 } else { 0 };
        pub flags: u16 = PROJ_FLAG_ACTIVE;
        pub age_sec: f32 = 0.0;
        pub max_age_sec: f32 = s.max_age_sec;
        /// The teams that have seen it (bit `t` = team `t`). Its own always has.
        #[serde(default)]
        pub seen_by: u32 = 1_u32.checked_shl(u32::from(s.team)).unwrap_or(0), missing = u32::MAX;
        /// Intended target entity ID when launched (0 if untargeted / legacy checkpoint).
        #[serde(default)]
        pub target_id: u32 = 0, missing = 0;
    }

    pub fn spawn_ordnance(s: ProjectileSpawn) {}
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
    #[inline]
    pub fn len(&self) -> usize {
        self.pos_x.len()
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.pos_x.is_empty()
    }

    /// Removes row `idx` by moving the last row into its place.
    pub fn swap_remove(&mut self, idx: usize) {
        self.swap_remove_row(idx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vars::defaults;

    fn units() -> UnitStore {
        let mut store = UnitStore::default();
        for id in [10, 11, 12] {
            store.spawn(
                defaults(),
                UnitSpawn {
                    id,
                    kind: UnitKind::Tank,
                    team: 0,
                    owner: 0,
                    pos_x: id as f32,
                    pos_y: 0.0,
                    pos_z: -(id as f32),
                    heading: 0.5,
                    target_x: 0.0,
                    target_z: 0.0,
                    rocket_count: 0,
                    extra_flags: 0,
                    phase: 0.0,
                },
            );
        }
        store
    }

    fn buildings() -> BuildingStore {
        let mut store = BuildingStore::default();
        for id in [10, 11, 12] {
            store.spawn(
                defaults(),
                id,
                BuildingKind::Factory,
                0,
                0,
                id as f32,
                0.0,
                0.0,
                1.0,
                0,
            );
        }
        store
    }

    fn scrap() -> ScrapStore {
        let mut store = ScrapStore::default();
        for id in [10, 11, 12] {
            store.spawn(id, id as f32, 0.0, 0.0, 0.0, UnitKind::Tank, 200);
        }
        store
    }

    fn projectiles() -> ProjectileStore {
        let mut store = ProjectileStore::default();
        for i in 0..3 {
            let x = i as f32;
            store.spawn_ordnance(ProjectileSpawn {
                x,
                y: 0.0,
                z: 0.0,
                vx: 0.0,
                vy: 0.0,
                vz: 0.0,
                kind: ProjectileKind::TankShell,
                team: 0,
                owner: 0,
                source_id: 0,
                damage: 0.0,
                splash_radius: 0.0,
                siege_mult: 1.0,
                hits_air: false,
                max_age_sec: 1.0,
            });
        }
        store
    }

    fn assert_lens(lens: Vec<(&'static str, usize)>, expected: usize) {
        for (name, len) in lens {
            assert_eq!(len, expected, "column `{name}` has the wrong length");
        }
    }

    #[test]
    fn swap_remove_keeps_ids_pointing_at_their_rows() {
        let mut store = units();
        assert_eq!(store.swap_remove(0), 10);
        assert_lens(store.column_lens(), 2);
        assert_eq!(store.index_of(10), None);
        assert_eq!(store.index_of(12), Some(0));
        assert_eq!(store.pos_x[0], 12.0);

        // Removing the last row moves nothing.
        assert_eq!(store.swap_remove(1), 11);
        assert_eq!(store.index_of(11), None);
        assert_eq!(store.index_of(12), Some(0));
    }

    /// Loads each store from JSON with one column removed at a time. A checkpoint that is
    /// accepted must end up with every column filled; this fails for a `#[serde(default)]` or
    /// `#[serde(skip)]` column declared without `missing` or `missing_from`.
    macro_rules! check_missing_columns {
        ($store:expr, $Store:ty) => {{
            let full = serde_json::to_value($store).unwrap();
            let names: Vec<String> = full.as_object().unwrap().keys().cloned().collect();
            for name in std::iter::once(None).chain(names.iter().map(Some)) {
                let mut json = full.clone();
                if let Some(name) = name {
                    json.as_object_mut().unwrap().remove(name);
                }
                if let Ok(mut store) = serde_json::from_value::<$Store>(json) {
                    store.fill_missing_columns();
                    assert_lens(store.column_lens(), 3);
                } else {
                    assert!(name.is_some(), "a complete store did not load");
                }
            }
        }};
    }

    #[test]
    fn loading_fills_every_column_a_checkpoint_may_lack() {
        check_missing_columns!(units(), UnitStore);
        check_missing_columns!(buildings(), BuildingStore);
        check_missing_columns!(scrap(), ScrapStore);
        check_missing_columns!(projectiles(), ProjectileStore);
    }
}
