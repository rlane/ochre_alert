## Module Map
- `mod.rs` — public `Competitor` entrypoint; `EvolvableBot`, `CompetitorBot::{hear, think_observation, take_thought}`; dispatches `air::micro_air_pack` or `helis::micro_helis`
- `plans.rs` — `Playbook::{Ambush, Rush, Air}` and `PLANS` table (`ambush` fast Factory + creeping Tank pincer, `rush` 20-22 Inf early storm -> late Factory, `air` Factory -> immediate Helipad after Tank #1 -> 4-7 Gunship wing + Tanks)
- `rush.rs` — infantry rush waves (`micro_rush`) with tight `FormationMove` gather, outnumbered-wall abort/retreat, focused Rifle targeting, and `Rush::finished` latch
- `air.rs` — Fast-Helipad Air-Armor (`desired_air_building`, `air_credit_reserve`, `plan_air_production`, `micro_air_pack`, `micro_overwatch_spotter`): Barracks -> Factory -> immediate Helipad (~3:28) -> 4-7 Gunship flank wolfpack + Tanks, AA-disciplined docking (`0.58` HP) and 44t Overwatch spotting
- `genes.rs` — 12-gene `Params` table (`genes!` macro) for 60t cannons (`standoff_dist=42.5`, `spotter_lead=28.0`, `inf_screen_target=8`)
- `genome.json` — shipped evolved genome file (never hand-edit)
- `geom.rs` — deterministic geometry, river-safe `best_dry_staging_ground`, `crate::geo`-backed `best_tank_ground` & stealth cover, HoldFire-discounted `local_power`, footprint build-site search
- `state.rs` — `Memory`, `StrategyMode`, precision `rush_defense_active`, `enemy_air_peak`, air/infantry-discounted FoW Tank estimator, battle ledger, `PincerAssault` launch triggers
- `macro_plan.rs` — opening production (`8/9` Inf in `ambush`, `20/22` Inf in `rush`), stronger AA Bazooka scaling (`mass_air >= 2`), rear-tucked Helipad placement (`-0.08` behind home), immediate Barracks rebuild (`>= 1` Tank), dead `air_2v2_wing` code pruned, reactive Helipad
- `engineers.rs` — Factory & `air` Helipad pre-staging, guaranteed first Factory/Helipad placement past `4:10`, 60t-aware Tank threat evasion, rush-clamped Derrick capture, safe scrap collection, field repair
- `infantry.rs` — opening recon (2 scouts + dug-in home guards), stealth spotters (trimmed to 1-2 under air threat so more Bazookas guard Tanks), rear AA Bazooka umbrella (`2/3` of combat Inf), `3.4-3.6t` combat screen with anti-blob pullback
- `infantry_aa.rs` — fortified rush-defense concave (`3.4t` spacing, `8.5t` arc, auto-fire keeps dug-in rifles fortified instead of chasing edge targets), instant AA Bazooka volley control, Factory AA guard (`combat_inf >= 6`)
- `tanks.rs` — 60t-aware Factory docking (enemy Infantry within 33t trigger short reverse instead of 180-deg pivot), spotter-aware `BaseDefense`, periodic 10t anti-Artillery lateral staging shift
- `tank_combat.rs` — wide-concave `FormationMove`, `issue_short_reverse`, `is_spotted_by_spotter`-guarded 60t `issue_focus_fire`, `64/70t` `PincerAssault` staging, Derrick raid squad
- `helis.rs` — reactive air-superiority Helicopter wing for `ambush`/`rush` with stationary 20t-lead 44t Overwatch spotting when idle
- `support.rs` — post-Factory counter-trench & cluster `ArtilleryCall`, self-covering defensive `SmokeCall`, 2v2 `MapPing`
- `thoughts.rs` — live hype-man sports commentator persona (`plan_ambush`, `plan_rush`, `plan_air`, `air_raid`, `rush_defense` shifts)

## Round 36 Summary (`ARENA_ROUND=36`)
- **Shipped shared anti-`opus_med` + opening survival improvements (`support.rs`, `tanks.rs`, `macro_plan.rs`, `infantry_aa.rs`, `tank_combat.rs`, `air.rs`):**
  - **Active Artillery saving (`support.rs`)**: lowered trench-artillery trigger (`7 -> 6` dug-in, `5` under rush) and added `saving_for_arty_until` (`credits >= 220` at `>= 2` Tanks for trenches, `credits >= 240` at `>= 6` Tanks for clusters); turned `Arty=0` traces into `4-8` barrages killing 13-15 Tanks + 34-74 Infantry per game vs `hof:prev1`.
  - **Anti-Artillery staging (`tanks.rs`, `infantry_aa.rs`)**: increased periodic lateral staging shift from `10t / 32s` (`tick >= 5400`) to `16t / 17s` (`tick >= 4400`), widened Tank staging spacing (`5.4 -> 6.0` at `>= 6` Tanks), and widened fortified home-defense spacing (`3.4 -> 4.4`); eliminated 8-Tank Artillery wipes in traces vs `gunline`.
  - **Safer opening & Bazooka standoff (`macro_plan.rs`, `air.rs`, `tank_combat.rs`)**: tucked opening Factory behind home (`+0.05 -> -0.06` so `siege`/`stormfront` Infantry cannot snipe it), raised opening Infantry (`ambush`: `8/9 -> 10/11` with `8` floor; `air`: `7/8 -> 9/9` with `7` floor while preserving `HEAD`'s Helipad timing & 4-7 Gunships for `3 of 3` distinctiveness), and raised unspotted `PincerAssault` Bazooka standoff (`32 -> 34t`).
  - **Verification (`ab --suite screen --mode both --opponents hof:prev1,bot:opus_med`, 64g paired vs `HEAD`):** **`8.9% -> 17.6%` (`+8.7% +/- 4.6%, z=+1.91, +6 wins`)** — 1v1 `7.6% -> 19.7%` (`+12.0%, z=+2.06`), 2v2 `10.1% -> 15.5%` (`+5.4%`), `ahead` `32.3% -> 35.9%`, timeouts `28 -> 22`. On `air` (`64g` vs `hof:prev1,hof:prev2`): `1v1 vs hof_r35_opus` `2.4% -> 13.1%` (`+10.7%`, `+2 wins`), `overall` `23.0% -> 18.3%` (`-4.7%`, inconclusive).
- **Reverted experiments:**
  - Dual-Barracks `air` (`15-16` Inf -> Factory `@ 5:51`): cleared `3 of 3` (`buildings=4.4, army=1.9`) but collapsed to `0.1%` in `final-check` (`-5.0%, z=-2.26` whole bot) due to 5:51 Factory.
  - Aggressive `state.rs` `blind_ok`/`late_decisive`/`max_army_push` thresholds caused premature pushes into `opus_med` (`ahead` dropped `32.3% -> 15.3%`); reverted.
  - Tighter `air.rs` AA tolerance (`1.65-1.80` + midpoint AA check) regressed `air` `-36.5%` (`z=-2.99`) vs `hof:prev2`, confirming R35 finding that `tolerance=2.2` is needed.

## Hypotheses for Round 37
1. **True Infantry-first `air` (single-Barracks `14-15` Inf -> Factory @ 2:35 -> Helipad @ 4:00) WITHOUT cutting Gunship aggression (`tolerance=2.2`)**: Iter 1 hit `+24.4%` (`z=+2.20`) vs `hof:prev1` 1v1 with `15` Inf, and lost vs `carbon_med` only because `15` Inf + timid AA (`1.65`) + `pad_hold` stalled Tanks; test `12-13` Inf with `tolerance=2.2` and `pad_tanks_req=2` (or early flank Infantry pin that doesn't delay Factory past `2:45`).
2. **Finish won games without suiciding into `opus_med`**: traces showed `17T+3H vs 1T` and `11T+2H vs 0T` timeouts because `prior_tanks` regrows to `34` after wiping the enemy army; track cumulative enemy Tank kills or only relax `blind_ok` when our forward spotters/Helis confirm enemy base is empty.
3. **Counter `gunline`'s late 4-6 Helis in `ambush`**: traces lost `10` Tanks to `HeliRocket` in `ambush vs gunline` when Tanks outran Infantry AA (`5.4` vs `4.0`); build reactive Helipad earlier or tether AA Infantry closer during pushes.
