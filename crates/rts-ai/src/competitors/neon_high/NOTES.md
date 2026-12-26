## Module Map
- `mod.rs` — public `Competitor` entrypoint; `EvolvableBot`, `CompetitorBot::{hear, think_observation, take_thought}`
- `genes.rs` — 12-gene `Params` table (`genes!` macro) with Round 18 tuned defaults
- `genome.json` — shipped evolved genome file (defaults override changed genes; never hand-edit)
- `geom.rs` — deterministic geometry, river-safe `best_dry_staging_ground`, `best_tank_ground`, Forest/Crops/urban-garrison stealth cover, wing-first 3-sector unexplored sweep, exact footprint build-site search
- `state.rs` — `Memory`, `StrategyMode` (`Opening`/`CreepAmbush`/`PincerAssault`/`BaseDefense`/`Regroup`), enemy velocity/heading & stationary tracker, battle kill ledger, accurate 34-Tank enemy prior, 2v2 teammate rank & ping sync
- `macro_plan.rs` — `2I+2E+1I` (1v1) / `2I+1E+1I` (2v2) opening Barracks queue, idle-Factory-only upkeep reserve (`queue_len == 0`), balanced post-Factory Engineer/Infantry caps
- `engineers.rs` — multi-Derrick capture with immediate new-target redirect, 1720-cr Factory pre-staging, multi-Engineer Factory rush, safe area-collect scrap (`scrap_id: 0`) with 2v2 parity split, frontline field repair, raid Engineer escort
- `infantry.rs` — wing-first 3-sector unexplored opening sweep, fearless `HoldFire` stealth spotter network (Forest 3.2t / urban Civilian garrisons 3.2t / Crops 12t), flank/Derrick watchers, forward (+13t) fortified Bazooka & anti-scout screen
- `tanks.rs` — out-of-combat Factory docking repair, live 2v2 ally-flank support, stationary engaged duels, river-safe dry-bank staging with proactive pre-positioned standing Hammer flank wing (1v1) and bit-identical shared team anchor (2v2)
- `tank_combat.rs` — wide-concave `FormationMove`, strict Tank-first stationary `issue_focus_fire` (never wastes shells on fortified Infantry), synchronized 60t/64t Anvil+Hammer `PincerAssault`, surgical Derrick raid squad & per-derrick backoff
- `support.rs` — live-visible stationary-cluster `ArtilleryCall`, defensive `SmokeCall`, 2v2 `MapPing` (`Attack`/`Defend`)
- `thoughts.rs` — live hype-man sports commentator persona (read-only state reflection)

## Round 18 Upgrades (1v1 +36.5%, 2v2 +12.2%, Boss +20.3%)
Diagnosed and fixed six root causes from baseline traces against `hof:prev1` (`opus_med` R17), `hof:boss`, `exp:ambush`, and `exp:flanker`:

1. **Strict Tank-First Focus Fire (`tank_combat.rs`):** Fixed `issue_focus_fire` scoring that previously directed all Tanks onto wounded fortified Infantry (`0.095x` Tank dmg); now strictly prioritizes enemy Tanks (rear/side/low-HP), never pulls `lof_blocked` Tanks out of formation, and fires both Anvil & Hammer wings on the same tick.
2. **Midgame Macro Starvation Fix (`macro_plan.rs`, `genes.rs`):** Changed `tank_upkeep_reserve` from `queue_len < 2` (which permanently trapped us at 1 Engineer & 4 Infantry) to `queue_len == 0`, unlocking 3-4 Engineers (`+1,000 cr` scrap swing) and 9-10 Infantry (7/player in 2v2) while keeping Factory nonstop.
3. **Faster 3-Derrick & Factory Opening (`macro_plan.rs`, `geom.rs`, `engineers.rs`):** Queued `2I+2E+1I` so wing scouts launch 14s earlier with outward wing sweep, fixed `e.is_busy` blocking Engineer redirect onto newly revealed Derricks, and pre-staged Factory builder at `1720 cr` (1st Factory cut from `179.7s -> 170.2s` 1v1, `187.5s -> 181.0s` 2v2).
4. **Proactive Standing Flank Wing, Forward Bazookas & River-Safe Staging (`tanks.rs`, `geom.rs`, `infantry.rs`):** Pre-positioned a sticky 3-5 Tank standing Hammer wing (`34t` lateral, `+8t` forward) before the `t=450-600s` battle instead of driving sideways under fire; moved fortified combat Infantry `+13t` ahead of Tanks into 28t Bazooka range; added `best_dry_staging_ground` + bit-identical 2v2 team anchor (`±11t` unified concave, fixing 112t river split).
5. **Enemy Tank Prior, Late Push & Raid Backoff (`state.rs`, `tank_combat.rs`):** Raised `est_enemy_tanks` cap from `18.7 -> 30+` (eliminating fake-advantage suicides into 32-Tank `exp:ambush`/`hof:boss`), delayed `late_decisive` to `t=900s` with `>= 1.15x` ratio, added 200s per-Derrick raid backoff and map-scaled enemy-base exclusion.
6. **Code Structure Cleanup:** Split `tank_combat.rs` out of `tanks.rs` and decomposed `state.rs`, `engineers.rs`, `infantry.rs`, `tanks.rs`, `macro_plan.rs` into named helpers (all files `< 660` lines, 0 warnings, 0 APM drops).

## Round 18 Verification (`--max-mins 25`, `suite=check`, 32 games/matchup, 0 warnings)
- **1v1 vs `hof:prev1` / `bot:opus_med`:** `28.1%` -> **`64.6%`** (`20W-11L-1TO`, `+104.6` Elo; `urban_desert 80.0%`, `farmland 80.0%`, `alpine_village 39.0%`; Spotter fire `16,854` vs `9,178`, Tanks trained `34.1` vs `29.3`, Derricks `9107` vs `8176 cr`).
- **2v2 vs `hof:prev1` / `bot:opus_med`:** `31.7%` -> **`43.9%`** (`13W-17L-2TO`, `+91.2` Elo gain; `urban_desert 70.0%`, `farmland 46.4%`, `alpine_village 20.2%`; Factory `181.0s` vs `182.6s`, Tanks `43.2` vs `39.2`, Spotter fire `19,619` vs `14,448`).
- **1v1 vs `hof:boss` (+20% income, R17 champ):** `16.0%` (reported) -> **`36.3%`** (`10W-19L-3TO`, `urban_desert 54.5%`; Derricks `8365` vs `7746 cr`, Spotter fire `12,706` vs `10,626`; won `alpine_village` seed 101 trace outright!).

## Next Hypotheses (Round 19)
1. **Master `alpine_village` in 2v2 (`20.2%` vs `70.0%` urban_desert) & 1v1 (`39.0%` vs `80.0%`):** Detect bridge choke approaches and stage a dedicated 2v2 teammate flank across the secondary bridge or widen 2v2 Tank spacing (`±18t` on open banks) to cut 2v2 friendly fire (`FF=103.3`) and `58.8%` flank damage taken.
2. **Close 2v2 Scrap Gap (`1812` vs `2819 cr`):** Coordinate 2v2 salvage with `MapPing::Scrap` and train a 3rd Engineer per player whenever a big team fight spawns `>= 600 cr` of safe wrecks on our side.
3. **Active Smoke & Artillery Triggers (`Arty=0-1`, `Smk=0`):** Trigger defensive `SmokeCall` immediately when enemy Tanks `charge_guns` into an outnumbered wing and `credits >= 500`, and allow opportunistic `ArtilleryCall` on stationary enemy Factory/rally clumps when floating `>= 1000 cr` late game.
