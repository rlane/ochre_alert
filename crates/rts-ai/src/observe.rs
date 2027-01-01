//! Strict Fog-of-War-filtered world observation for `rts-ai` bots.
//!
//! Bots NEVER read hidden enemy units, unrevealed stealthed Infantry, hidden scrap,
//! or changes to civilian garrisons that their team has not seen. The exact same
//! `BotObservation` can be built from an in-process `&rts_sim::World` (server AI backfill /
//! WASM offline skirmish) or from a remote client's `ClientViewState` + `TerrainGrid` (`rts-soak`).

use rts_sim::vars::{DefaultStats};
use rts_sim::types::{
    BuildingKind, FowState, MapPingKind, ProjectileKind, SmokeCloud, UnitKind, BLDG_FLAG_ALIVE,
    BLDG_FLAG_CAPTURING, BLDG_FLAG_PRODUCING, BLDG_FLAG_RELOADING_HELI, BLDG_FLAG_REPAIRING_UNIT,
    BLDG_FLAG_UNDER_CONSTRUCTION, MAP_PING_DURATION_TICKS, NEUTRAL_ID, UNIT_FLAG_ALIVE,
    UNIT_FLAG_BAZOOKA_MODE, UNIT_FLAG_DOCKED, UNIT_FLAG_FORTIFIED, UNIT_FLAG_FORTIFYING,
    UNIT_FLAG_GARRISONED, UNIT_FLAG_HOLD_FIRE, UNIT_FLAG_LOF_BLOCKED, UNIT_FLAG_LOW_AMMO,
    UNIT_FLAG_MOVING, UNIT_FLAG_SHOOTING, UNIT_FLAG_SUPPRESSED, UNIT_FLAG_WORKING,
};
use rts_sim::{TerrainGrid, World};

/// FoW-visible unit record exposed to the AI planner.
#[derive(Debug, Clone, Copy)]
pub struct ObservedUnit {
    pub id: u32,
    pub kind: UnitKind,
    pub team: u8,
    pub owner: u8,
    pub x: f32,
    pub z: f32,
    pub hp: f32,
    pub max_hp: f32,
    pub flags: u32,
    pub rocket_count: u8,
    /// How many units are inside this helicopter of the own team. Always 0 for enemies.
    pub passengers: u8,
    /// True if this unit currently has an active order (when known, e.g. own units).
    pub is_busy: bool,
    /// True if Engineer auto-repair / auto-reclaim has been enabled.
    pub auto_mode_enabled: bool,
}

impl ObservedUnit {
    #[inline]
    pub fn is_fortified(&self) -> bool {
        (self.flags & UNIT_FLAG_FORTIFIED) != 0
    }

    #[inline]
    pub fn is_fortifying(&self) -> bool {
        (self.flags & UNIT_FLAG_FORTIFYING) != 0
    }

    #[inline]
    pub fn is_garrisoned(&self) -> bool {
        (self.flags & UNIT_FLAG_GARRISONED) != 0
    }

    #[inline]
    pub fn is_moving(&self) -> bool {
        (self.flags & UNIT_FLAG_MOVING) != 0
    }

    #[inline]
    pub fn is_working(&self) -> bool {
        (self.flags & UNIT_FLAG_WORKING) != 0
    }

    #[inline]
    pub fn is_shooting(&self) -> bool {
        (self.flags & UNIT_FLAG_SHOOTING) != 0
    }

    #[inline]
    pub fn is_low_ammo(&self) -> bool {
        (self.flags & UNIT_FLAG_LOW_AMMO) != 0
    }

    #[inline]
    pub fn is_hold_fire(&self) -> bool {
        (self.flags & UNIT_FLAG_HOLD_FIRE) != 0
    }

    #[inline]
    pub fn is_lof_blocked(&self) -> bool {
        (self.flags & UNIT_FLAG_LOF_BLOCKED) != 0
    }

    #[inline]
    pub fn is_docked(&self) -> bool {
        (self.flags & UNIT_FLAG_DOCKED) != 0
    }

    #[inline]
    pub fn is_suppressed(&self) -> bool {
        (self.flags & UNIT_FLAG_SUPPRESSED) != 0
    }

    #[inline]
    pub fn is_bazooka_mode(&self) -> bool {
        (self.flags & UNIT_FLAG_BAZOOKA_MODE) != 0
    }
}

