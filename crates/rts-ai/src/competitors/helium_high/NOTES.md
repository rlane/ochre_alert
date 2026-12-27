## Module Map
- `mod.rs` — `Competitor`, `EvolvableBot` (`genome_epoch() = 1`), `CompetitorBot` plan dispatch (`plans`, `follow_plan`), decision cadence.
- `plans.rs` — `Playbook` (`IronLine`, `AirCav`, `OilRaids`), `PLANS`, plus shared new-plan helpers (`pick_builder`, `try_place_building`, `try_reverse_tank`, `queue_units`, `plan_basic_rallies`, `micro_plan_engineers`).
- `air_cav.rs` — Helipad-first Air Cavalry plan: early Heli Engineer snipes, Bazooka evasion, airborne Derrick/rear drops, late Factory ground anchor.
- `oil_raids.rs` — Nomad Derrick Raids plan: Barracks + 4-Engineer/Infantry wave -> Barracks #2 -> split left/right Infantry & Tank hunter packs with no front line, collapsing on oil/armor edge.
- `genes.rs` — 8 tunable thresholds for `iron_line` (`tank_reverse_hp`, `tank_dock_hp`, `attack_power_ratio`, `min_attack_tanks`, `flank_share`, `inf_target_cap`, `heli_tech_supply`, `artillery_min_value`).
- `genome.json` — Clean epoch-1 evolved genome file (never hand-tuned).
- `cmd.rs` — Priority-sorted `CmdQueue` (`has_build_order_for` prevents same-tick Engineer overwrites) applying deferred `CmdEffect`s only to APM-admitted commands.
- `field.rs` — `16x16` FoW-safe `InfluenceField`, Bayesian unseen-enemy power prior, asymmetric Lanchester math, `nok_nc` focus fire.
- `memory.rs` — `TacticalMemory`, unit roles, `PendingBuild`, gunfire noise log, `danger_zones`, Tank facing inference, `seen_enemy_heli`/`seen_enemy_tank`, `is_2v2`, mode hysteresis.
- `intel.rs` — FoW-safe `assess_forces`, `is_safe_for_engineer`, armor-first `pick_focus_target`, Artillery clustering, Derrick/scout pickers.
- `economy.rs` — `iron_line` strategic mode machine, Factory-first build order, reactive AA/Helipad response, distance-guarded `find_build_site`.
- `engineers.rs` — `iron_line` Engineer micro (50t retreat, pre-Factory recall, build assist, repair, scrap-first salvage, Derricks, auto-mode).
- `infantry.rs` — `iron_line` Infantry micro (lateral scouts, forward garrisons, `HoldFire` spotters, Heli-first Bazookas, anti-stealth sweeps).
- `armor.rs` — `iron_line` Tank micro (`<= 10.8t` reverse cone, Factory dock, `nok_nc` focus fire, forward staging, oil-raid wing).
- `air_support.rs` — `iron_line` Helicopter wolfpack helpers, Smoke, Artillery, 2v2 `MapPing`.
- `thoughts.rs` — Aerospace/recon commander persona (`Mind`) emitting `plan_<name>` at t=0 plus key-moment tags for `air_cav` and `oil_raids`.
- `META_STRATEGY.md` — Timeless meta-learning loop, verified sim mechanics, and guardrails.

## Round 28 Game Plans (`final-check` passed, `0` warnings, `896/1024` eval games)
- **`iron_line`** (default, **unchanged**; paired A/B vs `e2446c3`: `9.4% -> 9.4% (+0.0% ± 0.0%, z=+0.00)` on 64g):
  - Enemy sees: Barracks -> Factory (`4:26`), 2nd Barracks (`4:15`), 2nd Factory (`6:31`), `48%` Inf / `0%` Heli by 5:00, first attack `7:53` off-center.
  - Wins: combined-arms Tank line with stealth spotters, `HoldFire`, reverse gear, flanking wings, Artillery.
  - Beaten by: faster Tank mass (`hof:boss`), Helipad-first harass (`hof:prev2`, `exp:flanker`).
  - Score (`plans --mode both`, 64g `screen` vs `hof_r27_neon` + `neon_high`): **`9.4% ± 5.2%`** (`18.8%` / `0.0%`).
