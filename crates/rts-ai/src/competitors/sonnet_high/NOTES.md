# sonnet_high — Persistent Engineering Notes

## Module Map
- `mod.rs` — entrypoint and think order by plan; picks the 1v1 or team tuning on the first observation
- `plans.rs` — the three game plans `line`, `storm`, `thicket`; `Playbook`, `PLANS`
- `storm.rs` — building plan and training of ALL plans, and `storm`'s army; `wanted`, `attack_spend`
- `assault.rs` — attack of `storm`/`thicket`: wave launch, Bazooka micro, smoke, Derrick ambush
- `trench.rs` — `line`'s creeping rifle line; `trenches`, `creep` (how far it has moved up)
- `advance.rs` — `line`'s charge: when it sets out, the escorted column, when it ends
- `guards.rs` — team games, `line`: dug-in pairs at our Derricks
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

## Round 36 (paired screen vs prev1/prev2, 32g each)
- 1v1 `line` 21.9 -> 34.4: lean garrison (9 rifles before savings, 6 once a Factory stands). A
  traced loss spent ~7900 cr on 99 rifles, mostly shelled, and starved the Tanks. exp: 25 -> 31.
- `line` swings 30 tiles to one flank as it creeps (`Army::swing`, side by Derricks; in team games
  teammates take opposite sides). Alone +3 (noise); SWING 55 no better. Smoke on own Tanks: no.
- 2v2 9.4 -> 15.6 as shipped (swing, lean garrison, `line`-only Derrick pairs from 16 rifles).
- NOT shipped: 2nd Barracks before the Factory in team games (the Factory costs 2000 and rifles
  stop at 12-18 while saving, ~1700 cr idle each at 3:00). It scored 2v2 18.8-21.9, but on
  `line`+`storm` it makes `storm` a lookalike of `thicket` (army 0.8 of 1.0), and on `line` alone
  it makes `line` a lookalike of `storm` (buildings 0.6). Next: retry with a second difference.
- `final-check` FAILED on the `line`+`storm` Barracks version (2 of 3 different) and was not
  rerunnable; the shipped version's distinctness is unmeasured (budget used up).
- Open: `line` vs `hof:prev1` (opus) still 6-19%; its Factory stands at ~180 s (theirs 130-240 s)
  and it holds 0 Derricks at 90 s when they hold 2. Untried: earlier Derrick crews.

## Round 35: `line` is now a creeping line
From tick 4000 the trenches (and the Tank post behind them) move up 8 tiles every 10 s, to 20 tiles
short of the enemy; Tanks fire at 60 once it moves. A lost Barracks was never rebuilt because an
idle Factory took every 400 cr: the Factory now holds the 1200 back.
Paired screen vs neon/opus/prev2: 1v1 `line` 8.7 -> 33.3 (timeouts 6 -> 0), 2v2 (neon/prev2)
6.2 -> 46.9. Opus stays ~12. Rejected: march at a fixed time with 4 Tanks (17), 3 Barracks and 32
rifles (2), 2nd Barracks with creep (23), creep from 2800 (31) or 6000 (29).
Open: `line` still loses to `opus_med`; its charge fires blind (enemy Tanks never scouted).
**`final-check` FAILED** (whole bot 34.4 -> 28.1, z=-2.05): 1v1 vs carbon/prev1 (the same bot, so
16 distinct games) 56 -> 44, 2v2 unchanged at 12.5. Budget was spent, so not investigated. Next
round first: `ab --plan line --opponents hof:prev1`; untried: no creep while gunships are seen.

## Round 34: `line` charges (bounds deleted), 2v2 `storm` digs in under Tank fire
Charge: 6+ Tanks, at least 2x and 3 more than enemy Tanks seen in 3 min (`Intel::enemy_tanks`), or
14. Rifles escort, Tanks 8 ahead of them. Ends only at <2 Tanks or 1.7x enemy in view.
Screen 1v1 paired vs neon/opus/helium (48g): 23 -> 29-31 (within noise), timeouts 18 -> 9. Neon and
opus up ~+6..19, helium -7..-13. Threshold 5 Tanks: 27; 9 Tanks: 17 (earlier is better).
Smaller garrison + early 2nd Factory: 25 (not kept). 2v2 `storm` vs opus/helium (32g):
patient rifles 16 -> 25 (kept); +7 team mob: no change.
`final-check` (vs prev1/carbon): plans `line` 28, `storm` 29, `thicket` 38; bot 34.4 -> 34.4.
Open then: Tank production stalls after a lost charge, and gunships kill 30 Engineers a game.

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
