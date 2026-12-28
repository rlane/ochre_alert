//! Rich per-match and aggregate RTS telemetry for self-play diagnostics.

use std::collections::BTreeMap;

use rts_ai::Thought;
use rts_sim::types::{KillCause, MapId, KILL_CAUSES, SIM_TICK_HZ};
use rts_sim::PlayerCommand;
use serde::{Deserialize, Serialize};

/// Breakdown of issued commands by category (helps diagnose APM allocation!).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CommandBreakdown {
    pub move_cmd: u64,
    pub formation_move: u64,
    pub attack_entity: u64,
    pub queue_unit: u64,
    pub build_order: u64,
    pub repair_assist: u64,
    pub collect_scrap: u64,
    pub fortify: u64,
    pub garrison: u64,
    pub heli_reload: u64,
    #[serde(default)]
    pub hold_fire: u64,
    #[serde(default)]
    pub repair_unit: u64,
    #[serde(default)]
    pub repair_at_building: u64,
    #[serde(default)]
    pub eject_docked: u64,
    #[serde(default)]
    pub artillery_call: u64,
    #[serde(default)]
    pub smoke_call: u64,
    #[serde(default)]
    pub map_ping: u64,
    #[serde(default)]
    pub transport: u64,
    pub other: u64,
}

impl CommandBreakdown {
    pub fn record(&mut self, cmd: &PlayerCommand) {
        match cmd {
            PlayerCommand::Move { .. } | PlayerCommand::AttackMove { .. } => self.move_cmd += 1,
            PlayerCommand::FormationMove { .. } => self.formation_move += 1,
            PlayerCommand::AttackEntity { .. } => self.attack_entity += 1,
            PlayerCommand::QueueUnit { .. } => self.queue_unit += 1,
            PlayerCommand::BuildOrder { .. } => self.build_order += 1,
            PlayerCommand::RepairOrAssist { .. } => self.repair_assist += 1,
            PlayerCommand::CollectScrap { .. } => self.collect_scrap += 1,
            PlayerCommand::Fortify { .. } => self.fortify += 1,
            PlayerCommand::Garrison { .. } | PlayerCommand::Ungarrison { .. } => self.garrison += 1,
            PlayerCommand::HelipadReload { .. } => self.heli_reload += 1,
            PlayerCommand::HoldFire { .. } => self.hold_fire += 1,
            PlayerCommand::RepairUnit { .. } => self.repair_unit += 1,
            PlayerCommand::RepairAtBuilding { .. } => self.repair_at_building += 1,
            PlayerCommand::EjectDocked { .. } => self.eject_docked += 1,
            PlayerCommand::ArtilleryCall { .. } => self.artillery_call += 1,
            PlayerCommand::SmokeCall { .. } => self.smoke_call += 1,
            PlayerCommand::MapPing { .. } => self.map_ping += 1,
            PlayerCommand::LoadTransport { .. } | PlayerCommand::UnloadTransport { .. } => {
                self.transport += 1;
            }
            PlayerCommand::Stop { .. }
            | PlayerCommand::EngineerAutoMode { .. }
            | PlayerCommand::CancelQueue { .. }
            | PlayerCommand::SetRally { .. } => self.other += 1,
        }
    }

    pub fn add_assign(&mut self, o: &Self) {
        self.move_cmd += o.move_cmd;
        self.formation_move += o.formation_move;
        self.attack_entity += o.attack_entity;
        self.queue_unit += o.queue_unit;
        self.build_order += o.build_order;
        self.repair_assist += o.repair_assist;
        self.collect_scrap += o.collect_scrap;
        self.fortify += o.fortify;
        self.garrison += o.garrison;
        self.heli_reload += o.heli_reload;
        self.hold_fire += o.hold_fire;
        self.repair_unit += o.repair_unit;
        self.repair_at_building += o.repair_at_building;
        self.eject_docked += o.eject_docked;
        self.artillery_call += o.artillery_call;
        self.smoke_call += o.smoke_call;
        self.map_ping += o.map_ping;
        self.transport += o.transport;
        self.other += o.other;
    }

    pub fn total(&self) -> u64 {
        self.move_cmd
            + self.formation_move
            + self.attack_entity
            + self.queue_unit
            + self.build_order
            + self.repair_assist
            + self.collect_scrap
            + self.fortify
            + self.garrison
            + self.heli_reload
            + self.hold_fire
            + self.repair_unit
            + self.repair_at_building
            + self.eject_docked
            + self.artillery_call
            + self.smoke_call
            + self.map_ping
            + self.transport
            + self.other
    }
}

/// Breakdown of commands rejected or wasted by the simulation (still consumed APM).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CommandRejections {
    /// `BuildOrder` issued for an invalid site or non-production kind.
    pub build_invalid: u64,
    /// Engineer arrived at a `BuildOrder` site and failed placement (blocked or unaffordable).
    pub build_site_failed: u64,
    /// `QueueUnit` rejected (insufficient credits, supply cap, full queue, or dead/wrong building).
    pub queue_failed: u64,
    /// `ArtilleryCall` or `SmokeCall` rejected (unexplored FoW, cooldown, low credits, or OOB).
    pub barrage_rejected: u64,
    /// `CollectScrap` with explicit `scrap_id != 0` targeting vanished/inactive scrap.
    pub scrap_missing: u64,
    /// `AttackEntity` targeting a dead, missing, or indestructible entity (e.g. Oil Derrick).
    pub target_invalid: u64,
    /// `HoldFire` or `Fortify` where every targeted unit was already in the requested state.
    pub redundant_toggle: u64,
    /// Unit command whose `unit_ids` contained zero alive owned units of the required kind.
    pub no_valid_units: u64,
    /// `MapPing` rejected by rate limit or invalid coordinates.
    pub ping_rate_limited: u64,
}

