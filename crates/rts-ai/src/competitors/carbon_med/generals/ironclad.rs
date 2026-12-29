//! `IroncladGeneral` (Plan `"ironclad"`): Balanced opening into fast Factories,
//! stealth-spotter Tank concave, wide flank raiders, and home-defense recall.

use rts_sim::types::{BuildingKind, MapPingKind, UnitKind};

use crate::competitors::carbon_med::generals::credit_ledger::{
    adjudicate_with_ledger, ally_recent_attack_ping, brk_queue_len, count_live_units,
    count_my_buildings, credits_allow_queue, home_defense_crisis, maybe_emit_team_ping,
    push_mandate, queue_at_best_building, queue_opening_or_engineers, set_production_rallies,
};
use crate::competitors::carbon_med::interface::{
    Directive, General, GeneralContext, LieutenantId, Objective, OrderPriority, Posture,
    SupportAdjudicationContext, SupportDecision, SupportRequest,
};
use crate::competitors::carbon_med::lieutenants::{
    armored_line::ArmoredLineLieutenant, flank_raider::FlankRaiderLieutenant,
    gunship_wing::GunshipWingLieutenant, pioneer::PioneerLieutenant,
    qrf_defense::QrfDefenseLieutenant, recon_ambush::ReconAmbushLieutenant,
};

#[derive(Debug, Default)]
pub struct IroncladGeneral {
    pioneer_id: Option<LieutenantId>,
    recon_id: Option<LieutenantId>,
    qrf_id: Option<LieutenantId>,
    line_id: Option<LieutenantId>,
    flank_id: Option<LieutenantId>,
    air_id: Option<LieutenantId>,
    side_sign: f32,
}

impl IroncladGeneral {
    pub fn new() -> Self {
        Self { side_sign: 1.0, ..Default::default() }
    }

    fn ensure_staff(&mut self, ctx: &mut GeneralContext<'_>) {
        if self.pioneer_id.is_some() { return; }
        self.side_sign = if ctx.player_id.is_multiple_of(2) { 1.0 } else { -1.0 };
        self.pioneer_id = Some(ctx.roster.spawn(Box::new(PioneerLieutenant::new()), Directive::default()));
        self.recon_id = Some(ctx.roster.spawn(Box::new(ReconAmbushLieutenant::new()), Directive::default()));
        self.qrf_id = Some(ctx.roster.spawn(Box::new(QrfDefenseLieutenant::new()), Directive::default()));
        self.line_id = Some(ctx.roster.spawn(Box::new(ArmoredLineLieutenant::new()), Directive::default()));
        self.flank_id = Some(ctx.roster.spawn(Box::new(FlankRaiderLieutenant::new()), Directive::default()));
        self.air_id = Some(ctx.roster.spawn(Box::new(GunshipWingLieutenant::new()), Directive::default()));
    }
}

impl General for IroncladGeneral {
    fn name(&self) -> &'static str { "IroncladGeneral" }
    fn plan_name(&self) -> &'static str { "ironclad" }

