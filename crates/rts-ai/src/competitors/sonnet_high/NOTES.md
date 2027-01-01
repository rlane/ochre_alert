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

## Round 37 (paired screens, 32g each; 512 games used)
Kept:
- 1v1 `line` plans its Factory at 7 rifles (was 9): 37.5 -> 46.9 (flanker/prev2), 43.8 -> 46.9
  (ambush/neon). 5 rifles gives the same games as 7.
- 2v2 `storm` plans its Factory at 16 rifles per player (was 20): 21.9 -> 28.1 (flanker/prev2),
  15.7 -> 12.6 (ambush/prev1). About neutral overall; not a proven gain.
Rejected (2v2):
- `storm` Factory at 13 rifles (21.9 -> 6.2); smoke for a rifle-only column (-> 9.4).
- `line`: creep from 8000 (-> 6.3) or 2400 (-> 6.2), trenches snapped to forest/crops (-> 9.4,
  0 of 16 vs prev2), no flank swing (-> 12.5), charge rifles dig in under Tank fire (no gain),
  Factory at 7 + charge at 11 Tanks + 2nd Factory first (+3.1, then -8.8).
Open: 2v2 `line` is still ~15%. It saves 2000 cr from ~100 s to ~190 s (theirs stands at ~150 s),
and by 180 s a player's rifles only shrink.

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

## Rounds 34-35: creep and charge (still the core of `line`)
- From tick 4000 the trenches move up 8 tiles every 10 s, to 20 short of the enemy (8.7 -> 33.3).
  The Factory holds back 1200 so a lost Barracks is rebuilt.
- Charge: 6+ Tanks, 2x and 3 more than seen of theirs, or 14. Threshold 5: worse than 6; 9: much
  worse. Rejected: march at a fixed time, 3 Barracks, 2nd Barracks with creep.
- 2v2 `storm`: rifles dig in under Tank fire (16 -> 25).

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

## Older findings (R6-R16)
- Flank sweepers replaced without limit cost ~50 Infantry a game; now 3 losses with growing delay.
- `detect_rush` once fired on a normal screen and delayed the Factory 80 s.
- Attacking on a fixed Tank count feeds their dug-in defence; removing sidestep hurt (6.9%).
- `retreat_ratio` below 1 retreats EARLY; `abort_loss` helped 2v2.
- Rush hedge (Infantry before Factory) beat mass-Infantry openers. Ungated artillery delayed the
  Factory badly. 2v2 joint strikes by MapPing helped. Tank focus by distance lost.
