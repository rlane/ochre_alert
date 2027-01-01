# sonnet_high — Persistent Engineering Notes

## Module Map
- `mod.rs` — entrypoint and think order by plan; picks the 1v1 or team tuning on the first observation
- `plans.rs` — the three game plans `line`, `storm`, `thicket`; `Playbook`, `PLANS`
- `storm.rs` — building plan and training of ALL plans, and `storm`'s army; `wanted`, `attack_spend`
- `assault.rs` — attack of `storm`/`thicket`: wave launch, Bazooka micro, smoke, Derrick ambush
- `trench.rs` — `line`'s dug-in rifle line; `trenches`
- `advance.rs` — `line`'s charge: when it sets out, the escorted column, when it ends
- `army.rs` — `line` reserve; `Army` state for every plan; `run`, `decide`, `objective`
- `micro.rs` — per-unit combat; waiting Tanks form a line; `control`, `tank`, `sidestep`
- `support.rs` — Tank dock repair and artillery (all plans)
- `genes.rs` — tuned genes plus fixed constants; `Params::solo` is the 1v1 set
- `intel.rs` — FoW memory, rush alarm; `update`, `enemy_anchor`
- `orders.rs` — APM-aware command queue and order memory
- `scout.rs` — frontier sweep and base observers
- `economy.rs` — construction job state, `count`, `units`, `base_pressure`
- `siting.rs` — build placement; `engineers.rs` — Engineer jobs (all plans)
- `thoughts.rs` — spoken lines; `Mind::follow` gives the plan away

## Round 34: `line` charges (bounds deleted), 2v2 `storm` digs in under Tank fire
Charge: 6+ Tanks, at least 2x and 3 more than enemy Tanks seen in 3 min (`Intel::enemy_tanks`), or
14. Rifles escort, Tanks 8 ahead of them. Ends only at <2 Tanks or 1.7x enemy in view.
Screen 1v1 paired vs neon/opus/helium (48g): 23 -> 29-31 (within noise), timeouts 18 -> 9. Neon and
opus up ~+6..19, helium -7..-13. Threshold 5 Tanks: 27; 9 Tanks: 17 (earlier is better).
Smaller garrison + early 2nd Factory: 25 (not kept). 2v2 `storm` vs opus/helium (32g):
patient rifles 16 -> 25 (kept); +7 team mob: no change.
`final-check` (vs prev1/carbon): plans `line` 28, `storm` 29, `thicket` 38; bot 34.4 -> 34.4.
Open: `line` still loses most to `exp:ambush`/`hof:prev2`; Tank production stalls after a lost
charge, and gunships kill 30 Engineers a game.

## Round 32 (new bazooka rules): no code change
1v1 screen vs opus/neon/carbon (16 games each): `line` 35.4, `storm` 39.6, `thicket` 47.9; line
timeouts 12% (was 55%). `line` is 12.5 vs opus and neon, 81 vs carbon.
A/B `line`, all within noise and NOT kept: hammer wave at 8 Tanks + 18 rifles (29.2); rifle column
on `assault()` with mob 28 / 5 Tanks (37.7) or mob 36 / 3 Tanks (31.2). The column's rifles die to
8 early Tanks (neon `ambush`), and its Factory comes at 200 s instead of 150 s.
Untried: Tank-lead strike with scouting; early Tanks raiding Engineers and Derricks.
Runs queue on a shared compute lock: budget wall time for it.

## Rounds 29-31, what still holds (`line`'s old great strike is gone)
| Learned / rejected | |
| :--- | :--- |
| Rifles that keep packing up to follow the Tank post die to shells | fixed trench posts |
| Tanks forward of their screen lose 3:1; behind dug-in rifles about 1:1 | |
| A Factory delayed by a 2nd Barracks or a 24-rifle screen loses to early Tanks | |
| Early all-in strikes (14 Tanks at 420 s) or "our army is bigger" | rush 50 -> 12-33% |
| `line` into `thicket` against gunships; idle-money Factory for `storm` | no gain |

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
- Oil war: rifle squads on every Derrick, no front line, Tanks late.
- Air drop again, only as a second stage of a rifle plan that has already drawn their army out.

## Older findings (R6-R16)
- Flank sweepers replaced without limit cost ~50 Infantry a game; now 3 losses with growing delay.
- `detect_rush` once fired on a normal screen and delayed the Factory 80 s.
- Attacking on a fixed Tank count feeds their dug-in defence; removing sidestep hurt (6.9%).
- `retreat_ratio` below 1 retreats EARLY; `abort_loss` helped 2v2.
- Rush hedge (Infantry before Factory) beat mass-Infantry openers. Ungated artillery delayed the
  Factory badly. 2v2 joint strikes by MapPing helped. Tank focus by distance lost.
