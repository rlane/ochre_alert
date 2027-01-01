//! Shared read-only Fog-of-War-honest battlefield blackboard (`BattlefieldIntel`).

pub mod enemy_tracker;
pub mod map_analysis;
pub mod threat_grid;

use rts_sim::vars::DefaultStats;

use crate::observe::{BotObservation, ObservedNoise};
use enemy_tracker::EnemyTracker;
use map_analysis::MapAnalysis;
use threat_grid::ThreatGrid;

/// Complete shared situational awareness consumed by Generals and Lieutenants.
#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct BattlefieldIntel {
    pub map: MapAnalysis,
    pub enemy: EnemyTracker,
    pub threat: ThreatGrid,
    pub initialized: bool,
    pub rush_alert_level: f32,
    pub enemy_has_armor: bool,
    pub enemy_has_air: bool,
    pub enemy_inf_peak: usize,
    pub my_power: f32,
    pub enemy_seen_power: f32,
    pub known_enemy_power: f32,
    pub finishing_blow: bool,
    pub derricks_mine: usize,
    pub derricks_enemy: usize,
    pub derricks_neutral: usize,
}

impl BattlefieldIntel {
    /// Refreshes all blackboard layers strictly from FoW-filtered observation & noises.
    pub fn update(&mut self, obs: &BotObservation<'_>, noises: &[ObservedNoise]) {
        if !self.initialized {
            self.map.init(obs);
            self.initialized = true;
        }
        self.map.refresh_anchors(obs);
        self.enemy.update(obs, noises);

        // Refine enemy spawn estimate only from a building near our lane's enemy_home.
        let eh = self.map.enemy_home;
        if let Some((bx, bz)) = self.enemy.nearest_enemy_base(eh.0, eh.1) {
            if (bx - eh.0).hypot(bz - eh.1) < 95.0 || !self.map.enemy_home_confirmed {
                self.map.refine_enemy_home(bx, bz);
            }
        } else if let Some(b) = obs.enemy_buildings.iter().find(|b| b.kind.is_production()) {
            if (b.x - eh.0).hypot(b.z - eh.1) < 95.0 || !self.map.enemy_home_confirmed {
                self.map.refine_enemy_home(b.x, b.z);
            }
        }

        self.threat.update(obs, &self.enemy);

        // Track high-level strategic threat flags.
        let vis_inf = obs
            .enemy_units
            .iter()
            .filter(|u| u.kind == rts_sim::types::UnitKind::Infantry)
            .count();
        self.enemy_inf_peak = self.enemy_inf_peak.max(vis_inf);
        if obs
            .enemy_units
            .iter()
            .any(|u| u.kind == rts_sim::types::UnitKind::Tank)
            || self
                .enemy
                .remembered_buildings
                .values()
                .any(|b| b.kind == rts_sim::types::BuildingKind::Factory)
            || noises
                .iter()
                .any(|n| n.kind == rts_sim::types::ProjectileKind::TankShell)
        {
            self.enemy_has_armor = true;
        }
        if obs
            .enemy_units
            .iter()
            .any(|u| u.kind == rts_sim::types::UnitKind::Helicopter)
            || self
                .enemy
                .remembered_buildings
                .values()
                .any(|b| b.kind == rts_sim::types::BuildingKind::Helipad)
            || noises.iter().any(|n| {
                matches!(
                    n.kind,
                    rts_sim::types::ProjectileKind::HeliGunTracer
                        | rts_sim::types::ProjectileKind::HeliRocket
                )
            })
        {
            self.enemy_has_air = true;
        }

        // Detect early infantry rush pressure near base or from early rifle gunfire.
        let home = self.map.home;
        let near_enemy_inf = obs
            .enemy_units
            .iter()
            .filter(|u| {
                u.kind == rts_sim::types::UnitKind::Infantry
                    && (u.x - home.0).hypot(u.z - home.1) < 92.0
            })
            .count();
        let near_noise = noises
            .iter()
            .filter(|n| (n.x - home.0).hypot(n.z - home.1) < 90.0)
            .count();
        let rush_sig = if obs.tick < 250 * 20 {
            (near_enemy_inf as f32 * 0.35 + near_noise as f32 * 0.15).min(1.0)
        } else {
            (near_enemy_inf as f32 * 0.15).min(0.6)
        };
        self.rush_alert_level = (self.rush_alert_level * 0.94 + rush_sig * 0.25).clamp(0.0, 1.0);

        // Compute rough combat values for macro/commit decisions.
        self.my_power = obs
            .my_units
            .iter()
            .filter(|u| u.kind != rts_sim::types::UnitKind::Engineer)
            .map(|u| u.kind.credit_cost() as f32 * (0.35 + 0.65 * (u.hp / u.max_hp.max(1.0))))
            .sum();
        self.enemy_seen_power = obs
            .enemy_units
            .iter()
            .filter(|u| u.kind != rts_sim::types::UnitKind::Engineer)
            .map(|u| u.kind.credit_cost() as f32 * (0.35 + 0.65 * (u.hp / u.max_hp.max(1.0))))
            .sum();
        let unseen_recent_power: f32 = self
            .enemy
            .recent_units
            .values()
            .filter(|s| {
                s.kind != rts_sim::types::UnitKind::Engineer
                    && obs.tick.saturating_sub(s.last_seen_tick) <= 200
                    && !obs.enemy_units.iter().any(|e| e.id == s.id)
            })
            .map(|s| s.kind.credit_cost() as f32 * (0.35 + 0.65 * s.hp_frac) * 0.85)
            .sum();
        self.known_enemy_power = self.enemy_seen_power + unseen_recent_power;

        let live_enemy_prod = obs
            .enemy_buildings
            .iter()
            .filter(|b| b.kind.is_production())
            .count();
        let known_enemy_prod = self.enemy.remembered_buildings.len().max(live_enemy_prod);
        let eh_visible =
            obs.fow_at(self.map.enemy_home.0, self.map.enemy_home.1) == rts_sim::types::FowState::Visible;
        let is_2v2 = !obs.ally_units.is_empty() || !obs.ally_buildings.is_empty();
        self.finishing_blow = !is_2v2
            && obs.tick >= 150 * 20
            && self.enemy.destroyed_prod_count >= 1
            && (live_enemy_prod > 0 || eh_visible)
            && known_enemy_prod <= 1
            && self.my_power >= 1200.0
            && self.my_power >= self.known_enemy_power * 2.3 + 550.0;

        let (mut dm, mut de, mut dn) = (0, 0, 0);
        for d in &obs.oil_derricks {
            if d.team == obs.team_id {
                dm += 1;
            } else if d.team == rts_sim::types::NEUTRAL_ID {
                dn += 1;
            } else {
                de += 1;
            }
        }
        self.derricks_mine = dm;
        self.derricks_enemy = de;
        self.derricks_neutral = dn;
    }

