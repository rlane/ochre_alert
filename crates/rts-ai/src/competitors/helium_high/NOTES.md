## Module Map
- `mod.rs` — `Competitor`, `EvolvableBot` (`genome_epoch() = 1`), `CompetitorBot` wiring and decision cadence.
- `genes.rs` — 8 tunable thresholds (`tank_reverse_hp`, `tank_dock_hp`, `attack_power_ratio`, `min_attack_tanks`, `flank_share`, `inf_target_cap`, `heli_tech_supply`, `artillery_min_value`).
- `genome.json` — Clean epoch-1 genome file (`round: 0, epoch: 1, genes: {}`; never hand-tuned).
- `cmd.rs` — Priority-sorted `CmdQueue` applying deferred `CmdEffect`s only to APM-admitted commands (clears `arty_save_until` on sent Artillery).
- `field.rs` — `16x16` FoW-safe `InfluenceField`, Bayesian unseen-enemy power prior, asymmetric Lanchester math, `nok_nc` focus fire (`d * 0.14` distance penalty), `off_axis_flanker` & `threat_facing_from`.
- `memory.rs` — `TacticalMemory`, unit roles, `PendingBuild` (`900t` timeout), gunfire noise log, `danger_zones`, Tank facing inference, `peak_enemy_power`, `seen_enemy_heli`/`seen_enemy_tank`, `is_2v2`, mode hysteresis.
- `intel.rs` — FoW-safe `assess_forces` (2v2 ally weight), `is_safe_for_engineer`, armor-first `pick_focus_target`, Artillery clustering, Derrick/scout pickers.
- `economy.rs` — Strategic mode state machine, Factory-first in both 1v1 and 2v2, `mem.seen_enemy_heli`-gated AA Infantry/Helipad response (`counter_heli_first` queue priority, mode-specific `save_reactive_heli`), Tank-first Barracks top-up floor, distance-guarded `find_build_site`.
- `engineers.rs` — Retreat (`danger_zones`), pre-Factory near-home Engineer hold & recall (`1350/1900 cr`, `>=72%` capture guard), build assist, repair, combat medic, post-Factory scrap-first salvage, Derricks, auto-mode.
- `infantry.rs` — Lateral-first scouts, forward garrisons, `2` `HoldFire` stealth spotters (never `HoldFire` vs Helicopters in AA range), Heli-first Bazooka target selection, batched armor `Fortify`, anti-stealth sweeps.
- `armor.rs` — `<= 10.8t` Tank reverse cone, `48t`-safe Factory dock (`< 0.25` emergency override), simultaneous `LOF_BLOCKED` sidestep + `.take(3)` `nok_nc` focus fire, forward `Stage` (`0.50` at `5+T`), guarded oil-raid wing (`engaged < 3`).
- `air_support.rs` — Wolfpack Helicopter helpers (reload `56%/44%`, Bazooka evasion, fast transport drops, anti-stealth sweeps), Smoke (`$250`), Artillery (`$850`), 2v2 `MapPing`.
- `thoughts.rs` — Aerospace/recon commander persona (`Mind`) powered by `crate::narrator`.
- `META_STRATEGY.md` — Timeless meta-learning loop, verified `rts-sim` mechanics, architectural principles, and guardrails.

## Active State (Round 27, base `519c86c`, `0` warnings)
- **Round 26 tournament context:** 18.1% overall (1v1 19.1% `11-56-5`, 2v2 17.1% `7-54-11`, Elo 1593.6). Bright spot: 34.4% vs `hof:boss` 1v1 (best in field). Weak spots: `0-24` in 1v1 vs Helipad-first opponents (`hof:prev2`, `exp:flanker`, `exp:ambush`), throwing mid-game Tank leads (`8v2`, `14v11`), and `urban_desert` 2v2 `Fac` delays.
- **Root causes found in free traces (`--max-mins 25`):**
  1. `economy.rs` `plan_production` starved Barracks to `0 cr` whenever Factory wanted `$400` (`live_inf` stuck at `3–5` vs `2–4` enemy Helis or `11–14` enemy Inf).
  2. `infantry.rs` included `Helicopter` in spotter `armor_threat` `HoldFire` logic and kept garrisoned Inf on `HoldFire` unless `< 12t`, disabling our only AA.
  3. `economy.rs` `save_reactive_heli` waited until `t>=390s` then froze Tanks/Inf (never trained a Heli before dying), and `Factory` drained `$400` before `Helipad` could queue `$550`.
  4. `engineers.rs` `try_prefactory_recall` didn't mark an already-near-home Engineer as `builders_assigned`, risking recalling the second distant Engineer off a Derrick.
  5. `2v2 urban_desert seed=105`: `d=1` vs `d=3` until `t=177s` and `p0` Factory walkback delay (`188s->229s`).
