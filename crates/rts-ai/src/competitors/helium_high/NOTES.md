## Module Map
- `mod.rs` — `Competitor`, `EvolvableBot` (`genome_epoch() = 1`), `CompetitorBot` wiring and decision cadence.
- `genes.rs` — 8 tunable thresholds (`tank_reverse_hp`, `tank_dock_hp`, `attack_power_ratio`, `min_attack_tanks`, `flank_share`, `inf_target_cap`, `heli_tech_supply`, `artillery_min_value`).
- `genome.json` — Clean epoch-1 genome file (`round: 0, epoch: 1, genes: {}`; never hand-tuned).
- `cmd.rs` — Priority-sorted `CmdQueue` applying deferred `CmdEffect`s only to APM-admitted commands (clears `arty_save_until` on sent Artillery).
- `field.rs` — `16x16` FoW-safe `InfluenceField`, Bayesian unseen-enemy power prior, asymmetric Lanchester combat math, `nok_nc` overkill-preventing Tank focus fire, `off_axis_flanker` & `threat_facing_from`.
- `memory.rs` — `TacticalMemory`, unit roles, `PendingBuild`, gunfire noise log, `danger_zones`, Tank facing inference, `peak_enemy_power`, `is_2v2`/`is_mech_anchor` latch, `opener_helis_done`, mode hysteresis.
- `intel.rs` — FoW-safe `assess_forces` (2v2 ally weight), `is_safe_for_engineer`, armor-first `pick_focus_target`, Artillery clustering, Derrick/scout pickers.
- `economy.rs` — Strategic mode state machine, **Air-First 1v1** (`Barracks -> $1400 Helipad -> 2 Helis -> Factory` via `opener_helis_done`) and **2v2 `Mech+Air` role split** (lowest team `player_id` anchors `Factory`), distance-guarded `find_build_site`, `pending_build` + sticky `arty_save_until` reserves.
- `engineers.rs` — Retreat (`danger_zones`), role-aware pre-tech recall (`$1050` Air / `$1650` Mech), build assist, repair, combat medic, scrap-first salvage, Derricks, auto-mode.
- `infantry.rs` — Lateral-first scouts, corner-scout recall, forward garrisons, `2` `HoldFire` stealth spotters, batched `49t` armor `Fortify`, anti-stealth sweeps.
- `armor.rs` — `motion.rs`-verified `<= 10.8t` Tank reverse cone, `48t`-safe Factory dock, `FormationMove` concave unblocking, range-safe focus-fire, `2`-Tank oil raids.
- `air_support.rs` — Wolfpack Helicopter helpers (reload `56%/44%`, Bazooka evasion, fast transport drops, anti-stealth sweeps), Smoke (`$250`), Artillery (`$850`), 2v2 `MapPing`.
- `thoughts.rs` — Aerospace/recon commander persona (`Mind`) powered by `crate::narrator`.
- `META_STRATEGY.md` — **Read first:** timeless meta-learning loop, verified `rts-sim` mechanics, architectural principles, and guardrails.

## Active State (Round 25, base `44630ef`, total well under cap, `0` warnings)
- **Round 25 baseline (`check` / `check2v2`, 32g each vs `hof_r24_neon` / `neon_high`):**
  - 1v1 vs `hof_r24_neon`: **`23.8%`** (7-23-2, Elo `-202.4`, `fac1=333.5s` vs `157.2s`, `scrap=1378` vs `3617`, `spot=5538d` vs `11011d`).
  - 2v2 vs `hof_r24_neon`: **`15.6%`** (5-27-0, Elo `-293.0`, `BldFail=11`, `scrap=1603` vs `3940`); vs `neon_high`: `21.9%` (7-25-0).
  - FREE `drill` vs `hof_r24_neon`: **`28.9–29.3%`** (`tank_concave 33–40%`, `urban_skirmish 13–17%`).
- **Root causes found in Round 25 traces (`seed=105` 1v1, `seed=200101` 2v2):**
  1. **2v2 role-split parity bug:** Team 0 is `player_id 0, 2` (both even) and Team 1 is `1, 3` (both odd), so `player_id % 2 == 0` gave BOTH teammates the same role (`H=0` double Factory on Team 0; double Air on Team 1).
  2. **R25 `crate::geo::find_build_site` fallback:** returns up to 120t away with 0 spacing if `max_radius` misses; added distance guards (`<=54t` / `<=78t`).
  3. **Tank-vs-Heli bug:** `field.rs::assign_no_overkill_targets` ranked airborne `Helicopter`s as Tank targets (`18.0`).
  4. **Helipad-first Factory stall (`seed=105` `fac1=none`):** when a Heli died to `neon_high`'s Bazookas, `count_live(Helicopter) < 2` dropped `must_save` back to `0.0`, endlessly buying replacement Helis instead of saving `$2200` for Factory #1.
  5. **Combat micro:** Infantry fortified at `50–51t` (too far for `31t` Bazooka / `27t` vision); engaged `LOF_BLOCKED` sent `FormationMove` dragging the whole line; Tank dock required no enemy within `50t`; Engineer scrap reclaim was overly cautious (`1378` vs `3617 cr`).

