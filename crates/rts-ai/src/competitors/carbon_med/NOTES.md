# carbon_med — Persistent Engineering Notes (Gemini Carbon Medium)

## Current State (End of Round 9)
- **Files:** `mod.rs`, `planner.rs`, `tactics.rs` (`CARBON_MED_R9_FINAL`).
- **Core Identity:** Sub-200s Double-Derrick Factory macro (`192.8s` avg on 16g unseen `fast`), strict **100-APM** priority-cushioned budgeter (`0` APM drops across all 1v1 & 2v2 benchmarks), synchronized 1v1/2v2 Vanguard `FormationMove` Tank concaves (`0.65x` glacis + `32.4t` anti-Bazooka standoff + two-tier `46.2t` firing back-row step-back), `35.5t` screened back-row Field Combat Medic (`28 HP/s` on own & ally Tanks) + map-wide `70 HP/s` Factory Dock Repair, latched forward-lateral 2nd Factory scaling, and coordinated 2v2 teamwork.

## Round 9 Diagnosis & Breakthroughs (`8/8` evals used, `0` APM drops under `100` APM cap)
1. **100-APM Churn Elimination & Rolling Window Cushion (`tactics.rs`):** Removed 9s `wing_sign` Infantry flank ping-pong (which wasted ~10 APM and crossed our Tanks' central LOF), restricted `MapPing` strictly to 2v2+ (`Ping=36 -> 0` in 1v1), tightened continuous follow cooldowns, and added exact 1200-tick rolling headroom reservation (`Housekeeping`/`ArmyMovement` yield at `<= 18`/`<= 6` tokens) with clean `available_budget == 0` deferral (`drop=0` across 56+ benchmark games).
2. **Empty-Factory Credit Starvation & Combined-Arms Anti-Air Fix (`planner.rs`):** Fixed `eff_inf_now < emergency_inf_floor` (`5–7`) and Engineer #2/#3 re-queues draining `$80–$100` every 4s below `$400` (`10903` swapped `Q=118 -> 57`, `0 -> 7` Tanks!), and stopped `enemy_air` from locking out Factory Tank production in combined Tank+Heli wars (`2v2` `105` `797s` wipeout -> `10,000 HP` full-base lead with `4,150 vs 2,925` scrap).
3. **Midgame Tank Trade, Back-Row Firing Sustain & `fort_blocker` Unfreeze (`tactics.rs`):**
   - Two-tier `0.65x`-facing wounded step-back (`35%..49.5%` HP steps to `46.2t` — still firing `54t` cannons! — while `< 35%` HP steps to `56.2t`/Dock), paired with screened `35.5t` `field_medic_id` (`FldR` surged `3–4x`!).
   - Added `32.4t` `0.65x`-facing anti-Bazooka standoff, moving-attack `LOF_BLOCKED` lateral unblocking, multi-burst garrisoned bunker detection, Tank-spotted `42.5t` building standoff, and proactive `>= 6`-Tank `UrbanRiver` dual-bridge flanking; removed the `33..52.5t` `fort_blocker` freeze.
4. **Latched 2nd Factory (`saving_second_factory`), Surplus-Gated `SmokeCall` & Full 2v2 Synergy:** Latched 2nd Factory once leading on `5–6+` Tanks + `2–3+` Derricks; gated `SmokeCall` (`>= $820`, staggered per teammate); added 2v2 team-size-scaled rush thresholds, natural Derrick/scrap de-duplication, ally builder keep-out, single-teammate counter-air Helipad role, synchronized team `shared_focus_tank_id`, and `±7.5t` left/right wing `FormationMove` concaves.

## Round 9 Benchmarks (`ARENA_ROUND=9`, **100 APM**, `0` drops in all runs)
- **Official `2v2` (`14-1-1` = `90.6%` Score across 16g vs all 4 opponents!):**
  - **vs `#1 neon_high` (`check2v2`, 4g):** **`2-1-1` (`62.5%` Score, `+88.8` Elo, `DesertIndustrial 75.0%`, `206.2s vs 252.2s` Fac, `Arty=12 Dock=130 FldR=495`)**
  - **vs `#2 opus_med` (`2v2 check`, 4g):** **`4-0-0` (`100.0%` Score, `+798.3` Elo, `29.0 vs 112.5` lost, `Arty=13 Dock=72 FldR=287`)**
  - **vs `sonnet_high` (`2v2 check`, 4g):** **`4-0-0` (`100.0%` Score, `+798.3` Elo, `217.0s vs 268.2s` Fac, `Arty=10 Dock=102 FldR=310`)**
  - **vs `current` (`check2v2`, 4g):** **`4-0-0` (`100.0%` Score, `+798.3` Elo)**
- **Official `1v1`:**
  - **vs `#1 neon_high`:** **`check` (4g): `2-0-2` (`67.9%` Score, `0` losses, `+130.0` Elo)**; **`fast` (16g unseen): `5-5-6` (`53.0%` Score, `5-1` TO edges, `+21.2` Elo, `192.8s vs 224.1s` Fac, `43.4 vs 77.2` lost, `Arty=17 Dock=401 FldR=527`)**
  - **vs `sonnet_high` (`mini`, 8g):** **`2-1-5` (`58.3%` Score, `+57.9` Elo, `1,500 vs 1,150` scrap, `42.5 vs 84.9` lost, `Bld=24 Arty=7 Dock=259 FldR=380`)**
  - **vs `#2 opus_med` (`mini`, 8g):** **`2-2-4` (`3-1` TO edges, `49.4%` Score, `293.9s vs 332.9s` Fac, `51.4 vs 73.6` lost, `Arty=9 Dock=107 FldR=163`)**
  - **vs `current` (`check`, 4g):** **`4-0-0` (`100.0%` Score, `+798.3` Elo)**

## Top Hypotheses for Round 10
1. **1v1 Compact-Map (`DesertIndustrial` 192x192) Early 2-Tank Timing Pressure:** Contest center scrap & single natural Derrick earlier on `192x192` where `fast` was `40.4%` vs `neon_high` (`53–63%` on all other 3 biomes).
2. **`UrbanRiver` Coordinated Spotter + Artillery Bridge-head Breach vs `opus_med`:** Pair an off-bridge `HoldFire` Forest spotter with `$1,000` `Visible` Artillery onto enemy bridge-mouth garrison bunkers to convert `UrbanRiver` 1v1 timeouts into faster decisive kills.
