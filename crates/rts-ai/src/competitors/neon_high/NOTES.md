## Module Map
- `mod.rs` — public `Competitor` entrypoint; `EvolvableBot`, `CompetitorBot::{hear, think_observation, take_thought}`; dispatches `helis::micro_helis`
- `genes.rs` — 12-gene `Params` table (`genes!` macro) with Round 22 defaults (`hold_line_frac=0.50`, `strike_advantage=1.38`, `retreat_ratio=1.24`)
- `genome.json` — shipped evolved genome file (defaults override changed genes; never hand-edit)
- `geom.rs` — deterministic geometry, river-safe `best_dry_staging_ground`, `crate::geo`-backed `best_tank_ground` & stealth cover, HoldFire-discounted `local_power`, footprint build-site search
- `state.rs` — `Memory`, `StrategyMode`, `enemy_air_active` & `enemy_inf_heavy` memory, blind-attrition & 1v1 even-battle `Regroup` break-off with damped loss ledger, FoW-safe enemy estimator
- `macro_plan.rs` — `2I+2E+1I` / `2I+1E+1I` opening, real-rush Infantry defense, air-reactive Helipad (1v1 & single-teammate 2v2) + 550cr Helicopter reserve, adaptive Infantry screen floor, zero-idle Tank upkeep
- `engineers.rs` — 2-Engineer Factory pre-staging (`1720`/`1920 cr`), safe Factory/Helipad site checks, midpoint-safe scrap collection, bounded Derrick capture, field repair
- `infantry.rs` — wing-first opening recon, fearless `HoldFire` stealth spotters, flank/Derrick watchers, forward Bazooka/anti-spy combat screen & urban garrisons
- `infantry_aa.rs` — dedicated AA Bazooka volley control (`micro_aa_bazookas`), 2-Infantry Factory AA guard (`assign_base_aa_guards`), pre-Factory opening rush defense
- `tanks.rs` — Tank/Bazooka/Heli-safe Factory docking & short-range reverse, contested-Derrick reserve intercept, dry-bank 2v2 staging with reverse pullback, Bazooka-wall standoff, standing Hammer wing
- `tank_combat.rs` — wide-concave `FormationMove`, Tank-first `issue_focus_fire`, river-safe `PincerAssault` with Bazooka standoff (`37-42t`), Derrick raid squad
- `helis.rs` — air-superiority Helicopter wing: focus-fire enemy Helis, cover-biased Chin-Gun anti-Bazooka/spy sweeps, Bazooka-cluster evasion, Helipad `RepairAtBuilding` reload/heal
- `support.rs` — midgame Artillery (deferred during 1v1/2v2 Helipad save), trade-loss defensive Smoke calls, 2v2 `MapPing` (`Attack`/`Defend`)
- `thoughts.rs` — live hype-man sports commentator persona (read-only state reflection)

## Round 25 Upgrades (2v2 Lead Protection: Reactive Team Helipad, Adaptive Screen, Reverse & Bazooka Discipline)
Diagnosed Round 24 2v2 losses vs `opus_med` (`hof:prev2`, 37.5% official / 41.1% screen baseline, `19.9%-30.2%` Tank rear dmg): in 2v2 `saving_for_helipad` was disabled (`0.6` Helis vs `8.8`), low-income maps starved Infantry down to `0-1`/player while `opus_med` fielded `18-34` Bazookas, wounded Tanks pivoted 180° under Bazooka/Heli fire or staging pullbacks, and `PincerAssault` pulled Infantry back to `+6t` instead of screening ahead.

