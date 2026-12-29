//! `IroncladGeneral` (Plan `"ironclad"`): Balanced opening into fast Factories, combined-arms
//! Tank concave + forward `TrenchSiegeLieutenant` infantry screen, flank raiders, and home recall.

use rts_sim::types::{BuildingKind, MapPingKind, UnitKind};
use rts_sim::vars::DefaultStats;

use crate::competitors::carbon_med::generals::credit_ledger::{
    adjudicate_with_ledger, ally_recent_attack_ping, brk_queue_len, count_live_units,
    count_my_buildings, credits_allow_queue, ensure_qrf_transferred, home_defense_crisis,
    maybe_emit_team_ping, push_mandate, queue_at_best_building, queue_opening_or_engineers,
    set_production_rallies, should_pause_queues_for_artillery,
};
use crate::competitors::carbon_med::interface::{
    Directive, General, GeneralContext, LieutenantId, Objective, OrderPriority, Posture,
    SupportAdjudicationContext, SupportDecision, SupportRequest,
};
use crate::competitors::carbon_med::lieutenants::{
    armored_line::ArmoredLineLieutenant, flank_raider::FlankRaiderLieutenant,
    gunship_wing::GunshipWingLieutenant, pioneer::PioneerLieutenant,
    qrf_defense::QrfDefenseLieutenant, recon_ambush::ReconAmbushLieutenant,
    trench_siege::TrenchSiegeLieutenant,
};

#[derive(Debug, Default)]
pub struct IroncladGeneral {
    pioneer_id: Option<LieutenantId>,
    recon_id: Option<LieutenantId>,
    qrf_id: Option<LieutenantId>,
    assault_inf_id: Option<LieutenantId>,
    line_id: Option<LieutenantId>,
    flank_id: Option<LieutenantId>,
    air_id: Option<LieutenantId>,
    side_sign: f32,
    started_fac1_save: bool,
}

impl IroncladGeneral {
    pub fn new() -> Self {
        Self { side_sign: 1.0, ..Default::default() }
    }

