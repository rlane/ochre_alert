## Module Map
- `mod.rs` — `Competitor`, `EvolvableBot` (`genome_epoch() = 1`), `CompetitorBot` plan dispatch (`plans`, `follow_plan`), decision cadence.
- `plans.rs` — `Playbook` (`IronLine`, `Bastion`, `Spearhead`), `PLANS`, shared helpers (`count_b`, `count_u`, `pick_builder`, `try_place_building`, `try_reverse_tank`, `queue_units`, `plan_basic_rallies`, `micro_plan_engineers`, `micro_plan_tanks`, `plan_basic_support`).
- `defense.rs` — Shared FoW-safe rush & air-fleet detector (`update_defense_memory`, `assess_defense`), `defense_anchor`, `threatened_building_enemy`, `select_home_guards`, `pick_defense_target`, `micro_defense_unit`, `pick_production_target`, `visible_artillery_target`.
- `bastion.rs` — `bastion` plan: multi-Barracks, Civilian garrisons, fortified Bazooka trenches, early `Visible`-only Artillery & Smoke, Barracks #2 priority, shared Tank finish.
- `spearhead.rs` — `spearhead` plan (replaces `oil_raids`): dual-Barracks cohesive flanking Infantry blitz straight onto enemy production (zero Artillery/garrisons), follow-up Factory Tanks.
- `genes.rs` — 8 tunable thresholds for `iron_line` (`tank_reverse_hp`, `tank_dock_hp`, `attack_power_ratio`, `min_attack_tanks`, `flank_share`, `inf_target_cap`, `heli_tech_supply`, `artillery_min_value`).
- `genome.json` — Clean epoch-1 genome file (never hand-tuned).
- `cmd.rs` — Priority-sorted `CmdQueue` (`has_build_order_for`) applying deferred `CmdEffect`s only to APM-admitted commands.
- `field.rs` — `16x16` FoW-safe `InfluenceField`, Bayesian unseen-enemy power prior, asymmetric Lanchester math, `nok_nc` focus fire.
- `memory.rs` — `TacticalMemory`, unit roles, `PendingBuild`, gunfire noise log, `danger_zones`, Tank facing inference, `rush_alert_until`, `enemy_heli_count_seen`, `enemy_inf_peak`, mode hysteresis.
- `intel.rs` — FoW-safe `assess_forces`, `is_safe_for_engineer`, armor-first `pick_focus_target`, Artillery clustering, Derrick/scout pickers.
- `economy.rs` — `iron_line` strategic mode machine, Factory-first build order, AA Bazooka scaling, distance-guarded `find_build_site`.
- `engineers.rs` — `iron_line` Engineer micro (50t retreat, pre-Factory recall, build assist, repair, scrap-first salvage, Derricks, auto-mode).
- `infantry.rs` — `iron_line` Infantry micro (lateral scouts, forward garrisons, `HoldFire` spotters, `defense.rs` hook, anti-stealth sweeps).
- `armor.rs` — `iron_line` Tank micro (`<= 10.8t` reverse cone, Factory dock, `nok_nc` focus fire, forward staging, oil-raid wing).
- `air_support.rs` — `iron_line` Helicopter wolfpack helpers, Smoke, Artillery, 2v2 `MapPing`.
- `thoughts.rs` — Aerospace/recon commander persona (`Mind`) emitting `plan_<name>` plus `bastion_*`, `rush_alert`, and `spearhead_*` tags.
- `META_STRATEGY.md` — Timeless meta-learning loop, verified sim mechanics, and guardrails.

## Round 31 Results (`480/512` eval games, `1/1` free `final-check`, `test` 8/8 `0` warnings)
All scores below follow the **new Round 31 timeout rule** (timeout gives at most 25% to side ahead, 0 to other). Earlier Round 30 scores marked *(old rule)*.

- **Shared `plans.rs`:** extracted `micro_plan_tanks` and `plan_basic_support` so `bastion` and `spearhead` share Tank reverse/dock/focus-fire and production-targeting logic well under the folder cap.
- **`iron_line` (reverted to proven Round 30 baseline `ad286c4`):**
  - Tried raising pre-Factory Infantry (`3 -> 10` then `5`) and disabling early scouts; Factory slipped `2:01 -> 4:44..5:03`, and `final-check` A/B showed `-6.8%` overall (`-13.5%` in 2v2, `z=-2.30`, `16.3% -> 9.5%`, `wins -4`) vs `ad286c4`. Reverted `economy.rs`, `infantry.rs`, and `armor.rs` to restore baseline.
  - Enemy sees (`plans` 1v1 vs `opus_med`, 16g): Factory `3:24`, Helipad `never`, 2nd Barracks `never`, Inf `41% -> 34%`, first attack `7:03`, off-centre `19%`, on-base `8%`.
  - Baseline `final-check` (64g 1v1+2v2 vs `hof_r30_opus`/`opus_med`): **`16.3%`** (`12.5%` 1v1, `20.1%` 2v2, `ahead 33.4%`); 1v1 `plans` vs `opus_med`: **`12.5% ± 12.5%`** (`5` TO, `ahead 25.2%`).
  - Final attack trigger: `AllIn` on `huge_lead` or `t > 12m` with `6` armor/air; `Push` at `min_attack_tanks` with Bayesian power ratio.
  - Beaten by: early `siege`/`rush` (`4%`/`9%` new rule, R30 brief) before Factory finishes.
