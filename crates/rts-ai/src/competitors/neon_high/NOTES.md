## Module Map
- `mod.rs` — public `Competitor` entrypoint; `EvolvableBot`, `CompetitorBot::{hear, think_observation, take_thought}`; passes `tick` to `record_admitted`
- `genes.rs` — 12-gene `Params` table (`genes!` macro) with Round 20 defaults (`raid_min_tanks=7`, `retreat_ratio=1.30`)
- `genome.json` — shipped evolved genome file (defaults override changed genes; never hand-edit)
- `geom.rs` — deterministic geometry, river-safe `best_dry_staging_ground`, `best_tank_ground`, Forest/Crops/urban-garrison stealth cover, HoldFire-discounted `local_power`, exact footprint build-site search
- `state.rs` — `Memory`, `StrategyMode`, `exited_opening` guard, exact `queued_eng_ticks` tracker, 82t 2v2 power radius, calibrated break-off & Derrick-aware `est_enemy_tanks`
- `macro_plan.rs` — `2I+2E+1I` (1v1) / `2I+1E+1I` (2v2) opening Barracks, `idle_facs_after` upkeep reserve, deadlock-free Engineer replacement, safe rear rebuild site for post-opening Factories
- `engineers.rs` — 2-Engineer Factory pre-staging (`1720`/`1920 cr`), safe post-opening rebuild check, midpoint-safe scrap collection (`112–130t`), bounded unescorted Derrick capture (`hold_frac+0.10`), `!hot_front` field repair
- `infantry.rs` — wing-first opening sweep, fearless `HoldFire` stealth spotters, flank/Derrick watchers, forward fortified Bazooka screen + up to 2 urban/village combat Bazooka garrisons
- `tanks.rs` — close-fire-safe (`< 28%` HP) Factory docking, force-move `Regroup` (`0.28–0.38`) & deficit-aware defensive staging (`0.30`), dry-bank side-by-side 2v2 spacing, tighter `24t` 1v1 standing Hammer wing
- `tank_combat.rs` — wide-concave `FormationMove`, Tank-first stationary `issue_focus_fire` with enemy garrison-busting (`1.45x` siege), water-aware `PincerAssault`, surgical Derrick raid squad
- `support.rs` — midgame-reachable Artillery (`320 cr` latch) & defensive Smoke (`200 cr` latch) calls, 2v2 `MapPing` (`Attack`/`Defend`)
- `thoughts.rs` — live hype-man sports commentator persona (read-only state reflection)

## Round 20 Upgrades (vs R19 Champion `hof:prev1`: 1v1 61.6%, 2v2 56.2%)
Solved the R19 lost-first-battle death spiral, post-Factory Engineer deadlock, slow multi-Eng Factory, backline Engineer mortality, and urban/village garrison deficit:

1. **Survive a Lost First Battle & Calibrated Break-Off (`state.rs`, `geom.rs`, `tanks.rs`):** Fixed the `Opening` reset bug (`exited_opening`) that canceled `Regroup` whenever Tanks dipped below 3 (1v1) / 6 (2v2) and kept feeding 3 Tanks back into `hold_frac=0.54`. Discounted `HoldFire` spotters in `local_power` (`0.35` vs `1.20` fortified combat Inf), added early small-army break-off (`<= 3T` out-tanked by `>= 2`), held depleted post-loss armies near production (`0.30`), pulled `Regroup` back to `0.28–0.38`, prevented 0-Tank phantom retreats, and widened 2v2 friendly power radius to `82t` with `1.16x` team retreat hysteresis (`retreat=1.8` in 2v2).
2. **Deadlock-Free Engineer Replacement & Faster Factory (`macro_plan.rs`, `engineers.rs`, `state.rs`):** Fixed `tank_upkeep_reserve` (`idle_facs_after`) and replaced the Infantry-miscounting heuristic with exact `queued_eng_ticks` tracking so lost Engineers are replaced cleanly without stalling Tanks. Pre-staged a 2nd Engineer at `1920 cr` (shaving `2.3–3.8s` off 1st Factory), tucked rebuilt Factories behind home (`-0.06`) with safety gating, required midpoint safety on scrap (`112–130t`), bounded unescorted Derrick depth to `hold_frac + 0.10`, and gated `RepairUnit` off during `hot_front` duels.
3. **Urban Bazooka Garrisons, Garrison Busting & Anti-Boss Play (`infantry.rs`, `tank_combat.rs`, `genes.rs`, `support.rs`, `tanks.rs`):** Garrisoned up to 2 combat Bazooka Infantry in forward Civilian Buildings (`0.28x` dmg, `+10–20%` range) and added enemy-garrisoned Civilian Buildings to Tank `issue_focus_fire`. Lowered `raid_min_tanks` (`9 -> 7`) for earlier Derrick steals vs `hof:boss`, lowered Artillery/Smoke save latches (`Arty=42` vs `0` in 2v2 mirror!), tightened 1v1 standing Hammer wing (`34t -> 24t`), made 2v2 dry-bank offsets strictly side-by-side (`16/12/8t`), and lowered close-fire emergency dock threshold (`0.36 -> 0.28`) to avoid rear-armor kills.
4. **Rejected Experiments:** Setting `HoldFire=0.0` + `ally_retreat` Defend ping-pong + unbounded `eng_floor=2` bypass triggered `retreat=8–10`/match and `E=46–54`/match (`2v2 vs carbon_med 37.2%`); staggered front-to-back 2v2 river offsets raised friendly fire (`154.2`). All reverted/calibrated.

## Round 20 Verification (`--max-mins 25`, 0 warnings, 0 APM drops)
- **1v1 `check` vs `hof:prev1` (R19 Champion, 32g):** `50.0%` -> **`61.6%`** (`19W-12L-1TO`, `+82.2` Elo; `alpine_village 72.6%`, `urban_desert 70.0%`; Units Lost `54.4` vs `67.2`, Scrap `1175` vs `856 cr`, Factory `166.1s` vs `168.4s`).
- **2v2 `check2v2` vs `hof:prev1` (R19 Champion, 32g):** `50.0%` -> **`56.2%`** (`17W-13L-2TO`, `+43.0` Elo; `farmland 70.0%`, `urban_desert 60.0%`; `Arty=42` vs `0`, Units Lost `119.3` vs `155.7`, Spotter Fire `22,287` vs `19,580`, Factory `177.5s` vs `179.1s`).
- **1v1 `check` vs `bot:carbon_med` (32g):** **`65.2%`** (`19W-10L-3TO`, Edge 3/0, `+109.4` Elo; `urban_desert 100.0%`, `farmland 75.2%`; Units Lost `50.2` vs `81.0`, Scrap `1781` vs `1312 cr`).
- **2v2 `check2v2` vs `bot:carbon_med` (32g):** `48.3%` (`13W-13L-6TO`; `urban_desert 83.9%`, `farmland 55.3%`; Scrap `2981` vs `2744 cr`, Units Lost `131.8` vs `162.4`).
- **1v1 trace vs `hof:boss` (+20% income, seed 105):** Baseline `0–35T` loss -> **`649s` win** (`20T vs 0T`, `4 vs 2` Derricks, `1200 vs 200` scrap, `11,506 vs 2,487` Spotter Fire).

## Next Hypotheses (Round 21)
1. **Solve `alpine_village` vs `carbon_med` (`28.0%` 1v1 / `13.0%` 2v2):** Trace river-bank staging and bridge approach angles; `carbon_med` sets fortified cross-river Bazooka/Tank kill zones where our Tanks take `63%` flank/rear dmg during repositions.
2. **Cut Tank Rear Damage (`58–63%` -> `< 48%`):** Issue short-hop staged retreats or reverse-facing defensive Smoke walls before `Regroup` and Factory docking pullouts so retreating Tanks stop taking `1.65x` rear shells.
3. **Counter `exp:flanker` Counter-Pincers (`seed=109`):** Add a lateral threat check on our flanks so when enemy Tanks swing wide around our midline, our standing Hammer wing pivots to intercept front-armor-first instead of taking side shots.