    /// Best known attack target position for production buildings, with 2v2 mirror fallback
    /// and a 12x12 fog base-hunt sweep once known spawn anchors are cleared.
    pub fn primary_enemy_target(&self, obs: &BotObservation<'_>) -> (f32, f32) {
        use rts_sim::types::{BuildingKind, FowState, UnitKind, NEUTRAL_ID};

        let bonus = |k: BuildingKind| {
            if self.finishing_blow && k == BuildingKind::Factory { 22.0 } else { 0.0 }
        };
        if let Some(b) = obs
            .enemy_buildings
            .iter()
            .filter(|b| b.kind.is_production())
            .min_by(|a, b| {
                let da = (a.x - self.map.home.0).hypot(a.z - self.map.home.1) - bonus(a.kind);
                let db = (b.x - self.map.home.0).hypot(b.z - self.map.home.1) - bonus(b.kind);
                da.total_cmp(&db)
            })
        {
            return (b.x, b.z);
        }
        if let Some(pos) = self.enemy.nearest_enemy_base(self.map.home.0, self.map.home.1) {
            return pos;
        }
        let clamp_pt = |x: f32, z: f32| {
            (
                x.clamp(14.0, (self.map.width - 14.0).max(14.0)),
                z.clamp(14.0, (self.map.height - 14.0).max(14.0)),
            )
        };
        let own_mirror = clamp_pt(self.map.width - self.map.home.0, self.map.height - self.map.home.1);
        let mut anchors = vec![self.map.enemy_home, own_mirror];
        if let Some((ax, az)) = self.map.ally_home {
            anchors.push(clamp_pt(self.map.width - ax, self.map.height - az));
        }
        for c in &anchors {
            if obs.fow_at(c.0, c.1) != FowState::Visible {
                return *c;
            }
        }
        let is_2v2 = !obs.ally_units.is_empty() || !obs.ally_buildings.is_empty();
        if !is_2v2 && (self.finishing_blow || self.enemy.destroyed_prod_count >= 1) {
            for &c in &anchors {
                let (dx, dz) = (c.0 - self.map.home.0, c.1 - self.map.home.1);
                let len = dx.hypot(dz).max(1.0);
                let (ux, uz) = (dx / len, dz / len);
                let (px, pz) = (-uz, ux);
                for q in [
                    clamp_pt(c.0 + ux * 22.0, c.1 + uz * 22.0),
                    clamp_pt(c.0 + ux * 16.0 + px * 20.0, c.1 + uz * 16.0 + pz * 20.0),
                    clamp_pt(c.0 + ux * 16.0 - px * 20.0, c.1 + uz * 16.0 - pz * 20.0),
                ] {
                    if obs.fow_at(q.0, q.1) != FowState::Visible
                        && obs.terrain.is_terrain_passable(UnitKind::Infantry, q.0, q.1)
                    {
                        return q;
                    }
                }
            }
        }
        if let Some(n) = self.enemy.recent_noises.last() {
            return (n.x, n.z);
        }
        if let Some(e) = obs.enemy_units.iter().find(|e| !e.is_docked()) {
            return (e.x, e.z);
        }
        if let Some(d) = obs.oil_derricks.iter().find(|d| {
            d.team != obs.team_id
                && d.team != NEUTRAL_ID
                && obs.fow_at(d.x, d.z) != FowState::Visible
        }) {
            return (d.x, d.z);
        }
        let step_x = (self.map.width - 32.0).max(12.0) / 12.0;
        let step_z = (self.map.height - 32.0).max(12.0) / 12.0;
        let mut best: Option<(f32, (f32, f32))> = None;
        for gx in 0..12 {
            let cx = 16.0 + (gx as f32 + 0.5) * step_x;
            for gz in 0..12 {
                let cz = 16.0 + (gz as f32 + 0.5) * step_z;
                let fow = obs.fow_at(cx, cz);
                if fow == FowState::Visible
                    || !obs.terrain.is_terrain_passable(UnitKind::Infantry, cx, cz)
                {
                    continue;
                }
                let score = if fow == FowState::Unexplored { 80.0 } else { 0.0 }
                    + self.map.progress_of(cx, cz) * 45.0
                    - (cx - self.map.enemy_home.0).hypot(cz - self.map.enemy_home.1) * 0.12;
                if best.is_none_or(|b| score > b.0) {
                    best = Some((score, (cx, cz)));
                }
            }
        }
        best.map_or(self.map.enemy_home, |b| b.1)
    }
}
