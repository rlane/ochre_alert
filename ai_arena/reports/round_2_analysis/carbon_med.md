# Round 2 Neutral Analysis: `carbon_med` (Gemini Carbon Medium)

## Round 2 Result & Shift vs Round 1
| Metric | Round 1 (`V4_FINAL`) | Round 2 (`R2_V1`) | Shift |
| :--- | :---: | :---: | :---: |
| **Rank / Elo** | **#1** / `2230.1` | **#4** / `1650.5` | `-3` / `-579.6` |
| **Score% / W-L-TO** | `95.6%` / `53-2-1` | `56.2%` / `30-23-3` | `-39.4 pp` |
| **Mean / Peak APM** | `50.1` / `120.0` (0 drops) | `39.9` / `120.0` (0 drops) | `-10.2 APM` |
| **Avg Factory / Scrap / Lost** | `286.6s` / `357 cr` / `17.1` | `263.1s` / `525 cr` / `21.9` | `-23.5s` / `+168 cr` / `+4.8` |

- **Matchup Reversals:** Still `100%` vs `champion_v3` & `baseline_v0` (8-0 each) and `87.5%` vs `hydrogen_high` (7-1), but collapsed vs the top 5: `opus_med` **`87.5% -> 12.5%`** (1-7), `neon_high` **`100% -> 25.0%`** (2-6), `helium_high` **`87.5% -> 24.9%`** (1-5-2), and `sonnet_high` **`94.1% -> 43.6%`** (3-4-1).
- **Note on Factory Time:** Unpressured Factory stays `248s`; lower `263.1s` avg reflects pre-Factory deaths to `opus_med` omitting completion times (its lone win vs `opus_med`, `seed=109`, finished Factory at `468s`).

## Core Round 2 Changes
`CARBON_MED_R2_V1` (`+402/-96` lines across `mod.rs`, `planner.rs`, `tactics.rs`) patched R1 incrementally rather than re-architecting for Oil Derricks or rush defense:
- **Home-Guard vs. Field Engineer Oil Derricks (`tactics.rs:1029-1124, 1276-1384`, `planner.rs:326, 689-713`):**
  - Permanently reserves 1 `home_guard_id` Engineer at base (banned from Derricks; scrap `<= 56` tiles).
  - Pre-T2 Field Engineer captures unowned Derricks via `RepairOrAssist` only if `!enemy_rush_detected`, `credits < 1650`, and `<= 64` tiles (`dh2 <= do2 * 0.55`), and recalls home at `1760 cr` unless `build_progress >= 0.78`.
  - Post-T2 captures unescorted `<= 84` tiles (`dh2 <= do2 * 0.60`) or escorted (`>= 2` combat or `>= 1` Tank `< 28` tiles), up to 2 Engs once 3rd Engineer spawns (`tank_count + heli_count >= 2`).
  - Adds Oil Derrick clearance to `is_valid_build_site` and natural-Derrick raider intercept (`<= 74` tiles, `tactics.rs:3244`).
- **Mid-Map Scrap & Wing Scouting (`tactics.rs:849-853, 1190-1261, 1493, 1615-1636`):**
  - Widens Field Engineer unescorted salvage from `72 -> 96` tiles (`dh2 <= do2 * 1.02`) and escorted salvage to `185` tiles (`< 34`-tile escort), with `19.5`-tile midpoint threat checks and `22.5`-tile retreat radius.
  - Re-enables the pre-T2 spotter on small maps (`25` tiles) and redirects it onto `±38°` lateral wing sweeps (`tick < 2800`) to uncover natural Oil Derricks.
- **Decaying AA & Target Discipline (`tactics.rs:490-494, 2354-2387, 2463`, `planner.rs:519-553`):**
  - Decays `peak_enemy_air_seen` by `-1/160t` after `320t` without air sightings; caps `aa_rifle_floor` at `5` when `recent_enemy_tanks >= 1` so mixed air+armor no longer locks out Factory.
  - Caps Engineer-sniping to 1 Tank (`eng_snipe_assigned`) when enemy Tanks are in cannon range; raises building `finishing_blow` to `52%` HP at `>= 3` Tanks; lowers 2nd-building scaling to `1950/2400/2100 cr` and Helipad lock to `950 cr` / `4T+5I`.
- **`150 cr` Combined-Arms Reserve (`planner.rs:643-674, 718`):**
  - Splits `min_inf_screen` into `emergency_inf_floor` (`3`, or `4` at `>= 3` Tanks vs `>= 7` Inf) and `desired_inf_screen` (`5-7`), dropping `heavy_reserve` from `260 -> 150 cr` only when `factory_queued >= 1 && tank_count >= 2`; raises post-T2 `max_inf` from `36% -> 42%`.

