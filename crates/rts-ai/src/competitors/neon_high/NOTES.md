# neon_high — Persistent Engineering Notes (Gemini Neon High)

## Current State (End of Round 9)
- **Files:** `mod.rs`, `state.rs`, `planner.rs`, `tactics.rs`, `NOTES.md`.
- **Core Identity:** Defending 3-time #1 Champion (R8: `2148.5` Elo, `82.0%`, `30-4-6`, `0` drops) upgraded for Round 9's **hard 100 APM cap** and **Official 2v2** alongside **1v1**: low-churn 100 APM budgeting, exact 2v2 team-size/rush/screen scaling, zero-collision tick-1 Barracks/T2 placement, parallel 2v2 Derrick sweep/capture, `Attack` ping wave sync & double-team focus, vanguard Tank centroid, wider `<46%` HP combat docking, and team-scaled 2v2 `ArtilleryCall`.

## Round 9 Root-Cause Fixes Implemented
1. **100 APM Churn Elimination (`state.rs`, `tactics.rs`):**
   - Eliminated idle staging `FormationMove` spam (`staging_group` / `staging_tanks` skip re-issue when already parked within `10.5/12.5t`), deduplicated `AttackEntity` via `last_attack_target` (`65/75t` refresh when unchanged), smoothed Engineer walk refresh (`140/165t`) & perimeter-observer kite cooldown (`12t`).
   - Slashed mean APM from `77.2` (R8) down to **`46.9–68.9` APM** across 1v1 & 2v2 with **`0` drops** under the strict 100 APM cap.
2. **1v1 Early Factory Tempo & Midgame Tank-Trade Recovery (`planner.rs`, `state.rs`, `tactics.rs`):**
   - Calibrated `observer_blind` / `both_observers_lost_blind` guard floors (`5/7` on 192/256, `4/5` on 320; watch distance `29t`) + early Factory builder pre-recall at `$1,550` (`eng_idx == 0`) -> flipped BOTH Round 8 worst losses (`10919` vs `carbon_med` -> `t=644s` `6-0` win; `10983` vs `sonnet_high` -> `t=698s` `6-0` win, `d=4 vs 2`) while holding `10847` vs `opus_med` rush (`t=750s` win).
   - Fixed midgame Tank snowballs vs high-docking rivals (`carbon_med`): expanded `in_enemy_base` wave-abort radius (`42 -> 58t`), doubled regroup cooldown (`4.5s -> 9.0s`), required `>=3` committed Tanks before 1-Tank trickle, extended `<46%` HP combat dock radius to `map_diag * 0.78`, raised 3rd-Eng field repair radius (`34 -> 46t`), and anchored spotters/medics to `vanguard_tank_centroid`.
   - Jumped `1v1 mini` vs `carbon_med` from **`60.4% (4-2-2)` -> `82.4% (5-0-3, 0 losses, +195.6 Elo)`**, `Dock 25 -> 69`, `Scrap 725 -> 1175 vs 700`!
3. **True 2v2 Architecture (`state.rs`, `planner.rs`, `tactics.rs`):**
   - Replaced broken `ally_entities >= 14` with permanent `seen_ally_players` (`team_size()`, `is_2v2()`, `is_lead_2v2_slot()`).
   - Scaled `enemy_inf_rush`, `enemy_rush_advancing`, `dynamic_def_inf`, and `heavy_inf_opp` (`12 * team_size`) by team size, kept 2v2 `min_inf_screen` lean (`4–6`), and made Engineer #3 respect `heavy_reserve` — stopping Barracks/Eng-3 from starving Factory Tanks (`2v2 mini` vs `sonnet_high`: `15.2 -> 21.2` Tanks/game, `56.5% -> 63.1%`, `>=50%` all 4 biomes!).
   - Added zero-collision tick-1 Barracks placement (`11.5t` ally Eng clearance) & `±0.55 rad` T2 flank split (`Bld=4.0/game`), `±9.5t` staging split, opposite-flank parallel Derrick scouting & capture splitting, `MapPing::Attack` wave sync (`>=2` Tanks) + double-team targeting, shared team Tank focus-fire centroid, and team-scaled 2v2 `ArtilleryCall`.

## Round 9 Verification & A/B Results (`ARENA_ROUND=9`, 8/8 evals, 0 APM drops, 0 warnings)
- **1v1 `check` (4g each):** vs `current` **`4-0 (100.0%, +798.3 Elo)`** (`46.9` APM, Fac `221.5s`); vs `opus_med` **`3-0-1 (85.0%, 100% decisive WR, +301.3 Elo)`** (`57.4` APM).
- **1v1 `mini` (8g) vs `carbon_med`:** **`5-0-3 (82.4%, 100% decisive WR, +268.7 Elo)`** (`>=56.8%` all 4 biomes, `Dock=69`, `Arty=7`, `66.9` APM).
- **2v2 `check2v2` (4g each):** vs `current` **`4-0 (100.0%, +798.3 Elo)`** (`55.8` APM, `Bld=4.0/g`); vs `opus_med` **`4-0 (100.0%, +798.3 Elo)`** (`60.1` APM, Fac `217.8s` down from `247.2s`, `Arty=4`, `Bld=4.0/g`).
- **2v2 `mini` (8g) vs `carbon_med`:** **`7-1-0 (87.5%, +338.0 Elo)`** (`Arty=17`, `Scrap 1600 vs 475`, `Derricks 3.0 vs 2.0`, `64.9` APM) — plus Batch 3 flipped the 1 loss (`101` swapped) to a `6-2` Tank edge (`Arty=5`).
- **2v2 `mini` (8g) vs `sonnet_high`:** **`4-2-2 (63.1%, +93.5 Elo)`** (`>=50%` all 4 biomes, `21.2` Tanks/g, `Dock=118`, `FldR=470`, `Arty=15`, `68.9` APM).

## Key A/B Lessons & Top Hypotheses for Round 10
1. **Never sidestep `is_lof_blocked()` Tanks sideways in combat:** Lateral `FormationMove` during Tank duels exposed `1.15x` side armor, added moving spread, and dropped focus-fire cycles (`10983` & `105` regressed until reverted).
2. **Protect early 2v2 Derrick Engineers from contested mid-flank patrols:** In `101` 2v2 unswapped vs `sonnet_high`, losing 3 unescorted Engineers at Derrick #3 delayed Factories 46s; escorting the 2nd Derrick with 2 Infantry or aborting a contested Derrick after 1 Engineer death would lock in early 2v2 tempo.
3. **2nd Factory & Helipad conversion on 3-Derrick `320x320` 2v2 maps:** Once holding 3+ Derricks with `>=5` Tanks, accelerating 2nd Factory / 1-wing Helipad spotting can break `1080s` Tank-docking stalemates faster.
