//! Clean interface between Generals (grand strategy, production, force allocation,
//! support adjudication) and Lieutenants (tactical squad execution & micro).

use rts_sim::types::{BuildingKind, UnitKind};
use rts_sim::PlayerCommand;

use crate::competitors::carbon_med::intel::BattlefieldIntel;
use crate::observe::BotObservation;
use crate::BotDifficulty;

/// Unique opaque handle identifying a spawned Lieutenant instance.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, serde::Deserialize)]
pub struct LieutenantId(pub u32);

/// Origin of a queued [`OrderIntent`], used to route execution feedback.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum OrderSource {
    General,
    Lieutenant(LieutenantId),
}

/// Fine-grained priority tiers adjudicated by [`crate::competitors::carbon_med::arbiter::OrderArbiter`].
/// Lower discriminant executes first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum OrderPriority {
    /// Immediate unit survival (empty/critical heli retreat, tank reverse-save, collapse evacuate, anti-crush fortify).
    EmergencySurvival = 0,
    /// Core macro buildings & urgent production queues that prevent idle downtime.
    MacroCritical = 1,
    /// High-leverage lethal shots, rocket volleys, approved Artillery/Smoke strikes.
    LethalTactical = 2,
    /// Standard production queues & follow-up construction.
    MacroStandard = 3,
    /// Tank concave facing, garrisoning, hold-fire ambush toggling, stealth spotter snap.
    CombatPositioning = 4,
    /// Oil derrick capture, scrap reclaim, field repair, base repair.
    LogisticsAndDerricks = 5,
    /// Group maneuvers, flanking routes, sector sweeps.
    Maneuver = 6,
    /// Rally points, auto-mode setup, team map pings.
    Housekeeping = 7,
}

/// A single prioritized command proposal submitted to the central 80-APM arbiter.
#[derive(Debug, Clone)]
pub struct OrderIntent {
    pub source: OrderSource,
    pub priority: OrderPriority,
    pub cmd: PlayerCommand,
    /// Optional short diagnostic tag for deduplication/logging.
    pub tag: &'static str,
}

impl OrderIntent {
    #[inline]
    pub fn from_general(priority: OrderPriority, cmd: PlayerCommand, tag: &'static str) -> Self {
        Self {
            source: OrderSource::General,
            priority,
            cmd,
            tag,
        }
    }

    #[inline]
    pub fn from_lt(
        id: LieutenantId,
        priority: OrderPriority,
        cmd: PlayerCommand,
        tag: &'static str,
    ) -> Self {
        Self {
            source: OrderSource::Lieutenant(id),
            priority,
            cmd,
            tag,
        }
    }
}

/// A construction task issued by the General to a logistics/pioneer Lieutenant.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct BuildMandate {
    pub kind: BuildingKind,
    pub x: f32,
    pub z: f32,
    /// Desired number of Engineers assisting once started (1..=3).
    pub desired_builders: u8,
    /// If true, move an Engineer into position before full credits are available.
    pub pre_stage: bool,
    pub urgent: bool,
}

/// Tactical stance controlling risk tolerance and engagement behavior.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub enum Posture {
    /// Maximize stealth and vision; suppress auto-fire unless high-value kill or damaged.
    StealthHold,
    /// Trade from standoff range, reverse/retreat when outgunned, preserve HP.
    HarassAndKite,
    /// Hold ground/cover firmly, fortify against armor, take favorable exchanges.
    #[default]
    MethodicalHold,
    /// Commit decisively in concert with sibling Lieutenants.
    SynchronizedCommit,
    /// Siege enemy production aggressively; prioritize killing structures & repair crews.
    AllOutSiege,
    /// Disengage immediately toward base or repair/reload anchor.
    RetreatAndPreserve,
}

