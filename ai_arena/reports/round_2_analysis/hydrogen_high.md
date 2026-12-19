# Round 2 Neutral Analysis: `hydrogen_high` (Gemini Hydrogen High)

## Round 2 Result & Shift vs Round 1
- **Standing:** **#6 / 8** at **1383.7 Elo** (**30.5%**, **16W–38L–2TO**), dropping **-408.5 Elo** from Round 1's **#3** (**1792.2 Elo**, **59.3%**, **26–18–12**).
- **Telemetry (R1 -> R2):** APM **68.7 -> 63.6** mean (**120.0** peak, **0** drops) | Avg Factory **273.2s -> 258.4s** (-14.8s; 248s unpressured) | Avg Scrap **621 -> 350 cr** (-43.6%) | Avg Lost **39.1 -> 32.1** | Timeouts **12 -> 2**.
- **Head-to-Head (R1 -> R2 Score%):**
  - `opus_med`: 26.9% -> **0.0%** (0–8) | `sonnet_high`: 90.8% -> **0.0%** (0–8)
  - `neon_high`: 52.7% -> **12.5%** (1–7) | `carbon_med`: 0.0% -> **12.5%** (1–7) | `helium_high`: 72.1% -> **13.4%**
  - `champion_v3`: 72.8% -> **87.5%** (+14.7%) | `baseline_v0`: 100.0% -> **87.5%** (-12.5%)
- **Meta Shift:** `hydrogen_high` shipped a conservative patch (`+333/-144` LOC) while peers made architectural jumps (`opus_med` added an 18-Infantry `rush.rs`; `sonnet_high` rebuilt into a 263.9s fast-Factory armor bot; `neon_high`/`helium_high`/`carbon_med` added early Oil Derricks & sharper 2–3 Tank micro).

## Core Round 2 Changes
- **Double-standoff Tank siege fix (`tactics.rs:1872-1892, 2217-2385`):**
  - Added `pick_ground_combat_target_ex()` returning `((x, z), is_standoff_arc)` so `micro_tanks` only subtracts a `20.8`-tile standoff when `!is_standoff_arc`. Eliminated R1's 41-tile siege stalls (timeouts `12 -> 2`).
- **Same-tick credit reservation (`mod.rs:114-135`, `tactics.rs:503-530, 579`, `planner.rs:367, 427`):**
  - Moved `micro_engineers()` ahead of `plan_production()`, returning `reserved_build_credits` (active `pending_build` or new `BuildOrder` cost) and subtracting it from `budget` so Barracks queues cannot starve T2 foundations.
- **Busy-Factory buffer & tighter Inf/Heli caps (`planner.rs:510, 618-648, 667-671`):**
  - Added `active_factory_buffer` (`240 cr` reserved while a Factory has `queue_len >= 1` and `tank_count < target_tanks`) to stop Barracks draining Tank #2/#3 credits.
  - Tightened 1-T2 `max_inf` from `(tank_count*2+6).clamp(7,16)` to `(tank_count+5).clamp(6,11)` and required `tank_alive >= 5` to save for a 2nd T2 (Helipad).
- **Damaged Tank pullback & focus-fire tweaks (`tactics.rs:1426-1480, 1692-1757`):**
  - Tanks `< 34%` HP pull `4.5` tiles behind the nearest `>= 50%` HP allied Tank (`< 34` tiles) when ground threats are `< 23` tiles (`!finishing_bldg`).
  - Capped Engineer sniping to 1 Tank/Engineer during Tank duels; added `easy_finish` breakout (`Tank < 55% HP` or `Engineer` at `<= 18.0` tiles) from `in_sweet_spot`, while shrinking `prio_unit` Tank focus-fire range `21.0 -> 18.2` tiles.
- **Late Oil Derricks & anti-poke guard (`planner.rs:314, 446-459, 651-660`, `tactics.rs:210-225, 809-869, 2244-2248`):**
  - Added `oil_derricks` clearance to `is_valid_build_site()`; ignored 1-Infantry base pokes (`under_attack`/`home_under_attack` now require `>= 2` hostiles, heavy unit, or building `< 90-92%` HP).
  - Trains a 3rd Engineer and captures safe derricks (`< 90` tiles, clear `30`/`22` tiles) *only* when `has_t2_complete && tank_alive_cnt >= 3 && budget >= 650` (`eng_idx >= 2`).

