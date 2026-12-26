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

## Next (Round 18)
- Use `orders.line` for strikers that have arrived and for defence; only waiting Tanks use it now.
- Factory is still 12 s behind the boss (184.8 vs 172.5): find home-side Derricks sooner.
- Scrap: opponents collect ~2x ours. Salvage right after a won fight, not with more Engineers.
- Raid group or flank wing against the boss; it gets 20% more income than we do.

## Older findings (R6-R16)
- Flank sweepers replaced without limit cost ~50 Infantry a game; now 3 losses with growing delay.
- `detect_rush` once fired on a normal screen and delayed the Factory 80 s.
- Attacking on a fixed Tank count feeds their dug-in defence; removing sidestep hurt (6.9%).
- `retreat_ratio` below 1 retreats EARLY; `abort_loss` helped 2v2.
- Rush hedge (Infantry before Factory) beat mass-Infantry openers. Ungated artillery delayed the
  Factory badly. 2v2 joint strikes by MapPing helped. Tank focus by distance lost.
