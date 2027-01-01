## Module Map
- `mod.rs` — public `Competitor` entrypoint; `EvolvableBot`, `CompetitorBot::{hear, think_observation, take_thought}`; dispatches `air::micro_air_pack` or `helis::micro_helis`
- `plans.rs` — `Playbook::{Ambush, Rush, Air}` and `PLANS` table (`ambush` fast Factory + creeping Tank pincer, `rush` 20-22 Inf early storm -> late Factory, `air` Factory -> immediate Helipad after Tank #1 -> 4-7 Gunship wing + Tanks)
- `rush.rs` — infantry rush waves (`micro_rush`) with tight `FormationMove` gather, outnumbered-wall abort/retreat, focused Rifle targeting, and `Rush::finished` latch
- `air.rs` — Fast-Helipad Air-Armor (`desired_air_building`, `air_credit_reserve`, `plan_air_production`, `micro_air_pack`, `micro_overwatch_spotter`): Barracks -> Factory -> immediate Helipad (~3:28) -> 4-7 Gunship flank wolfpack + Tanks, AA-disciplined docking (`0.58` HP) and 44t Overwatch spotting
- `genes.rs` — 12-gene `Params` table (`genes!` macro) for 60t cannons (`standoff_dist=42.5`, `spotter_lead=28.0`, `inf_screen_target=8`)
- `genome.json` — shipped evolved genome file (never hand-edit)
- `geom.rs` — deterministic geometry, river-safe `best_dry_staging_ground`, `crate::geo`-backed `best_tank_ground` & stealth cover, HoldFire-discounted `local_power`, footprint build-site search
- `state.rs` — `Memory`, `StrategyMode`, precision `rush_defense_active`, `enemy_air_peak`, air/infantry-discounted FoW Tank estimator, battle ledger, `PincerAssault` launch triggers
- `macro_plan.rs` — opening production (`8/9` Inf in `ambush`, `20/22` Inf in `rush`), lost-Infantry replacement, boosted `rush_inf_target` (`10-16` 1v1 / `9-14` 2v2), fast Barracks rebuild (`>=2-3` Tanks), reactive Helipad
- `engineers.rs` — Factory & `air` Helipad pre-staging, 60t-aware Tank threat evasion, rush-clamped Derrick capture, safe scrap collection, field repair
- `infantry.rs` — opening recon (2 scouts + tight `3.0t` home guards), up to 4 Forest/Crops `HoldFire` stealth spotters, rear AA Bazooka umbrella, `3.4-3.6t` combat screen with dynamic width-scaled radius & anti-blob pullback
- `infantry_aa.rs` — shared tight (`2.8t`) fortified rush-defense concave (`opening_base_threat`, `micro_opening_base_defense`), instant AA Bazooka volley control, Factory AA guard
- `tanks.rs` — 60t-aware Factory docking (all enemy Infantry within 33t trigger short reverse instead of 180-deg pivot!), spotter-aware `BaseDefense`, periodic 10t anti-Artillery lateral staging shift
- `tank_combat.rs` — wide-concave `FormationMove`, `issue_short_reverse`, `is_spotted_by_spotter`-guarded 60t `issue_focus_fire`, `64/70t` `PincerAssault` staging, Derrick raid squad
- `helis.rs` — reactive air-superiority Helicopter wing for `ambush`/`rush` with stationary 20t-lead 44t Overwatch spotting when idle
- `support.rs` — post-Factory counter-trench & cluster `ArtilleryCall`, self-covering defensive `SmokeCall`, 2v2 `MapPing`
- `thoughts.rs` — live hype-man sports commentator persona (`plan_ambush`, `plan_rush`, `plan_air`, `air_raid`, `rush_defense` shifts)

## Round 34 Summary (`ARENA_ROUND=34`)
- **Diagnosed the Round 33 regression (`ambush` 19.5%, `rush` 35.8%, `air` 16.0%):**
  - `ab --ref 5c9a03d --plan ambush` (1v1 `screen` vs `hof:prev2,exp:ambush`) showed R33 Tank/60t edits actually *helped* vs armor (`28.7% -> 37.5%`, timeouts `6 -> 0`).
  - Traces vs `hof:prev1#stormfront` revealed the true shared cause of losing our first 14–25 soldiers at 2:00–3:00: R33 widened Infantry `FormationMove` spacing to `6.5–7.5t` while keeping fixed `15–24t` radius checks, causing outer Infantry to sit out of 16t rifle range and loop pack-up/re-move unfortified (dealing `0–4` Rifle kills while losing `14–33` to Rifles!).
  - Additional shared bugs found: `plan_opening_barracks` stopped replacing dead Infantry once `opening_inf_queued` hit cap; `rebuild_brk` required `>=5` Tanks (so losing Barracks early left 0 spotters all game); `micro_combat_screen` walked Infantry ahead of Tanks into 35-soldier rifle blobs; `micro_factory_docking` only blocked 180-deg turns for *fortified* Infantry, exposing 37% rear armor to open Bazookas; `rush` marched 12 open rifles head-first into 20 fortified rifles.
- **Shared fixes applied (`infantry.rs`, `infantry_aa.rs`, `macro_plan.rs`, `rush.rs`, `tanks.rs`):**
  - Restored cohesive Infantry spacing (`3.0t` guards, `2.8t` base defense, `3.4–3.6t` combat screen) with squad-width-scaled radius checks to eliminate the unfortify loop, and pulled combat screen behind Tanks when facing `>=8` enemy Infantry blobs.
  - Boosted `rush_inf_target` (`10–16` 1v1 / `9–14` 2v2), replaced dead opening Infantry immediately, prevented saving 2000 cr at 5 soldiers under base attack, and lowered `rebuild_brk` threshold to `2–3` Tanks.
  - Updated `rush.rs` with tight `FormationMove` gather, focus-fire on weak enemy rifles, and outnumbered-wall disengage; bumped `rush` opening Infantry to `20/22` so `rush` stays clearly distinct from `ambush` (`Factory 3:54 vs 2:51`, `infantry@5:00 60% vs 38%`).
  - Fixed `tanks.rs` docking threat check for all enemy Infantry `<33t` (cutting rear armor exposure) and added a periodic `10t` anti-Artillery lateral staging shift in `micro_creep_staging`.
- **Redesigned `air` (`air.rs`, `macro_plan.rs`, `plans.rs`, `thoughts.rs`):**
  - Helipad-first variants (`Factory 5:43–7:31`) cleared `3 of 3` distinctness (`buildings=5.6`, `army=1.4`) but scored only `0.3–18.8%` because 0 Tanks at 4:00–5:00 died to rushes and armor pushes.
  - Switched `air` (both 1v1 and both 2v2 teammates) to **Fast Factory (~2:15–2:45) -> immediate Helipad #1 right after Factory completes (~3:28, holding non-emergency Tank/Infantry spend when base is calm) -> 4–7 Gunship flank wolfpack funded alongside Tanks**, with tighter AA evasion (`tolerance = (n*0.45+0.15).min(2.2)`, dock `<0.58` HP).
  - Free trace (`air` vs `hof:prev2#gunline` seed 101) confirmed `Factory 2:13`, `Helipad 3:28`, `38%` Helicopter share at `5:00` (`2H/2T/4I`), `30%` at `7:00` (`3H/6T/7I`), with Gunships scoring 13 Tank + 21 Inf + 6 Eng kills.
- **Verification:**
  - `plans` (1v1+2v2 `screen` vs `hof:prev1`): `ambush` surged to **`44.1%`** (`63.0%` 1v1!), `rush` surged to **`44.6%`** (`63.8%` 1v1!); `air` reached `26.6%` (`36.9%` ahead) in 1v1 before the immediate-Helipad timing fix and `base_threat` hold fix.
  - `test`: **0 warnings**, all 13 `neon_high` checks pass (within 5,500 line cap, FoW/80 APM, plans, thoughts, gene extremes; the 2 shared restore tests only fail because wrapper omits `bot_opus_med`).

## Hypotheses for Round 35
1. **Verify `air` distinctness & 2v2 win rate with the new Factory->immediate-Helipad build:** Check `plans --mode both` first; if `air` Helipad timing (`~3:30`) and `helicopters@5:00` (`>=25%`) pass `3 of 3` cleanly, tune `air` 2v2 coordination (e.g., teammate 0/1 synchronized Gunship wolfpack focus on one flank rather than splitting into AA).
2. **Cut remaining `air` Gunship Bazooka losses (`11` lost vs `gunline`):** Add a short burst-and-kite retreat timer after 3–4 rockets on targets near Infantry, or pair Gunships with a `SmokeCall` on enemy Bazooka lines while Tanks push.
3. **Improve `ambush`/`rush` vs `hof:prev2#gunline` (`31–38%` 1v1):** Trace worst losses vs `gunline` to verify whether `10t` anti-Artillery shifts and faster flanking break `gunline`'s stationary Tank trap.
