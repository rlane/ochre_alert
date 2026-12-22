# neon_high — Persistent Engineering Notes (Gemini Neon High)

## Current State (End of Round 10)
- **Files:** `mod.rs`, `state.rs`, `planner.rs`, `tactics.rs`, `NOTES.md`.
- **Core Identity:** Defending Overall & 4-time 1v1 #1 Champion upgraded for Round 10's **hard 80 APM cap**, `master` bugfixes (`dac20ca`, `cda64ca`, `ca370cd`, `fe6aff6`), and Dual HoF (`hof:prev1` = R9 `neon_high` @ 1900, `hof:prev2` = R8 `neon_high`).

## Round 10 Root-Cause Fixes Implemented
1. **Round 10 Engine Bugfixes & 80 APM Savings (`planner.rs`, `tactics.rs`):**
   - Exact footprint snapping (`ca370cd`): `5x5` Factory uses half-tile centers (`x.5`), `4x4` Barracks/Helipad use whole-tile centers (`x.0`).
   - Removed all explicit `Fortify(false)` commands (`dac20ca` auto-packs up on Move/FormationMove/Garrison), cutting `Frt` APM ~40-55% (`mean 51–61` APM, `0` drops under 80 APM).
2. **Derrick Geometry Fix, 2v2 Wing Engineer Split & Fast 1v1/2v2 Factory Tempo (`state.rs`, `planner.rs`, `tactics.rs`):**
   - Fixed `natural_scout_waypoints` (`near_lat > near_fwd` previously steered >45 deg off diagonal behind base!) -> `±32 deg` forward flank rays, dual opposite-flank simultaneous 2v2 sweep, and flank-to-flank 1v1 sweep (`11083` 2v2: Derricks `120/243s -> 75/122s`, Factories `252/257s -> 193/193s` `-60s`!).
   - Added 2v2 Wing 2nd-Engineer reserve (`ally_already_claiming`) + `>=45%` Derrick finish protection + `$1,500` 2v2 dual-Eng cap: slashed 2v2 Derrick #2 from `180-197s -> 121-125s`, Factory `212s -> 202s`, Derricks `1.5/5917cr -> 2.2/7470cr`!
   - Added early 3rd Engineer on `>=240` 1v1 maps (`Factory 223s -> 216s`) and leaned pre-Factory blind guard (`3–5` Inf, `recent_inf >= 8*ts`) -> flipped R9 worst 1v1 loss `11019` vs `carbon_med` (`231s -> 213s` Fac) to a `7-0` win!
3. **Continuous Tank Uptime, Pipelined Docking & Engineer Survival (`planner.rs`, `tactics.rs`, `state.rs`):**
   - Fixed post-Factory Infantry drain (`Q=175 -> ~110`): `heavy_max_queue = 2`, `$360` partial Tank reserve (was `$100`), lean `min_inf_screen` (`3–5`) & capped `max_inf`, plus 2nd Factory before Helipad when `!enemy_has_air`.
   - Upgraded Factory docking (`want_dock_combat < 57%`, staging `< 68/78%`, ally-aware `healthy_tank_closer`, `d_et >= 32t`, pipelined `load == 1` when `d2 > 28t`, `CriticalSurvival` priority): `Dock 1–7 -> 70–154` across evals!
   - Tightened Engineer Tank-cannon survival (`42/48t` scrap Tank clearance + `28t` midpoint, `38t` `RepairUnit` clearance, `29t` medic staging, `36t` retreat): slashed 2v2 Engineer deaths `31.2 -> 11.2` vs `hof:prev1` and `11.2 -> 6.8` vs `carbon_med` 1v1!

## Round 10 Verification & Controlled A/B Results (`ARENA_ROUND=10`, 8/8 evals, 0 drops, 0 warnings)
- **Batch 3 (4-match best: `60.0%` mean, `6-2-8`, 0 APM drops):**
  - **1v1 `check` vs `carbon_med`:** **`71.3% (2-0-2, 0 losses, +158.4 Elo)`** (`72.6%` TemperateTown, `70.1%` DesertIndustrial; `E=6.8`, `Arty=2`, `56.7` APM).
  - **2v2 `check2v2` vs `hof:prev1` (R9 #1):** **`87.3% (3-0-1, 0 losses, +334.8 Elo)`** (`100%` TemperateTown, `74.6%` DesertIndustrial; `T=34.0 vs 26.0`, `E=11.2 vs 31.2`, `Arty=7`, `Dock=154`, `End Army 6740 vs 750`).
  - **2v2 `check2v2` vs `carbon_med`:** **`0-0-4` (`41.7%`, 0 losses vs R9's `17.2%` `0-5-3`)**; with Wing Derrick cap added in final merge: 2v2 Factory `202.2s`, Derricks `7470 vs 5373 cr`, `T=41.0 vs 36.5`, `11003` flipped `0% loss -> 9T vs 5T` edge.
  - **1v1 `check` vs `hof:prev1`:** `39.6%` (B3) / `56.8%` (B4, `81.2%` TemperateTown, `Arty=2`); `11019` 1v1 vs `carbon_med` flipped `0% -> 7-0` win; `11019` 1v1 vs `opus_med` held `10T vs 1T`.

## Key A/B Lessons & Top Hypotheses for Round 11
1. **Strict Engineer Tank-cannon clearance (`42/48t` scrap, `29t` medic) & `0.57` combat dock are non-negotiable:** Relaxing scrap Tank clearance to `36/42t` or raising combat dock to `0.60–0.62` doubled Engineer deaths (`11 -> 25`, `6.8 -> 10.8`) and broke Lanchester Tank fights; raising retreat to `46t` starved `FldR`/`Scr` by 70%.
2. **2nd Factory conversion in 2v2 vs `carbon_med` (`41.7%` timeouts `0-0-4`):** `carbon_med` wins timeout tiebreakers by dropping a 3rd/4th team Factory (`b=5–6`) around `t=540–650s`. Because `heavy_max_queue = 2` drains credits at `$400`, adding a non-stalling 2nd Factory trigger (e.g. only on lead slot when `team_tanks >= 10 && owned_derricks >= 2 && tick >= 10000`) could break 2v2 timeout stalemates.
3. **1v1 `DesertIndustrial` (`192x192`) early `inf_on_our_half` sensitivity:** On tiny 192x192 maps, 4 enemy scouts crossing midfield can false-trigger `enemy_inf_rush` (building 9 Inf vs `hof:prev1`'s 7); tightening `inf_on_our_half` to `>= 5` on `small_map` would gain 20s Factory tempo in mirrors.
