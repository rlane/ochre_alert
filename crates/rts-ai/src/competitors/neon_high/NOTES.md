## Module Map
- `mod.rs` — public `Competitor` entrypoint; `EvolvableBot`, `CompetitorBot::{hear, think_observation, take_thought}`; dispatches `air::micro_air_pack` or `helis::micro_helis`
- `plans.rs` — `Playbook::{Ambush, Rush, Air}` and `PLANS` table (`ambush` default Tank line, `rush` opening Infantry storm, `air` early-Helipad gunship wing)
- `rush.rs` — infantry rush waves (`micro_rush`) with one-way `Rush::finished` latch, home-hold during `rush_defense_active`, and instant bazooka->rifle `AttackEntity` swap when enemy soldiers arrive
- `air.rs` — early-Helipad Air Cavalry (`desired_air_building`, `air_credit_reserve`, `plan_air_production`, `micro_air_pack`): Barracks -> 6 Infantry -> Helipad -> 1 pre-Factory Gunship + 2000 cr Factory + 4-Infantry floor, bazooka-mode-aware AA threat, and rush pivot
- `genes.rs` — 12-gene `Params` table (`genes!` macro) used by `ambush` and shared combat modules
- `genome.json` — shipped evolved genome file (never hand-edit)
- `geom.rs` — deterministic geometry, river-safe `best_dry_staging_ground`, `crate::geo`-backed `best_tank_ground` & stealth cover, HoldFire-discounted `local_power`, footprint build-site search
- `state.rs` — `Memory`, `StrategyMode`, precision `rush_defense_active`, `enemy_air_peak`, air/infantry-discounted FoW Tank estimator, battle ledger, `PincerAssault` launch triggers
- `macro_plan.rs` — 8-Inf (1v1) / 9-Inf (2v2) opening before 2000 cr Factory, shared `rush_inf_target`, `plan_post_factory_barracks`, midgame Barracks rebuild, reactive Helipad
- `engineers.rs` — 2000 cr Factory & `air` Helipad pre-staging, Infantry-aware evasion, rush-clamped Derrick capture, safe scrap collection, field repair
- `infantry.rs` — opening recon (2 scouts + dug-in home defense squad), shared rush/pre-Tank defense dispatch, `HoldFire` stealth spotters, rear AA Bazooka umbrella whenever enemy air is active, bazooka->rifle swap vs nearby enemy scouts
- `infantry_aa.rs` — shared cohesive fortified rush-defense concave (`opening_base_threat` holds home line vs multi-unit packs, never trickling pairs out), instant no-stun AA Bazooka volley control (`micro_aa_bazookas` preserving 1.1s laser locks), Factory AA guard
- `tanks.rs` — Factory docking & short-range reverse, 38t BaseDefense standoff vs Infantry rushes, mass-infantry reverse, spotter/ratio-gated staging, fast LOF-blocked unsticking
- `tank_combat.rs` — wide-concave `FormationMove`, `issue_short_reverse`, Tank-first & damaged-production-locking `issue_focus_fire`, river-safe `PincerAssault`, Derrick raid squad
- `helis.rs` — reactive air-superiority Helicopter wing for `ambush`/`rush` with outnumbered umbrella hold over our Tanks/AA
- `support.rs` — post-Factory counter-trench & cluster `ArtilleryCall` (no pre-Factory cash theft), defensive Smoke, 2v2 `MapPing`
- `thoughts.rs` — live hype-man sports commentator persona (`plan_ambush`, `plan_rush`, `plan_air`, `air_raid`, `rush_defense` shifts)

## Round 32 Game Plans (new Rifle/Bazooka & 2000 cr Factory rules; R31 numbers were under old rules)
1. **`ambush`** (R31 old rules: 34.2% [19% TO]; R32 `final-check` vs `hof_r31_opus`+`opus_med`: **`38.9 ± 8.0%`** [`51.9% ahead`, 16/64 TO], `different` 4.7/1.1 vs `rush`):
   - *Enemy sees (0–8 min):* Fast 2000 cr Factory (~3:34), no early Helipad (~7:53), late Tank pincer (~6:27).
   - *Soldiers at 2:00:* 8 living Infantry in 1v1 (2 scouts + 6 dug-in home guards), 18 per team in 2v2.
   - *What beats it:* Massed `exp:gunship` and sustained `+20%` income (`hof:boss`).
2. **`rush`** (R31 old rules: 51.7% [17% TO]; R32 `final-check` vs `hof_r31_opus`+`opus_med`: **`36.0 ± 6.9%`** [`46.0% ahead`, 12/64 TO], `different` 4.7/1.1 vs `ambush`):
   - *Enemy sees (0–8 min):* Barracks -> 16–18 Infantry immediate base storm (~2:37, 36% base attack), Factory (~3:58), no Helipad.
   - *What beats it:* Larger early Infantry swarms (`opus_med#siege`) and massed `exp:gunship`.
