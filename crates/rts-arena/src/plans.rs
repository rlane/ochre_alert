//! How strong each plan of a bot is, and whether its plans really look different
//! (`rts-arena plans`).
//!
//! Every plan plays the same games. They are compared by what an opponent would notice, in four
//! [`ASPECTS`]. Two plans are different if at least [`MIN_ASPECTS`] of these differ by an amount
//! that a player could see. Small changes, such as swapping two early orders, do not add up.

use std::fmt::Write;

use rayon::prelude::*;
use rts_ai::plan::Plan;
use rts_sim::types::{MapId, UnitKind};
use rts_sim::vars::DefaultStats;
use serde::Serialize;

use crate::ab::AbMode;
use crate::policy::{BotSpec, PlanDraw};
use crate::runner::{run_single_match, EvalSuite, MatchMode, RunOptions, STYLE_SECS};
use crate::telemetry::{MatchReport, TeamMetrics};

pub const ASPECTS: [&str; 4] = ["buildings", "army", "first attack", "where"];
/// Aspects in which two plans must differ.
pub const MIN_ASPECTS: usize = 2;
/// Different plans that every bot of the league should have.
pub const WANTED_PLANS: usize = 3;
/// How far a plan may score below the bot's first one, up to [`GOOD_ENOUGH`].
const MAX_GAP: f32 = 0.10;
/// A plan with this score is never too weak.
const GOOD_ENOUGH: f32 = 0.30;
/// The gate only fails a plan if it is too weak by this many standard errors, as in `ab`.
const GATE_STANDARD_ERRORS: f32 = 1.25;

/// Something that an opponent can notice.
struct Trait {
    name: &'static str,
    /// Index in [`ASPECTS`].
    aspect: usize,
    /// The smallest difference that a player would notice.
    noticeable: f32,
    /// How to print it: as a time or as a percentage.
    is_time: bool,
    /// `None` if the match has no answer, for example because nobody attacked.
    of: fn(&TeamMetrics) -> Option<f32>,
}

const fn time(
    name: &'static str,
    aspect: usize,
    noticeable: f32,
    of: fn(&TeamMetrics) -> Option<f32>,
) -> Trait {
    Trait {
        name,
        aspect,
        noticeable,
        is_time: true,
        of,
    }
}

const fn share(
    name: &'static str,
    aspect: usize,
    noticeable: f32,
    of: fn(&TeamMetrics) -> Option<f32>,
) -> Trait {
    Trait {
        name,
        aspect,
        noticeable,
        is_time: false,
        of,
    }
}

const TRAITS: [Trait; 12] = [
    time("Factory", 0, 30.0, |t| Some(or_never(t.first_factory_sec))),
    time("Helipad", 0, 60.0, |t| Some(or_never(t.first_helipad_sec))),
    time("2nd Barracks", 0, 60.0, |t| {
        Some(or_never(t.style.second_barracks_sec))
    }),
    time("2nd Factory", 0, 60.0, |t| {
        Some(or_never(t.style.second_factory_sec))
    }),
    share("infantry by 5:00", 1, 0.15, |t| {
        army_share(t, UnitKind::Infantry, 300)
    }),
    share("helicopters by 5:00", 1, 0.15, |t| {
        army_share(t, UnitKind::Helicopter, 300)
    }),
    share("infantry by 7:30", 1, 0.15, |t| {
        army_share(t, UnitKind::Infantry, 450)
    }),
    share("helicopters by 7:30", 1, 0.15, |t| {
        army_share(t, UnitKind::Helicopter, 450)
    }),
    time("first attack", 2, 45.0, |t| {
        Some(or_never(t.style.first_attack_sec))
    }),
    share("how far forward", 3, 0.10, |t| {
        ratio(t.style.army_progress, t.style.army)
    }),
    share("attack off centre", 3, 0.10, |t| {
        ratio(t.style.attackers_aside, t.style.attackers)
    }),
    share("attack on the base", 3, 0.25, |t| {
        ratio(t.style.attackers_at_base, t.style.attackers)
    }),
];

/// Whatever comes after the watched part of the match counts as its end.
fn or_never(sec: Option<f32>) -> f32 {
    sec.unwrap_or(f32::MAX).min(STYLE_SECS as f32)
}

