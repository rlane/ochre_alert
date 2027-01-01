//! `StormfrontGeneral` (Plan `"stormfront"`): Fast dual-Barracks Infantry trench/garrison
//! siege with Smoke cover, disciplined home QRF, and a timed Factory transition.

use rts_sim::types::{BuildingKind, MapPingKind, UnitKind};

use crate::competitors::carbon_med::generals::credit_ledger::{
    adjudicate_with_ledger, ally_recent_attack_ping, brk_queue_len, count_live_units,
    count_my_buildings, credits_allow_queue, credits_allow_queue_after, ensure_qrf_transferred,
    home_defense_crisis, maybe_emit_team_ping, push_mandate, queue_at_best_building,
    queue_opening_or_engineers, set_production_rallies, should_pause_queues_for_artillery,
};
use crate::competitors::carbon_med::interface::{
    Directive, General, GeneralContext, LieutenantId, Objective, OrderPriority, Posture,
    SupportAdjudicationContext, SupportDecision, SupportRequest,
};
use crate::competitors::carbon_med::lieutenants::{
    armored_line::ArmoredLineLieutenant, pioneer::PioneerLieutenant,
    qrf_defense::QrfDefenseLieutenant, recon_ambush::ReconAmbushLieutenant,
    trench_siege::TrenchSiegeLieutenant,
};
use crate::geo::clamp_map;

#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct StormfrontGeneral {
    pioneer_id: Option<LieutenantId>,
    recon_id: Option<LieutenantId>,
    qrf_id: Option<LieutenantId>,
    siege_main_id: Option<LieutenantId>,
    siege_flank_id: Option<LieutenantId>,
    line_id: Option<LieutenantId>,
    side_sign: f32,
}

impl StormfrontGeneral {
    pub fn new() -> Self {
        Self { side_sign: 1.0, ..Default::default() }
    }

    fn ensure_staff(&mut self, ctx: &mut GeneralContext<'_>) {
        if self.pioneer_id.is_some() { return; }
        self.side_sign = if ((ctx.player_id ^ (ctx.player_id >> 1)) & 1) == 0 { 1.0 } else { -1.0 };
        self.pioneer_id = Some(ctx.roster.spawn(Box::new(PioneerLieutenant::new()), Directive::default()));
        self.recon_id = Some(ctx.roster.spawn(Box::new(ReconAmbushLieutenant::new()), Directive::default()));
        self.qrf_id = Some(ctx.roster.spawn(Box::new(QrfDefenseLieutenant::new()), Directive::default()));
        self.siege_main_id = Some(ctx.roster.spawn(Box::new(TrenchSiegeLieutenant::new()), Directive::default()));
        self.siege_flank_id = Some(ctx.roster.spawn(Box::new(TrenchSiegeLieutenant::new()), Directive::default()));
        self.line_id = Some(ctx.roster.spawn(Box::new(ArmoredLineLieutenant::new()), Directive::default()));
    }
}

impl General for StormfrontGeneral {
    fn name(&self) -> &'static str { "StormfrontGeneral" }
    fn plan_name(&self) -> &'static str { "stormfront" }
    fn to_state(&self) -> crate::competitors::carbon_med::generals::GeneralState {
        crate::competitors::carbon_med::generals::GeneralState::Stormfront(self.clone())
    }

