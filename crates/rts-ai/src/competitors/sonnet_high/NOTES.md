# sonnet_high — Persistent Engineering Notes

## Module Map
- `mod.rs` — entrypoint and think order by plan; picks the 1v1 or team tuning on the first observation
- `plans.rs` — the three game plans `line`, `storm`, `thicket`; `Playbook`, `PLANS`
- `storm.rs` — building plan and training of ALL plans, and `storm`'s army; `wanted`, `attack_spend`
- `assault.rs` — attack of `storm`/`thicket`: wave launch, Bazooka micro, smoke, Derrick ambush
- `trench.rs` — `line`'s dug-in rifle line; `trenches`
- `army.rs` — `line` reserve, strike, retreat; `Army` state for every plan; `run`, `decide`, `objective`
- `micro.rs` — per-unit combat; waiting Tanks form a line; `control`, `tank`, `sidestep`
- `support.rs` — Tank dock repair and artillery (all plans)
- `genes.rs` — tuned genes plus fixed constants; `Params::solo` is the 1v1 set
- `intel.rs` — FoW memory, rush alarm; `update`, `enemy_anchor`
- `orders.rs` — APM-aware command queue and order memory
- `scout.rs` — frontier sweep and base observers
- `economy.rs` — construction job state, `count`, `units`, `base_pressure`
- `siting.rs` — build placement; `engineers.rs` — Engineer jobs (all plans)
- `thoughts.rs` — spoken lines; `Mind::follow` gives the plan away

## Round 29: `line` became a fortress
16 rifles dig in 22 tiles ahead of home and STAY; Tanks wait behind them (14 tiles) and shoot over
them; Factory once 9 rifles stand (or 130 s), one Barracks until then. 1v1 screen, old -> new:
`neon_high#rush` 30 -> 45%, `opus_med#siege` 15 -> 33%; 2v2 26 -> 36% (prev1 + opus).
A late strike (18 Tanks, tick 18000) was added after `final-check`; measured 1v1 only.

| Learned this round | |
| :--- | :--- |
| Rifles died to shells because they kept packing up to follow the Tank post | fixed post |
| Tanks forward of the screen lose 3:1; behind dug-in rifles about 1:1 | rush 30 -> 49% |
| A Factory delayed by a 2nd Barracks or a 24-rifle screen loses to the rusher's Tanks | |
| Unconditional strike at 22 Tanks lost winning games twice in traces | removed |

Open: `exp:gunship` got WORSE (24 -> 8%, not in the official field): its artillery shells the fixed
trenches and its guns kill 30-50 Engineers. Ideas: spread or move the trenches after a shell
warning; stop retraining Engineers that keep dying; rifles near the Engineers.
Worse vs `bot:carbon_med` in 16 games (62 -> 48%, within noise).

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

## Old `line` (R17-R27, replaced in R29)
- Forward holding line with `HoldFire` pickets; 34% in Round 28, 9% vs siege, 7% vs rush.
- Attack only after 14 watched Tank kills (hidden Tanks made "few left" wrong).

## Older findings (R6-R16)
- Flank sweepers replaced without limit cost ~50 Infantry a game; now 3 losses with growing delay.
- `detect_rush` once fired on a normal screen and delayed the Factory 80 s.
- Attacking on a fixed Tank count feeds their dug-in defence; removing sidestep hurt (6.9%).
- `retreat_ratio` below 1 retreats EARLY; `abort_loss` helped 2v2.
- Rush hedge (Infantry before Factory) beat mass-Infantry openers. Ungated artillery delayed the
  Factory badly. 2v2 joint strikes by MapPing helped. Tank focus by distance lost.
