//! Parallel mirrored self-play match runner with independent 80 APM enforcement.

use std::cmp::Reverse;
use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex, OnceLock};

use rayon::prelude::*;
use rts_ai::{
    ApmLimiter, BotDifficulty, BotObservation, CompetitorBot, ObservedNoise, Plan, ThoughtFilter,
};
use rts_sim::map_layout::{layout_for_seed, MapLayout};
use rts_sim::types::{
    clamp_team_count, BuildingKind, MapId, MatchConfig, UnitKind, BLDG_FLAG_ALIVE,
    BLDG_FLAG_UNDER_CONSTRUCTION, NEUTRAL_ID, SCRAP_FLAG_ACTIVE, SIM_TICK_DT, SIM_TICK_HZ,
    UNIT_FLAG_ALIVE, UNIT_FLAG_FORTIFIED, UNIT_FLAG_FORTIFYING, UNIT_FLAG_HOLD_FIRE,
};
use rts_sim::vars::{defaults, DefaultStats};
use rts_sim::{PlayerCommand, World};

use crate::policy::{BotSpec, PlanDraw};
use crate::telemetry::{
    CommandBreakdown, CommandRejections, EvalSummary, LoggedThought, MatchReport, StyleMetrics,
    TeamMetrics, TimelinePoint,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MatchMode {
    OneVsOne,
    TwoVsTwo,
    FourVsFour,
}

impl MatchMode {
    pub fn parse(s: &str) -> Result<Self, String> {
        match s {
            "1v1" => Ok(Self::OneVsOne),
            "2v2" => Ok(Self::TwoVsTwo),
            "4v4" => Ok(Self::FourVsFour),
            _ => Err(format!("Unknown mode '{s}'. Expected: 1v1, 2v2, 4v4")),
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::OneVsOne => "1v1",
            Self::TwoVsTwo => "2v2",
            Self::FourVsFour => "4v4",
        }
    }

    pub fn player_count(self) -> u8 {
        match self {
            Self::OneVsOne => 2,
            Self::TwoVsTwo => 4,
            Self::FourVsFour => 8,
        }
    }
}

/// First seed of the maps `evolve` searches on, and of those it holds out for its final check.
/// Each round uses the next 10,000. Official tournament seeds stay far below.
pub const SEARCH_SEEDS: u64 = 1_000_000;
/// Multiplier on the number of seeds in the developer suites (`check`, `mini`, `fast`, `full`, `val`).
pub const DEV_SUITE_SCALE: u64 = 8;
pub const GATE_SEEDS: u64 = 2_000_000;

/// Core 3 maps pinned for historical evolution & evaluation seed rotation.
const ARENA_CORE_MAPS: [MapId; 3] = [MapId::AlpineVillage, MapId::UrbanDesert, MapId::Farmland];

/// Map and size of an evolution seed. Twelve seeds in a row cover every pairing.
pub fn evolution_map(seed: u64) -> (MapId, u32) {
    let size = [256, 192, 256, 320][(seed % 4) as usize];
    (ARENA_CORE_MAPS[(seed % 3) as usize], size)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EvalSuite {
    /// 16 games: 8 diverse seeds across all 3 maps & sizes (192/256/320) x 2 mirrored sides (fast screen)
    Screen,
    /// 32 games (4 x 8): 2 diverse seeds x 8 replicas x 2 mirrored sides (ultra-fast regression smoke gate)
    Check,
    /// 64 games: 4 dev seeds x 8 replicas x 2 mirrored sides (fast iteration screening)
    Mini,
    /// 128 games: 8 dev seeds x 8 replicas x 2 mirrored sides (thorough dev screening)
    Fast,
    /// 256 games: 16 dev seeds x 8 replicas x 2 mirrored sides (full promotion gate)
    Full,
    /// 192 games: 12 strictly held-out unseen seeds (4 per map) x 8 replicas x 2 mirrored sides (overfit check!)
    Val,
    /// 32 games: 16 round-specific rotating unseen seeds x 2 mirrored sides
    Round(u32),
    /// 16 games: the first 8 seeds of `Round` x 2 mirrored sides
    RoundFast(u32),
}

impl EvalSuite {
    pub fn parse(s: &str) -> Result<Self, String> {
        if let Some(rest) = s.strip_prefix("round:") {
            let n: u32 = rest
                .parse()
                .map_err(|_| format!("Invalid round suite '{s}'. Expected e.g. round:6"))?;
            return Ok(Self::Round(n));
        }
        if let Some(rest) = s.strip_prefix("round_fast:") {
            let n: u32 = rest.parse().map_err(|_| {
                format!("Invalid round_fast suite '{s}'. Expected e.g. round_fast:6")
            })?;
            return Ok(Self::RoundFast(n));
        }
        match s {
            "screen" | "quick" => Ok(Self::Screen),
            "check" | "smoke" => Ok(Self::Check),
            "mini" => Ok(Self::Mini),
            "fast" => Ok(Self::Fast),
            "full" => Ok(Self::Full),
            "val" | "validation" => Ok(Self::Val),
            _ => Err(format!(
                "Unknown suite '{s}'. Expected: screen, check, mini, fast, full, val, round:<N>, round_fast:<N>"
            )),
        }
    }

    pub fn label(self) -> String {
        match self {
            Self::Screen => "screen".to_string(),
            Self::Check => "check".to_string(),
            Self::Mini => "mini".to_string(),
            Self::Fast => "fast".to_string(),
            Self::Full => "full".to_string(),
            Self::Val => "val".to_string(),
            Self::Round(n) => format!("round:{n}"),
            Self::RoundFast(n) => format!("round_fast:{n}"),
        }
    }

    /// Returns `(seed, map, map_size, swapped)` schedule for mirrored side-swapped evaluation.
    pub fn matchups(self) -> Vec<(u64, MapId, u32, bool)> {
        // Seeds and map scales (192, 256, 320); the maps take turns
        let cases: Vec<(u64, u32)> = match self {
            Self::Screen => vec![
                (101, 256),
                (103, 192),
                (105, 256),
                (108, 320),
                (111, 256),
                (114, 192),
                (116, 256),
                (118, 320),
            ],
            Self::Check => vec![(101, 256), (105, 192)],
            Self::Mini => vec![(101, 256), (105, 192), (109, 256), (114, 320)],
            Self::Fast => vec![
                (101, 256),
                (103, 192),
                (105, 256),
                (108, 320),
                (111, 256),
                (114, 192),
                (116, 256),
                (118, 320),
            ],
            Self::Full => vec![
                (101, 256),
                (102, 192),
                (104, 256),
                (105, 320),
                (106, 256),
                (108, 192),
                (109, 256),
                (110, 320),
                (111, 256),
                (112, 192),
                (113, 256),
                (114, 320),
                (115, 256),
                (116, 192),
                (117, 256),
                (118, 320),
            ],
            // Strictly disjoint unseen seeds for overfitting detection!
            Self::Val => vec![
                (9001, 256),
                (9003, 192),
                (9005, 256),
                (9007, 320),
                (9009, 256),
                (9011, 192),
                (9013, 256),
                (9015, 320),
                (9017, 256),
                (9019, 192),
                (9021, 256),
                (9023, 320),
            ],
            // Deterministic, disjoint per-round unseen seeds!
            // `RoundFast` is the start of `Round`, so that a seed means the same map in both.
            Self::Round(n) | Self::RoundFast(n) => {
                let base = 10_000u64 + (n as u64) * 100;
                let mut cases = vec![
                    (base + 3, 256),
                    (base + 11, 192),
                    (base + 19, 256),
                    (base + 31, 320),
                    (base + 47, 256),
                    (base + 61, 192),
                    (base + 73, 256),
                    (base + 83, 320),
                ];
                if matches!(self, Self::Round(_)) {
                    cases.extend([
                        (base + 7, 256),
                        (base + 14, 192),
                        (base + 23, 256),
                        (base + 37, 320),
                        (base + 53, 256),
                        (base + 67, 192),
                        (base + 79, 256),
                        (base + 97, 320),
                    ]);
                }
                cases
            }
        };
        // Developer suites (check/mini/fast/full/val) are replicated `DEV_SUITE_SCALE`x with extra
        // seeds `seed + k * 100_000` (k = 0 keeps the original seeds so `trace --seed 101` still works).
        // Official `round:N` / `round_fast:N` and `screen` suites keep their exact size.
        let cases: Vec<(u64, u32)> = match self {
            Self::Screen | Self::Round(_) | Self::RoundFast(_) => cases,
            _ => (0..DEV_SUITE_SCALE)
                .flat_map(|k| {
                    cases
                        .iter()
                        .map(move |&(seed, size)| (seed + k * 100_000, size))
                })
                .collect(),
        };
        // 8 or 16 seeds do not divide evenly among three maps, so rounds start on different ones.
        let first_map = match self {
            Self::Round(n) | Self::RoundFast(n) => n as usize,
            _ => 0,
        };
        let mut out = Vec::with_capacity(cases.len() * 2);
        for (idx, &(seed, map_size)) in cases.iter().enumerate() {
            let map = ARENA_CORE_MAPS[(idx + first_map) % ARENA_CORE_MAPS.len()];
            out.push((seed, map, map_size, false));
            out.push((seed, map, map_size, true));
        }
        out
    }

    /// Resolves `(map, map_size)` for a known suite seed so `rts-arena trace --seed <S>`
    /// reproduces the exact map layout used by `eval` / `tournament` without silently
    /// falling back to `256x256 TemperateTown`.
    pub fn lookup_seed_defaults(seed: u64, preferred_suite: Option<Self>) -> Option<(MapId, u32)> {
        if let Some(suite) = preferred_suite {
            if let Some(&(_, map, size, _)) =
                suite.matchups().iter().find(|&&(s, _, _, _)| s == seed)
            {
                return Some((map, size));
            }
        }
        if seed >= SEARCH_SEEDS {
            return Some(evolution_map(seed));
        }
        if seed >= 10_000 {
            let round = ((seed - 10_000) / 100) as u32;
            if let Some(&(_, map, size, _)) = Self::Round(round)
                .matchups()
                .iter()
                .find(|&&(s, _, _, _)| s == seed)
            {
                return Some((map, size));
            }
        }
        for suite in [Self::Mini, Self::Fast, Self::Full, Self::Val] {
            if let Some(&(_, map, size, _)) =
                suite.matchups().iter().find(|&&(s, _, _, _)| s == seed)
            {
                return Some((map, size));
            }
        }
        None
    }
}

/// How long [`StyleMetrics`] watches a match.
pub const STYLE_SECS: u32 = 480;

#[derive(Debug, Clone)]
pub struct RunOptions {
    pub mode: MatchMode,
    pub suite: EvalSuite,
    pub passive_income: f32,
    pub max_ticks: u32,
    pub difficulty: BotDifficulty,
    /// Which plans the bots get on a seed
    pub plan_draw: PlanDraw,
}

impl Default for RunOptions {
    fn default() -> Self {
        Self {
            mode: MatchMode::OneVsOne,
            suite: EvalSuite::Fast,
            passive_income: defaults().economy.passive_income,
            max_ticks: 25 * 60 * SIM_TICK_HZ, // 25 minutes game time at 20 Hz = 30000 ticks
            difficulty: BotDifficulty::Hard,
            plan_draw: PlanDraw::Random { salt: 0 },
        }
    }
}

pub fn parse_map(s: &str) -> Result<MapId, String> {
    MapId::from_id(s).ok_or_else(|| {
        let ids = MapId::ALL.map(MapId::id).join(", ");
        format!("Unknown map '{s}'. Expected: {ids}")
    })
}

const MAX_CACHED_MAPS: usize = 64;

type LayoutCacheKey = (&'static str, u64, u8, u32);
type WorldCacheKey = (u64, &'static str, u32, u32, u8, u8, u32, u32, u16, u32);

/// Small FIFO-evicting cache storing per-key `OnceLock` cells so concurrent threads never hold
/// the outer mutex while generating a map or building an initial `World`.
struct BoundedCache<K, V> {
    order: VecDeque<K>,
    map: HashMap<K, Arc<OnceLock<Arc<V>>>>,
}

impl<K: Eq + std::hash::Hash + Clone, V> BoundedCache<K, V> {
    fn new() -> Self {
        Self {
            order: VecDeque::with_capacity(MAX_CACHED_MAPS),
            map: HashMap::with_capacity(MAX_CACHED_MAPS),
        }
    }

    fn slot(&mut self, key: K) -> Arc<OnceLock<Arc<V>>> {
        if let Some(cell) = self.map.get(&key) {
            return cell.clone();
        }
        if self.map.len() >= MAX_CACHED_MAPS {
            if let Some(oldest) = self.order.pop_front() {
                self.map.remove(&oldest);
            }
        }
        let cell = Arc::new(OnceLock::new());
        self.order.push_back(key.clone());
        self.map.insert(key, cell.clone());
        cell
    }
}

fn cached_layout(map: MapId, seed: u64, teams: u8, size: u32) -> Arc<MapLayout> {
    static CACHE: OnceLock<Mutex<BoundedCache<LayoutCacheKey, MapLayout>>> = OnceLock::new();
    let key = (map.id(), seed, teams, size);
    let cell = CACHE
        .get_or_init(|| Mutex::new(BoundedCache::new()))
        .lock()
        .unwrap()
        .slot(key);
    cell.get_or_init(|| {
        let layout =
            layout_for_seed(map, seed, teams, size).expect("maps come in this size and team count");
        Arc::new(layout)
    })
    .clone()
}

fn is_default_symmetric_players(cfg: &MatchConfig) -> bool {
    let teams = clamp_team_count(cfg.team_count);
    let expected = MatchConfig::symmetric_sized(
        cfg.seed,
        cfg.players.len() as u8,
        teams,
        cfg.map_width,
        cfg.map_height,
    );
    cfg.layout.is_none()
        && cfg.map_width == expected.map_width
        && cfg.map_height == expected.map_height
        && cfg.team_count == expected.team_count
        && cfg.players.len() == expected.players.len()
        && cfg.players.iter().zip(&expected.players).all(|(a, b)| {
            a.player_id == b.player_id
                && a.team_id == b.team_id
                && a.is_ai == b.is_ai
                && a.name == b.name
        })
}

/// Returns a clone of a cached initial [`World`] for standard symmetric match configurations,
/// avoiding redundant procedural map generation and layout construction across repeated seeds.
pub(crate) fn cached_initial_world(mut cfg: MatchConfig) -> World {
    if !is_default_symmetric_players(&cfg) {
        return World::new_match(cfg);
    }
    static CACHE: OnceLock<Mutex<BoundedCache<WorldCacheKey, World>>> = OnceLock::new();
    let key: WorldCacheKey = (
        cfg.seed,
        cfg.map.id(),
        cfg.map_width,
        cfg.map_height,
        cfg.players.len() as u8,
        cfg.team_count,
        cfg.passive_income_per_sec.to_bits(),
        cfg.starting_credits.to_bits(),
        cfg.unit_cap_per_player,
        cfg.ai_income_multiplier.to_bits(),
    );
    let cell = CACHE
        .get_or_init(|| Mutex::new(BoundedCache::new()))
        .lock()
        .unwrap()
        .slot(key);
    let template = cell.get_or_init(|| {
        let layout = cached_layout(cfg.map, cfg.seed, cfg.team_count, cfg.map_width);
        cfg.layout = Some(layout);
        Arc::new(World::new_match(cfg))
    });
    (**template).clone()
}

/// Runs a single self-play match between `spec_a` and `spec_b` with independent 80 APM enforcement.
pub fn run_single_match(
    spec_a: &BotSpec,
    spec_b: &BotSpec,
    seed: u64,
    map: MapId,
    map_size: u32,
    swapped: bool,
    opts: &RunOptions,
) -> MatchReport {
    let mut cfg =
        MatchConfig::symmetric_sized(seed, opts.mode.player_count(), 2, map_size, map_size);
    cfg.map = map;
    cfg.passive_income_per_sec = opts.passive_income;

    let team_a_id: u8 = if swapped { 1 } else { 0 };
    let team_b_id: u8 = if swapped { 0 } else { 1 };

    let mut world = cached_initial_world(cfg.clone());
    world.set_headless(true);
    apply_spec_income_multipliers(&mut world, &cfg, team_a_id, spec_a, spec_b);
    let (mut bots, plans) = create_bots(
        &cfg,
        team_a_id,
        spec_a,
        spec_b,
        opts.difficulty,
        opts.plan_draw,
    );

    // Independent Arena-level 80 APM enforcer per player slot!
    let mut apm_enforcers: Vec<ApmLimiter> = vec![ApmLimiter::default(); cfg.players.len()];
    let mut cmds_team: [CommandBreakdown; 2] = Default::default();
    let mut rejs_team: [CommandRejections; 2] = Default::default();

    // Macro & combat telemetry accumulators (indexed by team_id 0/1)
    let mut samples: u32 = 0;
    let mut sum_credits = [0.0_f32; 2];
    let mut peak_credits = [0.0_f32; 2];
    let mut prod_idle_samples = [0u32; 2];
    let mut prod_total_samples = [0u32; 2];
    let mut first_bldg_sec: [[Option<f32>; 3]; 2] = [[None; 3]; 2];
    let mut units_trained = [[0u32; 4]; 2];
    let mut derricks_captured = [0u32; 2];
    let mut derricks_stolen = [0u32; 2];
    let mut derrick_held_secs = [0.0_f32; 2];
    let mut derrick_bonus_credits = [0.0_f32; 2];
    let home = team_spawn_anchors(&world);
    let mut territory_presence_sum = [0.0_f32; 2];
    let mut territory_samples: u32 = 0;
    let players_per_team = (cfg.players.len() / 2).max(1) as f32;
    let mut derrick_prev_team: std::collections::BTreeMap<u32, u8> = (0..world.buildings.len())
        .filter(|&bi| world.buildings.kind[bi] == BuildingKind::OilDerrick as u8)
        .map(|bi| (world.buildings.ids[bi], world.buildings.team[bi]))
        .collect();
    let mut timelines: [Vec<TimelinePoint>; 2] = [Vec::new(), Vec::new()];
    let mut thought_filters = vec![ThoughtFilter::default(); cfg.players.len()];
    let mut thoughts: [Vec<LoggedThought>; 2] = [Vec::new(), Vec::new()];
    let timeline_marks_sec: &[u32] = &[60, 120, 180, 300, 450, 600, 900];
    let mut next_mark_idx = 0usize;
    let mut styles: [StyleMetrics; 2] = Default::default();

    for _ in 0..opts.max_ticks {
        let tick = world.tick;

        // Collect & independently rate-limit commands for every bot
        let mut all_admitted = Vec::new();
        for (slot_idx, bot) in bots.iter_mut().enumerate() {
            let pid = bot.player_id();
            let tid = bot.team_id();
            let obs = BotObservation::from_world(&world, pid, tid);
            bot.hear(&ObservedNoise::all_from_world(&world, tid));
            let raw_cmds = bot.think_observation(&obs);
            let thought = bot.take_thought();
            if let Some(thought) = thought.and_then(|t| thought_filters[slot_idx].admit(tick, t)) {
                thoughts[tid as usize].push(LoggedThought {
                    player_id: pid,
                    tick,
                    thought,
                });
            }
            for cmd in raw_cmds {
                if apm_enforcers[slot_idx].try_consume(tick) {
                    cmds_team[tid as usize].record(&cmd);
                    if let rts_sim::PlayerCommand::QueueUnit { kind, .. } = cmd {
                        // Track queued units (upper bound; refined on actual spawns via unit counts below)
                        let _ = kind;
                    }
                    all_admitted.push((tid as usize, cmd));
                }
            }
        }
        for (tid, cmd) in all_admitted {
            let rej = &mut rejs_team[tid.min(1)];
            audit_and_apply_command(&mut world, cmd, rej, Some(&mut units_trained));
        }

        world.step();

        // Sample macro/economy/idle telemetry every 20 ticks (1 second)
        if world.tick.is_multiple_of(SIM_TICK_HZ) {
            samples += 1;
            let sec_f = world.tick as f32 * SIM_TICK_DT;
            let sec_u = world.tick / SIM_TICK_HZ;

            let mut team_cr = [0.0_f32; 2];
            for p in &world.players {
                let t = p.team_id as usize;
                if t < 2 {
                    team_cr[t] += p.credits;
                }
            }
            for t in 0..2 {
                sum_credits[t] += team_cr[t];
                if team_cr[t] > peak_credits[t] {
                    peak_credits[t] = team_cr[t];
                }
            }

            let mut idle_b = [false; 2];
            let mut has_b = [false; 2];
            for bi in 0..world.buildings.len() {
                if (world.buildings.flags[bi] & BLDG_FLAG_ALIVE) == 0 {
                    continue;
                }
                let t = world.buildings.team[bi] as usize;
                if t >= 2 {
                    continue;
                }
                let Some(bk) = BuildingKind::from_u8(world.buildings.kind[bi]) else {
                    continue;
                };
                if bk == BuildingKind::OilDerrick {
                    let bid = world.buildings.ids[bi];
                    let prev = derrick_prev_team.insert(bid, t as u8).unwrap_or(NEUTRAL_ID);
                    if prev != t as u8 {
                        derricks_captured[t] += 1;
                        if prev != NEUTRAL_ID {
                            derricks_stolen[t] += 1;
                        }
                        derrick_bonus_credits[t] += defaults().oil_derrick.capture_bounty;
                    }
                    derrick_held_secs[t] += 1.0;
                    derrick_bonus_credits[t] += defaults()
                        .derrick_income_per_player(players_per_team as usize)
                        * players_per_team;
                    continue;
                }
                if !bk.is_production() {
                    continue;
                }
                let complete = (world.buildings.flags[bi] & BLDG_FLAG_UNDER_CONSTRUCTION) == 0;
                if complete {
                    let bidx = match bk {
                        BuildingKind::Barracks => 0,
                        BuildingKind::Factory => 1,
                        BuildingKind::Helipad => 2,
                        _ => continue,
                    };
                    if first_bldg_sec[t][bidx].is_none() {
                        first_bldg_sec[t][bidx] = Some(sec_f);
                    }
                    has_b[t] = true;
                    let owner = world.buildings.owner[bi];
                    let owner_can_spend = world
                        .player_state(owner)
                        .is_some_and(|ps| ps.credits >= 80.0 && ps.unit_count < ps.unit_cap);
                    if world.buildings.queue[bi].items.is_empty() && owner_can_spend {
                        idle_b[t] = true;
                    }
                }
            }
            for t in 0..2 {
                if has_b[t] {
                    prod_total_samples[t] += 1;
                    if idle_b[t] {
                        prod_idle_samples[t] += 1;
                    }
                }
            }

            // Later on, the course of the match says more about how a team plays than its plan.
            if sec_u <= STYLE_SECS {
                for (t, style) in styles.iter_mut().enumerate() {
                    sample_style(&world, t as u8, home, players_per_team, style);
                    sample_second_buildings(&world, t as u8, style);
                }
            }

            if sec_u.is_multiple_of(10) {
                territory_samples += 1;
                for t in 0..2 {
                    territory_presence_sum[t] +=
                        territory_unit_value(&world, t as u8, home[t], home[1 - t]);
                }
            }

            if next_mark_idx < timeline_marks_sec.len()
                && sec_u >= timeline_marks_sec[next_mark_idx]
            {
                next_mark_idx += 1;
                for (t, tl) in timelines.iter_mut().enumerate() {
                    let point = capture_timeline(&world, t as u8, sec_u);
                    tl.push(TimelinePoint {
                        trained: units_trained[t],
                        ..point
                    });
                }
            }
        }

        if world.winner_team().is_some() {
            break;
        }
    }

    let final_sec_u = world.tick / SIM_TICK_HZ;
    for (t, tl) in timelines.iter_mut().enumerate() {
        let point = capture_timeline(&world, t as u8, final_sec_u);
        tl.push(TimelinePoint {
            trained: units_trained[t],
            ..point
        });
    }

    let build_team_metrics = |tid: u8| -> TeamMetrics {
        let t = tid as usize;
        let team_players: Vec<usize> = cfg
            .players
            .iter()
            .enumerate()
            .filter(|(_, p)| p.team_id == tid)
            .map(|(idx, _)| idx)
            .collect();
        let n_p = team_players.len().max(1) as f32;

        let mut mean_apm_sum = 0.0_f32;
        let mut peak_apm = 0.0_f32;
        let mut peak_burst = 0usize;
        let mut dropped = 0u64;
        for &idx in &team_players {
            mean_apm_sum += apm_enforcers[idx].mean_apm(world.tick.max(1));
            peak_apm = peak_apm.max(apm_enforcers[idx].peak_apm());
            peak_burst = peak_burst.max(apm_enforcers[idx].peak_burst_count);
            dropped += apm_enforcers[idx].total_dropped;
        }

        let mut units_alive_end = [0u32; 4];
        let mut final_army_value = 0.0_f32;
        for ui in 0..world.units.len() {
            if (world.units.flags[ui] & UNIT_FLAG_ALIVE) == 0 || world.units.team[ui] != tid {
                continue;
            }
            if let Some(uk) = UnitKind::from_u8(world.units.kind[ui]) {
                units_alive_end[uk as usize] += 1;
                final_army_value += uk.credit_cost() as f32;
            }
        }

        let mut final_bldg_hp = 0.0_f32;
        let mut final_bldg_count = 0u16;
        for bi in 0..world.buildings.len() {
            if (world.buildings.flags[bi] & BLDG_FLAG_ALIVE) == 0 || world.buildings.team[bi] != tid
            {
                continue;
            }
            if BuildingKind::from_u8(world.buildings.kind[bi]).is_some_and(|k| k.is_production()) {
                final_bldg_hp += world.buildings.hp[bi];
                final_bldg_count += 1;
            }
        }

        let mut total_units_lost = 0u32;
        let mut scrap_collected = 0u32;
        for p in &world.players {
            if p.team_id == tid {
                total_units_lost += p.units_lost;
                scrap_collected += p.total_scrap_collected;
            }
        }

        let army_credits_spent = units_trained[t][0] as f32
            * UnitKind::Engineer.credit_cost() as f32
            + units_trained[t][1] as f32 * UnitKind::Infantry.credit_cost() as f32
            + units_trained[t][2] as f32 * UnitKind::Tank.credit_cost() as f32
            + units_trained[t][3] as f32 * UnitKind::Helicopter.credit_cost() as f32;

        TeamMetrics {
            plans: plans[t].clone(),
            style: styles[t].clone(),
            avg_credit_float: if samples > 0 {
                sum_credits[t] / (samples as f32 * n_p)
            } else {
                0.0
            },
            peak_credit_float: peak_credits[t] / n_p,
            first_barracks_sec: first_bldg_sec[t][0],
            first_factory_sec: first_bldg_sec[t][1],
            first_helipad_sec: first_bldg_sec[t][2],
            prod_idle_ratio: if prod_total_samples[t] > 0 {
                prod_idle_samples[t] as f32 / prod_total_samples[t] as f32
            } else {
                0.0
            },
            units_trained: units_trained[t],
            units_alive_end,
            total_units_lost,
            deaths_by_cause: world.counters.deaths.get(t).copied().unwrap_or_default(),
            friendly_deaths: world
                .counters
                .friendly_deaths
                .get(t)
                .copied()
                .unwrap_or_default(),
            army_credits_spent,
            final_army_value,
            final_bldg_hp,
            final_bldg_count,
            scrap_collected,
            derricks_captured: derricks_captured[t],
            derrick_held_secs: derrick_held_secs[t],
            derrick_bonus_credits: derrick_bonus_credits[t],
            derricks_stolen: derricks_stolen[t],
            avg_territory_presence: if territory_samples > 0 {
                territory_presence_sum[t] / territory_samples as f32
            } else {
                0.0
            },
            tank_hits_taken_fsr: [
                world.counters.tank_hits_front[t],
                world.counters.tank_hits_side[t],
                world.counters.tank_hits_rear[t],
            ],
            tank_dmg_taken_fsr: [
                world.counters.tank_dmg_front[t],
                world.counters.tank_dmg_side[t],
                world.counters.tank_dmg_rear[t],
            ],
            spotter_assisted_hits: world.counters.spotter_assisted_hits[t],
            spotter_assisted_dmg: world.counters.spotter_assisted_dmg[t],
            tank_engaged_secs: world.counters.tank_engaged_ticks[t] as f32 * SIM_TICK_DT,
            tank_lof_blocked_secs: world.counters.tank_lof_blocked_ticks[t] as f32 * SIM_TICK_DT,
            rejected_cmds: {
                let mut r = rejs_team[t].clone();
                r.build_site_failed = world.counters.build_placements_failed[t];
                r
            },
            mean_apm: mean_apm_sum / n_p,
            peak_apm,
            peak_burst,
            arena_apm_dropped: dropped,
            cmds: cmds_team[t].clone(),
            timeline: timelines[t].clone(),
            thoughts: thoughts[t].clone(),
        }
    };

    let team_a = build_team_metrics(team_a_id);
    let team_b = build_team_metrics(team_b_id);

    let side_a_won = world.winner_team().map(|w| w == team_a_id);
    let edge_a = match side_a_won {
        Some(true) => 1.0,
        Some(false) => 0.0,
        None => {
            // Who was ahead, in [0.10, 0.90]. It earns no points (see `MatchReport::points_a`):
            // 50% material (buildings HP + army value + scrap)
            // + 25% derrick hold time
            // + 25% time-integrated forward territory presence (sampled every 10s).
            let pow_a = team_a.final_bldg_hp * 0.45
                + team_a.final_army_value * 1.4
                + team_a.scrap_collected as f32 * 0.3;
            let pow_b = team_b.final_bldg_hp * 0.45
                + team_b.final_army_value * 1.4
                + team_b.scrap_collected as f32 * 0.3;
            let mat_frac = (pow_a / (pow_a + pow_b).max(1.0)).clamp(0.0, 1.0);

            let derr_total = team_a.derrick_held_secs + team_b.derrick_held_secs;
            let derr_frac = if derr_total > 0.0 {
                (team_a.derrick_held_secs / derr_total).clamp(0.0, 1.0)
            } else {
                0.5
            };
            let pres_total = team_a.avg_territory_presence + team_b.avg_territory_presence;
            let pres_frac = if pres_total > 0.0 {
                (team_a.avg_territory_presence / pres_total).clamp(0.0, 1.0)
            } else {
                0.5
            };
            let ctrl_frac = 0.50 * derr_frac + 0.50 * pres_frac;

            let frac = (0.50 * mat_frac + 0.50 * ctrl_frac).clamp(0.0, 1.0);
            0.10 + 0.80 * frac
        }
    };

    MatchReport {
        seed,
        map: map.id().to_string(),
        map_size,
        mode: opts.mode.label().to_string(),
        swapped,
        side_a_won,
        edge_a,
        ticks: world.tick,
        duration_sec: world.tick as f32 * SIM_TICK_DT,
        team_a,
        team_b,
        friendly_fire_hits: world.counters.friendly_fire_hits,
        tank_crushes: world.counters.tank_crushes,
        heli_reloads: world.counters.heli_reloads_completed,
        scrap_spawned: world.counters.scrap_spawned,
        scrap_collected_count: world.counters.scrap_collected,
        scrap_destroyed: world.counters.scrap_destroyed,
        fortifies_completed: world.counters.fortifies_completed,
    }
}

/// Computes each team's spawn anchor as the centroid of its alive starting units.
fn team_spawn_anchors(world: &World) -> [(f32, f32); 2] {
    let w = world.terrain.width as f32;
    let h = world.terrain.height as f32;
    let mut sum = [(0.0_f32, 0.0_f32); 2];
    let mut cnt = [0u32; 2];
    for ui in 0..world.units.len() {
        if (world.units.flags[ui] & UNIT_FLAG_ALIVE) == 0 {
            continue;
        }
        let t = world.units.team[ui] as usize;
        if t < 2 {
            sum[t].0 += world.units.pos_x[ui];
            sum[t].1 += world.units.pos_z[ui];
            cnt[t] += 1;
        }
    }
    [
        if cnt[0] > 0 {
            (sum[0].0 / cnt[0] as f32, sum[0].1 / cnt[0] as f32)
        } else {
            (0.0, 0.0)
        },
        if cnt[1] > 0 {
            (sum[1].0 / cnt[1] as f32, sum[1].1 / cnt[1] as f32)
        } else {
            (w, h)
        },
    ]
}

/// Forward territory-control weight in `[0.0, 1.0]` along the own-home to enemy-home axis.
///
/// Home base / Factory-dock zone (`prog <= 0.30`) scores `0.0`, linearly ramping to `1.0`
/// at midline (`prog >= 0.50`) and staying `1.0` inside the enemy half.
fn territory_weight(pos_x: f32, pos_z: f32, own_home: (f32, f32), enemy_home: (f32, f32)) -> f32 {
    let dx = enemy_home.0 - own_home.0;
    let dz = enemy_home.1 - own_home.1;
    let span_sq = (dx * dx + dz * dz).max(1.0);
    let prog = ((pos_x - own_home.0) * dx + (pos_z - own_home.1) * dz) / span_sq;
    if prog <= 0.30 {
        0.0
    } else if prog >= 0.50 {
        1.0
    } else {
        (prog - 0.30) / 0.20
    }
}

/// Sums the credit value of a team's alive units weighted by forward territory progress.
fn territory_unit_value(
    world: &World,
    team_id: u8,
    own_home: (f32, f32),
    enemy_home: (f32, f32),
) -> f32 {
    let mut sum = 0.0_f32;
    for ui in 0..world.units.len() {
        if (world.units.flags[ui] & UNIT_FLAG_ALIVE) == 0 || world.units.team[ui] != team_id {
            continue;
        }
        if let Some(uk) = UnitKind::from_u8(world.units.kind[ui]) {
            let wt = territory_weight(
                world.units.pos_x[ui],
                world.units.pos_z[ui],
                own_home,
                enemy_home,
            );
            sum += wt * uk.credit_cost() as f32;
        }
    }
    sum
}

/// Prints a compact 16x16 ASCII tactical minimap (uppercase = Side A, lowercase = Side B).
fn print_ascii_minimap(world: &World, team_a_id: u8, team_b_id: u8) {
    const N: usize = 16;
    let w = world.terrain.width as usize;
    let h = world.terrain.height as usize;
    if w == 0 || h == 0 {
        return;
    }
    let cell_of = |x: f32, z: f32| -> (usize, usize) {
        let cx = ((x / w as f32) * N as f32).clamp(0.0, (N - 1) as f32) as usize;
        let cz = ((z / h as f32) * N as f32).clamp(0.0, (N - 1) as f32) as usize;
        (cx, cz)
    };

    // Per-cell precedence: X (mixed combat) > T/t > H/h > I/i > F/f B/b P/p > D/d/o > E/e > terrain
    let mut grid = [['.'; N]; N];
    let mut prio = [[0u8; N]; N];
    let mut combat_teams = [[0u8; N]; N];

    for (cz, row) in grid.iter_mut().enumerate() {
        for (cx, out) in row.iter_mut().enumerate() {
            let tx = (cx * w + w / 2) / N;
            let tz = (cz * h + h / 2) / N;
            let cell = world
                .terrain
                .cell_at(tx.min(w - 1) as u32, tz.min(h - 1) as u32);
            *out = match cell {
                rts_sim::types::TerrainCell::Water => '~',
                rts_sim::types::TerrainCell::Ford => '=',
                rts_sim::types::TerrainCell::Forest => '^',
                rts_sim::types::TerrainCell::Crops => ',',
                _ => '.',
            };
        }
    }
    let set = |grid: &mut [[char; N]; N],
               prio: &mut [[u8; N]; N],
               cx: usize,
               cz: usize,
               p: u8,
               ch: char| {
        if p > prio[cz][cx] {
            prio[cz][cx] = p;
            grid[cz][cx] = ch;
        }
    };
    for bi in 0..world.buildings.len() {
        if (world.buildings.flags[bi] & BLDG_FLAG_ALIVE) == 0 {
            continue;
        }
        let Some(bk) = BuildingKind::from_u8(world.buildings.kind[bi]) else {
            continue;
        };
        let (cx, cz) = cell_of(world.buildings.pos_x[bi], world.buildings.pos_z[bi]);
        let t = world.buildings.team[bi];
        let (p, ch) = match bk {
            BuildingKind::OilDerrick => {
                let c = if t == team_a_id {
                    'D'
                } else if t == team_b_id {
                    'd'
                } else {
                    'o'
                };
                (2, c)
            }
            BuildingKind::Factory => (3, if t == team_a_id { 'F' } else { 'f' }),
            BuildingKind::Barracks => (3, if t == team_a_id { 'B' } else { 'b' }),
            BuildingKind::Helipad => (3, if t == team_a_id { 'P' } else { 'p' }),
            _ => continue,
        };
        set(&mut grid, &mut prio, cx, cz, p, ch);
    }
    for ui in 0..world.units.len() {
        if (world.units.flags[ui] & UNIT_FLAG_ALIVE) == 0 {
            continue;
        }
        let Some(uk) = UnitKind::from_u8(world.units.kind[ui]) else {
            continue;
        };
        let t = world.units.team[ui];
        let is_a = t == team_a_id;
        let is_b = t == team_b_id;
        if !is_a && !is_b {
            continue;
        }
        let (cx, cz) = cell_of(world.units.pos_x[ui], world.units.pos_z[ui]);
        let (p, ch, is_combat) = match uk {
            UnitKind::Engineer => (1, if is_a { 'E' } else { 'e' }, false),
            UnitKind::Infantry => (4, if is_a { 'I' } else { 'i' }, true),
            UnitKind::Helicopter => (5, if is_a { 'H' } else { 'h' }, true),
            UnitKind::Tank => (6, if is_a { 'T' } else { 't' }, true),
        };
        if is_combat {
            combat_teams[cz][cx] |= if is_a { 1 } else { 2 };
        }
        if combat_teams[cz][cx] == 3 {
            set(&mut grid, &mut prio, cx, cz, 7, 'X');
        } else {
            set(&mut grid, &mut prio, cx, cz, p, ch);
        }
    }
    println!("    +----------------+");
    for row in &grid {
        let s: String = row.iter().collect();
        println!("    |{s}|");
    }
    println!("    +----------------+");
}

fn capture_timeline(world: &World, team_id: u8, sec: u32) -> TimelinePoint {
    let mut pt = TimelinePoint {
        sec,
        ..Default::default()
    };
    for p in &world.players {
        if p.team_id == team_id {
            pt.credits += p.credits;
            pt.scrap_collected += p.total_scrap_collected;
        }
    }
    for bi in 0..world.buildings.len() {
        if (world.buildings.flags[bi] & BLDG_FLAG_ALIVE) == 0 || world.buildings.team[bi] != team_id
        {
            continue;
        }
        if let Some(bk) = BuildingKind::from_u8(world.buildings.kind[bi]) {
            if bk.is_production() {
                pt.prod_bldgs += 1;
                pt.prod_hp += world.buildings.hp[bi];
            } else if bk == BuildingKind::OilDerrick {
                pt.derricks = pt.derricks.saturating_add(1);
            }
        }
    }
    for ui in 0..world.units.len() {
        if (world.units.flags[ui] & UNIT_FLAG_ALIVE) == 0 || world.units.team[ui] != team_id {
            continue;
        }
        match UnitKind::from_u8(world.units.kind[ui]) {
            Some(UnitKind::Engineer) => pt.eng += 1,
            Some(UnitKind::Infantry) => pt.inf += 1,
            Some(UnitKind::Tank) => pt.tank += 1,
            Some(UnitKind::Helicopter) => pt.heli += 1,
            None => {}
        }
    }
    pt
}

/// Evaluates `spec_a` vs `spec_b` across all mirrored matchups in `opts.suite` in parallel.
pub fn evaluate_head_to_head(spec_a: &BotSpec, spec_b: &BotSpec, opts: &RunOptions) -> EvalSummary {
    let matchups = opts.suite.matchups();
    let mut exec_order: Vec<usize> = (0..matchups.len()).collect();
    exec_order.sort_by_key(|&idx| Reverse(matchups[idx].2));
    let completed: Vec<(usize, MatchReport)> = exec_order
        .into_par_iter()
        .with_max_len(1)
        .map(|idx| {
            let (seed, map, map_size, swapped) = matchups[idx];
            (
                idx,
                run_single_match(spec_a, spec_b, seed, map, map_size, swapped, opts),
            )
        })
        .collect();
    let mut slots: Vec<Option<MatchReport>> = (0..matchups.len()).map(|_| None).collect();
    for (idx, rep) in completed {
        slots[idx] = Some(rep);
    }
    let reports: Vec<MatchReport> = slots.into_iter().map(Option::unwrap).collect();

    EvalSummary::from_reports(
        spec_a.label(),
        spec_b.label(),
        opts.mode.label().to_string(),
        opts.suite.label(),
        reports,
    )
}

/// Runs a single fast diagnostic match and prints chronological key events + periodic snapshots.
#[allow(clippy::too_many_arguments)]
pub fn run_trace_match(
    spec_a: &BotSpec,
    spec_b: &BotSpec,
    seed: u64,
    map: MapId,
    map_size: u32,
    swapped: bool,
    interval_sec: u32,
    show_map: bool,
    show_micro: bool,
    json_out: Option<&std::path::Path>,
    opts: &RunOptions,
) {
    let mut cfg =
        MatchConfig::symmetric_sized(seed, opts.mode.player_count(), 2, map_size, map_size);
    cfg.map = map;
    cfg.passive_income_per_sec = opts.passive_income;

    let team_a_id: u8 = if swapped { 1 } else { 0 };
    let team_b_id: u8 = if swapped { 0 } else { 1 };
    let label_a = spec_a.label();
    let label_b = spec_b.label();
    let side_tag = |tid: u8| -> &'static str {
        if tid == team_a_id {
            "A"
        } else {
            "B"
        }
    };
    let side_name = |tid: u8| -> &str {
        if tid == team_a_id {
            &label_a
        } else {
            &label_b
        }
    };

    let mut world = cached_initial_world(cfg.clone());
    world.set_headless(true);
    apply_spec_income_multipliers(&mut world, &cfg, team_a_id, spec_a, spec_b);
    let (mut bots, plans) = create_bots(
        &cfg,
        team_a_id,
        spec_a,
        spec_b,
        opts.difficulty,
        opts.plan_draw,
    );
    let mut apm_enforcers: Vec<ApmLimiter> = vec![ApmLimiter::default(); cfg.players.len()];
    let mut thought_filters = vec![ThoughtFilter::default(); cfg.players.len()];
    let mut cmds_team: [CommandBreakdown; 2] = Default::default();
    let mut rejs_team: [CommandRejections; 2] = Default::default();

    let home = team_spawn_anchors(&world);
    let mut territory_presence_sum = [0.0_f32; 2];
    let mut territory_samples: u32 = 0;
    let mut derricks_stolen = [0u32; 2];
    let mut derrick_prev: std::collections::BTreeMap<u32, u8> = (0..world.buildings.len())
        .filter(|&bi| world.buildings.kind[bi] == BuildingKind::OilDerrick as u8)
        .map(|bi| (world.buildings.ids[bi], world.buildings.team[bi]))
        .collect();
    let mut known_prod: std::collections::BTreeMap<u32, (u8, BuildingKind, bool)> =
        std::collections::BTreeMap::new();
    let mut micro_tracer = (show_micro || json_out.is_some())
        .then(|| crate::trace_micro::MicroTracer::new(&world, team_a_id, team_b_id, home));
    let players_per_team = (cfg.players.len() / 2).max(1) as f32;
    let mut events: Vec<String> = Vec::new();
    let step_sec = interval_sec.max(10);

    println!("================================================================================");
    println!(
        "MATCH TRACE: {} (A, team {}) vs {} (B, team {}) | seed={} map={} {}x{} mode={}",
        label_a,
        team_a_id,
        label_b,
        team_b_id,
        seed,
        map.id(),
        map_size,
        map_size,
        opts.mode.label()
    );
    for (side, plans) in [
        ("A", &plans[team_a_id as usize]),
        ("B", &plans[team_b_id as usize]),
    ] {
        if !plans.is_empty() {
            println!("PLAN of {side}: {}", plans.join(", "));
        }
    }
    if show_map {
        println!("MINIMAP LEGEND: upper=A lower=B | T/t=Tank H/h=Heli I/i=Inf E/e=Eng X=combat F=Fac B=Brk P=Helipad D/d/o=Derrick ~water ^forest ,crops");
    }
    println!("--------------------------------------------------------------------------------");

    for _ in 0..opts.max_ticks {
        let tick = world.tick;
        let mut all_admitted = Vec::new();
        for (slot_idx, bot) in bots.iter_mut().enumerate() {
            let obs = BotObservation::from_world(&world, bot.player_id(), bot.team_id());
            bot.hear(&ObservedNoise::all_from_world(&world, bot.team_id()));
            for cmd in bot.think_observation(&obs) {
                if apm_enforcers[slot_idx].try_consume(tick) {
                    let t = bot.team_id() as usize;
                    if t < 2 {
                        cmds_team[t].record(&cmd);
                        let sec_u = tick / SIM_TICK_HZ;
                        match &cmd {
                            rts_sim::PlayerCommand::ArtilleryCall { x, z, .. } => {
                                events.push(format!(
                                    "  t={:4}s | [ARTY   ] {} ({}) called Artillery at ({:.0},{:.0})",
                                    sec_u, side_tag(t as u8), side_name(t as u8), x, z
                                ));
                            }
                            rts_sim::PlayerCommand::SmokeCall { x, z, .. } => {
                                events.push(format!(
                                    "  t={:4}s | [SMOKE  ] {} ({}) called Smoke at ({:.0},{:.0})",
                                    sec_u,
                                    side_tag(t as u8),
                                    side_name(t as u8),
                                    x,
                                    z
                                ));
                            }
                            _ => {}
                        }
                    }
                    all_admitted.push((bot.team_id() as usize, cmd));
                }
            }
            let thought = bot.take_thought();
            if let Some(thought) = thought.and_then(|t| thought_filters[slot_idx].admit(tick, t)) {
                let label = if thought.is_shift {
                    "SHIFT  "
                } else {
                    "MUSING "
                };
                events.push(format!(
                    "  t={:4}s | [{label}] {} ({}) {}",
                    tick / SIM_TICK_HZ,
                    side_tag(bot.team_id()),
                    side_name(bot.team_id()),
                    LoggedThought {
                        player_id: bot.player_id(),
                        tick,
                        thought
                    }
                ));
            }
        }
        for (tid, cmd) in all_admitted {
            if let Some(mt) = micro_tracer.as_mut() {
                mt.record_command(&world, tid as u8, tick, &cmd);
            }
            audit_and_apply_command(&mut world, cmd, &mut rejs_team[tid.min(1)], None);
        }
        world.step();

        if world.tick.is_multiple_of(SIM_TICK_HZ) {
            let sec_u = world.tick / SIM_TICK_HZ;
            if let Some(mt) = micro_tracer.as_mut() {
                mt.record_buildings(&world, sec_u);
                mt.sample_economy(&world, players_per_team);
                mt.sync_units(&world, sec_u);
                if sec_u <= STYLE_SECS {
                    for (t, style) in mt.styles.iter_mut().enumerate() {
                        sample_style(&world, t as u8, home, players_per_team, style);
                        sample_second_buildings(&world, t as u8, style);
                    }
                }
                if sec_u.is_multiple_of(30) {
                    for (t, tl) in mt.timelines.iter_mut().enumerate() {
                        tl.push(capture_timeline(&world, t as u8, sec_u));
                    }
                }
            }
            let mut alive_prod = std::collections::BTreeSet::new();
            for bi in 0..world.buildings.len() {
                if (world.buildings.flags[bi] & BLDG_FLAG_ALIVE) == 0 {
                    continue;
                }
                let bid = world.buildings.ids[bi];
                let t = world.buildings.team[bi];
                let Some(bk) = BuildingKind::from_u8(world.buildings.kind[bi]) else {
                    continue;
                };
                if bk == BuildingKind::OilDerrick {
                    let prev = derrick_prev.insert(bid, t).unwrap_or(NEUTRAL_ID);
                    if prev != t && t < 2 {
                        let stolen_tag = if prev != NEUTRAL_ID {
                            derricks_stolen[t as usize] += 1;
                            " [STOLEN]"
                        } else {
                            ""
                        };
                        events.push(format!(
                            "  t={:4}s | [DERRICK] {} ({}) captured Derrick #{} at ({:.0},{:.0}){}",
                            sec_u,
                            side_tag(t),
                            side_name(t),
                            bid,
                            world.buildings.pos_x[bi],
                            world.buildings.pos_z[bi],
                            stolen_tag
                        ));
                    }
                } else if bk.is_production() && t < 2 {
                    alive_prod.insert(bid);
                    let complete = (world.buildings.flags[bi] & BLDG_FLAG_UNDER_CONSTRUCTION) == 0;
                    match known_prod.get_mut(&bid) {
                        None => {
                            known_prod.insert(bid, (t, bk, complete));
                            let status = if complete { "completed" } else { "started" };
                            events.push(format!(
                                "  t={:4}s | [BUILD  ] {} ({}) {} {:?} #{} at ({:.0},{:.0})",
                                sec_u,
                                side_tag(t),
                                side_name(t),
                                status,
                                bk,
                                bid,
                                world.buildings.pos_x[bi],
                                world.buildings.pos_z[bi]
                            ));
                        }
                        Some((_, _, was_done)) if !*was_done && complete => {
                            *was_done = true;
                            events.push(format!(
                                "  t={:4}s | [FINISH ] {} ({}) completed {:?} #{}",
                                sec_u,
                                side_tag(t),
                                side_name(t),
                                bk,
                                bid
                            ));
                        }
                        _ => {}
                    }
                }
            }
            let dead_ids: Vec<u32> = known_prod
                .keys()
                .copied()
                .filter(|id| !alive_prod.contains(id))
                .collect();
            for bid in dead_ids {
                if let Some((t, bk, _)) = known_prod.remove(&bid) {
                    events.push(format!(
                        "  t={:4}s | [DESTROY] {} ({}) lost {:?} #{}",
                        sec_u,
                        side_tag(t),
                        side_name(t),
                        bk,
                        bid
                    ));
                }
            }

            if sec_u.is_multiple_of(10) {
                territory_samples += 1;
                for t in 0..2 {
                    territory_presence_sum[t] +=
                        territory_unit_value(&world, t as u8, home[t], home[1 - t]);
                }
            }

            if sec_u > 0 && sec_u.is_multiple_of(step_sec) {
                let pa = capture_timeline(&world, team_a_id, sec_u);
                let pb = capture_timeline(&world, team_b_id, sec_u);
                let ta_pres = territory_unit_value(
                    &world,
                    team_a_id,
                    home[team_a_id as usize],
                    home[team_b_id as usize],
                );
                let tb_pres = territory_unit_value(
                    &world,
                    team_b_id,
                    home[team_b_id as usize],
                    home[team_a_id as usize],
                );
                let spread = |tid: u8| -> f32 {
                    let pts: Vec<(f32, f32)> = (0..world.units.len())
                        .filter(|&ui| {
                            (world.units.flags[ui] & UNIT_FLAG_ALIVE) != 0
                                && world.units.team[ui] == tid
                                && world.units.kind[ui] != UnitKind::Engineer as u8
                        })
                        .map(|ui| (world.units.pos_x[ui], world.units.pos_z[ui]))
                        .collect();
                    if pts.len() < 2 {
                        return 0.0;
                    }
                    let cx = pts.iter().map(|p| p.0).sum::<f32>() / pts.len() as f32;
                    let cz = pts.iter().map(|p| p.1).sum::<f32>() / pts.len() as f32;
                    pts.iter().map(|p| (p.0 - cx).hypot(p.1 - cz)).sum::<f32>() / pts.len() as f32
                };
                let sp_a = spread(team_a_id);
                let sp_b = spread(team_b_id);
                let apm_a = apm_enforcers
                    .iter()
                    .enumerate()
                    .filter(|(i, _)| cfg.players[*i].team_id == team_a_id)
                    .map(|(_, a)| a.mean_apm(world.tick.max(1)))
                    .sum::<f32>()
                    / (cfg.players.len() / 2).max(1) as f32;
                let apm_b = apm_enforcers
                    .iter()
                    .enumerate()
                    .filter(|(i, _)| cfg.players[*i].team_id == team_b_id)
                    .map(|(_, a)| a.mean_apm(world.tick.max(1)))
                    .sum::<f32>()
                    / (cfg.players.len() / 2).max(1) as f32;
                println!(
                    "  t={:4}s | A: cr={:5.0} b={}({:5.0}hp) E/I/T/H={}/{}/{}/{} d={} scr={:4} apm={:4.0} terr={:4.0} spr={:2.0} | B: cr={:5.0} b={}({:5.0}hp) E/I/T/H={}/{}/{}/{} d={} scr={:4} apm={:4.0} terr={:4.0} spr={:2.0}",
                    sec_u,
                    pa.credits, pa.prod_bldgs, pa.prod_hp, pa.eng, pa.inf, pa.tank, pa.heli, pa.derricks, pa.scrap_collected, apm_a, ta_pres, sp_a,
                    pb.credits, pb.prod_bldgs, pb.prod_hp, pb.eng, pb.inf, pb.tank, pb.heli, pb.derricks, pb.scrap_collected, apm_b, tb_pres, sp_b,
                );
                if show_map {
                    print_ascii_minimap(&world, team_a_id, team_b_id);
                }
            }
        }

        if world.winner_team().is_some() {
            break;
        }
    }

    let final_sec = world.tick / SIM_TICK_HZ;
    let pa = capture_timeline(&world, team_a_id, final_sec);
    let pb = capture_timeline(&world, team_b_id, final_sec);
    let outcome = match world.winner_team() {
        Some(w) if w == team_a_id => format!("WINNER: A ({label_a}) at t={final_sec}s"),
        Some(_) => format!("WINNER: B ({label_b}) at t={final_sec}s"),
        None => format!("TIMEOUT at t={final_sec}s"),
    };
    println!("--------------------------------------------------------------------------------");
    println!(
        "  END t={:4}s | {} | A: b={}({:.0}hp) E/I/T/H={}/{}/{}/{} d={} scr={} | B: b={}({:.0}hp) E/I/T/H={}/{}/{}/{} d={} scr={}",
        final_sec, outcome,
        pa.prod_bldgs, pa.prod_hp, pa.eng, pa.inf, pa.tank, pa.heli, pa.derricks, pa.scrap_collected,
        pb.prod_bldgs, pb.prod_hp, pb.eng, pb.inf, pb.tank, pb.heli, pb.derricks, pb.scrap_collected,
    );
    for (side, team) in [("A", team_a_id), ("B", team_b_id)] {
        let t = team as usize;
        let to_f = |d: [u32; rts_sim::types::KILL_CAUSES]| d.map(|n| n as f32);
        let deaths = world
            .counters
            .deaths
            .get(t)
            .copied()
            .unwrap_or_default()
            .map(to_f);
        let friendly = world
            .counters
            .friendly_deaths
            .get(t)
            .copied()
            .unwrap_or_default()
            .map(|n| n as f32);
        println!(
            "  Losses by cause {side}: {}",
            crate::telemetry::loss_causes(&deaths, &friendly, 1.0)
        );
    }
    let ca = &cmds_team[team_a_id as usize];
    let cb = &cmds_team[team_b_id as usize];
    println!(
        "  Cmds A (tot={}): Mov={} Form={} Atk={} Q={} Bld={} Rep={} Scr={} Frt={} Gar={} Rel={} | Arty={} Smk={} Dock={} FldR={} HF={} Ping={}",
        ca.total(), ca.move_cmd, ca.formation_move, ca.attack_entity, ca.queue_unit,
        ca.build_order, ca.repair_assist, ca.collect_scrap, ca.fortify, ca.garrison, ca.heli_reload,
        ca.artillery_call, ca.smoke_call, ca.repair_at_building, ca.repair_unit, ca.hold_fire, ca.map_ping
    );
    println!(
        "  Cmds B (tot={}): Mov={} Form={} Atk={} Q={} Bld={} Rep={} Scr={} Frt={} Gar={} Rel={} | Arty={} Smk={} Dock={} FldR={} HF={} Ping={}",
        cb.total(), cb.move_cmd, cb.formation_move, cb.attack_entity, cb.queue_unit,
        cb.build_order, cb.repair_assist, cb.collect_scrap, cb.fortify, cb.garrison, cb.heli_reload,
        cb.artillery_call, cb.smoke_call, cb.repair_at_building, cb.repair_unit, cb.hold_fire, cb.map_ping
    );
    let ta_idx = team_a_id as usize;
    let tb_idx = team_b_id as usize;
    let avg_terr = |t: usize| {
        if territory_samples > 0 {
            territory_presence_sum[t] / territory_samples as f32
        } else {
            0.0
        }
    };
    let flank_pct = |t: usize| {
        let tot = world.counters.tank_dmg_front[t]
            + world.counters.tank_dmg_side[t]
            + world.counters.tank_dmg_rear[t];
        if tot > 0.0 {
            (world.counters.tank_dmg_side[t] + world.counters.tank_dmg_rear[t]) * 100.0 / tot
        } else {
            0.0
        }
    };
    let rear_pct = |t: usize| {
        let tot = world.counters.tank_dmg_front[t]
            + world.counters.tank_dmg_side[t]
            + world.counters.tank_dmg_rear[t];
        if tot > 0.0 {
            world.counters.tank_dmg_rear[t] * 100.0 / tot
        } else {
            0.0
        }
    };
    let lof_stats = |t: usize| {
        let eng = world.counters.tank_engaged_ticks[t] as f32 * SIM_TICK_DT;
        let lof = world.counters.tank_lof_blocked_ticks[t] as f32 * SIM_TICK_DT;
        let pct = if eng > 0.0 { lof * 100.0 / eng } else { 0.0 };
        (lof, pct)
    };
    let mut ra = rejs_team[ta_idx].clone();
    ra.build_site_failed = world.counters.build_placements_failed[ta_idx];
    let mut rb = rejs_team[tb_idx].clone();
    rb.build_site_failed = world.counters.build_placements_failed[tb_idx];
    let (lof_a, lof_pa) = lof_stats(ta_idx);
    let (lof_b, lof_pb) = lof_stats(tb_idx);
    println!("--------------------------------------------------------------------------------");
    println!("SPATIAL & COMBAT:");
    println!(
        "  Derricks stolen: A={} B={}",
        derricks_stolen[ta_idx], derricks_stolen[tb_idx]
    );
    println!(
        "  Avg territory presence (fwd): A={:.0} cr | B={:.0} cr",
        avg_terr(ta_idx),
        avg_terr(tb_idx)
    );
    println!(
        "  Tank dmg taken F/S/R: A={:.0}/{:.0}/{:.0} ({:.1}% flank / {:.1}% rear) | B={:.0}/{:.0}/{:.0} ({:.1}% flank / {:.1}% rear)",
        world.counters.tank_dmg_front[ta_idx], world.counters.tank_dmg_side[ta_idx], world.counters.tank_dmg_rear[ta_idx], flank_pct(ta_idx), rear_pct(ta_idx),
        world.counters.tank_dmg_front[tb_idx], world.counters.tank_dmg_side[tb_idx], world.counters.tank_dmg_rear[tb_idx], flank_pct(tb_idx), rear_pct(tb_idx),
    );
    println!(
        "  Tank LOF blocked: A={:.1}s ({:.1}% engaged) | B={:.1}s ({:.1}% engaged)",
        lof_a, lof_pa, lof_b, lof_pb
    );
    println!(
        "  Spotter-assisted fire (>vision): A={} hits ({:.0} dmg) | B={} hits ({:.0} dmg)",
        world.counters.spotter_assisted_hits[ta_idx],
        world.counters.spotter_assisted_dmg[ta_idx],
        world.counters.spotter_assisted_hits[tb_idx],
        world.counters.spotter_assisted_dmg[tb_idx],
    );
    println!(
        "  Rejected A (tot={}): BldInv={} BldFail={} Q={} Bar={} Scr={} Tgt={} Tog={} NoU={} Png={}",
        ra.total(), ra.build_invalid, ra.build_site_failed, ra.queue_failed,
        ra.barrage_rejected, ra.scrap_missing, ra.target_invalid,
        ra.redundant_toggle, ra.no_valid_units, ra.ping_rate_limited
    );
    println!(
        "  Rejected B (tot={}): BldInv={} BldFail={} Q={} Bar={} Scr={} Tgt={} Tog={} NoU={} Png={}",
        rb.total(), rb.build_invalid, rb.build_site_failed, rb.queue_failed,
        rb.barrage_rejected, rb.scrap_missing, rb.target_invalid,
        rb.redundant_toggle, rb.no_valid_units, rb.ping_rate_limited
    );
    println!("--------------------------------------------------------------------------------");
    println!("KEY EVENTS ({}):", events.len());
    for ev in &events {
        println!("{ev}");
    }
    if let Some(mut mt) = micro_tracer {
        mt.flush_window(&world, final_sec);
        if show_micro {
            mt.print_micro_report();
        }
        if let Some(out_path) = json_out {
            let side_a_won = world.winner_team().map(|w| w == team_a_id);
            let edge_a = match side_a_won {
                Some(true) => 1.0,
                Some(false) => 0.0,
                None => 0.5,
            };
            let payload = mt.into_json(
                &world,
                seed,
                map.id(),
                map_size,
                opts.mode.label(),
                swapped,
                side_a_won,
                edge_a,
                label_a,
                label_b,
                &plans,
                &cmds_team,
                &rejs_team,
                derricks_stolen,
                [avg_terr(0), avg_terr(1)],
            );
            if let Some(parent) = out_path.parent() {
                if !parent.as_os_str().is_empty() {
                    let _ = std::fs::create_dir_all(parent);
                }
            }
            let json = serde_json::to_string_pretty(&payload).expect("serialize trace json");
            std::fs::write(out_path, json).expect("write trace json");
            println!("  Wrote JSON trace to {}", out_path.display());
        }
    }
    println!("================================================================================");
}

/// Applies `cmd` identically to `World::apply_player_command` while classifying rejected or
/// wasted commands (commands that consumed APM without taking effect).
pub(crate) fn audit_and_apply_command(
    world: &mut World,
    cmd: PlayerCommand,
    rej: &mut CommandRejections,
    units_trained: Option<&mut [[u32; 4]; 2]>,
) {
    let owned_alive = |w: &World, pid: u8, ids: &[u32], kind: Option<UnitKind>| -> usize {
        ids.iter()
            .filter_map(|&uid| w.units.index_of(uid))
            .filter(|&ui| {
                (w.units.flags[ui] & UNIT_FLAG_ALIVE) != 0
                    && w.units.owner[ui] == pid
                    && kind.is_none_or(|k| w.units.kind[ui] == k as u8)
            })
            .count()
    };

    match &cmd {
        PlayerCommand::QueueUnit {
            player_id,
            building_id,
            kind,
        } => {
            let pid = *player_id;
            let bid = *building_id;
            let ukind = *kind;
            let prev_q = world
                .buildings
                .index_of(bid)
                .map_or(0, |bi| world.buildings.queue[bi].items.len());
            world.apply_player_command(cmd);
            let new_q = world
                .buildings
                .index_of(bid)
                .map_or(0, |bi| world.buildings.queue[bi].items.len());
            if new_q > prev_q {
                if let (Some(trained), Some(ps)) = (units_trained, world.player_state(pid)) {
                    let t = ps.team_id as usize;
                    if t < 2 {
                        trained[t][ukind as usize] += 1;
                    }
                }
            } else {
                rej.queue_failed += 1;
            }
            return;
        }
        PlayerCommand::ArtilleryCall { .. } | PlayerCommand::SmokeCall { .. } => {
            let prev = world.pending_artillery.len();
            world.apply_player_command(cmd);
            if world.pending_artillery.len() == prev {
                rej.barrage_rejected += 1;
            }
            return;
        }
        PlayerCommand::MapPing {
            player_id,
            kind,
            x,
            z,
        } => {
            if !world.push_map_ping(*player_id, *kind, *x, *z) {
                rej.ping_rate_limited += 1;
            }
            return;
        }
        PlayerCommand::BuildOrder {
            player_id,
            engineer_id,
            kind,
            x,
            z,
            ..
        } => {
            if owned_alive(world, *player_id, &[*engineer_id], Some(UnitKind::Engineer)) == 0 {
                rej.no_valid_units += 1;
            } else {
                let team = world.player_state(*player_id).map_or(0, |p| p.team_id);
                let cx = x.clamp(4.0, world.terrain.width as f32 - 4.0);
                let cz = z.clamp(4.0, world.terrain.height as f32 - 4.0);
                if !kind.is_production()
                    || !world.can_place_building_at_for_team(*kind, cx, cz, team)
                {
                    rej.build_invalid += 1;
                }
            }
        }
        PlayerCommand::CollectScrap {
            player_id,
            engineer_ids,
            scrap_id,
            ..
        } => {
            if owned_alive(world, *player_id, engineer_ids, Some(UnitKind::Engineer)) == 0 {
                rej.no_valid_units += 1;
            } else if *scrap_id != 0 {
                let active = world
                    .scrap
                    .index_of(*scrap_id)
                    .is_some_and(|si| (world.scrap.flags[si] & SCRAP_FLAG_ACTIVE) != 0);
                if !active {
                    rej.scrap_missing += 1;
                }
            }
        }
        PlayerCommand::AttackEntity {
            player_id,
            unit_ids,
            target_id,
            ..
        } => {
            let valid_unit = world
                .units
                .index_of(*target_id)
                .is_some_and(|ui| (world.units.flags[ui] & UNIT_FLAG_ALIVE) != 0);
            let valid_bldg = world.buildings.index_of(*target_id).is_some_and(|bi| {
                (world.buildings.flags[bi] & BLDG_FLAG_ALIVE) != 0
                    && !BuildingKind::from_u8(world.buildings.kind[bi])
                        .is_some_and(BuildingKind::is_indestructible)
            });
            if !valid_unit && !valid_bldg {
                rej.target_invalid += 1;
            } else if owned_alive(world, *player_id, unit_ids, None) == 0 {
                rej.no_valid_units += 1;
            }
        }
        PlayerCommand::HoldFire {
            player_id,
            unit_ids,
            enable,
        } => {
            let mut inf_idx = Vec::new();
            for &id in unit_ids {
                if let Some(bi) = world.buildings.index_of(id) {
                    for &gid in &world.buildings.garrison_units[bi] {
                        if let Some(ui) = world.units.index_of(gid) {
                            if (world.units.flags[ui] & UNIT_FLAG_ALIVE) != 0
                                && world.units.owner[ui] == *player_id
                                && world.units.kind[ui] == UnitKind::Infantry as u8
                            {
                                inf_idx.push(ui);
                            }
                        }
                    }
                } else if let Some(ui) = world.units.index_of(id) {
                    if (world.units.flags[ui] & UNIT_FLAG_ALIVE) != 0
                        && world.units.owner[ui] == *player_id
                        && world.units.kind[ui] == UnitKind::Infantry as u8
                    {
                        inf_idx.push(ui);
                    }
                }
            }
            if inf_idx.is_empty() {
                rej.no_valid_units += 1;
            } else if let Some(want) = enable {
                if inf_idx
                    .iter()
                    .all(|&ui| ((world.units.flags[ui] & UNIT_FLAG_HOLD_FIRE) != 0) == *want)
                {
                    rej.redundant_toggle += 1;
                }
            }
        }
        PlayerCommand::Fortify {
            player_id,
            unit_ids,
            enable,
            ..
        } => {
            let inf_idx: Vec<usize> = unit_ids
                .iter()
                .filter_map(|&uid| world.units.index_of(uid))
                .filter(|&ui| {
                    (world.units.flags[ui] & UNIT_FLAG_ALIVE) != 0
                        && world.units.owner[ui] == *player_id
                        && world.units.kind[ui] == UnitKind::Infantry as u8
                })
                .collect();
            if inf_idx.is_empty() {
                rej.no_valid_units += 1;
            } else if let Some(want) = enable {
                let all_match = inf_idx.iter().all(|&ui| {
                    let is_fort = if (world.units.flags[ui] & UNIT_FLAG_FORTIFYING) != 0 {
                        world.units.fortify_target[ui] == 1
                    } else {
                        (world.units.flags[ui] & UNIT_FLAG_FORTIFIED) != 0
                    };
                    is_fort == *want
                });
                if all_match {
                    rej.redundant_toggle += 1;
                }
            }
        }
        PlayerCommand::Move {
            player_id,
            unit_ids,
            ..
        }
        | PlayerCommand::AttackMove {
            player_id,
            unit_ids,
            ..
        }
        | PlayerCommand::FormationMove {
            player_id,
            unit_ids,
            ..
        }
        | PlayerCommand::Stop {
            player_id,
            unit_ids,
        }
        | PlayerCommand::RepairAtBuilding {
            player_id,
            unit_ids,
            ..
        }
        | PlayerCommand::LoadTransport {
            player_id,
            unit_ids,
            ..
        }
        | PlayerCommand::UnloadTransport {
            player_id,
            unit_ids,
            ..
        } => {
            if owned_alive(world, *player_id, unit_ids, None) == 0 {
                rej.no_valid_units += 1;
            }
        }
        PlayerCommand::Garrison {
            player_id,
            unit_ids,
            ..
        } => {
            let valid = unit_ids
                .iter()
                .filter_map(|&uid| world.units.index_of(uid))
                .any(|ui| {
                    (world.units.flags[ui] & UNIT_FLAG_ALIVE) != 0
                        && world.units.owner[ui] == *player_id
                        && UnitKind::from_u8(world.units.kind[ui])
                            .is_some_and(UnitKind::can_garrison)
                });
            if !valid {
                rej.no_valid_units += 1;
            }
        }
        PlayerCommand::RepairOrAssist {
            player_id,
            engineer_ids,
            ..
        }
        | PlayerCommand::EngineerAutoMode {
            player_id,
            engineer_ids,
            ..
        }
        | PlayerCommand::RepairUnit {
            player_id,
            engineer_ids,
            ..
        } => {
            if owned_alive(world, *player_id, engineer_ids, Some(UnitKind::Engineer)) == 0 {
                rej.no_valid_units += 1;
            }
        }
        PlayerCommand::HelipadReload {
            player_id,
            heli_ids,
            ..
        } => {
            if owned_alive(world, *player_id, heli_ids, Some(UnitKind::Helicopter)) == 0 {
                rej.no_valid_units += 1;
            }
        }
        PlayerCommand::Ungarrison { .. }
        | PlayerCommand::CancelQueue { .. }
        | PlayerCommand::SetRally { .. }
        | PlayerCommand::EjectDocked { .. } => {}
    }

    world.apply_player_command(cmd);
}

/// The bots of all players, and the plans that those of each team follow.
pub(crate) fn create_bots(
    cfg: &MatchConfig,
    team_a_id: u8,
    spec_a: &BotSpec,
    spec_b: &BotSpec,
    difficulty: BotDifficulty,
    plan_draw: PlanDraw,
) -> (Vec<Box<dyn CompetitorBot>>, [Vec<String>; 2]) {
    let mut plans: [Vec<String>; 2] = Default::default();
    let mut slots = [0; 2];
    let bots = cfg
        .players
        .iter()
        .map(|p| {
            let is_side_a = p.team_id == team_a_id;
            let spec = if is_side_a { spec_a } else { spec_b };
            let team = p.team_id as usize;
            let slot = slots[team];
            slots[team] += 1;
            let pick = |plans: &[Plan]| plan_draw.pick(plans, cfg.seed, is_side_a, slot);
            let (bot, plan) = spec.instantiate(p.player_id, p.team_id, difficulty, pick);
            plans[team].extend(plan.map(str::to_string));
            bot
        })
        .collect();
    (bots, plans)
}

/// Adds one second of `team_id`'s combat units to `style`.
fn sample_style(
    world: &World,
    team_id: u8,
    home: [(f32, f32); 2],
    players: f32,
    style: &mut StyleMetrics,
) {
    let t = team_id as usize;
    let (own, enemy) = (home[t], home[1 - t]);
    let axis = (enemy.0 - own.0, enemy.1 - own.1);
    let span = axis.0.hypot(axis.1).max(1.0);
    let mut attacking = 0.0;
    for ui in 0..world.units.len() {
        if (world.units.flags[ui] & UNIT_FLAG_ALIVE) == 0 || world.units.team[ui] != team_id {
            continue;
        }
        let Some(kind) = UnitKind::from_u8(world.units.kind[ui]) else {
            continue;
        };
        if kind == UnitKind::Engineer {
            continue;
        }
        let (dx, dz) = (world.units.pos_x[ui] - own.0, world.units.pos_z[ui] - own.1);
        let progress = (dx * axis.0 + dz * axis.1) / (span * span);
        let aside = (dz * axis.0 - dx * axis.1).abs() / (span * span);
        let cost = kind.credit_cost() as f32;
        style.army += f64::from(cost);
        style.army_progress += f64::from(cost * progress.clamp(0.0, 1.0));
        if progress < 0.6 {
            continue;
        }
        attacking += cost;
        style.attackers += f64::from(cost);
        style.attackers_aside += f64::from(cost * aside);
        let to_base = (world.units.pos_x[ui] - enemy.0).hypot(world.units.pos_z[ui] - enemy.1);
        if to_base < span * 0.25 {
            style.attackers_at_base += f64::from(cost);
        }
    }
    if style.first_attack_sec.is_none() && attacking >= StyleMetrics::ATTACK_CREDITS * players {
        style.first_attack_sec = Some(world.tick as f32 * SIM_TICK_DT);
    }
}

/// Notes when the team finished its second Barracks and Factory.
fn sample_second_buildings(world: &World, team_id: u8, style: &mut StyleMetrics) {
    let complete = |kind: BuildingKind| {
        (0..world.buildings.len())
            .filter(|&bi| {
                world.buildings.kind[bi] == kind as u8
                    && world.buildings.team[bi] == team_id
                    && (world.buildings.flags[bi] & BLDG_FLAG_ALIVE) != 0
                    && (world.buildings.flags[bi] & BLDG_FLAG_UNDER_CONSTRUCTION) == 0
            })
            .count()
    };
    let now = Some(world.tick as f32 * SIM_TICK_DT);
    if style.second_barracks_sec.is_none() && complete(BuildingKind::Barracks) >= 2 {
        style.second_barracks_sec = now;
    }
    if style.second_factory_sec.is_none() && complete(BuildingKind::Factory) >= 2 {
        style.second_factory_sec = now;
    }
}

/// Applies per-spec base passive income multipliers (e.g., `hof:boss` = `1.20x`, matching AI difficulty scaling).
fn apply_spec_income_multipliers(
    world: &mut World,
    cfg: &MatchConfig,
    team_a_id: u8,
    spec_a: &BotSpec,
    spec_b: &BotSpec,
) {
    for p in &cfg.players {
        let mult = if p.team_id == team_a_id {
            spec_a.income_multiplier()
        } else {
            spec_b.income_multiplier()
        };
        if (mult - 1.0).abs() > 1e-5 {
            let ps = &mut world.players[p.player_id as usize];
            ps.base_passive_income_per_sec *= mult;
            ps.passive_income_per_sec = ps.base_passive_income_per_sec;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{territory_weight, EvalSuite};

    #[test]
    fn round_suites_have_16_seeds_of_which_the_fast_one_plays_8() {
        for n in [1, 37, 38, 39] {
            let (round, fast) = (
                EvalSuite::Round(n).matchups(),
                EvalSuite::RoundFast(n).matchups(),
            );
            assert_eq!((round.len(), fast.len()), (32, 16));
            assert_eq!(fast, round[..16]);

            let seeds = |n| -> std::collections::BTreeSet<u64> {
                EvalSuite::Round(n).matchups().iter().map(|m| m.0).collect()
            };
            assert_eq!(seeds(n).len(), 16);
            assert!(seeds(n).is_disjoint(&seeds(n + 1)));
            for (size, games) in [(192, 8), (256, 16), (320, 8)] {
                assert_eq!(round.iter().filter(|m| m.2 == size).count(), games);
            }
        }
    }

    #[test]
    fn a_round_seed_means_the_same_map_in_every_suite() {
        for n in [37, 38] {
            let (round, fast) = (EvalSuite::Round(n), EvalSuite::RoundFast(n));
            for suite in [round, fast] {
                for (seed, map, size, _) in suite.matchups() {
                    for hint in [None, Some(round), Some(fast)] {
                        let found = EvalSuite::lookup_seed_defaults(seed, hint);
                        assert_eq!(found, Some((map, size)), "seed {seed}, hint {hint:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn audit_and_apply_command_classifies_rejected_and_wasted_commands() {
        use super::{
            audit_and_apply_command, CommandRejections, MapId, MatchConfig, PlayerCommand, World,
        };
        use rts_sim::types::{BuildingKind, UnitKind};

        let mut cfg = MatchConfig::symmetric_sized(101, 2, 2, 256, 256);
        cfg.map = MapId::AlpineVillage;
        let mut world = World::new_match(cfg);
        let mut rej = CommandRejections::default();

        // 1. QueueUnit on nonexistent building -> queue_failed
        audit_and_apply_command(
            &mut world,
            PlayerCommand::QueueUnit {
                player_id: 0,
                building_id: 999_999,
                kind: UnitKind::Infantry,
            },
            &mut rej,
            None,
        );
        assert_eq!(rej.queue_failed, 1);

        // 2. ArtilleryCall in unexplored fog -> barrage_rejected
        audit_and_apply_command(
            &mut world,
            PlayerCommand::ArtilleryCall {
                player_id: 0,
                x: 240.0,
                z: 240.0,
            },
            &mut rej,
            None,
        );
        assert_eq!(rej.barrage_rejected, 1);

        // 3. CollectScrap on missing scrap_id -> scrap_missing
        let eng_id = (0..world.units.len())
            .find(|&i| world.units.owner[i] == 0 && world.units.kind[i] == UnitKind::Engineer as u8)
            .map(|i| world.units.ids[i])
            .unwrap();
        audit_and_apply_command(
            &mut world,
            PlayerCommand::CollectScrap {
                player_id: 0,
                engineer_ids: vec![eng_id],
                scrap_id: 888_888,
                x: 0.0,
                z: 0.0,
                radius: 16.0,
                shift_queue: false,
            },
            &mut rej,
            None,
        );
        assert_eq!(rej.scrap_missing, 1);

        // 4. AttackEntity on indestructible Oil Derrick -> target_invalid
        let derrick_id = (0..world.buildings.len())
            .find(|&bi| world.buildings.kind[bi] == BuildingKind::OilDerrick as u8)
            .map(|bi| world.buildings.ids[bi])
            .unwrap();
        audit_and_apply_command(
            &mut world,
            PlayerCommand::AttackEntity {
                player_id: 0,
                unit_ids: vec![eng_id],
                target_id: derrick_id,
                shift_queue: false,
            },
            &mut rej,
            None,
        );
        assert_eq!(rej.target_invalid, 1);

        // 5. Redundant HoldFire toggle -> redundant_toggle
        let inf_id = world.spawn_match_unit(UnitKind::Infantry, 0, 0, 40.0, 40.0, 0.0);
        audit_and_apply_command(
            &mut world,
            PlayerCommand::HoldFire {
                player_id: 0,
                unit_ids: vec![inf_id],
                enable: Some(true),
            },
            &mut rej,
            None,
        );
        assert_eq!(rej.redundant_toggle, 0);
        audit_and_apply_command(
            &mut world,
            PlayerCommand::HoldFire {
                player_id: 0,
                unit_ids: vec![inf_id],
                enable: Some(true),
            },
            &mut rej,
            None,
        );
        assert_eq!(rej.redundant_toggle, 1);

        // 6. Move with dead/nonexistent unit -> no_valid_units
        audit_and_apply_command(
            &mut world,
            PlayerCommand::Move {
                player_id: 0,
                unit_ids: vec![777_777],
                x: 50.0,
                z: 50.0,
                shift_queue: false,
            },
            &mut rej,
            None,
        );
        assert_eq!(rej.no_valid_units, 1);
    }

    #[test]
    fn territory_weight_zeroes_home_and_rewards_midline_and_beyond() {
        let own = (20.0, 20.0);
        let enemy = (220.0, 220.0);
        assert_eq!(territory_weight(20.0, 20.0, own, enemy), 0.0); // own home
        assert_eq!(territory_weight(80.0, 80.0, own, enemy), 0.0); // prog = 0.30
        let mid = territory_weight(100.0, 100.0, own, enemy); // prog = 0.40
        assert!((mid - 0.5).abs() < 1e-4, "expected 0.5, got {mid}");
        assert_eq!(territory_weight(120.0, 120.0, own, enemy), 1.0); // prog = 0.50 (midline)
        assert_eq!(territory_weight(220.0, 220.0, own, enemy), 1.0); // enemy home
    }

    #[cfg(feature = "hof_anchors")]
    #[test]
    fn apply_spec_income_multipliers_boosts_hof_boss_only() {
        use super::{apply_spec_income_multipliers, BotSpec, MapId, MatchConfig, World};
        let mut cfg = MatchConfig::symmetric_sized(101, 2, 2, 256, 256);
        cfg.map = MapId::AlpineVillage;
        cfg.passive_income_per_sec = 10.0;
        let boss = BotSpec::parse("hof:boss").unwrap();
        let norm = BotSpec::parse("hof:prev2").unwrap();

        let mut w1 = World::new_match(cfg.clone());
        apply_spec_income_multipliers(&mut w1, &cfg, 0, &boss, &norm);
        assert!((w1.players[0].base_passive_income_per_sec - 12.0).abs() < 1e-4);
        assert!((w1.players[0].passive_income_per_sec - 12.0).abs() < 1e-4);
        assert!((w1.players[1].base_passive_income_per_sec - 10.0).abs() < 1e-4);

        // Verify swapped teams boost team 1 (Side A) only
        let mut w2 = World::new_match(cfg.clone());
        apply_spec_income_multipliers(&mut w2, &cfg, 1, &boss, &norm);
        assert!((w2.players[0].base_passive_income_per_sec - 10.0).abs() < 1e-4);
        assert!((w2.players[1].base_passive_income_per_sec - 12.0).abs() < 1e-4);
        assert!((w2.players[1].passive_income_per_sec - 12.0).abs() < 1e-4);
    }

    #[cfg(feature = "exploiters")]
    #[test]
    fn apply_spec_income_multipliers_boosts_exploiters_10_pct() {
        use super::{apply_spec_income_multipliers, BotSpec, MapId, MatchConfig, World};
        let mut cfg = MatchConfig::symmetric_sized(101, 2, 2, 256, 256);
        cfg.map = MapId::AlpineVillage;
        cfg.passive_income_per_sec = 10.0;
        let norm = BotSpec::parse("hof:prev2").unwrap();

        for spec in ["exp:flanker", "exp:ambush"] {
            let exp = BotSpec::parse(spec).unwrap();
            let mut w1 = World::new_match(cfg.clone());
            apply_spec_income_multipliers(&mut w1, &cfg, 0, &exp, &norm);
            assert!((w1.players[0].base_passive_income_per_sec - 11.0).abs() < 1e-4);
            assert!((w1.players[0].passive_income_per_sec - 11.0).abs() < 1e-4);
            assert!((w1.players[1].base_passive_income_per_sec - 10.0).abs() < 1e-4);

            let mut w2 = World::new_match(cfg.clone());
            apply_spec_income_multipliers(&mut w2, &cfg, 1, &exp, &norm);
            assert!((w2.players[0].base_passive_income_per_sec - 10.0).abs() < 1e-4);
            assert!((w2.players[1].base_passive_income_per_sec - 11.0).abs() < 1e-4);
            assert!((w2.players[1].passive_income_per_sec - 11.0).abs() < 1e-4);
        }
    }
}
