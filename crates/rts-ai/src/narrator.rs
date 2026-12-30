//! Shared tools for bots that narrate their strategy, on top of the limits in [`crate::thoughts`].
//!
//! Each bot owns its persona and its triggers (`<bot>/thoughts.rs`). This module holds what they
//! share: [`ThoughtStream`] paces and words the lines, and [`FieldWatch`] turns observations into
//! edge-triggered [`FieldEvent`]s. Neither issues commands or uses randomness, so thoughts never
//! change how a bot plays.

use std::collections::{BTreeMap, VecDeque};

use rts_sim::types::{BuildingKind, PlayerCommand, UnitKind, SIM_TICK_HZ};
use serde::{Deserialize, Serialize};
use crate::observe::{BotObservation, ObservedUnit};
use crate::thoughts::Thought;

/// A musing is due once a bot has been silent this long.
pub const MUSING_INTERVAL_TICKS: u32 = 45 * SIM_TICK_HZ;
/// Smallest gap between two thoughts from one bot; closer strategy shifts wait their turn.
pub const MIN_GAP_TICKS: u32 = 5 * SIM_TICK_HZ;
/// A strategy shift with the same tag is not repeated within this window (flapping decisions).
pub const REPEAT_SHIFT_TICKS: u32 = 30 * SIM_TICK_HZ;
/// A shift that waited longer than this is old news and is dropped.
const STALE_TICKS: u32 = 12 * SIM_TICK_HZ;

/// Something worth saying, before pacing and wording are applied.
#[derive(Debug, Clone)]
pub struct Draft {
    pub tag: &'static str,
    pub why: String,
}

impl Draft {
    pub fn new(tag: &'static str, why: impl Into<String>) -> Self {
        Self {
            tag,
            why: why.into(),
        }
    }
}

/// A persona: the lines a bot can say for each tag. Lines may use the [`FieldReport::fill`] fields.
pub type Script = &'static [(&'static str, &'static [&'static str])];

fn empty_script() -> Script {
    &[]
}

/// Paces a bot's thoughts and words them from its [`Script`].
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ThoughtStream {
    #[serde(skip, default = "empty_script")]
    script: Script,
    player_id: u8,
    /// Varies the first line of each tag by player and map; fixed at the first thought.
    salt: Option<usize>,
    /// Said, but not taken yet.
    said: Option<Thought>,
    /// Shifts that wait their turn, with the tick of the decision.
    waiting: VecDeque<(u32, Thought)>,
    last_tick: u32,
    /// Per tag: when it was last used, and how often.
    used: BTreeMap<String, (u32, usize)>,
}

impl ThoughtStream {
    pub fn new(script: Script, player_id: u8) -> Self {
        Self {
            script,
            player_id,
            salt: None,
            said: None,
            waiting: VecDeque::new(),
            last_tick: 0,
            used: BTreeMap::new(),
        }
    }

    /// Re-attaches the static script slice after deserializing saved state.
    pub fn attach_script(&mut self, script: Script) {
        self.script = script;
    }

    /// Records this decision's strategy shifts, then a musing if the bot has been quiet.
    ///
    /// `musings` is only called when one is due. The least recently used tag wins, and the caller's
    /// order breaks ties, so list the most telling first.
    pub fn update(
        &mut self,
        report: &FieldReport,
        shifts: Vec<Draft>,
        musings: impl FnOnce() -> Vec<Draft>,
    ) {
        let tick = report.tick;
        for draft in shifts {
            let recent = self
                .used
                .get(draft.tag)
                .is_some_and(|&(t, _)| tick.saturating_sub(t) < REPEAT_SHIFT_TICKS);
            if !recent {
                let thought = self.word(report, true, draft);
                self.waiting.push_back((tick, thought));
            }
        }
        self.waiting
            .retain(|&(decided, _)| tick.saturating_sub(decided) <= STALE_TICKS);

        let quiet = tick.saturating_sub(self.last_tick);
        if quiet >= MIN_GAP_TICKS || self.last_tick == 0 {
            if let Some((_, thought)) = self.waiting.pop_front() {
                self.say(tick, thought);
                return;
            }
        }
        if quiet >= MUSING_INTERVAL_TICKS {
            let last_used = |d: &Draft| self.used.get(d.tag).map_or(0, |&(t, _)| t);
            if let Some(draft) = musings().into_iter().min_by_key(last_used) {
                let thought = self.word(report, false, draft);
                self.say(tick, thought);
            }
        }
    }

