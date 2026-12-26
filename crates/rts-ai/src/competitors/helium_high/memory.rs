//! Persistent FoW-compliant tactical memory for `helium_high`.
//!
//! Tracks only information observed via `BotObservation` and `hear(&[ObservedNoise])`.

use std::collections::{BTreeMap, BTreeSet};

use rts_sim::types::{BuildingKind, ProjectileKind, UnitKind};

use crate::observe::{BotObservation, ObservedNoise};

/// High-level strategic posture used for hysteresis and narration.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum StrategicMode {
    #[default]
    Opening,
    Expand,
    Defend,
    Stage,
    Push,
    AllIn,
}

/// Active assignment of an Engineer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EngRole {
    Build,
    Repair,
    CaptureDerrick,
    Salvage,
    FieldRepair,
    Retreat,
    AutoMode,
}

/// Active assignment of a Tank.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TankRole {
    MainLine,
    FlankLeft,
    FlankRight,
    Docking,
    Defend,
    Reverse,
}

/// Pending `BuildOrder` awaiting arrival / start of construction.
#[derive(Debug, Clone, Copy)]
pub struct PendingBuild {
    pub kind: BuildingKind,
    pub x: f32,
    pub z: f32,
    pub eng_id: u32,
    pub issued_tick: u32,
}

/// Remembered enemy building position (from direct sight under FoW).
#[derive(Debug, Clone, Copy)]
pub struct RememberedBuilding {
    pub id: u32,
    pub kind: BuildingKind,
    pub x: f32,
    pub z: f32,
    pub last_seen_tick: u32,
}

/// Recent enemy gunfire contact learned via `hear()`.
#[derive(Debug, Clone, Copy)]
pub struct NoiseContact {
    pub kind: ProjectileKind,
    pub x: f32,
    pub z: f32,
    pub heard_tick: u32,
}

/// Complete cross-tick memory for one `helium_high` bot slot.
#[derive(Debug, Clone, Default)]
pub struct TacticalMemory {
    pub mode: StrategicMode,
    pub mode_since_tick: u32,
    pub home_pos: Option<(f32, f32)>,
    pub enemy_base_guess: Option<(f32, f32)>,
    pub flank_sign: f32,

    pub pending_build: Option<PendingBuild>,
    pub rallied_buildings: Vec<u32>,
    pub remembered_enemy_buildings: Vec<RememberedBuilding>,
    pub noises: Vec<NoiseContact>,
    /// Recently lethal spots for Engineers `(x, z, tick)` so replacements don't loop into death.
    pub danger_zones: Vec<(f32, f32, u32)>,
    pub prev_eng_pos: BTreeMap<u32, (f32, f32)>,

    pub last_order_tick: BTreeMap<u32, u32>,
    pub eng_roles: BTreeMap<u32, EngRole>,
    pub eng_targets: BTreeMap<u32, u32>,
    pub inf_sector: BTreeMap<u32, usize>,
    pub tank_roles: BTreeMap<u32, TankRole>,
    pub docking_tanks: BTreeMap<u32, u32>,
    pub reloading_helis: BTreeSet<u32>,
    pub transport_drop: BTreeMap<u32, (f32, f32)>,
    pub prev_pos: BTreeMap<u32, (f32, f32)>,
    pub tank_facing: BTreeMap<u32, (f32, f32)>,

    pub last_tank_group_tick: u32,
    pub last_focus_tick: u32,
    pub last_inf_group_tick: u32,
    pub last_rally_pos: Option<(f32, f32)>,
    pub last_rally_refresh_tick: u32,
    pub last_eng_count: usize,
    pub last_eng_loss_tick: u32,
    pub last_arty_tick: u32,
    pub arty_save_until: u32,
    pub last_ping_tick: u32,
    pub last_ping_scrap_id: u32,
    pub last_transport_tick: u32,
    pub peak_enemy_power: f32,
    pub peak_enemy_tick: u32,
    pub seen_enemy_tank: bool,
    pub opener_helis_done: bool,
    pub is_2v2: bool,
    pub is_mech_anchor: Option<bool>,
    pub next_sector: usize,
}

