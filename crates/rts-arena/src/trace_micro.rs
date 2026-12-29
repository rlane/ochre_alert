//! High-signal tactical/micro combat tracing and structured JSON export for `rts-arena trace`.

use std::collections::BTreeMap;

use rts_sim::types::{
    BuildingKind, KillCause, UnitKind, BLDG_FLAG_ALIVE, BLDG_FLAG_UNDER_CONSTRUCTION, KILL_CAUSES,
    SIM_TICK_DT, SIM_TICK_HZ, UNIT_FLAG_ALIVE, UNIT_FLAG_DOCKED, UNIT_FLAG_FORTIFIED,
    UNIT_FLAG_GARRISONED, UNIT_FLAG_HOLD_FIRE, UNIT_FLAG_MOVING, UNIT_FLAG_SHOOTING,
    UNIT_FLAG_STEALTH,
};
use rts_sim::{PlayerCommand, World};
use serde::{Deserialize, Serialize};

use crate::telemetry::{CommandBreakdown, CommandRejections, StyleMetrics, TimelinePoint};

const MAX_QUEUE_LOG: usize = 14;
const WINDOW_SECS: u32 = 5;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QueueMilestone {
    pub sec: u32,
    pub player_id: u8,
    pub kind: String,
    pub building_kind: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BuildMilestone {
    pub sec: u32,
    pub side: String,
    pub event: String,
    pub kind: String,
    pub building_id: u32,
    pub x: f32,
    pub z: f32,
    pub dist_home: f32,
    pub progress: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TransportEvent {
    pub sec: u32,
    pub side: String,
    pub op: String,
    pub units: usize,
    pub x: Option<f32>,
    pub z: Option<f32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EngineerLoss {
    pub sec: u32,
    pub side: String,
    pub x: f32,
    pub z: f32,
    pub progress: f32,
    pub cause: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct StanceSnapshot {
    pub inf_total: u32,
    pub inf_fortified: u32,
    pub inf_garrisoned: u32,
    pub inf_stealthed: u32,
    pub inf_hold_fire: u32,
    pub tank_total: u32,
    pub tank_moving: u32,
    pub tank_shooting: u32,
    pub heli_total: u32,
    pub heli_docked: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CombatWindow {
    pub start_sec: u32,
    pub end_sec: u32,
    pub x: f32,
    pub z: f32,
    pub progress_a: f32,
    pub aside_a: f32,
    /// `[Eng, Inf, Tank, Heli]` lost by side A during this window.
    pub lost_a: [u32; 4],
    /// `[Eng, Inf, Tank, Heli]` lost by side B during this window.
    pub lost_b: [u32; 4],
    pub dmg_a_taken: f32,
    pub dmg_b_taken: f32,
    pub tank_hits_fsr_a: [u64; 3],
    pub tank_hits_fsr_b: [u64; 3],
    pub spotter_hits_a: u64,
    pub spotter_hits_b: u64,
    pub crushes: u64,
    pub heli_reloads: u64,
    pub stances_a: StanceSnapshot,
    pub stances_b: StanceSnapshot,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TraceSideSummary {
    pub label: String,
    pub plans: Vec<String>,
    pub first_barracks_sec: Option<f32>,
    pub first_factory_sec: Option<f32>,
    pub first_helipad_sec: Option<f32>,
    pub prod_idle_ratio: f32,
    pub avg_credit_float: f32,
    pub style: StyleMetrics,
    pub queue_order: Vec<QueueMilestone>,
    pub units_alive_end: [u32; 4],
    pub deaths_by_cause: [[u32; KILL_CAUSES]; 4],
    pub friendly_deaths: [u32; 4],
    pub scrap_collected: u32,
    pub derricks_stolen: u32,
    pub avg_territory_presence: f32,
    pub tank_hits_fsr: [u64; 3],
    pub tank_dmg_fsr: [f32; 3],
    pub tank_engaged_secs: f32,
    pub tank_lof_blocked_secs: f32,
    pub spotter_assisted_hits: u64,
    pub spotter_assisted_dmg: f32,
    pub cmds: CommandBreakdown,
    pub rejected: CommandRejections,
    pub timeline: Vec<TimelinePoint>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TraceJson {
    pub seed: u64,
    pub map: String,
    pub map_size: u32,
    pub mode: String,
    pub swapped: bool,
    pub side_a_won: Option<bool>,
    pub edge_a: f32,
    pub duration_sec: f32,
    pub team_a: TraceSideSummary,
    pub team_b: TraceSideSummary,
    pub build_events: Vec<BuildMilestone>,
    pub transport_events: Vec<TransportEvent>,
    pub engineer_losses: Vec<EngineerLoss>,
    pub combat_windows: Vec<CombatWindow>,
}

struct AliveUnitRecord {
    team: u8,
    kind: UnitKind,
    x: f32,
    z: f32,
    hp: f32,
    last_hit_cause: u8,
}

/// Accumulates micro-level tactical events during `run_trace_match`.
pub struct MicroTracer {
    team_a_id: u8,
    team_b_id: u8,
    home: [(f32, f32); 2],
    pub queue_order: [Vec<QueueMilestone>; 2],
    pub build_events: Vec<BuildMilestone>,
    pub transport_events: Vec<TransportEvent>,
    pub engineer_losses: Vec<EngineerLoss>,
    pub combat_windows: Vec<CombatWindow>,
    pub first_bldg_sec: [[Option<f32>; 3]; 2],
    pub timelines: [Vec<TimelinePoint>; 2],
    pub styles: [StyleMetrics; 2],
    pub prod_idle_samples: [u32; 2],
    pub prod_total_samples: [u32; 2],
    pub credit_sum: [f32; 2],
    pub samples: u32,
    last_units: BTreeMap<u32, AliveUnitRecord>,
    win_start_sec: u32,
    win_lost: [[u32; 4]; 2],
    win_dmg_taken: [f32; 2],
    win_pos_sum: (f32, f32, u32),
    prev_deaths: [[[u32; KILL_CAUSES]; 4]; 2],
    prev_tank_hits: [[u64; 3]; 2],
    prev_spot_hits: [u64; 2],
    prev_crushes: u64,
    prev_reloads: u64,
    bldg_kinds: BTreeMap<u32, BuildingKind>,
    seen_prod_start: BTreeMap<u32, bool>,
}

impl MicroTracer {
    pub fn new(world: &World, team_a_id: u8, team_b_id: u8, home: [(f32, f32); 2]) -> Self {
        let mut tracer = Self {
            team_a_id,
            team_b_id,
            home,
            queue_order: [Vec::new(), Vec::new()],
            build_events: Vec::new(),
            transport_events: Vec::new(),
            engineer_losses: Vec::new(),
            combat_windows: Vec::new(),
            first_bldg_sec: [[None; 3]; 2],
            timelines: [Vec::new(), Vec::new()],
            styles: Default::default(),
            prod_idle_samples: [0; 2],
            prod_total_samples: [0; 2],
            credit_sum: [0.0; 2],
            samples: 0,
            last_units: BTreeMap::new(),
            win_start_sec: 0,
            win_lost: [[0; 4]; 2],
            win_dmg_taken: [0.0; 2],
            win_pos_sum: (0.0, 0.0, 0),
            prev_deaths: [[[0; KILL_CAUSES]; 4]; 2],
            prev_tank_hits: [[0; 3]; 2],
            prev_spot_hits: [0; 2],
            prev_crushes: world.counters.tank_crushes,
            prev_reloads: world.counters.heli_reloads_completed,
            bldg_kinds: BTreeMap::new(),
            seen_prod_start: BTreeMap::new(),
        };
        tracer.sync_units(world, 0);
        tracer
    }

    fn side_str(&self, team_id: u8) -> &'static str {
        if team_id == self.team_a_id {
            "A"
        } else {
            "B"
        }
    }

    /// Computes `(progress, aside)` along `own_home -> enemy_home` for team `team_id`.
    pub fn axis_coords(&self, team_id: u8, x: f32, z: f32) -> (f32, f32) {
        let t = usize::from(team_id).min(1);
        let own = self.home[t];
        let enemy = self.home[1 - t];
        let ax = enemy.0 - own.0;
        let az = enemy.1 - own.1;
        let span_sq = (ax * ax + az * az).max(1.0);
        let dx = x - own.0;
        let dz = z - own.1;
        let prog = (dx * ax + dz * az) / span_sq;
        let aside = (dz * ax - dx * az).abs() / span_sq;
        (prog, aside)
    }

    /// Logs accepted high-signal commands (called after command application check).
    pub fn record_command(&mut self, world: &World, team_id: u8, tick: u32, cmd: &PlayerCommand) {
        let sec = tick / SIM_TICK_HZ;
        let side_idx = usize::from(team_id != self.team_a_id);
        match cmd {
            PlayerCommand::QueueUnit {
                player_id,
                building_id,
                kind,
            } => {
                if self.queue_order[side_idx].len() < MAX_QUEUE_LOG {
                    let bkind = world
                        .buildings
                        .index_of(*building_id)
                        .and_then(|bi| BuildingKind::from_u8(world.buildings.kind[bi]))
                        .map_or_else(|| "Unknown".to_string(), |bk| format!("{bk:?}"));
                    self.queue_order[side_idx].push(QueueMilestone {
                        sec,
                        player_id: *player_id,
                        kind: format!("{kind:?}"),
                        building_kind: bkind,
                    });
                }
            }
            PlayerCommand::LoadTransport { unit_ids, .. } => {
                self.transport_events.push(TransportEvent {
                    sec,
                    side: self.side_str(team_id).to_string(),
                    op: "Load".to_string(),
                    units: unit_ids.len(),
                    x: None,
                    z: None,
                });
            }
            PlayerCommand::UnloadTransport {
                unit_ids,
                here,
                x,
                z,
                ..
            } => {
                self.transport_events.push(TransportEvent {
                    sec,
                    side: self.side_str(team_id).to_string(),
                    op: "Unload".to_string(),
                    units: unit_ids.len(),
                    x: (!here).then_some(*x),
                    z: (!here).then_some(*z),
                });
            }
            _ => {}
        }
    }

    /// Records production building start/completion events with spatial progress.
    pub fn record_buildings(&mut self, world: &World, sec: u32) {
        let sec_f = sec as f32;
        for bi in 0..world.buildings.len() {
            if (world.buildings.flags[bi] & BLDG_FLAG_ALIVE) == 0 {
                continue;
            }
            let t = world.buildings.team[bi];
            if t >= 2 {
                continue;
            }
            let Some(bk) = BuildingKind::from_u8(world.buildings.kind[bi]) else {
                continue;
            };
            if !bk.is_production() {
                continue;
            }
            let bid = world.buildings.ids[bi];
            self.bldg_kinds.insert(bid, bk);
            let complete = (world.buildings.flags[bi] & BLDG_FLAG_UNDER_CONSTRUCTION) == 0;
            let x = world.buildings.pos_x[bi];
            let z = world.buildings.pos_z[bi];
            let dist_home = (x - self.home[t as usize].0).hypot(z - self.home[t as usize].1);
            let (progress, _) = self.axis_coords(t, x, z);

            if complete {
                let bidx = match bk {
                    BuildingKind::Barracks => 0,
                    BuildingKind::Factory => 1,
                    BuildingKind::Helipad => 2,
                    _ => continue,
                };
                if self.first_bldg_sec[t as usize][bidx].is_none() {
                    self.first_bldg_sec[t as usize][bidx] = Some(sec_f);
                }
            }

            match self.seen_prod_start.get_mut(&bid) {
                None => {
                    self.seen_prod_start.insert(bid, complete);
                    self.build_events.push(BuildMilestone {
                        sec,
                        side: self.side_str(t).to_string(),
                        event: if complete { "complete" } else { "start" }.to_string(),
                        kind: format!("{bk:?}"),
                        building_id: bid,
                        x,
                        z,
                        dist_home,
                        progress,
                    });
                }
                Some(was_done) if !*was_done && complete => {
                    *was_done = true;
                    self.build_events.push(BuildMilestone {
                        sec,
                        side: self.side_str(t).to_string(),
                        event: "complete".to_string(),
                        kind: format!("{bk:?}"),
                        building_id: bid,
                        x,
                        z,
                        dist_home,
                        progress,
                    });
                }
                _ => {}
            }
        }
    }

    /// Updates economy/idle metrics once per second.
    pub fn sample_economy(&mut self, world: &World, players_per_team: f32) {
        self.samples += 1;
        let mut team_cr = [0.0_f32; 2];
        for p in &world.players {
            if (p.team_id as usize) < 2 {
                team_cr[p.team_id as usize] += p.credits;
            }
        }
        for t in 0..2 {
            self.credit_sum[t] += team_cr[t] / players_per_team.max(1.0);
        }
        let mut idle_b = [false; 2];
        let mut has_b = [false; 2];
        for bi in 0..world.buildings.len() {
            if (world.buildings.flags[bi] & BLDG_FLAG_ALIVE) == 0
                || (world.buildings.flags[bi] & BLDG_FLAG_UNDER_CONSTRUCTION) != 0
            {
                continue;
            }
            let t = world.buildings.team[bi] as usize;
            if t >= 2 {
                continue;
            }
            let Some(bk) = BuildingKind::from_u8(world.buildings.kind[bi]) else {
                continue;
            };
            if !bk.is_production() {
                continue;
            }
            has_b[t] = true;
            let owner = world.buildings.owner[bi];
            let can_spend = world
                .player_state(owner)
                .is_some_and(|ps| ps.credits >= 80.0 && ps.unit_count < ps.unit_cap);
            if world.buildings.queue[bi].items.is_empty() && can_spend {
                idle_b[t] = true;
            }
        }
        for t in 0..2 {
            if has_b[t] {
                self.prod_total_samples[t] += 1;
                if idle_b[t] {
                    self.prod_idle_samples[t] += 1;
                }
            }
        }
    }

    /// Tracks unit HP deltas, exact death positions/causes, and Engineer losses every second.
    pub fn sync_units(&mut self, world: &World, sec: u32) {
        let mut current = BTreeMap::new();
        for ui in 0..world.units.len() {
            if (world.units.flags[ui] & UNIT_FLAG_ALIVE) == 0 {
                continue;
            }
            let team = world.units.team[ui];
            if team >= 2 {
                continue;
            }
            let Some(kind) = UnitKind::from_u8(world.units.kind[ui]) else {
                continue;
            };
            let id = world.units.ids[ui];
            let x = world.units.pos_x[ui];
            let z = world.units.pos_z[ui];
            let hp = world.units.hp[ui];
            let last_hit_cause = world.units.last_hit_cause[ui];
            if let Some(prev) = self.last_units.remove(&id) {
                let dmg = (prev.hp - hp).max(0.0);
                if dmg > 1.0 {
                    let sidx = usize::from(team != self.team_a_id);
                    self.win_dmg_taken[sidx] += dmg;
                    self.win_pos_sum.0 += x;
                    self.win_pos_sum.1 += z;
                    self.win_pos_sum.2 += 1;
                }
            }
            current.insert(
                id,
                AliveUnitRecord {
                    team,
                    kind,
                    x,
                    z,
                    hp,
                    last_hit_cause,
                },
            );
        }

        // Everything remaining in self.last_units died since the last sample.
        for dead in self.last_units.values() {
            let sidx = usize::from(dead.team != self.team_a_id);
            self.win_lost[sidx][dead.kind as usize] += 1;
            self.win_dmg_taken[sidx] += dead.hp.max(0.0);
            self.win_pos_sum.0 += dead.x;
            self.win_pos_sum.1 += dead.z;
            self.win_pos_sum.2 += 1;
            if dead.kind == UnitKind::Engineer {
                let (prog, _) = self.axis_coords(dead.team, dead.x, dead.z);
                self.engineer_losses.push(EngineerLoss {
                    sec,
                    side: self.side_str(dead.team).to_string(),
                    x: dead.x,
                    z: dead.z,
                    progress: prog,
                    cause: KillCause::from_u8(dead.last_hit_cause).label().to_string(),
                });
            }
        }
        self.last_units = current;

        if sec > 0 && sec.saturating_sub(self.win_start_sec) >= WINDOW_SECS {
            self.flush_window(world, sec);
        }
    }

    pub fn flush_window(&mut self, world: &World, sec: u32) {
        let ta = self.team_a_id as usize;
        let tb = self.team_b_id as usize;
        let cur_hits = [
            [
                world.counters.tank_hits_front[0],
                world.counters.tank_hits_side[0],
                world.counters.tank_hits_rear[0],
            ],
            [
                world.counters.tank_hits_front[1],
                world.counters.tank_hits_side[1],
                world.counters.tank_hits_rear[1],
            ],
        ];
        let cur_spot = world.counters.spotter_assisted_hits;
        let cur_deaths = world.counters.deaths;
        let diff_hits = |t: usize| -> [u64; 3] {
            [
                cur_hits[t][0].saturating_sub(self.prev_tank_hits[t][0]),
                cur_hits[t][1].saturating_sub(self.prev_tank_hits[t][1]),
                cur_hits[t][2].saturating_sub(self.prev_tank_hits[t][2]),
            ]
        };
        let th_a = diff_hits(ta);
        let th_b = diff_hits(tb);
        let sh_a = cur_spot[ta].saturating_sub(self.prev_spot_hits[ta]);
        let sh_b = cur_spot[tb].saturating_sub(self.prev_spot_hits[tb]);
        let crushes = world
            .counters
            .tank_crushes
            .saturating_sub(self.prev_crushes);
        let reloads = world
            .counters
            .heli_reloads_completed
            .saturating_sub(self.prev_reloads);

        let any_activity = self.win_lost[0].iter().sum::<u32>() > 0
            || self.win_lost[1].iter().sum::<u32>() > 0
            || self.win_dmg_taken[0] + self.win_dmg_taken[1] >= 120.0
            || th_a.iter().sum::<u64>() > 0
            || th_b.iter().sum::<u64>() > 0
            || crushes > 0;

        if any_activity {
            let (wx, wz) = if self.win_pos_sum.2 > 0 {
                (
                    self.win_pos_sum.0 / self.win_pos_sum.2 as f32,
                    self.win_pos_sum.1 / self.win_pos_sum.2 as f32,
                )
            } else {
                (
                    world.terrain.width as f32 * 0.5,
                    world.terrain.height as f32 * 0.5,
                )
            };
            let (progress_a, aside_a) = self.axis_coords(self.team_a_id, wx, wz);
            self.combat_windows.push(CombatWindow {
                start_sec: self.win_start_sec,
                end_sec: sec,
                x: wx,
                z: wz,
                progress_a,
                aside_a,
                lost_a: self.win_lost[0],
                lost_b: self.win_lost[1],
                dmg_a_taken: self.win_dmg_taken[0],
                dmg_b_taken: self.win_dmg_taken[1],
                tank_hits_fsr_a: th_a,
                tank_hits_fsr_b: th_b,
                spotter_hits_a: sh_a,
                spotter_hits_b: sh_b,
                crushes,
                heli_reloads: reloads,
                stances_a: sample_stances(world, self.team_a_id),
                stances_b: sample_stances(world, self.team_b_id),
            });
        }

        self.win_start_sec = sec;
        self.win_lost = [[0; 4]; 2];
        self.win_dmg_taken = [0.0; 2];
        self.win_pos_sum = (0.0, 0.0, 0);
        self.prev_deaths = cur_deaths;
        self.prev_tank_hits = cur_hits;
        self.prev_spot_hits = cur_spot;
        self.prev_crushes = world.counters.tank_crushes;
        self.prev_reloads = world.counters.heli_reloads_completed;
    }

    pub fn print_micro_report(&self) {
        println!(
            "--------------------------------------------------------------------------------"
        );
        println!("MICRO DIAGNOSTICS:");
        for (side, sidx) in [("A", 0usize), ("B", 1usize)] {
            let seq: Vec<String> = self.queue_order[sidx]
                .iter()
                .map(|q| format!("{}@{}s", &q.kind[..1], q.sec))
                .collect();
            println!("  Opening queues {side}: {}", seq.join(" "));
        }
        println!("  Production builds ({}):", self.build_events.len());
        for b in &self.build_events {
            if b.event == "start" {
                println!(
                    "    t={:4}s | {} start {:8} at ({:3.0},{:3.0}) dist={:3.0} prog={:.2}",
                    b.sec, b.side, b.kind, b.x, b.z, b.dist_home, b.progress
                );
            }
        }
        if !self.transport_events.is_empty() {
            println!("  Transport ops ({}):", self.transport_events.len());
            for tr in self.transport_events.iter().take(16) {
                let loc = match (tr.x, tr.z) {
                    (Some(x), Some(z)) => format!(" ({x:.0},{z:.0})"),
                    _ => String::new(),
                };
                println!(
                    "    t={:4}s | {} {:6} n={}{}",
                    tr.sec, tr.side, tr.op, tr.units, loc
                );
            }
        }
        if !self.engineer_losses.is_empty() {
            println!("  Engineer losses ({}):", self.engineer_losses.len());
            for el in self.engineer_losses.iter().take(20) {
                println!(
                    "    t={:4}s | {} lost Eng at ({:3.0},{:3.0}) prog={:.2} cause={}",
                    el.sec, el.side, el.x, el.z, el.progress, el.cause
                );
            }
        }
        println!(
            "  Combat windows ({} shown of {}):",
            self.combat_windows.len().min(36),
            self.combat_windows.len()
        );
        for w in self.combat_windows.iter().take(36) {
            let sa = &w.stances_a;
            let sb = &w.stances_b;
            println!(
                "    {:4}-{:4}s ({:3.0},{:3.0}) p={:.2} off={:.2} | dmg={:4.0}/{:4.0} lostA={:?} lostB={:?} | A[f{}g{}s{}h{} T:{}m{}s] B[f{}g{}s{}h{} T:{}m{}s] | FSR A={}/{}/{} B={}/{}/{} spot={}/{} cr={}",
                w.start_sec,
                w.end_sec,
                w.x,
                w.z,
                w.progress_a,
                w.aside_a,
                w.dmg_a_taken,
                w.dmg_b_taken,
                w.lost_a,
                w.lost_b,
                sa.inf_fortified,
                sa.inf_garrisoned,
                sa.inf_stealthed,
                sa.inf_hold_fire,
                sa.tank_moving,
                sa.tank_shooting,
                sb.inf_fortified,
                sb.inf_garrisoned,
                sb.inf_stealthed,
                sb.inf_hold_fire,
                sb.tank_moving,
                sb.tank_shooting,
                w.tank_hits_fsr_a[0],
                w.tank_hits_fsr_a[1],
                w.tank_hits_fsr_a[2],
                w.tank_hits_fsr_b[0],
                w.tank_hits_fsr_b[1],
                w.tank_hits_fsr_b[2],
                w.spotter_hits_a,
                w.spotter_hits_b,
                w.crushes
            );
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn into_json(
        self,
        world: &World,
        seed: u64,
        map: &str,
        map_size: u32,
        mode: &str,
        swapped: bool,
        side_a_won: Option<bool>,
        edge_a: f32,
        label_a: String,
        label_b: String,
        plans: &[Vec<String>; 2],
        cmds: &[CommandBreakdown; 2],
        rejs: &[CommandRejections; 2],
        derricks_stolen: [u32; 2],
        avg_terr: [f32; 2],
    ) -> TraceJson {
        let make_side = |tid: u8, sidx: usize, label: String| -> TraceSideSummary {
            let t = tid as usize;
            let mut units_alive_end = [0u32; 4];
            for ui in 0..world.units.len() {
                if (world.units.flags[ui] & UNIT_FLAG_ALIVE) != 0 && world.units.team[ui] == tid {
                    if let Some(uk) = UnitKind::from_u8(world.units.kind[ui]) {
                        units_alive_end[uk as usize] += 1;
                    }
                }
            }
            let scrap_collected: u32 = world
                .players
                .iter()
                .filter(|p| p.team_id == tid)
                .map(|p| p.total_scrap_collected)
                .sum();
            let mut rej = rejs[t].clone();
            rej.build_site_failed = world.counters.build_placements_failed[t];
            TraceSideSummary {
                label,
                plans: plans[t].clone(),
                first_barracks_sec: self.first_bldg_sec[t][0],
                first_factory_sec: self.first_bldg_sec[t][1],
                first_helipad_sec: self.first_bldg_sec[t][2],
                prod_idle_ratio: if self.prod_total_samples[t] > 0 {
                    self.prod_idle_samples[t] as f32 / self.prod_total_samples[t] as f32
                } else {
                    0.0
                },
                avg_credit_float: if self.samples > 0 {
                    self.credit_sum[t] / self.samples as f32
                } else {
                    0.0
                },
                style: self.styles[t].clone(),
                queue_order: self.queue_order[sidx].clone(),
                units_alive_end,
                deaths_by_cause: world.counters.deaths.get(t).copied().unwrap_or_default(),
                friendly_deaths: world
                    .counters
                    .friendly_deaths
                    .get(t)
                    .copied()
                    .unwrap_or_default(),
                scrap_collected,
                derricks_stolen: derricks_stolen[t],
                avg_territory_presence: avg_terr[t],
                tank_hits_fsr: [
                    world.counters.tank_hits_front[t],
                    world.counters.tank_hits_side[t],
                    world.counters.tank_hits_rear[t],
                ],
                tank_dmg_fsr: [
                    world.counters.tank_dmg_front[t],
                    world.counters.tank_dmg_side[t],
                    world.counters.tank_dmg_rear[t],
                ],
                tank_engaged_secs: world.counters.tank_engaged_ticks[t] as f32 * SIM_TICK_DT,
                tank_lof_blocked_secs: world.counters.tank_lof_blocked_ticks[t] as f32
                    * SIM_TICK_DT,
                spotter_assisted_hits: world.counters.spotter_assisted_hits[t],
                spotter_assisted_dmg: world.counters.spotter_assisted_dmg[t],
                cmds: cmds[t].clone(),
                rejected: rej,
                timeline: self.timelines[t].clone(),
            }
        };

        TraceJson {
            seed,
            map: map.to_string(),
            map_size,
            mode: mode.to_string(),
            swapped,
            side_a_won,
            edge_a,
            duration_sec: world.tick as f32 * SIM_TICK_DT,
            team_a: make_side(self.team_a_id, 0, label_a),
            team_b: make_side(self.team_b_id, 1, label_b),
            build_events: self.build_events,
            transport_events: self.transport_events,
            engineer_losses: self.engineer_losses,
            combat_windows: self.combat_windows,
        }
    }
}

fn sample_stances(world: &World, team_id: u8) -> StanceSnapshot {
    let mut s = StanceSnapshot::default();
    for ui in 0..world.units.len() {
        let f = world.units.flags[ui];
        if (f & UNIT_FLAG_ALIVE) == 0 || world.units.team[ui] != team_id {
            continue;
        }
        match UnitKind::from_u8(world.units.kind[ui]) {
            Some(UnitKind::Infantry) => {
                s.inf_total += 1;
                if (f & UNIT_FLAG_FORTIFIED) != 0 {
                    s.inf_fortified += 1;
                }
                if (f & UNIT_FLAG_GARRISONED) != 0 {
                    s.inf_garrisoned += 1;
                }
                if (f & UNIT_FLAG_STEALTH) != 0 {
                    s.inf_stealthed += 1;
                }
                if (f & UNIT_FLAG_HOLD_FIRE) != 0 {
                    s.inf_hold_fire += 1;
                }
            }
            Some(UnitKind::Tank) => {
                s.tank_total += 1;
                if (f & UNIT_FLAG_MOVING) != 0 {
                    s.tank_moving += 1;
                }
                if (f & UNIT_FLAG_SHOOTING) != 0 {
                    s.tank_shooting += 1;
                }
            }
            Some(UnitKind::Helicopter) => {
                s.heli_total += 1;
                if (f & UNIT_FLAG_DOCKED) != 0 {
                    s.heli_docked += 1;
                }
            }
            _ => {}
        }
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use rts_sim::types::{MapId, MatchConfig};

    #[test]
    fn micro_tracer_tracks_death_and_axis_coords() {
        let mut cfg = MatchConfig::symmetric_sized(101, 2, 2, 256, 256);
        cfg.map = MapId::AlpineVillage;
        let mut world = World::new_match(cfg);
        let home = [(40.0, 40.0), (216.0, 216.0)];
        let mut tracer = MicroTracer::new(&world, 0, 1, home);
        let (p_mid, a_mid) = tracer.axis_coords(0, 128.0, 128.0);
        assert!((p_mid - 0.5).abs() < 1e-3);
        assert!(a_mid < 1e-3);

        // Kill team 0's starting engineer and verify EngineerLoss is captured.
        let ei = (0..world.units.len())
            .find(|&i| world.units.team[i] == 0 && world.units.kind[i] == UnitKind::Engineer as u8)
            .unwrap();
        world.units.flags[ei] &= !UNIT_FLAG_ALIVE;
        tracer.sync_units(&world, 15);
        assert_eq!(tracer.engineer_losses.len(), 1);
        assert_eq!(tracer.engineer_losses[0].side, "A");
        assert_eq!(tracer.engineer_losses[0].sec, 15);
        assert_eq!(tracer.combat_windows.len(), 1);
        assert_eq!(tracer.combat_windows[0].lost_a[0], 1);
    }
}
