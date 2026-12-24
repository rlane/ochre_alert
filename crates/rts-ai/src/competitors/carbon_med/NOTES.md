# carbon_med — Persistent Engineering Notes (Gemini Carbon Medium)

## Module Map
- `mod.rs` — Bot entrypoint & tick scheduler (`Competitor`, `EvolvableBot`, `CompetitorBot::think_observation`).
- `genes.rs` — 8 evolved strategic parameters (`Params`, `GENES`).
- `genome.json` — Shipped evolved genome values (written only by `rts-arena evolve`).
- `orders.rs` — Command builders, post-admission commits & 80-APM budgeter (`PrioritizedCmd`, `CommitAction`, `admit_and_commit_prioritized`).
- `memory.rs` — FoW state, order dedup, rush/air intel & 2nd-Factory/bunker tracking (`TacticalMemory::refresh`).
- `wave.rs` — Lanchester wave release, paired reinforcement batching & regroup (`refresh_wave_controller`, `check_wave_regroup`).
- `placement.rs` — Build-order choice & 4-pass crowded-map site resolver (`TechFocus`, `desired_next_building`, `find_build_site_with_fallback`).
- `planner.rs` — Unit queue scheduler, anti-rush scaling & tech/ability reserves (`plan_production`, `queue_heavy_vehicles`).
- `recon.rs` — FoW geometry helpers, cover/frontier search & objective targeting (`pick_exploration_target`, `pick_ground_combat_target`, `siege_arc_point`).
- `engineers.rs` — Engineer survival, pre-staged build, Derrick/scrap eco & Field Tank Medic (`micro_engineers`, `try_assign_scrap_or_derrick`).
- `infantry.rs` — Forest/Crops `HoldFire` spotters, Derrick sweepers, Fortify/Garrison & AA screen (`micro_infantry`, `micro_line_infantry_unit`).
- `tanks.rs` — Rear-armor-safe dock/pullback, LOF sidestep, 54t focus fire & bunker/building siege (`micro_tanks`, `try_tank_fire_or_siege`).
- `march.rs` — Multi-bridge Tank flanking, Spotter pacing leash, 2v2 wing offsets & `FormationMove` (`march_attack_tanks`, `march_staging_tanks`).
- `air.rs` — Helipad dock/reload, 16-angle AA-safe standoff hover & AWACS spotting (`micro_helicopters`, `pick_safe_heli_hover`).
- `support.rs` — Off-map `ArtilleryCall`, `SmokeCall` & 2v2 `MapPing` (`micro_support_abilities`, `try_call_artillery`, `try_call_smoke`).
- `thoughts.rs` — what the bot says about its strategy (reads state only, playbook 2c); `Mind::reflect`, `LINES`

