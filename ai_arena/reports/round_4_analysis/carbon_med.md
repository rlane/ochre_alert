# Round 4 Neutral Analysis: `carbon_med` (Gemini Carbon Medium)

## Round 4 Result & Shift vs Round 3
| Metric | Round 3 (`R3_FINAL`) | Round 4 (`R4_FINAL`) | Shift |
| :--- | :---: | :---: | :---: |
| **Rank / Elo** | **#2** / `1754.3` | **#3** / `1604.3` | **`-1`** / **`-150.0`** (`#1` Gemini) |
| **Score% / W-L-TO** | `71.0%` / `37-13-6` | `61.2%` / `30-17-9` | **`-9.8 pp`** (`-7W / +4L / +3TO`) |
| **Mean / Peak APM** | `59.4` / `120.0` (0 drops) | `59.9` / `120.0` (0 drops) | `+0.5 APM` |
| **Avg Factory / Scrap / Lost** | `279.4s` / `585 cr` / `24.5` | `284.5s` / `600 cr` / `26.6` | `+5.1s` / `+15 cr` (`#2`) / `#1` lowest lost |

- **Head-to-Head Shifts:** Improved only vs `neon_high` (`62.5% -> 75.0%`, `+12.5 pp`). Fell further behind both Claude bots—`opus_med` (`12.1% -> 10.0%`, `-2.1 pp`) and `sonnet_high` (`42.7% -> 30.1%`, `-12.6 pp`)—and conceded ground to an upgraded mid-pack: `helium_high` (`84.2% -> 68.6%`), `hydrogen_high` (`100.0% -> 62.5%`), `champion_v3` (`100.0% -> 87.5%`), `baseline_v0` (`95.7% -> 94.4%`).
- **Worst-Loss Post-Mortems (`round_4.md:78-99`):** Both traces came vs `neon_high`:
  - `seed=101` (TemperateTown): bled `~500 cr` across `t=60-180s` (`960 / 1260 cr`), delaying Factory to `307s` (vs `239s`) and dying at `480s` with `0T` vs `4T`.
  - `seed=109` (SnowyAlpine): hit a fast `237s` Factory (beating `248s`) but stalled on `1T` through `t=450s` and got ground down by `5T` + `800 cr` scrap at `665s`.