### Round 25 Experiments (`ab --suite screen --mode both --opponents hof:prev1,hof:prev2`, 64g vs cached `44630ef` `14.5%`)
- **Iter 1 (3 bug fixes: `is_mech_slot` via ally ID, `find_build_site` guard, skip air in Tank focus):**
  - Overall `14.5% -> 23.6% (+9.1% ± 4.9%, z=+1.86, wins +4)` | 1v1 `20.2% -> 21.9%` | **2v2 `8.7% -> 25.2% (+16.4%, z=+2.41)`** (`opus 36.2%`, `neon 14.1%`).
- **Iter 2 (KEPT — Iter 1 + `opener_helis_done`/2-Heli pre-Fac cap + unblocked Tank dock + per-unit LOF sidestep + Inf fortify `36–38t` + Engineer scrap radius `52t`):**
  - FREE `drill`: **`28.9% -> 50.0%` (+21.1%!)** (`tank_concave#101 swp=true 36.2%->91.5%`, `#109 swp=true 33.1%->82.5%`, `urban#105 13.1%->40.4%`, `17.3%->27.7%`).
  - Overall `14.5% -> 23.2% (+8.7% ± 6.1%, z=+1.41, wins +5)` | **2v2 `8.7% -> 30.7% (+22.0% ± 7.4%, z=+2.97, wins +5)`** (`opus 17.5%->40.6%`, `neon 0.0%->20.8%`).
  - 1v1: `hof_r24_neon 18.8%->25.0% (+6.2%)`, `hof_r23_opus 21.7%->6.2% (-15.5% ± 11.8%, z=-1.31)`.
  - **`final-check` (64g vs `44630ef`, `hof:prev1` + `neon_high`):** **`13.1% -> 25.6% (+12.4% ± 5.6%, z=+2.21, wins +9)`** (`1v1 23.1%->31.2% [+8.1%, +4W]`, `2v2 3.1%->19.9% [+16.7%, z=+2.56, +5W]`).
- **Iter 3 (REVERTED — pure Factory-first in 1v1):**
  - Overall `14.5% -> 17.8% (+3.3%, z=+0.50)` | 1v1 `20.2% -> 12.5% (-7.7%)` (`opus 0.0%, z=-2.39`) | 2v2 `8.7% -> 23.0%`.

## Prior History (Round 22, base `6c0f672`)
- `13e0175` -> `22b7f56` rewrite: `1.8% -> 17.0%`; `5c3ea2e` (**v26**): `24.0%`; `963fb95` (**M2**): `28.4%`; `b3004af` (**M6** Mech-First): `47.9%` vs `r21_carbon`; `f0aacd0` (**M7** Air-First): `45.6%`; `6c0f672` (**M14**): 2v2 role split.
- **Reverted R22 dead ends:** M3 `48t` auto-reclaim (`26.4%`), M4 `inf_target_cap=10` (`23.0%`), M5 late Helipad at 5T (`19.1%`), M8 double Helipad (`40.8%`), M9 double Air 2v2 (`12.5%`), M10–M11 3–4H gate (`36–40%`), M12–M13 Heli salvo split (`31–36%`).

## Next-Round Priorities
1. **Re-check 1v1 vs `hof:prev2` (`opus_med`) with a softer pre-Factory Heli cap:** `opener_helis_done` improved `drill` (+21.1%), 2v2 (+22.0%), and 1v1 `neon_high` (+6.2%), while 1v1 `opus_med` dipped (`21.7%->6.2%`, 16g noise or needing 3 Helis vs low-AA foes). Test conditional Factory-first only on `urban_desert` or once enemy Bazookas/AA are seen.
2. **Audit remaining 2v2 `BldFail` and Factory timing:** verify `check2v2` `BldFail` dropped after the `find_build_site` distance guard, and consider keeping one Engineer home specifically for Factory #1 post-Helipad.
3. **Evolve `genes.rs`:** run `rts-arena evolve` on epoch-1 `genome.json` once the 1v1 opener balance vs `neon_high` and `opus_med` stabilizes.