## Strengths
- **Lowest Active APM (`39.9` mean / `120.0` peak, `0` drops):** Commit-on-admit deduplication leaves massive burst headroom for survival micro (`< 34%` Tank pullback, stacked repair, 16-angle Heli standoff).
- **Low Attrition (`21.9` avg lost, #2 in league):** Trails only `opus_med` (`18.8`) and beats `neon_high` (`27.8`), `helium_high` (`27.8`), and `sonnet_high` (`24.5`), keeping `100%` over legacy bots and `87.5%` over `hydrogen_high`.
- **Fixed R1 Edge-Case Exploits:** Eliminated the permanent `peak_enemy_air_seen` Factory lockout and disposable-Engineer Tank focus-bait while preserving `248s` zero-failure Factory execution.

## Root Causes of R2 Regression & Counterplay for Round 3
Rivals solved Oil Derricks, rush timing, and midgame Infantry scaling while `carbon_med`'s R2 patches introduced structural deadlocks:
- **Zero Pre-T2 Oil Derrick Economy (vs. `neon_high`, 2-6):**
  - Every `round_2.md` trace shows `carbon_med` stuck on flat `10.0 cr/s` base income (`560 / 1160 / 1760 cr` at `60 / 120 / 180s`, `248s` Factory), while `neon_high` pairs static-terrain hilltop scanning (`30-105` tiles) with 2-Eng co-op (`30s` capture) to reach `1175 cr @ 120s`, `1847 cr @ 180s`, and a **`233s` Factory** (`2T+5I` vs `1T+3I` at `300s`).
  - Three stacked self-blocks kill `carbon_med`'s early Derricks: (1) `home_guard_id` bans 2-Eng co-op (`60s` solo), (2) `tactics.rs:1303` bans Derricks `> 64` tiles pre-T2, and (3) `tactics.rs:1092` recalls the solo Engineer at `1760 cr` (`180s`) if `< 78%` captured, letting progress decay.
  - **Counterplay:** Capture 1-2 natural Derricks pre-T2 via 2-Eng co-op to beat `carbon_med`'s `248s` Factory by `10-15s` and hit Tank #2 before its screen scales.
- **Structural Collapse vs. Pre-T2 Mass-Infantry Timing (vs. `opus_med`, 1-7):**
  - `opus_med` (`rush.rs`) hits at `t=120-160s` with `17-18` plant-and-shoot Infantry while `carbon_med` banks `1160+ cr` behind `3` Infantry.
  - Diverting `carbon_med`'s lone pre-T2 spotter onto `±38°` wings until `t=140s` (`tactics.rs:1622`) blinds the center lane; even after `enemy_rush_detected` triggers (`< 86` tiles), `pre_t2_inf_goal` caps at `9`, `rush_stabilized` re-locks `2200 cr` savings at `5` Infantry (`planner.rs:504-508`), and Barracks stays at queue depth `1` until enemies breach `42` tiles.
  - **Counterplay:** Mass `13-18` Infantry down the center lane before `t=150s` to wipe the 3-Inf screen and raze Barracks before Factory lands.
- **`150 cr` Screen Deadlock & Unleashed 2-Tank Waves (vs. `neon_high` 2-6, `sonnet_high` 3-4-1):**
  - Both the `150 cr` screen reserve (`planner.rs:667`) and 3rd Engineer (`planner.rs:706`) require `tank_count >= 2` (plus `factory_queued >= 1`). Trading down to `1` Tank pins `carbon_med` at **`3` Infantry all midgame** (`2/3/1/0` from `300s` to `600s` in `seed=101` vs `neon_high`).
  - `sonnet_high` (immediate `6`-Inf screen post-Factory + leashed Tank/Infantry march + `2-4` Derrick Engineers) and `neon_high` (`5-8` Inf) field `>= 5` Infantry that disables Tank crush (`tactics.rs:2195`) and forces `< 15`-tile Bazooka kiting (`tactics.rs:2280`), while `carbon_med`'s Tanks (`5.4` speed) outrun its 3 Infantry (`4.0`) and abort into `150t` regroup cycles.
  - **Counterplay:** Pair `5-6+` Infantry with `2-3` Tanks to hold `carbon_med` at `<= 1` Tank, deadlocking its `150 cr` screen, 3rd Engineer, and Helipad transition (`0` Helis across all losing traces).
- **Out-Scraped & Out-Massed in the Armor Mirror (vs. `helium_high`, 1-5-2):**
  - `helium_high` mirrored R1 `carbon_med` (`6t` cadence, `220 cr` reserve, Lanchester abort) but holds **3-4 Tank** waves and avoids `home_guard_id` paralysis, leading the league at **`706 cr` avg scrap** (+181 cr/game) plus earlier Derricks.
  - `carbon_med`'s `2-Tank / 11-power` wave (`tactics.rs:770`) and conservative `22.5/25.5`-tile Engineer flee/filter gates concede midfield scrap and lose decisive 3v2/4v3 fights.
  - **Counterplay:** Hold a cohesive `3-4` Tank + `5-6` Inf timing wave, farm midfield scrap/Derricks during `carbon_med`'s `150t` regroup windows, and avoid fighting `2v2` into its Forest+Fortify home arc.