/// Mission objective assigned by a General to a Lieutenant.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Objective {
    /// Secure and hold a geographic sector (used by infantry, spotters, raiders).
    SectorControl { anchor: (f32, f32), radius: f32 },
    /// Push toward and destroy enemies/structures near `pos`.
    AssaultTarget {
        pos: (f32, f32),
        focus_buildings: bool,
    },
    /// Sweep wide around an axis to strike flanks, engineers, or exposed derricks.
    FlankArc {
        target: (f32, f32),
        /// Positive = left/CCW of own->enemy axis, negative = right/CW.
        side: f32,
        standoff: f32,
    },
    /// Establish a forward stealth spotter screen ahead of an anchor facing `facing`.
    ScreenLine {
        center: (f32, f32),
        facing: f32,
        depth_ahead: f32,
        width: f32,
    },
    /// Execute base construction, derrick capture, scrap reclaim, and repairs.
    Logistics {
        build_tasks: Vec<BuildMandate>,
        max_derrick_risk: f32,
        salvage_zone: Option<(f32, f32, f32)>,
        /// Target derrick coordinates prioritized by the General (optional).
        priority_derricks: Vec<u32>,
    },
    /// Pick up infantry/engineers near `pickup_near` and drop behind enemy lines or at a derrick.
    AirliftRaid {
        pickup_near: (f32, f32),
        drop_zone: (f32, f32),
        target_derrick_id: Option<u32>,
    },
    /// Protect home or ally base structures and home derricks.
    DefendBase { anchor: (f32, f32), radius: f32 },
    /// Sweep unexplored fog sectors to reveal oil derricks and enemy buildings.
    ScoutFog {
        origin: (f32, f32),
        dir_rad: f32,
        half_arc_rad: f32,
    },
}

/// Complete directive handed from a General to a Lieutenant.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct Directive {
    pub objective: Objective,
    pub posture: Posture,
    /// Optional synchronized push deadline/gate: if `Some(tick)` and `obs.tick < tick`,
    /// hold at staging unless attacked; commit together once `obs.tick >= tick`.
    pub sync_commit_tick: Option<u32>,
}

impl Default for Directive {
    fn default() -> Self {
        Self {
            objective: Objective::DefendBase {
                anchor: (0.0, 0.0),
                radius: 36.0,
            },
            posture: Posture::MethodicalHold,
            sync_commit_tick: None,
        }
    }
}

/// Support request sent from a Lieutenant up the chain of command to the General.
#[derive(Debug, Clone, PartialEq)]
pub enum SupportRequest {
    Artillery {
        requester: LieutenantId,
        x: f32,
        z: f32,
        urgency: f32,
        estimated_damage_value: f32,
        reason: &'static str,
    },
    Smoke {
        requester: LieutenantId,
        x: f32,
        z: f32,
        urgency: f32,
        reason: &'static str,
    },
    Reinforcements {
        requester: LieutenantId,
        kind: UnitKind,
        count: usize,
        urgency: f32,
    },
}

impl SupportRequest {
    pub fn requester(&self) -> LieutenantId {
        match self {
            Self::Artillery { requester, .. }
            | Self::Smoke { requester, .. }
            | Self::Reinforcements { requester, .. } => *requester,
        }
    }
}

/// General's explicit adjudication verdict on a Lieutenant's [`SupportRequest`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SupportDecision {
    Approved,
    /// Declined specifically because credits are earmarked for higher-priority macro/production.
    DeclinedCreditsReserved { needed_for: &'static str },
    DeclinedCooldownOrInvalid,
    DeclinedLowValue,
}

/// Feedback delivered to a Lieutenant on the following tick summarizing execution & support outcomes.
#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct OrderFeedback {
    pub executed_cmds: usize,
    pub deferred_apm_cmds: usize,
    #[serde(skip)]
    pub support_outcomes: Vec<(SupportRequest, SupportDecision)>,
}

/// High-level mission status reported upward by each Lieutenant.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub enum MissionStatus {
    #[default]
    Idle,
    MovingToPosition,
    Holding,
    Engaged,
    Retreating,
    Completed,
    Blocked,
}

