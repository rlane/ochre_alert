//! Persistent FoW-compliant tactical memory for `helium_high`.
//!
//! Tracks only information observed via `BotObservation` and `hear(&[ObservedNoise])`.

use std::collections::{HashMap, HashSet};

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

/// Active assignment of an Infantry unit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InfRole {
    Scout,
    Spotter,
    Screen,
    Raider,
    Garrison,
    Sweep,
    Retreat,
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

/// Active assignment of a Helicopter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HeliRole {
    Recon,
    Gunship,
    Transport,
    Reload,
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
    pub prev_eng_pos: HashMap<u32, (f32, f32)>,

    pub last_order_tick: HashMap<u32, u32>,
    pub eng_roles: HashMap<u32, EngRole>,
    pub eng_targets: HashMap<u32, u32>,
    pub inf_roles: HashMap<u32, InfRole>,
    pub inf_sector: HashMap<u32, usize>,
    pub tank_roles: HashMap<u32, TankRole>,
    pub tank_aim: HashMap<u32, (f32, f32)>,
    pub heli_roles: HashMap<u32, HeliRole>,

    pub docking_tanks: HashMap<u32, u32>,
    pub reloading_helis: HashSet<u32>,
    pub transport_drop: HashMap<u32, (f32, f32)>,
    pub prev_pos: HashMap<u32, (f32, f32)>,
    pub tank_facing: HashMap<u32, (f32, f32)>,

    pub last_tank_group_tick: u32,
    pub last_focus_tick: u32,
    pub last_inf_group_tick: u32,
    pub last_rally_pos: Option<(f32, f32)>,
    pub last_rally_refresh_tick: u32,
    pub last_eng_count: usize,
    pub last_eng_loss_tick: u32,
    pub last_arty_tick: u32,
    pub arty_save_until: u32,
    pub last_arty_pos: Option<(f32, f32)>,
    pub last_smoke_tick: u32,
    pub last_ping_tick: u32,
    pub last_transport_tick: u32,
    pub last_reject_check_tick: u32,
    pub base_under_attack_tick: u32,
    pub last_seen_enemy_tick: u32,
    pub peak_enemy_power: f32,
    pub peak_enemy_tick: u32,
    pub seen_enemy_tank: bool,
    pub seen_enemy_heli: bool,
    pub last_issued_arty: bool,
    pub last_issued_smoke: bool,
    pub next_sector: usize,
    pub next_flank_slot: usize,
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

        self.update_home_and_enemy_guess(obs);
        self.prune_dead_units(obs);
        self.update_unit_motion(obs);
        self.update_remembered_buildings(obs);
        self.update_pending_build(obs);

        let cur_engs: HashMap<u32, (f32, f32)> = obs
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
            self.last_seen_enemy_tick = tick;
            let mut vis_pow = 0.0_f32;
            for e in &obs.enemy_units {
                if e.kind == UnitKind::Tank {
                    self.seen_enemy_tank = true;
                }
                if e.kind == UnitKind::Helicopter {
                    self.seen_enemy_heli = true;
                }
                vis_pow += match e.kind {
                    UnitKind::Tank => 5.4,
                    UnitKind::Helicopter => 5.8,
                    UnitKind::Infantry => 1.25,
                    UnitKind::Engineer => 0.0,
                };
            }
            if vis_pow >= self.peak_enemy_power || tick.saturating_sub(self.peak_enemy_tick) > 900 {
                self.peak_enemy_power = vis_pow;
                self.peak_enemy_tick = tick;
            }
        } else if self.peak_enemy_power > 0.0 && tick.saturating_sub(self.peak_enemy_tick) > 600 {
            self.peak_enemy_power *= 0.992;
        }

        let (hx, hz) = self.home(obs);
        let raided = obs
            .enemy_units
            .iter()
            .any(|e| e.kind != UnitKind::Engineer && (e.x - hx).hypot(e.z - hz) < 42.0);
        if raided {
            self.base_under_attack_tick = tick;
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
        let alive: HashSet<u32> = obs.my_units.iter().map(|u| u.id).collect();
        self.last_order_tick.retain(|id, _| alive.contains(id));
        self.eng_roles.retain(|id, _| alive.contains(id));
        self.eng_targets.retain(|id, _| alive.contains(id));
        self.inf_roles.retain(|id, _| alive.contains(id));
        self.inf_sector.retain(|id, _| alive.contains(id));
        self.tank_roles.retain(|id, _| alive.contains(id));
        self.tank_aim.retain(|id, _| alive.contains(id));
        self.heli_roles.retain(|id, _| alive.contains(id));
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
            u.is_docked() || tick.saturating_sub(*issued) < 520
        });

        self.reloading_helis.retain(|id| {
            let Some(u) = obs.my_units.iter().find(|u| u.id == *id) else {
                return false;
            };
            !(u.rocket_count >= 12 && u.hp >= u.max_hp * 0.95 && !u.is_docked())
        });

        let alive_bldgs: HashSet<u32> = obs.my_buildings.iter().map(|b| b.id).collect();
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
        let timed_out = obs.tick.saturating_sub(pb.issued_tick) > 380;
        if started || !eng_alive || timed_out {
            self.pending_build = None;
        }
    }
}
