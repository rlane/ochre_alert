## Module Map
- `mod.rs` — Bot entrypoint, gunfire `hear()` hook & tick scheduler (`Competitor`, `EvolvableBot`, `CompetitorBot::think_observation`).
- `genes.rs` — 8 evolved strategic parameters (`Params`, `GENES`).
- `genome.json` — Shipped evolved genome values (written only by `rts-arena evolve`).
- `orders.rs` — Command builders, post-admission commits & 80-APM budgeter (`PrioritizedCmd`, `CommitAction`, `admit_and_commit_prioritized`).
- `memory.rs` — FoW state, order dedup, `ObservedNoise` tracking, rush/air intel & 2nd-Factory/bunker tracking (`TacticalMemory::refresh`).
- `wave.rs` — Lanchester wave release, 2v2 team-scaled gating, `MapPing` retreat sync & `65t` threat regroup (`refresh_wave_controller`, `check_wave_regroup`).
- `placement.rs` — Build-order choice & threat-away 4-pass site resolver (`TechFocus`, `desired_next_building`, `find_build_site_with_fallback`).
- `planner.rs` — Unit queue scheduler, early Factory pre-queue, anti-rush scaling & tech/ability reserves (`plan_production`, `queue_heavy_vehicles`).
- `recon.rs` — FoW geometry, high-ground `cannon_range_at`, own-half Derrick frontier & objective targeting (`pick_exploration_target`, `pick_ground_combat_target`).
- `engineers.rs` — Base/field Engineer survival, pre-staged build, midline Derrick/scrap eco & Field Tank Medic (`micro_engineers`, `try_assign_scrap_or_derrick`).
- `infantry.rs` — Forest/Crops `HoldFire` spotters, rush scout recall, Fortify/Garrison & AA screen (`micro_infantry`, `micro_line_infantry_unit`).
- `tanks.rs` — Full-pack regroup pullback, high-ground `54..64.3t` focus fire, Factory dock & LOF sidestep (`micro_tanks`, `try_tank_fire_or_siege`).
- `march.rs` — Multi-bridge Tank flanking, Spotter pacing leash, 2v2 wing offsets & `FormationMove` (`march_attack_tanks`, `march_staging_tanks`).
- `air.rs` — Helipad dock/reload, 16-angle AA-safe standoff hover & AWACS spotting (`micro_helicopters`, `pick_safe_heli_hover`).
- `support.rs` — Off-map `ArtilleryCall` (`8t` splash), retreat `SmokeCall` & 2v2 `MapPing` sync (`micro_support_abilities`, `try_call_artillery`, `try_call_smoke`).
- `thoughts.rs` — In-character strategy narration (`Mind::reflect`, `LINES`; reads state only).

## Round 13 Changes & New-Sim Adaptations (`ARENA_ROUND=13`, 80 APM, 0 drops)
1. **Early Infantry & First-Factory Protection (`memory.rs`, `placement.rs`, `engineers.rs`, `planner.rs`, `infantry.rs`, `recon.rs`):**
   - Wired `CompetitorBot::hear` (`TankShell` / `RifleTracer` / `Bazooka` / `Heli*`) into `TacticalMemory` for unseen shooter threat & T2/air detection.
   - Added `18.5t` enemy combat clearance and threat-away rear angle to `find_build_site`, `18.2t` unscreened rifle retreat for home Engineers, immediate scout recall on close pre-T2 rush, near-home-first Derrick FoW sweep, and `78%+` Factory early Tank pre-queueing.
   - Scaled `pre_t2_inf_goal` proportionally (`5..10`, removing a broken `.max(19)` cap that delayed Factory when skirmishing 5–8 Infantry).
2. **Coordinated 1v1/2v2 Tank Disengage & Team-Scaled Wave Gating (`tanks.rs`, `wave.rs`, `support.rs`, `genes.rs`):**
   - Fixed a fatal retreat split (`active_regroup_retreat && !live_cannon_on_us`) that stranded front-row Tanks inside `54t` during pullbacks; all non-base-defending Tanks (>30% HP or >=39t) now disengage together under `SmokeCall` cover.
   - Expanded `check_wave_regroup` threat radius from `46t` to full `65t` + high-ground `cannon_range_at` (`+5%/tile` height, up to `64.3t`) + unseen `TankShell` noises.
   - Fixed 2v2 blind `t=640s` bridge dives by scaling unseen T2 armor estimates by team size (`tm_n = 2`), unifying 2v2 exploration sector hashing on `team_id`, syncing teammate pullbacks via `MapPingKind::Repair`, and unlocking neutral midline Derricks (`1.18x`) + `104..148t` midfield scrap.
   - Fixed `planner.rs` `want_smoke_charge`/`want_arty_charge` upper-credit cutoffs (`<780`/`<1030`) that zeroed `support_reserve` right as abilities became affordable; widened `regroup_ticks` gene range to `45..=280` (`R12` hit lower bound `70`).

## Round 13 Benchmarks (`--suite mini`, 64g each, 0 APM drops)
- **1v1 vs `bot:sonnet_high` (baseline):** `86.8%` (`54-7-3`, `+326.5` Elo); R12 post-mortem loss (`AlpineVillage` 256 `seed=11347`) flipped to `791s` elimination win.
- **1v1 vs `hof:prev1` (`hof_r12_carbon`):** **`54.3%`** (`17-17-30`, Timeout Edge **`24-4`**, `+30.1` Elo; Scrap `1,816` vs `1,584`, End Army `5,284` vs `3,541`).
- **2v2 vs `hof:prev1` (`hof_r12_carbon`):** **`67.4%`** (`17-4-43`, `81.0%` Decisive WR, Edge **`37-4`**, `+126.0` Elo; Scrap `2,900` vs `2,144`, Lost `95.0` vs `121.0`).
- **2v2 vs `bot:opus_med`:** Improved from **`38.6%`** (`7-19-38`, Scrap `2,059` vs `3,575`) to **`47.3%`** (`0-6-58`, Edge **`31-14`**, Scrap **`2,830` vs `2,548`**, `Alpine 54.4%`, `Farmland 52.3%`).

## Hypotheses for Round 14
1. **Mid-Late 2v2 AWACS Helipad Timing (`placement.rs`, `planner.rs`):** `opus_med` gets a `~758s` Helipad (`39t` air vision) in 2v2 on `UrbanDesert` (`35.7%`), out-spotting `30t`-vision Tanks on hills; banking 1 Helipad + 1 AWACS Helicopter once `team_tanks >= 24` should close the `UrbanDesert` 2v2 vision gap.
2. **Formation Concave Defensive Hold (`march.rs`):** Use wide `FormationMove` concaves facing the threat axis for `staging_tanks` when `enemy_units` are spotted within `75t`, eliminating `Move` blob LOF-blocking on home defense.
3. **Helicopter Transport Derrick Drops (`air.rs`, `engineers.rs`):** Test `LoadTransport` to airlift 1 Engineer to isolated corner Derricks on `320x320` maps post-Helipad.
