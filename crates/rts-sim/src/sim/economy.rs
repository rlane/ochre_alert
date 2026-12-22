//! Supply, income, production, respawning and victory.

use crate::sim::World;
use crate::types::{
    oil_derrick_income_per_player, BuildingKind, MatchStatus, TacticalAlertEvent, UnitKind,
    UnitOrder, ALERT_KIND_ENGINEER_RESPAWNED, BLDG_FLAG_ALIVE, BLDG_FLAG_PRODUCING,
    BLDG_FLAG_UNDER_CONSTRUCTION, ENGINEER_FALLBACK_RESPAWN_COOLDOWN_SEC,
    ENGINEER_RESPAWN_COOLDOWN_SEC, MAX_TEAMS, UNIT_FLAG_ALIVE,
};

impl World {
    /// Weighted supply currently used by live units owned by `player_id` (Engineer=1, Infantry=1, Tank=3, Heli=4).
    pub fn player_live_supply(&self, player_id: u8) -> u32 {
        let mut total = 0u32;
        for i in 0..self.units.len() {
            if (self.units.flags[i] & UNIT_FLAG_ALIVE) != 0 && self.units.owner[i] == player_id {
                let k = UnitKind::from_u8(self.units.kind[i]).unwrap_or(UnitKind::Infantry);
                total += k.supply_cost();
            }
        }
        total
    }

    /// Weighted supply currently reserved by queued production items owned by `player_id`.
    pub fn player_queued_supply(&self, player_id: u8) -> u32 {
        let mut total = 0u32;
        for bi in 0..self.buildings.len() {
            if (self.buildings.flags[bi] & BLDG_FLAG_ALIVE) != 0
                && self.buildings.owner[bi] == player_id
            {
                for &k in &self.buildings.queue[bi].items {
                    total += k.supply_cost();
                }
            }
        }
        total
    }

    /// Total weighted supply used by `player_id` (live units + queued production).
    #[inline]
    pub fn player_supply_used(&self, player_id: u8) -> u32 {
        self.player_live_supply(player_id) + self.player_queued_supply(player_id)
    }

    /// Weighted supply cap for `player_id`.
    #[inline]
    pub fn player_unit_cap(&self, player_id: u8) -> u32 {
        self.players
            .get(player_id as usize)
            .map_or(0, |p| p.unit_cap as u32)
    }

    /// Synchronizes every player's `PlayerState::unit_count` with exact live + queued weighted supply.
    pub fn sync_player_supply_counts(&mut self) {
        let p_len = self.players.len();
        if p_len == 0 {
            return;
        }
        let mut totals = vec![0u32; p_len];
        for i in 0..self.units.len() {
            if (self.units.flags[i] & UNIT_FLAG_ALIVE) != 0 {
                let o = self.units.owner[i] as usize;
                if o < p_len {
                    let k = UnitKind::from_u8(self.units.kind[i]).unwrap_or(UnitKind::Infantry);
                    totals[o] += k.supply_cost();
                }
            }
        }
        for bi in 0..self.buildings.len() {
            if (self.buildings.flags[bi] & BLDG_FLAG_ALIVE) != 0 {
                let o = self.buildings.owner[bi] as usize;
                if o < p_len {
                    for &k in &self.buildings.queue[bi].items {
                        totals[o] += k.supply_cost();
                    }
                }
            }
        }
        for (pid, &s) in totals.iter().enumerate() {
            self.players[pid].unit_count = s.min(u16::MAX as u32) as u16;
        }
    }

    /// Synchronizes every active player's `passive_income_per_sec` with their team's owned
    /// Oil Derricks scaled sub-linearly by team size (`+3 cr/s` 1v1, `+2 cr/s` 2v2–4v4, `+1 cr/s` 5v5+).
    pub fn refresh_team_derrick_incomes(&mut self) {
        let mut derricks_by_team = [0u32; MAX_TEAMS];
        for bi in 0..self.buildings.len() {
            if (self.buildings.flags[bi] & BLDG_FLAG_ALIVE) == 0
                || self.buildings.kind[bi] != BuildingKind::OilDerrick as u8
            {
                continue;
            }
            let t = self.buildings.team[bi] as usize;
            if t < MAX_TEAMS {
                derricks_by_team[t] += 1;
            }
        }
        let mut team_sizes = [0usize; MAX_TEAMS];
        for p in &self.players {
            if p.passive_income_per_sec > 0.0 && p.base_passive_income_per_sec > 0.0 {
                let t = p.team_id as usize;
                if t < MAX_TEAMS {
                    team_sizes[t] += 1;
                }
            }
        }
        for p in &mut self.players {
            if p.passive_income_per_sec <= 0.0 || p.base_passive_income_per_sec <= 0.0 {
                p.derrick_income_bonus = 0.0;
                continue;
            }
            let t = p.team_id as usize;
            let bonus = if t < MAX_TEAMS {
                let per_derrick = oil_derrick_income_per_player(team_sizes[t].max(1));
                (derricks_by_team[t] as f32) * per_derrick
            } else {
                0.0
            };
            p.derrick_income_bonus = bonus;
            p.passive_income_per_sec = p.base_passive_income_per_sec + bonus;
        }
    }