fn ratio(part: f64, whole: f64) -> Option<f32> {
    (whole > 0.0).then_some((part / whole) as f32)
}

/// Share of the money for combat units that went into `kind` up to `sec`.
fn army_share(t: &TeamMetrics, kind: UnitKind, sec: u32) -> Option<f32> {
    let point = t
        .timeline
        .iter()
        .find(|p| p.sec >= sec)
        .or(t.timeline.last())?;
    let spent = |k: UnitKind| f64::from(point.trained[k as usize]) * f64::from(k.credit_cost());
    let kinds = [UnitKind::Infantry, UnitKind::Tank, UnitKind::Helicopter];
    ratio(spent(kind), kinds.into_iter().map(spent).sum())
}

/// Mean and standard error. The two games of a pair with swapped sides count as one sample.
fn mean_of_pairs(values: &[f32]) -> (f32, f32) {
    let pairs: Vec<f32> = values
        .chunks(2)
        .map(|c| c.iter().sum::<f32>() / c.len() as f32)
        .collect();
    let n = pairs.len().max(1) as f32;
    let mean = pairs.iter().sum::<f32>() / n;
    let var = pairs.iter().map(|v| (v - mean).powi(2)).sum::<f32>() / (n - 1.0).max(1.0);
    (mean, (var / n).sqrt())
}

fn mean_trait(games: &[MatchReport], of: fn(&TeamMetrics) -> Option<f32>) -> f32 {
    let values: Vec<f32> = games.iter().filter_map(|g| of(&g.team_a)).collect();
    values.iter().sum::<f32>() / values.len().max(1) as f32
}

/// How much two plans differ in each aspect: 1 is just noticeable.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Difference([f32; ASPECTS.len()]);

impl Difference {
    /// Both plans have played the same games, in the same order.
    fn between(a: &[MatchReport], b: &[MatchReport]) -> Self {
        let mut aspects = [0.0_f32; ASPECTS.len()];
        for t in &TRAITS {
            let deltas: Vec<f32> = a
                .iter()
                .zip(b)
                .filter_map(|(a, b)| Some((t.of)(&a.team_a)? - (t.of)(&b.team_a)?))
                .collect();
            let (mean, error) = mean_of_pairs(&deltas);
            let sure = (mean.abs() - error).max(0.0) / t.noticeable;
            aspects[t.aspect] = aspects[t.aspect].max(sure);
        }
        Self(aspects)
    }

    fn noticed(&self) -> usize {
        self.0.iter().filter(|&&d| d >= 1.0).count()
    }

    fn is_different(&self) -> bool {
        self.noticed() >= MIN_ASPECTS
    }

    /// For ranking. One aspect cannot make up for the others, however much it differs.
    fn total(&self) -> f32 {
        self.0.iter().map(|d| d.min(2.0)).sum()
    }
}

/// Number of plans when those that look alike count as one, also through others in between.
fn count_different(n: usize, is_different: impl Fn(usize, usize) -> bool) -> usize {
    let mut group: Vec<usize> = (0..n).collect();
    for a in 0..n {
        for b in 0..a {
            if !is_different(a, b) {
                let (from, to) = (group[a], group[b]);
                group
                    .iter_mut()
                    .filter(|g| **g == from)
                    .for_each(|g| *g = to);
            }
        }
    }
    group.sort_unstable();
    group.dedup();
    group.len()
}