fn empty_role() -> &'static str {
    ""
}

/// Summary report emitted by a Lieutenant to its General every tick.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct LieutenantReport {
    pub id: LieutenantId,
    #[serde(skip, default = "empty_role")]
    pub role: &'static str,
    pub assigned_count: usize,
    pub combat_ready_value: f32,
    pub centroid: Option<(f32, f32)>,
    pub status: MissionStatus,
    pub local_enemy_value: f32,
    pub needs_reinforcements: Option<(UnitKind, usize)>,
}

/// Read-only context passed to [`Lieutenant::step`].
pub struct LieutenantContext<'a> {
    pub id: LieutenantId,
    pub player_id: u8,
    pub team_id: u8,
    pub obs: &'a BotObservation<'a>,
    pub intel: &'a BattlefieldIntel,
    pub directive: &'a Directive,
    pub assigned_units: &'a [u32],
    pub feedback: &'a OrderFeedback,
    pub remaining_credits: f32,
    pub params: &'a crate::competitors::carbon_med::genes::Params,
}

/// Output returned by [`Lieutenant::step`].
#[derive(Debug, Clone)]
pub struct LieutenantOutput {
    pub intents: Vec<OrderIntent>,
    pub support_requests: Vec<SupportRequest>,
    pub report: LieutenantReport,
}

/// Trait implemented by every tactical Lieutenant module.
pub trait Lieutenant: Send {
    fn role_name(&self) -> &'static str;
    fn preferred_unit_kinds(&self) -> &'static [UnitKind];
    fn on_units_assigned(&mut self, _unit_ids: &[u32], _tick: u32) {}
    fn on_units_removed(&mut self, _unit_ids: &[u32], _tick: u32) {}
    fn step(&mut self, ctx: &LieutenantContext<'_>) -> LieutenantOutput;
    fn to_state(&self) -> crate::competitors::carbon_med::lieutenants::LieutenantState;
}

/// Context provided to [`General::update_strategy`] each decision tick.
pub struct GeneralContext<'a> {
    pub player_id: u8,
    pub team_id: u8,
    pub difficulty: BotDifficulty,
    pub obs: &'a BotObservation<'a>,
    pub intel: &'a BattlefieldIntel,
    pub roster: &'a mut crate::competitors::carbon_med::roster::LieutenantRoster,
    pub macro_intents: &'a mut Vec<OrderIntent>,
    pub params: &'a crate::competitors::carbon_med::genes::Params,
    /// Credits currently reserved by the General for upcoming buildings / queue cycles.
    pub reserved_credits: &'a mut f32,
    pub reserve_reason: &'a mut &'static str,
    /// Optional strategic phase thought emitted when plan shifts.
    pub phase_note: &'a mut Option<(&'static str, String)>,
}

/// Context provided to [`General::adjudicate_support_requests`] each tick.
pub struct SupportAdjudicationContext<'a> {
    pub player_id: u8,
    pub team_id: u8,
    pub obs: &'a BotObservation<'a>,
    pub intel: &'a BattlefieldIntel,
    pub available_credits: f32,
    pub reserved_credits: f32,
    pub reserve_reason: &'static str,
    pub params: &'a crate::competitors::carbon_med::genes::Params,
    pub approved_intents: &'a mut Vec<OrderIntent>,
}

/// Trait implemented by every strategic General (typically 1 per simulation Plan).
pub trait General: Send {
    fn name(&self) -> &'static str;
    fn plan_name(&self) -> &'static str;
    fn update_strategy(&mut self, ctx: &mut GeneralContext<'_>);
    fn adjudicate_support_requests(
        &mut self,
        ctx: &mut SupportAdjudicationContext<'_>,
        requests: &[SupportRequest],
    ) -> Vec<(SupportRequest, SupportDecision)>;
    fn to_state(&self) -> crate::competitors::carbon_med::generals::GeneralState;
}