    /// The latest thought, unless it was taken already.
    pub fn take(&mut self) -> Option<Thought> {
        self.said.take()
    }

    fn say(&mut self, tick: u32, thought: Thought) {
        self.last_tick = tick.max(1);
        self.said = Some(thought);
    }

    fn word(&mut self, report: &FieldReport, is_shift: bool, draft: Draft) -> Thought {
        let salt = *self
            .salt
            .get_or_insert(usize::from(self.player_id) + report.map_salt);
        let uses = self.used.entry(draft.tag.to_string()).or_default();
        let lines = self.script.iter().find(|(tag, _)| *tag == draft.tag).map_or(&[][..], |s| s.1);
        debug_assert!(!lines.is_empty(), "no lines for tag '{}'", draft.tag);
        let line = lines
            .get((salt + uses.1) % lines.len().max(1))
            .copied()
            .unwrap_or_default();
        *uses = (report.tick, uses.1 + 1);
        Thought {
            is_shift,
            tag: draft.tag.to_string(),
            why: draft.why,
            text: report.fill(line),
        }
    }
}

fn plural(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

/// Headcount of a group of units.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Forces {
    pub engineers: usize,
    pub infantry: usize,
    pub tanks: usize,
    pub helis: usize,
}

impl Forces {
    pub fn count<'u>(units: impl IntoIterator<Item = &'u ObservedUnit>) -> Self {
        let mut f = Self::default();
        for u in units {
            match u.kind {
                UnitKind::Engineer => f.engineers += 1,
                UnitKind::Infantry => f.infantry += 1,
                UnitKind::Tank => f.tanks += 1,
                UnitKind::Helicopter => f.helis += 1,
            }
        }
        f
    }

    pub fn combat(&self) -> usize {
        self.infantry + self.tanks + self.helis
    }

    /// Enough to be an attack. A lone rifleman is a scout.
    pub fn is_raid(&self) -> bool {
        self.infantry >= 3 || self.tanks + self.helis > 0
    }
}

impl std::fmt::Display for Forces {
    /// Compact log form, e.g. `9I/4T/0H`.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}I/{}T/{}H", self.infantry, self.tanks, self.helis)
    }
}

/// What the bot can see of its own position right now.
#[derive(Debug, Clone, Default)]
pub struct FieldReport {
    pub tick: u32,
    pub credits: f32,
    pub supply: usize,
    pub supply_cap: usize,
    pub mine: Forces,
    pub barracks: usize,
    pub factories: usize,
    pub helipads: usize,
    /// Oil Derricks held by our team and by enemies (as far as we know).
    pub derricks: usize,
    pub enemy_derricks: usize,
    /// Enemies currently in view, and those of them near our production buildings.
    pub enemy_seen: Forces,
    pub enemy_at_base: Forces,
    pub has_ally: bool,
    /// Whether any enemy combat unit has been seen this match.
    pub met_enemy: bool,
    /// Combat units lost since the match began.
    pub units_lost: usize,
    map_salt: usize,
}

impl FieldReport {
    /// Substitutes the fields a persona line may use.
    ///
    /// `{tanks}`, `{infantry}`, `{helis}`, `{army}`, `{derricks}`, `{lost}` and `{foes}` include
    /// their noun ("1 tank"). `{credits}` is a bare number.
    pub fn fill(&self, line: &str) -> String {
        if !line.contains('{') {
            return line.to_string();
        }
        line.replace("{tanks}", &plural(self.mine.tanks, "tank", "tanks"))
            .replace("{infantry}", &format!("{} infantry", self.mine.infantry))
            .replace(
                "{helis}",
                &plural(self.mine.helis, "helicopter", "helicopters"),
            )
            .replace("{army}", &plural(self.mine.combat(), "unit", "units"))
            .replace("{derricks}", &plural(self.derricks, "derrick", "derricks"))
            .replace("{lost}", &plural(self.units_lost, "unit", "units"))
            .replace(
                "{foes}",
                &plural(self.enemy_at_base.combat(), "hostile", "hostiles"),
            )
            .replace("{credits}", &format!("{:.0}", self.credits))
    }

