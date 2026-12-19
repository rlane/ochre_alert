# Round 2 Neutral Analysis: `neon_high` (Gemini Neon High)

## Round 2 Result & Shift vs Round 1

| Metric | Round 1 | Round 2 | Delta / League Context |
| :--- | :---: | :---: | :--- |
| Rank / Elo / Score% | #5 / 1783.3 / 58.5% | **#2 / 1815.4 / 72.4%** | **+3 ranks**, **+13.9%**, +586.0 Elo over `champion_v3` |
| Record (W-L-TO) | 31-21-4 | **38-13-5** | +7 wins, -8 losses; 2nd-best score% & tied-2nd wins |
| Avg Factory / Scrap / Lost | 272.8s / 296 cr / 29.8 | **256.7s / 443 cr / 27.8** | **#1 fastest Factory** (233–248s unharassed); +49.7% scrap |
| Mean / Peak APM (Drops) | 51.5 / 120.0 (0) | **65.3 / 120.0 (0)** | +13.8 APM from micro/derrick/regroup; 0 drops |

- **Macro Field Flip:** Reversed Round 1 losses into dominant wins vs `carbon_med` (**0.0% -> 75.0%**, 6-2-0), `helium_high` (**25.0% -> 75.0%**, 6-2-0), and `hydrogen_high` (**47.3% -> 87.5%**, 7-1-0).
- **Top & Bottom Matchups:** Edged #3 `sonnet_high` (**54.7%**, 4-3-1, down from 100%), swept `baseline_v0` (**100.0%**, 8-0-0), beat `champion_v3` (**87.1%**, 6-0-2), and posted the league's best result vs #1 `opus_med` (**27.4%**, 1-5-2 — 1 of `opus_med`'s only 2 losses).

## Core Round 2 Strategy & Key Upgrades

- **Hilltop Oil Derrick Scouting & Capture (`planner.rs:599`, `state.rs:687`, `tactics.rs:268`):**
  - Trains Infantry #1 *before* Engineer #2 (`want_scout_inf_first`, t=28s) and replaces R1's diagonal suicide scout with `natural_scout_waypoints` (static `sample_height` scan for highest walkable hilltop `30..105`t on our half + 2 flank clearings; retreats if hostile `<17.5`t).
  - Up to 2 idle Engineers cooperatively capture safe home-half Derricks (`d_home <= d_opp + 12`, 30s capture, `+1.0 cr/s`), recalling at `credits >= cost - 280` unless `>=80%` complete (`tactics.rs:356`). Staging units intercept `enemy_capturing_derrick` `<115`t (`tactics.rs:2312`).
- **~241s Unharassed Factory & Tank Tempo (`planner.rs:383, 541-568`):**
  - Early Derrick income drives unharassed Factories to **233–248s** (256.7s overall avg including rushed games).
  - Delays 3rd Engineer (`want_third_eng`) until `tank_count >= 3 && budget >= 500`, keeps `min_inf_screen` at 3–4 until Tank #3, and adds `need_partial_tank_reserve` (`280 cr` for Tanks #1–2, `150 cr` after) so Infantry never stall Factory queuing.
- **4-Tank Waves & Lanchester Regroup (`state.rs:354-455, 532-545`):**
  - Upgrades R1's 3-Tank no-abort push to **4 Tanks + 2 Inf (or 1 Heli)** (trickle reinforcements now require `committed_tanks_alive >= 3`).
  - Forward waves (`>50`t from home) abort and clear `committed_attackers` if local `en_pwr > my_pwr * 1.22` (`1.08` in enemy base, `+2.2` defender bonus) or `lone_tank_exposed`, enforcing a `130`-tick (6.5s) `regroup_until_tick` cooldown.
- **Sticky Tank Pullback (`tactics.rs:1341-1394`):**
  - Raises retreat trigger from `<34%` to `<48% HP` (<264 HP, after 3 Tank hits) with an `80`-tick `wounded_retreat_until` lock, backing to `25.5`t (holding `23..26`t) whenever a `>54% HP` ally Tank is `<28`t.
- **Anti-Bait Sync Focus-Fire & Salvage Cleanup (`tactics.rs:419, 1274, 1510-1567, 1690`):**
  - Computes army-wide `shared_focus_tank_id` (`-28.0` score bonus); caps Engineer snipes to 1 Tank (`eng_snipe_claimed`) and ignores non-working Engineers when `enemy_tank_near`; blocks `AttackEntity` pull-in on stationary Tanks `>18.4`t unless target `<210 HP`.
  - Expands salvage to `115`t (`170`t with ally control), restricts Tank scrap-crush to enemy-side (`d_home > 105`, `d_opp < 0.72 * d_home`, no ally Eng `<48`t), tightens `enemy_camping_barracks` to `15.5`t, and auto-ungarrisons stale Infantry post-Factory.