impl TacticalMemory {
    /// Records gunfire noises heard by the team right before `think_observation`.
    pub fn record_noises(&mut self, tick: u32, heard: &[ObservedNoise]) {
        for n in heard {
            let heard_tick = tick.saturating_sub(n.age_ticks);
            if let Some(existing) = self
                .noises
                .iter_mut()
                .find(|c| (c.x - n.x).hypot(c.z - n.z) < 4.0 && c.kind == n.kind)
            {
                existing.x = n.x;
                existing.z = n.z;
                existing.heard_tick = heard_tick;
            } else {
                self.noises.push(NoiseContact {
                    kind: n.kind,
                    x: n.x,
                    z: n.z,
                    heard_tick,
                });
            }
        }
        // Keep only fresh noises (< 12s).
        self.noises
            .retain(|c| tick.saturating_sub(c.heard_tick) <= 240);
        if self.noises.len() > 32 {
            self.noises.sort_by_key(|c| std::cmp::Reverse(c.heard_tick));
            self.noises.truncate(32);
        }
    }

    /// Records a dangerous tile for Engineers (retreat or loss) for ~45 seconds.
    pub fn mark_danger_zone(&mut self, x: f32, z: f32, tick: u32) {
        if let Some(existing) = self
            .danger_zones
            .iter_mut()
            .find(|(dx, dz, _)| (dx - x).hypot(dz - z) < 16.0)
        {
            existing.0 = x;
            existing.1 = z;
            existing.2 = tick;
        } else {
            self.danger_zones.push((x, z, tick));
            if self.danger_zones.len() > 16 {
                self.danger_zones.sort_by_key(|z| std::cmp::Reverse(z.2));
                self.danger_zones.truncate(16);
            }
        }
    }

    /// True for the designated 2v2 Mech-First anchor (lowest `player_id` on our team).
    /// Note: both teammates share `player_id % 2` parity in 2v2, so compare against ally ID!
    #[inline]
    pub fn is_mech_slot(&self) -> bool {
        self.is_2v2 && self.is_mech_anchor.unwrap_or(false)
    }

    /// True if `(x, z)` sits inside a fresh Engineer danger zone (`< 45s`).
    #[inline]
    pub fn in_danger_zone(&self, x: f32, z: f32, tick: u32, radius: f32) -> bool {
        self.danger_zones
            .iter()
            .any(|&(dx, dz, t)| tick.saturating_sub(t) <= 900 && (dx - x).hypot(dz - z) < radius)
    }

    /// Synchronizes memory against the latest FoW-filtered observation snapshot.
    pub fn refresh(&mut self, obs: &BotObservation<'_>, player_id: u8) {
        let tick = obs.tick;
        if self.flank_sign == 0.0 {
            self.flank_sign = if player_id % 2 == 0 { 1.0 } else { -1.0 };
        }
        if self.is_mech_anchor.is_none() {
            if let Some(min_ally) = obs
                .ally_units
                .iter()
                .map(|u| u.owner)
                .chain(obs.ally_buildings.iter().map(|b| b.owner))
                .min()
            {
                self.is_2v2 = true;
                self.is_mech_anchor = Some(player_id < min_ally);
            }
        }

        self.update_home_and_enemy_guess(obs);
        self.prune_dead_units(obs);
        self.update_unit_motion(obs);
        self.update_remembered_buildings(obs);
        self.update_pending_build(obs);
        if !self.opener_helis_done {
            let has_fac = obs.my_buildings.iter().any(|b| b.kind == rts_sim::types::BuildingKind::Factory)
                || self.pending_build.is_some_and(|p| p.kind == rts_sim::types::BuildingKind::Factory);
            let has_pad = obs.my_buildings.iter().any(|b| b.kind == rts_sim::types::BuildingKind::Helipad && b.is_complete());
            let helis = obs.my_units.iter().filter(|u| u.kind == UnitKind::Helicopter).count();
            if has_fac || helis >= 2 || (has_pad && tick >= 185 * 20) {
                self.opener_helis_done = true;
            }
        }

        let cur_engs: BTreeMap<u32, (f32, f32)> = obs
            .my_units
            .iter()
            .filter(|u| u.kind == UnitKind::Engineer)
            .map(|u| (u.id, (u.x, u.z)))
            .collect();
        let lost_engs: Vec<(f32, f32)> = self
            .prev_eng_pos
            .iter()
            .filter(|(eid, _)| !cur_engs.contains_key(*eid))
            .map(|(_, &pos)| pos)
            .collect();
        for (ex, ez) in lost_engs {
            self.mark_danger_zone(ex, ez, tick);
        }
        let eng_cnt = cur_engs.len();
        if eng_cnt < self.last_eng_count {
            self.last_eng_loss_tick = tick;
        }
        self.last_eng_count = eng_cnt;
        self.prev_eng_pos = cur_engs;
        self.danger_zones.retain(|&(_, _, t)| tick.saturating_sub(t) <= 900);

        if !obs.enemy_units.is_empty() {
            let mut vis_pow = 0.0_f32;
            for e in &obs.enemy_units {
                if e.kind == UnitKind::Tank {
                    self.seen_enemy_tank = true;
                }
                vis_pow += match e.kind {
                    UnitKind::Tank => 5.4,
                    UnitKind::Helicopter => 6.2,
                    UnitKind::Infantry => if e.is_fortified() || e.is_garrisoned() { 2.2 } else { 1.25 },
                    UnitKind::Engineer => 0.0,
                };
            }
            if vis_pow >= self.peak_enemy_power || tick.saturating_sub(self.peak_enemy_tick) > 700 {
                self.peak_enemy_power = vis_pow;
                self.peak_enemy_tick = tick;
            }
        } else if self.peak_enemy_power > 0.0 && tick.saturating_sub(self.peak_enemy_tick) > 350 {
            self.peak_enemy_power *= 0.985;
        }
        // Clear stale Heli reloads if all Helipads were destroyed!
        if !obs.my_buildings.iter().any(|b| b.kind == BuildingKind::Helipad && b.is_complete()) {
            self.reloading_helis.clear();
        }
    }

