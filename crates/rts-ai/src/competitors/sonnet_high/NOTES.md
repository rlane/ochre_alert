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

## History (R17-R21, `mini` 64 games)
- R17: waiting Tanks in a `FormationMove` line facing the enemy was the big win (1v1 16% -> 42%);
  picket line. Attacking their base on a Tank count is the losing move; timeouts are mostly won.
- R19: `TEAM_SCREEN` 9 and one shared team line (`TEAM_PULL` 0.5) helped; 12 starved the Tanks.
- R20: waiting Infantry digs in; `SOLO_SCREEN` 8 -> 6 helped.
- R21: team `forward_hold` 0.47, 1v1 0.32; `TEAM_SCREEN` 6 helped; idle Tanks charging unseen
  cannons hurt.

## Round 22 (512/512 games; paired `ab --suite screen`, 16 games per cell)
The `exp:ambush` losses started with a false "their wave is spent" attack: hidden Tanks were never
seen, so "few left" was wrong (22 Tanks into 22, then dead).
| Shipped | Result |
| :--- | :--- |
| Attack only after 8 watched Tank kills (`intel.tank_kills`) | 1v1 ambush 6% -> 52%, carbon +5 |
| Kill threshold 8 -> 14 | 1v1 carbon 67% -> 76%, flanker 29% -> 37%, 2v2 unchanged |
| Same gate on team attacks (spent wave and count-based) | 2v2 ambush 25% -> 40% |
| `genome_epoch` 1 (genes were tuned under old balance) | 2v2 boss 10% -> 26% |
| Engage range capped at the 48-tile cannon (was 52) | not measured alone |

Rejected: reverse in 11-tile steps when leaving a gun fight (1v1 boss -9, 2v2 ambush -7); 2v2 2
Engineers per bot (no change); team `forward_hold` 0.38 (-9) and 0.28 (ambush -23, boss +17); 8
Tanks gathered before going forward in 2v2 (-5); `TEAM_SCREEN` 9 (boss -20); `strike_infantry` 10
(carbon -8, ambush +3).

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

## Round 24 (paired `ab --suite screen`, 16 games per opponent; boss, flanker, opus_med)
| Shipped | Result |
| :--- | :--- |
| Screen grows 3 Infantry per enemy Helicopter met (max +12, `intel.air`) | 1v1 10% -> 25% (z 3.4; opus 6 -> 33) |
| Team post moves in 10-tile steps every 3 s, so Tanks reverse | 2v2 +1.3 ±4.6; 1v1 -2.6, so team only |
| Both together at 2 per Heli (max +8) | 2v2 19.4% -> 22.9% (boss 6 -> 18) |

`final-check` as shipped (3/12, opus_med only): 1v1 5.8% -> 32.5%, 2v2 22.5% -> 36.7%.
Helicopters had been killing Tanks that cannot shoot up.

Rejected (2v2): ignore lone enemy Engineers as intruders (opus -17, chasing them protects
Derricks); `DOCK_HP` 0.0 / 0.3 (-8) and 0.6 (+1); dock only when near and unchased (-8); team
`forward_hold` 0.38 (-3).

## Next (Round 25)
- Most lost Tanks die on the way to repair (debug print of last position); a safer repair trip
  (reverse first, or Engineer field repair) may pay, but plain distance limits did not.
- In the t=300-480 window 2v2 Tank counts stall at 3-5 per bot: the post still flips between home
  and midfield when the known enemy Tank count crosses `need`. Try a minimum dwell time.
- Test `TEAM_SCREEN` against the boss's 28 Infantry.

## Older findings (R6-R16)
- Flank sweepers replaced without limit cost ~50 Infantry a game; now 3 losses with growing delay.
- `detect_rush` once fired on a normal screen and delayed the Factory 80 s.
- Attacking on a fixed Tank count feeds their dug-in defence; removing sidestep hurt (6.9%).
- `retreat_ratio` below 1 retreats EARLY; `abort_loss` helped 2v2.
- Rush hedge (Infantry before Factory) beat mass-Infantry openers. Ungated artillery delayed the
  Factory badly. 2v2 joint strikes by MapPing helped. Tank focus by distance lost.