## Current State (Round 12 Pre-Evolution — Beats `hof:prev1` `opus_med` in Both 1v1 & 2v2)
- **Core Identity:** Sub-180s multi-Derrick Factory macro across `AlpineVillage`, `UrbanDesert`, and `Farmland`; 8-gene `EvolvableBot`; strict **80-APM** priority budgeter (`~56–59` mean APM, `0` drops); nose-first `64t` Tank target acquisition + `54t` Fortified Bazooka clearing; `16.5t` forward `8`-Infantry vision/bazooka screen; screened battlefield scrap salvage; `35.5t` Field Medic + `70 HP/s` Factory Dock Repair; and `ArtilleryCall`/`SmokeCall` credit-propagated tactical support.
- **R12 Structural Split (Commit 1 — `905ab60`):** Split all functions >120 lines (`micro_infantry`, `micro_tanks`, `micro_engineers`, `plan_production`, `TacticalMemory::refresh`, `refresh_wave_controller`, `micro_support_abilities`) into `///`-documented helpers with 0-byte `cmp` trace diff.
- **R12 Strategic Breakthroughs (Commit 2):**
  1. **Eliminated Civilian Bunker Feedback Loop & Attack Latency (`memory.rs`, `tanks.rs`):** Removed `c.hp < 0.92 * max_hp` self-perpetuating civilian house flagging, gated bunker damage inference on FoW shroud-Tank checks, cut `ORDER_MOVE -> ORDER_ATTACK` / dead-target retarget cooldown from `26` ticks (`1.3s`) to `3` ticks (`0.15s`), and extended Tank `AttackEntity` acquisition to `64t` so Tanks close nose-first (`0.65x` front armor) to `54t` without sideways `FormationMove` (`1.15x` side armor) churn.
  2. **54t Long-Range Fortified Bazooka Clearing & Forward Infantry Screen (`tanks.rs`, `infantry.rs`, `march.rs`):** Unlocked `54t` Tank cannon sniping of enemy Fortified Bazookas (`<= 58.5t` acquisition vs `28t` Bazooka range) when no enemy Tank/building is in range; fixed `attack_group` Infantry screen offset (`+16.5t` ahead of vanguard Tanks instead of `-2.5t` behind) and spotter `HoldFire`/engage rules.
  3. **Defender-Advantage Wave Gating & Anti-Trickle Reinforcements (`wave.rs`, `recon.rs`):** Estimated unseen T2 opponent armor growth (`(tick - 3900) / 360` up to `18` Tanks) to stop blind equal-army `t=360s` base dives into `8` Fortified Bazookas, gated trickle reinforcements when outnumbered, and added closeout enemy-building focus (`att_tanks >= 7` & `2:1+` lead).
  4. **Surplus-Only 2nd Factory, Disciplined Engineer Scaling & Live Smoke/Arty (`memory.rs`, `planner.rs`, `engineers.rs`, `support.rs`, `genes.rs`):** Removed premature Factory-1 freeze (`309–331 cr` avg float), deferred Engineers #3–4 until unclaimed Derricks/scrap/9+ Tanks exist (`-2.5` early Engs = `+1` Tank), added incoming Derrick bounty recall + screened scrap salvage, propagated unspent production credits to `support.rs`, and widened `wave_min_tanks` (`3..=11`), `infantry_screen_cap` (`default 8, 4..=15`), `wounded_kite_hp` (`0.48, 0.28..=0.65`).
- **R12 Pre-Evolution Benchmarks (`ARENA_ROUND=12`, 0 APM drops):**
  - **1v1 `fast` (16g) vs `hof:prev1` (`hof_r11_opus`, R11 was `34.6%`):** **`7-3-6` [Edge `3-2`], `61.8%` Score (`70.0%` Decisive WR, `+83.3` Elo, `177.8s` vs `200.7s` Fac, `2,662` vs `2,238` scrap; `Alpine 55.2%`, `Urban 59.5%`, `Farmland 75.0%`)**.
  - **2v2 `fast` (16g) vs `hof:prev1` (`hof_r11_opus`, R11 was `28.0%`):** **`3-0-13` (`0` losses!), `56.6%` Score (`100.0%` Decisive WR, `+45.9` Elo, `179.8s` vs `195.6s` Fac; `Alpine 43.3%`, `Urban 57.5%`, `Farmland 75.2%`)** (`2v2 mini`: `3-1-4`, `56.5%`, `+45.3` Elo).
  - **vs `bot:sonnet_high` (`mini`):** **1v1 `4-3-1` (`58.2%`, `+57.8` Elo)** | **2v2 `3-0-5` (`75.5%`, `100.0%` Decisive WR, `+195.2` Elo)**.

## Top Hypotheses for Round 13
1. **2v2 `AlpineVillage` Timeout Conversion (`support.rs`, `air.rs`, `planner.rs`):** `2v2 fast` went `0-0-6` timeouts on `AlpineVillage`; adding 1 late-game AWACS Helicopter (`42t` cross-river vision) + paired `ArtilleryCall` + `SmokeCall` bridge-breach timing when `team_tanks >= 16` should convert 2v2 bridge stalemates into elimination wins.
2. **Mid-Map Derrick Contest Patrol (`infantry.rs`, `engineers.rs`):** On `256`/`320` maps during pre-push macro (`t=240..540s`), escort 1 Engineer with 2 Tanks/Infantry to secure contested midline Derricks (`3.4 -> 4.2` Derricks held) without committing the main wave across the river.
3. **Audit R12 `ai_arena/evolution/round_12/carbon_med.txt` (`genes.rs`):** Check evolved `wounded_kite_hp`, `infantry_screen_cap`, and `wave_min_tanks` for boundary hits.
