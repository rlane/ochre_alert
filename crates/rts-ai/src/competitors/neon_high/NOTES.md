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

## Round 36-37 Summary (`ARENA_ROUND=36-37`)
- **R36 shipped (`9cc5587`):** active Artillery saving (`220/240 cr`, `min_dug=5/6`), `16t/17s` anti-Arty shift (`tick>=4400`), wider staging/defense spacing (`6.0`/`4.4`), rear-tucked opening Factory (`-0.06`), `want_open_inf` `10/11` (`ambush`), `9/9` (`air`). Verified `+8.7% (z=+1.91)` vs `hof:prev1,bot:opus_med`.
- **R37 `ab --ref d0d1415` audit (`exp:ambush,exp:flanker`, 64g `both` each):**
  - `ambush`: `29.7% -> 27.7% (-2.0% +/- 6.0%, z=-0.33, wins -1)` — R36 edits were NOT the primary cause of `ambush`'s tournament drop.
  - `rush`: `32.5% -> 28.7% (-3.8% +/- 4.9%, z=-0.78, wins -2)` — sharp mode split: **1v1 fell `41.4% -> 28.2% (-13.2% +/- 7.4%, z=-1.77, wins -4)`**, while **2v2 rose `23.7% -> 29.2% (+5.5%, +2 wins)`**.
- **R37 reverted experiments (reverted all `.rs` changes after `final-check` regressed `-9.2%, z=-1.60` vs `hof:prev1,bot:opus_med`):**
  - **1v1 Arty/shift revert + `ambush` `13` Inf + `strong_enough 9/8` + `BaseDefense` LOF nudge:** lifted `ambush` 1v1 `34.9% -> 41.1% (+6.2%, +2 wins; vs hof:prev2 50.7% -> 63.3%)` and `rush` 1v1 `28.2% -> 37.9% (+9.7%, z=+1.40; vs exp:ambush 25.2% -> 43.8%)`, **BUT** regressed `final-check` vs `hof_r36_opus`/`opus_med` (`20.3% -> 11.1%, 1v1 -6.0%, 2v2 -12.3%`) because R36's active Arty saving + `16t/17s` shift are load-bearing against `opus_med`, and `air` `pad_hold` under `base_threat` starved Tanks vs `siege`.
  - **2v2 `ambush` opening Infantry sweep (`32g` 2v2 vs `hof:prev1,hof:prev2`):** monotonic loss when adding passive pre-Factory Infantry (`11/11`: `21.9%` -> `13/14`: `16.5%` -> `14/18`: `10.3%`; `10/10`: `21.2%`). In 2v2, `2800 cr` at 2:00 is a *team total* (`1400/player`), and `exp_ambush`/`exp_flanker` hold `3800-3970 cr` to land Factories at `147-152s`; passive extra Infantry delays Factories without contesting Derricks.
  - **`plans` watch:** raising `ambush` reactive Helipad speed narrowed `ambush` vs `air` to `2 of 3`; keeping `ambush` late-only Helipad + `air` Helipad after Tank #2-3 restored `3 of 3` (`buildings=2.5, army=1.7`).

## Hypotheses for Round 38
1. **Isolate & test ONE fix at a time against BOTH `hof:prev1` AND `hof:prev2` (never bundle reverting R36 Arty/shift with opening/micro edits):**
   - **A (`BaseDefense` Tank LOF-block fix in `tanks.rs`):** `t2` trace (`ambush vs hof:prev1#siege`) lost Factory at `341s` with **7 Tanks alive / 0 lost** and **`65.1%` Tank LOF_BLOCKED**; test ONLY the lateral LOF nudge + `max_behind` cap without touching `support.rs` or `arty_shift`.
   - **B (Active 2v2 Derrick-contesting opening or clean-slate 2v2 coordination):** `neon_high` is eligible for a clean-slate rewrite and has only ~116 lines left under 5,500; in 2v2 `t3` (`ambush vs exp:flanker`), we led `20T vs 16T` at 10:00 then lost **24 Tanks to Artillery** (`spr=29-36`) because teammate `+-16t` split collided with `arty_shift = +-16t`! Fix 2v2 `arty_shift` sign/phase so teammates never stack on top of each other.
   - **C (`ambush` 1v1 `want_open_inf` `10 -> 12-13` alone, keeping R36 Arty/shift intact):** isolate whether `12-13` Inf in 1v1 keeps the `+12.6%` gain vs `hof:prev2` without hurting `opus_med`.