    /// One-line summary of our position for `why`.
    pub fn summary(&self) -> String {
        format!(
            "army {}, {:.0} cr, supply {}/{}, derricks {}v{}",
            self.mine,
            self.credits,
            self.supply,
            self.supply_cap,
            self.derricks,
            self.enemy_derricks
        )
    }

    pub fn has_tech(&self) -> bool {
        self.factories + self.helipads > 0
    }

    /// General musing topics that fit our position, most pressing first. Bots add their own.
    pub fn moods(&self, attacking: bool) -> Vec<Draft> {
        let settled = self.tick > 120 * SIM_TICK_HZ;
        let early = self.tick < 50 * SIM_TICK_HZ;
        let teching = !self.has_tech() && !early;
        let topics = [
            ("besieged", self.enemy_at_base.is_raid()),
            ("early", early),
            ("marching", attacking),
            ("supply_capped", self.supply * 10 >= self.supply_cap * 9),
            ("rich", self.credits >= 1500.0 && self.has_tech()),
            ("broke", self.credits < 80.0 && settled && !attacking),
            (
                "oil_rich",
                self.derricks >= 2 && self.derricks > self.enemy_derricks,
            ),
            ("oil_poor", settled && self.derricks == 0),
            ("skirmish", self.enemy_seen.combat() > 0 && !attacking),
            ("saving", teching && self.credits >= 500.0),
            ("unseen_enemy", !self.met_enemy && !early),
            ("teching", teching),
            ("massing", self.has_tech() && !attacking),
            ("bloodied", self.units_lost >= 15),
            ("long_game", self.tick > 12 * 60 * SIM_TICK_HZ),
        ];
        topics
            .into_iter()
            .filter(|&(_, fits)| fits)
            .map(|(tag, _)| Draft::new(tag, self.summary()))
            .collect()
    }
}

/// A change in the bot's position that every persona is likely to remark on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FieldEvent {
    FactoryUp,
    HelipadUp,
    DerrickGained,
    DerrickLost,
    BuildingLost(BuildingKind),
    BaseRaided,
    BaseSecured,
    ArmorSighted,
    AirSighted,
    ArtilleryCalled,
    SmokeCalled,
}

impl FieldEvent {
    pub const fn tag(self) -> &'static str {
        match self {
            Self::FactoryUp => "factory_up",
            Self::HelipadUp => "helipad_up",
            Self::DerrickGained => "derrick_gained",
            Self::DerrickLost => "derrick_lost",
            Self::BuildingLost(_) => "building_lost",
            Self::BaseRaided => "base_raided",
            Self::BaseSecured => "base_secured",
            Self::ArmorSighted => "armor_sighted",
            Self::AirSighted => "air_sighted",
            Self::ArtilleryCalled => "artillery",
            Self::SmokeCalled => "smoke",
        }
    }

    pub fn draft(self, r: &FieldReport) -> Draft {
        let why = match self {
            Self::FactoryUp => format!("factories {}, {}", r.factories, r.summary()),
            Self::HelipadUp => format!("helipads {}, {}", r.helipads, r.summary()),
            Self::DerrickGained | Self::DerrickLost => {
                format!("derricks {}v{}", r.derricks, r.enemy_derricks)
            }
            Self::BuildingLost(kind) => format!("lost {kind:?}, {}", r.summary()),
            Self::BaseRaided => format!("enemy {} at base, own {}", r.enemy_at_base, r.mine),
            Self::BaseSecured => format!("base clear, own {}", r.mine),
            Self::ArmorSighted | Self::AirSighted => format!("enemy in view {}", r.enemy_seen),
            Self::ArtilleryCalled | Self::SmokeCalled => format!("{:.0} cr banked", r.credits),
        };
        Draft::new(self.tag(), why)
    }
}

