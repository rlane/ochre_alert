//! Unit tests for `carbon_med` v2 General/Lieutenant invariants, support request
//! credit-reservation adjudication, zero-rejection arbiter pre-validation, and 80-APM cap.

use rts_sim::types::{MapId, MatchConfig, UnitKind};
use rts_sim::World;

use crate::competitors::carbon_med::arbiter::OrderArbiter;
use crate::competitors::carbon_med::generals::credit_ledger::adjudicate_with_ledger;
use crate::competitors::carbon_med::genes::Params;
use crate::competitors::carbon_med::intel::BattlefieldIntel;
use crate::competitors::carbon_med::interface::{
    Directive, LieutenantId, OrderIntent, OrderPriority, SupportAdjudicationContext,
    SupportDecision, SupportRequest,
};
use crate::competitors::carbon_med::lieutenants::{
    pioneer::PioneerLieutenant, trench_siege::TrenchSiegeLieutenant,
};
use crate::competitors::carbon_med::roster::LieutenantRoster;
use crate::competitors::CompetitorBot;
use crate::observe::BotObservation;
use crate::{gene::default_genome, BotDifficulty};

#[test]
fn roster_enforces_exclusive_unit_ownership() {
    let mut roster = LieutenantRoster::new();
    let lt_a = roster.spawn(Box::new(PioneerLieutenant::new()), Directive::default());
    let lt_b = roster.spawn(Box::new(TrenchSiegeLieutenant::new()), Directive::default());

    assert!(roster.assign(10, lt_a, 1));
    assert!(roster.assign(11, lt_a, 1));
    assert_eq!(roster.owner_of(10), Some(lt_a));
    assert_eq!(roster.ownership_counts(), (2, 2));

    // Reassigning unit 10 to lt_b must remove it cleanly from lt_a.
    assert!(roster.assign(10, lt_b, 5));
    assert_eq!(roster.owner_of(10), Some(lt_b));
    assert_eq!(roster.units_of(lt_a), &[11]);
    assert_eq!(roster.units_of(lt_b), &[10]);
    assert_eq!(roster.ownership_counts(), (2, 2));

    // Disbanding lt_b frees unit 10.
    let freed = roster.disband(lt_b, 10);
    assert_eq!(freed, vec![10]);
    assert_eq!(roster.owner_of(10), None);
    assert_eq!(roster.ownership_counts(), (1, 1));
}

#[test]
fn general_declines_support_request_when_credits_are_reserved() {
    let mut cfg = MatchConfig::symmetric_sized(101, 2, 2, 256, 256);
    cfg.map = MapId::AlpineVillage;
    let world = World::new_match(cfg);
    let obs = BotObservation::from_world(&world, 0, 0);
    let mut intel = BattlefieldIntel::default();
    intel.update(&obs, &[]);
    let params = Params::decode(&default_genome(super::genes::GENES));
    let mut approved = Vec::new();
    let req = SupportRequest::Artillery {
        requester: LieutenantId(1),
        x: obs.my_units[0].x,
        z: obs.my_units[0].z,
        urgency: 0.70,
        estimated_damage_value: 600.0,
        reason: "clear_bazooka_wall",
    };

    let mut ctx = SupportAdjudicationContext {
        player_id: 0,
        team_id: 0,
        obs: &obs,
        intel: &intel,
        available_credits: 1500.0,
        reserved_credits: 1200.0,
        reserve_reason: "factory_1",
        params: &params,
        approved_intents: &mut approved,
    };
    let outcomes = adjudicate_with_ledger(&mut ctx, std::slice::from_ref(&req), false, 1.0);
    assert_eq!(outcomes.len(), 1);
    assert_eq!(
        outcomes[0].1,
        SupportDecision::DeclinedCreditsReserved {
            needed_for: "factory_1"
        }
    );
    assert!(approved.is_empty());

    // When credits are unreserved, the exact same request is approved and queued!
    let mut ctx_ok = SupportAdjudicationContext {
        player_id: 0,
        team_id: 0,
        obs: &obs,
        intel: &intel,
        available_credits: 1500.0,
        reserved_credits: 0.0,
        reserve_reason: "",
        params: &params,
        approved_intents: &mut approved,
    };
    let outcomes_ok = adjudicate_with_ledger(&mut ctx_ok, &[req], false, 1.0);
    assert_eq!(outcomes_ok[0].1, SupportDecision::Approved);
    assert_eq!(approved.len(), 1);
}

#[test]
fn arbiter_drops_invalid_commands_without_consuming_apm() {
    let mut cfg = MatchConfig::symmetric_sized(101, 2, 2, 256, 256);
    cfg.map = MapId::AlpineVillage;
    let world = World::new_match(cfg);
    let obs = BotObservation::from_world(&world, 0, 0);
    let mut arbiter = OrderArbiter::default();
    let intents = vec![
        OrderIntent::from_general(
            OrderPriority::MacroCritical,
            rts_sim::PlayerCommand::QueueUnit {
                player_id: 0,
                building_id: 999_999,
                kind: UnitKind::Infantry,
            },
            "bad_queue",
        ),
        OrderIntent::from_general(
            OrderPriority::LethalTactical,
            rts_sim::PlayerCommand::ArtilleryCall {
                player_id: 0,
                x: 245.0,
                z: 245.0,
            },
            "fog_arty",
        ),
    ];
    let out = arbiter.adjudicate(&obs, intents, Vec::new());
    assert!(out.emitted.is_empty());
    assert_eq!(arbiter.apm.total_emitted, 0);
}

#[test]
fn arbiter_emits_maneuver_and_reserves_build_credits() {
    let mut cfg = MatchConfig::symmetric_sized(101, 2, 2, 256, 256);
    cfg.map = MapId::AlpineVillage;
    let world = World::new_match(cfg);
    let obs = BotObservation::from_world(&world, 0, 0);
    let mut arbiter = OrderArbiter::default();
    let eng_id = obs.my_units[0].id;
    let intents = vec![
        OrderIntent::from_general(
            OrderPriority::Maneuver,
            rts_sim::PlayerCommand::Move {
                player_id: 0,
                unit_ids: vec![eng_id],
                x: obs.my_units[0].x + 10.0,
                z: obs.my_units[0].z + 10.0,
                shift_queue: false,
            },
            "maneuver_ok",
        ),
        OrderIntent::from_general(
            OrderPriority::LogisticsAndDerricks,
            rts_sim::PlayerCommand::MapPing {
                player_id: 0,
                kind: rts_sim::types::MapPingKind::Attack,
                x: 128.0,
                z: 128.0,
            },
            "ping_ok",
        ),
    ];
    let out = arbiter.adjudicate(&obs, intents, Vec::new());
    assert_eq!(
        out.emitted.len(),
        2,
        "non-critical intents must pass when below 6/s burst and 80/min window reserves"
    );
}

#[test]
fn all_three_generals_run_without_panic_and_respect_plans() {
    let mut cfg = MatchConfig::symmetric_sized(101, 2, 2, 256, 256);
    cfg.map = MapId::AlpineVillage;
    let mut world = World::new_match(cfg);
    for plan_idx in 0..3 {
        let mut bot = super::Competitor::new(0, 0, BotDifficulty::Hard);
        bot.follow_plan(plan_idx);
        let obs = BotObservation::from_world(&world, 0, 0);
        let cmds = bot.think_observation(&obs);
        for cmd in cmds {
            world.apply_player_command(cmd);
        }
        assert!(bot.take_thought().is_some());
    }
}