impl CommandRejections {
    pub fn add_assign(&mut self, o: &Self) {
        self.build_invalid += o.build_invalid;
        self.build_site_failed += o.build_site_failed;
        self.queue_failed += o.queue_failed;
        self.barrage_rejected += o.barrage_rejected;
        self.scrap_missing += o.scrap_missing;
        self.target_invalid += o.target_invalid;
        self.redundant_toggle += o.redundant_toggle;
        self.no_valid_units += o.no_valid_units;
        self.ping_rate_limited += o.ping_rate_limited;
    }

    pub fn total(&self) -> u64 {
        self.build_invalid
            + self.build_site_failed
            + self.queue_failed
            + self.barrage_rejected
            + self.scrap_missing
            + self.target_invalid
            + self.redundant_toggle
            + self.no_valid_units
            + self.ping_rate_limited
    }
}

/// Periodic match snapshot for diagnosing why a bot won or lost.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TimelinePoint {
    pub sec: u32,
    pub credits: f32,
    pub prod_bldgs: u16,
    pub prod_hp: f32,
    pub eng: u16,
    pub inf: u16,
    pub tank: u16,
    pub heli: u16,
    #[serde(default)]
    pub derricks: u8,
    pub scrap_collected: u32,
    /// Units queued so far (`[Eng, Inf, Tank, Heli]`).
    #[serde(default)]
    pub trained: [u32; 4],
}

/// What an opponent would notice about a team, apart from what it builds.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct StyleMetrics {
    /// When a second production building of a kind was finished.
    pub second_barracks_sec: Option<f32>,
    pub second_factory_sec: Option<f32>,
    /// When combat units worth [`Self::ATTACK_CREDITS`] per player were first in the enemy's half.
    pub first_attack_sec: Option<f32>,
    /// Sums over combat units, once per second, weighted by their cost.
    pub army: f64,
    /// How far they are from the own base (0) to the enemy's (1).
    pub army_progress: f64,
    /// Those in the enemy's half.
    pub attackers: f64,
    /// How far these are from the line between the bases, in units of the distance between them.
    pub attackers_aside: f64,
    /// Those of them that are near the enemy's base.
    pub attackers_at_base: f64,
}

impl StyleMetrics {
    pub const ATTACK_CREDITS: f32 = 320.0;
}

/// What a bot thought, and when.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LoggedThought {
    pub player_id: u8,
    pub tick: u32,
    #[serde(flatten)]
    pub thought: Thought,
}

impl std::fmt::Display for LoggedThought {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let t = &self.thought;
        write!(
            f,
            "p{} {}: {} | \"{}\"",
            self.player_id, t.tag, t.why, t.text
        )
    }
}

