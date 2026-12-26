//! Strategic enemy intel assessment, Artillery target scoring, and Lanchester wave commitment.

use std::collections::BTreeSet;

use rts_sim::types::{is_pos_in_smoke, BuildingKind, FowState, UnitKind, NEUTRAL_ID};

use crate::narrator::WaveCall;
use crate::observe::{BotObservation, ObservedUnit};
use super::genes::Params;
use super::helpers::{count_kind, dist, dist_sq, has_complete, hp_frac, in_r, in_r_le, min_score, team_bldgs, team_units};
use super::state::TacticalMemory;

impl TacticalMemory {
    pub(super) fn refresh_artillery_target(&mut self, obs: &BotObservation<'_>) {
        if !has_complete(obs, BuildingKind::Factory) || obs.economy.artillery_cooldown_sec > 2.0 {
            self.pending_artillery_target = None;
            self.artillery_reserve_start_tick = None;
            return;
        }

        let mut candidates: Vec<(f32, f32)> = Vec::new();
        for eb in &obs.enemy_buildings {
            if eb.kind.is_production() && obs.fow_at(eb.x, eb.z) == FowState::Visible { candidates.push((eb.x, eb.z)); }
        }
        for c in &obs.civilian_buildings {
            if c.team != obs.team_id && self.contested_civ_buildings.contains_key(&c.id) && obs.fow_at(c.x, c.z) == FowState::Visible {
                candidates.push((c.x, c.z));
            }
        }
        for e in &obs.enemy_units {
            if matches!(e.kind, UnitKind::Infantry | UnitKind::Tank)
                && (e.is_fortified() || e.is_garrisoned() || !e.is_moving())
                && obs.fow_at(e.x, e.z) == FowState::Visible
                && !candidates.iter().any(|&(cx, cz)| in_r(cx, cz, e.x, e.z, 7.5))
            {
                candidates.push((e.x, e.z));
            }
        }

        let mut best: Option<(f32, f32, f32)> = None;
        for (cx, cz) in candidates {
            if team_units(obs).any(|u| !u.is_docked() && in_r(u.x, u.z, cx, cz, 17.5))
                || team_bldgs(obs).any(|b| in_r(b.x, b.z, cx, cz, 18.5))
            {
                continue;
            }
            let (mut score, mut fort_inf, mut static_tanks, mut prod_bldgs) = (0.0_f32, 0usize, 0usize, 0usize);
            for eb in &obs.enemy_buildings {
                if eb.kind.is_production() && in_r_le(eb.x, eb.z, cx, cz, 14.5) {
                    let hp_bonus = if eb.hp < eb.max_hp * 0.45 { 1.15 } else { 1.0 };
                    score += match eb.kind { BuildingKind::Factory => 360.0, BuildingKind::Helipad => 310.0, _ => 250.0 } * hp_bonus;
                    prod_bldgs += 1;
                }
            }
            for c in &obs.civilian_buildings {
                if c.team != obs.team_id && self.contested_civ_buildings.contains_key(&c.id) && in_r_le(c.x, c.z, cx, cz, 13.5) {
                    score += 240.0;
                }
            }
            for e in &obs.enemy_units {
                if !in_r_le(e.x, e.z, cx, cz, 14.0) { continue; }
                match e.kind {
                    UnitKind::Infantry if e.is_fortified() || e.is_garrisoned() => { score += 185.0; fort_inf += 1; }
                    UnitKind::Infantry => score += if !e.is_moving() { 105.0 } else { 55.0 },
                    UnitKind::Tank if !e.is_moving() || is_pos_in_smoke(&obs.smoke_clouds, e.x, e.z) => { score += 240.0; static_tanks += 1; }
                    UnitKind::Tank => score += 110.0,
                    UnitKind::Engineer => score += if e.is_working() { 150.0 } else { 85.0 },
                    UnitKind::Helicopter => {}
                }
            }
            if prod_bldgs >= 2 { score += 180.0; }
            if fort_inf >= 4 { score += 140.0; }
            if static_tanks >= 3 { score += 120.0; }

            let min_sc = if obs.economy.credits >= 980.0 { 460.0 } else { 540.0 };
            if score >= min_sc && best.is_none_or(|b| score > b.2) { best = Some((cx, cz, score)); }
        }

        self.pending_artillery_target = best;
        let alive_tanks = obs.my_units.iter().filter(|u| u.kind == UnitKind::Tank && !u.is_docked()).count();
        let team_tanks = alive_tanks + obs.ally_units.iter().filter(|u| u.kind == UnitKind::Tank && !u.is_docked()).count();
        let enough = count_kind(&obs.my_units, UnitKind::Infantry) >= 4
            && ((alive_tanks >= 9 && !self.is_2v2()) || (self.is_2v2() && alive_tanks >= 6 && team_tanks >= 14));
        if best.is_some_and(|(_, _, sc)| obs.economy.credits >= 380.0 && enough && sc >= 580.0)
            && !self.intel.own_under_attack
            && obs.economy.artillery_cooldown_sec <= 0.0
        {
            let start = *self.artillery_reserve_start_tick.get_or_insert(obs.tick);
            if obs.tick.saturating_sub(start) > 420 { self.artillery_reserve_start_tick = None; }
        } else {
            self.artillery_reserve_start_tick = None;
        }
    }