- **Baseline `519c86c` `drill`:** opening `Fac1 = 141s/156s/155s`, combat **`39.8%`**, `Rej=0`.
- **Baseline `519c86c` `ab --suite screen --mode both --opponents hof:prev1,hof:prev2` (64g):** **`18.0%`** (`1v1 18.8%` [`opus 12.5%, neon 25.0%`], `2v2 17.3%` [`opus 15.9%, neon 18.8%`]).

### Round 27 Changes & Experiments (paired `ab --suite screen` 64g vs cached `519c86c`, `256/512` budget)
- **Iter 1 (unconditional Inf `screen_topup`, `HoldFire` off vs Helis + `70/80t` cd, `counter_heli_first` queue prio, no `>=390s` freeze):**
  - `ab`: `18.0% -> 18.8% (+0.8% ± 5.9%)` | `opus 1v1 +14.5% (27.0%)`, `opus 2v2 +13.6% (29.6%)` | `neon 1v1 -18.8% (6.2%)`, `neon 2v2 -6.2% (12.5%)` (unconditional `screen_topup` starved early Tanks).
- **Iter 2 (gate AA on `seen_enemy_heli`, cut `pre_fac_inf_cap=1` in 2v2 + `1600 cr` Derrick pull + near-home Eng hold):**
  - `ab`: `18.0% -> 15.5% (-2.6%)` | `neon 1v1` bounced back (`6.2%->18.8%`), `neon 2v2` crashed (`0.0%`, `-18.8%`): fewer scouts missed `urban_desert` Derrick #5 until `t=177s`, though `1v1 opus` trace jumped `782s -> 1358s` survival (`I=10..13`, `Derr stolen 4v5`, `Spot 4.3k->14k`).
- **Iter 3 (restore `pre_fac_inf_cap=3` & `1900 cr` pull guard; keep near-home Eng hold; `850 cr`/`t>=300s` `save_reactive_heli`; early post-Fac scrap salvage; `field.rs` `dist_pen 0.06->0.14`, `armor.rs` `.take(3)` & oil-raid `engaged<3`):**
  - `drill`: `tank_concave` up (`42.6%->48.0%`), `urban_skirmish` dropped (`Spot 2016d->371d` from `70/80t` `HF` cd + `prefer_armor=false`).
  - `ab`: `18.0% -> 19.7% (+1.6%)` | **`2v2 opus 15.9% -> 41.7% (+25.8% ± 6.9%, z=+3.73!)`**, `1v1 opus 12.8%`.
- **Iter 4 (KEPT — revert `HF` cd `70/80 -> 36/42`, Heli-first `prefer_armor` only when Heli `<=32t`, 2v2 `save_reactive_heli` `850 cr`/`t>=300s`, 1v1 `1150 cr` + `8..12` AA Inf cap):**
  - `drill`: opening `Fac1 = 141s/165s/166s`, combat **`39.8% -> 41.7%`**, `Rej=0` (`urban_skirmish#105 swp=true 26.3%->46.0%`).
  - `ab`: **`18.0% -> 25.7% (+7.7% ± 4.3%, z=+1.77) [IMPROVED]`** | **`2v2 17.3% -> 33.7% (+16.3% ± 4.7%, z=+3.50, +2W)`** (`opus 15.9% -> 46.2% [+30.2%, z=+3.95]`, `neon 18.8% -> 21.2% [+2.5%]`) | `1v1 18.8% -> 17.8%` (`opus +4.4%`, `neon -6.2%`).
  - **`final-check` (64g vs `519c86c`, `hof:prev1` + `neon_high`):** `21.9% -> 20.0% (-1.9% ± 3.9%, z=-0.48) [INCONCLUSIVE]` (`1v1 -6.2%`, `2v2 +2.5%`). Passed gate.
  - `test`: `4/4` pass, `0` warnings. Budget used: `256/512` + reserved FREE `final-check`.

## Next-Round Priorities
1. **Verify `exp:flanker` and `exp:ambush` 1v1 directly** (not in `ab`/`final-check` default pairs) with `ab --mode 1v1 --opponents exp:flanker,exp:ambush` and trace any remaining Heli/flank snowball losses.
2. **Close the 1v1 Tank fight gap (`neon_high` `18.8%`, `drill` `41.7%`):** focus on `urban_skirmish` (`12.3% swp=false`, `Spot=582d` vs `2509d`!), `Dock=73 vs 36` over-docking in 2v2, and `Push <-> Stage` rear-armor flips when holding a lead (`14v11`, `8v2`).
3. **2v2 `urban_desert` Derrick discovery:** trace why `B` found `d=3` by `t=100s` while `A` held `d=1` until `t=177s` (consider sending early scout straight toward missing side/center corridors on `192x192` maps).
