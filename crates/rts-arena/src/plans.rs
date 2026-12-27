//! How strong each plan of a bot is, and whether its plans really look different
//! (`rts-arena plans`).
//!
//! Every plan plays the same games. They are compared by what an opponent would notice, in four
//! [`ASPECTS`]. Two plans are different if at least [`MIN_ASPECTS`] of these differ by an amount
//! that a player could see. Small changes, such as swapping two early orders, do not add up.

use std::fmt::Write;

use rayon::prelude::*;
use rts_sim::types::UnitKind;
use rts_sim::vars::DefaultStats;

use crate::policy::BotSpec;
use crate::runner::{run_single_match, RunOptions, STYLE_SECS};
use crate::telemetry::{MatchReport, TeamMetrics};

pub const ASPECTS: [&str; 4] = ["buildings", "army", "first attack", "where"];
/// Aspects in which two plans must differ.
pub const MIN_ASPECTS: usize = 2;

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
    (whole > 0.0).then(|| (part / whole) as f32)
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

/// Plays all plans of `bot` against each opponent and reports on them.
pub fn run(bot: &BotSpec, opponents: &[BotSpec], opts: &RunOptions) -> Result<String, String> {
    let plans = bot.plans();
    if plans.is_empty() {
        return Err(format!("{} has no plans", bot.label()));
    }
    let specs = plans
        .iter()
        .map(|p| bot.clone().with_plan(p.name))
        .collect::<Result<Vec<_>, _>>()?;
    let matchups = opts.suite.matchups();
    let cases: Vec<_> = opponents
        .iter()
        .flat_map(|opponent| matchups.iter().map(move |&m| (opponent, m)))
        .collect();
    let mut games: Vec<Vec<MatchReport>> = specs
        .iter()
        .flat_map(|spec| cases.iter().map(move |&case| (spec, case)))
        .collect::<Vec<_>>()
        .into_par_iter()
        .with_max_len(1)
        .map(|(spec, (opponent, (seed, map, size, swapped)))| {
            run_single_match(spec, opponent, seed, map, size, swapped, opts)
        })
        .collect::<Vec<_>>()
        .chunks(cases.len().max(1))
        .map(<[MatchReport]>::to_vec)
        .collect();
    games.resize_with(plans.len(), Vec::new);

    let mut out = format!(
        "PLANS of {}: {} games each ({}, suite {})\n",
        bot.label(),
        cases.len(),
        opts.mode.label(),
        opts.suite.label()
    );
    for (plan, _) in plans.iter().zip(&games) {
        let _ = writeln!(out, "  {:<10} {}", plan.name, plan.summary);
    }
    write_strength(&mut out, bot, opponents, matchups.len(), &games);
    write_traits(&mut out, bot, &games);
    write_differences(&mut out, bot, &games);
    Ok(out)
}

fn write_strength(
    out: &mut String,
    bot: &BotSpec,
    opponents: &[BotSpec],
    per_opponent: usize,
    games: &[Vec<MatchReport>],
) {
    let _ = write!(
        out,
        "\nSTRENGTH (score in %)\n  {:<10} {:>13}",
        "plan", "all"
    );
    for o in opponents {
        let _ = write!(out, " {:>14}", o.label());
    }
    out.push('\n');
    for (plan, games) in bot.plans().iter().zip(games) {
        let scores: Vec<f32> = games.iter().map(|g| g.score_a * 100.0).collect();
        let (mean, error) = mean_of_pairs(&scores);
        let _ = write!(out, "  {:<10} {mean:>6.1} ± {error:<4.1}", plan.name);
        for scores in scores.chunks(per_opponent.max(1)) {
            let _ = write!(out, " {:>14.1}", mean_of_pairs(scores).0);
        }
        out.push('\n');
    }
}

fn write_traits(out: &mut String, bot: &BotSpec, games: &[Vec<MatchReport>]) {
    let _ = write!(
        out,
        "\nWHAT AN OPPONENT SEES (first {} minutes)\n  {:<21}",
        STYLE_SECS / 60,
        ""
    );
    for plan in bot.plans() {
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

fn write_differences(out: &mut String, bot: &BotSpec, games: &[Vec<MatchReport>]) {
    let plans = bot.plans();
    let table: Vec<Vec<Difference>> = games
        .iter()
        .map(|a| games.iter().map(|b| Difference::between(a, b)).collect())
        .collect();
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
        let closest = (0..plans.len()).filter(|&b| b != a).min_by(|&x, &y| {
            let key = |b: usize| (table[a][b].noticed().min(MIN_ASPECTS), table[a][b].total());
            key(x).partial_cmp(&key(y)).expect("finite")
        });
        let Some(b) = closest else { continue };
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
    let different = count_different(plans.len(), |a, b| table[a][b].is_different());
    let _ = writeln!(out, "\n{different} different plan(s) of {}", plans.len());
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::telemetry::{StyleMetrics, TimelinePoint};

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
}