    pub(super) fn update_enemy_intel(&mut self, obs: &BotObservation<'_>) {
        let (mut vis_inf, mut inf_near, mut inf_on_our_half) = (0usize, 0usize, 0usize);
        let (mut tanks_near, mut air_near, mut ally_threat) = (0usize, 0usize, false);
        let (hx, hz) = self.home(obs);
        let (ox, oz) = self.mirrored_enemy_corner(obs);

        for e in &obs.enemy_units {
            match e.kind {
                UnitKind::Infantry => {
                    vis_inf += 1;
                    self.recent_enemy_inf_seen.insert(e.id, obs.tick);
                    if dist(hx, hz, e.x, e.z) + 8.0 < dist(ox, oz, e.x, e.z) { inf_on_our_half += 1; }
                }
                UnitKind::Tank => self.intel.enemy_has_armor = true,
                UnitKind::Helicopter => self.intel.enemy_has_air = true,
                UnitKind::Engineer => { self.recent_enemy_eng_seen.insert(e.id, obs.tick); }
            }
            let r = if e.kind == UnitKind::Tank { 58.0 } else if e.kind.is_air() { 54.0 } else { 48.0 };
            if obs.my_buildings.iter().any(|b| in_r(e.x, e.z, b.x, b.z, r)) {
                match e.kind {
                    UnitKind::Infantry => inf_near += 1,
                    UnitKind::Tank => tanks_near += 1,
                    UnitKind::Helicopter => air_near += 1,
                    UnitKind::Engineer => {}
                }
            }
            if !ally_threat && obs.ally_buildings.iter().any(|b| b.kind.is_production() && in_r(e.x, e.z, b.x, b.z, 46.0)) {
                ally_threat = true;
            }
        }
        for eb in &obs.enemy_buildings {
            match eb.kind {
                BuildingKind::Factory => self.intel.enemy_has_armor = true,
                BuildingKind::Helipad => self.intel.enemy_has_air = true,
                _ => {}
            }
        }

        self.recent_enemy_inf_seen.retain(|_, t| obs.tick.saturating_sub(*t) <= 500);
        self.recent_enemy_eng_seen.retain(|_, t| obs.tick.saturating_sub(*t) <= 500);
        let (recent_inf, recent_eng) = (self.recent_enemy_inf_seen.len().max(vis_inf), self.recent_enemy_eng_seen.len());
        self.intel.enemy_inf_peak = self.intel.enemy_inf_peak.max(recent_inf);

        let ts = self.team_size().max(1);
        let half_thresh = 7 * ts;
        self.intel.enemy_rush_advancing = !has_complete(obs, BuildingKind::Factory)
            && !self.intel.enemy_has_armor
            && obs.tick < 4400
            && (inf_near >= 4 * ts || (inf_on_our_half >= half_thresh && obs.tick < 3400));
        if !self.intel.enemy_has_armor
            && obs.tick < 4800
            && ((obs.tick < 2400 && recent_inf >= 8 * ts && recent_eng <= ts)
                || (obs.tick < 2400 && recent_inf >= 10 * ts)
                || recent_inf >= 11 * ts
                || inf_near >= 5 * ts
                || inf_on_our_half >= half_thresh)
        {
            self.intel.enemy_inf_rush = true;
        }
        if self.intel.enemy_inf_rush {
            let my_inf = count_kind(&obs.my_units, UnitKind::Infantry);
            let small_map = obs.map_width.min(obs.map_height) <= 210;
            let (peak_pp, near_pp) = (self.intel.enemy_inf_peak.div_ceil(ts), inf_near.div_ceil(ts));
            let stage1_wall = if peak_pp >= 10 { ((peak_pp * 2 / 3) + 2).clamp(10, 13) } else if self.is_2v2() { 7 } else if small_map { 9 } else { 8 };
            let barracks_ok = obs.my_buildings.iter().any(|b| b.kind == BuildingKind::Barracks && b.is_complete() && b.hp > b.max_hp * 0.55);
            if self.intel.enemy_has_armor {
                self.intel.rush_repelled = true;
            } else if self.intel.enemy_rush_advancing && (my_inf < if self.is_2v2() { 9 } else { 12 } || near_pp >= 10) && obs.tick < 4400 {
                self.intel.rush_repelled = false;
            } else if (!self.intel.enemy_rush_advancing && inf_near == 0 && my_inf >= stage1_wall)
                || (my_inf >= if self.is_2v2() { 10 } else { 13 } && near_pp < 9 && barracks_ok && obs.economy.credits >= 1400.0)
                || (obs.tick >= 3800 && near_pp < 6 && my_inf >= 8 && barracks_ok)
                || (obs.tick >= 3400 && inf_near == 0 && my_inf >= 8)
            {
                self.intel.rush_repelled = true;
            }
        }

        self.intel.enemy_inf_near_base = inf_near;
        self.intel.enemy_tanks_near_base = tanks_near;
        self.intel.enemy_air_near_base = air_near;
        self.intel.enemy_total_near_base = inf_near + tanks_near + air_near;
        self.intel.own_under_attack = self.intel.enemy_total_near_base > 0;
        self.intel.ally_under_attack = ally_threat;
        self.intel.own_bldg_taking_heavy_dmg = obs.my_buildings.iter().any(|b| b.is_complete() && b.hp < b.max_hp * 0.72);
        self.intel.has_unowned_derrick = obs.oil_derricks.iter().any(|d| d.team != obs.team_id);
        self.intel.owned_derricks = obs.oil_derricks.iter().filter(|d| d.team == obs.team_id).count();
        self.intel.enemy_capturing_derrick = min_score(
            obs.oil_derricks.iter().filter(|d| d.is_capturing() && d.garrison_count != obs.team_id && d.garrison_count != NEUTRAL_ID),
            |d| dist_sq(hx, hz, d.x, d.z),
        ).map(|d| (d.x, d.z));
    }

