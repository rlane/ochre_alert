## Module Map
- `mod.rs` — `Competitor`, `EvolvableBot` (`genome_epoch() = 1`), `CompetitorBot` wiring and decision cadence.
- `genes.rs` — 8 tunable thresholds (`tank_reverse_hp`, `tank_dock_hp`, `attack_power_ratio`, `min_attack_tanks`, `flank_share`, `inf_target_cap`, `heli_tech_supply`, `artillery_min_value`).
- `genome.json` — Clean epoch-1 genome file (`round: 0, epoch: 1, genes: {}`; never hand-tuned).
- `cmd.rs` — Priority-sorted `CmdQueue` applying deferred `CmdEffect`s only to APM-admitted commands (clears `arty_save_until` on sent Artillery).
- `field.rs` — `16x16` FoW-safe `InfluenceField`, Bayesian unseen-enemy power prior (tuned to avoid perma-`Stage`), asymmetric Lanchester math, `nok_nc` focus fire, `off_axis_flanker` & `threat_facing_from`.
- `memory.rs` — `TacticalMemory`, unit roles, `PendingBuild` (`900t` timeout), gunfire noise log, `danger_zones`, Tank facing inference, `peak_enemy_power`, `seen_enemy_heli`/`seen_enemy_tank`, `is_2v2`, mode hysteresis.
- `intel.rs` — FoW-safe `assess_forces` (2v2 ally weight), `is_safe_for_engineer`, armor-first `pick_focus_target`, Artillery clustering, Derrick/scout pickers.
- `economy.rs` — Strategic mode state machine, **Factory-First in both 1v1 and 2v2** (`Barracks -> $2200 Factory -> Factory #2 / Helipad` via `heli_tech_supply` or reactive `>=390s` counter-Helipad vs enemy air), AA Infantry scaling, distance-guarded `find_build_site`, `pending_build` + sticky `arty_save_until`.
- `engineers.rs` — Retreat (`danger_zones`), pre-Factory recall (`1350 cr` idle / `1950 cr` capping), build assist, repair, combat medic, scrap-first salvage, Derricks, auto-mode.
- `infantry.rs` — Lateral-first scouts, corner-scout recall, forward garrisons, `2` `HoldFire` stealth spotters, batched armor `Fortify`, anti-stealth sweeps.
- `armor.rs` — `<= 10.8t` Tank reverse cone, `48t`-safe Factory dock (`< 0.25` emergency override), simultaneous `LOF_BLOCKED` sidestep + `nok_nc` focus fire, forward `Stage` (`0.50` at `5+T`), `2`-Tank oil raids.
- `air_support.rs` — Wolfpack Helicopter helpers (reload `56%/44%`, Bazooka evasion, fast transport drops, anti-stealth sweeps), Smoke (`$250`), Artillery (`$850`), 2v2 `MapPing`.
- `thoughts.rs` — Aerospace/recon commander persona (`Mind`) powered by `crate::narrator`.
- `META_STRATEGY.md` — Timeless meta-learning loop, verified `rts-sim` mechanics, architectural principles, and guardrails.

## Active State (Round 26, base `f28bd84`, `0` warnings)
- **Round 25 tournament context:** 15.1% overall (1v1 11.3% `7-63-2`, 2v2 18.8% `7-49-16`, Elo 1557.4). Main flaw: Helipad-first opening left `fac1=286.3s` (latest in field) with 1 Tank vs 6–7 at t=300s and up to 2607 cr unspent.
- **Baseline `f28bd84` `drill` vs `hof_r25_neon`:** `Fac1 = none` across all 3 biomes (`Brk1=24-25s, Derr@180s=3, Float=499-847cr`), combat **`37.2%`** (`Rear=23-24%` in `tank_concave#101`, `LOF=14-16%`).
- **Baseline `f28bd84` `ab --suite screen --mode both --opponents hof:prev1,hof:prev2` (64g):** **`12.9%`** (`1v1 4.9%` [`neon 6.2%, opus 3.6%`], `2v2 21.0%` [`neon 12.5%, opus 29.4%`]).

