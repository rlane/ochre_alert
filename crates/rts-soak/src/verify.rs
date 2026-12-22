//! Hard invariant auditors for FoW anti-leakage, world state sanity,
//! post-reconnect baseline parity, and Zstd replay verification.

use std::collections::BTreeSet;

use rts_proto::{
    building_fow_state, dequantize_coord, fow_at_quantized, is_scrap_visible, is_unit_visible,
    sanitize_unit_for_viewer, ClientViewState, OMNISCIENT_TEAM,
};
use rts_server::{ReplayReader, ReplaySummary};
use rts_sim::types::{
    BuildingKind, FowState, BLDG_FLAG_ALIVE, BLDG_FLAG_PRODUCING, BLDG_FLAG_RELOADING_HELI,
    BLDG_FLAG_REPAIRING_UNIT, NEUTRAL_ID, SCRAP_FLAG_ACTIVE, UNIT_FLAG_ALIVE, UNIT_FLAG_DOCKED,
    UNIT_FLAG_GARRISONED, UNIT_FLAG_HOLD_FIRE, UNIT_FLAG_LOF_BLOCKED, UNIT_FLAG_REVEALED,
    UNIT_FLAG_STEALTH,
};
use rts_sim::World;

/// Snapshot captured right after a client reconnects and receives its `FullBaselineSnapshot`.
#[derive(Debug, Clone)]
pub struct ReconnectBaselineRecord {
    pub player_id: u8,
    pub team_id: u8,
    pub drop_tick: u32,
    pub baseline_tick: u32,
    pub pre_drop_fow: Vec<u8>,
    pub restored_view: ClientViewState,
}