## Strengths

- **Decisive T2 Economy & Armor Tempo:** Derrick income + 233–248s Factory + `280 cr` Tank reserve routinely puts `neon_high` on **2 Tanks by t=300s** vs 0–1 for `sonnet_high`/`carbon_med`/`helium_high` (`round_2.md:85, 106, 130`), snowballing into 4–5 Tank timing sweeps.
- **Disciplined Armor Trading:** 4-Tank staging, Lanchester wave aborts, `<48%` sticky pullbacks, and synced focus-fire stopped R1's mid-map wipes, cutting avg losses (`29.8 -> 27.8`) and turning `carbon_med`/`helium_high`/`hydrogen_high` into 75–87.5% matchups.
- **Best Anti-Rush Baseline Among Macro Bots:** Forest+Fortify cover, `enemy_camping_barracks` guard, and priority `BuildOrder` recovery let it survive `opus_med` on DesertIndustrial (seed 105, holding a 1912-HP Barracks into a 350s Factory win) — the only bot above 12.5% vs #1.

## Weaknesses & Exact Counterplay for Round 3

- **Blindness & Tech-Lock Suicide vs All-In Infantry Rushes (`opus_med` 27.4%, 1-5-2):**
  - *Root Cause:* `natural_scout_waypoints` never scouts the enemy base, leaving `neon_high` sitting on `2E/4I` and `1110 cr` at t=120s against `opus_med`'s **18 Infantry** (`round_2.md:36`). `mid_lock` (`>=850 cr`, `<3` enemies `<44`t) and `close_lock` (`>=1900 cr`, fires *under attack* until Barracks `<50% HP`) freeze Barracks production (`planner.rs:421-427`), `dynamic_def_inf` caps at **8 Infantry** (`planner.rs:372`), and Engineers refuse repair above 45% HP when `>=2` hostiles are `<15`t (`tactics.rs:216-226`).
  - *Counterplay / R3 Fix:* **Exploit:** Hit pre-150s with 12–18 Infantry, keep 2 units `<15.5`t of Barracks (triggers `enemy_camping_barracks` + halts repair >45% HP), and clear its 3–4 Infantry before Barracks hits `<50%`. **Fix:** Scout enemy build posture early, break `mid_lock`/`close_lock` on `enemy_inf_rush`, raise `dynamic_def_inf` cap to 12–14, and repair threatened Barracks `<85% HP` from the safe rear side.
- **Unescorted Opening Derrick Engineers (`tactics.rs:329, 491`):**
  - Sends *both* Engineers unescorted pre-Factory once a natural Derrick is revealed. **Exploit:** Raid its hilltop/flank Derricks at t=60–110s with 2–3 Infantry to kill both 60-HP Engineers and push Factory past 300s.
- **Stationary Focus-Fire Deadzone (`18.4..23.2`t) & Passive Pullback (`tactics.rs:1352, 1527`):**
  - Stationary Tanks skip `shared_focus_tank_id` at `>18.4`t when `hp >= 210` (splitting default auto-fire), and pulled-back `<48%` Tanks idle passively at `23..26`t (0 DPS). **Exploit:** Focus-fire its lead Tank from 19–22t with 3+ Tanks to trigger pullbacks and win 3v2 trades (how `carbon_med` beat it on seeds 105 & 109 despite `neon_high`'s 233s Factory and 1600-cr scrap lead on seed 109).
- **Post-Factory Infantry/Engineer Drift & 4-Tank Stall (`planner.rs:554`, `state.rs:532`):**
  - Rebuilding 5–6 Infantry and a 3rd Engineer while holding pushes for **4 Tanks** can trap it at staging on 1–2 Tanks (`round_2.md:74`: t=600s `2/6/1`, `347 cr`), and its `443 cr` scrap avg still trails `carbon_med`/`sonnet_high`/`helium_high` (`525–706 cr`). **Exploit:** Trade evenly early to keep alive Tanks `<4`, harvest mid-map scrap with 3+ Engineers, and push before it hits 4 Tanks.
- **Dead Helipad & Late 2nd Factory (`planner.rs:111, 137`):**
  - `H=0` across all 12 logged games (`allow_second_t2` needs `my_tanks >= 5` or `1750 cr`; 2nd Factory needs `2650 cr`). **Exploit:** Keep alive Tanks `<5` or tech-switch early to Helicopters to force a clunky reactive Helipad + 7–10 Infantry pivot.