/// Enemy combat units this close to a production building count as being at our base.
const BASE_RADIUS: f32 = 38.0;
/// The base must stay clear this long before the raid counts as over.
const CLEAR_TICKS: u32 = 6 * SIM_TICK_HZ;

/// Watches consecutive observations for [`FieldEvent`]s.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct FieldWatch {
    seen_first: bool,
    /// Own production buildings: id -> (kind, complete).
    buildings: BTreeMap<u32, (BuildingKind, bool)>,
    combat_ids: Vec<u32>,
    derricks: usize,
    units_lost: usize,
    raided: bool,
    last_intruder_tick: u32,
    met_enemy: bool,
    armor_seen: bool,
    air_seen: bool,
}

impl FieldWatch {
    /// Compares this observation with the last one. `issued` is what the bot just ordered.
    pub fn update(
        &mut self,
        obs: &BotObservation<'_>,
        issued: &[PlayerCommand],
    ) -> (FieldReport, Vec<FieldEvent>) {
        let mut events = Vec::new();

        let current: BTreeMap<u32, (BuildingKind, bool)> = obs
            .my_buildings
            .iter()
            .filter(|b| b.kind.is_production())
            .map(|b| (b.id, (b.kind, b.is_complete())))
            .collect();
        for (id, &(kind, complete)) in &current {
            let was_complete = self.buildings.get(id).is_some_and(|b| b.1);
            if complete && !was_complete && self.seen_first {
                match kind {
                    BuildingKind::Factory => events.push(FieldEvent::FactoryUp),
                    BuildingKind::Helipad => events.push(FieldEvent::HelipadUp),
                    _ => {}
                }
            }
        }
        for (id, &(kind, complete)) in &self.buildings {
            if complete && !current.contains_key(id) {
                events.push(FieldEvent::BuildingLost(kind));
            }
        }
        self.buildings = current;

        let mut combat_ids: Vec<u32> = obs
            .my_units
            .iter()
            .filter(|u| u.kind != UnitKind::Engineer)
            .map(|u| u.id)
            .collect();
        combat_ids.sort_unstable();
        self.units_lost += self
            .combat_ids
            .iter()
            .filter(|id| combat_ids.binary_search(id).is_err())
            .count();
        self.combat_ids = combat_ids;

        let derricks = obs
            .oil_derricks
            .iter()
            .filter(|d| d.team == obs.team_id)
            .count();
        let enemy_derricks = obs
            .oil_derricks
            .iter()
            .filter(|d| d.team != obs.team_id && d.team < obs.team_count)
            .count();
        if derricks > self.derricks {
            events.push(FieldEvent::DerrickGained);
        } else if derricks < self.derricks {
            events.push(FieldEvent::DerrickLost);
        }
        self.derricks = derricks;

        let enemy_seen = Forces::count(&obs.enemy_units);
        let enemy_at_base = Forces::count(obs.enemy_units.iter().filter(|e| {
            obs.my_buildings.iter().any(|b| {
                b.kind.is_production()
                    && (b.x - e.x).powi(2) + (b.z - e.z).powi(2) < BASE_RADIUS * BASE_RADIUS
            })
        }));
        if enemy_at_base.combat() > 0 {
            self.last_intruder_tick = obs.tick;
        }
        self.met_enemy |= enemy_seen.combat() > 0;
        if enemy_at_base.is_raid() && !self.raided {
            self.raided = true;
            events.push(FieldEvent::BaseRaided);
        } else if self.raided && obs.tick.saturating_sub(self.last_intruder_tick) > CLEAR_TICKS {
            self.raided = false;
            events.push(FieldEvent::BaseSecured);
        }

        if enemy_seen.tanks > 0 && !self.armor_seen {
            self.armor_seen = true;
            events.push(FieldEvent::ArmorSighted);
        }
        if enemy_seen.helis > 0 && !self.air_seen {
            self.air_seen = true;
            events.push(FieldEvent::AirSighted);
        }
        for cmd in issued {
            match cmd {
                PlayerCommand::ArtilleryCall { .. } => events.push(FieldEvent::ArtilleryCalled),
                PlayerCommand::SmokeCall { .. } => events.push(FieldEvent::SmokeCalled),
                _ => {}
            }
        }
        self.seen_first = true;

        let complete = |kind: BuildingKind| {
            self.buildings
                .values()
                .filter(|&&(k, done)| k == kind && done)
                .count()
        };
        let report = FieldReport {
            tick: obs.tick,
            credits: obs.economy.credits,
            supply: obs.effective_supply_used(),
            supply_cap: usize::from(obs.economy.unit_cap),
            mine: Forces::count(&obs.my_units),
            barracks: complete(BuildingKind::Barracks),
            factories: complete(BuildingKind::Factory),
            helipads: complete(BuildingKind::Helipad),
            derricks,
            enemy_derricks,
            enemy_seen,
            enemy_at_base,
            has_ally: !obs.ally_units.is_empty() || !obs.ally_buildings.is_empty(),
            met_enemy: self.met_enemy,
            units_lost: self.units_lost,
            map_salt: obs
                .my_buildings
                .first()
                .map_or(0, |b| (b.x.abs() + b.z.abs()) as usize),
        };
        (report, events)
    }
}