3. **`air`** (R31 old rules: 26.0% worst plan [18% TO]; R32 `final-check` vs `hof_r31_opus`+`opus_med`: **`20.7 ± 6.1%`** [`35.6% ahead`, 18/64 TO], `different` 3.1/1.1 vs `ambush`, `3 of 3` different plans):
   - *Enemy sees (0–8 min):* Early Helipad (~4:23) before Factory (~5:03), 1–2 Gunships raiding flanks (~5:16, 23% off-center), then Tanks + Gunships.
   - *What beats it:* Fast Factory Tank timings (`gunline`) and early `siege` rushes when Helipad delays Factory.

## Round 32 Changes & Verification (`ARENA_ROUND=32`)
- **2000 cr Factory update (`air.rs`, `macro_plan.rs`, `engineers.rs`, `support.rs`):** Updated all hardcoded `2200` Factory costs and `2300` 2nd-Factory thresholds to `2000` / `2100`, lowered Engineer pre-stage thresholds (`1720/1920 -> 1550/1750`), and removed `air`'s pre-Factory Artillery call that stole 850 cr right at 2000 cr in `siege` games.
- **Round 32 Rifle/Bazooka & AA umbrella fixes (`infantry_aa.rs`, `infantry.rs`, `rush.rs`, `helis.rs`):**
  - Removed the 3.5s `Fortify` stun in `micro_aa_bazookas` when a Helicopter is already in 31t range and increased reorder cooldown (`20 -> 48` ticks) while skipping already-locked Bazookas so we never reset the 1.1s laser lock.
  - Enabled the rear Tank AA Bazooka umbrella whenever `enemy_air_active` (was gated on `enemy_air_peak >= 4`) and held outnumbered reactive Helis over our Tank+AA umbrella instead of feeding 1v3.
  - Added immediate `AttackEntity` bazooka->rifle switching (0.45s) in `rush.rs`, `infantry_aa.rs`, and `infantry.rs` whenever enemy soldiers enter rifle range of bazooka-mode Infantry.
  - Fixed `opening_base_threat` / `micro_opening_base_defense` so home guards hold together instead of trickling out 2-by-2 into larger enemy Infantry packs.
- **`air` improvements (`air.rs`):** Lowered opening Infantry `8 -> 6` and pre-Factory Helis `2 -> 1`, added a 4-Infantry replenishment floor before Factory (`credits < 1650`), weighted `is_bazooka_mode()` at `1.50` in `aa_threat` with 11s fog memory and stricter AA evasion (`tolerance = n*0.60+0.25`), and restored post-rush Helipad saving.
- **Reverted experiment:** Tested Factory-before-Helipad in `air` (`plans` 96g vs `opus_med`: `26.6%` without pause = 1/3 plans, `20.5%` with pause = 2/3 plans lookalike vs `ambush`); reverted to early-Helipad `air` to preserve **3 of 3 distinct plans**.
- **Verification:** `final-check` confirmed 3/3 distinct plans (`ambush` 38.9% / 51.9% ahead, `rush` 36.0% / 46.0% ahead, `air` 20.7% / 35.6% ahead vs `opus_med`, though `air` was below the 28.9% gap gate vs `ambush`). `test` passes 8/8 with **0 warnings**.

## Hypotheses for Round 33
1. **Replace `air` with a genuinely strong 3rd distinct plan (or airborne-drop / dual-Factory raid doctrine):** Even with 1 pre-Factory Heli and 2000 cr Factory, early-Helipad `air` still pays a ~90s Factory delay (`5:03` vs `3:34`), capping it ~18 pts behind `ambush` (`20.7%` vs `38.9%`). Replacing `air` with either an **early airborne drop** (Helipad -> 1 transport Helicopter dropping 6 Infantry onto enemy Derricks/Engineers + fast Factory) or a **fast-Factory + dual-wing early Tank flank raid** (attacking off-center at ~3:45 with first 2-3 Tanks + Engineer oil steals) could push the 3rd plan above 35% while staying 3/3 distinct.
2. **Fix `air`'s `Helipad` timing on `2000 cr` Factory-first:** If keeping `air` as Factory-first -> Helipad, it needs `2` Helipads or `4+` Gunships by 6:00 AND an early `4:30` Gunship attack so `army` and `first attack` both clear `1.0` vs `ambush`.
3. **Counter `opus_med#siege` 3-5 Heli transitions:** Trace post-R32 `ambush` vs `opus_med#siege` to verify our new AA umbrella and laser-lock preservation cut Tank losses to `HeliRocket`.
