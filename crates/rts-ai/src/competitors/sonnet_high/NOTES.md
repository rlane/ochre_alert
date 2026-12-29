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

## Round 32 (new bazooka rules): no code change
1v1 screen vs opus/neon/carbon (16 games each): `line` 35.4, `storm` 39.6, `thicket` 47.9; line
timeouts 12% (was 55%). `line` is 12.5 vs opus and neon, 81 vs carbon.
A/B `line`, all within noise and NOT kept: hammer wave at 8 Tanks + 18 rifles (29.2); rifle column
on `assault()` with mob 28 / 5 Tanks (37.7) or mob 36 / 3 Tanks (31.2). The column's rifles die to
8 early Tanks (neon `ambush`), and its Factory comes at 200 s instead of 150 s.
Untried: Tank-lead strike with scouting; early Tanks raiding Engineers and Derricks.
Runs queue on a shared compute lock: budget wall time for it.

## Round 31: `line` finishes the match
Timeouts now score at most 0.25. A strike from `GREAT_STRIKE_TICK` (900 s), on a spent wave or
against gunships takes ALL rifles but `HOME_GUARD`, lays smoke, fights on until 70% of its Tanks
are gone, is re-launched at 12 Tanks, and is reinforced in packets (3x `reinforce_power`).
Gunships: 30+ rifles (plus the guard) march with no Tanks. A/B `line` 1v1, 16 games per opponent: siege/rush/gunship
16.8 -> 21.1 (timeouts 22 -> 17); carbon/helium/neon/prev1 36.0 -> 40.7 (timeouts 32 -> 20).

| Tried and rejected in R31 | |
| :--- | :--- |
| Strike when "our army is bigger" (from 14 Tanks) or after a broken attack | rush 50 -> 12%: hidden armor, the estimate reads 0 |
| Great strike at 650 s | league set 36 -> 30%, neon 38 -> 12% (timeouts 32 -> 15) |

Open: `line` still 0% vs `siege` (artillery on its parked Tanks) and ~6% vs `exp:gunship`.

## Round 30: `line` against gunships and unseen guns; `storm` is now the worst
`line`: early Helicopter pair (`intel.gunships`) -> 3 Barracks, 44 rifles in three ranks, Bazookas
march with the strike; line steps back when shelled; strike keeps going on losses to unseen guns
until half are gone. A/B 1v1 `line` (16 games each): siege 33 -> 30, rush 52 -> 51, gunship 8 -> 10,
all within noise. **No real gain.** Strike still starts at 900 s (or 14 watched Tank kills).

R30 `final-check` failed on `storm` (the new champion beat it); idea: mob 13 -> 20 (`Army::new`).

| Tried and rejected this round | |
| :--- | :--- |
| Early strike (14 Tanks at 420 s, or 24 at 600 s, or when their rifles die off) | rush 51 -> 33% every time |
| `line` turns into `thicket` once gunships show (160 s) | gunship 8 -> 8%, airstrike 42 -> 28% |
| Idle-money Factory at 2300 cr, `storm` 2v2 | 11.9 -> 12.7%, no effect |

The R29 retreat rule (`abort_loss` alone) cost ~14 points vs rush when tried beside the new march.

## Round 29: `line` became a fortress
16 rifles dig in 22 tiles ahead of home and STAY; Tanks wait behind them and shoot over them;
Factory once 9 rifles stand (or 130 s). A late strike (18 Tanks, tick 18000) ends long games.

| Learned in R29 | |
| :--- | :--- |
| Rifles died to shells because they kept packing up to follow the Tank post | fixed post |
| Tanks forward of the screen lose 3:1; behind dug-in rifles about 1:1 | rush 30 -> 49% |
| A Factory delayed by a 2nd Barracks or a 24-rifle screen loses to the rusher's Tanks | |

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