/// FoW-visible (or explored-shroud) building record exposed to the AI planner.
#[derive(Debug, Clone, Copy)]
pub struct ObservedBuilding {
    pub id: u32,
    pub kind: BuildingKind,
    pub team: u8,
    pub owner: u8,
    pub x: f32,
    pub z: f32,
    pub hp: f32,
    pub max_hp: f32,
    pub build_progress: f32,
    /// Civilian buildings: size of the garrison, whose side is `team`, as last seen by the own team.
    /// Oil Derricks: the team that is capturing it, or `NEUTRAL_ID`. Always 0 for enemy production.
    pub garrison_count: u8,
    pub flags: u16,
    pub footprint_x: u8,
    pub footprint_z: u8,
    /// Number of units currently queued in this building (own buildings only).
    pub queue_len: usize,
}

/// Activity humans cannot see on enemy buildings (mirrors `BuildingView::as_seen_by_enemy`).
const ENEMY_HIDDEN_BLDG_FLAGS: u16 =
    BLDG_FLAG_PRODUCING | BLDG_FLAG_RELOADING_HELI | BLDG_FLAG_REPAIRING_UNIT;

impl ObservedBuilding {
    #[inline]
    pub fn is_complete(&self) -> bool {
        (self.flags & BLDG_FLAG_UNDER_CONSTRUCTION) == 0 && self.build_progress >= 0.999
    }

    #[inline]
    pub fn is_reloading_heli(&self) -> bool {
        (self.flags & BLDG_FLAG_RELOADING_HELI) != 0
    }

    #[inline]
    pub fn is_damaged(&self) -> bool {
        self.is_complete() && self.hp < self.max_hp * 0.94
    }

    #[inline]
    pub fn is_capturing(&self) -> bool {
        (self.flags & BLDG_FLAG_CAPTURING) != 0
    }

    #[inline]
    pub fn is_repairing_unit(&self) -> bool {
        (self.flags & BLDG_FLAG_REPAIRING_UNIT) != 0
    }
}

/// FoW-visible scrap pile record.
#[derive(Debug, Clone, Copy)]
pub struct ObservedScrap {
    pub id: u32,
    pub x: f32,
    pub z: f32,
    pub credit_value: u16,
}

/// Active team-visible tactical map ping observed by AI bots.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ObservedMapPing {
    pub player_id: u8,
    pub kind: MapPingKind,
    pub x: f32,
    pub z: f32,
    pub tick: u32,
    pub age_ticks: u32,
}

/// Gunfire of an enemy that the bot's team heard within the last 1.5 seconds, but could not see.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ObservedNoise {
    pub kind: ProjectileKind,
    /// Exactly where the shooter was.
    pub x: f32,
    pub z: f32,
    pub age_ticks: u32,
}

impl ObservedNoise {
    pub fn all_from_world(world: &World, team_id: u8) -> Vec<Self> {
        world
            .noises_heard_by(team_id)
            .map(|noise| Self {
                kind: noise.kind,
                x: noise.x,
                z: noise.z,
                age_ticks: world.tick.saturating_sub(noise.tick),
            })
            .collect()
    }
}

/// Own player economy & cap state.
#[derive(Debug, Clone, Copy, Default)]
pub struct ObservedEconomy {
    pub credits: f32,
    pub unit_count: u16,
    pub unit_cap: u16,
    pub engineer_respawn_timer: f32,
    pub artillery_cooldown_sec: f32,
    pub smoke_cooldown_sec: f32,
    pub passive_income_per_sec: f32,
}

