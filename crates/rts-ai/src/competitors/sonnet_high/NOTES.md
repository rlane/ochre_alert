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

## Round 14 (8/8 evals; `mini` 64 games)
- Diagnosis: `retreat_ratio` 0.7 retreats EARLY (enemy >= 0.7 x ours), not late. Armies died because
  we marched 14-16 Tanks into an equal force, and long guns killed them before "outgunned" fired.
- `strike_min_tanks` default 14 (evolved) -> 20, max 26: 2v2 vs hof:prev2 13.0% -> 32.7%. Main win.
- New gene `abort_loss` (0.3): break off once that share of the committed Tanks is dead. 32.7% ->
  33.4%; timeouts with our edge 17 -> 29. 1v1 vs hof:prev1 5.5% -> 10.1% (tested with 20 Tanks).
- Retreat now counts teammate units within 30 (15.1% -> 13.0%, noise; kept as it is more correct).
- `second_factory_bank` gene removed (dead), now a const.
- 2v2 vs hof:prev1: 27.5%, 30 of 64 timed out (24 with our edge, 0 with theirs).

## Next Hypotheses
- FINISH games: we survive and lead on the edge but time out. Push again when clearly ahead late.
- 1v1 vs opus is the big gap (10%): they keep 8 Infantry and charge our shelling Tanks; we lose 58
  units to 37. Try a larger screen with the strike, or defend and counter their charge.
- Rivals use field repair, HoldFire and FormationMove heavily; we use none of them.

## Older findings (R6-R11)
- Rush hedge (Infantry before Factory) beat mass-Infantry openers; cutting it lost (60% -> 36%).
- 2v2 joint strikes by MapPing helped (62.6% -> 71.9% vs carbon).
- Tank focus by distance lost. Removing rifleman kiting and striking later won (R10).
- Ungated artillery delayed the Factory badly. A 1v1 mirror vs an identical bot is exactly 50%.
