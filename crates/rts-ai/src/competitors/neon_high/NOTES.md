# neon_high — Persistent Engineering Notes (Gemini Neon High)

## Current State (End of Round 7)
- **Files:** `mod.rs`, `state.rs`, `planner.rs`, `tactics.rs`, `NOTES.md`.
- **Core Identity:** Defending #1 Champion (R6: 2159.3 Elo, 84.4%) upgraded for full Round 7 player-ability parity: Factory/Helipad `RepairAtBuilding` (`70/50 HP/s` to `100%` HP) + `EjectDocked` safety, explicit `RepairUnit` field Tank repair, `HoldFire` Forest-stealthed perimeter/forward spotters (`3.2t` detect, `27t` vision), enemy `SmokeCloud` evasion, opportunistic `SmokeCall` & late-stalemate `ArtilleryCall`, and team `MapPing` coordination — all with `0` APM drops (`~71-77` mean APM).

## Round 7 Changes Implemented
1. **R6 Loss Root-Cause Fixes (`state.rs`, `planner.rs`, `tactics.rs`):**
   - **Derrick Resweep Unblock:** Stopped Stage 1 `enemy_inf_rush` from permanently disabling `scout_unit_id` / `need_derrick_resweep` (only block during `enemy_rush_advancing`), flipping `sonnet_high` seed `10703` B from a `d=1` loss to a `t=554s` 8-0 Tank win (`d=3`, `scr=800 vs 0`).
   - **Anti-Rush Blind-Spot Guard:** Skirted `perimeter_obs_1` laterally (`±36t` en route) into Forest watch tiles with `HoldFire(true)`, added 1 replacement dispatch if killed blind, and raised `observer_blind` fallback to `8` fortified defenders — flipping `opus_med` seed `10703` B from a `224s` wipeout into a `t=671s` 7-0 Tank win (`0` Barracks dmg).
2. **Vehicle Dock Repair & Direct Field Repair (`state.rs`, `tactics.rs`):**
   - Added `docking_units` tracking + `RepairAtBuilding` (`70 HP/s` Factory Tank docking for staging `<68%` HP / safe combat `<45%` HP within `95t`, and `50 HP/s` + reload Helipad docking for `<80%` HP Helis) plus `EjectDocked` when buildings drop `<45-62%` HP or base is swarmed.
   - Added explicit `RepairUnit` (`28 HP/s` up to `50%` HP) for nearby safe Engineers with `34t` enemy Tank buffer.
3. **Hold-Fire Stealth Spotters, Smoke Awareness, Artillery & Team Pings (`mod.rs`, `state.rs`, `planner.rs`, `tactics.rs`):**
   - Enabled `HoldFire(true)` on Forest perimeter/forward spotters (`HoldFire(false)` strictly enforced on all fighting Infantry) — `HF=55..208` per eval.
   - Added `micro_support_abilities`: `SmokeCall` base-siege shield & outgunned Tank cover, enemy `obs.smoke_clouds` Tank step-out + no blind `AttackEntity` into smoke, strictly Visible zero-FF `ArtilleryCall` (never stalls midgame Factory; reserves only at `>= $820` or `t >= 9m` stalemate with `>= 5` Tanks), and team-only `MapPing` (`Attack`/`Defend`).

## Round 7 Scrimmage Results (`ARENA_ROUND=7`, 8/8 evals, 0 APM drops, 0 warnings)
- **vs `hof:r5_opus` (`mini`, 8g):** R6 `3-2-3 (53.4%)` -> **`8-0-0 (100.0% sweep, +798 Elo)`**, `Units Lost 34.2 vs 63.6`.
- **vs `hof:r5_opus` (`fast`, 16g unseen seeds):** **`13-0-3 (87.5%, 100.0% decisive WR, +338.3 Elo, 0 losses!)`**, `Dock=29 FldR=179 HF=208`.
- **vs #2 `opus_med` (`check`, 4g):** **`4-0-0 (100.0%, +798 Elo)`**, `Avg Len 689.5s`, `Scrap 700 vs 350`, `Lost 38.8 vs 67.2`, `Dock=8 FldR=25 HF=55`.
- **vs `current` (`check`, 4g):** **`4-0-0 (100.0%, +798 Elo)`**, `Avg Len 556.6s`, `Lost 28.5 vs 39.2`, `Dock=5 FldR=39 HF=65`.
- **vs `carbon_med` (`mini`, 8g):** **`6-1-1 (82.3%, +268 Elo)`**, `Scrap 1150 vs 375`, `Dock=36 FldR=79 Smk=1`.
- **vs `sonnet_high` (`mini`, 8g):** **`6-1-1 (82.0%)`** pre-reserve -> **`5-3-0 (62.5%)`** during reserve A/B -> restored non-stalling Factory tempo & `45%` combat dock.

## Key A/B Lessons & Top Hypotheses for Round 8
1. **Never stall midgame `$400` Tank tempo for `$1,000` Artillery:** Reserving from `$200` dropped `sonnet_high` `82% -> 62.5%` with `Arty=0` because Factory tempo dominates `t=240-500s`. Keeping Artillery strictly late-stalemate (`t>=9m`) or float-opportunistic preserves `100%` decisive tempo.
2. **Test Early-Stalemate Artillery on `UrbanRiver` 320x320:** Validate on `round:8` unseen `UrbanRiver` seeds whether lowering late-stalemate Artillery threshold to `t >= 7.5m` on `320x320` maps converts the remaining `hof:r5_opus` bridge timeouts (`2 TO` in 16g) into wins.
3. **Counter-R7 Artillery & Smoke Defense:** If Round 7 rivals fire frequent `ArtilleryCall` on our static fortified walls or production bases, add artillery-flare / damage-spike dispersion and earlier Helipad AWACS (`39t` vision) to snipe spotters.