/// Complete, strictly FoW-compliant observation snapshot for a single bot slot.
pub struct BotObservation<'a> {
    pub tick: u32,
    pub player_id: u8,
    pub team_id: u8,
    pub team_count: u8,
    pub map_width: u32,
    pub map_height: u32,
    pub terrain: &'a TerrainGrid,
    /// Team FoW grid (`0=Unexplored`, `1=Shroud`, `2=Visible`), either tile-res or coarse.
    pub fow_grid: &'a [u8],
    pub fow_w: usize,
    pub fow_h: usize,
    pub economy: ObservedEconomy,
    pub my_units: Vec<ObservedUnit>,
    pub ally_units: Vec<ObservedUnit>,
    pub enemy_units: Vec<ObservedUnit>,
    pub my_buildings: Vec<ObservedBuilding>,
    pub ally_buildings: Vec<ObservedBuilding>,
    pub enemy_buildings: Vec<ObservedBuilding>,
    pub civilian_buildings: Vec<ObservedBuilding>,
    /// Indestructible Neutral/Team-owned Oil Derricks (secondary economic objectives).
    pub oil_derricks: Vec<ObservedBuilding>,
    pub visible_scrap: Vec<ObservedScrap>,
    /// FoW-filtered active battlefield smoke clouds (explored/visible cells only).
    pub smoke_clouds: Vec<SmokeCloud>,
    /// Active team-only tactical map pings (`p.team_id == team_id`, strictly never enemy pings!).
    pub team_pings: Vec<ObservedMapPing>,
}

impl<'a> BotObservation<'a> {
    /// Current weighted supply used (live owned units + queued production).
    /// Matches `World::player_supply_used` (Engineer=1, Infantry=1, Tank=3, Helicopter=4).
    #[inline]
    pub fn effective_supply_used(&self) -> usize {
        let live: usize = self
            .my_units
            .iter()
            .map(|u| u.kind.supply_cost() as usize)
            .sum();
        let queued: usize = self
            .my_buildings
            .iter()
            .map(|b| {
                let per_item = match b.kind {
                    BuildingKind::Factory => UnitKind::Tank.supply_cost() as usize,
                    BuildingKind::Helipad => UnitKind::Helicopter.supply_cost() as usize,
                    _ => UnitKind::Infantry.supply_cost() as usize,
                };
                b.queue_len * per_item
            })
            .sum();
        (self.economy.unit_count as usize).max(live + queued)
    }

    /// Remaining weighted supply headroom before reaching `economy.unit_cap`.
    #[inline]
    pub fn remaining_supply(&self) -> usize {
        (self.economy.unit_cap as usize).saturating_sub(self.effective_supply_used())
    }

    /// Queries this team's FoW state at world coordinates `(x, z)`.
    #[inline]
    pub fn fow_at(&self, x: f32, z: f32) -> FowState {
        if self.fow_w == 0 || self.fow_h == 0 || self.fow_grid.len() < self.fow_w * self.fow_h {
            return FowState::Unexplored;
        }
        let fx = ((x / (self.map_width.max(1) as f32)) * (self.fow_w as f32)).floor() as isize;
        let fz = ((z / (self.map_height.max(1) as f32)) * (self.fow_h as f32)).floor() as isize;
        let gx = fx.clamp(0, self.fow_w as isize - 1) as usize;
        let gz = fz.clamp(0, self.fow_h as isize - 1) as usize;
        match self.fow_grid[gz * self.fow_w + gx] {
            2 => FowState::Visible,
            1 => FowState::Shroud,
            _ => FowState::Unexplored,
        }
    }

    /// Strictly FoW-fair passability check: uses ONLY static terrain passability
    /// (`cells`, `river_sdf`, `bridges`) and currently observed buildings, NEVER
    /// touching `terrain.building_occ` (which could contain hidden enemy structures).
    #[inline]
    pub fn is_fair_passable(&self, kind: UnitKind, x: f32, z: f32) -> bool {
        if !self.terrain.is_terrain_passable(kind, x, z) {
            return false;
        }
        if kind.is_air() {
            return true;
        }
        let ur = kind.radius() + 0.15;
        let check_b = |b: &ObservedBuilding| -> bool {
            let hx = (b.footprint_x as f32) * 0.5 + ur;
            let hz = (b.footprint_z as f32) * 0.5 + ur;
            (x - b.x).abs() < hx && (z - b.z).abs() < hz
        };
        !self.my_buildings.iter().any(check_b)
            && !self.ally_buildings.iter().any(check_b)
            && !self.enemy_buildings.iter().any(check_b)
            && !self.civilian_buildings.iter().any(check_b)
    }