/// Complete telemetry for one team (Side A or Side B) in a single match.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TeamMetrics {
    /// The plan that each player of the team followed, empty for a bot with only one way to play.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub plans: Vec<String>,
    /// Where and when the team fought, for telling plans apart.
    #[serde(default)]
    pub style: StyleMetrics,
    pub avg_credit_float: f32,
    pub peak_credit_float: f32,
    pub first_barracks_sec: Option<f32>,
    pub first_factory_sec: Option<f32>,
    pub first_helipad_sec: Option<f32>,
    /// Fraction of sampled seconds where >=1 complete production building was idle while credits >= 80.
    pub prod_idle_ratio: f32,
    /// Total units trained (`[Eng, Inf, Tank, Heli]`) inferred from player/unit tracking.
    pub units_trained: [u32; 4],
    /// Total units alive at match end (`[Eng, Inf, Tank, Heli]`).
    pub units_alive_end: [u32; 4],
    /// Total units lost (`player.units_lost`).
    pub total_units_lost: u32,
    /// Units lost by `[Eng, Inf, Tank, Heli]` and what last hurt them (`KillCause as usize`).
    #[serde(default)]
    pub deaths_by_cause: [[u32; KILL_CAUSES]; 4],
    /// Of those, the ones last hurt by their own team (`[Eng, Inf, Tank, Heli]`).
    #[serde(default)]
    pub friendly_deaths: [u32; 4],
    /// Total credit value of units trained (estimate of spending efficiency).
    pub army_credits_spent: f32,
    /// Total credit value of surviving army at match end.
    pub final_army_value: f32,
    /// Total remaining HP of production buildings at match end.
    pub final_bldg_hp: f32,
    pub final_bldg_count: u16,
    /// Total scrap credits collected by this team.
    pub scrap_collected: u32,
    /// Number of Oil Derrick captures/flips achieved by this team.
    #[serde(default)]
    pub derricks_captured: u32,
    /// Total Oil Derrick-seconds held by this team across the match.
    #[serde(default)]
    pub derrick_held_secs: f32,
    /// Total bonus credits generated by Oil Derricks for this team (`+1 cr/s` per player per Derrick).
    #[serde(default)]
    pub derrick_bonus_credits: f32,
    /// Number of Oil Derricks stolen directly from the enemy team (excluding neutral captures).
    #[serde(default)]
    pub derricks_stolen: u32,
    /// Time-integrated average credit value of alive units positioned forward of home/dock zone.
    #[serde(default)]
    pub avg_territory_presence: f32,
    /// Incoming Tank ordnance hit counts classified by `[front, side, rear]` armor zones.
    #[serde(default)]
    pub tank_hits_taken_fsr: [u64; 3],
    /// Incoming Tank ordnance damage classified by `[front, side, rear]` armor zones.
    #[serde(default)]
    pub tank_dmg_taken_fsr: [f32; 3],
    /// Number of hits landed beyond the shooter's own vision radius (spotter-assisted fire).
    #[serde(default)]
    pub spotter_assisted_hits: u64,
    /// Damage landed beyond the shooter's own vision radius (spotter-assisted fire).
    #[serde(default)]
    pub spotter_assisted_dmg: f32,
    /// Tank-seconds spent aiming at a combat target (`UNIT_FLAG_LOF_BLOCKED` denominator).
    #[serde(default)]
    pub tank_engaged_secs: f32,
    /// Tank-seconds spent holding fire due to an allied Tank in the firing corridor.
    #[serde(default)]
    pub tank_lof_blocked_secs: f32,
    /// Commands rejected or wasted by the simulation (counted separately from Arena APM drops).
    #[serde(default)]
    pub rejected_cmds: CommandRejections,
    /// Average APM per player on this team.
    pub mean_apm: f32,
    /// Max rolling 60-second APM observed across all players on this team (MUST be <= 100.0).
    pub peak_apm: f32,
    /// Max 1-second burst observed across all players on this team (MUST be <= 6).
    pub peak_burst: usize,
    /// Commands rejected by the independent Arena APM enforcer.
    pub arena_apm_dropped: u64,
    pub cmds: CommandBreakdown,
    pub timeline: Vec<TimelinePoint>,
    /// Everything this team's bots said, with the reasons behind each strategy shift.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub thoughts: Vec<LoggedThought>,
}

impl TeamMetrics {
    pub fn shifts(&self) -> impl Iterator<Item = &LoggedThought> {
        self.thoughts.iter().filter(|t| t.thought.is_shift)
    }
}

/// Average strategy shifts per match by tag, most frequent first.
fn shift_frequency<'a>(teams: impl Iterator<Item = &'a TeamMetrics>, games: f32) -> String {
    let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
    for logged in teams.flat_map(TeamMetrics::shifts) {
        *counts.entry(&logged.thought.tag).or_default() += 1;
    }
    let mut counts: Vec<_> = counts.into_iter().collect();
    counts.sort_by_key(|&(_, n)| std::cmp::Reverse(n));
    let parts: Vec<String> = counts
        .into_iter()
        .map(|(tag, n)| format!("{tag}={:.1}", n as f32 / games))
        .collect();
    if parts.is_empty() {
        "none".to_string()
    } else {
        parts.join(" ")
    }
}

/// `Tank 9.1 [TankShell 5.2, HeliRocket 2.1] | Heli ...`: losses per victim kind with their causes,
/// largest first, divided by `games`. Friendly-fire losses are listed as `FF`.
pub fn loss_causes(deaths: &[[f32; KILL_CAUSES]; 4], friendly: &[f32; 4], games: f32) -> String {
    const NAMES: [&str; 4] = ["Eng", "Inf", "Tank", "Heli"];
    let mut parts = Vec::new();
    for kind in [3, 2, 1, 0] {
        let total: f32 = deaths[kind].iter().sum();
        if total <= 0.0 {
            continue;
        }
        let mut causes: Vec<(KillCause, f32)> = KillCause::ALL
            .iter()
            .map(|&c| (c, deaths[kind][c as usize]))
            .filter(|&(_, n)| n > 0.0)
            .collect();
        causes.sort_by(|a, b| b.1.total_cmp(&a.1));
        let mut list: Vec<String> = causes
            .iter()
            .map(|(c, n)| format!("{} {:.1}", c.label(), n / games))
            .collect();
        if friendly[kind] > 0.0 {
            list.push(format!("FF {:.1}", friendly[kind] / games));
        }
        parts.push(format!(
            "{} {:.1} [{}]",
            NAMES[kind],
            total / games,
            list.join(", ")
        ));
    }
    if parts.is_empty() {
        "none".to_string()
    } else {
        parts.join(" | ")
    }
}

/// Sums `deaths_by_cause` / `friendly_deaths` over `teams` as floats.
fn sum_losses<'a>(
    teams: impl Iterator<Item = &'a TeamMetrics>,
) -> ([[f32; KILL_CAUSES]; 4], [f32; 4]) {
    let mut deaths = [[0.0_f32; KILL_CAUSES]; 4];
    let mut friendly = [0.0_f32; 4];
    for t in teams {
        for k in 0..4 {
            for c in 0..KILL_CAUSES {
                deaths[k][c] += t.deaths_by_cause[k][c] as f32;
            }
            friendly[k] += t.friendly_deaths[k] as f32;
        }
    }
    (deaths, friendly)
}

