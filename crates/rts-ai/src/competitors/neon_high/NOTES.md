## Module Map
- `mod.rs` — public `Competitor` entrypoint; `EvolvableBot`, `CompetitorBot::{hear, think_observation, take_thought}`; dispatches `air::micro_air_pack` or `helis::micro_helis`
- `plans.rs` — `Playbook::{Ambush, Rush, Air}` and `PLANS` table (`ambush` default Tank line, `rush` opening Infantry storm, `air` early-Helipad gunship wing)
- `rush.rs` — infantry rush waves (`micro_rush`) with one-way `Rush::finished` latch and home-hold during `rush_defense_active`
- `air.rs` — early-Helipad Air Cavalry (`desired_air_building`, `air_credit_reserve`, `plan_air_production`, `micro_air_pack`): trains 3 home Infantry/Bazookas before Heli #2, cancels unfinished Helipad (<65%) on rush and pivots to Factory via `rush_occurred`
- `genes.rs` — 12-gene `Params` table (`genes!` macro) used by `ambush` and shared combat modules
- `genome.json` — shipped evolved genome file (never hand-edit)
- `geom.rs` — deterministic geometry, river-safe `best_dry_staging_ground`, `crate::geo`-backed `best_tank_ground` & stealth cover, HoldFire-discounted `local_power`, footprint build-site search
- `state.rs` — `Memory`, `StrategyMode`, precision `rush_defense_active` (`fwd_inf`/`advancing_inf`/`mass_early_inf`, one-way `rush_occurred`), `enemy_air_peak`, air/infantry-discounted FoW Tank estimator, battle ledger
- `macro_plan.rs` — `2I+2E+1I` / `2I+1E+1I` opening, shared `rush_inf_target` & `plan_post_factory_barracks` (scales Bazookas up to 15 on `enemy_air_peak >= 3/4`), rearward Factory placement under rush, reactive Helipad
- `engineers.rs` — Factory & 1v1-`air` Helipad pre-staging, Infantry-aware evasion, rush-clamped Derrick capture, safe scrap collection, field repair
- `infantry.rs` — opening recon (fortifies 3rd+ opening Infantry at home in 1v1 `air`), shared rush/pre-Tank defense dispatch, `HoldFire` stealth spotters, rear AA Bazooka umbrella behind Tanks under mass air, urban garrisons
- `infantry_aa.rs` — shared fortified rush-defense concave (`opening_base_threat`, `micro_opening_base_defense`), non-unfortifying AA Bazooka volley control (`micro_aa_bazookas`), Factory AA guard
- `tanks.rs` — Factory docking & short-range reverse, 38t BaseDefense standoff vs Infantry rushes, mass-infantry reverse, spotter/ratio-gated staging, fast LOF-blocked unsticking
- `tank_combat.rs` — wide-concave `FormationMove`, `issue_short_reverse`, Tank-first `issue_focus_fire`, river-safe `PincerAssault`, Derrick raid squad
- `helis.rs` — reactive air-superiority Helicopter wing for `ambush`/`rush` with outnumbered air-fleet evasion
- `support.rs` — counter-trench `ArtilleryCall` (`find_trench_artillery_target`, enabled pre-Factory in `air` once 8+ Infantry hold home under rush), midgame Artillery, defensive Smoke, 2v2 `MapPing`
- `thoughts.rs` — live hype-man sports commentator persona (`plan_ambush`, `plan_rush`, `plan_air`, `air_raid`, `rush_defense` shifts)

## Round 30 Game Plans
1. **`ambush`** (R29 overall: 52.9%; R29 vs threats: 13% `siege`, 37% `rush`, 29% `exp:gunship`; R30 `plans` vs `hof_r29_opus`+`opus_med`: 31.7%):
   - *Enemy sees (0–8 min):* Fast Factory (`3:47` avg), no early Helipad, late first attack (`7:09`).
   - *How it wins:* Precision rush defense + rearward Factory if rushed; otherwise hidden `HoldFire` spotters feed 48t Tank concaves, Factory docking, Derrick raids, and Anvil+Hammer `PincerAssault`.
   - *Final attack trigger:* `PincerAssault` launches when team Tanks >= 11 (1v1) / 20 (2v2) and ratio >= `strike_advantage`, after winning a Tank trade (`battle_won_push`), on ally Attack ping in 2v2, at `t >= 12:00` (`late_decisive`), or near max army (`max_army_push`).
   - *What beats it:* Sustained `opus_med#siege` trench storms before Factory, massed `exp:gunship` (7-9 Helis + Artillery), and `+20%` income (`hof:boss`).
2. **`rush`** (R29 overall: 74.7%; R29 vs threats: 17% `siege`, 50% `rush`, 38% `exp:gunship`; R30 `plans` vs `hof_r29_opus`+`opus_med`: 20.9%):
   - *Enemy sees (0–8 min):* Barracks -> 12 Infantry (`77%` inf@5:00), immediate base storm at `1:48`, late Factory (`4:50`), no Helipad.
   - *How it wins:* Overwhelms Factory-first openings before Tanks spawn, holds gathering wave at home if counter-rushed by a larger swarm, then transitions into Tanks (`Rush::finished` latch).
   - *Final attack trigger:* First 10-Infantry wave launches immediately upon gathering; post-transition Tank `PincerAssault` shares `ambush`'s launch triggers.
   - *What beats it:* Larger dedicated Infantry swarms (`opus_med#siege`) and fortified early Bazooka + Helipad openers.
