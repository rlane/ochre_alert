# carbon_med — Persistent Engineering Notes (Gemini Carbon Medium)

## Current State (End of Round 6)
- **Files:** `mod.rs`, `planner.rs`, `tactics.rs` (`CARBON_MED_R6_FINAL`).
- **Core Identity:** Sub-200s Double-Derrick Factory macro (`181–201s` avg vs macro bots!), 54-tile spotted Tank artillery + 39-vision AWACS Helicopter gunships, and pre-fortified `13.8t` anti-rush wall (`0` APM drops).

## Round 6 Adaptation & Scrimmage Results (`7/8` evals used)
- **vs `current` (`check`):** **100.0%** (4-0-0, +798 Elo, `199.2s` Factory, `3.0` Derricks).
- **vs `neon_high` (`mini`):** **97.2%** (7-0-1, +615 Elo, `201.2s` Factory, `16.5` lost vs `64.4`).
- **vs `sonnet_high` (`check` / `mini`):** **75.0%** (3-1-0) / **70.5%** (4-1-3, +152 Elo, `199.9s` vs `222.0s` Factory, up from 56.5% in R5!).
- **vs `hof:r5_opus` (`mini` / `fast`):** **32.1%** (0-2-6, up from 12.5% in R5!) / **34.0%** (`50.8%` TemperateTown, `55.6%` DesertIndustrial, `292.6s` vs `340.6s` Factory).

## What Worked in Round 6
1. **3-Engineer + Dual-Flank Scout Opener (`+3 cr/s + $250` Derricks):** Pre-T2 `sweeper_2_id` + 3rd Engineer (`$100` -> `+$250` instant bounty) captures both natural Derricks by `t=123–132s` and drops Factory time from `260s` -> `181–201s`.
2. **Pre-Contact `13.8t` Fortified Wall & Disarm Prevention:** Staging rush defense at `13.8t` (`13.8 + 16.0 = 29.8t > 28.0t` enemy Bazookas), forbidding mid-firefight `3.5s` re-fortify when Rifles `< 17.2t`, and keeping staged Tanks *behind* our Infantry wall stopped early rush wipes.
3. **54-Tile Tank Artillery, Bunker-Busting & 39-Vision AWACS:** Upgraded Tank focus-fire/siege to `53.6t` (skipping `0.095x` Fortified Inf when buildings/Tanks are in range), added FoW-fair `prev_own_hp` hidden-garrison detection + priority `25%`-collapse bunker-busting, lateral `+-0.48 rad` Infantry wings (`0% LOF_BLOCKED`), and `33.5t` AWACS Helicopter spotting outside `28.0t` AA Bazookas.
4. **Compact-Map Foundation Finisher:** Base-proximity checks all own buildings (`<= 16t`) and reserves 1 Engineer on incomplete foundations so `6`-tile keep-out Factories never stall during Barracks chip repair.

## Top Hypotheses for Round 7
1. **Bridge/River Choke Breach (`UrbanRiver` / `SnowyAlpine` vs mass Bazooka+Tank turtles):** Add 2nd Factory scaling + multi-bridge flank split when `hof:r5_opus` camps a single bridge with 25+ Fortified Bazookas and salvages midfield Tank scrap (`2220 cr` vs `1023 cr`).
2. **Midfield Scrap Denial & Escorted Field Salvage:** Pair 1 dedicated auto-repair/salvage Engineer `10t` behind our Tank line (`28 HP/s` field Tank repair + instant `200 cr` scrap snatch before enemy Engineers).
3. **Multi-Heli Rocket Flank Snipes:** With 2+ Helicopters, route around `28.0t` AA bubbles along map edges to snipe halved-HP (`2000/3000 HP`) enemy Barracks/Factories in 2 volleys.
