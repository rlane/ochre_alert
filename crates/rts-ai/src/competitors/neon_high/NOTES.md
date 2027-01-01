## Module Map
- `mod.rs` — public `Competitor` entrypoint; `EvolvableBot`, `CompetitorBot::{hear, think_observation, take_thought}`; dispatches `air::micro_air_pack` or `helis::micro_helis`
- `plans.rs` — `Playbook::{Ambush, Rush, Air}` and `PLANS` table (`ambush` default Tank line, `rush` opening Infantry storm, `air` early-Helipad gunship + 44t Overwatch spotting for 60t Tanks)
- `rush.rs` — infantry rush waves (`micro_rush`) with one-way `Rush::finished` latch, home-hold during `rush_defense_active`, and instant bazooka->rifle `AttackEntity` swap
- `air.rs` — Overwatch Air-Armor (`desired_air_building`, `air_credit_reserve`, `plan_air_production`, `micro_air_pack`, `micro_overwatch_spotter`): Barracks -> 6 Inf -> early Helipad -> Gunships raiding flanks + stationary 44t Overwatch Heli spotting for 60t Tanks, massive-rush (`>=9/14` inf) Helipad pivot, and anti-hoard defense
- `genes.rs` — 12-gene `Params` table (`genes!` macro) updated for 60t cannons (`standoff_dist=42.5`, `spotter_lead=28.0`, `inf_screen_target=8`)
- `genome.json` — shipped evolved genome file (never hand-edit)
- `geom.rs` — deterministic geometry, river-safe `best_dry_staging_ground`, `crate::geo`-backed `best_tank_ground` & stealth cover, HoldFire-discounted `local_power`, footprint build-site search
- `state.rs` — `Memory`, `StrategyMode`, precision `rush_defense_active`, `enemy_air_peak`, air/infantry-discounted FoW Tank estimator, battle ledger, `PincerAssault` launch triggers
- `macro_plan.rs` — 8-Inf (1v1) / 9-Inf (2v2) opening before 2000 cr Factory, shared `rush_inf_target`, `plan_post_factory_barracks`, 2v2 `air` teammate-1 Helipad wing (`>=2` Tanks), reactive Helipad
- `engineers.rs` — 2000 cr Factory & `air` Helipad pre-staging, 60t-aware Tank threat evasion (`58/61t`), rush-clamped Derrick capture, safe scrap collection, field repair
- `infantry.rs` — opening recon (2 scouts + widely-spaced `7.5t` home guards), up to 4 Forest/Crops-only `HoldFire` stealth spotters (no Civilian Building stealth), rear AA Bazooka umbrella, `6.5t` anti-Artillery combat screen spacing
- `infantry_aa.rs` — shared widely-spaced (`6.5t`) fortified rush-defense concave (`opening_base_threat`), instant no-stun AA Bazooka volley control (`micro_aa_bazookas`), Factory AA guard
- `tanks.rs` — 60t-aware Factory docking & short-range reverse, spotter-aware `BaseDefense` standoff (`42t` spotted / `27.5t` self-sight, clamped near buildings), `5.4–5.6t` anti-Artillery concave spacing, `62/64t` duel & shell-noise handling
- `tank_combat.rs` — wide-concave `FormationMove`, `issue_short_reverse`, `is_spotted_by_spotter`-guarded 60t `issue_focus_fire` (self-sight `29t` / `33.5t` bldg, full `58.5t+hg` when Infantry/Heli spots), `64/70t` `PincerAssault` staging, Derrick raid squad
- `helis.rs` — reactive air-superiority Helicopter wing for `ambush`/`rush` with stationary 20t-lead 44t Overwatch spotting when idle
- `support.rs` — post-Factory counter-trench & cluster `ArtilleryCall`, self-covering defensive `SmokeCall` (dropped on own Tanks at `4t` so Tanks shoot out via spotters while untargetable >3.5t), 2v2 `MapPing`
- `thoughts.rs` — live hype-man sports commentator persona (`plan_ambush`, `plan_rush`, `plan_air`, `air_raid`, `rush_defense` shifts)

## Round 33 Game Plans (60t cannon, 44t Heli vision, Infantry/Heli-only spotting, no building stealth)
*All Round 32 numbers below were measured under the old 48t cannon / team-spotting / building-stealth rules.*
1. **`ambush`** (R32 old rules: 45.9%; R33 `plans` 1v1+2v2 vs `hof_r32_carbon`: **`35.9 ± 10.8%`** [`41.4% ahead`]; R33 1v1 `ab` vs `prev1,prev2`: **`40.9% -> 47.2%`** [`+6.3%`]):
   - *Enemy sees (0–8 min):* Fast Factory (`~2:58`), late reactive Helipad (`~7:56`), Tank pincer (`~7:39`).
2. **`rush`** (R32 old rules: 54.5%; R33 `plans` 1v1+2v2 vs `hof_r32_carbon`: **`29.9 ± 10.0%`** [`37.3% ahead`]):
   - *Enemy sees (0–8 min):* Infantry storm (`~5:28` avg vs `carbon_med` with rush defense), Factory (`~3:38`), no Helipad.
