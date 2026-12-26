# sonnet_high — Persistent Engineering Notes

## Module Map
- `mod.rs` — entrypoint and think order; picks the 1v1 or team tuning on the first observation
- `genes.rs` — 12 tuned genes (the cap) plus fixed constants; `Params::solo` is the 1v1 set
  (holding line `SOLO_FORWARD`; the `forward_hold` gene is now team-only)
- `intel.rs` — FoW memory, rush alarm; `update`, `enemy_anchor`
- `orders.rs` — APM-aware command queue and order memory; `stale`, `flush`, `dist`
- `scout.rs` — frontier sweep and base observers; `run`, `observe`, `pick`
- `economy.rs` — building plan and savings; `wanted_building`, `reserve`, `base_pressure`
- `siting.rs` — build placement; `find_site`, `find_any_site`, `site_is_clear`
- `production.rs` — training budget; `production`, `muster`, `train_tanks`, `train_at_barracks`
- `engineers.rs` — Engineer jobs; `engineers`, `assign_job`, `drive_builder`, `derrick_targets`
- `picket.rs` — `HoldFire` spotters ahead of the holding line; `pickets`, `post`, `cover_near`
- `army.rs` — reserve post (`rally`), strike, retreat; `run`, `decide`, `objective`
- `micro.rs` — per-unit combat, waiting Tanks form a line facing the enemy; `control`, `tank`, `sidestep`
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

## Round 20 (8/8 evals used; `mini`, 64 games, cumulative steps)
| Step | 1v1 vs `opus_med` | 2v2 vs prev1 (`neon_high`) | 1v1 vs `hof:boss` |
| :--- | :---: | :---: | :---: |
| R19 code | 34.3% (25 timeouts) | 44.4% | - |
| Waiting Infantry screen fortifies at its post | 37.0% | - | - |
| Attack at 22+ Tanks when theirs seen are <= 1/3 (team: 36+) | 47.5% (3 timeouts) | **51.6%** (with fortify) | - |
| `SOLO_SCREEN` 8 -> 6 | **51.2%** | not affected | 44.8% |
- The old attack rule needed 5 enemy Tanks in view at once, so a beaten enemy was never finished:
  36 Tanks idled until the time limit against an opponent with no army.
- 2v2 units lost 214 -> 174, Infantry trained 151 -> 120 (measured with both team changes together).
- The boss score has no baseline: a ninth eval (`SOLO_SCREEN` 8 vs boss) was refused.

## Round 21 (8/8 evals; `mini` vs `bot:neon_high`, 64 games, cumulative steps)
| Step | 1v1 | 2v2 |
| :--- | :---: | :---: |
| R20 code | 50.0% | not measured |
| Stay home until Tanks >= enemy Tanks in `intel.seen` (min 4) | 50.0% | - |
| Delete `heard_guns` (idle Tanks charged unseen cannons) | 52.7% | - |
| `forward_hold` 0.47 (evolved) -> 0.22 | 45.3% | - |
| `forward_hold` 0.32 | **52.7%** | 39.3% |
| Team line back to 0.47, 1v1 stays at 0.32 | not affected | 42.5% |
| `TEAM_SCREEN` 9 -> 6 (Infantry trained 125 -> 90, units lost 184 -> 152) | not affected | **46.8%** |
- Nothing run against `hof:boss` or the exploiters this round. The R20 changes (dig in, 22+ Tank
  attack, `SOLO_SCREEN` 6) were never undone and re-measured.

## Next (Round 22)
- Spotters lose us the long fights (seed 101: theirs 411 hits, ours 164). Their Tanks are almost
  never in our view, so the gather rule's count stays at 4: count losses or cannons heard instead.
- Tanks still go out in groups of 4 while the enemy builds up to 30 on `alpine_village`.
- Scrap: `neon_high` collects about twice what we do in 1v1.

## Older findings (R6-R16)
- Flank sweepers replaced without limit cost ~50 Infantry a game; now 3 losses with growing delay.
- `detect_rush` once fired on a normal screen and delayed the Factory 80 s.
- Attacking on a fixed Tank count feeds their dug-in defence; removing sidestep hurt (6.9%).
- `retreat_ratio` below 1 retreats EARLY; `abort_loss` helped 2v2.
- Rush hedge (Infantry before Factory) beat mass-Infantry openers. Ungated artillery delayed the
  Factory badly. 2v2 joint strikes by MapPing helped. Tank focus by distance lost.