    /// Returns our best home base anchor `(x, z)`.
    pub fn home(&self, obs: &BotObservation<'_>) -> (f32, f32) {
        if let Some(p) = self.home_pos {
            return p;
        }
        if let Some(b) = obs.my_buildings.first() {
            return (b.x, b.z);
        }
        if let Some(u) = obs.my_units.first() {
            return (u.x, u.z);
        }
        (obs.map_width as f32 * 0.5, obs.map_height as f32 * 0.5)
    }

    /// Returns our best estimate of the enemy base anchor `(x, z)`.
    pub fn enemy_anchor(&self, obs: &BotObservation<'_>) -> (f32, f32) {
        if let Some(b) = self
            .remembered_enemy_buildings
            .iter()
            .max_by_key(|b| b.last_seen_tick)
        {
            return (b.x, b.z);
        }
        if let Some(p) = self.enemy_base_guess {
            return p;
        }
        let (hx, hz) = self.home(obs);
        (obs.map_width as f32 - hx, obs.map_height as f32 - hz)
    }

    /// Checks whether a unit is eligible for a fresh command (prevents order spam).
    #[inline]
    pub fn ready(&self, unit_id: u32, tick: u32, cooldown_ticks: u32) -> bool {
        self.last_order_tick
            .get(&unit_id)
            .is_none_or(|&t| tick.saturating_sub(t) >= cooldown_ticks)
    }

    /// Updates home anchor and mirrored enemy base estimate from initial spawn/buildings.
    fn update_home_and_enemy_guess(&mut self, obs: &BotObservation<'_>) {
        if self.home_pos.is_none() {
            if let Some(b) = obs
                .my_buildings
                .iter()
                .find(|b| b.kind == BuildingKind::Barracks)
                .or_else(|| obs.my_buildings.first())
            {
                self.home_pos = Some((b.x, b.z));
            } else if let Some(e) = obs
                .my_units
                .iter()
                .find(|u| u.kind == UnitKind::Engineer)
                .or_else(|| obs.my_units.first())
            {
                self.home_pos = Some((e.x, e.z));
            }
        }
        if self.enemy_base_guess.is_none() {
            if let Some((hx, hz)) = self.home_pos {
                let gx = (obs.map_width as f32 - hx).clamp(16.0, obs.map_width as f32 - 16.0);
                let gz = (obs.map_height as f32 - hz).clamp(16.0, obs.map_height as f32 - 16.0);
                self.enemy_base_guess = Some((gx, gz));
            }
        }
    }