    /// Strictly FoW-fair nearest passable tile search (replaces `TerrainGrid::find_nearest_passable`
    /// so bots never inspect `terrain.building_occ`).
    pub fn find_nearest_fair_passable(
        &self,
        kind: UnitKind,
        x: f32,
        z: f32,
        max_radius: i32,
    ) -> (f32, f32) {
        let cx = x.clamp(2.0, self.map_width as f32 - 2.0);
        let cz = z.clamp(2.0, self.map_height as f32 - 2.0);
        if self.is_fair_passable(kind, cx, cz) {
            return (cx, cz);
        }
        let base_x = cx.floor() as i32;
        let base_z = cz.floor() as i32;
        for r in 1..=max_radius {
            for dz in -r..=r {
                for dx in -r..=r {
                    if dx.abs() != r && dz.abs() != r {
                        continue;
                    }
                    let tx = (base_x + dx) as f32 + 0.5;
                    let tz = (base_z + dz) as f32 + 0.5;
                    if self.is_fair_passable(kind, tx, tz) {
                        return (tx, tz);
                    }
                }
            }
        }
        (cx, cz)
    }

    /// Builds a strictly FoW-filtered observation directly from an authoritative `&World`.
    pub fn from_world(world: &'a World, player_id: u8, team_id: u8) -> Self {
        let (fow_w, fow_h) = world.fow_grid_dims();
        let fow_grid = world.team_fow_grid(team_id).unwrap_or(&[]);

        let economy = world
            .player_state(player_id)
            .map(|ps| ObservedEconomy {
                credits: ps.credits,
                unit_count: world.player_supply_used(player_id).min(u16::MAX as u32) as u16,
                unit_cap: world.player_unit_cap(player_id).min(u16::MAX as u32) as u16,
                engineer_respawn_timer: ps.engineer_respawn_timer,
                artillery_cooldown_sec: ps.artillery_cooldown_sec,
                smoke_cooldown_sec: ps.smoke_cooldown_sec,
                passive_income_per_sec: ps.passive_income_per_sec,
            })
            .unwrap_or_default();

        let u = &world.units;
        // Room for most armies without growing step by step.
        let capacity = u.len().min(64);
        let mut my_units = Vec::with_capacity(capacity);
        let mut ally_units = Vec::with_capacity(capacity);
        let mut enemy_units = Vec::with_capacity(capacity);

        for i in 0..u.len() {
            if (u.flags[i] & UNIT_FLAG_ALIVE) == 0 {
                continue;
            }
            let u_team = u.team[i];
            let u_owner = u.owner[i];
            if u_team != team_id && !world.is_unit_visible_to_team(i, team_id) {
                // STRICT ANTI-MAPHACK: skip hidden / unrevealed stealthed enemy units!
                continue;
            }
            let Some(kind) = UnitKind::from_u8(u.kind[i]) else {
                continue;
            };
            let is_mine = u_owner == player_id;
            let obs_u = ObservedUnit {
                id: u.ids[i],
                kind,
                team: u_team,
                owner: u_owner,
                x: u.pos_x[i],
                z: u.pos_z[i],
                hp: u.hp[i],
                max_hp: u.max_hp[i],
                flags: u.flags[i],
                rocket_count: if kind == UnitKind::Helicopter {
                    u.rocket_count[i]
                } else {
                    0
                },
                passengers: if u_team == team_id {
                    u.passengers[i].len() as u8
                } else {
                    0
                },
                is_busy: is_mine && (!u.order_queue[i].is_empty() || (u.flags[i] & UNIT_FLAG_WORKING) != 0),
                auto_mode_enabled: is_mine && (u.auto_repair[i] != 0 || u.auto_reclaim[i] != 0),
            };
            if is_mine {
                my_units.push(obs_u);
            } else if u_team == team_id {
                ally_units.push(obs_u);
            } else {
                enemy_units.push(obs_u);
            }
        }

        let mut my_buildings = Vec::new();
        let mut ally_buildings = Vec::new();
        let mut enemy_buildings = Vec::new();
        let mut civilian_buildings = Vec::new();
        let mut oil_derricks = Vec::new();

        let b = &world.buildings;
        for i in 0..b.len() {
            if (b.flags[i] & BLDG_FLAG_ALIVE) == 0 {
                continue;
            }
            let Some(kind) = BuildingKind::from_u8(b.kind[i]) else {
                continue;
            };
            let b_team = b.team[i];
            let b_owner = b.owner[i];
            if b_team != team_id && !world.is_building_visible_to_team(i, team_id) {
                continue;
            }
            let is_mine = b_owner == player_id;
            let is_friendly = b_team == team_id;
            let is_civ = kind.is_civilian();
            let is_derrick = kind == BuildingKind::OilDerrick;

            // Civilian buildings show what a human would see: who is inside now, or was when last seen.
            // For OilDerrick, match the WASM/wire ABI (capture_progress in build_progress,
            // capture_team in garrison_count, BLDG_FLAG_CAPTURING when visible/owned).
            let (masked_team, masked_owner, masked_garrison, obs_progress, obs_flags) = if is_derrick
            {
                let live_vis = is_friendly
                    || world.fow.state_at(team_id, b.pos_x[i], b.pos_z[i]) == FowState::Visible;
                let active_cap =
                    live_vis && b.capture_team[i] != NEUTRAL_ID && b.capture_progress[i] > 0.0;
                if active_cap {
                    (
                        b_team,
                        b_owner,
                        b.capture_team[i],
                        b.capture_progress[i],
                        b.flags[i] | BLDG_FLAG_CAPTURING,
                    )
                } else {
                    (
                        b_team,
                        b_owner,
                        NEUTRAL_ID,
                        1.0,
                        b.flags[i] & !BLDG_FLAG_CAPTURING,
                    )
                }
            } else if is_civ {
                let view = world.building_view_for(i, team_id);
                (view.team, view.owner, view.detail, view.progress, view.flags)
            } else if !is_friendly {
                (b_team, b_owner, 0, b.build_progress[i], b.flags[i] & !ENEMY_HIDDEN_BLDG_FLAGS)
            } else {
                (
                    b_team,
                    b_owner,
                    b.garrison_count[i],
                    b.build_progress[i],
                    b.flags[i],
                )
            };

            let obs_b = ObservedBuilding {
                id: b.ids[i],
                kind,
                team: masked_team,
                owner: masked_owner,
                x: b.pos_x[i],
                z: b.pos_z[i],
                hp: b.hp[i],
                max_hp: b.max_hp[i],
                build_progress: obs_progress,
                garrison_count: masked_garrison,
                flags: obs_flags,
                footprint_x: b.footprint_x[i],
                footprint_z: b.footprint_z[i],
                queue_len: if is_mine && !is_derrick {
                    b.queue[i].items.len()
                } else {
                    0
                },
            };

            if is_derrick {
                oil_derricks.push(obs_b);
            } else if is_civ {
                civilian_buildings.push(obs_b);
            } else if is_mine {
                my_buildings.push(obs_b);
            } else if is_friendly {
                ally_buildings.push(obs_b);
            } else {
                enemy_buildings.push(obs_b);
            }
        }

        let mut visible_scrap = Vec::new();
        let s = &world.scrap;
        for i in 0..s.len() {
            if !world.is_scrap_visible_to_team(i, team_id) {
                continue;
            }
            visible_scrap.push(ObservedScrap {
                id: s.ids[i],
                x: s.pos_x[i],
                z: s.pos_z[i],
                credit_value: s.credit_value[i],
            });
        }

        let smoke_clouds: Vec<SmokeCloud> = world
            .smoke_clouds
            .iter()
            .copied()
            .filter(|c| {
                c.remaining_sec > 0.0
                    && world.fow.state_at(team_id, c.x, c.z) != FowState::Unexplored
            })
            .collect();

        let team_pings: Vec<ObservedMapPing> = world
            .map_pings
            .iter()
            .filter(|p| {
                p.team_id == team_id
                    && world.tick.saturating_sub(p.tick) <= MAP_PING_DURATION_TICKS
            })
            .map(|p| ObservedMapPing {
                player_id: p.player_id,
                kind: p.kind,
                x: p.x,
                z: p.z,
                tick: p.tick,
                age_ticks: world.tick.saturating_sub(p.tick),
            })
            .collect();

        Self {
            tick: world.tick,
            player_id,
            team_id,
            team_count: world.team_count,
            map_width: world.terrain.width,
            map_height: world.terrain.height,
            terrain: &world.terrain,
            fow_grid,
            fow_w,
            fow_h,
            economy,
            my_units,
            ally_units,
            enemy_units,
            my_buildings,
            ally_buildings,
            enemy_buildings,
            civilian_buildings,
            oil_derricks,
            visible_scrap,
            smoke_clouds,
            team_pings,
        }
    }
}
