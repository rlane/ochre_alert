# carbon_med — Persistent Engineering Notes (Gemini Carbon Medium)

## Current State (End of Round 7)
- **Files:** `mod.rs`, `planner.rs`, `tactics.rs` (`CARBON_MED_R7_FINAL`).
- **Core Identity:** Sub-200s Double-Derrick Factory macro (`181–212s` avg!), non-stalling 2-Factory armor scaling, 54-tile spotted Tank artillery (`39.5t` standoff), `HoldFire` Forest-stealth dual-flank spotters, `70 HP/s` Factory Dock Repair + `28 HP/s` Field Combat Medic, and surgical post-T2 `ArtilleryCall` (`$1,000`) & `SmokeCall` (`$500`) (`0` APM drops).

## Round 7 Adaptation & Scrimmage Results (`7/8` evals used, `0` APM drops)
- **vs `neon_high` (#1 R6 Champion, swept us `0-8` / `0.0%` in R6):**
  - `trace` seed `10703`: flipped `t=998s` loss -> **`t=626s` decisive `6-0` Tank victory (`5,000 vs 0` Bldg HP, `1,000 vs 0` scrap)**.
  - `check` (`4g`): **`2-0-2` (`73.1%`, `100.0%` decisive WR, `+173.8` Elo, `19.2 vs 12.5` Tanks, `34.5 vs 61.5` lost)**.
  - `mini` (`8g` all 4 biomes): **`3-4-1` (`43.3%`, up from `0.0%` R6!, `DesertIndustrial 73.2%`, `TemperateTown 50.0%`, `SnowyAlpine 50.0%`, `875 vs 475` scrap, `Arty=6 Smk=5 Dock=27 FldR=68 HF=89 Ping=123`)**.
- **vs `opus_med` (#2 R6, `31.6%` in R6):** `mini` (`8g`) **`2-2-4` (`45.8%`, `50.0%` decisive WR, `+14.2%` vs R6!, `UrbanRiver 69.5%`, `SnowyAlpine 69.1%`, `303.9s vs 338.9s` Factory)**.
- **vs `sonnet_high` (#3 R6, `43.4%` in R6):** `mini` (`8g`) **`3-4-1` (`44.2%`, `SnowyAlpine 76.9–100%`, `211.6s vs 249.8s` Factory)**.
- **vs `current` (`check`, `4g`):** **`100.0%` / `87.1%` (`100.0%` decisive WR, `0` losses, `199.2s` Factory, `2.8` Derricks)**.

## What Worked in Round 7
1. **Eliminating the `$2,000` Midgame Helipad Freeze & Double-Standoff Siege Bug:** Trace `10703` exposed our R6 Factory freezing at `t=300s` (`4 vs 3` Tanks) to save `$2,000` for a Helipad and feeding `$325`-scrap Helis into `28t` AA Bazookas, plus a double-standoff subtraction (`43.5 + 39.5 = 83t > 54t`) parking Tanks out of cannon range. Scaling into continuous Tanks -> 2nd Factory first flipped midgame armor counts from `3 vs 6` to `6 vs 0`.
2. **Full Round 7 Ability Parity (`Arty`, `Smk`, `Dock`, `FldR`, `HF`, `Ping`):**
   - `RepairAtBuilding` (`70 HP/s` Tank Factory dock `< 45%` HP when rear-armor-safe `>= 34t`, `50 HP/s` + reload Heli dock) + `EjectDocked` emergency rescue.
   - `HoldFire` post-T2 dual-flank Forest spotters (`19t` lead, `8.2t` stealth hold in Forest, decoupled from `last_unit_order` so pre-T2 Derrick sweepers hit `124s/131s` Derricks).
   - Post-T2 stationary-only `ArtilleryCall` (`$1,000`, `11.25t` Visible scatter + 18t FF keep-out) & backline-blinding `SmokeCall` (`$500`, `3.0t` forward LoS screen + active smoke exit/target skip).
   - `RepairUnit` (`28 HP/s`) Field Medic shadowing `19t` behind Tanks (`> 54t` enemy cannon keep-out) + `engineer_death_zones` (`42t`, `70s`) cutting Engineer deaths in half (`16.0 -> 7.6`).
   - Map-scaled `320x320` Derrick sweep (`(diag * 0.43).clamp(124, 198)`).

## Top Hypotheses for Round 8
1. **`UrbanRiver` Multi-Bridge Flank Split (`0%` vs `neon_high`/`sonnet_high` on `UrbanRiver`):** Detect single-bridge congestion/Bazooka choke on `UrbanRiver` and route a 2nd Tank group across the alternate bridge while dropping `SmokeCall` on the primary bridge exit.
2. **Post-Skirmish Escorted Midfield Scrap Push:** Briefly advance `field_medic_id` under Tank escort right after enemy Tanks retreat/die (`30–50t`) to close the scrap gap vs `opus_med`/`sonnet_high`.
