//! Artillery and smoke, from the call to the last shell.

use crate::sim::World;
use crate::soa::ProjectileSpawn;
use crate::types::{
    ArtilleryFlareEvent, FowState, PendingArtilleryStrike, ProjectileKind, Rng,
    ARTILLERY_COOLDOWN_SEC, ARTILLERY_CORE_DAMAGE, ARTILLERY_COST, ARTILLERY_FLIGHT_SEC,
    ARTILLERY_SHELL_COUNT, ARTILLERY_SHELL_INTERVAL_TICKS, ARTILLERY_SHROUD_SCATTER_RADIUS,
    ARTILLERY_SPLASH_RADIUS, ARTILLERY_VISIBLE_SCATTER_RADIUS, ARTILLERY_WARNING_SEC, SIM_TICK_HZ,
    SMOKE_CLOUD_RADIUS, SMOKE_COOLDOWN_SEC, SMOKE_COST, SMOKE_IMPACT_DELAY_SEC, SMOKE_SHELL_COUNT,
};
use std::f32::consts::TAU;

impl World {
    /// Authoritative Artillery Call ($1,000, 60s per-player cooldown, requires Explored/Visible FoW).
    ///
    /// Deducts credits & starts cooldown immediately, emits `ArtilleryFlareEvent` (`sub_kind = 0`,
    /// `warning_sec = 15.0`, visible to calling team unconditionally and to any other team with live
    /// `FowState::Visible` vision at the target), and queues a `PendingArtilleryStrike` that drops
    /// `6` heavy shells spaced every `0.5s`, with the 1st shell impacting at exact `15.0s` (`300` ticks).
    pub fn call_artillery(&mut self, player_id: u8, target_x: f32, target_z: f32) -> bool {
        self.call_barrage_internal(player_id, target_x, target_z, false)
    }

    /// Authoritative Smoke Barrage Call ($500, 30s per-player cooldown, requires Explored/Visible FoW).
    ///
    /// Deducts credits & starts cooldown immediately, emits `ArtilleryFlareEvent` (`sub_kind = 1`,
    /// `warning_sec = 6.0`, visible to calling team + live-vision observers), and queues a
    /// `PendingArtilleryStrike` (`is_smoke = true`) that drops `4` zero-damage `SmokeShell` canisters
    /// spaced every `0.5s` with identical Visible/Shroud scatter, 1st impact at exact `6.0s` (`120` ticks).
    pub fn call_smoke(&mut self, player_id: u8, target_x: f32, target_z: f32) -> bool {
        self.call_barrage_internal(player_id, target_x, target_z, true)
    }