/// Audits a single client's replicated [`ClientViewState`] for any Fog-of-War leakage,
/// economy/cap violation, or coordinate corruption.
///
/// Returns `(fow_leaks, invariant_errors)`.
pub fn audit_client_view(
    view: &ClientViewState,
    viewer_player: u8,
    viewer_team: u8,
) -> (u64, Vec<String>) {
    let mut leaks = 0u64;
    let mut errors = Vec::new();
    let max_x = view.map_width as f32;
    let max_z = view.map_height as f32;

    // 1. Check all replicated units for FoW leakage & coordinate sanity
    for (&id, u) in &view.units {
        let x = dequantize_coord(u.pos_x);
        let z = dequantize_coord(u.pos_z);
        if !x.is_finite()
            || !z.is_finite()
            || x < 0.0
            || x > max_x + 1.0
            || z < 0.0
            || z > max_z + 1.0
        {
            errors.push(format!(
                "client p={viewer_player} tick={}: unit {id} out-of-bounds ({x:.2}, {z:.2})",
                view.tick
            ));
        }

        if viewer_team != OMNISCIENT_TEAM && u.team != viewer_team {
            let flags = u.flags as u32;
            if (flags & UNIT_FLAG_GARRISONED) != 0 {
                leaks += 1;
                errors.push(format!(
                    "FoW LEAK p={viewer_player}/t={viewer_team} tick={}: received garrisoned enemy unit {id}",
                    view.tick
                ));
            }
            if (flags & UNIT_FLAG_DOCKED) != 0 {
                leaks += 1;
                errors.push(format!(
                    "FoW LEAK p={viewer_player}/t={viewer_team} tick={}: received docked enemy unit {id}",
                    view.tick
                ));
            }
            if (flags & (UNIT_FLAG_HOLD_FIRE | UNIT_FLAG_LOF_BLOCKED)) != 0 {
                leaks += 1;
                errors.push(format!(
                    "FoW LEAK p={viewer_player}/t={viewer_team} tick={}: enemy unit {id} leaked private stance flags 0x{:04x}",
                    view.tick, u.flags
                ));
            }
            if (flags & UNIT_FLAG_STEALTH) != 0 && (flags & UNIT_FLAG_REVEALED) == 0 {
                leaks += 1;
                errors.push(format!(
                    "FoW LEAK p={viewer_player}/t={viewer_team} tick={}: received unrevealed stealthed enemy unit {id}",
                    view.tick
                ));
            }
            let fow = fow_at_quantized(
                &view.fow_grid,
                view.map_width,
                view.map_height,
                u.pos_x,
                u.pos_z,
            );
            if fow != FowState::Visible as u8 {
                leaks += 1;
                errors.push(format!(
                    "FoW LEAK p={viewer_player}/t={viewer_team} tick={}: enemy unit {id} at ({x:.1},{z:.1}) in FoW state {fow}",
                    view.tick
                ));
            }
        }
    }

    // 2. Check all replicated scrap piles require live team vision
    if viewer_team != OMNISCIENT_TEAM {
        for (&id, s) in &view.scrap {
            let fow = fow_at_quantized(
                &view.fow_grid,
                view.map_width,
                view.map_height,
                s.pos_x,
                s.pos_z,
            );
            if fow != FowState::Visible as u8 {
                leaks += 1;
                errors.push(format!(
                    "FoW LEAK p={viewer_player}/t={viewer_team} tick={}: scrap {id} in non-visible FoW state {fow}",
                    view.tick
                ));
            }
        }

        // 3. Check buildings for FoW anti-leakage:
        //    - Non-friendly buildings must never appear in Unexplored tiles.
        //    - Civilian buildings (#27) expose live garrison in Visible tiles and sticky last-seen
        //      in Explored Shroud, but MUST NEVER leak non-neutral team or garrison_count when
        //      their center tile is Unexplored.
        //    - Enemy production buildings must never leak producing/reloading/repairing flags.
        for (&id, b) in &view.buildings {
            let is_civ = b.kind == BuildingKind::CivilianSmall as u8
                || b.kind == BuildingKind::CivilianLarge as u8;
            if b.team != viewer_team {
                let fp_fow = building_fow_state(&view.fow_grid, view.map_width, view.map_height, b);
                if fp_fow == FowState::Unexplored as u8 {
                    leaks += 1;
                    errors.push(format!(
                        "FoW LEAK p={viewer_player}/t={viewer_team} tick={}: unexplored building {id} (kind={}) leaked",
                        view.tick, b.kind
                    ));
                }
            }
            if is_civ && b.team != viewer_team && (b.garrison_count > 0 || b.team != NEUTRAL_ID) {
                let center_fow = fow_at_quantized(
                    &view.fow_grid,
                    view.map_width,
                    view.map_height,
                    b.pos_x,
                    b.pos_z,
                );
                if center_fow == FowState::Unexplored as u8 {
                    leaks += 1;
                    errors.push(format!(
                        "FoW LEAK p={viewer_player}/t={viewer_team} tick={}: unexplored civilian building {id} leaked team={} garrison_count={}",
                        view.tick, b.team, b.garrison_count
                    ));
                }
            }
            if !is_civ
                && b.kind != BuildingKind::OilDerrick as u8
                && b.team != viewer_team
                && (b.flags
                    & (BLDG_FLAG_PRODUCING | BLDG_FLAG_RELOADING_HELI | BLDG_FLAG_REPAIRING_UNIT))
                    != 0
            {
                leaks += 1;
                errors.push(format!(
                    "FoW LEAK p={viewer_player}/t={viewer_team} tick={}: enemy building {id} leaked production/service flags 0x{:04x}",
                    view.tick, b.flags
                ));
            }
        }

        // 3b. Check enemy credit popups and tactical alerts never leak across teams
        for cp in &view.last_credit_popups {
            if cp.team != viewer_team {
                leaks += 1;
                errors.push(format!(
                    "FoW LEAK p={viewer_player}/t={viewer_team} tick={}: received enemy credit popup for team {}",
                    view.tick, cp.team
                ));
            }
        }
        for ta in &view.last_tactical_alerts {
            if ta.team != viewer_team {
                leaks += 1;
                errors.push(format!(
                    "FoW LEAK p={viewer_player}/t={viewer_team} tick={}: received enemy tactical alert for team {}",
                    view.tick, ta.team
                ));
            }
        }
        for af in &view.last_artillery_flares {
            if af.team != viewer_team {
                let state = fow_at_quantized(
                    &view.fow_grid,
                    view.map_width,
                    view.map_height,
                    af.pos_x,
                    af.pos_z,
                );
                if state != FowState::Visible as u8 {
                    leaks += 1;
                    errors.push(format!(
                        "FoW LEAK p={viewer_player}/t={viewer_team} tick={}: received enemy artillery flare outside Visible FoW (state={state})",
                        view.tick
                    ));
                }
            }
        }
    }

    // 4. Economy & unit cap checks on replicated player state
    for p in view.players.values() {
        if p.unit_count > p.unit_cap {
            errors.push(format!(
                "CAP VIOLATION p={} tick={}: unit_count={} > unit_cap={}",
                p.player_id, view.tick, p.unit_count, p.unit_cap
            ));
        }
    }

    (leaks, errors)
}

