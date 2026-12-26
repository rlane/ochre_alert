## Module Map
- `mod.rs` — `Competitor`, `EvolvableBot` (`genome_epoch() = 1`), `CompetitorBot` wiring and decision cadence.
- `genes.rs` — 8 tunable thresholds (`tank_reverse_hp`, `tank_dock_hp`, `attack_power_ratio`, `min_attack_tanks`, `flank_share`, `inf_target_cap`, `heli_tech_supply`, `artillery_min_value`).
- `genome.json` — Clean epoch-1 genome file (never hand-tuned).
- `cmd.rs` — Priority-sorted `CmdQueue` applying deferred `CmdEffect`s only to APM-admitted commands.
- `memory.rs` — `TacticalMemory`, unit roles, `PendingBuild`, gunfire noise log, Tank facing inference, `peak_enemy_power`, mode hysteresis.
- `intel.rs` — FoW-safe `assess_forces` (with 2v2 ally weight), `is_safe_for_engineer`, armor-first `pick_focus_target`, Artillery clustering, Derrick/scout pickers.
- `economy.rs` — Strategic mode state machine, `geo::find_build_site` base layout (Barracks -> Factory -> Factory #2 -> Helipad), `pending_build` cost reserves, queues, rallies.
- `engineers.rs` — Modular helper pipeline: retreat, pre-Factory recall, build assist, combat-repair-aware repair, dedicated combat medic/salvage, Derricks, auto-mode.
- `infantry.rs` — Lateral-first opening scouts, stealth spotters (`1` pure `HoldFire`, Bazookas fire with armor support), `49t` armor `Fortify`, anti-stealth sweeps, garrison eject.
- `armor.rs` — `motion.rs`-verified `<= 10.8t` Tank reverse cone, `52t`-safe Factory dock, focus-fire cadence, lead-spotter leash, army-relative bridge routing, flanking wings.
- `air_support.rs` — Modular Helicopter helpers (reload, Bazooka evasion, fast transport drops, anti-stealth sweeps), Smoke (`$250`), Artillery (`$850`), 2v2 `MapPing`.
- `thoughts.rs` — Aerospace/recon commander persona (`Mind`) powered by `crate::narrator`.

## Round 22 Clean-Slate Rewrite Summary
- Replaced legacy Round 5 monolith (`planner.rs`, `tactics.rs`) with 10 modular logic files (`3,808` lines excl. `thoughts.rs`, max file `591` lines, every fn `<= 110` lines).
- **Paired A/B (`final-check`, 64g vs `13e0175`):** `1.8% -> 17.0%` (**`+15.2% ± 4.4%`, `z=+3.48`, `+10` wins**); 1v1 `3.6% -> 18.8%` (`z=+2.36`), 2v2 `0.0% -> 15.3%` (`z=+2.52`).
- **Opening drills (3 biomes, 0 rej):** `alpine_village` `Fac1=160s Derr=3`, `urban_desert` `Fac1=158s Derr=2`, `farmland` `Fac1=150s Derr=3`; combat drills mean `41.2%` vs `hof:prev1`.
- **`check` (32g each) vs `hof:prev1` (`hof_r21_carbon`):** 1v1 `19.0%` (5-23-4, `Rear=11.4%`, `LOF=11.0%`), 2v2 `18.8%` (6-26-0, `Rear=9.9%`, `Flank=47.3%`, balanced 16.7–20.0% across all 3 biomes).
- **Other `screen` (16g, 1v1) benchmarks:** `exp:rush` `87.5%` (14-2), `exp:urban` `75.0%` (12-4), `exp:greed` `56.2%` (9-7), `neon_high` `37.5%` (v13) / `25.0%` (v14), `opus_med` `25.0%` (v9), `hof:boss` `18.8%` (3-13, 0 rej), `exp:flanker` `9.4%`, `exp:ambush` `9.2%`.
- **Tests:** `scripts/arena-worker.sh helium_high test` passes 4/4 (0 warnings, strict FoW, 80 APM, gene extremes, thoughts).

## Hypotheses for Next Round
1. **Close the scrap & spotter gap vs `hof:prev1` / `exp:flanker` / `exp:ambush`:** `Scrap` averaged `~400 cr` (vs `1656–3575 cr`) in `check` because only 1 medic Engineer chases battlefield scrap; add a safe 2nd salvage crew on `>= 3` Derricks and keep Engineers clear of Tank pushes.
2. **Double-Factory vs `ai3` Helipad timing:** early Helipad (before Factory #2) hurt midgame Tank counts (`25% -> 10.5%`), so evolve `heli_tech_supply` / `min_attack_tanks` / `attack_power_ratio` and evaluate Helicopter rocket-run micro against exposed flanks (`exp:flanker` / `hof:boss`).
3. **Eliminate remaining 2v2 `BldFail=10` & speed up `urban_desert` `Fac1` (`185s -> ~162s`):** coordinate 2v2 build sites away from ally Engineer paths and add a 3rd Engineer assist when `urban_desert` blocks take longer to circle.