1. **Single-Teammate 2v2 Air-Superiority Helipad (`macro_plan.rs`, `support.rs`, `helis.rs`):** Unlocks reactive Helipad saving in 2v2 strictly for `teammate_rank == 0` when `ally_helipads == 0 && air_active && my_tanks >= 6` (deferring Artillery during the save and fielding 3 Interceptors) so the partner keeps pure Tank output; in 1v1 also triggers at `6T` if `>= 2` enemy Helis are live. Helicopter patrols bias toward nearby stealth cover (`Forest`/`Crops`) to flush enemy spies and Bazookas.
2. **Adaptive Infantry Screen Floor & Forward Anti-Bazooka/Spy Screening (`state.rs`, `macro_plan.rs`, `infantry.rs`):** Added `enemy_inf_heavy` memory (`>= 6` tracked enemy Infantry in 2v2, `>= 5` in 1v1). Keeps pure-Tank mirrors lean (`emergency_floor = 2` spotters so Factories never stall), while scaling `emergency_floor` to `4` (and `max_inf` to `10-12`) against heavy-Infantry/air opponents. Pushes combat Infantry `+16t` ahead during `PincerAssault` to scout/engage Bazookas before Tanks enter `31t` range, and `+22t` to sweep stealth spotters when losing Tanks without visible enemy armor.
3. **Short-Range Reverse & Bazooka-Wall Standoff (`tanks.rs`, `tank_combat.rs`):** Expanded `Regroup` and `micro_factory_docking` fire checks to cover fortified Bazookas (`32-36t`), Helicopters (`33-38t`), and `Bazooka`/`HeliRocket` noises; wounded Tanks `< 48%` HP under fire reverse `<= 9t` straight back from the threat instead of pivoting 180° to dock. Added `32t` short-reverse backoff from `>= 3` fortified/garrisoned Bazookas in `micro_engaged_duel`, reverse-protected 2v2 staging pullbacks, and tighter Bazooka standoff detection in `PincerAssault`.
4. **Rejected Experiments:** Unconditional `emergency_floor = 4` + `56t` dock-blocking regressed 2v2 `hof:prev1` mirrors (`-12.5%`); aggressive 2v2 retreat sync + `280cr` Artillery reserve + `est_enemy_tanks` discount dropped `-8.5%` vs our clean build (`66.3% -> 57.8%`); raising 1v1 `enemy_inf_heavy` to `8` lost 1 game vs `carbon_med`. All reverted cleanly.

## Round 25 Verification (Paired A/B `--suite screen` vs `44630ef` baseline)
- **4-Opponent Core (`hof:prev1, hof:prev2, hof:boss, carbon_med`, 128g):** **`45.9% -> 56.9%`** (`+11.1% +/- 4.3%`, `z=+2.58`, `wins +16` **[IMPROVED]**):
  - **2v2 (64g): `38.8% -> 56.2%` (`+17.4% +/- 5.7%`, `z=+3.04`, `wins +13`)** — `hof:prev2` **`41.1% -> 68.6%` (`+27.4%`, `z=+2.54`, `+5`w)**, `carbon_med` `64.0% -> 79.7%` (`+15.7%`, `+4`w), `hof:prev1` `50.0% -> 64.0%` (`+14.0%`, `+2`w), `hof:boss` `0.0% -> 12.5%` (`+12.5%`, `+2`w).
  - **1v1 (64g): `52.9% -> 57.7%` (`+4.7% +/- 6.4%`, `z=+0.75`, `wins +3`)** — `hof:boss` **`12.5% -> 37.5%` (`+25.0%`, `z=+1.73`, `+4`w)**, `hof:prev2` `57.8% -> 64.4%` (`+6.6%`, `+1`w), `hof:prev1` `50.0% -> 56.2%` (`+6.2%`, `+1`w), `carbon_med` `91.4% -> 72.6%` (`-18.8%`, `-3`w).
- **Official Exploiters (`exp:flanker, exp:ambush`, 64g):** `71.3% -> 68.8%` (`-2.4%`, `wins +0`).
- **Returning Rival (`helium_high`, 32g):** `90.6% -> 90.6%` (`1v1 81.2% -> 87.5%`, `2v2 100.0% -> 93.8%`).

## Next Hypotheses (Round 26)
1. **Isolated Anti-Artillery Staging Shift:** Test lateral staging shift *alone* (without lowering Artillery reserve or weakening 2v2 retreat thresholds) after unseen Tank deaths to deny repeated enemy Artillery barrages on static staging points.
2. **1v1 `carbon_med` Midgame Check:** Trace `1v1 vs carbon_med` losses to see whether `rev_thresh = 0.48` pulls too many Tanks out of narrow 1v1 urban Tank brawls (consider keeping `0.48` when `enemy_inf_heavy || air_active` and `0.42` in pure 1v1 Tank mirrors).
3. **Helicopter Oil-Derrick Harassment vs `hof:boss`:** Once air superiority is established (0 enemy Helis seen for 45s), send 1 full-ammo Helicopter to snipe enemy Engineers at outer Derricks to offset the boss's `+20%` income.