    /// Cleans out dead or completed unit state maps.
    fn prune_dead_units(&mut self, obs: &BotObservation<'_>) {
        let alive: BTreeSet<u32> = obs.my_units.iter().map(|u| u.id).collect();
        self.last_order_tick.retain(|id, _| alive.contains(id));
        self.eng_roles.retain(|id, _| alive.contains(id));
        self.eng_targets.retain(|id, _| alive.contains(id));
        self.inf_sector.retain(|id, _| alive.contains(id));
        self.tank_roles.retain(|id, _| alive.contains(id));
        self.transport_drop.retain(|id, _| alive.contains(id));
        self.prev_pos.retain(|id, _| alive.contains(id));
        self.tank_facing.retain(|id, _| alive.contains(id));

        let tick = obs.tick;
        self.docking_tanks.retain(|id, issued| {
            let Some(u) = obs.my_units.iter().find(|u| u.id == *id) else {
                return false;
            };
            if u.hp >= u.max_hp * 0.96 {
                return false;
            }
            // Never eject a slow Tank returning across a 320x320 map half-dead at 26s!
            u.is_docked() || u.is_moving() || tick.saturating_sub(*issued) < 700
        });

        self.reloading_helis.retain(|id| {
            let Some(u) = obs.my_units.iter().find(|u| u.id == *id) else {
                return false;
            };
            !(u.rocket_count >= 12 && u.hp >= u.max_hp * 0.95 && !u.is_docked())
        });

        let alive_bldgs: BTreeSet<u32> = obs.my_buildings.iter().map(|b| b.id).collect();
        self.rallied_buildings.retain(|id| alive_bldgs.contains(id));
    }

    /// Infers rough Tank hull facing vectors from position deltas for accurate reverse gear.
    fn update_unit_motion(&mut self, obs: &BotObservation<'_>) {
        for u in &obs.my_units {
            if u.kind == UnitKind::Tank {
                if let Some(&(px, pz)) = self.prev_pos.get(&u.id) {
                    let dx = u.x - px;
                    let dz = u.z - pz;
                    let d = dx.hypot(dz);
                    if d > 0.35 && self.tank_roles.get(&u.id) != Some(&TankRole::Reverse) {
                        self.tank_facing.insert(u.id, (dx / d, dz / d));
                    }
                }
            }
            self.prev_pos.insert(u.id, (u.x, u.z));
        }
    }

    /// Keeps last-seen enemy production buildings and drops ones destroyed in live sight.
    fn update_remembered_buildings(&mut self, obs: &BotObservation<'_>) {
        let tick = obs.tick;
        for b in &obs.enemy_buildings {
            if !b.kind.is_production() {
                continue;
            }
            if let Some(rem) = self.remembered_enemy_buildings.iter_mut().find(|r| r.id == b.id) {
                rem.x = b.x;
                rem.z = b.z;
                rem.last_seen_tick = tick;
            } else {
                self.remembered_enemy_buildings.push(RememberedBuilding {
                    id: b.id,
                    kind: b.kind,
                    x: b.x,
                    z: b.z,
                    last_seen_tick: tick,
                });
            }
        }
        // Remove buildings we can currently see are gone.
        self.remembered_enemy_buildings.retain(|r| {
            let visible = obs.fow_at(r.x, r.z) == rts_sim::types::FowState::Visible;
            if !visible {
                return true;
            }
            obs.enemy_buildings.iter().any(|b| b.id == r.id)
        });
    }

    /// Clears `pending_build` once construction starts, completes, times out, or Engineer dies.
    fn update_pending_build(&mut self, obs: &BotObservation<'_>) {
        let Some(pb) = self.pending_build else {
            return;
        };
        let started = obs.my_buildings.iter().any(|b| {
            b.kind == pb.kind && (b.x - pb.x).hypot(b.z - pb.z) < 3.0
        });
        let eng_alive = obs.my_units.iter().any(|u| u.id == pb.eng_id);
        let timed_out = obs.tick.saturating_sub(pb.issued_tick) > 520;
        if started || !eng_alive || timed_out {
            self.pending_build = None;
        }
    }
}
