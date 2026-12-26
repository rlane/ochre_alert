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
- `picket.rs` — `HoldFire` spotters ahead of the holding line; `pickets`, `post`, `cover_near`
- `army.rs` — reserve post (`rally`), strike, retreat; `run`, `decide`, `objective`
- `micro.rs` — per-unit combat, waiting Tanks form a line facing the enemy; `control`, `tank`, `heard_guns`, `sidestep`
- `support.rs` — Tank dock repair and artillery; `docking`, `artillery`
- `thoughts.rs` — what the bot says about its strategy (reads state only); `Mind::reflect`, `LINES`

## Round 17 (8/8 evals; `mini`, 64 games, cumulative steps)
| Step | 1v1 vs prev1 | Tank side+rear dmg |
| :--- | :---: | :---: |
| R16 code | 12.4% | 65% |
| Factory fixes + picket line | 14.5% | 65% |
| 1v1: attack only a spent wave | 15.2% | 65% |
| No turn-around in `rally` | 16.2% | 66% |
| (rejected) extra salvage Engineers, wider salvage | 10.5% | - |
| Waiting Tanks in `FormationMove` line facing the enemy | **42.1%** | **54%** |
- The line is the big one: front armor forward and no bunching. Units lost 70 -> 77, theirs 54 -> 86.
- Final: 1v1 vs `hof:boss` 26.0%; 2v2 vs prev1 (= opus_med) **50.2%** (R16 official 11.9%), with the
  forward hold and pickets now on in team games too (not measured apart from the line).
- Factory: first Factory gets a second builder (195 s -> 180 s on seed 101, average 190 -> 185 s).
  Derricks appear in `obs` only once seen, so late captures are a scouting problem; sweeper #2
  now needs only 2 Infantry.
- `solo_strike_tanks` became `press_tanks` (the only 1v1 attack; timeouts are mostly won).

## Round 18 (no behavior change shipped; 1v1 `mini`, 64 games each)
Baseline (R17 code): vs `hof:prev1` ~44% (mean of the three map scores), vs `hof:boss` 41.0%.
| Tried vs `hof:boss` (all rejected, none tested in 2v2) | Score |
| :--- | :---: |
| Attack at 18+ Tanks and 1.4x their Tanks seen in 120 s, or supply 85% with 1000 cr | 12.4% |
| Fall back from 1.15x sighted strength within 75 (not closer than 34): no game changed | 41.0% |
| `HOLD_TANKS` 4 -> 10 (same 6 wins, 35 timeouts) | 40.5% |
- Attacking their base is the losing move (end army 1049 vs 8905 cr). Do not retry a count rule.
- `SOLO_SCREEN` 8 -> 12 was never measured (budget gone); reverted.
- `wrapper check --help` COSTS AN EVAL, and so does a build that fails: run `test` first.

## Round 19 (8/8 evals; 2v2 `mini`, 64 games, cumulative steps; all team-only, 1v1 code path unchanged)
| Step | vs `neon_high` | vs `exp:ambush` |
| :--- | :---: | :---: |
| R18 code | 33.5% | - |
| `TEAM_SCREEN` 9 Infantry per bot, filled before Tanks (was 9 shared by both) | **42.7%** | - |
| `TEAM_PULL` 0.5: both bots hold one shared midfield line | **46.7%** | 23.2% |
| (rejected) `TEAM_SCREEN` 12: starves the Tanks | 29.6% | - |
| (rejected) team press at 26 combined Tanks: attacks into artillery | - | 18.3% |
| Final: team press at 36 combined Tanks (10+ own, seen enemy armor under half) | 47.7% | 22.6% |
- Before this, team games almost never attacked: each bot needed 20 own Tanks and tops out near 18.
- Factory timing untouched (197 s here, against `neon_high`'s 218 s on the same maps).

## Next (Round 20)
- `exp:ambush` 2v2 is still the hole: 63-65% of Tank damage taken is side/rear (theirs 49%), and we
  train ~19 Engineers to their ~32. Look at how the reserve turns to meet intruders (`control` with
  `defending`, `regroup_until` moves) and at keeping rear armor away from them.
- Artillery or smoke as the sink at supply cap; long-range eyes before any fall-back rule.
- 1v1 ideas not yet measured: `SOLO_SCREEN` 12; scrap collection (boss gets 1800 cr to our 1000).

## Older findings (R6-R16)
- Flank sweepers replaced without limit cost ~50 Infantry a game; now 3 losses with growing delay.
- `detect_rush` once fired on a normal screen and delayed the Factory 80 s.
- Attacking on a fixed Tank count feeds their dug-in defence; removing sidestep hurt (6.9%).
- `retreat_ratio` below 1 retreats EARLY; `abort_loss` helped 2v2.
- Rush hedge (Infantry before Factory) beat mass-Infantry openers. Ungated artillery delayed the
  Factory badly. 2v2 joint strikes by MapPing helped. Tank focus by distance lost.