    /// Evaluate whether the active forward attack wave is outgunned and must abort/regroup.
    fn check_wave_abort(&mut self, obs: &BotObservation<'_>, hx: f32, hz: f32, params: &Params) -> bool {
        if self.committed_attackers.is_empty() { return false; }
        let (ox, oz) = self.mirrored_enemy_corner(obs);
        let fwd_units: Vec<&ObservedUnit> = obs.my_units.iter()
            .filter(|u| self.committed_attackers.contains(&u.id) && !u.is_garrisoned() && !u.is_docked())
            .filter(|u| matches!(u.kind, UnitKind::Tank | UnitKind::Infantry) || (u.kind == UnitKind::Helicopter && u.rocket_count > 0))
            .collect();
        let Some(lead_u) = min_score(fwd_units.iter().copied().filter(|u| u.kind == UnitKind::Tank), |u| dist_sq(u.x, u.z, ox, oz))
            .or_else(|| min_score(fwd_units.iter().copied(), |u| dist_sq(u.x, u.z, ox, oz))) else { return false; };
        let (mut ax, mut az, mut an, mut at, mut ah) = (0.0_f32, 0.0_f32, 0usize, 0usize, 0usize);
        for u in &fwd_units {
            if !in_r_le(u.x, u.z, lead_u.x, lead_u.z, 48.0) { continue; }
            ax += u.x; az += u.z; an += 1;
            if u.kind == UnitKind::Tank { at += 1; } else if u.kind == UnitKind::Helicopter { ah += 1; }
        }
        let (cx, cz) = (ax / an.max(1) as f32, az / an.max(1) as f32);
        let finishing = obs.enemy_buildings.iter().any(|b| b.kind.is_production() && b.hp < b.max_hp * 0.45 && in_r(b.x, b.z, cx, cz, 34.0));
        if dist_sq(hx, hz, cx, cz) <= 44.0 * 44.0 || finishing { return false; }
        let sum_friendly = |units: &[ObservedUnit], max_r: f32| -> f32 {
            units.iter().filter(|u| !u.is_garrisoned() && !u.is_docked() && in_r_le(u.x, u.z, cx, cz, max_r)).map(|u| {
                let hpf = hp_frac(u.hp, u.max_hp).clamp(0.25, 1.0);
                match u.kind { UnitKind::Tank => 4.5 * hpf, UnitKind::Helicopter if u.rocket_count > 0 => 4.2 * hpf, UnitKind::Infantry => 1.0 * hpf, _ => 0.0 }
            }).sum()
        };
        let ally_at = obs.ally_units.iter().filter(|u| u.kind == UnitKind::Tank && !u.is_docked() && in_r_le(u.x, u.z, lead_u.x, lead_u.z, 68.0)).count();
        let team_at = at + ally_at;
        let my_pwr = sum_friendly(&obs.my_units, 72.0) + sum_friendly(&obs.ally_units, 84.0);
        let (mut en_pwr, mut en_heavy) = (0.0_f32, 0usize);
        for e in obs.enemy_units.iter().filter(|e| in_r_le(e.x, e.z, cx, cz, 64.0)) {
            let hpf = hp_frac(e.hp, e.max_hp).clamp(0.25, 1.0);
            en_pwr += match e.kind {
                UnitKind::Tank => { en_heavy += 1; 4.5 * hpf }
                UnitKind::Helicopter => { en_heavy += 1; 3.8 * hpf }
                UnitKind::Infantry => (if e.is_fortified() || e.is_garrisoned() { 1.2 } else { 0.85 }) * hpf,
                UnitKind::Engineer => 0.0,
            };
        }
        let in_ebase = obs.enemy_buildings.iter().any(|b| b.kind.is_production() && in_r(b.x, b.z, cx, cz, 58.0));
        if in_ebase && en_heavy > 0 { en_pwr += 1.5; }
        let team_total_tanks = obs.my_units.iter().chain(obs.ally_units.iter()).filter(|u| u.kind == UnitKind::Tank && !u.is_docked()).count();
        let vis_en_tanks = obs.enemy_units.iter().filter(|e| e.kind == UnitKind::Tank).count();
        let base_th = if in_ebase { (params.wave_retreat_ratio - 0.08).max(0.95) } else { params.wave_retreat_ratio };
        let thresh = if team_total_tanks >= vis_en_tanks + 3 && team_at >= 4 { base_th * params.press_advantage_ratio } else { base_th };
        let stranded = team_at <= 2 && ah == 0 && en_heavy >= 2 && en_pwr > my_pwr * 1.12;
        let ally_pullback = self.is_2v2() && self.ally_retreat_ping.is_some() && en_heavy >= 2 && en_pwr > my_pwr * 0.85;
        let solo_2v2_danger = self.is_2v2() && ally_at == 0 && en_heavy >= 4 && en_pwr > my_pwr * 0.96;
        if (en_heavy > 0 && en_pwr > my_pwr * thresh) || stranded || ally_pullback || solo_2v2_danger {
            self.committed_attackers.clear();
            self.regroup_until_tick = obs.tick + params.regroup_ticks;
            self.last_abort_tick = obs.tick;
            let reason = if ally_pullback { "ally called pullback" } else if solo_2v2_danger { "isolated in 2v2" } else { "outgunned at the front" };
            self.wave_call = WaveCall { reason, ours: my_pwr, against: Some(en_pwr) };
            self.wave_state_tick = obs.tick;
            return true;
        }
        false
    }

