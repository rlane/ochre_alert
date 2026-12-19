# Round 3 Neutral Analysis: `hydrogen_high` (Gemini Hydrogen High)

## Round 3 Result & Shift vs Round 2
- **Standing:** **#6 / 8** (unchanged) at **1438.8 Elo** (**+55.1** vs R2's 1383.7), **34.1%** score (**+3.6%** vs 30.5%), **16W–35L–5TO** (R2: 16–38–2).
- **Telemetry (R2 -> R3):**
  - APM **63.6 -> 63.7** mean (**120.0** peak, **0** drops) | Avg Factory **258.4s -> 259.0s** (#1 fastest in field; 248s unpressured).
  - Avg Scrap **350 -> 407 cr** (+16.3%, still trailing `sonnet_high` 600 / `carbon_med` 585 / `helium_high` 572) | Avg Lost **32.1 -> 31.6** | Timeouts **2 -> 5**.
- **Head-to-Head (R2 -> R3 Score%):**
  - **Gains:** `helium_high` 13.4% -> **40.6%** (+27.2%) | `sonnet_high` 0.0% -> **25.0%** (+25.0%) | `baseline_v0` 87.5% -> **96.4%** (+8.9%)
  - **Flat:** `opus_med` 0.0% -> **0.0%** | `neon_high` 12.5% -> **12.5%**
  - **Drops:** `carbon_med` 12.5% -> **0.0%** (-12.5%) | `champion_v3` 87.5% -> **64.5%** (-23.0%)
- **Meta Context:** A modest R3 patch (`+198/-64` LOC across `planner.rs` & `tactics.rs`) restored armor trading vs mid-table peers (`helium_high`, `sonnet_high`), but `carbon_med` (`+603` LOC in `tactics.rs`) and `opus_med`/`neon_high` widened the gap in Derrick tempo, rush execution, and Lanchester wave discipline.

## Key Round 3 Upgrades
- **Reverted `staging_tanks` raw-`Move` regression (`tactics.rs:2014-2063, 2371-2375`):**
  - Restored `20.5`-tile standoff + `FormationMove` (`spacing >= 4.6`, `d` in `22.5..=44.0` tiles) when `visible_ground_enemy && !is_standoff_arc`.
  - Deleted the `< 75`-tile Derrick-raider lure from `pick_ground_combat_target_ex()`, stopping staging reserves from pulling out of position.
- **Reverted out-of-range Infantry Fortify regression (`tactics.rs:1074, 1146-1197`):**
  - Restored `tank_shelling_out_of_range` (`13.5..=25.5` tiles without non-Tank threats `< 17.5` tiles) and tightened `frontline_hold` from `8.0..=21.0` back to `7.5..=15.5` tiles.
  - Widened anti-crush `tank_closing` (`12.5 -> 14.5` tiles) and scout kite radius (`15.0 -> 16.5` tiles).
- **Coordinated Tank focus-fire (`tactics.rs:1478-1488, 1768-1825`):**
  - Added group-centroid `shared_focus_tank` (lowest HP% + distance within `26.0` tiles, `-22.0` target score bonus).
  - Extended `prio_unit` Tank focus range `18.2 -> 23.0` tiles (for `< 68%` HP, `<= 18.2` tiles, or moving Tanks) and added `focus_finish` + `eng_snipe_ok` (`<= 20.0` tiles) breakouts from stationary `in_sweet_spot`.
- **Deeper wounded Tank pullback (`tactics.rs:1497-1550`):**
  - Raised trigger `< 34% -> < 36%` HP (threat scan `< 23.5` tiles, cooldown `14 -> 12` ticks) and projected retreat along the threat->ally vector to `(d + 5.5).max(25.0)` tiles (outside 24-tile cannon range, replacing R2's shallow `ax + 4.5`).
- **Earlier post-Factory Derrick & macro/rush tweaks (`planner.rs:88, 475-502, 628, 659, 675-692`, `tactics.rs:309-379, 664-701, 852-900`):**
  - Lowered 3rd Engineer / Derrick unlock from `tank_count >= 3, budget >= 650` to `tank_count >= 2, budget >= 560` (`max_d_r` `90 -> 95`, danger clearance `30/22 -> 26/19`), added a pre-Factory Derrick recall (`>= 1650cr` unless `>= 80%` done), and held `min_inf_screen = 4` until `tank_count >= 2` (was `== 0`).
  - Nudged wave launch (`reserve_power 15 -> 14`, `committed_tanks_alive 4 -> 3`, `waited_long 2400 -> 2100`), bumped `desired_rush_inf` `6..=9 -> 9..=13` with `barracks_max_q >= 2`, and raised `near_factory_finish` rush escape to `2100cr` + `>= 9` Inf.

## Why It Still Finished #6 (0% vs `opus_med` & `carbon_med`, 12.5% vs `neon_high`) & Round 4 Fixes/Counterplay
- **1. Unwired rush memory & surviving `1850cr` cutoff (0% vs `opus_med`, `planner.rs:88-91, 475-499`, `tactics.rs:55-56, 233`):**
  - Raised `inf_rush_detected` threshold `5 -> 7` visible Infantry and left `recent_enemy_inf_peak`/`recent_enemy_inf_tick` as **dead code** (`let _ = ...` at `tactics.rs:233`). Once the lone scout dies/kites, `enemy_inf_seen` drops to `0`, `locked_in` (`budget >= 700`) freezes Barracks at 3 Inf, and despite the comment claiming "no 1750cr cutoff", line 479 still hard-gates `rush_defense_needed` on `budget < 1850.0`—letting `opus_med`'s 17-Inf wave (`HOLD_R = 8.5`) steamroll 3–4 defenders before Barracks wakes up at `< 60%` HP.
- **2. Dead pre-Factory Derrick logic & zero-Derrick midgames (0% vs `carbon_med`, 12.5% vs `neon_high`, `tactics.rs:664-701, 852-857`):**
  - R3's pre-Factory Derrick recall (`tactics.rs:664-701`) is **unreachable dead code**: section 3b (`tactics.rs:852-857`) still requires `has_t2_complete && tank_alive_cnt >= 2 && eng_idx >= 2`. `neon_high` and `carbon_med` co-op capture their natural Derrick pre-Factory (30s with 2 Engs, recalling ~1940cr) for `+1 cr/s` (+10% income).
  - Both worst losses (`vs neon_high`, seed 101) confirm **0 Derricks** for `hydrogen_high` (credits at 300/450/600s are exact 20cr multiples: `280/180/80` and `200/200/260`, vs `neon_high`'s non-20-multiple `71/191` and `346/286`), compounding into a Tank/scrap deficit (`t=893s`: `0` vs `5` Tanks, `800` vs `1400` scrap).
- **3. Half-wired Tank focus-fire, conditional pullback, & close-range staging dive (`tactics.rs:390, 1497-1550, 1762-1825, 2052-2063`):**
  - `in_sweet_spot` (`1762-1779`) and `prio_unit` (`1799-1801`) still block focus-fire on full-HP Tanks at `18.3..=23.0` tiles (`>= 68%` HP), so opening volleys at `20.5–20.8` standoff split across targets instead of insta-deleting one Tank.
  - Pullback (`1497-1550`) still requires `healthy_ally.is_some()` (`>= 50%` HP within 34 tiles), so solo or mutually bruised Tanks in early 1v1/2v2 fights never retreat and feed `200cr` scrap (seed 101 game 1: despite `800` vs `0` scrap, `2/4/1` @ 450s collapsed to `2/4/0` vs `2/5/3` @ 600s).
  - At `d <= 22.5`, `staging_tanks` (`2052-2063`) still issues raw `Move` directly onto `(tx, tz)` (walking into 13-tile Bazookas); `wave_regroup_until_tick` (`tactics.rs:390`) remains dead code, letting `carbon_med` out-trade it (`Avg Lost` 24.5 vs 31.6) via Lanchester regrouping.
- **4. Late wave launch cedes 300s–450s map control (`tactics.rs:371-379`):** Waiting for `reserve_tanks >= 4` or `3 Tanks + 5 Inf` (`power >= 14`) surrenders mid-map Derricks and scrap fields during the 2-Tank window (`Avg Scrap 407` vs `carbon_med` `585`).
- **Round 4 Fixes & Counterplay Priority:**
  1. **Latch rush memory & remove `1850cr` cap (`planner.rs:88, 475-502`, `tactics.rs:55-56, 233`):** Persist `recent_enemy_inf_peak` (~1800-tick decay) on sighting `>= 5` pre-Factory Inf; remove `budget < 1850.0` when `inf_rush_detected`, scale Barracks to 11–14 Inf (with `<= 12`-tile fortify/garrison arcs), and resume Factory only when `enemies_within_70 == 0 && inf_count >= 8` or `inf_count >= 12`.
  2. **Enable pre-Factory co-op Derrick capture (`tactics.rs:664-701, 852-857`):** Let both opening Engineers co-op capture a safe home-half Derrick (`<= 100` tiles, no rush) while `< 1850cr`, recalling at `>= 1880cr` (unless `>= 80%` done) so Factory still hits ~248s with `+1 cr/s` already online.
  3. **Fix Tank-duel focus-fire, solo pullback, & `d <= 22.5` staging (`tactics.rs:1497-1550, 1762-1825, 2052-2063`):** Allow `shared_focus_tank` focus-fire up to `23.0` tiles regardless of `>= 68%` HP (zero forward walk); add home-anchored pullback at `< 38%` HP even when `healthy_ally.is_none()`; replace `d <= 22.5` raw `Move` in `staging_tanks` with hold/backoff standoff (`19.5–21.0` tiles).
  4. **Wire Lanchester regrouping & earlier 2-Tank presence (`tactics.rs:371-415`):** Activate `wave_regroup_until_tick` to disengage when local enemy combat power exceeds friendly power by `>= 1.4x` far from home, and contest mid-map scrap/Derricks once 2 Tanks + 4 Inf are online.
