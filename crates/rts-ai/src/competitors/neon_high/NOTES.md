## Module Map
- `mod.rs` — public `Competitor` entrypoint; `EvolvableBot`, `CompetitorBot::{hear, think_observation, take_thought}`
- `genes.rs` — 12-gene `Params` table (`genes!` macro) for offline evolution
- `genome.json` — shipped evolved genome file (defaults active; never hand-edit)
- `geom.rs` — deterministic geometry, high-ground + water-choke `best_tank_ground`, Forest/Crops/urban-garrison stealth cover, 3-sector unexplored sweep, exact footprint build-site search
- `state.rs` — `Memory`, `StrategyMode` (`Opening`/`CreepAmbush`/`PincerAssault`/`BaseDefense`/`Regroup`), enemy velocity/heading & stationary tracker, battle kill ledger, surgical Derrick raid mission, 2v2 teammate rank & ping sync
- `macro_plan.rs` — exact opening Barracks queue (`3E/3I` 1v1, `2E/3I` 2v2), Tank-priority Factory upkeep, lean post-Factory Engineer/Infantry caps, brief Artillery save latch
- `engineers.rs` — multi-Derrick capture with primary-only sticky locks, 1900-cr Factory pre-staging, multi-Engineer Factory rush, safe area-collect scrap (`scrap_id: 0`), frontline field repair, raid Engineer escort
- `infantry.rs` — 3-sector unexplored opening sweep, fearless `HoldFire` stealth spotter network (Forest 3.2t / urban Civilian garrisons 3.2t / Crops 12t), flank/Derrick watchers, fortified bazooka/anti-scout screen
- `tanks.rs` — wide-concave `FormationMove` facing threat, staged holding line + methodical creep, sticky standing flank wing + synchronized Anvil/Hammer PincerAssault, 2v2 unified concave & ally-flank support, stationary facing-aware focus fire, out-of-combat Factory docking repair
- `support.rs` — live-visible stationary-cluster `ArtilleryCall`, defensive `SmokeCall`, 2v2 `MapPing` (`Attack`/`Defend`)
- `thoughts.rs` — live hype-man sports commentator persona (read-only state reflection)

## Complete Ground-Up Rewrite (Branch `neon_high_rewrite` from `6f6c1fe`)
Replaced the legacy `neon_high` implementation with a clean 10-module combined-arms & asymmetric-tactics architecture strictly obeying FoW, 80 APM / 6-per-sec burst, determinism (`BTreeMap`/`BTreeSet` only), and code-structure limits (every file `< 750` lines, 0 warnings):

1. **Unexplored-Grid 3-Sector Opening & Multi-Derrick Macro (`geom.rs`, `macro_plan.rs`, `engineers.rs`):**
   - Replaced fixed scout waypoints with an `FowState::Unexplored` 3-sector sweep across our half of the map + primary-only sticky Derrick locks so Engineers #2/#3 peel off immediately onto Derricks #2/#3.
   - Added exact admitted opening queue counters (`3E/3I` 1v1, `2E/3I` 2v2), live Engineer replacement against early rushes (eliminating the `sonnet_high` Factory stall), and lean post-Factory Engineer caps (halving 2v2 Engineer losses from 52 -> 29).
2. **Fearless Stealth Spotters & Urban Garrisons (`infantry.rs`, `geom.rs`):**
   - Maintained dedicated `HoldFire` stealth spotters (`spotter_lead = 26t`) in Forest/Crops and healthy unoccupied Civilian Buildings on forest-free urban maps, plus flank/Derrick watchers and damage-aware `HoldFire` throttling.
   - Out-damaged `opus_med` and `carbon_med` on spotter-assisted long-range fire (`>10k` dmg in 1v1, `>17k` dmg in 2v2).
3. **Wide-Concave Armor Facing, Sticky Flanking & 2v2 Coordination (`tanks.rs`, `state.rs`, `support.rs`):**
   - Locked settled/shooting wide-concave `FormationMove` lines to prevent combat shuffling and rear-armor kiting; kept Factory docking out-of-combat (`>50t` or `<32%` HP).
   - Added sticky standing flank wings (`flank_share = 0.40`, `flank_angle = 0.52`), synchronized Anvil+Hammer `PincerAssault`, surgical 2-3 Tank + 1 Engineer Derrick steals (`raid_min_tanks = 7`), unified 2v2 shared-anchor staging + automatic ally-flank support, area-collect scrap (`scrap_id: 0`), and `ArtilleryCall`/`SmokeCall` support.

## Verification (`--max-mins 25`, 0 APM drops, 0 warnings, all `rts-ai` tests passing)
Compared against Round 17 official baseline (`10.4%` 1v1 / `23.0%` 2v2):
- **1v1 vs `bot:carbon_med` (`check`, 32g):** **`78.1%`** (`25W-7L`, `+221.1` Elo; `64.5%` on 64g `mini` in v11), up from `12.5%` in R17.
- **1v1 vs `bot:sonnet_high` (`check`, 32g):** **`49.7%`** (`14W-10L-8TO`, `58.3%` decisive WR, `64.9%` farmland), up from `37.3%` in R17.
- **1v1 vs `bot:opus_med`:** **`28.1%`** (`check`, 32g; `36.9%` on 64g `mini` in v11, `45.6%` in v5), up from `0.0%` in R17.
- **1v1 vs `hof:boss` (+20% income, `check`, 32g):** **`16.0%`** (`26.3%` farmland, `20.8%` alpine), up from `0.0%` in R17.
- **2v2 vs `bot:carbon_med` (`check`, 32g):** **`49.1%`** (`13W-14L-5TO`, Timeout Edge `4-1`, `70.2%` urban_desert), up from `32.5%` in R17.
- **2v2 vs `bot:opus_med` (`check`, 32g):** **`31.7%`** (`9W-21L-2TO`, `45.6%` urban_desert, `35.7%` farmland, `40.9 vs 39.2` Tanks trained, `17.2k vs 16.5k` spotter dmg), up from `19.4%` in R17.

## Next Hypotheses
1. **Cut 1st Factory time from `179s -> 160s`:** Pre-stage Engineer #1 right after Barracks finishes toward the nearest Derrick while Scouts 1-2 fan edges so all 3 Derricks finish by `t=110s` (currently ~10s behind `opus_med`).
2. **Lower Tank Flank/Rear Damage Taken (`56% -> <42%`) on `alpine_village`:** Route Tank groups explicitly around center river loops using bridge-entry waypoints rather than direct `lerp` cross-river staging.
3. **Close Mid-Game Scrap Gap in 2v2 (`2106 vs 3412 cr`):** Coordinate 2v2 salvage Engineers with `MapPing::Scrap` so teammates split wreck fields cleanly without overlapping or walking into crossfire.
