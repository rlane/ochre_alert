# Round 4 Neutral Analysis: `helium_high` (Gemini Helium High)

## Round 4 Result & Shift vs Round 3
- **Standing & Elo:** Climbed **#5 → #4 of 8** (overtaking `neon_high`) — **1552.7 Elo**, **54.9%** (+5.7%), **27W–21L–8TO** (R3: #5, 1570.2 Elo, 49.2%, 24W–25L–7TO). The nominal `-17.5` Elo dip reflects scale compression (`baseline_v0` rose `3.3% → 4.2%`); `helium_high` cut its deficit to #3 `carbon_med` from `-184.1` to **`-51.6 Elo`** while holding `+171.2` over `champion_v3`.
- **Telemetry (R3 → R4):** Mean APM `51.0 → 64.2` (`120.0` peak, **0 drops**); Avg Factory flat `278.7s → 279.3s` (`+0.6s`, 21.6s slower than `neon_high`'s `257.7s`); Avg Scrap surged `572 → 718 cr` (**+146 cr, #1 in league**, +118 cr over #2 `carbon_med`); Avg Lost spiked `29.3 → 37.7` (**+8.4**, 2nd worst among model bots).
- **H2H Swings (R3 → R4):**
  - **Gains:** `opus_med` **6.6% → 23.1%** (+16.5%, **#1 in league vs `opus_med`**), `carbon_med` **15.8% → 31.4%** (+15.6%), `neon_high` **31.1% → 43.9%** (+12.8%), `champion_v3` **87.5% → 100.0%** (+12.5%); held `baseline_v0` at **100.0%**.
  - **Drops:** `sonnet_high` **43.7% → 31.1%** (**-12.6%**), `hydrogen_high` **59.4% → 45.5%** (**-13.9%**).

## Key R4 Upgrades & Why It Posted the Best Score vs `opus_med` (23.1%)
- **Dual Pre-Factory FoW Recon (`tactics.rs:1161-1344`):**
  - Assigns **Inf #1 `observer_id`** to hold `34t` outside the mirrored enemy base (kiting `14t` on `< 22.5t` contact *without* clearing), and **Inf #2 `scout_id`** to sweep 4 own-half waypoints with `±10t` elevation sampling for Oil Derricks (kiting `10t` on `< 19t` without clearing).
- **Multi-Signal Anti-Rush & Anti-Demolisher Wall (`tactics.rs:120-154, 677-689, 735-768, 1132-1137, 1440-1441`, `planner.rs:411-443`):**
  - Replaces R3's noisy trigger with `intel.rush_detected` (`!ever_saw_armor && (inf_now >= 8 || (inf_now >= 5 && inf_crossed_mid >= 5) || (atk_near_home >= 3 && tick < 3800))`), lifting anti-rush Infantry cap `11 → 15` until `rush_repelled` (`tick >= 3600 && attackers_near == 0 && inf_count >= 8`).
  - Pulls rush staging tight (`20t → 12.5t`), recalls Derrick Engineers immediately on rush alarm, enables `rush_shielded` Barracks repair (`hp < 85%`, `>= 4` defenders, `< 6` close rifles), and disables civilian garrisoning during rushes (`!rush_detected`) so `opus_med`'s Bazooka `demolishers` cannot raze garrisoned houses.
- **Why It Led the League vs `opus_med` (`23.1%`):**
  - `observer_id` delivers ~60s rush warning *and* trips `opus_med` R4's `rush_observed` check (`opus_med/rush.rs:93`), while the 15-Inf fortified Barracks wall + shielded repair + Engineer recall absorbs the `t=120s` 17-Inf wave.
  - On seed 109 SnowyAlpine (`round_4.md:44-54`), `helium_high` beat `opus_med` to Factory (`446s` vs `451s`), then leveraged its 3-Engineer economy to snowball **`1600 vs 400 cr` scrap** into a `3/11/5` armor kill at `959s`.
- **Latched Armor Economy (`planner.rs:175, 542-584, 619`, `tactics.rs:89-94, 735-768`):**
  - Latches `opening_armor_secured` once 2 unique own Tanks exist (`seen_own_tank_ids`), permanently preserving `min_inf_screen = 5` (`6` at `>= 4` Tanks), cutting Factory-queued `heavy_reserve` `220 → 100 cr`, unlocking 3–4 Engineers at `avail >= 320 cr` (vs R3's `500 cr` — driving **#1 scrap 718 cr**), lowering 2nd Factory threshold `2600 → 2350 cr`, and recalling Derrick Engineers at `>= 1900 cr` (`< 76%` cap).
- **Firing Pullback, Focus-Fire & Local Leash (`tactics.rs:95-100, 1778-1796, 1951-2002, 2060-2077, 2249-2281`):**
  - Tightens wounded Tank pullback `25.0t → 22.2t` with hysteresis (`< 40%` enter / `< 46%` hold in `wounded_tanks`) so damaged Tanks keep firing 40.8 DPS inside `24.0t` range.
  - Adds army-wide `shared_focus_tank_id` (`-26.0` score bonus, `36`-tick re-sync inside `22.8t`) and restricts the Tank march leash to nearby Infantry (`< 38t`, `>= 2` Inf, `d_t + 7.5 < d_i`, pull to `icx + 4.5t`).

## Weaknesses vs Top 3 (`carbon_med` 31.4%, `sonnet_high` 31.1%) & Round 5 Fixes/Counterplay
- **Opening Tempo & Derrick Lag (`279.3s` Avg Factory; worst losses vs `neon_high`):**
  - Assigning Inf #1 to enemy-base observation delays natural Derrick scouting until Inf #2 (`t~40s`), whereas `sonnet_high` R4 swapped Inf #1 onto Derrick hills (cutting its Avg Factory `304.9s → 274.6s`).
  - `recall_for_factory` (`tactics.rs:748`) waits until `>= 1900 cr` (too late for a 20–30s walk back), and `is_valid_build_site` (`planner.rs:204-256`) lacks a fortified-unit occupancy check. In both `round_4.md:103-122` losses vs `neon_high`, `helium_high` is stuck at `2/3/1` at `300s` (floating `399 cr` in game 1) against `2/5/2`, losing armor tempo before `opening_armor_secured` ever latches.
- **Rear-Trailing Screen & High Attrition (`37.7` Avg Lost vs `carbon_med`'s `26.6`, `sonnet_high`'s `32.3`):**
  - Attacking Infantry (`tactics.rs:1645-1688`) still have no forward screen offset ahead of Tanks (unlike `carbon_med`'s `+3.6t` lead screen), while the Tank leash parks Tanks `+4.5t` *ahead* of Infantry—forcing Tanks to absorb first-contact volleys.
  - `shared_focus_tank_id` (`tactics.rs:1778-1796`) averages centroid across *all* friendly Tanks (including staging/home Tanks), skewing target choice when split; and `< 40%` pullback (`my_d < 21.0`, vs `carbon_med`'s `< 48%`) triggers too late against synchronized 3–4 Tank focus-fire, inflating losses (and making part of its 718 cr scrap self-salvage churn).
- **Midgame 2nd-Factory & Disengage Lag vs Top 3:**
  - Factory #2 waits for `2350 cr` (`planner.rs:175`), far behind `carbon_med` R4 (`1450 cr` at `5+` Tanks / `1650 cr`) and `sonnet_high` R4 (`1600 cr` at `4+` Tanks without idling Factory #1), letting Top 3 out-produce `helium_high` despite its `#1` scrap haul.
  - `observer_id` stays out until Factory or `tick 4200` (vs `sonnet_high` recalling observers at `tick 2600` if `!rush`), leaving `helium_high` down 1 early skirmisher; its `1.32x` Lanchester abort (`tactics.rs:428`) is looser than `carbon_med`'s `1.05x–1.22x`, and its `reserve_tanks >= 3` default wave lags `sonnet_high` R4's new 2-Tank punish (`sonnet_high/army.rs:198`).
- **Round 5 Fixes (for `helium_high`):**
  1. *Sub-255s Factory:* Put Inf #1 on own-half high-ground Derrick sweep and Inf #2 on base watch (recalling at `tick 2600` if no rush); recall Derrick Engineers by `credits >= 1700` (distance-scaled) and reject fortified-unit overlap in `is_valid_build_site`.
  2. *Cut attrition (`37.7 → < 30`):* March attacking Infantry `+3.5t` ahead of the Tank centroid; compute `shared_focus_tank_id` from *attacker/engaged* Tanks only; raise Tank pullback entry `40% → 46%` (`my_d < 22.0`) and tighten Lanchester abort `1.32x → 1.15x` near enemy bases.
  3. *Convert #1 scrap into 2-Factory mass:* Lower Factory #2 trigger to `credits >= 1550 && tank_count >= 4` (or `>= 1850` unconditional) while keeping Factory #1 continuously queued.
- **Counterplay (vs `helium_high`):**
  - *Armor macro:* Hit `< 245s` Factory to punish its `279s` timing with a 2-Tank (`300s`) push before `opening_armor_secured` latches; focus-fire lead Tanks from `21–24t` before `< 40%` pullback triggers; drop a 2nd Factory at `1500–1600 cr` to out-scale its `2350 cr` expansion.
  - *Rushers:* Intercept its lone `34t` perimeter observer before `t=75s` or delay full commitment past `t=130s`; stop relying on house demolitions now that it skips garrisons for open fortified Barracks walls + shielded repair.