    fn call_barrage_internal(
        &mut self,
        player_id: u8,
        target_x: f32,
        target_z: f32,
        is_smoke: bool,
    ) -> bool {
        if !target_x.is_finite() || !target_z.is_finite() {
            return false;
        }
        let map_w = self.terrain.width as f32;
        let map_h = self.terrain.height as f32;
        if target_x < 0.0 || target_x > map_w || target_z < 0.0 || target_z > map_h {
            return false;
        }
        let tx = target_x.clamp(1.0, (map_w - 1.0).max(1.0));
        let tz = target_z.clamp(1.0, (map_h - 1.0).max(1.0));

        let (cost, cooldown_sec, total_delay_sec, shell_count) = if is_smoke {
            (
                SMOKE_COST,
                SMOKE_COOLDOWN_SEC,
                SMOKE_IMPACT_DELAY_SEC,
                SMOKE_SHELL_COUNT,
            )
        } else {
            (
                ARTILLERY_COST,
                ARTILLERY_COOLDOWN_SEC,
                ARTILLERY_WARNING_SEC,
                ARTILLERY_SHELL_COUNT,
            )
        };

        let Some(ps) = self.players.get(player_id as usize) else {
            return false;
        };
        let cur_cd = if is_smoke {
            ps.smoke_cooldown_sec
        } else {
            ps.artillery_cooldown_sec
        };
        if ps.credits < cost || cur_cd > 0.0 {
            return false;
        }
        let team_id = ps.team_id;
        let fow_state = self.fow.state_at(team_id, tx, tz);
        // Strictly reject Unexplored (0) cells; allow Shroud (1) and Visible (2)
        if fow_state == FowState::Unexplored {
            return false;
        }

        // Deduct cost upfront & arm per-player cooldown
        let ps_mut = &mut self.players[player_id as usize];
        ps_mut.credits -= cost;
        if is_smoke {
            ps_mut.smoke_cooldown_sec = cooldown_sec;
        } else {
            ps_mut.artillery_cooldown_sec = cooldown_sec;
        }

        let was_visible = fow_state == FowState::Visible;
        let seed = ((self.tick as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15))
            ^ ((player_id as u64) << 48)
            ^ ((tx.to_bits() as u64) << 16)
            ^ (tz.to_bits() as u64)
            ^ ((self.pending_artillery.len() as u64).wrapping_mul(0xBF58_476D_1CE4_E5B9))
            ^ (if is_smoke { 0x94D0_49BB_1331_11EB } else { 0 });
        let mut rng = Rng::new(seed);

        let bias_ang = rng.range_f32(0.0, TAU);
        let bias_r = if was_visible {
            rng.range_f32(0.0, 2.25)
        } else {
            rng.range_f32(9.0, 18.0)
        };
        let aim_center_x = (tx + bias_ang.cos() * bias_r).clamp(1.0, (map_w - 1.0).max(1.0));
        let aim_center_z = (tz + bias_ang.sin() * bias_r).clamp(1.0, (map_h - 1.0).max(1.0));
        // Pre-spawn wait = total call-to-first-impact minus 0.75s (15-tick) shell descent flight
        // -> Artillery: (15.0 - 0.75) * 20 = 285 ticks wait, spawns tick 286, impacts tick 300 (15.0s)
        // -> Smoke:     (6.0  - 0.75) * 20 = 105 ticks wait, spawns tick 106, impacts tick 120 (6.0s)
        let pre_spawn_ticks = ((total_delay_sec - ARTILLERY_FLIGHT_SEC).max(0.0)
            * (SIM_TICK_HZ as f32))
            .round() as u16;

        self.pending_artillery.push(PendingArtilleryStrike {
            player_id,
            team_id,
            target_x: tx,
            target_z: tz,
            aim_center_x,
            aim_center_z,
            was_visible,
            warning_ticks_remaining: pre_spawn_ticks,
            shells_remaining: shell_count,
            next_shell_ticks: 0,
            rng_seed: rng.next_u64(),
            is_smoke,
            flare_emitted: false,
        });

        let ground_y = self.terrain.sample_height(tx, tz);
        self.fx.artillery_flares.push(ArtilleryFlareEvent {
            pos: [tx, ground_y, tz],
            scatter_radius: if was_visible {
                ARTILLERY_VISIBLE_SCATTER_RADIUS
            } else {
                ARTILLERY_SHROUD_SCATTER_RADIUS
            },
            warning_sec: total_delay_sec,
            was_visible,
            team: team_id,
            player_id,
            is_smoke,
        });
        true
    }