/// Strength and closest lookalike of one plan. Scores are from 0 to 1.
#[derive(Debug, Clone, Serialize)]
pub struct PlanResult {
    pub name: String,
    pub summary: String,
    pub games: usize,
    /// Mean of `league_points`: wins, plus a little for timeouts in which it was ahead.
    pub score: f32,
    pub standard_error: f32,
    pub timeouts: usize,
    /// Who was ahead, timeouts included. Only a diagnostic.
    pub edge: f32,
    /// `None` if the bot has only one plan.
    pub closest: Option<String>,
    /// Whether an opponent could tell it from the closest one.
    pub is_different: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct PlansReport {
    pub bot: String,
    pub plans: Vec<PlanResult>,
    /// Number of plans when lookalikes count as one.
    pub different: usize,
    #[serde(skip)]
    pub text: String,
}

impl PlansReport {
    /// Why the plans are not good enough for the league, if they are not.
    pub fn problems(&self) -> Vec<String> {
        let mut problems = Vec::new();
        if self.different < WANTED_PLANS {
            problems.push(format!(
                "{} different plan(s), but every bot needs {WANTED_PLANS}",
                self.different
            ));
        }
        let floor = self
            .plans
            .first()
            .map_or(0.0, |p| (p.score - MAX_GAP).min(GOOD_ENOUGH));
        for p in &self.plans {
            if p.score + GATE_STANDARD_ERRORS * p.standard_error < floor {
                problems.push(format!(
                    "plan '{}' scores {:.1}%, but needs {:.1}%",
                    p.name,
                    p.score * 100.0,
                    floor * 100.0
                ));
            }
        }
        problems
    }
}

/// One game that every plan of the bot plays.
#[derive(Clone, Copy)]
struct Case<'a> {
    opponent: &'a BotSpec,
    mode: MatchMode,
    /// As in [`EvalSuite::matchups`].
    game: (u64, MapId, u32, bool),
    /// Decides the plans of the opponent.
    plan_draw: PlanDraw,
}

/// Opponents come first, so that the games against each are next to each other.
fn schedule(opponents: &[BotSpec], mode: AbMode, suite: EvalSuite) -> Vec<Case<'_>> {
    let matchups = suite.matchups();
    let mut cases = Vec::new();
    for (o, opponent) in opponents.iter().enumerate() {
        for (m, &mode) in mode.modes().iter().enumerate() {
            cases.extend(matchups.iter().enumerate().map(|(i, &game)| Case {
                opponent,
                mode,
                game,
                // Both games of a pair with swapped sides get the same plans.
                plan_draw: PlanDraw::InTurn {
                    pair: i / 2,
                    offset: o + m,
                },
            }));
        }
    }
    cases
}

/// Plays all plans of `bot` against each opponent and reports on them. A bot without plans counts
/// as having one. Opponents take their plans in turn. The mode and plan draw in `opts` are ignored.
pub fn run(bot: &BotSpec, opponents: &[BotSpec], mode: AbMode, opts: &RunOptions) -> PlansReport {
    const ONLY: &[Plan] = &[Plan {
        name: "only",
        summary: "This bot has no plans yet",
    }];
    let (plans, specs) = match bot.plans() {
        [] => (ONLY, vec![bot.clone()]),
        plans => {
            let spec = |p: &Plan| bot.clone().with_plan(p.name).expect("its own plan");
            (plans, plans.iter().map(spec).collect())
        }
    };
    let cases = schedule(opponents, mode, opts.suite);
    let jobs: Vec<_> = specs
        .iter()
        .flat_map(|spec| cases.iter().map(move |&case| (spec, case)))
        .collect();
    let mut exec_order: Vec<usize> = (0..jobs.len()).collect();
    exec_order.sort_by_key(|&idx| {
        let (_, case) = jobs[idx];
        (
            std::cmp::Reverse(case.mode.player_count()),
            std::cmp::Reverse(case.game.2),
        )
    });
    let completed: Vec<(usize, MatchReport)> = exec_order
        .into_par_iter()
        .with_max_len(1)
        .map(|idx| {
            let (spec, case) = jobs[idx];
            let (seed, map, size, swapped) = case.game;
            let opts = RunOptions {
                mode: case.mode,
                plan_draw: case.plan_draw,
                ..opts.clone()
            };
            (
                idx,
                run_single_match(spec, case.opponent, seed, map, size, swapped, &opts),
            )
        })
        .collect();
    let mut slots: Vec<Option<MatchReport>> = (0..jobs.len()).map(|_| None).collect();
    for (idx, rep) in completed {
        slots[idx] = Some(rep);
    }
    let flat_reports: Vec<MatchReport> = slots.into_iter().map(Option::unwrap).collect();
    let mut games: Vec<Vec<MatchReport>> = flat_reports
        .chunks(cases.len().max(1))
        .map(<[MatchReport]>::to_vec)
        .collect();
    games.resize_with(plans.len(), Vec::new);

    let modes: Vec<_> = mode.modes().iter().map(|m| m.label()).collect();
    let mut text = format!(
        "PLANS of {}: {} games each ({}, suite {})\n",
        bot.label(),
        cases.len(),
        modes.join(" + "),
        opts.suite.label()
    );
    for plan in plans {
        let _ = writeln!(text, "  {:<10} {}", plan.name, plan.summary);
    }
    let per_opponent = cases.len() / opponents.len().max(1);
    write_strength(&mut text, plans, opponents, per_opponent, &games);
    write_traits(&mut text, plans, &games);
    let table: Vec<Vec<Difference>> = games
        .iter()
        .map(|a| games.iter().map(|b| Difference::between(a, b)).collect())
        .collect();
    write_differences(&mut text, plans, &table);
    let results = plans
        .iter()
        .zip(&games)
        .enumerate()
        .map(|(i, (plan, games))| {
            let scores: Vec<f32> = games.iter().map(MatchReport::points_a).collect();
            let (score, standard_error) = mean_of_pairs(&scores);
            let closest = closest_lookalike(&table, i);
            PlanResult {
                name: plan.name.to_string(),
                summary: plan.summary.to_string(),
                games: games.len(),
                score,
                standard_error,
                timeouts: count_timeouts(games),
                edge: mean_edge(games),
                closest: closest.map(|c| plans[c].name.to_string()),
                is_different: closest.is_none_or(|c| table[i][c].is_different()),
            }
        });
    let mut report = PlansReport {
        bot: bot.label(),
        plans: results.collect(),
        different: count_different(plans.len(), |a, b| table[a][b].is_different()),
        text: String::new(),
    };
    let _ = writeln!(
        text,
        "\n{} different plan(s) of {}",
        report.different,
        plans.len()
    );
    for problem in report.problems() {
        let _ = writeln!(text, "PROBLEM: {problem}");
    }
    report.text = text;
    report
}