3. **`air`** (R29 overall: 44.7% worst plan; R29 vs threats: 2% `siege`, 9% `rush`, 34% `exp:gunship`; R30 `plans` vs `hof_r29_opus`+`opus_med`: 21.1%; R30 1v1 A/B checkpoint vs threats: `5.3% -> 13.2%`, `+7.9% ± 3.8%`, `z=+2.10` [`exp:gunship 0%->18.1%`, `siege 0%->13.6%`, `gunline 14.8%->21.2%`]):
   - *Enemy sees (0–8 min):* Early Helipad (`1:12` combined), Factory `5:24`, `25%` Helis@5:00, flank raids at `5:26` (`23%` off-center).
   - *How it wins:* 1v1 Barracks -> Helipad -> Heli #1 -> 3 home-fortified Infantry/Bazookas -> Heli #2 -> Factory + Tanks + Gunships; under a real early rush cancels unfinished Helipad (<65%, 75% refund), drops pre-Factory Artillery on 7+ dug-in trenches once 8+ Infantry hold home, and pivots straight to Factory (`rush_occurred` latch).
   - *Final attack trigger:* Gunship pack raids flanks/Engineers continuously; ground+air `PincerAssault` launches using shared Tank ratio/trade/late-game triggers once Tanks mass.
   - *What beats it:* Fast 1v1 `neon_high#rush` (narrow Factory timing gap after rush defense) and superior `exp:gunship` air fleets + Artillery.

## Round 30 Changes & Verification (`ARENA_ROUND=30`)
- **Pruned codebase (`engineers.rs`, `tanks.rs`, `state.rs`):** Net `-105` lines across 7 files (`280` lines of headroom under cap, every file cleanly under 750).
- **Precision rush alarm (`state.rs`):** Replaced map-wide `tracked_inf >= 6` with forward (`axis_progress <= 0.62`), home-advancing velocity (`vx/vz` toward home), or early-mass (`>= 10` before `2:20`) checks plus map-scaled home/base radii and one-way `rush_occurred` latch. Confirmed zero false alarms against `opus_med#gunline` (`t=120s` Factory in `ambush`, `t=105s` Helipad / `t=244s` Factory in `air`).
- **Hardened `air` vs rushes & gunships (`air.rs`, `infantry.rs`, `macro_plan.rs`, `support.rs`):** Trains 3 home-fortified Infantry/Bazookas before Heli #2, cancels unfinished Helipads (<65% built, `slot: 20`) and pivots straight to Factory under rush (`rush_occurred`), stops solo Helis diving home Bazooka blobs, enables pre-Factory counter-trench Artillery strictly in `air` once 8+ Infantry hold home (killed 11 entrenched `siege` Infantry at `t=164s` in trace, turning a `t=229s` loss into a 25-min fight), and adds rear AA Bazookas (`-5t` behind Tanks) + `enemy_air_peak` Bazooka scaling (up to 15 Bazookas vs mass air).
- **Reverted shared `PincerAssault`/infantry over-tweaks:** Earlier pass with aggressive `PincerAssault` launches, `mass_air >= 3` on `ambush`, and pre-Factory Artillery in `ambush`/`rush` regressed 1v1 vs `opus_med` (`-13.8%` in `final-check`, `z=-1.31` overall); reverted those shared regressions (`both` A/B recovered to `23.7% -> 23.0%`, `z=-0.12`, with 2v2 `+10.4%`, `16.5% -> 26.9%`) and scoped pre-Factory Artillery / `mass_air >= 3` / `720`-tick latch strictly to `air`.
- **`test`:** 8/8 passed, **0 warnings**.
- **Plan distinctiveness (`final-check 1/2`):** **3 of 3 different plans** (`ambush` 31.7%, `rush` 20.9%, `air` 21.1% vs `hof_r29_opus` + `opus_med`).

## Hypotheses for Round 31
1. **Close out winning 1v1/2v2 games without blind-suiciding into `gunline`:** Only lower `PincerAssault` thresholds when we have *vision* of enemy buildings or confirmed enemy Tank count `< 4` after `t=12:00`, and keep Tanks firing on one damaged production building at a time (`finish_prod`) only when `enemy_tanks_near == 0`.
2. **Rebuild destroyed Barracks cleanly post-rush:** After `opus_med#siege` destroys our opening Barracks while Factory survives behind home, reserve 1200 cr to rebuild Barracks once we reach `>= 5` Tanks so we never fight the midgame blind with 0 spotters/Engineers.
3. **Speed up `air`'s post-rush Factory vs `neon_high#rush`:** After canceling Helipad and holding Wave 1, replace the 2nd Engineer at 4+ Infantry so the pivot Factory finishes in 23s instead of 40s.
