## Module Map
- `mod.rs` — public `Competitor` entrypoint; `EvolvableBot`, `CompetitorBot::{hear, think_observation, take_thought}`; dispatches `helis::micro_helis`
- `genes.rs` — 12-gene `Params` table (`genes!` macro) with Round 22 defaults (`hold_line_frac=0.50`, `strike_advantage=1.38`, `retreat_ratio=1.24`)
- `genome.json` — shipped evolved genome file (defaults override changed genes; never hand-edit)
- `geom.rs` — deterministic geometry, river-safe `best_dry_staging_ground`, `crate::geo`-backed `best_tank_ground` & stealth cover, HoldFire-discounted `local_power`, footprint build-site search
- `state.rs` — `Memory`, `StrategyMode`, `enemy_air_active` memory, blind-attrition & 1v1 even-battle `Regroup` break-off with damped loss ledger, FoW-safe enemy estimator
- `macro_plan.rs` — `2I+2E+1I` / `2I+1E+1I` opening, real-rush Infantry defense, air-reactive Helipad (`>=8T` save) + 550cr Helicopter priority reserve (`2-3` Interceptors), zero-idle Tank upkeep
- `engineers.rs` — 2-Engineer Factory pre-staging (`1720`/`1920 cr`), safe Factory/Helipad site checks, midpoint-safe scrap collection, bounded Derrick capture, field repair
- `infantry.rs` — wing-first opening recon, fearless `HoldFire` stealth spotters, flank/Derrick watchers, forward fortified Bazooka screen & urban garrisons
- `infantry_aa.rs` — dedicated AA Bazooka volley control (`micro_aa_bazookas`), 2-Infantry Factory AA guard (`assign_base_aa_guards`), pre-Factory opening rush defense
- `tanks.rs` — close-fire-safe Factory docking, contested-Derrick reserve intercept, dry-bank 2v2 ally-flank support, short-range reverse `Regroup`, standing Hammer wing
- `tank_combat.rs` — wide-concave `FormationMove`, Tank-first `issue_focus_fire`, river-safe `PincerAssault` with Bazooka standoff (`37-42t`), Derrick raid squad
- `helis.rs` — air-superiority Helicopter wing: focus-fire enemy Helis, Chin-Gun anti-Bazooka/spy sweeps, Bazooka-cluster evasion, Helipad `RepairAtBuilding` reload/heal
- `support.rs` — midgame Artillery (deferred during Helipad save), trade-loss defensive Smoke calls, 2v2 `MapPing` (`Attack`/`Defend`)
- `thoughts.rs` — live hype-man sports commentator persona (read-only state reflection)

## Round 24 Upgrades (Reactive Air-Superiority Helipad, Smart Break-Off, River-Safe Pincer)
Diagnosed Round 23 losses vs `hof:prev1` (`hof_r23_opus`, 40.3% baseline 1v1, 18.7% on `alpine_village`): our 55-Tank pure-ground army took 56.6% flank / 16.2% rear damage from `opus_med`'s 12 Helicopters, failed to break off from unseen/even losing Tank trades until 10+ Tanks died, and split `PincerAssault` wings across river chokes into fortified Bazookas.

1. **Reactive Air-Superiority & Anti-Spy Helicopter Wing (`helis.rs`, `macro_plan.rs`, `engineers.rs`, `support.rs`):** Preserves our `146s` Factory opening (80-100s ahead of `hof:prev1`) and pure-Tank economy vs ground opponents (`carbon_med`), then reacts strictly when `enemy_air_active`: once `>= 8` Tanks are out in 1v1, briefly banks `1400 cr` for a safe Helipad (holding Artillery) and reserves `550 cr` ahead of Factory Tank queueing (`400 < 550` starvation fix!) to field `2-3` Interceptor Helicopters (`2` in 2v2). Helicopters prioritize enemy Helicopters (air-prox-fuze focus fire), sweep Forest/Crops spies (`8t/18t` reveal) and Chin-Gun fortified Bazookas, evade `>= 3` Bazooka clusters when damaged, and dock (`RepairAtBuilding`) on low ammo or `< 52%` HP.
2. **Blind-Attrition & 1v1 Even-Battle Break-Off (`state.rs`, `support.rs`):** Added `blind_bleed` (retreating from severe negative Tank trades under unseen/air fire unless `>= 10T vs <= 2T`), 1v1 `even_battle_pullback` when losing an even local Tank fight, loss-ledger damping (`* 0.45`) on `Regroup` entry to prevent infinite retreat loops, and trade-loss defensive Smoke calls.
3. **River-Safe `PincerAssault` & Bazooka Standoff (`tank_combat.rs`):** Zeroes 1v1 Hammer split when either flank leg crosses water (`route_water_tiles >= 2`), and holds `37-42t` standoff when `>= 3` enemy fortified/garrisoned Bazookas defend the target.
4. **Rejected Experiments:** Dropping `Fortify`/cover on AA Bazookas, shrinking `assign_base_aa_guards` to 1, shortening `Regroup` to 8s, and building a non-reactive Helipad vs `carbon_med` all regressed (`hof:prev1` `-17%` / `carbon_med` `-11%`); reverted cleanly.

## Round 24 Verification (Paired A/B `--suite screen` vs `0bdade9` baseline)
- **1v1 vs `hof:prev1` (`hof_r23_opus`, 16g):** **`40.3% -> 60.7%`** (`+20.4% +/- 17.3%`, `z=+1.18`, `+4` wins; `seed=105` flipped from `t=719s` loss to `t=1181s` win with Rear% `16.7% -> 9.0%`).
- **2v2 vs `hof:prev1` + `hof:boss` + `exp:flanker` (48g):** **`36.4% -> 42.1%`** (`+5.7% +/- 2.8%`, `z=+2.00` [IMPROVED]; `hof:prev1 27.2% -> 41.1%` `+13.9% z=+2.22`, `exp:flanker 55.8% -> 61.4%` `+5.6%`).
- **1v1 vs `exp:ambush` + `exp:flanker` (32g):** **`73.9% -> 75.6%`** (`+1.6%`; `exp:ambush 81.2% -> 86.4%`).
- **1v1 vs `carbon_med` (16g):** `60.8% -> 56.2%` (`wins +0`); **vs `hof:boss` 1v1 (16g):** `22.9% -> 17.9%`.

## Next Hypotheses (Round 25)
1. **Earlier Helipad vs `hof:boss` (`6T` vs `8T`):** Banking at `6T` lifted `1v1 vs hof:boss` to `39.0%` (`+16.1%`), whereas `8T` won `60.7%` vs `hof:prev1`; expose Helipad threshold (`helipad_min_tanks`) as a gene or trigger earlier when `>= 2` enemy Helicopters are seen simultaneously.
2. **Helicopter Oil-Derrick Sniping vs `hof:boss`:** Dedicate 1 full-ammo Helicopter to raid undefended enemy Derricks/Engineers on large maps to offset `+20%` boss income.
3. **Combined-Arms Early Creep Window (`t=240-360s`):** Once `1-2` friendly Helicopters are out alongside `7-9` Tanks, creep forward past `0.50` to punish late-Factory openings before enemy Tanks reach parity.
