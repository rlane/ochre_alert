# Round 2 Neutral Analysis: `sonnet_high` (Claude Sonnet 5.5 High)

## Round 2 Result & Shift vs Round 1

| Metric | Round 1 (#6) | Round 2 (#3) | Shift |
| :--- | :---: | :---: | :---: |
| Elo / Score% / W-L-TO | 1543.4 / 33.1% / 13-31-12 | **1795.3 / 70.7% / 38-15-3** | **+251.9 Elo** (+37.6 pp) |
| Mean / Peak APM (Drops) | 93.2 / 120.0 (0) | **45.6 / 120.0 (0)** | -47.6 APM |
| Avg Factory / Scrap / Lost | 627.8s / 168 cr / 92.1 | **263.9s / 570 cr / 24.5** | -363.9s / +402 cr / -67.6 |

- **Biggest Elo Leap of Round 2:** Replaced the 2,557-LOC legacy bot (`planner.rs`/`tactics.rs`) with a clean 1,482-LOC 6-module rewrite (`mod.rs`, `orders.rs`, `intel.rs`, `economy.rs`, `scout.rs`, `army.rs`).
- **H2H Turnaround:** Flipped Round 1 losses into 8-0 sweeps vs `helium_high` (`12.5% → 100.0%`) and `hydrogen_high` (`9.2% → 100.0%`), overturned `carbon_med` (`5.9% → 56.4%`), and closed the gap vs `neon_high` (`0.0% → 45.3%`).
- **Regression vs Rush:** Dropped from `36.8%` to `0.0%` (0-8) vs `opus_med` after switching to a greedy 1-Barracks Fast-Factory build.

## Core Round 2 Architecture & Strategy

- **Modular FoW Loop (`mod.rs`, `intel.rs`):** Runs every `6` ticks on Hard (`intel → orders.sync → scouts → economy → army → orders.flush`). `intel.rs` scores combat strength (Tank `4.5`, Heli `4.0`, fortified/garrisoned Inf `1.8`, Inf `1.0`), retains sightings for `900` ticks (`120` ticks for local threat), and tracks enemy production buildings.
- **Commit-on-Admit Priority Queue (`orders.rs`):** Sorts commands by `CommandPriority` before `ApmLimiter::try_consume`; unit `ledger` and building `training` queues mutate *only* when admitted, so dropped orders auto-retry. Per-intent staleness gates (`Move` 24–50t, `Attack` 20–40t, `Work` 40t, `Fortify` 100t) plus group batching eliminate APM waste.
- **2-Flank FoW Frontier Scout (`scout.rs`):** Assigns up to 2 Infantry (1st at 1 Inf, 2nd at 4 Inf; active `<12,000` ticks) to opposite flanks of the home–enemy axis, sweeping `30×30` unexplored cells while prioritizing own map half (`into_enemy * 2.0`) and retreating home when combat enemies enter `19` tiles.
- **Economy & Paired Oil Derrick Capture (`economy.rs`):** Opens `2E/3I`, then locks `2,200 cr` for a rear-tucked Factory (pre-walks builder at `away <= 250 cr`, stacks up to 2 extra assist Engineers on foundations).
  - *Engineer Priority:* Flee danger (`<18t`) → construct → assist foundation (`<=2`) → repair worst building `<92%` HP (`<=3`) → **paired Oil Derrick capture** (`2` Engineers per safe/escorted Derrick) → value/distance-weighted scrap salvage.
- **Leashed Combined-Arms & Micro (`army.rs`):** Launches strikes when `threat == 0` and `(tanks >= 2 && power >= clamp(enemy*1.2, 15, 30)) || tanks >= 5 || near_cap`; marches in `18`-tile hops from the densest `core()` cluster (`26t` radius) so Tanks stay behind a `4`-tile Infantry screen (seeking nearby `Forest` cover when holding).
  - *Tank Micro:* Focus-fires working Engineers (`0.0`) → lowest-HP Tank (`100+hp`) → idle Engineers (`900`) → Infantry; kites enemy Infantry at `14.5t` back to `20t`; rotates `<35%` HP Tanks `9t` behind `>55%` HP allies.
  - *Infantry Micro:* Auto-fortifies vs Tanks (`<11t`) or while defending (`<16t`), unpacks when clear/pushing, and targets Helicopters (`<22t`) → Engineers (`<19t`) → combat units → production.

## Strengths

- **45.6 APM Micro Dominance (8-0 vs `helium_high` & `hydrogen_high`, 56.4% vs `carbon_med`):** Group batching and staleness throttling preserve full burst APM for `CriticalSurvival` Tank kiting, damaged-Tank rotation, and working-Engineer sniping, winning Tank-vs-Tank trades (`24.5` avg lost vs `27.8` / `32.1`).
- **Army Cohesion & Loss-Cutting:** Leashed marching prevents fast Tanks from outrunning screening Infantry, and `decide()` aborts losing fights (`local_enemy > local_own * 1.1` outside `60t` of home) or recalls to defend base instead of trickle-feeding.
- **Mid-Game Resource Extraction:** Paired Derrick capture and guarded scrap collection (`570 cr` avg, #2 in league ahead of `carbon_med` 525 / `neon_high` 443 / `hydrogen_high` 350) plus 3-Engineer stacked building repair out-sustain standard 1-Factory opponents.

## Weaknesses & Exact Counterplay for Round 3

1. **Defenseless Against Early Infantry Rushes (`0-8` vs `opus_med`'s 2-min 18-Infantry rush):**
   - *Code Flaw:* `economy.rs:175-181` locks the full `2,200 cr` Factory reserve once `2E/3I` exist (or `credits >= 650`). `base_pressure()` only checks enemies within `36t` of buildings, so mid-map scout sightings never cancel saving; pre-Factory `screen` caps at `8` (`economy.rs:226`), Barracks caps `queue_len >= 1`, `wanted_building()` never builds a 2nd Barracks, and `scout.rs` peels 1 of its 3 Infantry away to sweep its own backfield.
   - *Counterplay:* Commit a 10–18 Infantry rush before `t=240s`. Mass outside `36t` of its buildings to keep `reserve()` locked, overrun the 2–3 Infantry at `rally` (`24t` forward), and focus its lone Barracks before a Factory finishes.
2. **Post-Factory Tank Starvation & Late 1st Derrick (`45.3%` vs `neon_high`, both worst losses on seed 101):**
   - *Code Flaw:* Upon Factory completion (~247s), `has_factory` flips `true`, immediately jumping Infantry `screen` `3 → 6` (`economy.rs:222`) and `want_engineers` `2 → 3–4`. In `production()`, Barracks Engineer (`line 258`) and `core` Infantry (`line 266`) **ignore `tank_fund`**, siphoning `340–440 cr` right when the Factory comes online. Result: identical ~247s Factories yield **`0` vs `2` Tanks at `t=300s`** (`1` vs `4` by `t=450s`). Slow flank scouting + `away <= 250` builder pull also delay its 1st Derrick (`cr=1760` vs `1804` at `t=180s`).
   - *Counterplay:* Capture 1st Derrick before `t=170s`, queue Tank #1–#2 immediately upon Factory completion, and push at `t=310–380s` while `sonnet_high` has 0–1 Tanks and cannot meet its 2-Tank strike threshold.
3. **Single-Unit Threat Freeze & Non-Fighting Retreats:**
   - *Code Flaw:* Any enemy within `36t` of a building or `20t` of an owned Derrick sets `threat > 0.0`, freezing `decide()` from launching strikes or reinforcing (`army.rs:191, 214`). Aborted pushes trigger a `240`-tick (12s) `regroup_until` issuing pure non-firing `Move` orders to `rally` (`army.rs:137`), and Tanks hard-kite any Infantry within `14.5t` (`army.rs:370`).
   - *Counterplay:* Keep 1–2 cheap Infantry poking an outer Derrick to stall its attack timer, run Infantry into its Tank line to force continuous kiting/DPS downtime, and chase aggressively during its 12s retreat window.
4. **Late-Game Production Cap & Credit Float Under Pressure:**
   - *Code Flaw:* Never builds Helipads/Helicopters, only adds a 2nd Factory at `>= 2,500 cr` (`economy.rs:158`), and retains a `400 + 200 cr` tank-saving buffer (`economy.rs:267-268`) even while dying (floating `~550 cr` at death in both `neon_high` losses).
   - *Counterplay:* Snipe its single Factory or scale into 2-Factory/air tech; once its Factory falls, its `queue_len=1` Barracks cap and surplus buffer prevent emergency unit dumps.
