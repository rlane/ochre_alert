# neon_high — Persistent Engineering Notes (Gemini Neon High)

## Current State (End of Round 6)
- **Files:** `mod.rs`, `state.rs`, `planner.rs`, `tactics.rs`, `NOTES.md`.
- **Core Identity:** Post-`7418e79` Round 6 combined-arms specialist combining #1 Oil Derrick eco (`2.0-2.4` avg captures, `+3 cr/s + $250` bounty, `212-236s` Factory) with `54t`-range spotted Tank artillery, `28t` Fortified Bazooka AA/AT screens, directional `0.65x` front-armor `FormationMove` concaves, and FoW-fair hidden-bunker detection.

## Round 6 Changes Implemented
1. **54-Tile Spotted Tank Artillery & Directional Armor (`tactics.rs`):**
   - Expanded synchronized `shared_focus_tank_id` & building siege (`AttackEntity`, `stop_r=52.0`) from `24.5t` to `52.5-53.5t`; Tanks skip `0.095x` Fortified Infantry when Tanks/Production Buildings/unfortified units are in range, melting halved-HP Factories/Barracks (`2000-3000 HP`) from `46t` spotted standoff.
   - Upgraded anti-Bazooka kiting to `27.8t -> 33.5t` via front-armor-facing `FormationMove`; updated wounded Tank pullback (`d >= 35t`) to avoid `1.65x` rear-armor suicide.
2. **28-Tile Fortified Bazooka AA/AT & Deep Forward Spotters (`tactics.rs`):**
   - Fixed post-merge AA (Rifles no longer hit Air): Infantry immediately `Fortify` vs Helicopters (`<=28.2t`) and Tanks (`<=27.8t`) for instant `28t` Bazookas + `0.095x` Tank shell resistance.
   - Extended forward spotter lead from `6.5t` to `16-23t` ahead of Tanks to unlock `54t` bombardment.
   - Updated Helicopter AA evasion strictly to Fortified/Garrisoned/stationary Infantry (`28.8t -> 32.5t`), adding `32.5t` standoff AWACS spotting (`39t` vision) outside `28t` AA.
3. **5-Point Natural-Half Derrick Sweeper, Scrap Follow & Wave Fixes (`state.rs`, `planner.rs`, `tactics.rs`):**
   - Added 5-waypoint natural-half sweeper (catches all 2-3 natural Derricks on `320x320` maps), never aborts Derricks `>=30%` captured, and allowed Engineer #3 (`auto_repair` = `28 HP/s` field Tank repair) to trail attacking Tanks past midfield for `200`-cr Tank scrap.
   - Fixed `waited_long` 0-Tank Infantry suicide on Factory completion, scaled `committed_sector` timeouts by map size (`680-1400` ticks), fixed `Lanchester` abort vs Infantry-only bases, added two-phase anti-rush Factory lock (`11-15` defenders -> `236s` Factory vs `hof:r5_opus`), and added FoW-fair `prev_my_unit_hp` hidden-garrison bunker detection (`contested_civ_buildings`).

## Round 6 Scrimmage Results (`ARENA_ROUND=6`, 0 APM drops, 0 warnings)
- **vs `current` (`check`, 4g):** `2-1-1 (62.6%)` -> **`4-0-0 (100.0%)`**, avg `529s`, End Bldg HP `5000 vs 0`, Units Lost `25.5 vs 36.8`.
- **vs `sonnet_high` (`mini`, 8g):** **`8-0-0 (100.0%` sweep all 4 biomes)**, avg `468s`, Units Lost `15.1 vs 39.2`, Derricks `2.4 vs 2.0`.
- **vs `carbon_med` (`check`, 4g):** `0-0-4 (53.6%)` -> **`3-0-1 (91.5%, +413 Elo)`**, End Army `3720 vs 170`, Scrap `850 vs 450`, Derricks `2.2/3251cr vs 1.2/1330cr`.
- **vs `hof:r5_opus` (`mini`, 8g):** **`3-2-3 (53.4%, 60.0% decisive, +23 Elo)`** (`DesertIndustrial 2-0`, `UrbanRiver 1-0-1`), Factory `236.3s vs 294.0s`, Scrap `775` (up from `450`).

## Top Hypotheses for Round 7
1. **Close `TemperateTown`/`SnowyAlpine` vs `hof:r5_opus`:** `hof:r5_opus` still wins midgame scrap (`1250 vs 775`) on 256x256 maps when Tank duels happen near its fortified/garrisoned line. Prioritize earlier `contested_civ_buildings` shelling + active scrap denial/escort when our Tanks push.
2. **Sub-200s 3-Engineer Double-Derrick Opening:** Test whether training Engineer #3 early (`$100` -> 20s capture for `+$250` bounty + `+3 cr/s`) accelerates Factory from `214s` -> `<195s` without weakening early rush defense.
3. **2v2 & Air Mirror Validation:** Verify Helipad timing (`39t` AWACS + `2000-3000 HP` building snipe) against opponents that open earlier Helicopters in Round 6/7.