    fn update_strategy(&mut self, ctx: &mut GeneralContext<'_>) {
        self.ensure_staff(ctx);
        let (obs, intel, pid) = (ctx.obs, ctx.intel, ctx.player_id);
        let (home, enemy_home) = (intel.map.home, intel.map.enemy_home);
        let (n_brk, n_fac) = (count_my_buildings(obs, BuildingKind::Barracks), count_my_buildings(obs, BuildingKind::Factory));
        let (n_eng, n_inf) = (count_live_units(obs, UnitKind::Engineer), count_live_units(obs, UnitKind::Infantry));
        let sec = obs.tick as f32 / 20.0;
        let is_2v2 = !obs.ally_units.is_empty() || !obs.ally_buildings.is_empty();
        let lane_lat = if is_2v2 { self.side_sign * 14.0 } else { 0.0 };
        let crisis = home_defense_crisis(obs);

        let mut mandates = Vec::new();
        *ctx.reserved_credits = 0.0;
        *ctx.reserve_reason = "";

        if n_brk == 0 {
            push_mandate(obs, home, enemy_home, BuildingKind::Barracks, 1, true, true, &mut mandates, ctx.reserved_credits, ctx.reserve_reason, "barracks_1");
        } else if n_brk == 1 && (sec >= 110.0 || obs.economy.credits >= 1050.0) {
            push_mandate(obs, home, enemy_home, BuildingKind::Barracks, 2, obs.economy.credits >= 950.0, false, &mut mandates, ctx.reserved_credits, ctx.reserve_reason, "barracks_2");
        } else if n_fac == 0 && crisis.is_none() && (sec >= ctx.params.stormfront_factory_sec.max(255.0) || obs.economy.credits >= 2300.0) {
            push_mandate(obs, home, enemy_home, BuildingKind::Factory, 2, false, false, &mut mandates, ctx.reserved_credits, ctx.reserve_reason, "factory_transition");
        } else if n_fac >= 1 && n_brk < 3 && intel.derricks_mine >= 3 && sec > 360.0 {
            push_mandate(obs, home, enemy_home, BuildingKind::Barracks, 1, false, false, &mut mandates, ctx.reserved_credits, ctx.reserve_reason, "barracks_3");
        }

        let brk_q = brk_queue_len(obs);
        let saving_res = *ctx.reserved_credits;
        let home_danger = intel.threat.local_enemy_danger(obs, home.0, home.1, 48.0);
        let target_eng = if sec > 180.0 && home_danger > 180.0 {
            2
        } else if sec > 210.0 && obs.visible_scrap.len() >= 4 && home_danger < 120.0 {
            6
        } else if sec > 160.0 && (intel.derricks_mine >= 2 || obs.visible_scrap.len() >= 2) && home_danger < 120.0 {
            5
        } else if sec > 125.0 {
            4
        } else {
            3
        };

        let hold_arty = crisis.is_none() && n_inf >= 16
            && should_pause_queues_for_artillery(obs, intel, *ctx.reserve_reason);
        if !queue_opening_or_engineers(obs, pid, n_brk, n_eng, n_inf, target_eng, brk_q, saving_res, ctx.macro_intents) && n_brk > 0 {
            let inf_cap = if n_fac == 0 { 56 } else { 42 };
            let saving_brk2 = n_brk == 1 && *ctx.reserve_reason == "barracks_2";
            let saving_fac = n_brk >= 2 && n_fac == 0 && *ctx.reserve_reason == "factory_transition";
            let can_q = (!hold_arty || obs.economy.credits >= 930.0) && if saving_brk2 {
                credits_allow_queue_after(obs.economy.credits, 920.0, saving_res, UnitKind::Infantry, n_inf < 10)
            } else if saving_fac && sec >= ctx.params.stormfront_factory_sec.max(255.0) + 15.0 {
                credits_allow_queue(obs.economy.credits, saving_res, UnitKind::Infantry, n_inf < 12)
            } else if saving_fac {
                credits_allow_queue_after(obs.economy.credits, 750.0, saving_res, UnitKind::Infantry, n_inf < 14)
            } else {
                credits_allow_queue(obs.economy.credits, saving_res, UnitKind::Infantry, n_inf < 6)
            };
            if n_inf < inf_cap && obs.remaining_supply() >= 1 && can_q {
                let cap_q = if n_brk >= 2 || sec > 150.0 { 2 } else { 3 };
                let (loops, max_q) = if saving_fac { (1, 1) } else { (n_brk.min(2), cap_q) };
                for _ in 0..loops {
                    queue_at_best_building(obs, pid, BuildingKind::Barracks, UnitKind::Infantry, max_q, OrderPriority::MacroCritical, ctx.macro_intents, "sf_q_inf");
                }
            }
        }
        if n_fac > 0 && obs.remaining_supply() >= 3 && (!hold_arty || obs.economy.credits >= 1250.0) {
            queue_at_best_building(obs, pid, BuildingKind::Factory, UnitKind::Tank, 2, OrderPriority::MacroStandard, ctx.macro_intents, "sf_q_tank");
        }

        let rally = intel.map.axis_point(0.38, lane_lat);
        set_production_rallies(obs, pid, BuildingKind::Barracks, rally.0, rally.1, ctx.macro_intents);
        set_production_rallies(obs, pid, BuildingKind::Factory, rally.0, rally.1, ctx.macro_intents);

        let (pioneer_id, recon_id, qrf_id, siege_main, siege_flank, line_id) = (
            self.pioneer_id.unwrap(), self.recon_id.unwrap(), self.qrf_id.unwrap(),
            self.siege_main_id.unwrap(), self.siege_flank_id.unwrap(), self.line_id.unwrap(),
        );
        ctx.roster.assign_many(&ctx.roster.unassigned_of_kind(obs, UnitKind::Engineer), pioneer_id, obs.tick);
        ctx.roster.assign_many(&ctx.roster.unassigned_of_kind(obs, UnitKind::Tank), line_id, obs.tick);
        let finish = intel.finishing_blow && crisis.is_none();
        let qrf_want = if crisis.is_some() { 6 } else if finish { 0 } else if n_inf >= 11 { 3 } else { 0 };
        if crisis.is_some() {
            ensure_qrf_transferred(obs, ctx.roster, qrf_id, &[siege_main, siege_flank], home, 6);
        }
        let early_fog_scouts = sec < 95.0 && intel.derricks_mine + intel.derricks_neutral < 3;
        for uid in ctx.roster.unassigned_of_kind(obs, UnitKind::Infantry) {
            let want_recon = if crisis.is_some() { 0 } else if early_fog_scouts || n_inf >= 14 { 2 } else { 1 };
            if ctx.roster.count_kind(obs, recon_id, UnitKind::Infantry) < want_recon {
                ctx.roster.assign(uid, recon_id, obs.tick);
            } else if ctx.roster.count_kind(obs, qrf_id, UnitKind::Infantry) < qrf_want {
                ctx.roster.assign(uid, qrf_id, obs.tick);
            } else if ctx.roster.count_kind(obs, siege_flank, UnitKind::Infantry) * 2
                < ctx.roster.count_kind(obs, siege_main, UnitKind::Infantry) && n_inf >= 12
            {
                ctx.roster.assign(uid, siege_flank, obs.tick);
            } else {
                ctx.roster.assign(uid, siege_main, obs.tick);
            }
        }

        let raw_target = intel.primary_enemy_target(obs);
        let ally_ping = ally_recent_attack_ping(obs, pid);
        let main_count = ctx.roster.count_kind(obs, siege_main, UnitKind::Infantry);
        let launch_wave = main_count >= 10 || sec >= 85.0 || (ally_ping.is_some() && main_count >= 6);
        let target_base = ally_ping.filter(|_| launch_wave).unwrap_or(raw_target);
        if crisis.is_some() {
            maybe_emit_team_ping(obs, pid, MapPingKind::Defend, home.0, home.1, ctx.macro_intents);
        } else if launch_wave {
            maybe_emit_team_ping(obs, pid, MapPingKind::Attack, target_base.0, target_base.1, ctx.macro_intents);
        }

        let main_prog = ctx.roster.report(siege_main).and_then(|r| r.centroid).map_or(0.0, |(x, z)| intel.map.progress_of(x, z));
        let main_goal = if launch_wave {
            if is_2v2 && obs.enemy_buildings.is_empty() {
                clamp_map(obs, target_base.0 + intel.map.perp_dir.0 * (self.side_sign * 9.0), target_base.1 + intel.map.perp_dir.1 * (self.side_sign * 9.0), 8.0)
            } else {
                target_base
            }
        } else {
            intel.map.axis_point(0.44, lane_lat)
        };
        let (main_obj, main_posture) = match crisis {
            Some(cpos) if main_prog < 0.50 || n_brk + n_fac <= 1 => (Objective::DefendBase { anchor: cpos, radius: 56.0 }, Posture::MethodicalHold),
            _ => (Objective::AssaultTarget { pos: main_goal, focus_buildings: true }, if launch_wave { Posture::AllOutSiege } else { Posture::MethodicalHold }),
        };
        let (flank_obj, flank_posture) = match crisis {
            Some(cpos) => (Objective::DefendBase { anchor: cpos, radius: 56.0 }, Posture::MethodicalHold),
            None if finish => (Objective::AssaultTarget { pos: target_base, focus_buildings: true }, Posture::AllOutSiege),
            None => (Objective::FlankArc { target: target_base, side: self.side_sign, standoff: 22.0 }, Posture::AllOutSiege),
        };

        ctx.roster.set_directive(pioneer_id, Directive {
            objective: Objective::Logistics { build_tasks: mandates, max_derrick_risk: 220.0, salvage_zone: Some((target_base.0 * 0.5 + home.0 * 0.5, target_base.1 * 0.5 + home.1 * 0.5, 48.0)), priority_derricks: Vec::new() },
            posture: Posture::MethodicalHold, sync_commit_tick: None,
        });
        ctx.roster.set_directive(recon_id, Directive { objective: Objective::ScoutFog { origin: home, dir_rad: intel.map.forward_heading(), half_arc_rad: 1.0 }, posture: Posture::StealthHold, sync_commit_tick: None });
        ctx.roster.set_directive(qrf_id, Directive { objective: Objective::DefendBase { anchor: crisis.unwrap_or(home), radius: 56.0 }, posture: Posture::MethodicalHold, sync_commit_tick: None });
        ctx.roster.set_directive(siege_main, Directive { objective: main_obj, posture: main_posture, sync_commit_tick: None });
        ctx.roster.set_directive(siege_flank, Directive { objective: flank_obj, posture: flank_posture, sync_commit_tick: None });
        ctx.roster.set_directive(line_id, Directive { objective: Objective::AssaultTarget { pos: crisis.unwrap_or(target_base), focus_buildings: crisis.is_none() }, posture: Posture::SynchronizedCommit, sync_commit_tick: None });

        if crisis.is_some() {
            *ctx.phase_note = Some(("home_defense", "redirecting infantry to defend production".into()));
        } else if finish && obs.tick.is_multiple_of(300) {
            *ctx.phase_note = Some(("finishing_blow", format!("power {:.0} vs {:.0} storming last building", intel.my_power, intel.known_enemy_power)));
        } else if launch_wave && obs.tick.is_multiple_of(300) {
            *ctx.phase_note = Some(("stormfront_siege", format!("{n_inf} infantry marching to fortify around enemy base")));
        }
    }

    fn adjudicate_support_requests(
        &mut self, ctx: &mut SupportAdjudicationContext<'_>, requests: &[SupportRequest],
    ) -> Vec<(SupportRequest, SupportDecision)> {
        adjudicate_with_ledger(ctx, requests, true, 0.90)
    }
}