/// Audits the live authoritative [`World`] for NaN/Inf, out-of-bounds entities,
/// negative credits, or unit-cap violations.
pub fn audit_authoritative_world(world: &World) -> Vec<String> {
    let mut errors = Vec::new();
    let max_x = world.terrain.width as f32;
    let max_z = world.terrain.height as f32;

    for p in &world.players {
        if !p.credits.is_finite() || p.credits < -0.5 {
            errors.push(format!(
                "tick={}: player {} invalid credits {:.2}",
                world.tick, p.player_id, p.credits
            ));
        }
        if p.unit_count > p.unit_cap {
            errors.push(format!(
                "tick={}: player {} unit_count {} > unit_cap {}",
                world.tick, p.player_id, p.unit_count, p.unit_cap
            ));
        }
    }

    let u = &world.units;
    for i in 0..u.len() {
        if (u.flags[i] & UNIT_FLAG_ALIVE) == 0 {
            continue;
        }
        let x = u.pos_x[i];
        let y = u.pos_y[i];
        let z = u.pos_z[i];
        if !x.is_finite()
            || !y.is_finite()
            || !z.is_finite()
            || x < 0.0
            || x > max_x
            || z < 0.0
            || z > max_z
        {
            errors.push(format!(
                "tick={}: unit {} invalid pos ({x}, {y}, {z})",
                world.tick, u.ids[i]
            ));
            break;
        }
        if !u.hp[i].is_finite() || u.hp[i] < -1.0 {
            errors.push(format!(
                "tick={}: unit {} invalid hp {}",
                world.tick, u.ids[i], u.hp[i]
            ));
            break;
        }
    }

    let b = &world.buildings;
    for i in 0..b.len() {
        if (b.flags[i] & BLDG_FLAG_ALIVE) == 0 {
            continue;
        }
        let x = b.pos_x[i];
        let y = b.pos_y[i];
        let z = b.pos_z[i];
        if !x.is_finite()
            || !y.is_finite()
            || !z.is_finite()
            || x < 0.0
            || x > max_x
            || z < 0.0
            || z > max_z
        {
            errors.push(format!(
                "tick={}: building {} invalid pos ({x}, {y}, {z})",
                world.tick, b.ids[i]
            ));
            break;
        }
    }

    let s = &world.scrap;
    for i in 0..s.len() {
        if (s.flags[i] & SCRAP_FLAG_ACTIVE) == 0 {
            continue;
        }
        let x = s.pos_x[i];
        let z = s.pos_z[i];
        if !x.is_finite() || !z.is_finite() || x < 0.0 || x > max_x || z < 0.0 || z > max_z {
            errors.push(format!(
                "tick={}: scrap {} invalid pos ({x}, {z})",
                world.tick, s.ids[i]
            ));
            break;
        }
    }

    let pr = &world.projectiles;
    for i in 0..pr.len() {
        if !pr.pos_x[i].is_finite() || !pr.pos_y[i].is_finite() || !pr.pos_z[i].is_finite() {
            errors.push(format!(
                "tick={}: projectile {i} non-finite coords",
                world.tick
            ));
            break;
        }
    }

    errors
}