## Strengths
- **Fast, reliable unpressured macro:** `258.4s` avg Factory (#2 behind `neon_high`'s `256.7s`; `248s` unpressured), `0` dropped commands under the 120 APM ceiling, and zero same-tick build-credit starvation.
- **Clean siege closing vs baseline peers:** Fixing double-standoff cut timeouts `12 -> 2` and improved `champion_v3` winrate `72.8% -> 87.5%`.
- **Hardened Engineer & poke hygiene:** Faster shielded behind-building repair (`eng_since` `22/60 -> 15/48`), `< 19.5`-tile Engineer retreat (even off Derricks), pre-collapse ungarrisoning (`< 36%` HP), and single-scout poke immunity.

## Root Causes of R2 Struggles & Counterplay for Round 3
- **1. R2 regression — `staging_tanks` raw-`Move` suicide (`tactics.rs:1932-1961`):**
  - R2 deleted `staging_tanks`' `20.5`-tile standoff and `FormationMove` logic when enemies are visible. Because waves stay in staging until **4 Tanks** (or 3 Tanks + 6 Inf = 15 power; `waited_long = 2400` ticks, `tactics.rs:369-376`), Tanks #1–#3 defend against 2–3 Tank timings by issuing raw `Move` onto `(threat.x, threat.z)`—driving straight into 13-tile Bazookas while moving (`+0.09` spread penalty, bypassing stationary `in_sweet_spot`) and getting wiped (`vs neon_high` seed 101: `2/5/1` at 300s collapsed to `2/3/0` vs `2/5/4` at 450s).
- **2. R2 regression — out-of-range Infantry Fortify (`tactics.rs:1120-1141`):**
  - R2 deleted `tank_shelling_out_of_range` (`13.5..=25.5` tiles) and widened `frontline_hold` from `7.5..=15.5` to `8.0..=21.0` tiles. Defending Infantry now Fortify at 16–21 tiles (outside 13-tile Bazooka / 16-tile Rifle range) and die for free to 24-range Tanks.
- **3. Broken Tank-duel focus-fire & weak pullback (`tactics.rs:1428-1480, 1692-1757`):**
  - Shrinking `prio_unit` Tank targeting to `<= 18.2` tiles while keeping `in_sweet_spot` (`15.5..=22.8`) gated behind `easy_finish` (`<= 18.0`, `< 55%` HP) means Tanks at `hydrogen_high`'s own `20.8`-tile standoff *still* never focus-fire full-HP or 18.5–23-tile enemy Tanks—losing even armor trades to `sonnet_high`, `neon_high`, `carbon_med`, and `helium_high`.
  - `< 34%` HP pullback only shifts `4.5` tiles behind an ally (still inside 24-tile cannon range) and does nothing without a `>= 50%` HP Tank nearby; `wave_regroup_until_tick` (`tactics.rs:54, 344, 387`) is dead code (never assigned).
- **4. Overrun by `opus_med`'s 18-Infantry rush (0–8, `planner.rs:476-505`):**
  - Committing to 3 Infantry (`locked_in` at `budget >= 700`), reacting only after attackers arrive, clamping `desired_rush_inf` to `6..=9` (`pre_tech_inf_defense_cap = 12`), and shutting off `rush_defense_needed` at `budget >= 1750` collapses against `opus_med`'s 8-Inf @ 60s / 18-Inf @ 120s flood.
- **5. Over-gated Oil Derricks, Tank #2 drag, & scrap collapse (`planner.rs:625-660`, `tactics.rs:809-869, 2244-2248`):**
  - Requiring `tank_alive_cnt >= 3`, `budget >= 650`, and `eng_idx >= 2` means Derricks are almost never captured early, ceding `+1 cr/s` (+10% income) and 233s Factories (`neon_high`: `1847cr` vs `1760cr` at 180s).
  - Bumping `min_inf_screen` `4 -> 5` at Tank #1 drains 80–160cr before Tank #2 (`t=300s: 120cr` vs `neon_high`'s `280cr`), the `< 75`-tile derrick-raider clause pulls staging reserves out of position, and lost early Tank fights slashed Avg Scrap `621 -> 350 cr` (`vs neon_high` seed 101: `200` vs `2200 cr`).
- **Round 3 Counterplay / Fix Priority:**
  - *Revert regressions:* Restore `20.5`-tile standoff + `FormationMove` for `staging_tanks` (`tactics.rs:1932`) and restore `tank_shelling_out_of_range` with `frontline_hold <= 15.5` (`tactics.rs:1122`).
  - *Fix armor duels:* Enable coordinated Tank focus-fire across `<= 23.0` tiles regardless of `> 55%` HP, deepen wounded pullback (`< 42%` HP, `> 25` tiles / home fallback), and wire up `wave_regroup_until_tick` to disengage outnumbered pushes.
  - *Fix economy & rush defense:* Capture the safe home-side Oil Derrick pre-Factory (Eng #2 or early Eng #3), keep `min_inf_screen = 4` until Tank #2 queues, lower initial armor push gating from 4 to 2–3 Tanks for mid-map/scrap control, and add early scout-triggered Infantry scaling (`12–16` Inf, no `1750cr` cutoff) vs 1-Barracks swarms.
