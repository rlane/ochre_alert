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
- `micro.rs` — per-unit combat (rifles dig in against Helis), waiting Tanks form a line facing the enemy; `control`, `tank`, `sidestep`
- `support.rs` — Tank dock repair (reverses out of enemy reach first) and artillery; `docking`, `artillery`
- `thoughts.rs` — what the bot says about its strategy (reads state only); `Mind::reflect`, `LINES`

## History (R17-R21, `mini` 64 games)
- R17: waiting Tanks in a `FormationMove` line facing the enemy was the big win (1v1 16% -> 42%);
  picket line. Attacking their base on a Tank count is the losing move; timeouts are mostly won.
- R19: `TEAM_SCREEN` 9 and one shared team line (`TEAM_PULL` 0.5) helped; 12 starved the Tanks.
- R20: waiting Infantry digs in; `SOLO_SCREEN` 8 -> 6 helped.
- R21: team `forward_hold` 0.47, 1v1 0.32; `TEAM_SCREEN` 6 helped; idle Tanks charging unseen
  cannons hurt.

## Round 22 (balance change; `screen`)
Shipped: attack only after 14 watched Tank kills (1v1 and team; hidden Tanks made "few left"
wrong), `genome_epoch` 1, engage range capped at 48. Rejected: 11-tile reverse when leaving a gun
fight, 2 team Engineers, team `forward_hold` 0.28/0.38, `TEAM_SCREEN` 9, `strike_infantry` 10.

## Round 23 (2v2; paired `ab`, `screen` = 16 games per cell, four opponents = 64)
Trace (seed 101 vs boss): no attacks at all; the reserve holds midfield and bleeds from 10 Tanks
to 4 under spotter fire (boss 36k spotter damage, ours 14k). 65% of hits land on flank or rear.
| Tried | Result vs baseline |
| :--- | :--- |
| **Shipped:** both bots' Tanks count for going forward (floor `2 * HOLD_TANKS`) | +3.2 ±3.5; second suite +1.6 ±3.2 |
| Same with floor 12 | -2.2 ±4.3 |
| Fall back near both bases when losing Tanks or out-numbered (share 0.3) | -6.6 ±2.9 (0.18 also worse) |
| 2 Engineers per bot, always / only before the Factory | -5.3 ±5.4 / -5.1 ±5.3 |
| Team `engage_range` 48 | -1.5 ±4.2 |

The fall-back drives Tanks home with their backs turned and gives up forward territory.

## Rounds 24-25 (paired `ab`; shipped)
- Screen grows per enemy Helicopter met; team post moves in 10-tile steps so Tanks reverse.
- Due for repair with an enemy Tank within 34: reverse instead of docking; Engineers auto-repair;
  Tanks below 55% back behind healthier ones (2v2 13% -> 31%, 1v1 +8).
- Rejected: fall-back on losses, early joint strike, `TEAM_SCREEN` 3/9, team `forward_hold`
  0.38/0.52, pull-back below 70%, 2 team Engineers, ignoring lone enemy Engineers.

## Round 26 (paired `ab --suite screen`, against `f28bd84`)
Trace vs `hof:prev2`: ahead 15 Tanks to 6 at t=480, then gunships killed them all by t=800.
| Shipped (both depend on having met a Helicopter) | Result |
| :--- | :--- |
| Screen +8 Infantry per Heli, max +32 (was 3 / 12); dig in against Helis at 34t | 1v1 prev2 23% -> 45% |
| Rifles march with 1v1 strikes, all but a home guard of 6 | prev2 +3 (noise) |

Together 1v1: prev2 23 -> 46, flanker 33 -> 41, ambush 36 -> 49. 2v2: prev2 30 -> 46, flanker -4,
ambush +1. `neon_high` games are identical (no Helipad seen), so prev1 / boss are unaffected.
Rejected (1v1 vs prev2): attack on 12+ Tanks at 2:1 without watched kills (-6); Infantry before
Tanks (-7); attack when supply-capped with a bank (-6); late press on 22 Tanks + 20 rifles (-3);
large army holds at 0.46 (0).

## Round 27 (2v2; paired `ab` vs hof:prev1 + prev2, 32 games, baseline 44.8%)
Shipped only a safety net: under a rush, at most `FACTORY_SCREEN` (8) own Infantry, then save for
the Factory. The rush alarm never fired in 64 test games, so its effect is unmeasured (0.0).
| Rejected | Delta |
| :--- | :--- |
| Engineer death memory (no Derrick run / salvage past 1-2 fresh deaths) | -7.6 / -4.8 ±5 |
| Same plus always 3 Engineers per bot | -9.2 ±7 |
| Early raid on enemy Engineers, 1 Infantry per bot | -7.1 ±6 |
| One sweeper per bot, observers from one bot only | -15.6 ±7 |
| No team pickets | -15.3 ±9 |
| Tanks always before the screen | -9.8 ±5 |
| `TEAM_SCREEN` 4 / 9 | -11 / -10 |
| Second Factory at 1200 cr with 2 Tanks | +0.2 (almost never differs) |

## Next (Round 28)
- Engineers still walk one by one into unseen guns (seed 111 of `screen` vs prev1: ~40 deaths on
  one path). The death memory halved that but lost games: perhaps it gives up Derricks too readily.
- 2v2 Tanks block each other far more than the champion's (LOF 21% vs 11%): try line spacing.
- 1v1 vs prev1 is 13% on `screen`: trace a loss.

## Older findings (R6-R16)
- Flank sweepers replaced without limit cost ~50 Infantry a game; now 3 losses with growing delay.
- `detect_rush` once fired on a normal screen and delayed the Factory 80 s.
- Attacking on a fixed Tank count feeds their dug-in defence; removing sidestep hurt (6.9%).
- `retreat_ratio` below 1 retreats EARLY; `abort_loss` helped 2v2.
- Rush hedge (Infantry before Factory) beat mass-Infantry openers. Ungated artillery delayed the
  Factory badly. 2v2 joint strikes by MapPing helped. Tank focus by distance lost.