/// Reason behind a bot's latest decision to attack or fall back.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum WaveReason {
    #[default]
    None,
    WaveReady,
    PressingBelowTarget,
    OutgunnedAtFront,
    WaveDepleted,
    BaseCannotHoldAlone,
    JoiningAllyPush,
    TheirWaveIsSpent,
    NearSupplyCap,
    LosingTooMany,
    BazookasToTheirNest,
    TimeToEndIt,
}

impl WaveReason {
    pub const ALL: &'static [WaveReason] = &[
        WaveReason::None,
        WaveReason::WaveReady,
        WaveReason::PressingBelowTarget,
        WaveReason::OutgunnedAtFront,
        WaveReason::WaveDepleted,
        WaveReason::BaseCannotHoldAlone,
        WaveReason::JoiningAllyPush,
        WaveReason::TheirWaveIsSpent,
        WaveReason::NearSupplyCap,
        WaveReason::LosingTooMany,
        WaveReason::BazookasToTheirNest,
        WaveReason::TimeToEndIt,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            WaveReason::None => "",
            WaveReason::WaveReady => "wave ready",
            WaveReason::PressingBelowTarget => "pressing below target",
            WaveReason::OutgunnedAtFront => "outgunned at the front",
            WaveReason::WaveDepleted => "wave depleted",
            WaveReason::BaseCannotHoldAlone => "base cannot hold alone",
            WaveReason::JoiningAllyPush => "joining ally push",
            WaveReason::TheirWaveIsSpent => "their wave is spent",
            WaveReason::NearSupplyCap => "near supply cap",
            WaveReason::LosingTooMany => "losing too many",
            WaveReason::BazookasToTheirNest => "bazookas to their nest",
            WaveReason::TimeToEndIt => "time to end it",
        }
    }
}

impl std::fmt::Display for WaveReason {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

/// The numbers behind a bot's latest decision to attack or fall back.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct WaveCall {
    pub reason: WaveReason,
    /// Our strength on the bot's own scale.
    pub ours: f32,
    /// The strength it was weighed against, if the decision compared any.
    pub against: Option<f32>,
}

impl std::fmt::Display for WaveCall {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: power {:.1}", self.reason, self.ours)?;
        match self.against {
            Some(against) => write!(f, " vs {against:.1}"),
            None => Ok(()),
        }
    }
}

/// A change in whether the bot is on the attack.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WaveChange {
    /// A new attack set out with this force.
    Launched(Forces),
    /// The attack is over. `retreat` is false when there was simply nobody left.
    Ended { retreat: bool },
}

/// Tracks a bot's set of committed attackers from one decision to the next.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct WaveWatch {
    active: bool,
}

/// Fewer committed units than this is a straggler, not an attack.
const MIN_WAVE: usize = 3;