- **`air_cav`** (new; `plan_air_cav`, `air_drop_launch`, `air_wolfpack`):
  - Enemy sees: **Helipad first (`0:23`)**, Heli #1 airborne by `t=62s`, `84%` Heli by 5:00, Factory late (`6:39`), first attack **`2:04`**, `21%` base attack.
  - Wins: snipes enemy Engineers early, captures/steals Derricks via airborne drops, evades `>= 2` Bazookas, then pairs Helis with late Tanks & Artillery.
  - Beaten by: massed early Bazooka screens (`exp:rush` `0-16`), 3+ Derrick oil booms (`exp:greed` `0-16`), early 1v1 Helipad mirrors (`hof:prev2` `0-16`).
  - Score: **`6.2% ± 4.3%`** (`12.5%` / `0.0%`; **`50.0%`** on `farmland` vs `hof:prev1` in both 1v1 and 2v2!).
- **`oil_raids`** (new; `plan_oil_raids`, `raids_derrick_push`, `raids_collapse`):
  - Enemy sees: Barracks #1 -> 4-Eng/Inf flood (`79%` Inf by 5:00!), 2nd Barracks (`4:04`), Factory (`4:56`), first attack **`1:30`**, `53%` forward, `20%` base attack.
  - Wins: steals outer Derricks (`d=4v1` in 1v1, `d=5v1` in 2v2 traces; `1.1` stolen/g vs `exp:greed`) with dual split packs & no front line, then collapses both wings onto production.
  - Beaten by: fast Tank rush holding central ground, uncontested `HoldFire` spotter lines punishing open Infantry.
  - Score: **`15.8% ± 5.1%`** (`23.6%` / `8.0%`) — strongest plan in the bot! Exploiter 1v1 checks: `12.5%` vs `exp:greed`, `6.2%` vs `exp:rush`.
- **Distinctness (`final-check`):** **`3 different plan(s) of 3`** (`iron_line`/`oil_raids`: army `1.7`, first attack `8.3`, where `1.9`; `air_cav`/`oil_raids`: buildings `7.6`, army `5.5`, where `1.3`).

## Key Fixes This Round
- `cmd.rs` + `plans.rs`: `CmdQueue::has_build_order_for(eng_id)` fixed same-tick `micro_plan_engineers` / `try_start_drop` overwriting `BuildOrder` (which pinned `pending_build` for 45s at 3 APM).
- `plans.rs`: added damaged-building repair, `50t` Tank retreat guard, scrap-first salvage, `CaptureDerrick` re-issue dedupe, and `EngineerAutoMode` (stopped idle Engineers from walking toward enemy base).
- `air_cav.rs`: capped Helis at 2 until Factory #1 completes, redirected opening Heli #1 straight to enemy Engineers/distant Derricks, lowered Artillery threshold to clear AA Bazookas.

## Plan Ideas Not Built (for later rounds)
- **`sky_siege` (Artillery & Urban Containment):** Barracks -> rush Infantry into central Civilian buildings & Forests on `HoldFire`, delayed Factory, early Smoke + `$850` Artillery vise. Saved because opening mirrors `iron_line` and risks slow timeouts.
- **`tank_flood` (2-Factory Pure Armor Boom):** Barracks -> 3 Eng -> minimal Infantry -> rapid Factory #1 + Factory #2 pure Tank flood. Saved because opening & win condition overlap `iron_line` and lose the same `3 vs 11` Tank fight.

## Next-Round Priorities
1. **Lift `air_cav` on `urban_desert` & `alpine_village`** (`50%` on `farmland`, `0%` elsewhere): pull `Barracks #1` and `Factory #1` earlier via faster Heli #1 Engineer disruption, and add Civilian garrisoning + `HoldFire` spotters so Helis aren't zoned out by hidden Bazookas.
2. **Lift `oil_raids` mid-game conversion** (already `+6.4%` over `iron_line`!): add `HoldFire` stealth spotters per raid pack and tune `Pack A/B` Tank reverse/docking when facing `hof:boss` or `neon_high`'s `ambush` line.
3. **Remember `iron_line` stays the strongest benchmark for Round 28** — once `round_28_plans.md` scores are in, consider upgrading whichever of the three lands lowest.