fn default_map_size() -> u32 {
    256
}

/// Complete report for a single match between Side A (`spec_a`) and Side B (`spec_b`).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MatchReport {
    pub seed: u64,
    pub map: String,
    #[serde(default = "default_map_size")]
    pub map_size: u32,
    pub mode: String,
    /// True if Side A was placed on Team 1 instead of Team 0.
    pub swapped: bool,
    /// `Some(true)` = Side A won, `Some(false)` = Side B won, `None` = timeout/draw.
    pub side_a_won: Option<bool>,
    /// How far Side A was ahead, in `[0.0, 1.0]` (`1.0` = A won, `0.0` = B won, `0.1..0.9` = timeout).
    /// Only a diagnostic: the league counts [`MatchReport::points_a`].
    #[serde(alias = "score_a")]
    pub edge_a: f32,
    pub ticks: u32,
    pub duration_sec: f32,
    pub team_a: TeamMetrics,
    pub team_b: TeamMetrics,
    pub friendly_fire_hits: u64,
    pub tank_crushes: u64,
    pub heli_reloads: u64,
    pub scrap_spawned: u64,
    pub scrap_collected_count: u64,
    pub scrap_destroyed: u64,
    pub fortifies_completed: u64,
}

/// What a side can get at most for being ahead when the time runs out.
pub const MAX_TIMEOUT_POINTS: f32 = 0.25;

/// What the league counts for a side that `won` (`None` = timeout) with this `edge`
/// (see [`MatchReport::edge_a`]): 1 for a win and 0 for a loss. When the time runs out, the side
/// that is ahead gets a little, in proportion to its lead, so that map control pays. The other
/// side gets nothing, and neither does anyone in an even deadlock.
pub fn league_points(won: Option<bool>, edge: f32) -> f32 {
    // The edge of a timeout is at most 0.9
    const MAX_LEAD: f32 = 0.4;
    match won {
        Some(won) => f32::from(won),
        None => MAX_TIMEOUT_POINTS * ((edge - 0.5) / MAX_LEAD).clamp(0.0, 1.0),
    }
}

impl MatchReport {
    pub fn points_a(&self) -> f32 {
        league_points(self.side_a_won, self.edge_a)
    }

    pub fn points_b(&self) -> f32 {
        league_points(self.side_a_won.map(|won| !won), 1.0 - self.edge_a)
    }
}

/// Aggregated head-to-head evaluation summary across a tournament suite.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EvalSummary {
    pub name_a: String,
    pub name_b: String,
    pub mode: String,
    pub suite: String,
    pub games: usize,
    pub wins_a: usize,
    pub wins_b: usize,
    pub timeouts: usize,
    pub timeout_edge_a: usize,
    pub timeout_edge_b: usize,
    /// Strict decisive win rate (`wins_a / (wins_a + wins_b)` if any decisive, else 0.5).
    pub decisive_winrate_a: f32,
    /// Mean of [`league_points`]. A timeout gives little, so A and B may add up to less than 1.
    pub mean_points_a: f32,
    pub mean_points_b: f32,
    /// Mean of [`MatchReport::edge_a`]: who was ahead, timeouts included. Only a diagnostic.
    pub mean_edge_a: f32,
    /// Estimated Elo delta of A over B from the decided games (`400 * log10(p / (1 - p))`, clamped).
    pub elo_delta_a: f32,
    pub avg_duration_sec: f32,
    pub max_peak_apm_a: f32,
    pub max_peak_apm_b: f32,
    pub mean_apm_a: f32,
    pub mean_apm_b: f32,
    pub total_arena_dropped_a: u64,
    pub total_arena_dropped_b: u64,
    pub reports: Vec<MatchReport>,
}