    pub(super) fn update_wave_commitment(&mut self, obs: &BotObservation<'_>, alive_ids: &BTreeSet<u32>, params: &Params) {
        self.committed_attackers.retain(|id| alive_ids.contains(id));
        let (hx, hz) = self.home(obs);
        if self.check_wave_abort(obs, hx, hz, params) { return; }

        // 2. Reserve wave accumulation & coordinated release (healthy Tanks only; never commit raid/defense squads!)
        let (mut res_ids, mut res_pwr, mut res_tanks, mut healthy_tanks, mut res_helis, mut res_inf) = (Vec::new(), 0usize, 0usize, 0usize, 0usize, 0usize);
        for u in &obs.my_units {
            if self.committed_attackers.contains(&u.id) || u.is_garrisoned() || u.is_docked() || self.docking_units.contains(&u.id)
                || self.scout_unit_id == Some(u.id) || self.scout_unit_id_2 == Some(u.id) || self.raid_tank_ids.contains(&u.id)
            {
                continue;
            }
            match u.kind {
                UnitKind::Infantry => { res_ids.push(u.id); res_pwr += 1; res_inf += 1; }
                UnitKind::Tank => {
                    res_ids.push(u.id); res_pwr += 3; res_tanks += 1;
                    if u.hp >= u.max_hp * 0.52 { healthy_tanks += 1; }
                }
                UnitKind::Helicopter if u.rocket_count > 0 => { res_ids.push(u.id); res_pwr += 3; res_helis += 1; }
                _ => {}
            }
        }

        let has_t2 = has_complete(obs, BuildingKind::Factory) || has_complete(obs, BuildingKind::Helipad);
        let committed_tanks = obs.my_units.iter().filter(|u| u.kind == UnitKind::Tank && self.committed_attackers.contains(&u.id)).count();
        let near_cap = (obs.economy.unit_count as usize) * 4 >= (obs.economy.unit_cap as usize) * 3;
        let waited_long = obs.tick.saturating_sub(self.wave_state_tick) >= 520;
        let (ox, oz) = self.mirrored_enemy_corner(obs);
        let vis_en_tanks = obs.enemy_units.iter().filter(|e| e.kind == UnitKind::Tank).count();
        let mid_scrap_cr: u32 = self.remembered_scrap.values()
            .filter(|&&(sx, sz, _, seen)| obs.tick.saturating_sub(seen) <= 500 && in_r(hx, hz, sx, sz, 180.0))
            .map(|&(_, _, v, _)| v).sum();
        let won_battle = self.recent_enemy_tank_kills.len() >= 3 || mid_scrap_cr >= 800;
        let convert_lead_1v1 = !self.is_2v2() && has_t2 && won_battle && healthy_tanks >= 7
            && (res_inf >= 2 || res_helis >= 1)
            && healthy_tanks >= vis_en_tanks + 3
            && healthy_tanks >= self.enemy_tank_pack_est + 2;
        let ally_healthy_tanks = obs.ally_units.iter()
            .filter(|u| u.kind == UnitKind::Tank && !u.is_docked() && u.hp >= u.max_hp * 0.55).count();
        let ally_fwd_healthy = obs.ally_units.iter()
            .filter(|u| u.kind == UnitKind::Tank && !u.is_docked() && u.hp >= u.max_hp * 0.55
                && dist(u.x, u.z, ox, oz) + 12.0 < dist(u.x, u.z, hx, hz)).count();
        let ally_has_fac = obs.ally_buildings.iter().any(|b| b.kind == BuildingKind::Factory);
        let team_min_2v2 = params.team_wave_min_tanks.max(self.enemy_tank_pack_est.min(params.team_wave_min_tanks + 6));
        let each_min_2v2 = (team_min_2v2 / 2).saturating_sub(2).max(7);
        // Only join an ally push when the combined team still has real mass (never trickle-feed 6 Tanks into a dying remnant!).
        let ally_push = self.is_2v2()
            && healthy_tanks + ally_healthy_tanks >= team_min_2v2.saturating_sub(2)
            && (self.ally_attack_ping.is_some() || ally_fwd_healthy >= each_min_2v2);
        // Protect midfield army in the final 75s of 25-min games unless overwhelmingly ahead.
        let protect_endgame = obs.tick >= 28500 && healthy_tanks < self.enemy_tank_pack_est + 5;

        let release = if !has_t2 {
            self.wave_state_tick = obs.tick;
            near_cap && res_pwr >= 5
        } else if protect_endgame {
            false
        } else if obs.tick < self.regroup_until_tick && !near_cap && !convert_lead_1v1 && !(ally_push && self.regroup_until_tick.saturating_sub(obs.tick) <= 60) {
            false
        } else {
            let safe = self.intel.enemy_tanks_near_base == 0 && self.intel.enemy_inf_near_base < 4;
            let air_only = self.intel.enemy_has_air && !self.intel.enemy_has_armor;
            let base_min = (params.strike_min_tanks + usize::from(obs.map_width.max(obs.map_height) >= 300)).max(5);
            let known_en = self.enemy_tank_pack_est;
            let ready = if air_only {
                (res_inf >= 7 && res_tanks >= 1) || (res_inf >= 6 && res_tanks >= 2) || res_inf >= 10 || (res_helis >= 2 && res_inf >= 4)
            } else if self.is_2v2() && ally_has_fac {
                // Symmetric 2v2 readiness: both teammates launch together with combined mass instead of alternating 1v2 feeds.
                let late_2v2 = obs.tick >= 23000 && healthy_tanks + ally_healthy_tanks >= team_min_2v2.saturating_sub(4) && healthy_tanks >= 6 && ally_healthy_tanks >= 6;
                let team_ready = healthy_tanks >= each_min_2v2 && ally_healthy_tanks >= each_min_2v2
                    && healthy_tanks + ally_healthy_tanks >= team_min_2v2 && (res_inf >= 3 || res_helis >= 1);
                let join_ally = ally_push && ((healthy_tanks >= each_min_2v2.saturating_sub(1).max(6) && (res_inf >= 2 || res_helis >= 1)) || res_helis >= 2);
                team_ready || join_ally || late_2v2 || (healthy_tanks >= team_min_2v2 && res_inf >= 3)
            } else {
                let req_tanks = base_min.max(known_en.min(base_min + 3));
                let late_close = obs.tick >= 22000 && healthy_tanks >= base_min.saturating_sub(1).max(7) && res_inf >= 3;
                convert_lead_1v1
                    || late_close
                    || (healthy_tanks >= req_tanks && (res_inf >= 3 || res_helis >= 1))
                    || (healthy_tanks >= req_tanks + 2 && res_inf >= 2)
                    || (self.intel.enemy_inf_rush && !self.intel.enemy_has_armor && obs.tick < 6000 && healthy_tanks >= 3 && res_inf >= 8)
            };
            let reinforce_ok = if self.is_2v2() {
                committed_tanks >= 6 && committed_tanks + ally_fwd_healthy >= 12 && (healthy_tanks >= 4 || res_inf >= 4 || res_helis >= 2)
            } else {
                committed_tanks >= 5 && (healthy_tanks >= 3 || res_inf >= 3 || res_helis >= 2)
            };
            (safe && ready)
                || (safe && reinforce_ok)
                || (near_cap && res_pwr >= 6)
                || (!self.is_2v2() && safe && waited_long && ((healthy_tanks >= base_min && (res_inf >= 3 || res_helis >= 1)) || res_helis >= 2))
        };

        if release && !res_ids.is_empty() {
            let reason = if convert_lead_1v1 { "pressing battle lead" } else if ally_push { "joining ally push" } else if near_cap { "near supply cap" } else { "wave ready" };
            self.wave_call = WaveCall { reason, ours: res_pwr as f32, against: None };
            self.committed_attackers.extend(res_ids);
            self.wave_state_tick = obs.tick;
        }
        self.update_raid_detachment(obs, hx, hz);
    }

