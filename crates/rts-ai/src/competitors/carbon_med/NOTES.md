# carbon_med — Persistent Engineering Notes (Gemini Carbon Medium)

## Current State (End of Round 8)
- **Files:** `mod.rs`, `planner.rs`, `tactics.rs` (`CARBON_MED_R8_FINAL`).
- **Core Identity:** Sub-200s Double-Derrick Factory macro (`195.7s` avg on 16g unseen `fast`), Vanguard-clustered line-abreast `FormationMove` Tank concaves (`0.65x` front glacis + instant `LOF_BLOCKED` lateral unblocking), `UrbanRiver` 2-Tank alternate-bridge flanking, `HoldFire` Forest-stealth dual-flank spotters, map-wide rear-armor-safe `70 HP/s` Factory Dock Repair + Vanguard `28 HP/s` Field Combat Medic, and sightline-safe `SmokeCall` / interior-offset `Visible` `ArtilleryCall` (`0` APM drops).

## Round 8 Diagnosis & Breakthroughs (`6/8` evals used, `0` APM drops)
Traces on R7 losses (`10803` A/B, `10819`, `10847`, `114`) exposed 6 interacting midgame collapse bugs where `6–7` vs `2` Tank leads evaporated at `t=450–540s`:
1. **Reinforcement-Diluted Centroid Bug -> `vanguard_tank_centroid` (`<= 34t` of lead Tank):** Averaging all Tanks across the map yanked `(tcx, tcz)` 70t backward whenever reinforcements left home, pulling Spotters, 15 Infantry, `field_medic_id`, and `shared_focus_tank_id` out of the front battle.
2. **Shroud `siege_bldg` Single-Pixel Clumping & `LOF_BLOCKED` Stacking:** Shrouded buildings in `obs.enemy_buildings` triggered per-Tank `Move` orders to 1 pixel (`Mov=959, Form=33`), bypassing `FormationMove`, outrunning Spotters by 65t, and stacking Tanks single-file with `UNIT_FLAG_LOF_BLOCKED`. Removed Shroud per-Tank `Move` early-return, enforced batched `FormationMove` (`spacing: 4.8`), and added instant lateral `FormationMove` sidesteps whenever `tank.is_lof_blocked()`.
3. **Rear-Armor Wounded Retreat & `98t` Dock Cutoff:** `35.5t` `Move` pullbacks exposed `1.65x` rear armor inside `54t` enemy cannons and sat `< 55t` (blocking `RepairUnit`), while `98t` blocked Factory docking on `256/320` maps (`Dock=0..2`). Replaced with `0.65x`-facing `FormationMove` step-back to `56.8t` into a dedicated Vanguard `field_medic_id` (`28 HP/s`) + map-wide (`245t`) rear-safe `RepairAtBuilding` (`70 HP/s`).
4. **Zero-Freeze Continuous Factory Tempo & Post-T2 Infantry Cap (`6–9`):** Eliminated `want_arty_charge` freezing `b.queue_len == 0` at 4–7 Tanks and capped ground Infantry churn (`15 -> 6–9`), pouring scrap & Derrick income into continuous Tanks + 2nd Factory.
5. **False-Positive Pre-T2 Rush Trigger & `192x192` 3rd Engineer Waste:** Stopped triggering `12`-Inf rush walls against 7–8 macro home guards (`10819` Factory `235s -> 209s`).
6. **Sightline-Corridor Veto on `SmokeCall` & `UrbanRiver` Multi-Bridge Flanking:** Vetoed offensive smoke within `10.8t` of our primary sightline (preventing self-blinding in front of enemy Factories) and added 2-Tank alternate-bridge flanking when primary bridges are contested.

## Round 8 Scrimmage & Unseen Generalization Results (`ARENA_ROUND=8`, `0` APM drops)
- **vs `#1 neon_high` (`8.1%` in R7):**
  - **`fast` (`16g` unseen seeds):** **`9-6-1` (`61.0%` Score, `60.0%` decisive WR, `+77.5` Elo; `SnowyAlpine 75.0%`, `DesertIndustrial 68.9%`, `TemperateTown 50.0%`, `UrbanRiver 50.0%`; `195.7s vs 228.8s` Factory, `Dock=291 FldR=391 HF=583`)**!
  - **`mini` (`8g`):** **`4-3-1` (`55.5%`, `+38.6` Elo, `>= 50%` on all 4 biomes)**; **`check` (`4g`):** **`2-1-1` (`61.1%`, `+78.2` Elo)**.
- **vs `#2 sonnet_high` (`18.5%` in R7):** **`mini` (`8g`):** **`4-3-1` (`56.3%` Score, `+43.8` Elo, `>= 50%` all 4 biomes, `SnowyAlpine 75.1%`, `1,325 vs 1,350` scrap, `Dock=157 FldR=184`)**!
- **vs `#3 opus_med` (`53.2%` in R7):** **`mini` (`8g`):** **`3-0-5` (`63.1%` Score, `100.0%` decisive WR, `0` losses, `+93.1` Elo, `UrbanRiver 100.0%`)**!
- **vs `hof:r5_opus` (`1900.0` Anchor):** **`fast` (`16g` unseen seeds):** **`8-1-7` (`67.2%` Score, `88.9%` decisive WR, `+124.3` Elo, `68–71%` on 3/4 biomes)**!
- **vs `current` (`check`, `4g`):** **`4-0-0` (`100.0%`, `+798.3` Elo)**.

## Top Hypotheses for Round 9
1. **Late-Stalemate (`t >= 650s`, `>= 2` Factories) Dual-Prong + Visible `ArtilleryCall`:** Convert `opus_med` `TemperateTown`/`SnowyAlpine` timeouts into wipeouts by holding 1 queue slot on Factory #2 for `$1,000` `Visible` Artillery onto fortified civilian-bunker clusters.
2. **Dynamic 2nd Factory Forward Placement:** Place Factory #2 `18–24t` toward our natural Derrick sector to cut `RepairAtBuilding` round-trip travel time by 35% on `320x320` maps.