3. **`air`** (R32 old rules: 27.4%; R33 `plans` 1v1+2v2 vs `hof_r32_carbon`: **`25.0 ± 10.2%`** [`0 timeouts`], **`3 of 3` different plans**: `4.0` buildings / `1.2` first attack vs `ambush`, `4.0` buildings / `1.0` where vs `rush`):
   - *Enemy sees (0–8 min):* Early Helipad (`~3:27`), Gunship raids (`~6:15`, `27%` off-center) + stationary 44t Overwatch spotting for 60t Tanks, Factory (`~4:29`).

## Round 33 Changes & Verification (`ARENA_ROUND=33`)
- **60t cannon & Infantry/Heli-only spotting (`genes.rs`, `tank_combat.rs`, `tanks.rs`, `engineers.rs`, `support.rs`):**
  - Updated `standoff_dist` (`39.5 -> 42.5`), `spotter_lead` (`25.0 -> 28.0`), Tank engagement/docking/Engineer threat radii (`48–52t -> 58–62t`), and `PincerAssault` staging (`54/64t -> 64/70t`).
  - Added `is_spotted_by_spotter` guard in `issue_focus_fire` so Tanks fire out to `58.5t+hg` when Infantry/Heli spots, while never suiciding forward via `AttackEntity` when unspotted (except self-sight `29t`/`33.5t` bldg or `PincerAssault` building mop-up).
  - Fixed `BaseDefense` overshoot & blind-Tank bug (stand at `42t` clamped near buildings when spotted, close to `27.5t` self-sight when unspotted so Tanks save our Factory vs `stormfront`).
  - Updated `SmokeCall` in `support.rs` to drop directly over our own Tanks (`4t` toward threat) so they shoot out via spotters while untargetable from `>3.5t` and immune to Helicopters.
- **No-building-stealth & anti-Artillery spread (`infantry.rs`, `infantry_aa.rs`, `tanks.rs`):**
  - Removed Civilian Building garrisoning for `HoldFire` stealth spotters (Forest/Crops only) and expanded front spotter pool to up to 4 across `[-30, -10, 10, 30]` for finite spotter capacity (`3` targets/dug-in soldier).
  - Widened Infantry home-defense (`3.2/2.8 -> 7.5/6.5t`), combat-screen (`3.4 -> 6.5t`), and Tank concave (`4.8–5.0 -> 5.4–5.6t`) spacing; cut `stormfront` Artillery infantry wipes from 21 -> 8 in seed-101 trace.
- **Overwatch Air-Armor (`air.rs`, `macro_plan.rs`, `helis.rs`, `plans.rs`):**
  - Added `micro_overwatch_spotter` (stationary 44t-vision Helicopter perch ahead of Tanks, `>=33t` from AA) and stationary idle Overwatch hovering in `helis.rs` — doubled `air` spotter-assisted damage in `gunline` trace (`3150 -> 6565`).
  - Added anti-hoard defense under `base_threat` (`air` no longer dies at `t=210–240s` holding `1900 cr`), tightened AA threat radius to `29.5t` (`0.20` moving-Inf weight, matching 27t open Bazooka sight), restricted Helipad-skip to genuine swarms (`>=9` 1v1 / `>=14` 2v2), and added a 2v2 teammate-1 Helipad wing (`>=2` Tanks) to preserve `3 of 3` distinct plans.
- **Reverted experiments:** Reverted premature `PincerAssault` triggers in `state.rs` (caused `-12%` regression by launching into even armies), `standoff_dist=48.5` (lowered Tank accuracy vs `42.5`), and `want_pre_helis=2` (`air` dropped `25.0% -> 9.7%` vs `carbon_med`).
- **Verification:** `plans` (`screen`, 1v1+2v2 vs `hof_r32_carbon`): **3 of 3 different plans**, `ambush 35.9%`, `rush 29.9%`, `air 25.0% (0 TO)`. Paired 1v1 `ab` vs `prev1,prev2`: `ambush 40.9% -> 47.2% (+6.3%)`, `air 18.9% -> 22.2% (+3.3%)`. `test`: 0 warnings, all `neon_high` checks pass (2 shared save/restore tests only failed because wrapper builds without `bot_opus_med`).

## Hypotheses for Round 34
1. **Replace or redesign `air`'s pre-Factory timing vs `hof_r31_opus` (`13.1%` 1v1):** `air` holds `25–31%` vs `carbon_med` but still loses early vs `opus#siege`/`airstrike` when Factory finishes after `4:20`. Test either early airborne drops (`LoadTransport`/`UnloadTransport` of 6 Infantry onto enemy Derricks/rear) or faster 2-Heli timing after an earlier Factory so `air` clears `35%+` overall while staying `3/3` distinct.
2. **Reduce `rush` timeouts vs `carbon_med`:** Verify `rush` with our new `PincerAssault` building mop-up fix in `tank_combat.rs` on `ab --plan rush`, and tune late-game `rush` Tank push cadence so leading `rush` games finish before 25:00.
3. **Counter enemy Artillery on stationary Tank lines:** Add a short `8t` lateral sidestep when `ambush`/`air` Tanks hold one midfield spot for `>30s` under enemy vision so `gunline` Artillery never farms 20 Tanks over a long game.