    fn update_strategy(&mut self, ctx: &mut GeneralContext<'_>) {
        self.ensure_staff(ctx);
        let (obs, intel, pid) = (ctx.obs, ctx.intel, ctx.player_id);
        let (home, enemy_home) = (intel.map.home, intel.map.enemy_home);
        let (n_brk, n_fac, n_pad) = (
            count_my_buildings(obs, BuildingKind::Barracks),
            count_my_buildings(obs, BuildingKind::Factory),
            count_my_buildings(obs, BuildingKind::Helipad),
        );
        let (n_eng, n_inf, n_tank, n_heli) = (
            count_live_units(obs, UnitKind::Engineer),
            count_live_units(obs, UnitKind::Infantry),
            count_live_units(obs, UnitKind::Tank),
            count_live_units(obs, UnitKind::Helicopter),
        );
        let sec = obs.tick as f32 / 20.0;
        let rush_hot = intel.rush_alert_level > 0.35;
        let crisis = home_defense_crisis(obs);

        let mut mandates = Vec::new();
        *ctx.reserved_credits = 0.0;
        *ctx.reserve_reason = "";

        if n_brk == 0 {
            push_mandate(obs, home, enemy_home, BuildingKind::Barracks, 1, true, true, &mut mandates, ctx.reserved_credits, ctx.reserve_reason, "barracks_1");
        } else if n_fac == 0 {
            let min_inf = ctx.params.ironclad_early_inf.min(8);
            if n_inf >= min_inf.saturating_sub(2) || obs.economy.credits >= 1700.0 {
                push_mandate(obs, home, enemy_home, BuildingKind::Factory, 3, obs.economy.credits >= 1600.0, true, &mut mandates, ctx.reserved_credits, ctx.reserve_reason, "factory_1");
            }
        } else if n_fac == 1 && (sec > 215.0 || obs.economy.credits >= 2200.0) && obs.remaining_supply() >= 18 {
            push_mandate(obs, home, enemy_home, BuildingKind::Factory, 2, false, false, &mut mandates, ctx.reserved_credits, ctx.reserve_reason, "factory_2");
        } else if n_fac >= 2 && n_pad == 0 && sec > 420.0 && (intel.enemy_has_armor || intel.derricks_mine >= 2) {
            push_mandate(obs, home, enemy_home, BuildingKind::Helipad, 2, false, false, &mut mandates, ctx.reserved_credits, ctx.reserve_reason, "helipad_support");
        }

        let brk_q = brk_queue_len(obs);
        let target_eng = if sec > 240.0 { 4 } else { ctx.params.opening_engineers };
        let eng_cap = if sec > 300.0 && intel.threat.local_enemy_danger(obs, home.0, home.1, 48.0) > 400.0 { 2 } else { target_eng };
        let saving_res = *ctx.reserved_credits;
        let inf_in_flight = n_inf + brk_q;

        if !queue_opening_or_engineers(obs, pid, n_brk, n_eng, n_inf, eng_cap, brk_q, saving_res, ctx.macro_intents) && n_brk > 0 {
            let want_inf = if n_fac == 0 {
                if rush_hot { 14 } else { ctx.params.ironclad_early_inf }
            } else if intel.enemy_inf_peak >= 12 || intel.enemy_has_air {
                16
            } else {
                12
            };
            let saving_for_fac = n_fac == 0 && inf_in_flight >= ctx.params.ironclad_early_inf && obs.economy.credits < 2200.0;
            let fac_credit_ok = n_fac == 0 || obs.economy.credits >= 550.0 || n_inf < 4;
            if inf_in_flight < want_inf && !saving_for_fac && fac_credit_ok && obs.remaining_supply() >= 1
                && credits_allow_queue(obs.economy.credits, saving_res, UnitKind::Infantry, n_inf < 3)
            {
                let prio = if rush_hot || n_inf < 4 { OrderPriority::MacroCritical } else { OrderPriority::MacroStandard };
                queue_at_best_building(obs, pid, BuildingKind::Barracks, UnitKind::Infantry, 3, prio, ctx.macro_intents, "q_inf");
            }
        }
        if n_fac > 0 && obs.remaining_supply() >= 3 {
            queue_at_best_building(obs, pid, BuildingKind::Factory, UnitKind::Tank, 3, OrderPriority::MacroCritical, ctx.macro_intents, "q_tank");
            if *ctx.reserved_credits < 400.0 {
                *ctx.reserved_credits = 400.0;
                *ctx.reserve_reason = "tank_production";
            }
        }
        if n_pad > 0 && obs.remaining_supply() >= 4 && n_heli < 4 {
            queue_at_best_building(obs, pid, BuildingKind::Helipad, UnitKind::Helicopter, 2, OrderPriority::MacroStandard, ctx.macro_intents, "q_heli");
        }

        let stage = intel.map.axis_point(0.30, 0.0);
        set_production_rallies(obs, pid, BuildingKind::Barracks, stage.0, stage.1, ctx.macro_intents);
        set_production_rallies(obs, pid, BuildingKind::Factory, stage.0, stage.1, ctx.macro_intents);

        let (pioneer_id, recon_id, qrf_id, line_id, flank_id, air_id) = (
            self.pioneer_id.unwrap(), self.recon_id.unwrap(), self.qrf_id.unwrap(),
            self.line_id.unwrap(), self.flank_id.unwrap(), self.air_id.unwrap(),
        );
        ctx.roster.assign_many(&ctx.roster.unassigned_of_kind(obs, UnitKind::Engineer), pioneer_id, obs.tick);
        for uid in ctx.roster.unassigned_of_kind(obs, UnitKind::Infantry) {
            let recon_n = ctx.roster.count_kind(obs, recon_id, UnitKind::Infantry);
            let want_recon = if n_tank >= 2 { 3 } else if rush_hot { 0 } else { 3 };
            ctx.roster.assign(uid, if recon_n < want_recon { recon_id } else { qrf_id }, obs.tick);
        }
        for uid in ctx.roster.unassigned_of_kind(obs, UnitKind::Tank) {
            let line_n = ctx.roster.count_kind(obs, line_id, UnitKind::Tank);
            let flank_n = ctx.roster.count_kind(obs, flank_id, UnitKind::Tank);
            let to_flank = crisis.is_none() && n_tank >= 9 && line_n >= 6 && flank_n < 3;
            ctx.roster.assign(uid, if to_flank { flank_id } else { line_id }, obs.tick);
        }
        ctx.roster.assign_many(&ctx.roster.unassigned_of_kind(obs, UnitKind::Helicopter), air_id, obs.tick);

        let raw_target = intel.primary_enemy_target(obs);
        let ally_ping = ally_recent_attack_ping(obs, pid);
        let commit = n_tank >= 6
            || (ally_ping.is_some() && n_tank >= 4)
            || (n_tank >= 4 && intel.my_power > intel.enemy_seen_power * 1.45 && sec > 290.0);
        let target_base = ally_ping.filter(|_| commit).unwrap_or(raw_target);
        if crisis.is_some() || rush_hot {
            maybe_emit_team_ping(obs, pid, MapPingKind::Defend, home.0, home.1, ctx.macro_intents);
        } else if commit {
            maybe_emit_team_ping(obs, pid, MapPingKind::Attack, target_base.0, target_base.1, ctx.macro_intents);
        }

        let (line_obj, line_posture) = if let Some(cpos) = crisis {
            (Objective::AssaultTarget { pos: cpos, focus_buildings: false }, Posture::SynchronizedCommit)
        } else if commit {
            (Objective::AssaultTarget { pos: target_base, focus_buildings: true }, Posture::SynchronizedCommit)
        } else {
            (Objective::AssaultTarget { pos: intel.map.axis_point(0.46, 0.0), focus_buildings: false }, Posture::MethodicalHold)
        };
        let flank_near_home = ctx.roster.report(flank_id).and_then(|r| r.centroid).is_some_and(|(x, z)| (x - home.0).hypot(z - home.1) < 95.0);
        let (flank_obj, flank_posture) = match crisis {
            Some(cpos) if flank_near_home => (Objective::AssaultTarget { pos: cpos, focus_buildings: false }, Posture::SynchronizedCommit),
            _ => (Objective::FlankArc { target: target_base, side: self.side_sign, standoff: 36.0 }, if commit { Posture::SynchronizedCommit } else { Posture::HarassAndKite }),
        };
        let screen_center = ctx.roster.report(line_id).and_then(|r| r.centroid).unwrap_or_else(|| intel.map.axis_point(0.44, 0.0));
        let threat_dir = crisis.or_else(|| {
            obs.enemy_units.iter().filter(|e| e.kind != UnitKind::Engineer)
                .min_by(|a, b| (a.x - screen_center.0).hypot(a.z - screen_center.1).total_cmp(&(b.x - screen_center.0).hypot(b.z - screen_center.1)))
                .map(|e| (e.x, e.z))
        }).unwrap_or(target_base);
        let screen_facing = (threat_dir.1 - screen_center.1).atan2(threat_dir.0 - screen_center.0);
        let recon_obj = if n_tank == 0 && sec < 110.0 && intel.derricks_mine + intel.derricks_neutral < 3 {
            Objective::ScoutFog { origin: home, dir_rad: intel.map.forward_heading(), half_arc_rad: 1.05 }
        } else {
            Objective::ScreenLine { center: screen_center, facing: screen_facing, depth_ahead: 14.0, width: 42.0 }
        };

        ctx.roster.set_directive(pioneer_id, Directive {
            objective: Objective::Logistics { build_tasks: mandates, max_derrick_risk: 320.0, salvage_zone: Some((screen_center.0, screen_center.1, 40.0)), priority_derricks: Vec::new() },
            posture: Posture::MethodicalHold, sync_commit_tick: None,
        });
        ctx.roster.set_directive(recon_id, Directive { objective: recon_obj, posture: Posture::StealthHold, sync_commit_tick: None });
        ctx.roster.set_directive(qrf_id, Directive { objective: Objective::DefendBase { anchor: crisis.unwrap_or(home), radius: 58.0 }, posture: Posture::MethodicalHold, sync_commit_tick: None });
        ctx.roster.set_directive(line_id, Directive { objective: line_obj, posture: line_posture, sync_commit_tick: None });
        ctx.roster.set_directive(flank_id, Directive { objective: flank_obj, posture: flank_posture, sync_commit_tick: None });
        ctx.roster.set_directive(air_id, Directive { objective: Objective::FlankArc { target: target_base, side: -self.side_sign, standoff: 40.0 }, posture: Posture::HarassAndKite, sync_commit_tick: None });

        if crisis.is_some() {
            *ctx.phase_note = Some(("home_defense", "recalling tanks to clear base attackers".into()));
        } else if commit && obs.tick.is_multiple_of(300) {
            *ctx.phase_note = Some(("ironclad_push", format!("{n_tank} tanks advancing behind stealth spotters")));
        }
    }

    fn adjudicate_support_requests(
        &mut self, ctx: &mut SupportAdjudicationContext<'_>, requests: &[SupportRequest],
    ) -> Vec<(SupportRequest, SupportDecision)> {
        adjudicate_with_ledger(ctx, requests, false, 1.0)
    }
}
