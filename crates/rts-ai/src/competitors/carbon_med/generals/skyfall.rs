//! `SkyfallGeneral` (Plan `"skyfall"`): Fast Helipad gunship pack, timed Helipad #2 + Factory
//! follow-up, forward `TrenchSiegeLieutenant` ground co-push, airlift raids, and home recall.

use rts_sim::types::{BuildingKind, MapPingKind, UnitKind, NEUTRAL_ID};

use crate::competitors::carbon_med::generals::credit_ledger::{
    adjudicate_with_ledger, brk_queue_len, count_live_units, count_my_buildings,
    count_my_units_and_queued, credits_allow_queue, credits_allow_queue_after,
    ensure_qrf_transferred, home_defense_crisis, maybe_emit_team_ping, push_mandate,
    queue_at_best_building, queue_opening_or_engineers, set_production_rallies,
    should_pause_queues_for_artillery,
};
use crate::competitors::carbon_med::interface::{
    Directive, General, GeneralContext, LieutenantId, Objective, OrderPriority, Posture,
    SupportAdjudicationContext, SupportDecision, SupportRequest,
};
use crate::competitors::carbon_med::lieutenants::{
    airlift_drop::AirliftDropLieutenant, armored_line::ArmoredLineLieutenant,
    gunship_wing::GunshipWingLieutenant, pioneer::PioneerLieutenant,
    qrf_defense::QrfDefenseLieutenant, recon_ambush::ReconAmbushLieutenant,
    trench_siege::TrenchSiegeLieutenant,
};

#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct SkyfallGeneral {
    pioneer_id: Option<LieutenantId>,
    recon_id: Option<LieutenantId>,
    qrf_id: Option<LieutenantId>,
    assault_inf_id: Option<LieutenantId>,
    wing_l_id: Option<LieutenantId>,
    wing_r_id: Option<LieutenantId>,
    airlift_id: Option<LieutenantId>,
    line_id: Option<LieutenantId>,
    side_sign: f32,
    started_pad1_save: bool,
}

impl SkyfallGeneral {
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
        self.wing_l_id = Some(ctx.roster.spawn(Box::new(GunshipWingLieutenant::new()), Directive::default()));
        self.wing_r_id = Some(ctx.roster.spawn(Box::new(GunshipWingLieutenant::new()), Directive::default()));
        self.airlift_id = Some(ctx.roster.spawn(Box::new(AirliftDropLieutenant::new()), Directive::default()));
        self.line_id = Some(ctx.roster.spawn(Box::new(ArmoredLineLieutenant::new()), Directive::default()));
    }
}

impl General for SkyfallGeneral {
    fn name(&self) -> &'static str { "SkyfallGeneral" }
    fn plan_name(&self) -> &'static str { "skyfall" }
    fn to_state(&self) -> crate::competitors::carbon_med::generals::GeneralState {
        crate::competitors::carbon_med::generals::GeneralState::Skyfall(self.clone())
    }

