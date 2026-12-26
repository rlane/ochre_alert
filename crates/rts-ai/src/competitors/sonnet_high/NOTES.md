# sonnet_high — Persistent Engineering Notes

## Module Map
- `mod.rs` — entrypoint and think order; picks the 1v1 or team tuning on the first observation
- `genes.rs` — 12 tuned genes (the cap) plus fixed constants; `Params::solo` is the 1v1 set
- `intel.rs` — FoW memory, heard cannons, rush alarm; `update`, `hear`, `enemy_anchor`
- `orders.rs` — APM-aware command queue and order memory; `stale`, `flush`, `dist`
- `scout.rs` — frontier sweep and base observers; `run`, `observe`, `pick`
- `economy.rs` — building plan and savings; `wanted_building`, `reserve`, `base_pressure`
- `siting.rs` — build placement; `find_site`, `find_any_site`, `site_is_clear`
- `production.rs` — training budget; `production`, `muster`, `train_tanks`, `train_at_barracks`
- `engineers.rs` — Engineer jobs; `engineers`, `assign_job`, `drive_builder`, `derrick_targets`
- `army.rs` — reserve post (`rally`), strike, retreat; `run`, `decide`, `objective`
- `micro.rs` — per-unit combat; `control`, `tank`, `heard_guns`, `sidestep`
- `support.rs` — Tank dock repair and artillery; `docking`, `artillery`
- `thoughts.rs` — what the bot says about its strategy (reads state only); `Mind::reflect`, `LINES`

## Round 16 (8/8 evals; `--suite check`, 32 games; prev1 == opus_med)
- Cause of the 4-8 Tanks: flank sweepers were replaced the moment they died, about one Infantry
  every 6 s for ten minutes (~50 per game). Now `SWEEPER_LOSSES` = 3 with a growing delay.
- Also: `detect_rush` fired on a normal 8-Infantry screen (Factory 80 s late); the 7-Infantry
  clause now needs 4 advancing. Sweepers visit map corners (Derrick behind our base was missed).
- One traced seed: Tanks at t=720 went 6 -> 19, Derricks 1 -> 2 (still lost the battle).
- 2v2 vs prev1: 14.4% -> 29.7% (old code vs all of the above, same suite). 0 wins -> 1.
- 1v1: 25.1% after the fixes (no old-code baseline run); with the `spent_wave` attack 27.5%.
- 1v1 rejected: screen 5 = 16.5%, screen 12 = 19.2%, forward_hold 0.3 = 13.7%, 0.55 = 28.8%
  (noise; left to evolution).

## Next (Round 17)
- The big battle: their 20 Tanks + 6 Infantry beat our 19 + 8, 33 units lost to 21. Flank/rear
  share is 62-68% vs their 46-50%. Try no turn-around in `rally` when `facing` rises.
- Infantry trained is still 40 vs their 25: find where the screen dies.
- Exploiters were not traced this round.

## Round 15 (8/8 evals; 1v1 `check`, 32 games; prev1 and opus_med are one matchup)
Team games play exactly the Round 14 code (verified: identical 2v2 trace). All changes are 1v1.
1v1 mean score, cumulative, one change per step unless noted:
- Baseline (strike at 20 Tanks): 9.8%. The trigger DOES fire in some games (20 Tanks at t=595s on
  Farmland), then loses 20-vs-20 at their base; the brief's "never above 14" is not every game.
- Reserve holds 0.42 of the way to their base: 8.8% (noise).
- Strike at 26 Tanks (effectively hold, don't attack): 12.4%.
- Screen 10: 13.5%. Removing sidestep + hurt-Tank fallback: 6.9% (reverted: both help).
- Engage range 52, retreat ratio 1.3, screen 8 (together): 14.6%.
- Idle Tanks drive at heard cannons when they outnumber them: 15.1%.
- The same settings in 2v2 scored 23.5% (R14 official vs opus: 31.7%, older timeout rule), so they
  are gated to 1v1. No 2v2 baseline was run under the new rule.

## Still broken (as of Round 15)
- 0 wins. In one traced defence we lost 19 Tanks for 3: opus sends 21 Infantry with 21 Tanks and
  our spotters die first, so their 54-range cannons shoot Tanks that only see 30.
- We lose about 65 units to their 39; the Infantry screen is re-trained over and over.

## Older findings (R6-R14)
- `retreat_ratio` below 1 retreats EARLY; `abort_loss` (break off on losses) helped 2v2.
- Rush hedge (Infantry before Factory) beat mass-Infantry openers; cutting it lost (60% -> 36%).
- 2v2 joint strikes by MapPing helped. Tank focus by distance lost.
- Ungated artillery delayed the Factory badly.