### Round 26 Changes & Experiments (paired `ab --suite screen` 64g vs cached `f28bd84`)
- **Iter 1 (Factory-first in both 1v1 & 2v2, reactive/tech Helipad on `heli_tech_supply`, remove `safe_to_tech` lock & `1150 cr` Fac #2 stall, track `seen_enemy_heli`):**
  - `drill` opening: **`Fac1 = 141s / 154s / 158s`** (`alpine/urban/farmland`, `Trained E/I/T=2/4-5/1-2`, `Rej=0`).
  - `ab`: **`12.9% -> 15.9% (+3.0% ± 4.7%, z=+0.64, wins +3)`** | **`1v1 4.9% -> 15.6% (+10.7%, wins +4)`** (`neon 25.0%, opus 6.2%`) | `2v2 21.0% -> 16.2%` (`neon 16.5%, opus 16.0%`).
  - Traces: beat `hof_r25_neon` `seed=101` 1v1 (`t=642s`, `16v0` Tanks, `Fac1=141s`). Lost `hof_r23_opus` `seed=101` (`t=1176s`) with **`0` Helipads built** vs 4–5 enemy Helis.
- **Iter 2 (REVERTED — early `must_save=true` counter-Helipad at 3 Tanks):**
  - `ab`: `12.9% -> 13.6% (+0.6%, wins +2)` (`opus 1v1 0.0%, 2v2 12.8%`). Freezing Tanks at `t=210s` hurt too much.
- **Iter 3 (Iter 1 + AA Infantry scaling + `armor.rs` `48t` dock threat & simultaneous `LOF_BLOCKED` sidestep + `nok_nc` focus):**
  - `drill` combat: **`37.2% -> 46.4% (+9.2%)`**, `Rej=0` everywhere (`tank_concave#109 swp=false 13.8%->64.9%`).
  - `ab`: `12.9% -> 12.6%` (`1v1 neon 18.8%, opus 0.0%`; `2v2 neon 6.2%, opus 25.5%`).
  - `eval` telemetry (16g): `1v1 vs hof_r25_neon` **`18.8%` (`Fac1=166.4s`, `float=447cr`, `Rear=12.9%` vs `16.6%`, `LOF=7.5%` vs `10.6%`, `Rej=0`)**, but `mode_push=0.2/match`, `fwd=401 vs 1894`, `spot=4228d vs 8329d`, `scr=525 vs 1075`. `2v2 vs hof_r23_opus`: `25.5%` (0-8-8, **`0.0` Helis trained** vs 6.9 enemy Helis, `Derr 3.4 vs 4.9`).
  - Trace `seed=111 urban_desert swp=true`: **`fac1=219s, peak_cr=3155`** — Engineers stayed out on Derricks at `2666 cr` (`t=166s`) before starting Factory at `t=195s`.
- **Iter 4 (KEPT — Iter 3 + looser `bayesian_enemy_power` + forward `Stage` `0.50/0.44/0.36` + late `>=390s` counter-Helipad save + `pending_build` `900t` timeout + earlier `1350/1950 cr` pre-Factory recall):**
  - `drill` opening: `Fac1 = 141s / 156s / 155s`, `Rej=0`.
  - `ab`: **`12.9% -> 14.9% (+2.0% ± 4.8%, z=+0.41, wins +5!)`** | **`1v1 4.9% -> 15.6% (+10.7%, wins +4)`** (`neon 6.2%->18.8% [+2W]`, `opus 3.6%->12.5% [+2W]`) | `2v2 21.0% -> 14.2% (wins +1)` (`neon 12.5%`, `opus 15.9%`).
  - **`final-check` (64g vs `f28bd84`, `hof:prev1` + `neon_high`):** **`9.4% -> 15.6% (+6.2% ± 4.4%, z=+1.43, wins +4) [IMPROVED]`** (`1v1 6.2%->18.8% [+12.5%, +4W]`, `2v2 12.5%->12.5% [+0.0%]`).
  - Budget used: `288/512` eval games + FREE `final-check` + FREE `test` (`4/4` pass, `0` warnings).

## Next-Round Priorities
1. **Scrap & Derrick economy gap:** `eval` showed `scr=525 vs 1075` and `FldR=142 vs 708` in 1v1 vs `neon_high`, and `Derr 3.4 vs 4.9` in 2v2 vs `opus_med`. Push Engineer scrap/medic aggression and contested Derrick defense/steals.
2. **Verify `mode_push`, forward territory, and `>=390s` Helipad in a wider `--suite check` eval** (16g `screen` variance is `±12%` per cell): confirm `0.0` Helis vs `opus_med` is resolved without tank-line stalls.
3. **2v2 `opus_med` matchup (`29.4% -> 15.9%` timeout score despite `+1W`):** consider testing a dedicated 2v2 Air teammate option OR higher steady-state Bazooka Infantry cap (`opus_med` trained `128.5` Inf vs our `53.6`).
4. **Evolve `genes.rs`:** `heli_tech_supply` is now wired in `economy.rs`; run post-round evolution on epoch-1 genome once wider eval confirms stability.