impl EvalSummary {
    pub fn from_reports(
        name_a: String,
        name_b: String,
        mode: String,
        suite: String,
        reports: Vec<MatchReport>,
    ) -> Self {
        let games = reports.len().max(1);
        let mut wins_a = 0usize;
        let mut wins_b = 0usize;
        let mut timeouts = 0usize;
        let mut timeout_edge_a = 0usize;
        let mut timeout_edge_b = 0usize;
        let mut sum_edge_a = 0.0_f32;
        let mut sum_points_a = 0.0_f32;
        let mut sum_points_b = 0.0_f32;
        let mut sum_dur = 0.0_f32;
        let mut max_peak_apm_a = 0.0_f32;
        let mut max_peak_apm_b = 0.0_f32;
        let mut sum_apm_a = 0.0_f32;
        let mut sum_apm_b = 0.0_f32;
        let mut dropped_a = 0u64;
        let mut dropped_b = 0u64;

        for r in &reports {
            match r.side_a_won {
                Some(true) => wins_a += 1,
                Some(false) => wins_b += 1,
                None => {
                    timeouts += 1;
                    if r.edge_a > 0.52 {
                        timeout_edge_a += 1;
                    } else if r.edge_a < 0.48 {
                        timeout_edge_b += 1;
                    }
                }
            }
            sum_edge_a += r.edge_a;
            sum_points_a += r.points_a();
            sum_points_b += r.points_b();
            sum_dur += r.duration_sec;
            max_peak_apm_a = max_peak_apm_a.max(r.team_a.peak_apm);
            max_peak_apm_b = max_peak_apm_b.max(r.team_b.peak_apm);
            sum_apm_a += r.team_a.mean_apm;
            sum_apm_b += r.team_b.mean_apm;
            dropped_a += r.team_a.arena_apm_dropped;
            dropped_b += r.team_b.arena_apm_dropped;
        }

        let decisive = wins_a + wins_b;
        let decisive_winrate_a = if decisive > 0 {
            wins_a as f32 / decisive as f32
        } else {
            0.5
        };
        let p = decisive_winrate_a.clamp(0.01, 0.99);
        let elo_delta_a = 400.0 * (p / (1.0 - p)).log10();

        Self {
            name_a,
            name_b,
            mode,
            suite,
            games: reports.len(),
            wins_a,
            wins_b,
            timeouts,
            timeout_edge_a,
            timeout_edge_b,
            decisive_winrate_a,
            mean_points_a: sum_points_a / games as f32,
            mean_points_b: sum_points_b / games as f32,
            mean_edge_a: sum_edge_a / games as f32,
            elo_delta_a,
            avg_duration_sec: sum_dur / (games as f32),
            max_peak_apm_a,
            max_peak_apm_b,
            mean_apm_a: sum_apm_a / (games as f32),
            mean_apm_b: sum_apm_b / (games as f32),
            total_arena_dropped_a: dropped_a,
            total_arena_dropped_b: dropped_b,
            reports,
        }
    }