/// The plan that is hardest to tell from plan `a`.
fn closest_lookalike(table: &[Vec<Difference>], a: usize) -> Option<usize> {
    let key = |b: usize| {
        let d = &table[a][b];
        (d.noticed().min(MIN_ASPECTS), d.total())
    };
    (0..table.len())
        .filter(|&b| b != a)
        .min_by(|&x, &y| key(x).partial_cmp(&key(y)).expect("finite"))
}

fn count_timeouts(games: &[MatchReport]) -> usize {
    games.iter().filter(|g| g.side_a_won.is_none()).count()
}

fn mean_edge(games: &[MatchReport]) -> f32 {
    games.iter().map(|g| g.edge_a).sum::<f32>() / games.len().max(1) as f32
}

fn write_strength(
    out: &mut String,
    plans: &[Plan],
    opponents: &[BotSpec],
    per_opponent: usize,
    games: &[Vec<MatchReport>],
) {
    let _ = write!(
        out,
        "\nSTRENGTH (score in %; a timeout gives up to 25 to the side ahead and 0 to the other. 'ahead' = who was ahead, does not count)\n  {:<10} {:>13} {:>8} {:>6}",
        "plan", "all", "timeouts", "ahead"
    );
    for o in opponents {
        let _ = write!(out, " {:>14}", o.label());
    }
    out.push('\n');
    for (plan, games) in plans.iter().zip(games) {
        let scores: Vec<f32> = games.iter().map(|g| g.points_a() * 100.0).collect();
        let (mean, error) = mean_of_pairs(&scores);
        let _ = write!(
            out,
            "  {:<10} {mean:>6.1} ± {error:<4.1} {:>8} {:>6.1}",
            plan.name,
            count_timeouts(games),
            mean_edge(games) * 100.0
        );
        for scores in scores.chunks(per_opponent.max(1)) {
            let _ = write!(out, " {:>14.1}", mean_of_pairs(scores).0);
        }
        out.push('\n');
    }
}

fn write_traits(out: &mut String, plans: &[Plan], games: &[Vec<MatchReport>]) {
    let _ = write!(
        out,
        "\nWHAT AN OPPONENT SEES (first {} minutes)\n  {:<21}",
        STYLE_SECS / 60,
        ""
    );
    for plan in plans {
        let _ = write!(out, " {:>10}", plan.name);
    }
    let _ = writeln!(out, " {:>12}", "noticeable");
    let show = |t: &Trait, v: f32| match t.is_time {
        true if v >= STYLE_SECS as f32 - 1.0 => "never".to_string(),
        true => format!("{}:{:02}", v as u32 / 60, v as u32 % 60),
        false => format!("{:.0}%", v * 100.0),
    };
    for t in &TRAITS {
        let _ = write!(out, "  {:<21}", t.name);
        for games in games {
            let _ = write!(out, " {:>10}", show(t, mean_trait(games, t.of)));
        }
        let _ = writeln!(out, " {:>12}", show(t, t.noticeable));
    }
}