    fn ensure_staff(&mut self, ctx: &mut GeneralContext<'_>) {
        if self.pioneer_id.is_some() { return; }
        self.side_sign = if ((ctx.player_id ^ (ctx.player_id >> 1)) & 1) == 0 { 1.0 } else { -1.0 };
        self.pioneer_id = Some(ctx.roster.spawn(Box::new(PioneerLieutenant::new()), Directive::default()));
        self.recon_id = Some(ctx.roster.spawn(Box::new(ReconAmbushLieutenant::new()), Directive::default()));
        self.qrf_id = Some(ctx.roster.spawn(Box::new(QrfDefenseLieutenant::new()), Directive::default()));
        self.assault_inf_id = Some(ctx.roster.spawn(Box::new(TrenchSiegeLieutenant::new()), Directive::default()));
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
        let vis_enemy_inf = obs.enemy_units.iter().filter(|e| e.kind == UnitKind::Infantry).count();
        let outnumbered_early = n_fac == 0 && vis_enemy_inf >= n_inf + 3;
        let sec = obs.tick as f32 / 20.0;
        let rush_hot = intel.rush_alert_level > 0.35;
        let crisis = home_defense_crisis(obs);

        let mut mandates = Vec::new();
        *ctx.reserved_credits = 0.0;
        *ctx.reserve_reason = "";

        let is_2v2 = !obs.ally_units.is_empty() || !obs.ally_buildings.is_empty();
        let lane_lat = if is_2v2 { self.side_sign * 14.0 } else { 0.0 };
        let small_map = intel.map.base_span < 220.0;
        let base_floor = if is_2v2 {
            12
        } else if small_map {
            14
        } else {
            12
        };
        let early_inf_floor = if rush_hot { base_floor + 6 } else { base_floor };
        if n_brk == 0 {
            self.started_fac1_save = false;
        } else if n_inf >= early_inf_floor || obs.economy.credits >= 1550.0 || (sec >= 120.0 && intel.derricks_mine >= 2) {
            self.started_fac1_save = true;
        }

        if n_brk == 0 {
            push_mandate(obs, home, enemy_home, BuildingKind::Barracks, 1, true, true, &mut mandates, ctx.reserved_credits, ctx.reserve_reason, "barracks_1");
        } else if n_brk == 1 && n_fac == 0 && n_pad == 0 && obs.economy.credits >= 1200.0
            && obs.my_buildings.iter().any(|b| b.kind == BuildingKind::Barracks && b.hp < b.max_hp * 0.52)
        {
            push_mandate(obs, home, enemy_home, BuildingKind::Barracks, 3, true, true, &mut mandates, ctx.reserved_credits, ctx.reserve_reason, "barracks_1");
        } else if n_fac == 0 && self.started_fac1_save {
            push_mandate(obs, home, enemy_home, BuildingKind::Factory, 3, obs.economy.credits >= 1500.0, true, &mut mandates, ctx.reserved_credits, ctx.reserve_reason, "factory_1");
        } else if n_fac == 1 && crisis.is_none() && obs.remaining_supply() >= 18
            && ((n_tank >= 3 && sec >= 230.0) || (sec >= 255.0 && intel.derricks_mine >= 3) || obs.economy.credits >= 1600.0)
        {
            push_mandate(obs, home, enemy_home, BuildingKind::Factory, 2, obs.economy.credits >= 1650.0, true, &mut mandates, ctx.reserved_credits, ctx.reserve_reason, "factory_2");
        } else if n_fac >= 2 && n_pad == 0 && sec > 440.0 && (intel.enemy_has_armor || intel.derricks_mine >= 2) {
            push_mandate(obs, home, enemy_home, BuildingKind::Helipad, 2, false, false, &mut mandates, ctx.reserved_credits, ctx.reserve_reason, "helipad_support");
        }

        let brk_q = brk_queue_len(obs);
        let home_danger = intel.threat.local_enemy_danger(obs, home.0, home.1, 48.0);
        let eng_cap = if sec > 180.0 && home_danger > 180.0 {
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
        let saving_res = *ctx.reserved_credits;
        let inf_in_flight = n_inf + brk_q;
        let saving_brk1 = n_brk == 0 && *ctx.reserve_reason == "barracks_1";
        let saving_fac2 = n_fac == 1 && *ctx.reserve_reason == "factory_2";
        let hold_arty = crisis.is_none() && n_inf >= 12 && (n_fac == 0 || n_tank >= 2)
            && should_pause_queues_for_artillery(obs, intel, *ctx.reserve_reason);

        if !queue_opening_or_engineers(obs, pid, n_brk, n_eng, n_inf, eng_cap, brk_q, saving_res, ctx.macro_intents) && n_brk > 0 {
            let want_inf = if n_fac == 0 {
                if outnumbered_early {
                    (vis_enemy_inf + 1).clamp(15, 20).max(if rush_hot || crisis.is_some() { 18 } else { 0 })
                } else if rush_hot || crisis.is_some() {
                    18
                } else {
                    early_inf_floor
                }
            } else if intel.enemy_has_air {
                24
            } else if intel.enemy_has_armor {
                14
            } else if intel.enemy_inf_peak >= 16 {
                22
            } else {
                18
            };
            let saving_for_fac = n_fac == 0 && self.started_fac1_save && obs.economy.credits < 2200.0;
            let emergency_inf = if outnumbered_early {
                inf_in_flight < (vis_enemy_inf + 1).clamp(15, 20)
            } else {
                (rush_hot || crisis.is_some()) && inf_in_flight < 18
            };
            let inf_ok = if saving_for_fac && !emergency_inf {
                obs.economy.credits < 850.0 && inf_in_flight < 14
            } else if saving_fac2 && !emergency_inf {
                (!hold_arty || obs.economy.credits >= 850.0 + UnitKind::Infantry.credit_cost() as f32)
                    && credits_allow_queue(obs.economy.credits, saving_res, UnitKind::Infantry, n_inf < 9)
            } else {
                (emergency_inf || !hold_arty || obs.economy.credits >= 850.0 + UnitKind::Infantry.credit_cost() as f32)
                    && credits_allow_queue(obs.economy.credits, saving_res, UnitKind::Infantry, n_inf < 10 || emergency_inf)
            };
            if inf_in_flight < want_inf && obs.remaining_supply() >= 1 && inf_ok {
                let prio = if rush_hot || outnumbered_early || n_inf < early_inf_floor { OrderPriority::MacroCritical } else { OrderPriority::MacroStandard };
                queue_at_best_building(obs, pid, BuildingKind::Barracks, UnitKind::Infantry, 2, prio, ctx.macro_intents, "q_inf");
            }
        }
        let allow_tank = if saving_brk1 && crisis.is_none() {
            credits_allow_queue(obs.economy.credits, saving_res, UnitKind::Tank, n_tank == 0)
        } else if saving_fac2 && crisis.is_none() {
            (!hold_arty || obs.economy.credits >= 850.0 + UnitKind::Tank.credit_cost() as f32)
                && credits_allow_queue(obs.economy.credits, saving_res, UnitKind::Tank, n_tank < 2)
        } else {
            !hold_arty || n_tank < 2 || obs.economy.credits >= 850.0 + UnitKind::Tank.credit_cost() as f32
        };
        if n_fac > 0 && obs.remaining_supply() >= 3 && allow_tank {
            queue_at_best_building(obs, pid, BuildingKind::Factory, UnitKind::Tank, 2, OrderPriority::MacroCritical, ctx.macro_intents, "q_tank");
            let fac_idle = obs.my_buildings.iter().any(|b| b.kind == BuildingKind::Factory && b.is_complete() && b.queue_len == 0);
            if fac_idle && *ctx.reserved_credits < 400.0 {
                *ctx.reserved_credits = 400.0;
                *ctx.reserve_reason = "tank_production";
            }
        }
        if n_pad > 0 && obs.remaining_supply() >= 4 && n_heli < 4 && (!hold_arty || obs.economy.credits >= 1400.0) {
            queue_at_best_building(obs, pid, BuildingKind::Helipad, UnitKind::Helicopter, 2, OrderPriority::MacroStandard, ctx.macro_intents, "q_heli");
        }

        let stage = intel.map.axis_point(0.32, lane_lat);
        set_production_rallies(obs, pid, BuildingKind::Barracks, stage.0, stage.1, ctx.macro_intents);
        set_production_rallies(obs, pid, BuildingKind::Factory, stage.0, stage.1, ctx.macro_intents);

        let (pioneer_id, recon_id, qrf_id, assault_inf_id, line_id, flank_id, air_id) = (
            self.pioneer_id.unwrap(), self.recon_id.unwrap(), self.qrf_id.unwrap(),
            self.assault_inf_id.unwrap(), self.line_id.unwrap(), self.flank_id.unwrap(), self.air_id.unwrap(),
        );
        ctx.roster.assign_many(&ctx.roster.unassigned_of_kind(obs, UnitKind::Engineer), pioneer_id, obs.tick);
        let qrf_want = if crisis.is_some() || rush_hot { 8 } else if n_inf >= 11 { 3 } else { 0 };
        if crisis.is_some() || rush_hot {
            ensure_qrf_transferred(obs, ctx.roster, qrf_id, &[assault_inf_id], home, 6);
        }
        let early_fog_scouts = n_tank == 0 && sec < 95.0 && intel.derricks_mine + intel.derricks_neutral < 3;
        let want_recon = if crisis.is_some() || rush_hot { 0 } else if early_fog_scouts || n_tank >= 2 { 2 } else { 1 };
        for uid in ctx.roster.unassigned_of_kind(obs, UnitKind::Infantry) {
            if ctx.roster.count_kind(obs, recon_id, UnitKind::Infantry) < want_recon {
                ctx.roster.assign(uid, recon_id, obs.tick);
            } else if ctx.roster.count_kind(obs, qrf_id, UnitKind::Infantry) < qrf_want {
                ctx.roster.assign(uid, qrf_id, obs.tick);
            } else {
                ctx.roster.assign(uid, assault_inf_id, obs.tick);
            }
        }
        for uid in ctx.roster.unassigned_of_kind(obs, UnitKind::Tank) {
            let line_n = ctx.roster.count_kind(obs, line_id, UnitKind::Tank);
            let flank_n = ctx.roster.count_kind(obs, flank_id, UnitKind::Tank);
            let to_flank = crisis.is_none() && n_tank >= 5 && line_n >= 3 && flank_n < 2;
            ctx.roster.assign(uid, if to_flank { flank_id } else { line_id }, obs.tick);
        }
        ctx.roster.assign_many(&ctx.roster.unassigned_of_kind(obs, UnitKind::Helicopter), air_id, obs.tick);

        let raw_target = intel.primary_enemy_target(obs);
        let ally_ping = ally_recent_attack_ping(obs, pid);
        let vis_enemy_tanks = obs.enemy_units.iter().filter(|e| e.kind == UnitKind::Tank).count();
        let rec_enemy_tanks = intel.enemy.recent_units.values().filter(|s| s.kind == UnitKind::Tank).count();
        let enemy_tanks_est = vis_enemy_tanks.max(rec_enemy_tanks);
        let req_tanks = if intel.enemy_has_armor { (enemy_tanks_est + 1).clamp(4, 6) } else { 2 };
        let commit = n_tank >= req_tanks
            || (ally_ping.is_some() && n_tank >= req_tanks.saturating_sub(1).max(2))
            || (n_tank >= 3 && n_fac >= 2 && intel.my_power > intel.enemy_seen_power * 1.35);
        let inf_push = (ctx.roster.count_kind(obs, assault_inf_id, UnitKind::Infantry) >= 8 || sec >= 85.0)
            && !rush_hot && !outnumbered_early;
        let assault_prog = ctx.roster.report(assault_inf_id).and_then(|r| r.centroid).map_or(0.0, |(x, z)| intel.map.progress_of(x, z));
        let contest_derrick = obs.oil_derricks.iter()
            .filter(|d| d.team != obs.team_id && intel.map.progress_of(d.x, d.z) <= 0.66)
            .min_by(|a, b| (a.x - home.0).hypot(a.z - home.1).total_cmp(&(b.x - home.0).hypot(b.z - home.1)))
            .map(|d| (d.x, d.z));
        let target_base = ally_ping.filter(|_| commit).unwrap_or(raw_target);
        if crisis.is_some() || rush_hot {
            maybe_emit_team_ping(obs, pid, MapPingKind::Defend, home.0, home.1, ctx.macro_intents);
        } else if commit {
            maybe_emit_team_ping(obs, pid, MapPingKind::Attack, target_base.0, target_base.1, ctx.macro_intents);
        }

        let (line_obj, line_posture, inf_obj, inf_posture) = if let Some(cpos) = crisis {
            let (i_obj, i_post) = if assault_prog < 0.52 || n_fac == 0 {
                (Objective::DefendBase { anchor: cpos, radius: 56.0 }, Posture::MethodicalHold)
            } else {
                (Objective::AssaultTarget { pos: target_base, focus_buildings: true }, Posture::AllOutSiege)
            };
            (
                Objective::AssaultTarget { pos: cpos, focus_buildings: false }, Posture::SynchronizedCommit,
                i_obj, i_post,
            )
        } else if commit {
            (
                Objective::AssaultTarget { pos: target_base, focus_buildings: true }, Posture::SynchronizedCommit,
                Objective::AssaultTarget { pos: target_base, focus_buildings: true }, Posture::AllOutSiege,
            )
        } else if outnumbered_early {
            (
                Objective::AssaultTarget { pos: intel.map.axis_point(0.42, lane_lat), focus_buildings: false }, Posture::MethodicalHold,
                Objective::AssaultTarget { pos: intel.map.axis_point(0.24, lane_lat), focus_buildings: false }, Posture::MethodicalHold,
            )
        } else if intel.enemy_has_armor {
            (
                Objective::AssaultTarget { pos: intel.map.axis_point(0.45, lane_lat), focus_buildings: false }, Posture::MethodicalHold,
                Objective::AssaultTarget { pos: intel.map.axis_point(0.50, lane_lat), focus_buildings: false }, Posture::MethodicalHold,
            )
        } else if inf_push {
            let (i_pos, i_focus) = if n_inf >= 11 {
                (target_base, true)
            } else if let Some(dp) = contest_derrick {
                (dp, false)
            } else {
                (target_base, true)
            };
            let (l_pos, l_post) = if n_tank == 1 {
                (intel.map.axis_point(0.52, lane_lat), Posture::SynchronizedCommit)
            } else {
                (intel.map.axis_point(0.42, lane_lat), Posture::MethodicalHold)
            };
            (
                Objective::AssaultTarget { pos: l_pos, focus_buildings: false }, l_post,
                Objective::AssaultTarget { pos: i_pos, focus_buildings: i_focus }, Posture::AllOutSiege,
            )
        } else {
            (
                Objective::AssaultTarget { pos: intel.map.axis_point(0.42, lane_lat), focus_buildings: false }, Posture::MethodicalHold,
                Objective::AssaultTarget { pos: intel.map.axis_point(0.38, lane_lat), focus_buildings: false }, Posture::MethodicalHold,
            )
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
        ctx.roster.set_directive(assault_inf_id, Directive { objective: inf_obj, posture: inf_posture, sync_commit_tick: None });
        ctx.roster.set_directive(line_id, Directive { objective: line_obj, posture: line_posture, sync_commit_tick: None });
        ctx.roster.set_directive(flank_id, Directive { objective: flank_obj, posture: flank_posture, sync_commit_tick: None });
        ctx.roster.set_directive(air_id, Directive { objective: Objective::FlankArc { target: target_base, side: -self.side_sign, standoff: 40.0 }, posture: Posture::HarassAndKite, sync_commit_tick: None });

        if crisis.is_some() {
            *ctx.phase_note = Some(("home_defense", "recalling tanks and infantry to clear base attackers".into()));
        } else if commit && obs.tick.is_multiple_of(300) {
            *ctx.phase_note = Some(("ironclad_push", format!("{n_tank} tanks advancing with infantry screen")));
        }
    }

    fn adjudicate_support_requests(
        &mut self, ctx: &mut SupportAdjudicationContext<'_>, requests: &[SupportRequest],
    ) -> Vec<(SupportRequest, SupportDecision)> {
        adjudicate_with_ledger(ctx, requests, true, 0.90)
    }
}