    pub fn print_detailed_report(&self, dump_losses: usize) {
        let n = self.reports.len().max(1) as f32;
        println!(
            "================================================================================"
        );
        println!(
            "SELF-PLAY EVAL: {} (A)  vs  {} (B)  | mode={} suite={} games={}",
            self.name_a, self.name_b, self.mode, self.suite, self.games
        );
        println!(
            "--------------------------------------------------------------------------------"
        );
        println!(
            "RESULT: A Wins={} | B Wins={} | Timeouts={} (Edge A={} / B={})",
            self.wins_a, self.wins_b, self.timeouts, self.timeout_edge_a, self.timeout_edge_b
        );
        println!(
            "SCORE : A = {:5.1}% | B = {:5.1}% (timeout: up to 25% for the side ahead, 0 for the other) | Decisive WR A = {:5.1}% | Est Elo Delta = {:+.1} | Avg Len = {:.1}s",
            self.mean_points_a * 100.0,
            self.mean_points_b * 100.0,
            self.decisive_winrate_a * 100.0,
            self.elo_delta_a,
            self.avg_duration_sec
        );
        println!(
            "AHEAD : A = {:5.1}% (who was ahead, timeouts included; does not count)",
            self.mean_edge_a * 100.0
        );
        println!(
            "APM   : A mean={:5.1} peak={:5.1} (drop={}) | B mean={:5.1} peak={:5.1} (drop={})",
            self.mean_apm_a,
            self.max_peak_apm_a,
            self.total_arena_dropped_a,
            self.mean_apm_b,
            self.max_peak_apm_b,
            self.total_arena_dropped_b
        );

        // Side-by-side average macro/combat telemetry
        let avg_f = |f: fn(&TeamMetrics) -> f32| -> (f32, f32) {
            let sa: f32 = self.reports.iter().map(|r| f(&r.team_a)).sum();
            let sb: f32 = self.reports.iter().map(|r| f(&r.team_b)).sum();
            (sa / n, sb / n)
        };
        let avg_opt = |f: fn(&TeamMetrics) -> Option<f32>| -> (String, String) {
            let fmt = |vals: Vec<f32>| -> String {
                if vals.is_empty() {
                    "  n/a".to_string()
                } else {
                    let avg = vals.iter().sum::<f32>() / vals.len() as f32;
                    format!("{:5.1}s", avg)
                }
            };
            let va: Vec<f32> = self.reports.iter().filter_map(|r| f(&r.team_a)).collect();
            let vb: Vec<f32> = self.reports.iter().filter_map(|r| f(&r.team_b)).collect();
            (fmt(va), fmt(vb))
        };

        let (flt_a, flt_b) = avg_f(|t| t.avg_credit_float);
        let (idl_a, idl_b) = avg_f(|t| t.prod_idle_ratio * 100.0);
        let (scr_a, scr_b) = avg_f(|t| t.scrap_collected as f32);
        let (dcap_a, dcap_b) = avg_f(|t| t.derricks_captured as f32);
        let (dstl_a, dstl_b) = avg_f(|t| t.derricks_stolen as f32);
        let (dsec_a, dsec_b) = avg_f(|t| t.derrick_held_secs);
        let (dcr_a, dcr_b) = avg_f(|t| t.derrick_bonus_credits);
        let (terr_a, terr_b) = avg_f(|t| t.avg_territory_presence);
        let (spot_h_a, spot_h_b) = avg_f(|t| t.spotter_assisted_hits as f32);
        let (spot_d_a, spot_d_b) = avg_f(|t| t.spotter_assisted_dmg);
        let (fsr_a, fsr_b) = (
            [
                avg_f(|t| t.tank_dmg_taken_fsr[0]).0,
                avg_f(|t| t.tank_dmg_taken_fsr[1]).0,
                avg_f(|t| t.tank_dmg_taken_fsr[2]).0,
            ],
            [
                avg_f(|t| t.tank_dmg_taken_fsr[0]).1,
                avg_f(|t| t.tank_dmg_taken_fsr[1]).1,
                avg_f(|t| t.tank_dmg_taken_fsr[2]).1,
            ],
        );
        let flank_pct = |fsr: [f32; 3]| -> f32 {
            let tot = fsr[0] + fsr[1] + fsr[2];
            if tot > 0.0 {
                (fsr[1] + fsr[2]) * 100.0 / tot
            } else {
                0.0
            }
        };
        let rear_pct = |fsr: [f32; 3]| -> f32 {
            let tot = fsr[0] + fsr[1] + fsr[2];
            if tot > 0.0 {
                fsr[2] * 100.0 / tot
            } else {
                0.0
            }
        };
        let (eng_s_a, eng_s_b) = avg_f(|t| t.tank_engaged_secs);
        let (lof_s_a, lof_s_b) = avg_f(|t| t.tank_lof_blocked_secs);
        let lof_pct = |lof: f32, eng: f32| -> f32 {
            if eng > 0.0 {
                lof * 100.0 / eng
            } else {
                0.0
            }
        };
        let (spn_a, spn_b) = avg_f(|t| t.army_credits_spent);
        let (lst_a, lst_b) = avg_f(|t| t.total_units_lost as f32);
        let (bhp_a, bhp_b) = avg_f(|t| t.final_bldg_hp);
        let (arm_a, arm_b) = avg_f(|t| t.final_army_value);
        let (brk_a, brk_b) = avg_opt(|t| t.first_barracks_sec);
        let (fac_a, fac_b) = avg_opt(|t| t.first_factory_sec);
        let (hel_a, hel_b) = avg_opt(|t| t.first_helipad_sec);

        let mut tr_a = [0.0_f32; 4];
        let mut tr_b = [0.0_f32; 4];
        let mut cmd_a = CommandBreakdown::default();
        let mut cmd_b = CommandBreakdown::default();
        let mut rej_a = CommandRejections::default();
        let mut rej_b = CommandRejections::default();
        let mut ff_sum = 0.0_f32;
        let mut cr_sum = 0.0_f32;
        let mut rl_sum = 0.0_f32;
        let mut sd_sum = 0.0_f32;
        let mut ss_sum = 0.0_f32;
        for r in &self.reports {
            for k in 0..4 {
                tr_a[k] += r.team_a.units_trained[k] as f32;
                tr_b[k] += r.team_b.units_trained[k] as f32;
            }
            cmd_a.add_assign(&r.team_a.cmds);
            cmd_b.add_assign(&r.team_b.cmds);
            rej_a.add_assign(&r.team_a.rejected_cmds);
            rej_b.add_assign(&r.team_b.rejected_cmds);
            ff_sum += r.friendly_fire_hits as f32;
            cr_sum += r.tank_crushes as f32;
            rl_sum += r.heli_reloads as f32;
            sd_sum += r.scrap_destroyed as f32;
            ss_sum += r.scrap_spawned as f32;
        }

        println!(
            "--------------------------------------------------------------------------------"
        );
        println!("TELEMETRY (per-match avg)       |      Side A       |      Side B");
        println!(
            "  Credit Float (avg unspent)    | {:10.0} cr     | {:10.0} cr",
            flt_a, flt_b
        );
        println!(
            "  Prod Idle Ratio               | {:10.1}%       | {:10.1}%",
            idl_a, idl_b
        );
        println!(
            "  1st Barracks / Factory / Heli | {} / {} / {} | {} / {} / {}",
            brk_a, fac_a, hel_a, brk_b, fac_b, hel_b
        );
        println!(
            "  Scrap Collected               | {:10.0} cr     | {:10.0} cr",
            scr_a, scr_b
        );
        println!(
            "  Oil Derricks (Cap/Stol/Held/Cr)| {:2.1}/{:2.1}/{:4.0}s/{:4.0}| {:2.1}/{:2.1}/{:4.0}s/{:4.0}",
            dcap_a, dstl_a, dsec_a, dcr_a, dcap_b, dstl_b, dsec_b, dcr_b
        );
        println!(
            "  Avg Territory Presence (fwd)  | {:10.0} cr     | {:10.0} cr",
            terr_a, terr_b
        );
        println!(
            "  Tank Dmg Taken F/S/R (Flk/Rr) | {:4.0}/{:4.0}/{:4.0} ({:4.1}/{:4.1}%) | {:4.0}/{:4.0}/{:4.0} ({:4.1}/{:4.1}%)",
            fsr_a[0], fsr_a[1], fsr_a[2], flank_pct(fsr_a), rear_pct(fsr_a),
            fsr_b[0], fsr_b[1], fsr_b[2], flank_pct(fsr_b), rear_pct(fsr_b)
        );
        println!(
            "  Tank LOF Blocked (s / %eng)   | {:5.1}s ({:4.1}%)    | {:5.1}s ({:4.1}%)",
            lof_s_a,
            lof_pct(lof_s_a, eng_s_a),
            lof_s_b,
            lof_pct(lof_s_b, eng_s_b)
        );
        println!(
            "  Spotter Fire (>vision)        | {:4.1}h / {:6.0}d | {:4.1}h / {:6.0}d",
            spot_h_a, spot_d_a, spot_h_b, spot_d_b
        );
        println!(
            "  Army Credits Trained          | {:10.0} cr     | {:10.0} cr",
            spn_a, spn_b
        );
        println!(
            "  Units Trained (E/I/T/H)       | {:3.1}/{:4.1}/{:4.1}/{:3.1} | {:3.1}/{:4.1}/{:4.1}/{:3.1}",
            tr_a[0] / n, tr_a[1] / n, tr_a[2] / n, tr_a[3] / n,
            tr_b[0] / n, tr_b[1] / n, tr_b[2] / n, tr_b[3] / n,
        );
        println!(
            "  Units Lost                    | {:10.1}        | {:10.1}",
            lst_a, lst_b
        );
        let (da, fa) = sum_losses(self.reports.iter().map(|r| &r.team_a));
        let (db, fb) = sum_losses(self.reports.iter().map(|r| &r.team_b));
        println!(
            "  Losses by cause A (avg/match): {}",
            loss_causes(&da, &fa, n)
        );
        println!(
            "  Losses by cause B (avg/match): {}",
            loss_causes(&db, &fb, n)
        );
        println!(
            "  End Army Value / Bldg HP      | {:6.0} / {:7.0} | {:6.0} / {:7.0}",
            arm_a, bhp_a, arm_b, bhp_b
        );
        println!(
            "  Global Mechanics (avg/match)  | FF={:.1} Crush={:.1} HeliReload={:.1} ScrapSpwn={:.1} ScrapDestr={:.1}",
            ff_sum / n, cr_sum / n, rl_sum / n, ss_sum / n, sd_sum / n
        );
        println!(
            "  Cmds A (tot={}): Mov={} Form={} Atk={} Q={} Bld={} Rep={} Scr={} Frt={} Gar={} Rel={} | Arty={} Smk={} Dock={} FldR={} HF={} Ping={}",
            cmd_a.total(), cmd_a.move_cmd, cmd_a.formation_move, cmd_a.attack_entity, cmd_a.queue_unit,
            cmd_a.build_order, cmd_a.repair_assist, cmd_a.collect_scrap, cmd_a.fortify, cmd_a.garrison, cmd_a.heli_reload,
            cmd_a.artillery_call, cmd_a.smoke_call, cmd_a.repair_at_building, cmd_a.repair_unit, cmd_a.hold_fire, cmd_a.map_ping
        );
        println!(
            "  Cmds B (tot={}): Mov={} Form={} Atk={} Q={} Bld={} Rep={} Scr={} Frt={} Gar={} Rel={} | Arty={} Smk={} Dock={} FldR={} HF={} Ping={}",
            cmd_b.total(), cmd_b.move_cmd, cmd_b.formation_move, cmd_b.attack_entity, cmd_b.queue_unit,
            cmd_b.build_order, cmd_b.repair_assist, cmd_b.collect_scrap, cmd_b.fortify, cmd_b.garrison, cmd_b.heli_reload,
            cmd_b.artillery_call, cmd_b.smoke_call, cmd_b.repair_at_building, cmd_b.repair_unit, cmd_b.hold_fire, cmd_b.map_ping
        );
        println!(
            "  Rejected A (tot={}): BldInv={} BldFail={} Q={} Bar={} Scr={} Tgt={} Tog={} NoU={} Png={}",
            rej_a.total(), rej_a.build_invalid, rej_a.build_site_failed, rej_a.queue_failed,
            rej_a.barrage_rejected, rej_a.scrap_missing, rej_a.target_invalid,
            rej_a.redundant_toggle, rej_a.no_valid_units, rej_a.ping_rate_limited
        );
        println!(
            "  Rejected B (tot={}): BldInv={} BldFail={} Q={} Bar={} Scr={} Tgt={} Tog={} NoU={} Png={}",
            rej_b.total(), rej_b.build_invalid, rej_b.build_site_failed, rej_b.queue_failed,
            rej_b.barrage_rejected, rej_b.scrap_missing, rej_b.target_invalid,
            rej_b.redundant_toggle, rej_b.no_valid_units, rej_b.ping_rate_limited
        );

        println!(
            "  Strategy shifts A (avg/match): {}",
            shift_frequency(self.reports.iter().map(|r| &r.team_a), n)
        );
        println!(
            "  Strategy shifts B (avg/match): {}",
            shift_frequency(self.reports.iter().map(|r| &r.team_b), n)
        );

        // Per-map breakdown
        println!(
            "--------------------------------------------------------------------------------"
        );
        for map in MapId::ALL.map(MapId::id) {
            let sub: Vec<&MatchReport> = self.reports.iter().filter(|r| r.map == map).collect();
            if sub.is_empty() {
                continue;
            }
            let wa = sub.iter().filter(|r| r.side_a_won == Some(true)).count();
            let wb = sub.iter().filter(|r| r.side_a_won == Some(false)).count();
            let to = sub.iter().filter(|r| r.side_a_won.is_none()).count();
            let sc = sub.iter().map(|r| r.points_a()).sum::<f32>() / sub.len() as f32;
            println!(
                "  Map {:16} | A_W={} B_W={} TO={} | Score A = {:5.1}%",
                map,
                wa,
                wb,
                to,
                sc * 100.0
            );
        }

        // Automatic top-3 worst/fastest loss triage + optional full loss post-mortem timelines
        let mut losses: Vec<&MatchReport> = self
            .reports
            .iter()
            .filter(|r| r.side_a_won == Some(false) || (r.side_a_won.is_none() && r.edge_a < 0.5))
            .collect();
        losses.sort_by(|a, b| {
            a.edge_a
                .total_cmp(&b.edge_a)
                .then_with(|| a.duration_sec.total_cmp(&b.duration_sec))
        });
        if !losses.is_empty() {
            println!(
                "--------------------------------------------------------------------------------"
            );
            println!("WORST / FASTEST LOSSES FOR SIDE A (top 3 seeds for `trace --seed <S>`):");
            for r in losses.iter().take(3) {
                let fac = r
                    .team_a
                    .first_factory_sec
                    .map_or_else(|| "none".to_string(), |s| format!("{s:.0}s"));
                let players_per_team = match r.mode.as_str() {
                    "2v2" => 2u32,
                    "4v4" => 4u32,
                    _ => 1u32,
                };
                let eng_lost = (players_per_team + r.team_a.units_trained[0])
                    .saturating_sub(r.team_a.units_alive_end[0]);
                let rp = rear_pct(r.team_a.tank_dmg_taken_fsr);
                let lp = lof_pct(r.team_a.tank_lof_blocked_secs, r.team_a.tank_engaged_secs);
                println!(
                    "  seed={:<7} {:14} {}x{} swp={:<5} dur={:4.0}s edge={:.2} | fac1={:<5} peak_cr={:4.0} eng_lost={:<2} rear={:4.1}% lof={:4.1}% rej={}",
                    r.seed,
                    r.map,
                    r.map_size,
                    r.map_size,
                    r.swapped,
                    r.duration_sec,
                    r.edge_a,
                    fac,
                    r.team_a.peak_credit_float,
                    eng_lost,
                    rp,
                    lp,
                    r.team_a.rejected_cmds.total()
                );
            }
            if dump_losses > 0 {
                println!("WORST LOSS TIMELINES FOR SIDE A (up to {}):", dump_losses);
                for r in losses.into_iter().take(dump_losses) {
                    println!(
                        "  Match seed={} map={} size={}x{} swapped={} dur={:.0}s edge_a={:.2} (A bldg_hp={:.0} arm={:.0} vs B bldg_hp={:.0} arm={:.0})",
                        r.seed, r.map, r.map_size, r.map_size, r.swapped, r.duration_sec, r.edge_a,
                        r.team_a.final_bldg_hp, r.team_a.final_army_value,
                        r.team_b.final_bldg_hp, r.team_b.final_army_value
                    );
                    for (pa, pb) in r.team_a.timeline.iter().zip(r.team_b.timeline.iter()) {
                        println!(
                            "    t={:4}s | A: cr={:5.0} b={}({:5.0}hp) E/I/T/H={}/{}/{}/{} d={} scr={:4} | B: cr={:5.0} b={}({:5.0}hp) E/I/T/H={}/{}/{}/{} d={} scr={:4}",
                            pa.sec,
                            pa.credits, pa.prod_bldgs, pa.prod_hp, pa.eng, pa.inf, pa.tank, pa.heli, pa.derricks, pa.scrap_collected,
                            pb.credits, pb.prod_bldgs, pb.prod_hp, pb.eng, pb.inf, pb.tank, pb.heli, pb.derricks, pb.scrap_collected,
                        );
                    }
                    for t in r.team_a.shifts() {
                        println!("    t={:4}s | [SHIFT] A {t}", t.tick / SIM_TICK_HZ);
                    }
                }
            }
        }
        println!(
            "================================================================================"
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_timeout_scores_little_and_only_for_the_side_ahead() {
        let game = |side_a_won, edge_a| MatchReport {
            side_a_won,
            edge_a,
            ..MatchReport::default()
        };
        let points = |edge| (game(None, edge).points_a(), game(None, edge).points_b());
        assert_eq!(points(0.5), (0.0, 0.0), "an even deadlock");
        let (a, b) = points(0.7);
        assert!((a - 0.125).abs() < 1e-5 && b == 0.0);
        let (a, b) = points(0.1);
        assert!(a == 0.0 && (b - 0.25).abs() < 1e-5);
        let reports = vec![
            game(Some(true), 1.0),
            game(Some(false), 0.0),
            game(None, 0.9),
            game(None, 0.7),
        ];
        let name = String::new;
        let s = EvalSummary::from_reports(name(), name(), name(), name(), reports);
        assert!((s.mean_points_a - (1.0 + 0.25 + 0.125) / 4.0).abs() < 1e-5);
        assert_eq!(s.mean_points_b, 0.25);
        assert_eq!((s.timeouts, s.timeout_edge_a), (2, 2));
        assert!((s.mean_edge_a - 0.65).abs() < 1e-5);
        assert_eq!(s.elo_delta_a, 0.0, "one win each in the decided games");
    }
}
