## Module Map
- `mod.rs` — entrypoint and call order; `think_observation`, APM-drop `roll_back`
- `genes.rs` — the 12 evolvable constants (12 is the maximum); `Params` (`genome.json` is tool-written)
- `memory.rs` — sightings, kill/loss booking; `refresh`, `track_enemies`, `enemy_army_prior`, `falls_back`, `issue`
- `waves.rs` — attack timing; `update_wave`, `launch_need`, `break_off`, `should_launch`, `ping_wave`
- `targets.rs` — group objectives; `pick_ground_combat_target`, `pick_exploration_target`, `drop_settled`
- `planner.rs` — buildings and queues; `desired_next_building`, `find_build_site`, `plan_production`, `queue_heavy`, `queue_barracks`
- `engineers.rs` — Engineer jobs; `micro_engineers`, `construct`, `flee`, `capture_derrick`, `salvage`
- `derricks.rs` — Derrick choice; `pick_derrick`, `open_derricks`
- `infantry.rs` — per-soldier rules; `assign`, `wants_to_dig`, `enter_house`, `pick_shot`, `screen_armor`
- `tanks.rs` — per-Tank rules; `micro_tanks`, `evade`, `duel`, `shell_buildings`, `advance`, `form_up`
- `guns.rs` — charge at cannons heard in the fog; `hear_guns`, `storm_guns`
- `barrage.rs` — artillery on parked gun lines (teams only); `call_barrage`, `war_chest`
- `pickets.rs` — two dug-in spotters ahead of the home Tanks; `micro_pickets`
- `scout.rs` — early Derrick search by Infantry and Engineers; `scout_home_half`, `scout_with_engineer`, `next_goal`
- `support.rs` — Factory repairs; `dock_tanks`, `shield_docking`
- `orders.rs` — command constructors, `OrderDedupe`, `command_priority`
- `geom.rs` — distances, filters, `siege_arc_point`, `blast_zone`
- `thoughts.rs` — what the bot says about its strategy (reads state only, playbook 2c); `Mind::reflect`, `LINES`

## Current State (Round 15; timeouts now score 50% midfield, games last 25 min)
- **Identity:** three Engineers (1v1) that find Derricks themselves, Factory ~160-185s, small Infantry
  screen, Tanks that win the first fight near home, then one superior wave straight at the base.
- **The defender wins an even Tank battle.** Teams wait for the rival's wave, break it, and press only
  with a real edge (`press_margin`).
- **Barrages (2v2):** 1000 cr at >= 4 standing Tanks in view; `chest_tanks` starts saving for one.
- **Tank cap** was a hidden 21 (supply share 0.52): from 600s on, money went into Infantry. Now gene
  `tank_cap` (32). More decisive games, no measurable score change in the mirror.
- **`closing` (1425-1500s):** waves not yet at the enemy base and the whole reserve go to the edge of the
  midfield, unless the base is hurt or raided. Assumes the official 25 min limit.
- **`may_raid`:** one idle Engineer captures enemy-half Derricks already in view; pauses 60s after a loss.
- `give_up` (was a fixed 0.55) is a gene; `launch_power` (16) and `barrage_worth` (4) are constants.

## Round 15 evals (`mini`, 64 games, `--max-mins 25`; +-6 points is noise)
  | step | opponent | mode | score (W-L-TO) |
  | :-- | :-- | :--: | :--: |
  | baseline (18 min limit!) | carbon_med | 1v1 | 50.9% (19-18-27) |
  | + `may_raid` | prev1 | 1v1 | 50.7% (11-10-43) |
  | + walk to unseen Derricks, army waits at the midfield (REVERTED) | prev1 | 1v1 | 43.9% (9-18-37) |
  | same, midfield only when ahead or in the last 2 min (REVERTED) | prev1 | 1v1 | 39.2% (8-22-34) |
  | `may_raid` + closing from 1380s + give_up 0.35 (REVERTED) | prev1 | 1v1 | 44.1% (11-19-34) |
  | `may_raid` + closing from 1425s + give_up 0.55 | prev1 | 1v1 | 49.5% (10-11-43) |
  | + up to 32 Tanks (**shipped**) | prev1 | 1v1 | 48.4% (16-18-30) |
  | same build | prev1 | 2v2 | 52.3% (8-6-50) |
  | same build | carbon_med | 2v2 | 50.2% (21-20-23); urban 76%, alpine and farmland 36% |
- No step beat the noise. The shipped build was not run against carbon_med in 1v1.
- Walking an Engineer to the mirror image of a known Derrick fails: enemy pickets near the center turn
  him back or kill him, and the base then lacks its third Engineer.
- Derrick seconds x 10 (~40,000 per side) dwarf units at the center (~8,000): only a 4th Derrick held
  for long moves the midfield half.
- The folder is at 2,999 of 3,000 lines: prune before adding. `check`, `eval` and `trace` default to 18 min: always pass `--max-mins 25`.

## Round 14 evals (old scoring, 18 min)
  | step | opponent | mode | score (W-L-TO) |
  | :-- | :-- | :--: | :--: |
  | baseline (R13 genome) | prev2 | 2v2 | 57.1% (16-5-43) |
  | + barrages, saving from Tank 16 on | prev2 | 2v2 | 57.2% (18-7-39) |
  | + teams attack at parity from 570s (REVERTED) | prev2 / prev1 | 2v2 | 33.5% (5-24-35) / 45.8% |
  | parity 780s, `press_margin` 1.6, chest 18, salvage rule (**shipped**) | prev2 | 2v2 | 65.2% (26-6-32) |
  | same build | prev1 | 2v2 | 49.3% (2-4-58) |
  | same build, not yet limited to teams | prev1 | 1v1 | 48.2% (`fast`, 128) |
  | teams only (**shipped**) | prev1 | 1v1 | 51.7% (5-3-56) |
- `launch_tanks` (6) and `infantry_cap` (8) never moved in evolution: now constants, to make room.
- The shipped 2v2 step bundles four changes: their separate effects were not measured.
- REJECTED from 4-6 traces each: Infantry running after the charging Tanks (more losses); a soldier
  sent to spot the parked army for a barrage (shot long before he sees a Tank).

## Older rounds (condensed)
- R13: scouting Engineers, `storm_guns`, `falls_back`; teams save for a 2nd Factory from Tank 4 on.
- R12: accurate kill booking needs higher launch margins; no Derrick detours for waves.
- R11: pickets, no ruin shelling, no kiting in Tank duels. R10: `screen_hold` is 1v1 only.
- REJECTED: idle reserve raiding Derricks (R6), rush all-in, no regrouping near known enemies (R12).

## Ideas for Next Round
- Every retreat reads "wave depleted" and none "outgunned", because the threshold follows the inflated
  launch need. Compare with enemies seen and heard near the wave instead.
- 2v2 vs carbon_med loses on alpine and farmland (36%): trace those maps first.
- Clear the enemy pickets with 3-4 Tanks around 300-450s, then send the Engineer behind them.
- Waves arrive strung out at the rival base and lose to parked guns: gather 60 tiles away first.
