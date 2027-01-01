//! `SkyfallGeneral` (Plan `"skyfall"`): Fast Helipad gunship pack, timed Helipad #2 + Factory
//! follow-up, forward `TrenchSiegeLieutenant` ground co-push, airlift raids, and home recall.

use rts_sim::types::{BuildingKind, MapPingKind, UnitKind, NEUTRAL_ID};

use crate::competitors::carbon_med::generals::credit_ledger::{
    adjudicate_with_ledger, ally_recent_attack_ping, brk_queue_len, count_live_units,
    count_my_buildings, count_my_units_and_queued, credits_allow_queue, credits_allow_queue_after,
    ensure_qrf_transferred, home_defense_crisis, maybe_emit_team_ping, push_mandate,
    queue_at_best_building, queue_opening_or_engineers, set_production_rallies,
    should_pause_queues_for_artillery,
};
use crate::competitors::carbon_med::interface::{
    BuildMandate, Directive, General, GeneralContext, LieutenantId, MissionStatus, Objective,
    OrderPriority, Posture, SupportAdjudicationContext, SupportDecision, SupportRequest,
};
use crate::competitors::carbon_med::lieutenants::{
    airlift_drop::AirliftDropLieutenant, armored_line::ArmoredLineLieutenant,
    flank_raider::FlankRaiderLieutenant, gunship_wing::GunshipWingLieutenant,
    pioneer::PioneerLieutenant, qrf_defense::QrfDefenseLieutenant,
    recon_ambush::ReconAmbushLieutenant, trench_siege::TrenchSiegeLieutenant,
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
    flank_id: Option<LieutenantId>,
    side_sign: f32,
    started_pad1_save: bool,
    wave_active: bool,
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
        self.flank_id = Some(ctx.roster.spawn(Box::new(FlankRaiderLieutenant::new()), Directive::default()));
    }

    /// Issues construction mandates and balanced combined-arms queues for Skyfall.
    fn run_macro(&mut self, ctx: &mut GeneralContext<'_>, crisis: Option<(f32, f32)>, is_2v2: bool, lane_lat: f32) -> Vec<BuildMandate> {
        let (obs, intel, pid) = (ctx.obs, ctx.intel, ctx.player_id);
        let (home, enemy_home) = (intel.map.home, intel.map.enemy_home);
        let (n_brk, n_pad, n_fac) = (
            count_my_buildings(obs, BuildingKind::Barracks),
            count_my_buildings(obs, BuildingKind::Helipad),
            count_my_buildings(obs, BuildingKind::Factory),
        );
        let (n_eng, n_inf, n_heli, n_tank) = (
            count_live_units(obs, UnitKind::Engineer),
            count_live_units(obs, UnitKind::Infantry),
            count_live_units(obs, UnitKind::Helicopter),
            count_live_units(obs, UnitKind::Tank),
        );
        let n_heli_total = count_my_units_and_queued(obs, UnitKind::Helicopter);
        let n_tank_total = count_my_units_and_queued(obs, UnitKind::Tank);
        let vis_enemy_inf = obs.enemy_units.iter().filter(|e| e.kind == UnitKind::Infantry).count();
        let outnumbered_early = n_pad == 0 && vis_enemy_inf >= n_inf + 2;
        let heli_cap = if is_2v2 {
            if n_fac == 0 { 5 } else { 8 }
        } else if n_fac == 0 {
            3
        } else if intel.enemy_inf_peak >= 18 && !intel.enemy_has_air {
            5
        } else {
            6
        };
        let sec = obs.tick as f32 / 20.0;
        let rush_hot = intel.rush_alert_level > 0.35;
        let early_inf_floor = if is_2v2 { 11 } else if intel.map.base_span < 220.0 || intel.rush_alert_level > 0.25 { 13 } else { 11 };

        if n_brk == 0 {
            self.started_pad1_save = false;
            self.wave_active = false;
        } else if n_inf >= early_inf_floor || obs.economy.credits >= 1200.0 || (sec >= 105.0 && intel.derricks_mine >= 2) {
            self.started_pad1_save = true;
        }

        let mut mandates = Vec::new();
        *ctx.reserved_credits = 0.0;
        *ctx.reserve_reason = "";

        if n_brk == 0 {
            push_mandate(obs, home, enemy_home, BuildingKind::Barracks, 1, true, true, &mut mandates, ctx.reserved_credits, ctx.reserve_reason, "barracks_1");
        } else if n_brk == 1 && n_pad == 0 && n_fac == 0 && obs.economy.credits >= 1200.0
            && obs.my_buildings.iter().any(|b| b.kind == BuildingKind::Barracks && b.hp < b.max_hp * 0.52)
        {
            push_mandate(obs, home, enemy_home, BuildingKind::Barracks, 3, true, true, &mut mandates, ctx.reserved_credits, ctx.reserve_reason, "barracks_1");
        } else if n_pad == 0 && self.started_pad1_save {
            push_mandate(obs, home, enemy_home, BuildingKind::Helipad, 3, obs.economy.credits >= 1050.0, true, &mut mandates, ctx.reserved_credits, ctx.reserve_reason, "helipad_1");
        } else if n_heli == 0 && (is_2v2 || n_heli_total == 0) {
            *ctx.reserved_credits = 550.0;
            *ctx.reserve_reason = "first_heli";
        } else if is_2v2 && n_pad == 1 && crisis.is_none() && (n_heli >= 2 || sec >= 200.0 || obs.economy.credits >= 1100.0) {
            push_mandate(obs, home, enemy_home, BuildingKind::Helipad, 2, obs.economy.credits >= 1050.0, true, &mut mandates, ctx.reserved_credits, ctx.reserve_reason, "helipad_2");
        } else if is_2v2 && n_pad >= 2 && n_fac == 0 && crisis.is_none() && (n_heli >= 3 || sec >= 235.0 || obs.economy.credits >= 1600.0) {
            push_mandate(obs, home, enemy_home, BuildingKind::Factory, 2, false, false, &mut mandates, ctx.reserved_credits, ctx.reserve_reason, "factory_pincer");
        } else if !is_2v2 && n_pad >= 1 && n_fac == 0 && crisis.is_none() && (n_heli_total >= 2 || sec >= 195.0 || obs.economy.credits >= 1450.0) {
            push_mandate(obs, home, enemy_home, BuildingKind::Factory, 3, obs.economy.credits >= 1350.0, obs.economy.credits >= 1750.0, &mut mandates, ctx.reserved_credits, ctx.reserve_reason, "factory_pincer");
        } else if !is_2v2 && n_fac >= 1 && n_pad == 1 && crisis.is_none() && (n_tank >= 3 || obs.economy.credits >= 1550.0) {
            push_mandate(obs, home, enemy_home, BuildingKind::Helipad, 2, obs.economy.credits >= 1050.0, false, &mut mandates, ctx.reserved_credits, ctx.reserve_reason, "helipad_2");
        } else if !is_2v2 && n_fac == 1 && n_pad >= 2 && crisis.is_none() && obs.remaining_supply() >= 18
            && (obs.economy.credits >= 2100.0 || (intel.derricks_mine >= 4 && n_tank >= 4 && obs.economy.credits >= 1650.0))
        {
            push_mandate(obs, home, enemy_home, BuildingKind::Factory, 2, obs.economy.credits >= 1550.0, false, &mut mandates, ctx.reserved_credits, ctx.reserve_reason, "factory_2");
        }

        let air_short = n_pad > 0 && n_heli_total < if is_2v2 { heli_cap } else { 3 } && n_heli_total < heli_cap;
        let fac_idle = obs.my_buildings.iter().any(|b| b.kind == BuildingKind::Factory && b.is_complete() && b.queue_len == 0) && obs.remaining_supply() >= 3;
        let pad_idle = obs.my_buildings.iter().any(|b| b.kind == BuildingKind::Helipad && b.is_complete() && b.queue_len == 0) && obs.remaining_supply() >= 4;
        if !is_2v2 && *ctx.reserved_credits == 0.0 {
            if air_short && pad_idle {
                *ctx.reserved_credits = 550.0;
                *ctx.reserve_reason = "heli_production";
            } else if fac_idle && (n_tank_total < 4 || n_tank_total <= n_heli_total + 1 || n_heli_total >= heli_cap) {
                *ctx.reserved_credits = 400.0;
                *ctx.reserve_reason = "tank_production";
            } else if pad_idle && n_heli_total < heli_cap {
                *ctx.reserved_credits = 550.0;
                *ctx.reserve_reason = "heli_production";
            }
        }

        let brk_q = brk_queue_len(obs);
        let saving_res = *ctx.reserved_credits;
        let home_danger = intel.threat.local_enemy_danger(obs, home.0, home.1, 48.0);
        let eng_cap = if sec > 180.0 && home_danger > 180.0 { 2 }
            else if sec > 210.0 && obs.visible_scrap.len() >= 4 && home_danger < 120.0 { 6 }
            else if sec > 160.0 && (intel.derricks_mine >= 2 || obs.visible_scrap.len() >= 2) && home_danger < 120.0 { 5 }
            else if sec > 125.0 { 4 } else { 3 };
        let inf_in_flight = n_inf + brk_q;
        let lock_fac_save = !is_2v2 && *ctx.reserve_reason == "factory_pincer" && obs.economy.credits >= 900.0;
        let hold_arty = crisis.is_none() && n_inf >= 12 && !lock_fac_save
            && should_pause_queues_for_artillery(obs, intel, *ctx.reserve_reason);

        if !queue_opening_or_engineers(obs, pid, n_brk, n_eng, n_inf, eng_cap, brk_q, saving_res, ctx.macro_intents) && n_brk > 0 {
            let want_inf = if outnumbered_early {
                (vis_enemy_inf + 2).clamp(14, 20).max(if rush_hot || crisis.is_some() { 20 } else { 0 })
            } else if rush_hot || crisis.is_some() { 20 }
            else if n_pad == 0 { early_inf_floor }
            else if n_fac > 0 || (is_2v2 && n_pad >= 2) { 24 }
            else if is_2v2 { 18 } else { 16 };
            let saving_pad = n_pad == 0 && self.started_pad1_save && obs.economy.credits < 1400.0 && !rush_hot && !outnumbered_early && (is_2v2 || crisis.is_none());
            let saving_h1 = n_pad >= 1 && (if is_2v2 { n_heli == 0 } else { n_heli_total == 0 }) && obs.economy.credits < 630.0 && (is_2v2 || crisis.is_none());
            let can_q_inf = (!hold_arty || outnumbered_early || obs.economy.credits >= 930.0) && match *ctx.reserve_reason {
                "factory_pincer" | "helipad_2" | "factory_2" => credits_allow_queue(obs.economy.credits, saving_res, UnitKind::Infantry, n_inf < if is_2v2 { 11 } else { 12 } || (!is_2v2 && crisis.is_some())),
                _ => credits_allow_queue(obs.economy.credits, saving_res, UnitKind::Infantry, n_inf < if is_2v2 { 12 } else { 11 } || outnumbered_early),
            };
            if inf_in_flight < want_inf && !saving_pad && !saving_h1 && can_q_inf && obs.remaining_supply() >= 1 {
                let prio = if rush_hot || outnumbered_early || n_inf < early_inf_floor { OrderPriority::MacroCritical } else { OrderPriority::MacroStandard };
                queue_at_best_building(obs, pid, BuildingKind::Barracks, UnitKind::Infantry, 2, prio, ctx.macro_intents, "sky_q_inf");
            }
        }
        let inf_first = (crisis.is_some() || rush_hot) && n_inf < 12 && obs.economy.credits < 630.0;
        let allow_heli = n_heli_total < heli_cap && !inf_first && (!hold_arty || obs.economy.credits >= 1400.0) && if is_2v2 {
            match *ctx.reserve_reason {
                "helipad_2" => credits_allow_queue(obs.economy.credits, saving_res, UnitKind::Helicopter, n_heli < 1),
                "factory_pincer" => credits_allow_queue(obs.economy.credits, saving_res, UnitKind::Helicopter, n_heli < 2),
                _ => credits_allow_queue_after(obs.economy.credits, 1100.0, saving_res, UnitKind::Helicopter, n_heli < 2),
            }
        } else {
            match *ctx.reserve_reason {
                "factory_pincer" => credits_allow_queue(obs.economy.credits, saving_res, UnitKind::Helicopter, n_heli_total < 2),
                "helipad_2" | "factory_2" => credits_allow_queue(obs.economy.credits, saving_res, UnitKind::Helicopter, n_heli < 2),
                "tank_production" => credits_allow_queue(obs.economy.credits, saving_res, UnitKind::Helicopter, false),
                _ => credits_allow_queue_after(obs.economy.credits, 1100.0, saving_res, UnitKind::Helicopter, air_short),
            }
        };
        if n_pad > 0 && obs.remaining_supply() >= 4 && allow_heli {
            let max_hq = if !is_2v2 && n_fac > 0 && n_tank_total < 4 { 1 } else { 2 };
            queue_at_best_building(obs, pid, BuildingKind::Helipad, UnitKind::Helicopter, max_hq, OrderPriority::MacroCritical, ctx.macro_intents, "sky_q_heli");
            if is_2v2 && pad_idle && n_heli_total + 1 < heli_cap && *ctx.reserved_credits < 550.0 {
                *ctx.reserved_credits = 550.0;
                *ctx.reserve_reason = "heli_production";
            }
        }
        if is_2v2 {
            if n_fac > 0 && obs.remaining_supply() >= 3 && (!hold_arty || obs.economy.credits >= 1250.0) {
                queue_at_best_building(obs, pid, BuildingKind::Factory, UnitKind::Tank, 2, OrderPriority::MacroStandard, ctx.macro_intents, "sky_q_tank");
            }
        } else {
            let allow_tank = if fac_idle && !air_short && *ctx.reserve_reason != "barracks_1" {
                true
            } else {
                (!hold_arty || obs.economy.credits >= 1250.0)
                    && credits_allow_queue(obs.economy.credits, saving_res, UnitKind::Tank, n_tank == 0 && !air_short)
            };
            if n_fac > 0 && obs.remaining_supply() >= 3 && allow_tank {
                let max_tq = if saving_res > 400.0 || hold_arty || air_short { 1 } else { 2 };
                queue_at_best_building(obs, pid, BuildingKind::Factory, UnitKind::Tank, max_tq, OrderPriority::MacroCritical, ctx.macro_intents, "sky_q_tank");
            }
        }

        let stage = intel.map.axis_point(0.32, lane_lat);
        set_production_rallies(obs, pid, BuildingKind::Barracks, stage.0, stage.1, ctx.macro_intents);
        set_production_rallies(obs, pid, BuildingKind::Factory, stage.0, stage.1, ctx.macro_intents);
        mandates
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
        let crisis = home_defense_crisis(ctx.obs);
        let is_2v2 = !ctx.obs.ally_units.is_empty() || !ctx.obs.ally_buildings.is_empty();
        let lane_lat = if is_2v2 { self.side_sign * 14.0 } else { 0.0 };
        let mandates = self.run_macro(ctx, crisis, is_2v2, lane_lat);

        let (obs, intel, pid) = (ctx.obs, ctx.intel, ctx.player_id);
        let home = intel.map.home;
        let (n_pad, n_fac) = (count_my_buildings(obs, BuildingKind::Helipad), count_my_buildings(obs, BuildingKind::Factory));
        let (n_eng, n_inf, n_heli, n_tank) = (
            count_live_units(obs, UnitKind::Engineer), count_live_units(obs, UnitKind::Infantry),
            count_live_units(obs, UnitKind::Helicopter), count_live_units(obs, UnitKind::Tank),
        );
        let outnumbered_early = n_pad == 0 && obs.enemy_units.iter().filter(|e| e.kind == UnitKind::Infantry).count() >= n_inf + 2;
        let sec = obs.tick as f32 / 20.0;
        let rush_hot = intel.rush_alert_level > 0.35;
        let finish = intel.finishing_blow && crisis.is_none();

        let (pioneer_id, recon_id, qrf_id, assault_inf_id, wing_l, wing_r, airlift, line_id, flank_id) = (
            self.pioneer_id.unwrap(), self.recon_id.unwrap(), self.qrf_id.unwrap(),
            self.assault_inf_id.unwrap(), self.wing_l_id.unwrap(), self.wing_r_id.unwrap(),
            self.airlift_id.unwrap(), self.line_id.unwrap(), self.flank_id.unwrap(),
        );
        if !is_2v2 && ctx.roster.report(airlift).is_some_and(|r| r.status == MissionStatus::Completed) {
            let air_units: Vec<u32> = ctx.roster.units_of(airlift).to_vec();
            for uid in air_units {
                if let Some(u) = obs.my_units.iter().find(|u| u.id == uid) {
                    if u.kind == UnitKind::Helicopter && u.passengers == 0 {
                        let dst = if ctx.roster.count_kind(obs, wing_l, UnitKind::Helicopter) < 4 { wing_l } else { wing_r };
                        ctx.roster.assign(uid, dst, obs.tick);
                    } else if finish && u.kind == UnitKind::Infantry && !u.is_docked() {
                        ctx.roster.assign(uid, assault_inf_id, obs.tick);
                    }
                }
            }
        }
        let airlift_needs_crew = n_heli >= 4 && ctx.roster.units_of(airlift).is_empty() && !intel.enemy_has_air && !finish;
        for uid in ctx.roster.unassigned_of_kind(obs, UnitKind::Engineer) {
            let to_air = airlift_needs_crew && n_eng >= 3 && ctx.roster.count_kind(obs, airlift, UnitKind::Engineer) == 0;
            ctx.roster.assign(uid, if to_air { airlift } else { pioneer_id }, obs.tick);
        }
        let qrf_want = if crisis.is_some() || rush_hot { 8 } else if finish { 0 } else if n_inf >= 11 { 3 } else { 0 };
        if crisis.is_some() || rush_hot {
            ensure_qrf_transferred(obs, ctx.roster, qrf_id, &[assault_inf_id], home, 6);
        }
        let early_fog_scouts = sec < 95.0 && intel.derricks_mine + intel.derricks_neutral < 3;
        let want_recon = if crisis.is_some() || rush_hot { 0 } else if !is_2v2 && n_tank >= 2 { 3 } else if early_fog_scouts || n_pad >= 1 { 2 } else { 1 };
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
        let ground_crisis = crisis.filter(|&(cx, cz)| {
            obs.enemy_units.iter().any(|e| !e.kind.is_air() && e.kind != UnitKind::Engineer && (e.x - cx).hypot(e.z - cz) <= 50.0)
        });
        for uid in ctx.roster.unassigned_of_kind(obs, UnitKind::Tank) {
            let line_n = ctx.roster.count_kind(obs, line_id, UnitKind::Tank);
            let flank_n = ctx.roster.count_kind(obs, flank_id, UnitKind::Tank);
            let to_flank = !is_2v2 && ground_crisis.is_none() && !finish && n_tank >= 5 && line_n >= 4 && flank_n < 2;
            ctx.roster.assign(uid, if to_flank { flank_id } else { line_id }, obs.tick);
        }

        let raw_target = intel.primary_enemy_target(obs);
        let ally_ping = ally_recent_attack_ping(obs, pid);
        if ground_crisis.is_some() || n_tank == 0 {
            self.wave_active = false;
        } else if finish || n_tank >= 3 || (n_tank >= 2 && (n_heli >= 3 || ally_ping.is_some())) {
            self.wave_active = true;
        }
        let target_base = ally_ping.filter(|_| self.wave_active || finish).unwrap_or(raw_target);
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
        let ground_commit = finish || ((ctx.roster.count_kind(obs, assault_inf_id, UnitKind::Infantry) >= 8 || sec >= 85.0)
            && !rush_hot && !outnumbered_early);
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
        } else if finish {
            (
                Objective::AssaultTarget { pos: target_base, focus_buildings: true }, Posture::AllOutSiege,
                Objective::AssaultTarget { pos: target_base, focus_buildings: true }, Posture::AllOutSiege,
                Objective::AssaultTarget { pos: target_base, focus_buildings: true }, Posture::AllOutSiege,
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
        let (line_obj, line_posture) = if is_2v2 {
            (Objective::AssaultTarget { pos: crisis.unwrap_or(raw_target), focus_buildings: crisis.is_none() }, Posture::SynchronizedCommit)
        } else if let Some(gc) = ground_crisis {
            (Objective::AssaultTarget { pos: gc, focus_buildings: false }, Posture::SynchronizedCommit)
        } else if self.wave_active {
            (Objective::AssaultTarget { pos: target_base, focus_buildings: true }, Posture::SynchronizedCommit)
        } else {
            (Objective::AssaultTarget { pos: intel.map.axis_point(0.44, lane_lat), focus_buildings: false }, Posture::MethodicalHold)
        };
        let (flank_obj, flank_posture) = match ground_crisis {
            Some(gc) => (Objective::AssaultTarget { pos: gc, focus_buildings: false }, Posture::SynchronizedCommit),
            None if finish => (Objective::AssaultTarget { pos: target_base, focus_buildings: true }, Posture::SynchronizedCommit),
            None => (Objective::FlankArc { target: target_base, side: -self.side_sign, standoff: 36.0 }, if self.wave_active { Posture::SynchronizedCommit } else { Posture::HarassAndKite }),
        };
        let screen_center = ctx.roster.report(line_id).and_then(|r| r.centroid).unwrap_or_else(|| intel.map.axis_point(0.44, lane_lat));
        let threat_dir = crisis.or_else(|| {
            obs.enemy_units.iter().filter(|e| e.kind != UnitKind::Engineer)
                .min_by(|a, b| (a.x - screen_center.0).hypot(a.z - screen_center.1).total_cmp(&(b.x - screen_center.0).hypot(b.z - screen_center.1)))
                .map(|e| (e.x, e.z))
        }).unwrap_or(target_base);
        let screen_facing = (threat_dir.1 - screen_center.1).atan2(threat_dir.0 - screen_center.0);
        let recon_obj = if is_2v2 || (n_fac == 0 && n_tank == 0) {
            Objective::ScoutFog { origin: home, dir_rad: intel.map.forward_heading(), half_arc_rad: 1.05 }
        } else {
            Objective::ScreenLine { center: screen_center, facing: screen_facing, depth_ahead: ctx.params.spotter_screen_depth, width: 46.0 }
        };

        let salv = if is_2v2 { (home.0, home.1, 64.0) } else { (screen_center.0, screen_center.1, 48.0) };
        ctx.roster.set_directive(pioneer_id, Directive {
            objective: Objective::Logistics { build_tasks: mandates, max_derrick_risk: 240.0, salvage_zone: Some(salv), priority_derricks: Vec::new() },
            posture: Posture::MethodicalHold, sync_commit_tick: None,
        });
        ctx.roster.set_directive(recon_id, Directive { objective: recon_obj, posture: Posture::StealthHold, sync_commit_tick: None });
        ctx.roster.set_directive(qrf_id, Directive { objective: Objective::DefendBase { anchor: crisis.unwrap_or(home), radius: 58.0 }, posture: Posture::MethodicalHold, sync_commit_tick: None });
        ctx.roster.set_directive(assault_inf_id, Directive { objective: inf_obj, posture: inf_posture, sync_commit_tick: None });
        ctx.roster.set_directive(wing_l, Directive { objective: wing_l_obj, posture: wing_l_posture, sync_commit_tick: None });
        ctx.roster.set_directive(wing_r, Directive { objective: wing_r_obj, posture: wing_r_posture, sync_commit_tick: None });
        ctx.roster.set_directive(airlift, Directive { objective: Objective::AirliftRaid { pickup_near: home, drop_zone: drop_pos, target_derrick_id: derr_id }, posture: Posture::HarassAndKite, sync_commit_tick: None });
        ctx.roster.set_directive(line_id, Directive { objective: line_obj, posture: line_posture, sync_commit_tick: None });
        ctx.roster.set_directive(flank_id, Directive { objective: flank_obj, posture: flank_posture, sync_commit_tick: None });

        if crisis.is_some() || rush_hot {
            maybe_emit_team_ping(obs, pid, MapPingKind::Defend, home.0, home.1, ctx.macro_intents);
            if crisis.is_some() {
                *ctx.phase_note = Some(("home_defense", "gunship pack sweeping attackers off base".into()));
            }
        } else if finish {
            maybe_emit_team_ping(obs, pid, MapPingKind::Attack, target_base.0, target_base.1, ctx.macro_intents);
            if obs.tick.is_multiple_of(300) {
                *ctx.phase_note = Some(("finishing_blow", format!("power {:.0} vs {:.0} finishing last building", intel.my_power, intel.known_enemy_power)));
            }
        } else if n_heli >= 2 || self.wave_active {
            maybe_emit_team_ping(obs, pid, MapPingKind::Attack, target_base.0, target_base.1, ctx.macro_intents);
            if obs.tick.is_multiple_of(300) {
                *ctx.phase_note = Some(("skyfall_raid", format!("{n_heli} gunships and {n_tank} tanks pressing flanks")));
            }
        }
    }

    fn adjudicate_support_requests(
        &mut self, ctx: &mut SupportAdjudicationContext<'_>, requests: &[SupportRequest],
    ) -> Vec<(SupportRequest, SupportDecision)> {
        let is_2v2 = !ctx.obs.ally_units.is_empty() || !ctx.obs.ally_buildings.is_empty();
        if !is_2v2 && ctx.reserve_reason == "factory_pincer" && ctx.available_credits >= 900.0 && ctx.available_credits < 2850.0 {
            let mut out = Vec::with_capacity(requests.len());
            let mut keep = Vec::new();
            for r in requests {
                if matches!(r, SupportRequest::Artillery { urgency, .. } if *urgency < 0.94) {
                    out.push((r.clone(), SupportDecision::DeclinedCreditsReserved { needed_for: ctx.reserve_reason }));
                } else {
                    keep.push(r.clone());
                }
            }
            out.extend(adjudicate_with_ledger(ctx, &keep, false, 0.85));
            return out;
        }
        adjudicate_with_ledger(ctx, requests, false, 0.85)
    }
}