/// Verifies exact same-tick visible-state parity between a reconnecting client's
/// `FullBaselineSnapshot` (`rec.restored_view`) and the authoritative omniscient replay
/// scrubbed to the exact same `rec.baseline_tick`!
pub fn verify_reconnect_parity_against_replay(
    rec: &ReconnectBaselineRecord,
    replay: &ReplayReader,
) -> Result<(), String> {
    if rec.baseline_tick <= rec.drop_tick {
        return Err(format!(
            "p={} reconnect baseline tick {} did not advance past drop tick {}",
            rec.player_id, rec.baseline_tick, rec.drop_tick
        ));
    }

    // 1. Explored shroud must NEVER regress after reconnect
    if rec.pre_drop_fow.len() == rec.restored_view.fow_grid.len() {
        let mut regressed = 0usize;
        for (&before, &after) in rec
            .pre_drop_fow
            .iter()
            .zip(rec.restored_view.fow_grid.iter())
        {
            if before >= FowState::Shroud as u8 && after == FowState::Unexplored as u8 {
                regressed += 1;
            }
        }
        if regressed > 0 {
            return Err(format!(
                "p={} reconnect at tick {}: {} explored tiles regressed to Unexplored",
                rec.player_id, rec.baseline_tick, regressed
            ));
        }
    }

    // 2. Scrub authoritative omniscient replay to the EXACT baseline tick
    let auth = replay
        .scrub_to_tick(rec.baseline_tick)
        .map_err(|e| format!("replay scrub to tick {} failed: {e}", rec.baseline_tick))?;

    let w = rec.restored_view.map_width;
    let h = rec.restored_view.map_height;
    let fow = &rec.restored_view.fow_grid;

    // 3. Exact visible unit parity (every unit visible to team_id in authoritative state MUST match!)
    let mut expected_unit_ids = BTreeSet::new();
    for (&id, &u) in &auth.units {
        if is_unit_visible(&u, rec.team_id, fow, w, h) {
            expected_unit_ids.insert(id);
            let sanitized = sanitize_unit_for_viewer(u, rec.team_id);
            let got = rec.restored_view.units.get(&id).ok_or_else(|| {
                format!(
                    "p={} reconnect parity mismatch at tick {}: missing visible unit {id}",
                    rec.player_id, rec.baseline_tick
                )
            })?;
            if *got != sanitized {
                return Err(format!(
                    "p={} reconnect parity mismatch at tick {}: unit {id} diverged (got={got:?}, expected={sanitized:?})",
                    rec.player_id, rec.baseline_tick
                ));
            }
        }
    }
    let got_unit_ids: BTreeSet<u32> = rec.restored_view.units.keys().copied().collect();
    if got_unit_ids != expected_unit_ids {
        return Err(format!(
            "p={} reconnect parity mismatch at tick {}: unit ID sets differ (got={}, expected={})",
            rec.player_id,
            rec.baseline_tick,
            got_unit_ids.len(),
            expected_unit_ids.len()
        ));
    }

    // 4. Exact visible scrap parity
    let expected_scrap_ids: BTreeSet<u32> = auth
        .scrap
        .iter()
        .filter(|(_, s)| is_scrap_visible(s, rec.team_id, fow, w, h))
        .map(|(&id, _)| id)
        .collect();
    let got_scrap_ids: BTreeSet<u32> = rec.restored_view.scrap.keys().copied().collect();
    if got_scrap_ids != expected_scrap_ids {
        return Err(format!(
            "p={} reconnect parity mismatch at tick {}: scrap ID sets differ (got={}, expected={})",
            rec.player_id,
            rec.baseline_tick,
            got_scrap_ids.len(),
            expected_scrap_ids.len()
        ));
    }

    // 5. Exact own/friendly building parity & player economy parity
    for (&id, b) in &auth.buildings {
        if b.team == rec.team_id
            && b.team != NEUTRAL_ID
            && !rec.restored_view.buildings.contains_key(&id)
        {
            return Err(format!(
                "p={} reconnect parity mismatch at tick {}: missing friendly building {id}",
                rec.player_id, rec.baseline_tick
            ));
        }
    }

    if let Some(auth_econ) = auth.players.get(&rec.player_id) {
        let got_econ = rec
            .restored_view
            .players
            .get(&rec.player_id)
            .ok_or_else(|| {
                format!(
                    "p={} reconnect parity mismatch at tick {}: missing own PlayerEconomyState",
                    rec.player_id, rec.baseline_tick
                )
            })?;
        if got_econ != auth_econ {
            return Err(format!(
                "p={} reconnect parity mismatch at tick {}: economy diverged (got={got_econ:?}, expected={auth_econ:?})",
                rec.player_id, rec.baseline_tick
            ));
        }
    }

    Ok(())
}

/// Decodes and validates a Zstd `.oareplay` stream, verifying full tick integrity and
/// keyframe random-access scrubbing across multiple points in the match.
pub fn verify_replay_zstd(
    replay_bytes: &[u8],
) -> Result<(ReplayReader, ReplaySummary, u64), String> {
    let reader = ReplayReader::from_zstd_bytes(replay_bytes)
        .map_err(|e| format!("failed to decode Zstd replay: {e}"))?;
    let summary = reader
        .verify_integrity()
        .map_err(|e| format!("replay integrity check failed: {e}"))?;

    if summary.keyframe_count == 0 {
        return Err("replay contained 0 keyframes".to_string());
    }

    let kf_ticks = reader.keyframe_ticks();
    let mut scrubbed_count = 0u64;
    for &t in &kf_ticks {
        let view = reader
            .scrub_to_tick(t)
            .map_err(|e| format!("replay keyframe scrub to tick {t} failed: {e}"))?;
        if view.tick != t {
            return Err(format!(
                "replay scrub returned tick {}, expected {t}",
                view.tick
            ));
        }
        scrubbed_count += 1;
    }

    // Also scrub to a mid-match non-keyframe tick to exercise keyframe + delta replay
    let mid_tick = summary.first_tick + (summary.last_tick.saturating_sub(summary.first_tick)) / 2;
    let mid_view = reader
        .scrub_to_tick(mid_tick)
        .map_err(|e| format!("replay mid-tick scrub to {mid_tick} failed: {e}"))?;
    if mid_view.tick != mid_tick {
        return Err(format!(
            "replay mid-tick scrub returned {}, expected {mid_tick}",
            mid_view.tick
        ));
    }
    scrubbed_count += 1;

    Ok((reader, summary, scrubbed_count))
}