- **`bastion` (Barracks #2 priority + earlier Factory + Fortify unpack fix):**
  - Fixed `Fortify` unpack/re-dig loop (`Frt=149` in `siege` trace), capped garrisons to `2` during `rush_alert`, unlocked Factory after `t=165s` (when not facing `heavy_air`), and prioritized Barracks #2 before Artillery #2.
  - Enemy sees (`plans` 1v1 vs `opus_med`, 16g): Factory `6:40`, 2nd Barracks `3:50`, Inf `100% -> 95%`, first attack `2:43` (restored `mass_ready=16`/`late_push=8m` for `~3:20-4:00` separation from `spearhead`).
  - Wins: fortified Bazookas + `Visible`-only Artillery break waves/Helis (`21` Arty kills vs `siege`), then Tanks/Infantry push production.
  - Final attack trigger: `mass_ready` (`16` Inf / `18` 2v2), `strong_lead`, `broken_wave_push` exiting `Defend`, or `late_all_in` (`t>=11m`).
  - Scores: `final-check` (64g 1v1+2v2 vs `hof_r30_opus`/`opus_med`): **`21.4% ± 5.6%`** (`ahead 47.2%`, `34` TO — strongest plan vs `opus_med`!). 1v1 `plans` vs `siege`/`rush`/`gunship`: **`27.7%`** Run 1 (`64.5%` gunship, `12.5%` rush, `6.2%` siege), **`23.6%`** Run 2 (`12.9%` siege, `45.5%` gunship, `ahead 40.5%`), **`23.6%`** Run 3 (`52.1%` gunship, `12.5%` rush, `6.2%` siege).
  - Beaten by: `opus_med#siege` (`6-13%`) when outnumbered before Barracks #2 completes, and timeouts vs `opus_med`.
- **`spearhead` (replaces `oil_raids`, `9%` new / `10.3%` *(old rule)*, and intermediate `sky_lance`, `0.0%`):**
  - First tried `sky_lance` (early Helipad + Bazooka screen), but it hit `6.2% / 2.1% / 2.1%` vs threats (`0.0%` in 64g `final-check` vs `opus_med`) because `Helipad` arrived too late (`3:42-4:12`) and early pushes killed unfinished pads.
  - Replaced with `spearhead.rs`: cohesive dual-Barracks flanking Infantry blitz (1 early scout, zero Artillery, zero Civilian garrisons, direct `pick_production_target` rush, widened `flank_waypoint` offset `66.0` for distinctness vs `bastion`), with follow-up Factory Tanks via `plans::micro_plan_tanks`.
  - Enemy sees (`plans` 1v1 vs `opus_med`, 16g): 2nd Barracks `6:33`, Factory `never`, Inf `100% -> 100%`, first attack `1:35`, forward `48%`, off-centre `8%` (widened after run to target `>10%`), on-base `46%`.
  - Final attack trigger: `Push` at `10` Inf (`11` 2v2) or `2` Tanks; `AllIn` at `22` Inf, `4` Tanks, or `t>=7m`.
  - Scores: 1v1 `plans` vs `opus_med` (16g): **`43.8% ± 11.3%`** (`1` TO, `ahead 46.1%` — strongest 1v1 score in the bot!). Post-flank-widening tweak and `bastion` `mass_ready` restore verified with `test` 8/8 `0` warnings (no `plans` budget left for a full 48g re-run).
  - Beaten by: untested directly against `exp:gunship` after swapping from `sky_lance`; massed Infantry rushes usually counter it well.

## Next-Round Priorities
1. **Verify `bastion`/`spearhead` distinctness & `spearhead` vs `exp:gunship` / `neon_high#rush`:** confirm widened flank offset (`66.0`) and `bastion`'s `mass_ready=16` clear `LOOKALIKE` reliably across both 1v1 and 2v2.
2. **Speed up `iron_line` finish & early defense:** without delaying its `3:24` Factory, test holding 6–7 soldiers near home until `t=120s` while still scouting Derrick #3, and trim its `7:03` first attack.
3. **Cut `bastion`'s 34/64 timeouts vs `opus_med`:** trigger an earlier Artillery-backed Tank push once Factory completes and `my_inf >= 18`.