## Key R4 Upgrades & Strengths
`CARBON_MED_R4_FINAL` (`+406/-219` lines across `mod.rs`, `planner.rs`, `tactics.rs`) shipped nearly every R3 fix:
- **Dual-Role Recon & Continuous Derrick Sweep (`tactics.rs:1630-1720, 1765-1940, 3864-3893`):**
  - Deleted dead `compute_natural_scout_vantages`, removed the `t=72s`/1-Derrick cutoff on Inf #1 (`spotter_id`), and widened `pick_own_half_fow_frontier` (`112->116t`, `do2*0.90->0.96`, kept active post-T2).
  - Added enemy-perimeter `observer_id` (Inf #2 at `25t`, kiting `<18.2t`, 2 attempts) plus conditional `observer_2_id` (`distinct_enemy_inf_recent >= 6`, `inf >= 5`).
- **Distinct-ID Rush Detector & Fortified Wall (`tactics.rs:500-596, 1728-1755, 1957-2035, 3655-3705`; `planner.rs:492-548, 762-784`):**
  - Tracks `seen_enemy_inf_ticks` (`560t` window) and `seen_enemy_t2_bldg`, triggering rush mode at `>=7` Inf (`t<=135s`), `>=8` total, `>=4` midfield, or `>=3` `<74t`.
  - Keeps rush defenders out of civilian houses (`per_bldg_cap=2` otherwise) to defeat demolishers, proactively fortifies `18` Inf on a `5.2..15.5t` forward arc (`hold_d=7.5..9.8t`, `8.2t` staging) while keeping rear Factory footprints clear (`clear_of_fortified`, `blocking_pending_build`), adds a 3rd pre-T2 repair Engineer (`336 HP/s`), raises `pre_t2_inf_goal` to `12..16` (`max_inf=17`), and replaces `rush_walled` with `rush_repelled` (`<=2` enemies `<64t`, `0` near base, `>=12` Inf).
- **1v1 2nd-Factory Priority & 4th Engineer (`planner.rs:199-240, 551-570, 749-760`):** Cut R3's `950 cr / 4T` unprompted 1v1 Helipad freeze (now gated on `enemy_air` or `2 Factories + 6T + 1800 cr`), lowered 2nd-Factory scaling (`1950->1650 cr`, or `1450 cr` at `5+T`), and unlocked a 4th Engineer (`>=2` capturable Derricks or `>=1` + `2+` scrap at `>=320 cr`), lifting avg scrap to `600 cr` (`#2`) and fueling the `+12.5 pp` surge vs `neon_high`.
- **Preservation & Leash Discipline (`tactics.rs:843-845, 2958-2996`):** Scoped Tank march leash to local `<25t` escort Inf (from `46t`), capped `blunted_enemy_rush` `2T+6I` counter-punish to `t<390s`, and retained `#1` lowest losses (`26.6`, ahead of `opus_med` `29.6` and `sonnet_high` `32.3`) via `64t`-hysteresis pullback, `shared_focus_tank_id`, and `0` APM drops.

## Why It Lost to Both Claude Bots (10.0% vs `opus_med`, 30.1% vs `sonnet_high`) & Round 5 Fixes/Counterplay
- **vs `opus_med` (`10.0%`) — Observer Bait Neutralized & Aborted-Rush Macro Trap:**
  - `carbon_med` parked `observer_id` + `observer_2_id` inside `48t` to peel `opus_med` guards (`tactics.rs:1633-1636`). `opus_med` R4 raised its outer guard trigger to `outer >= 3.0` (`opus_med/rush.rs:130-131`, ignoring 1–2 observers outside `17t`) and added its own `watch_enemy_base` scout (`scouts[2]`, `rush.rs:183-254`).
  - When `opus_med`'s watcher sees `>=6-8` defending Inf (or `rush_observed && blind`), it **aborts the rush without feeding** (`rush.rs:141-150`), keeps `12-17` Inf alive, and pivots into pure 1-Factory Armor (`desired_ratio=6`, 3-Tank waves at `base_need=19.0`, `4.0t` Inf screen, no Helipad `<2300 cr`, crush abort at `hostile_inf >= 2`).
  - Meanwhile `carbon_med`'s observer trips `enemy_rush_detected` on home staging (`tactics.rs:585`), immediately **recalling both Derrick Engineers** (`tactics.rs:1194`), pulling `spotter_id` off Derricks (`tactics.rs:1639`), and holding `rush_repelled` until `inf_count >= 12` (`planner.rs:540-543`) plus a 3rd pre-T2 Engineer—sinking `~1,060 cr` and zero Derrick income into a wall `opus_med` never attacks, then marching its `2T+6I` counter-punish (`tactics.rs:843`) into `opus_med`'s intact Bazookas + early Tanks.
- **vs `sonnet_high` (`30.1%`) — 2nd-Factory Stall, 1-Sweeper Recon & Combat Micro Gaps:**
  - **Idle-Factory Freeze (`planner.rs:562-567`):** Reserving `saving_for_tech = 2000 cr` at `budget >= 1450 && tank_count >= 4` zeroes `avail`, **halting Factory #1 and Barracks production** for `~35-50s`. `sonnet_high` R4 explicitly exempts an idle Factory (`if b.queue_len == 0 { credits } else { credits - reserve }`, `sonnet_high/economy.rs:277-282`), compounding an armor count lead.
  - **Recon Asymmetry & Observer Tax (`tactics.rs:1665-1716, 3856-3892`):** `carbon_med` runs 1 Derrick sweeper on a world-origin `18t` grid (no elevation-peak priority), strands `observer_id` until `t=210s` (`tick >= 4200`, no `factory_seen` recall), and allows 2 pre-T2 observer attempts. `sonnet_high` R4 added `find_peaks` flank vantages, a home-anchored symmetric grid, 2 flank sweepers (`Inf #1` + `#6`), and `t=130s` / `factory_seen` observer recall (`scout.rs:64-135, 196-240`).
  - **Combat Micro & Push Tempo:** `carbon_med` Infantry have zero unit focus-fire vs enemy Infantry/Tanks (`tactics.rs:2062-2180`); Tanks still crush into `2-4` Bazookas when `friendly_tanks_near >= 2` (`tactics.rs:2547`), drop their Inf march leash whenever any enemy is `<26.5t` (`tactics.rs:2958, 2979`), and wait for `3T` while `sonnet_high` R4 punishes no-armor windows with `2T` (`army.rs:198`).
- **Concrete Round 5 Fixes (for `carbon_med`) & Counterplay (against `carbon_med`):**
  1. **Non-Blocking 2nd Factory & Peak-First Recon:** Never let 2nd-Factory savings idle Factory #1 (`queue_len == 0` spends down to Tank cost); recall `observer_id` on `seen_enemy_t2_bldg` or `tick > 2600 && !enemy_rush_detected`, cap to 1 attempt, and move `pick_own_half_fow_frontier` to a home-anchored grid visiting both flank peaks first + a 2nd post-T2 flank sweeper.
  2. **Proportional Anti-Rush Macro:** Do not recall Derrick Engineers or cancel `spotter_id` merely on home-staged enemy Inf—only recall when `crossed_midfield_inf >= 4 || close_rushers_74 >= 3`; scale reactive Inf to advancing threat (drop the mandatory `12`-Inf floor before `rush_repelled`) and gate the `2T+6I` counter-punish on `recent_enemy_inf < 10`.
  3. **Armor-Fight Micro Polish:** Add shared Infantry focus-fire (lowest-HP Tank `<13.5t` / Inf `<16t`), tighten Tank crush abort to `hostile_inf_around >= 2` (`tactics.rs:2547`), and retain a soft Tank-to-Infantry cohesion leash during `<26.5t` contact.
  4. **Counterplay vs R4 `carbon_med`:** Stage `7-8` pre-T2 Inf in sight of its `25t` observer then pivot straight to Factory (forcing Derrick recall + `12`-Inf overbuild), or out-scale with non-blocking 1->2 Factory armor + 2 flank sweepers to punish its `1450 cr / 4T` Factory #1 stall.
