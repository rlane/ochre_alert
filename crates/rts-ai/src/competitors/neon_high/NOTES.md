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

## Round 35 Summary (`ARENA_ROUND=35`)
- **Shared Anti-Air, Fortified Defense & Production fixes shipped (`macro_plan.rs`, `infantry.rs`, `infantry_aa.rs`, `engineers.rs`):**
  - Triggered `mass_air` AA Bazooka scaling at `>= 2` enemy Helis (was `4`), raised `air_active`/`mass_air` floors (`7`/`9-11`), trimmed `HoldFire` spotters/watchers under air threat so more Bazookas stay weapon-hot, expanded rear AA Tank umbrella to `2/3` of combat Infantry, and only peeled `base_aa_guards` at `>= 6` combat Infantry.
  - Fixed `rebuild_brk` so lost Barracks always rebuild immediately (`>= 1` Tank instead of `>= 3`), tucked Helipads behind home (`-0.08` anchor so rushes cannot snipe them), bypassed `site_safe` (`tick > 5000`) for first Factory/Helipad in `engineers.rs`, and pruned dead `air_2v2_wing` branches in `macro_plan.rs`.
  - Fixed `infantry_aa.rs` fortified rifle defense: stopped issuing `AttackEntity` to dug-in riflemen against edge-range Infantry (which packed them up to chase), tightened arc (`8.5t`), and widened spacing (`2.8` -> `3.4t`) to cut Artillery splash.
  - Result on `plans` (`screen` vs `hof:prev1` / `hof:prev2`): `ambush` hit **`44.5%`** 1v1 (`50.9%` vs `hof_r34_carbon`, `38.1%` vs `hof_r31_opus`) and **`34.8%`** 1v1+2v2; `rush` hit **`40.7%`** 1v1 (`62.5%` vs `hof_r34_carbon`) and **`44.0%`** 1v1+2v2.
- **`air` experiments (reverted `air.rs` to `HEAD` after `-2.30 SE` regression):**
  - Tested pure Helipad-first (`Helipad @ 2:11 -> 1-3 Helis -> Factory @ 5:41-7:20`): cleared **`3 of 3` distinct** (`buildings=5.7-6.8`, `army=1.5-3.4`, `where=1.4-2.1`) and reached `31.2%` 1v1 vs `hof_r34_carbon`, but collapsed vs `hof_r31_opus` (`0.0%`) and in 2v2 (`9.7%` combined in `final-check`) due to 0 Tanks before `5:41` and 3 stolen Derricks.
  - Tested Fast-Factory -> Tank-0-paused Immediate Helipad + timid AA micro (`tolerance=1.5`, hover-`Move` on soft targets): regressed vs `HEAD` `air` (`34.6% -> 15.6%`, `z=-2.30` on 32g paired `ab`) and still landed `2 of 3` (`army=0.9`, `Helipad 5:37`). Reverted `air.rs`/`plans.rs`/`thoughts.rs` to `HEAD` rather than shipping a `-2.30 SE` regression.

## Hypotheses for Round 36
1. **Replace `air` with a truly distinct, high-winrate 3rd plan (`skyfall`-style Infantry+Dual-Helipad OR Dual-Barracks/Fast-2nd-Factory):** `air` MUST avoid `Factory`-first (to clear `3 of 3` lookalike penalty), yet pure 6-Inf + Helipad dies in 2v2. Give Helipad-first `16-20` active Derrick-controlling Infantry + Artillery/Smoke + dual Helipads (like `skyfall`), OR make Plan #3 a **Dual-Barracks Mid-Map Trench Siege + Smoke/Artillery -> Tanks** (distinct on `2nd Barracks` + `infantry@5:00` + `where`, proven `48-55%` by `stormfront`/`siege`).
2. **Keep `air` aggressive micro if keeping Helis:** `HEAD`'s `air.rs` (`tolerance=2.2`, `0.58` dock, `AttackEntity`) scored `34.6%` (`50.0%` 1v1) on `screen`; timid AA pullout (`1.5`) and `Move`-hover hurt by `-19%`.
3. **Improve 1v1/2v2 vs `opus_med` (`gunline`):** Trace worst `ambush`/`rush` losses vs `hof:prev2#gunline` to counter stationary Tank traps.