    /// Assign a 1v1 surgical flank raid detachment to steal an unguarded enemy Oil Derrick.
    fn update_raid_detachment(&mut self, obs: &BotObservation<'_>, hx: f32, hz: f32) {
        if self.is_2v2() || self.intel.own_under_attack || !has_complete(obs, BuildingKind::Factory) || obs.tick < 4800 || !self.committed_attackers.is_empty() {
            self.raid_tank_ids.clear();
            self.raid_derrick_id = None;
            return;
        }
        // Abort active raid if target Derrick is heavily defended (>=3 enemy Tanks).
        if let Some(did) = self.raid_derrick_id {
            let heavy_guard = obs.oil_derricks.iter().find(|d| d.id == did).is_none_or(|d| {
                d.team == obs.team_id
                    || obs.enemy_units.iter().filter(|e| e.kind == UnitKind::Tank && in_r(e.x, e.z, d.x, d.z, 52.0)).count() >= 3
            });
            if heavy_guard || self.raid_tank_ids.is_empty() {
                self.raid_derrick_id = None;
                self.raid_tank_ids.clear();
            } else {
                return;
            }
        }
        let pool: Vec<&ObservedUnit> = obs.my_units.iter()
            .filter(|u| u.kind == UnitKind::Tank && !u.is_docked() && !self.docking_units.contains(&u.id) && u.hp >= u.max_hp * 0.75)
            .collect();
        // Only detach a 2-Tank Derrick raid when we already hold a clear Tank surplus over the enemy (never weaken the main line!).
        if pool.len() < 13 || pool.len() < self.enemy_tank_pack_est + 3 { return; }
        let tgt = min_score(
            obs.oil_derricks.iter().filter(|d| {
                d.team != obs.team_id
                    && !obs.enemy_buildings.iter().any(|b| b.kind.is_production() && in_r(b.x, b.z, d.x, d.z, 38.0))
                    && obs.enemy_units.iter().filter(|e| e.kind == UnitKind::Tank && in_r(e.x, e.z, d.x, d.z, 54.0)).count() <= 1
            }),
            |d| dist(hx, hz, d.x, d.z),
        );
        if let Some(d) = tgt {
            let mut closest = pool;
            closest.sort_by(|a, b| dist_sq(a.x, a.z, d.x, d.z).total_cmp(&dist_sq(b.x, b.z, d.x, d.z)));
            self.raid_derrick_id = Some(d.id);
            for u in closest.into_iter().take(2) { self.raid_tank_ids.insert(u.id); }
        }
    }
}
