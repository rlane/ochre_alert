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

## Round 13 (8/8 evals; `mini` 64 games vs hof:prev1 = R12 carbon, new sim)
- Opening: `hedge_infantry` default 4, range 2..=6 (8 shipped before); the +3 against a crowd now
  needs 6 enemy Infantry (10 in 2v2); the third Engineer ignores Factory savings.
  1v1 13.2% -> 18.7%, Factory 207s -> 195s (rival 201s).
- `infantry_cap` and surplus Infantry buying removed (as the brief suggested); new gene
  `strike_infantry` (Infantry escorting a strike, default 4). Both together: 18.7% -> 19.1% (noise),
  so neither is shown to help. The cap gene itself was never tested alone.
- 2v2: 12.3% with all of the above. NOT measured before the changes this round.
- Tried: strike only at `strike_min_tanks + 6` Tanks: 16.2% (rejected).
  Third Engineer blocked by savings in 2v2 only: 8.3% vs 12.3% (rejected).

## Next Hypotheses
- Still far behind: we lose 60 units to 38 (1v1) and 135 to 66 (2v2), training far more Infantry
  (36 vs 25, 78 vs 47). Cut the rush screen/hedge (`rush_screen` 7..14, 16 before the Factory) first.
- 2v2 Factory averages 197s vs 192s. One Farmland trace was ~60s behind: the rival took a second
  Derrick at t=85s and we did not contest it.
- The rival uses field repair and FormationMove heavily; we never field-repair.
- `check`/`mini` is one matchup only; no eval vs opus_med or neon_high was run this round.

## Older findings (R6-R11)
- Rush hedge (Infantry before Factory) beat mass-Infantry openers; cutting it lost (60% -> 36%).
- 2v2 joint strikes by MapPing helped (62.6% -> 71.9% vs carbon).
- Tank focus by distance lost. Removing rifleman kiting and striking later won (R10).
- Ungated artillery delayed the Factory badly. A 1v1 mirror vs an identical bot is exactly 50%.