fn write_differences(out: &mut String, plans: &[Plan], table: &[Vec<Difference>]) {
    let _ = write!(
        out,
        "\nCLOSEST LOOKALIKE (1.0 = just noticeable; different plans have {MIN_ASPECTS} aspects at 1.0 or more)\n  {:<10} {:<10}",
        "plan", "looks like"
    );
    for aspect in ASPECTS {
        let _ = write!(out, " {aspect:>12}");
    }
    out.push('\n');
    for (a, plan) in plans.iter().enumerate() {
        let Some(b) = closest_lookalike(table, a) else {
            continue;
        };
        let _ = write!(out, "  {:<10} {:<10}", plan.name, plans[b].name);
        for d in table[a][b].0 {
            let _ = write!(out, " {d:>12.1}");
        }
        let verdict = if table[a][b].is_different() {
            "different"
        } else {
            "LOOKALIKE"
        };
        let _ = writeln!(out, "  {verdict}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    use rts_ai::BotDifficulty;
    use rts_sim::types::MatchConfig;

    use crate::runner::create_bots;
    use crate::telemetry::{StyleMetrics, TimelinePoint};

    /// The plans of the opponent's players in a game, created as in a real match.
    fn opponent_plans(case: &Case) -> Vec<String> {
        let (seed, _, size, swapped) = case.game;
        let cfg = MatchConfig::symmetric_sized(seed, case.mode.player_count(), 2, size, size);
        let team_a = u8::from(swapped);
        let (_, [team_0, team_1]) = create_bots(
            &cfg,
            team_a,
            case.opponent,
            case.opponent,
            BotDifficulty::Hard,
            case.plan_draw,
        );
        if swapped {
            team_0
        } else {
            team_1
        }
    }

    /// Difference between the most and the least frequent of all `plans`.
    fn imbalance<'a>(plans: &[Plan], played: impl IntoIterator<Item = &'a String>) -> usize {
        let mut counts: BTreeMap<&str, usize> = plans.iter().map(|p| (p.name, 0)).collect();
        for plan in played {
            *counts.get_mut(plan.as_str()).expect("one of its plans") += 1;
        }
        let (min, max) = (counts.values().min(), counts.values().max());
        max.unwrap() - min.unwrap()
    }

    #[test]
    fn opponents_show_all_their_plans_equally_often() {
        let mut specs: Vec<String> = rts_ai::CompetitorId::ALL
            .iter()
            .filter(|id| id.is_enabled())
            .map(|id| format!("bot:{}", id.as_str()))
            .collect();
        if cfg!(feature = "hof_anchors") {
            specs.extend(["hof:prev1", "hof:prev2", "hof:boss"].map(String::from));
        }
        let opponents: Vec<BotSpec> = specs
            .iter()
            .map(|s| BotSpec::parse(s).unwrap())
            .filter(|o| o.plans().len() > 1)
            .collect();
        for suite in [37, 38, 39].map(EvalSuite::RoundFast).into_iter().chain([
            EvalSuite::Screen,
            EvalSuite::Check,
            EvalSuite::Mini,
        ]) {
            let cases = schedule(&opponents, AbMode::Both, suite);
            let per_mode = suite.matchups().len();
            for both_modes in cases.chunks(2 * per_mode) {
                let plans = both_modes[0].opponent.plans();
                let played: Vec<_> = both_modes.iter().map(opponent_plans).collect();
                let what = format!("{} in {}", both_modes[0].opponent.label(), suite.label());
                assert!(played.chunks(2).all(|pair| pair[0] == pair[1]), "{what}");
                for games in played.chunks(per_mode) {
                    // At most one pair of games; in 2v2 of the longest suite, one for each teammate
                    let limit = if suite == EvalSuite::Mini { 4 } else { 2 };
                    assert!(imbalance(plans, games.iter().flatten()) <= limit, "{what}");
                }
            }
        }
    }

    #[test]
    fn opponents_do_not_all_show_the_same_plan_on_a_seed() {
        const PLANS: [Plan; 3] = [Plan {
            name: "p",
            summary: "",
        }; 3];
        let any = BotSpec::ExploiterFlanker;
        let opponents = [any.clone(), any.clone(), any];
        let cases = schedule(&opponents, AbMode::OneVsOne, EvalSuite::RoundFast(38));
        let plan_of = |case: &Case| case.plan_draw.pick(&PLANS, case.game.0, false, 0);
        for i in 0..16 {
            let mut plans = [0, 16, 32].map(|first| plan_of(&cases[first + i]));
            plans.sort_unstable();
            assert_eq!(plans, [0, 1, 2], "game {i}");
        }
        // Nor does a plan always get the same map.
        for plan in 0..PLANS.len() {
            let mut maps: Vec<_> = cases[..16]
                .iter()
                .filter(|c| plan_of(c) == plan)
                .map(|c| c.game.1.id())
                .collect();
            maps.sort_unstable();
            maps.dedup();
            assert!(maps.len() >= 2, "plan {plan} only plays on {maps:?}");
        }
    }

    fn game(factory: f32, attack: f32, infantry: u32) -> MatchReport {
        let trained = [2, infantry, 10, 0];
        let team_a = TeamMetrics {
            first_factory_sec: Some(factory),
            style: StyleMetrics {
                first_attack_sec: Some(attack),
                ..Default::default()
            },
            timeline: [300, 450]
                .map(|sec| TimelinePoint {
                    sec,
                    trained,
                    ..Default::default()
                })
                .to_vec(),
            ..Default::default()
        };
        MatchReport {
            team_a,
            ..MatchReport::default()
        }
    }

    fn games(factory: f32, attack: f32, infantry: u32) -> Vec<MatchReport> {
        (0..8)
            .map(|i| game(factory + i as f32, attack - i as f32, infantry))
            .collect()
    }

    #[test]
    fn small_or_single_changes_do_not_make_a_plan_different() {
        let base = games(130.0, 300.0, 5);
        let is_different =
            |other: Vec<MatchReport>| Difference::between(&base, &other).is_different();
        assert!(!is_different(base.clone()));
        assert!(!is_different(games(150.0, 330.0, 8)), "nobody would notice");
        assert!(
            !is_different(games(300.0, 300.0, 5)),
            "only the Factory is late"
        );
        assert!(is_different(games(300.0, 150.0, 5)));
        assert!(is_different(games(130.0, 150.0, 40)));
    }

    #[test]
    fn a_difference_must_exceed_the_noise() {
        let base = games(130.0, 300.0, 5);
        let erratic = |i: usize| {
            if i < 2 {
                game(480.0, 1.0, 5)
            } else {
                game(130.0, 300.0, 5)
            }
        };
        let other: Vec<_> = (0..8).map(erratic).collect();
        assert!(!Difference::between(&base, &other).is_different());
    }

    #[test]
    fn lookalikes_count_as_one_plan() {
        assert_eq!(count_different(4, |_, _| true), 4);
        assert_eq!(count_different(4, |_, _| false), 1);
        // 0 looks like 1, and 1 like 3
        let alike = [(1, 0), (3, 1)];
        assert_eq!(count_different(4, |a, b| !alike.contains(&(a, b))), 2);
    }

    #[test]
    fn a_plan_may_be_a_little_weaker_than_the_first() {
        let report = |scores: &[f32], different: usize| PlansReport {
            bot: "bot".into(),
            plans: scores
                .iter()
                .map(|&score| PlanResult {
                    name: "p".into(),
                    summary: String::new(),
                    games: 64,
                    score,
                    standard_error: 0.01,
                    timeouts: 0,
                    edge: score,
                    closest: None,
                    is_different: true,
                })
                .collect(),
            different,
            text: String::new(),
        };
        assert!(report(&[0.25, 0.16, 0.30], 3).problems().is_empty());
        assert_eq!(report(&[0.25, 0.10, 0.30], 3).problems().len(), 1);
        assert!(
            report(&[0.80, 0.31, 0.70], 3).problems().is_empty(),
            "good enough"
        );
        assert_eq!(report(&[0.80, 0.25, 0.70], 2).problems().len(), 2);
    }
}