    pub(super) fn step_economy_production_victory(&mut self, dt: f32) {
        // 1. Fixed passive income (+10 credits/s base + sub-linear Oil Derrick bonus) & Artillery/Smoke cooldowns
        self.refresh_team_derrick_incomes();
        for p in &mut self.players {
            p.credits += p.passive_income_per_sec * dt;
            if p.artillery_cooldown_sec > 0.0 {
                p.artillery_cooldown_sec = (p.artillery_cooldown_sec - dt).max(0.0);
            }
            if p.smoke_cooldown_sec > 0.0 {
                p.smoke_cooldown_sec = (p.smoke_cooldown_sec - dt).max(0.0);
            }
        }

        // 2. Production building queues & unit spawning (weighted supply cap)
        struct TrainedSpawn {
            bkind: BuildingKind,
            kind: UnitKind,
            team: u8,
            owner: u8,
            bx: f32,
            bz: f32,
            rx: f32,
            rz: f32,
        }
        let mut spawns: Vec<TrainedSpawn> = Vec::new();
        let mut live_supply_by_player = vec![0u32; self.players.len()];
        for ui in 0..self.units.len() {
            if (self.units.flags[ui] & UNIT_FLAG_ALIVE) != 0 {
                let o = self.units.owner[ui] as usize;
                if o < live_supply_by_player.len() {
                    let k = UnitKind::from_u8(self.units.kind[ui]).unwrap_or(UnitKind::Infantry);
                    live_supply_by_player[o] += k.supply_cost();
                }
            }
        }

        for bi in 0..self.buildings.len() {
            if (self.buildings.flags[bi] & BLDG_FLAG_ALIVE) == 0
                || (self.buildings.flags[bi] & BLDG_FLAG_UNDER_CONSTRUCTION) != 0
            {
                continue;
            }
            if self.buildings.queue[bi].items.is_empty() {
                self.buildings.flags[bi] &= !BLDG_FLAG_PRODUCING;
                continue;
            }
            self.buildings.flags[bi] |= BLDG_FLAG_PRODUCING;
            let unit_kind = self.buildings.queue[bi].items[0];
            let bkind =
                BuildingKind::from_u8(self.buildings.kind[bi]).unwrap_or(BuildingKind::Barracks);
            let owner = self.buildings.owner[bi];
            let team = self.buildings.team[bi];

            self.buildings.queue[bi].progress_sec += dt;
            if self.buildings.queue[bi].progress_sec >= unit_kind.build_time_sec() {
                let unit_supply = unit_kind.supply_cost();
                let under_cap = self.players.get(owner as usize).is_some_and(|p| {
                    live_supply_by_player[owner as usize] + unit_supply <= p.unit_cap as u32
                });
                if under_cap {
                    live_supply_by_player[owner as usize] += unit_supply;
                    self.buildings.queue[bi].items.remove(0);
                    self.buildings.queue[bi].progress_sec = 0.0;
                    if self.buildings.queue[bi].items.is_empty() {
                        self.buildings.flags[bi] &= !BLDG_FLAG_PRODUCING;
                    }
                    // Release queued supply now; `spawn_match_unit` adds live supply immediately below
                    if let Some(ps) = self.players.get_mut(owner as usize) {
                        ps.unit_count = ps.unit_count.saturating_sub(unit_supply as u16);
                    }
                    spawns.push(TrainedSpawn {
                        bkind,
                        kind: unit_kind,
                        team,
                        owner,
                        bx: self.buildings.pos_x[bi],
                        bz: self.buildings.pos_z[bi],
                        rx: self.buildings.queue[bi].rally_x,
                        rz: self.buildings.queue[bi].rally_z,
                    });
                } else {
                    self.buildings.queue[bi].progress_sec = unit_kind.build_time_sec();
                }
            }
        }

        for TrainedSpawn {
            bkind,
            kind,
            team,
            owner,
            bx,
            bz,
            rx,
            rz,
        } in spawns
        {
            let (sx, sz, door_heading) =
                self.find_building_door_spawn(bkind, team, bx, bz, kind, team);
            let rally_dist_sq = (rx - sx).powi(2) + (rz - sz).powi(2);
            let heading = if rally_dist_sq > 4.0 {
                (rz - sz).atan2(rx - sx)
            } else {
                door_heading
            };
            let uid = self.spawn_match_unit(kind, team, owner, sx, sz, heading);
            if let Some(ui) = self.units.index_of(uid) {
                if rally_dist_sq > 4.0 {
                    // Spread rallied units into a neat 3x3 cluster around the rally point
                    let slot = (uid as usize) % 9;
                    let step = (kind.radius() * 2.6).max(1.8);
                    let ox = ((slot % 3) as f32 - 1.0) * step;
                    let oz = ((slot / 3) as f32 - 1.0) * step;
                    let raw_x = (rx + ox).clamp(2.5, self.terrain.width as f32 - 2.5);
                    let raw_z = (rz + oz).clamp(2.5, self.terrain.height as f32 - 2.5);
                    let (gx, gz) = if kind.is_air() {
                        (raw_x, raw_z)
                    } else {
                        self.terrain.find_nearest_passable(kind, raw_x, raw_z, 6)
                    };
                    self.units.order_queue[ui].push_back(UnitOrder::Move { x: gx, z: gz });
                }
            }
        }

        // 3. Automatic Engineer Respawn (DESIGN.md Section 2 + Fallback Soft-Lock Protection):
        // If a player has 0 Engineers and 0 Barracks:
        //   - First check surviving teammate Barracks (12.0s cooldown)
        //   - Fallback to any surviving friendly (own or teammate) Factory or Helipad (18.0s cooldown)
        let p_len = self.players.len();
        let mut eng_counts = vec![0u32; p_len];
        let mut own_barracks = vec![0u32; p_len];
        let mut team_barracks: Vec<Vec<usize>> = vec![Vec::new(); self.team_count as usize];
        let mut team_fallback_prod: Vec<Vec<usize>> = vec![Vec::new(); self.team_count as usize];

        for ui in 0..self.units.len() {
            if (self.units.flags[ui] & UNIT_FLAG_ALIVE) != 0
                && self.units.kind[ui] == UnitKind::Engineer as u8
            {
                let o = self.units.owner[ui] as usize;
                if o < p_len {
                    eng_counts[o] += 1;
                }
            }
        }

        for bi in 0..self.buildings.len() {
            if (self.buildings.flags[bi] & BLDG_FLAG_ALIVE) == 0
                || (self.buildings.flags[bi] & BLDG_FLAG_UNDER_CONSTRUCTION) != 0
            {
                continue;
            }
            let bkind =
                BuildingKind::from_u8(self.buildings.kind[bi]).unwrap_or(BuildingKind::Barracks);
            let o = self.buildings.owner[bi] as usize;
            let t = self.buildings.team[bi] as usize;
            if bkind == BuildingKind::Barracks {
                if o < p_len {
                    own_barracks[o] += 1;
                }
                if t < team_barracks.len() {
                    team_barracks[t].push(bi);
                }
            } else if matches!(bkind, BuildingKind::Factory | BuildingKind::Helipad)
                && t < team_fallback_prod.len()
            {
                team_fallback_prod[t].push(bi);
            }
        }

        let mut respawns: Vec<(u8, u8, BuildingKind, u8, f32, f32)> = Vec::new();
        let cx = self.terrain.width as f32 * 0.5;
        let cz = self.terrain.height as f32 * 0.5;
        for pid in 0..p_len {
            if self.players[pid].passive_income_per_sec <= 0.0 {
                continue;
            }
            let tid = self.players[pid].team_id as usize;
            if eng_counts[pid] == 0 && own_barracks[pid] == 0 {
                let candidate = if tid < team_barracks.len() && !team_barracks[tid].is_empty() {
                    Some((&team_barracks[tid], ENGINEER_RESPAWN_COOLDOWN_SEC))
                } else if tid < team_fallback_prod.len() && !team_fallback_prod[tid].is_empty() {
                    Some((
                        &team_fallback_prod[tid],
                        ENGINEER_FALLBACK_RESPAWN_COOLDOWN_SEC,
                    ))
                } else {
                    None
                };

                if let Some((pool, cooldown_sec)) = candidate {
                    self.players[pid].engineer_respawn_timer += dt;
                    if self.players[pid].engineer_respawn_timer >= cooldown_sec {
                        // Pick rear-most/safest friendly structure (farthest from map center)
                        let best_bi = *pool
                            .iter()
                            .max_by(|&&a, &&b| {
                                let da = (self.buildings.pos_x[a] - cx).powi(2)
                                    + (self.buildings.pos_z[a] - cz).powi(2);
                                let db = (self.buildings.pos_x[b] - cx).powi(2)
                                    + (self.buildings.pos_z[b] - cz).powi(2);
                                da.total_cmp(&db)
                            })
                            .unwrap();
                        let bkind = BuildingKind::from_u8(self.buildings.kind[best_bi])
                            .unwrap_or(BuildingKind::Barracks);
                        let bx = self.buildings.pos_x[best_bi];
                        let bz = self.buildings.pos_z[best_bi];
                        let bteam = self.buildings.team[best_bi];
                        respawns.push((self.players[pid].team_id, pid as u8, bkind, bteam, bx, bz));
                        self.players[pid].engineer_respawn_timer = 0.0;
                    }
                } else {
                    self.players[pid].engineer_respawn_timer = 0.0;
                }
            } else {
                self.players[pid].engineer_respawn_timer = 0.0;
            }
        }

        for (team, owner, bkind, bteam, bx, bz) in respawns {
            let (sx, sz, door_heading) =
                self.find_building_door_spawn(bkind, bteam, bx, bz, UnitKind::Engineer, team);
            let sy = self.terrain.sample_height(sx, sz);
            self.spawn_match_unit(UnitKind::Engineer, team, owner, sx, sz, door_heading);
            self.counters.engineer_respawns += 1;
            self.fx.alerts.push(TacticalAlertEvent {
                pos: [sx, sy, sz],
                alert_kind: ALERT_KIND_ENGINEER_RESPAWNED,
                team,
                player_id: owner,
            });
        }

        self.sync_player_supply_counts();

        // 4. Victory condition (DESIGN.md Section 2):
        // A team wins when ALL enemy production buildings (Barracks, Factory, Helipad) are destroyed.
        if self.match_status == MatchStatus::InProgress && !self.players.is_empty() {
            let mut team_has_prod = vec![false; self.team_count as usize];
            let mut team_ever_built = vec![false; self.team_count as usize];
            let mut team_has_eng = vec![false; self.team_count as usize];

            for p in &self.players {
                let t = p.team_id as usize;
                if t < team_ever_built.len() && p.has_built_production {
                    team_ever_built[t] = true;
                }
            }
            for bi in 0..self.buildings.len() {
                if (self.buildings.flags[bi] & BLDG_FLAG_ALIVE) == 0 {
                    continue;
                }
                let bk = BuildingKind::from_u8(self.buildings.kind[bi])
                    .unwrap_or(BuildingKind::CivilianSmall);
                let t = self.buildings.team[bi] as usize;
                if bk.is_production() && t < team_has_prod.len() {
                    team_has_prod[t] = true;
                }
            }
            for ui in 0..self.units.len() {
                if (self.units.flags[ui] & UNIT_FLAG_ALIVE) != 0
                    && self.units.kind[ui] == UnitKind::Engineer as u8
                {
                    let t = self.units.team[ui] as usize;
                    if t < team_has_eng.len() {
                        team_has_eng[t] = true;
                    }
                }
            }

            let any_team_built = team_ever_built.iter().any(|&b| b);
            // A team is still alive if it has a production building OR (hasn't built yet AND still has an Engineer)
            let alive_teams: Vec<u8> = (0..self.team_count as usize)
                .filter(|&t| team_has_prod[t] || (!team_ever_built[t] && team_has_eng[t]))
                .map(|t| t as u8)
                .collect();

            if any_team_built || self.tick > 100 {
                if alive_teams.len() == 1 {
                    self.match_status = MatchStatus::Victory {
                        winning_team: alive_teams[0],
                    };
                } else if alive_teams.is_empty() {
                    self.match_status = MatchStatus::Draw;
                }
            }
        }
    }
}
