# sonnet_high — Persistent Engineering Notes

## Module Map
- `mod.rs` — entrypoint and think order; `Competitor`, `from_genome`, `think_observation`
- `genes.rs` — 12 tunable constants (`genome.json` holds values); `Params`
- `intel.rs` — FoW memory, rush alarm; `update`, `detect_rush`, `enemy_anchor`, `strength`
- `orders.rs` — APM-aware command queue and order memory; `stale`, `flush`, `dist`
- `scout.rs` — frontier sweep and base observers; `run`, `observe`, `pick`
- `economy.rs` — building plan and savings; `wanted_building`, `reserve`, `base_pressure`
- `siting.rs` — build placement; `find_site`, `find_any_site`, `site_is_clear`
- `production.rs` — training budget; `production`, `muster`, `train_tanks`, `train_at_barracks`
- `engineers.rs` — Engineer jobs; `engineers`, `assign_job`, `drive_builder`, `derrick_targets`
- `army.rs` — reserve, strike, retreat; `run`, `decide`, `objective`
- `micro.rs` — per-unit combat; `control`, `tank`, `sidestep`, `nearest`, `step`
- `support.rs` — Tank dock repair and artillery; `docking`, `artillery`
- `thoughts.rs` — what the bot says about its strategy (reads state only, playbook 2c); `Mind::reflect`, `LINES`

## Round 12 (8/8 evals used; mini = 8 games, deterministic)
- Split `engineers`/`production` into helpers; 4 traces identical before and after.
- KEY FIX: Tanks in a clump hold fire (`is_lof_blocked`); a blocked Tank now sidesteps.
  1v1 mini vs hof:prev1 (R11 opus): 17.3% -> 41.3%. vs hof:prev2 (R10 sonnet): 87.5%.
- 2v2 mini vs hof:prev1: 25.8% before, 21.2% after (8 games, noise-level; still the weak side).
- Genes: `ally_weight` -> `sidestep`; `strike_min_tanks` 3..=14; `infantry_cap` 3..=40.

## Tried and rejected (R12, 1v1 mini, baseline 17.3%)
- Tank-only strikes (Infantry stays home): 19.1%, no real gain.
- Tank-only plus 5 more Tanks before striking: 21.6% (evolution can now tune strike_min_tanks).
- Marching Tanks with `FormationMove` abreast, on top of the sidestep: 18.9% vs 41.3%.

## Next Hypotheses
- Lost games: 8-Tank waves meet a bigger army mid-map and die one by one. After a failed strike,
  require more Tanks for the next.
- 2v2 trains more Infantry than the enemy (77 vs 56) and fewer Tanks (50 vs 56): cap the screen.
- Strikes see only the front enemy Tanks (vision 30, cannon 54); test a forward spotter.
- We never use smoke or garrisons.

## Older findings (R6-R11)
- Rush hedge (Infantry before Factory) beat mass-Infantry openers; cutting it lost (60% -> 36%).
- 2v2 joint strikes by MapPing helped (62.6% -> 71.9% vs carbon).
- Tank focus by distance lost. Removing rifleman kiting and striking later won (R10).
- Ungated artillery delayed the Factory badly. A 1v1 mirror vs an identical bot is exactly 50%.