    /// Advances active `PendingArtilleryStrike` warning timers and spawns descending
    /// `ProjectileKind::ArtilleryShell` / `ProjectileKind::SmokeShell` ordnance deterministically.
    pub(super) fn step_pending_artillery(&mut self) {
        if self.pending_artillery.is_empty() {
            return;
        }
        let max_x = (self.terrain.width as f32 - 1.0).max(1.0);
        let max_z = (self.terrain.height as f32 - 1.0).max(1.0);

        let mut idx = 0usize;
        while idx < self.pending_artillery.len() {
            // Emit the ArtilleryFlare FX on the first tick after call_artillery()/call_smoke() so that
            // `world.step()`'s start-of-tick `self.fx.clear()` never erases flares queued
            // by command-ring / network commands applied just before `world.step()`.
            if !self.pending_artillery[idx].flare_emitted {
                self.pending_artillery[idx].flare_emitted = true;
                let s = &self.pending_artillery[idx];
                let ground_y = self.terrain.sample_height(s.target_x, s.target_z);
                self.fx.artillery_flares.push(ArtilleryFlareEvent {
                    pos: [s.target_x, ground_y, s.target_z],
                    scatter_radius: if s.was_visible {
                        ARTILLERY_VISIBLE_SCATTER_RADIUS
                    } else {
                        ARTILLERY_SHROUD_SCATTER_RADIUS
                    },
                    warning_sec: if s.is_smoke {
                        SMOKE_IMPACT_DELAY_SEC
                    } else {
                        ARTILLERY_WARNING_SEC
                    },
                    was_visible: s.was_visible,
                    team: s.team_id,
                    player_id: s.player_id,
                    is_smoke: s.is_smoke,
                });
            }
            let strike = &mut self.pending_artillery[idx];
            if strike.warning_ticks_remaining > 0 {
                strike.warning_ticks_remaining -= 1;
                idx += 1;
                continue;
            }
            if strike.next_shell_ticks > 0 {
                strike.next_shell_ticks -= 1;
                idx += 1;
                continue;
            }
            if strike.shells_remaining > 0 {
                let mut rng = Rng::new(strike.rng_seed);
                // Deterministic Box-Muller 2D Gaussian radial scatter clamped to max scatter radius
                let sigma = if strike.was_visible {
                    4.8_f32
                } else {
                    15.75_f32
                };
                let max_r = if strike.was_visible {
                    ARTILLERY_VISIBLE_SCATTER_RADIUS
                } else {
                    ARTILLERY_SHROUD_SCATTER_RADIUS
                };
                let u1 = rng.next_f32().clamp(1e-6, 1.0);
                let u2 = rng.next_f32();
                let r = ((-2.0 * u1.ln()).sqrt() * sigma).min(max_r);
                let theta = u2 * TAU;
                let impact_x = (strike.aim_center_x + theta.cos() * r).clamp(1.0, max_x);
                let impact_z = (strike.aim_center_z + theta.sin() * r).clamp(1.0, max_z);
                let impact_y = self.terrain.sample_height(impact_x, impact_z);

                // Steep descent from y = impact_y + 60.0 with slight horizontal drift (~8 tiles)
                // over exact 0.75 s (15 ticks) flight time straight into each impact point
                let drift_ang = if strike.team_id == 1 {
                    std::f32::consts::PI
                } else {
                    0.0_f32
                } + rng.range_f32(-0.22, 0.22);
                let drift_dist = 8.0_f32;
                let spawn_x = (impact_x - drift_ang.cos() * drift_dist).clamp(0.5, max_x);
                let spawn_z = (impact_z - drift_ang.sin() * drift_dist).clamp(0.5, max_z);
                let spawn_y = impact_y + 60.0;
                let flight_t = ARTILLERY_FLIGHT_SEC;

                let (kind, damage, splash_radius) = if strike.is_smoke {
                    (ProjectileKind::SmokeShell, 0.0, SMOKE_CLOUD_RADIUS)
                } else {
                    (
                        ProjectileKind::ArtilleryShell,
                        ARTILLERY_CORE_DAMAGE,
                        ARTILLERY_SPLASH_RADIUS,
                    )
                };

                self.projectiles.spawn_ordnance(ProjectileSpawn {
                    x: spawn_x,
                    y: spawn_y,
                    z: spawn_z,
                    vx: (impact_x - spawn_x) / flight_t,
                    vy: (impact_y - spawn_y - 0.01) / flight_t,
                    vz: (impact_z - spawn_z) / flight_t,
                    kind,
                    team: strike.team_id,
                    owner: strike.player_id,
                    source_id: 0,
                    damage,
                    splash_radius,
                    siege_mult: 1.0,
                    hits_air: false,
                    max_age_sec: flight_t + 0.25,
                });

                strike.rng_seed = rng.next_u64();
                strike.shells_remaining -= 1;
                if strike.shells_remaining > 0 {
                    strike.next_shell_ticks = ARTILLERY_SHELL_INTERVAL_TICKS.saturating_sub(1);
                }
            }

            if self.pending_artillery[idx].shells_remaining == 0 {
                self.pending_artillery.remove(idx);
            } else {
                idx += 1;
            }
        }
    }
}
