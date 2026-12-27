# sonnet_high — Persistent Engineering Notes

## Module Map
- `mod.rs` — entrypoint and think order by plan; picks the 1v1 or team tuning on the first observation
- `plans.rs` — the three game plans `line`, `storm`, `thicket`; `Playbook`, `PLANS`
- `storm.rs` — building plan and training of `storm` and `thicket`, and `storm`'s army; `wanted`, `attack_spend`, `run_storm`
- `assault.rs` — their attack: wave launch, Bazooka micro, smoke, Derrick ambush; `assault`, `judge`, `rifles`, `run_thicket`
- `genes.rs` — 12 tuned genes (the cap) plus fixed constants; `Params::solo` is the 1v1 set
- `intel.rs` — FoW memory, rush alarm; `update`, `enemy_anchor`
- `orders.rs` — APM-aware command queue and order memory; `stale`, `flush`, `dist`
- `scout.rs` — frontier sweep and base observers; `run`, `observe`, `pick`
- `economy.rs` — `line` building plan and savings; `wanted_building`, `reserve`, `base_pressure`
- `siting.rs` — build placement; `find_site`, `find_any_site`, `site_is_clear`
- `production.rs` — `line` training budget; `production`, `muster`, `train_tanks`, `train_at_barracks`
- `engineers.rs` — Engineer jobs (all plans); `engineers`, `assign_job`, `derrick_targets`
- `picket.rs` — `HoldFire` spotters ahead of the holding line; `pickets`, `post`, `cover_near`
- `army.rs` — `line` reserve post, strike, retreat; `Army` state for every plan; `run`, `decide`, `objective`
- `micro.rs` — per-unit combat; waiting Tanks form a line; `control`, `tank`, `sidestep`
- `support.rs` — Tank dock repair and artillery (all plans); `docking`, `artillery`
- `thoughts.rs` — spoken lines; `Mind::follow` gives the plan away, `reflect`, `LINES`

## Round 28: three plans (`final-check`, 64 games each vs prev1 + neon_high, 1v1 + 2v2)
`line` 33% (identical orders to before) · `storm` 81% · `thicket` 46%.
- `storm`: 13 rifles (14 in 2v2) leave at once and burn production with Bazookas from 30 tiles;
  Factory, Tanks and smoke only if the game lasts. Beats neon 90%+; weakest in 2v2 vs `opus_med` (2-14%).
- `thicket`: 2-3 Barracks, no Factory before 2600 cr, a 5-rifle ambush by their Derrick, then 40
  rifles that dig in under Tank fire. 1v1: opus 81%, carbon 25% (at a mob of 26).

| Learned this round | |
| :--- | :--- |
| Early rifle mass is by far the strongest thing tried | mob 7 -> 13: opus 2% -> 50% |
| Rifles must shoot buildings, not walk up to dug-in Infantry | carbon 50 -> 69% |
| 2v2 `storm` needs the bigger mob and screen before the Factory | prev1 38 -> 88% |
| `thicket` mob 26 is stronger (~66%) but a lookalike of `storm` | 40 -> 46%, distinct |
| Helicopters lose to the Infantry every bot fields | 4 designs, all 3-53% |

Air designs rejected: gunships only; line + 2-3 raiding gunships (27-29%, Factory 100 s late);
Helipad-first pack of 12 (10/23/53% vs opus/carbon/prev1); two-Helicopter rifle drop behind their
base (3/23/44%: squads of 6 die piecemeal). Tank push at 240 s behind smoke: 0 of 32.

## Plan ideas not built
- Siege: dug-in rifles and artillery creeping up to their houses.
- Oil war: rifle squads on every Derrick, no front line, Tanks late.
- Air drop again, only as a second stage of a rifle plan that has already drawn their army out.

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

## Older line findings (R23-R27)
- Shipped: both bots' Tanks count for going forward; screen grows per enemy Helicopter; Tanks due
  for repair reverse first; under 55% hp they fall behind healthier ones; `FACTORY_SCREEN` 8.
- Rejected: fall-back on losses, more team Engineers, Engineer death memory, early joint strike,
  no pickets, Tanks always before the screen, other `TEAM_SCREEN` / `forward_hold` values.
- Attack only after 14 watched Tank kills (hidden Tanks made "few left" wrong).

## Next (Round 29)
- `line` is now the worst plan (2v2 20%), and the league score counts the worst plan: improve it.
- `storm` / `thicket` in 2v2 vs `opus_med`; `thicket` vs `carbon_med`.
- The attacking plans' numbers (`FIRST_MOB`, the `thicket` mob) are constants: gene candidates.

## Older findings (R6-R16)
- Flank sweepers replaced without limit cost ~50 Infantry a game; now 3 losses with growing delay.
- `detect_rush` once fired on a normal screen and delayed the Factory 80 s.
- Attacking on a fixed Tank count feeds their dug-in defence; removing sidestep hurt (6.9%).
- `retreat_ratio` below 1 retreats EARLY; `abort_loss` helped 2v2.
- Rush hedge (Infantry before Factory) beat mass-Infantry openers. Ungated artillery delayed the
  Factory badly. 2v2 joint strikes by MapPing helped. Tank focus by distance lost.