    fn update_strategy(&mut self, ctx: &mut GeneralContext<'_>) {
        self.ensure_staff(ctx);
        let (obs, intel, pid) = (ctx.obs, ctx.intel, ctx.player_id);
        let (home, enemy_home) = (intel.map.home, intel.map.enemy_home);
        let (n_brk, n_pad, n_fac) = (
            count_my_buildings(obs, BuildingKind::Barracks),
            count_my_buildings(obs, BuildingKind::Helipad),
            count_my_buildings(obs, BuildingKind::Factory),
        );
        let (n_eng, n_inf, n_heli, _n_tank) = (
            count_live_units(obs, UnitKind::Engineer),
            count_live_units(obs, UnitKind::Infantry),
            count_live_units(obs, UnitKind::Helicopter),
            count_live_units(obs, UnitKind::Tank),
        );
        let n_heli_total = count_my_units_and_queued(obs, UnitKind::Helicopter);
        let vis_enemy_inf = obs.enemy_units.iter().filter(|e| e.kind == UnitKind::Infantry).count();
        let outnumbered_early = n_pad == 0 && vis_enemy_inf >= n_inf + 2;
        let heli_cap = if n_fac == 0 {
            5
        } else if intel.enemy_inf_peak >= 16 && !intel.enemy_has_air {
            5
        } else {
            8
        };
        let sec = obs.tick as f32 / 20.0;
        let rush_hot = intel.rush_alert_level > 0.35;
        let crisis = home_defense_crisis(obs);

        let mut mandates = Vec::new();
        *ctx.reserved_credits = 0.0;
        *ctx.reserve_reason = "";

        let is_2v2 = !obs.ally_units.is_empty() || !obs.ally_buildings.is_empty();
        let lane_lat = if is_2v2 { self.side_sign * 14.0 } else { 0.0 };
        let small_map = intel.map.base_span < 220.0;
        let early_inf_floor = if is_2v2 {
            11
        } else if small_map || intel.rush_alert_level > 0.25 {
            13
        } else {
            11
        };
        if n_brk == 0 {
            self.started_pad1_save = false;
        } else if n_inf >= early_inf_floor || obs.economy.credits >= 1200.0 || (sec >= 105.0 && intel.derricks_mine >= 2) {
            self.started_pad1_save = true;
        }

        if n_brk == 0 {
            push_mandate(obs, home, enemy_home, BuildingKind::Barracks, 1, true, true, &mut mandates, ctx.reserved_credits, ctx.reserve_reason, "barracks_1");
        } else if n_brk == 1 && n_pad == 0 && n_fac == 0 && obs.economy.credits >= 1200.0
            && obs.my_buildings.iter().any(|b| b.kind == BuildingKind::Barracks && b.hp < b.max_hp * 0.52)
        {
            push_mandate(obs, home, enemy_home, BuildingKind::Barracks, 3, true, true, &mut mandates, ctx.reserved_credits, ctx.reserve_reason, "barracks_1");
        } else if n_pad == 0 && self.started_pad1_save {
            push_mandate(obs, home, enemy_home, BuildingKind::Helipad, 3, obs.economy.credits >= 1050.0, true, &mut mandates, ctx.reserved_credits, ctx.reserve_reason, "helipad_1");
        } else if n_heli == 0 {
            *ctx.reserved_credits = 550.0;
            *ctx.reserve_reason = "first_heli";
        } else if n_pad == 1 && crisis.is_none() && (n_heli >= 2 || sec >= 200.0 || obs.economy.credits >= 1100.0) {
            push_mandate(obs, home, enemy_home, BuildingKind::Helipad, 2, obs.economy.credits >= 1050.0, true, &mut mandates, ctx.reserved_credits, ctx.reserve_reason, "helipad_2");
        } else if n_pad >= 2 && n_fac == 0 && crisis.is_none() && (n_heli >= 3 || sec >= 235.0 || obs.economy.credits >= 1600.0) {
            push_mandate(obs, home, enemy_home, BuildingKind::Factory, 2, false, false, &mut mandates, ctx.reserved_credits, ctx.reserve_reason, "factory_pincer");
        }

        let brk_q = brk_queue_len(obs);
        let saving_res = *ctx.reserved_credits;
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
        let inf_in_flight = n_inf + brk_q;
        let hold_arty = crisis.is_none() && n_inf >= 12
            && should_pause_queues_for_artillery(obs, intel, *ctx.reserve_reason);

        if !queue_opening_or_engineers(obs, pid, n_brk, n_eng, n_inf, eng_cap, brk_q, saving_res, ctx.macro_intents) && n_brk > 0 {
            let want_inf = if outnumbered_early {
                (vis_enemy_inf + 2).clamp(14, 20).max(if rush_hot || crisis.is_some() { 20 } else { 0 })
            } else if rush_hot || crisis.is_some() {
                20
            } else if n_pad == 0 {
                early_inf_floor
            } else if n_fac > 0 || n_pad >= 2 {
                24
            } else {
                18
            };
            let saving_pad = n_pad == 0 && self.started_pad1_save && obs.economy.credits < 1400.0 && !rush_hot && !outnumbered_early;
            let saving_h1 = n_pad >= 1 && n_heli == 0 && obs.economy.credits < 630.0;
            let can_q_inf = (!hold_arty || outnumbered_early || obs.economy.credits >= 930.0) && match *ctx.reserve_reason {
                "helipad_2" | "factory_pincer" => credits_allow_queue(obs.economy.credits, saving_res, UnitKind::Infantry, n_inf < 11),
                _ => credits_allow_queue(obs.economy.credits, saving_res, UnitKind::Infantry, n_inf < 12 || outnumbered_early),
            };
            if inf_in_flight < want_inf && !saving_pad && !saving_h1 && can_q_inf && obs.remaining_supply() >= 1 {
                let prio = if rush_hot || outnumbered_early || n_inf < early_inf_floor { OrderPriority::MacroCritical } else { OrderPriority::MacroStandard };
                queue_at_best_building(obs, pid, BuildingKind::Barracks, UnitKind::Infantry, 2, prio, ctx.macro_intents, "sky_q_inf");
            }
        }
        let inf_first = (crisis.is_some() || rush_hot) && n_inf < 12 && obs.economy.credits < 630.0;
        let allow_heli = n_heli_total < heli_cap && !inf_first && (!hold_arty || obs.economy.credits >= 1400.0) && match *ctx.reserve_reason {
            "helipad_2" => credits_allow_queue(obs.economy.credits, saving_res, UnitKind::Helicopter, n_heli < 1),
            "factory_pincer" => credits_allow_queue(obs.economy.credits, saving_res, UnitKind::Helicopter, n_heli < 2),
            _ => credits_allow_queue_after(obs.economy.credits, 1100.0, saving_res, UnitKind::Helicopter, n_heli < 2),
        };
        if n_pad > 0 && obs.remaining_supply() >= 4 && allow_heli {
            queue_at_best_building(obs, pid, BuildingKind::Helipad, UnitKind::Helicopter, 2, OrderPriority::MacroCritical, ctx.macro_intents, "sky_q_heli");
            let pad_idle = obs.my_buildings.iter().any(|b| b.kind == BuildingKind::Helipad && b.is_complete() && b.queue_len == 0);
            if pad_idle && n_heli_total + 1 < heli_cap && *ctx.reserved_credits < 550.0 {
                *ctx.reserved_credits = 550.0;
                *ctx.reserve_reason = "heli_production";
            }
        }
        if n_fac > 0 && obs.remaining_supply() >= 3 && (!hold_arty || obs.economy.credits >= 1250.0) {
            queue_at_best_building(obs, pid, BuildingKind::Factory, UnitKind::Tank, 2, OrderPriority::MacroStandard, ctx.macro_intents, "sky_q_tank");
        }

        let stage = intel.map.axis_point(0.32, lane_lat);
        set_production_rallies(obs, pid, BuildingKind::Barracks, stage.0, stage.1, ctx.macro_intents);
        set_production_rallies(obs, pid, BuildingKind::Factory, stage.0, stage.1, ctx.macro_intents);

        let (pioneer_id, recon_id, qrf_id, assault_inf_id, wing_l, wing_r, airlift, line_id) = (
            self.pioneer_id.unwrap(), self.recon_id.unwrap(), self.qrf_id.unwrap(),
            self.assault_inf_id.unwrap(), self.wing_l_id.unwrap(), self.wing_r_id.unwrap(),
            self.airlift_id.unwrap(), self.line_id.unwrap(),
        );
        let airlift_needs_crew = n_heli >= 4 && ctx.roster.units_of(airlift).is_empty() && !intel.enemy_has_air;
        for uid in ctx.roster.unassigned_of_kind(obs, UnitKind::Engineer) {
            let to_air = airlift_needs_crew && n_eng >= 3 && ctx.roster.count_kind(obs, airlift, UnitKind::Engineer) == 0;
            ctx.roster.assign(uid, if to_air { airlift } else { pioneer_id }, obs.tick);
        }
        let qrf_want = if crisis.is_some() || rush_hot { 8 } else if n_inf >= 11 { 3 } else { 0 };
        if crisis.is_some() || rush_hot {
            ensure_qrf_transferred(obs, ctx.roster, qrf_id, &[assault_inf_id], home, 6);
        }
        let early_fog_scouts = sec < 95.0 && intel.derricks_mine + intel.derricks_neutral < 3;
        let want_recon = if crisis.is_some() || rush_hot { 0 } else if early_fog_scouts || n_pad >= 1 { 2 } else { 1 };
        for uid in ctx.roster.unassigned_of_kind(obs, UnitKind::Infantry) {
            if airlift_needs_crew && ctx.roster.count_kind(obs, airlift, UnitKind::Infantry) < 3 {
                ctx.roster.assign(uid, airlift, obs.tick);
            } else if ctx.roster.count_kind(obs, recon_id, UnitKind::Infantry) < want_recon {
                ctx.roster.assign(uid, recon_id, obs.tick);
            } else if ctx.roster.count_kind(obs, qrf_id, UnitKind::Infantry) < qrf_want {
                ctx.roster.assign(uid, qrf_id, obs.tick);
            } else {
                ctx.roster.assign(uid, assault_inf_id, obs.tick);
            }
        }
        for uid in ctx.roster.unassigned_of_kind(obs, UnitKind::Helicopter) {
            let wl = ctx.roster.count_kind(obs, wing_l, UnitKind::Helicopter);
            let wr = ctx.roster.count_kind(obs, wing_r, UnitKind::Helicopter);
            if airlift_needs_crew && ctx.roster.count_kind(obs, airlift, UnitKind::Helicopter) == 0 {
                ctx.roster.assign(uid, airlift, obs.tick);
            } else if wl < 4 || wl <= wr {
                ctx.roster.assign(uid, wing_l, obs.tick);
            } else {
                ctx.roster.assign(uid, wing_r, obs.tick);
            }
        }
        ctx.roster.assign_many(&ctx.roster.unassigned_of_kind(obs, UnitKind::Tank), line_id, obs.tick);

        let target_base = intel.primary_enemy_target(obs);
        let far_derrick = obs.oil_derricks.iter()
            .filter(|d| d.team != obs.team_id)
            .max_by(|a, b| (a.x - home.0).hypot(a.z - home.1).total_cmp(&(b.x - home.0).hypot(b.z - home.1)))
            .filter(|d| d.team == NEUTRAL_ID || intel.threat.air_danger_at(d.x, d.z) < 1.8)
            .map(|d| (d.id, (d.x, d.z)));
        let (drop_pos, derr_id) = match far_derrick {
            Some((id, pos)) => (pos, Some(id)),
            None => (intel.map.axis_point(0.92, self.side_sign * 32.0), None),
        };
        let assault_prog = ctx.roster.report(assault_inf_id).and_then(|r| r.centroid).map_or(0.0, |(x, z)| intel.map.progress_of(x, z));
        let ground_commit = (ctx.roster.count_kind(obs, assault_inf_id, UnitKind::Infantry) >= 8 || sec >= 85.0)
            && !rush_hot && !outnumbered_early;
        let (wing_l_obj, wing_l_posture, wing_r_obj, wing_r_posture, inf_obj, inf_posture) = if let Some(cpos) = crisis {
            let (i_obj, i_post) = if assault_prog < 0.52 || n_pad + n_fac == 0 {
                (Objective::DefendBase { anchor: cpos, radius: 56.0 }, Posture::MethodicalHold)
            } else {
                (Objective::AssaultTarget { pos: target_base, focus_buildings: true }, Posture::AllOutSiege)
            };
            (
                Objective::AssaultTarget { pos: cpos, focus_buildings: false }, Posture::SynchronizedCommit,
                Objective::AssaultTarget { pos: cpos, focus_buildings: false }, Posture::SynchronizedCommit,
                i_obj, i_post,
            )
        } else if ground_commit {
            (
                Objective::FlankArc { target: target_base, side: self.side_sign, standoff: 36.0 }, Posture::HarassAndKite,
                Objective::FlankArc { target: target_base, side: -self.side_sign, standoff: 36.0 }, Posture::HarassAndKite,
                Objective::AssaultTarget { pos: target_base, focus_buildings: true }, Posture::AllOutSiege,
            )
        } else {
            (
                Objective::FlankArc { target: target_base, side: self.side_sign, standoff: 36.0 }, Posture::HarassAndKite,
                Objective::FlankArc { target: target_base, side: -self.side_sign, standoff: 36.0 }, Posture::HarassAndKite,
                Objective::AssaultTarget { pos: intel.map.axis_point(if outnumbered_early { 0.22 } else { 0.38 }, lane_lat), focus_buildings: false }, Posture::MethodicalHold,
            )
        };

        ctx.roster.set_directive(pioneer_id, Directive {
            objective: Objective::Logistics { build_tasks: mandates, max_derrick_risk: 240.0, salvage_zone: Some((home.0, home.1, 64.0)), priority_derricks: Vec::new() },
            posture: Posture::MethodicalHold, sync_commit_tick: None,
        });
        ctx.roster.set_directive(recon_id, Directive { objective: Objective::ScoutFog { origin: home, dir_rad: intel.map.forward_heading(), half_arc_rad: 1.05 }, posture: Posture::StealthHold, sync_commit_tick: None });
        ctx.roster.set_directive(qrf_id, Directive { objective: Objective::DefendBase { anchor: crisis.unwrap_or(home), radius: 58.0 }, posture: Posture::MethodicalHold, sync_commit_tick: None });
        ctx.roster.set_directive(assault_inf_id, Directive { objective: inf_obj, posture: inf_posture, sync_commit_tick: None });
        ctx.roster.set_directive(wing_l, Directive { objective: wing_l_obj, posture: wing_l_posture, sync_commit_tick: None });
        ctx.roster.set_directive(wing_r, Directive { objective: wing_r_obj, posture: wing_r_posture, sync_commit_tick: None });
        ctx.roster.set_directive(airlift, Directive { objective: Objective::AirliftRaid { pickup_near: home, drop_zone: drop_pos, target_derrick_id: derr_id }, posture: Posture::HarassAndKite, sync_commit_tick: None });
        ctx.roster.set_directive(line_id, Directive { objective: Objective::AssaultTarget { pos: crisis.unwrap_or(target_base), focus_buildings: crisis.is_none() }, posture: Posture::SynchronizedCommit, sync_commit_tick: None });

        if crisis.is_some() || rush_hot {
            maybe_emit_team_ping(obs, pid, MapPingKind::Defend, home.0, home.1, ctx.macro_intents);
            if crisis.is_some() {
                *ctx.phase_note = Some(("home_defense", "gunship pack sweeping attackers off base".into()));
            }
        } else if n_heli >= 2 {
            maybe_emit_team_ping(obs, pid, MapPingKind::Attack, target_base.0, target_base.1, ctx.macro_intents);
            if obs.tick.is_multiple_of(300) {
                *ctx.phase_note = Some(("skyfall_raid", format!("{n_heli} gunships raiding flanks with ground push")));
            }
        }
    }

    fn adjudicate_support_requests(
        &mut self, ctx: &mut SupportAdjudicationContext<'_>, requests: &[SupportRequest],
    ) -> Vec<(SupportRequest, SupportDecision)> {
        adjudicate_with_ledger(ctx, requests, false, 0.85)
    }
}