impl WaveWatch {
    /// `committed` tells whether a unit is part of the attack; `regrouping` whether the bot is
    /// currently holding back after calling one off.
    pub fn update(
        &mut self,
        obs: &BotObservation<'_>,
        committed: impl Fn(u32) -> bool,
        regrouping: bool,
    ) -> Option<WaveChange> {
        let force = Forces::count(obs.my_units.iter().filter(|u| committed(u.id)));
        if !self.active && force.combat() >= MIN_WAVE {
            self.active = true;
            return Some(WaveChange::Launched(force));
        }
        if self.active && force.combat() == 0 {
            self.active = false;
            return Some(WaveChange::Ended {
                retreat: regrouping,
            });
        }
        None
    }

    pub fn is_active(&self) -> bool {
        self.active
    }
}

impl WaveChange {
    pub fn draft(self, call: WaveCall, report: &FieldReport) -> Draft {
        match self {
            Self::Launched(force) => Draft::new("attack", format!("{call}, sent {force}")),
            Self::Ended { retreat: true } => {
                Draft::new("retreat", format!("{call}, own {}", report.mine))
            }
            Self::Ended { retreat: false } => Draft::new(
                "wave_spent",
                format!("no attackers left, own {}", report.mine),
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCRIPT: Script = &[
        ("attack", &["go {tanks}", "go again"]),
        ("retreat", &["back"]),
        ("calm", &["quiet", "still quiet"]),
        ("other", &["hm"]),
    ];

    fn at(tick: u32) -> FieldReport {
        FieldReport {
            tick,
            mine: Forces {
                tanks: 1,
                ..Forces::default()
            },
            ..FieldReport::default()
        }
    }

    #[test]
    fn close_shifts_are_spaced_out_and_none_is_lost() {
        let mut s = ThoughtStream::new(SCRIPT, 0);
        let shifts = vec![Draft::new("attack", "a"), Draft::new("retreat", "b")];
        s.update(&at(100), shifts, Vec::new);
        assert_eq!(s.take().unwrap().text, "go 1 tank");
        s.update(&at(100 + MIN_GAP_TICKS - 1), Vec::new(), Vec::new);
        assert_eq!(s.take(), None);
        s.update(&at(100 + MIN_GAP_TICKS), Vec::new(), Vec::new);
        assert_eq!(s.take().unwrap().tag, "retreat");
    }

    #[test]
    fn a_flapping_decision_is_reported_once() {
        let mut s = ThoughtStream::new(SCRIPT, 0);
        let mut said = 0;
        for tick in (100..100 + REPEAT_SHIFT_TICKS).step_by(20) {
            s.update(&at(tick), vec![Draft::new("attack", "")], Vec::new);
            said += usize::from(s.take().is_some());
        }
        assert_eq!(said, 1);
        s.update(
            &at(100 + REPEAT_SHIFT_TICKS),
            vec![Draft::new("attack", "")],
            Vec::new,
        );
        assert_eq!(s.take().unwrap().text, "go again");
    }

    #[test]
    fn musings_wait_for_silence_and_rotate_topics() {
        let mut s = ThoughtStream::new(SCRIPT, 0);
        let mut said = Vec::new();
        for tick in (0..MUSING_INTERVAL_TICKS * 4 + 1).step_by(5) {
            s.update(&at(tick), Vec::new(), || {
                vec![Draft::new("calm", ""), Draft::new("other", "")]
            });
            said.extend(s.take().map(|t| t.tag));
        }
        assert_eq!(said, ["calm", "other", "calm", "other"]);
    }

    #[test]
    fn wave_call_all_known_reasons_roundtrip() {
        for &reason in WaveReason::ALL {
            let wc = WaveCall {
                reason,
                ours: 12.5,
                against: Some(9.25),
            };
            let json = serde_json::to_string(&wc).expect("serialize WaveCall");
            let back: WaveCall = serde_json::from_str(&json).expect("deserialize WaveCall");
            assert_eq!(back, wc, "reason {reason:?} did not round-trip");
            assert_eq!(back.reason.to_string(), reason.as_str());
        }
    }
}
