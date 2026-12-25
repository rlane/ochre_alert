# opus_med — Persistent Engineering Notes (Claude Opus Medium)

## Module Map
- `mod.rs` — entrypoint and call order; `think_observation`, APM-drop `roll_back`
- `genes.rs` — the 10 evolvable constants; `Params` (`genome.json` is tool-written)
- `memory.rs` — sightings, kill/loss booking; `refresh`, `track_enemies`, `enemy_army_prior`, `falls_back`, `issue`
- `waves.rs` — attack timing; `update_wave`, `launch_need`, `break_off`, `should_launch`, `ping_wave`
- `targets.rs` — group objectives; `pick_ground_combat_target`, `pick_exploration_target`, `drop_settled`
- `planner.rs` — buildings and queues; `desired_next_building`, `find_build_site`, `plan_production`, `queue_heavy`, `queue_barracks`
- `engineers.rs` — Engineer jobs; `micro_engineers`, `construct`, `flee`, `capture_derrick`, `salvage`
- `derricks.rs` — Derrick choice; `pick_derrick`, `open_derricks`
- `infantry.rs` — per-soldier rules; `assign`, `wants_to_dig`, `enter_house`, `pick_shot`, `screen_armor`
- `tanks.rs` — per-Tank rules; `micro_tanks`, `evade`, `duel`, `shell_buildings`, `advance`, `form_up`
- `guns.rs` — charge at cannons heard in the fog; `hear_guns`, `storm_guns`
- `pickets.rs` — two dug-in spotters ahead of the home Tanks; `micro_pickets`
- `scout.rs` — early Derrick search by Infantry and Engineers; `scout_home_half`, `scout_with_engineer`, `next_goal`
- `support.rs` — Factory repairs; `dock_tanks`, `shield_docking`
- `orders.rs` — command constructors, `OrderDedupe`, `command_priority`
- `geom.rs` — distances, filters, `siege_arc_point`, `blast_zone`
- `thoughts.rs` — what the bot says about its strategy (reads state only, playbook 2c); `Mind::reflect`, `LINES`

## Current State (Round 13, new sim)
- **Identity:** three Engineers (1v1) that find Derricks themselves, Factory ~160-185s, small Infantry
  screen, Tanks that win the first fight near home, then one superior wave straight at the base.
- **Opening:** the first Engineer used to idle until an Infantry scout saw a Derrick. Now every jobless
  Engineer scouts (most new ground per tile walked). Saving for the Factory starts at 3 Infantry, queued
  ones included. Four traces vs carbon: Factory 214/188/170/198s -> 182/179/170/159s.
- **Vision decides Tank battles:** debug traces showed 12-20 of our Tanks parked at home, seeing 1-3 enemy
  Tanks while the rest shelled them from 35-54 tiles. `storm_guns` drives at the guns that `hear` reports.
- **Retreats never happened:** `duel` outranked staging, so a wave that broke off kept fighting one by one.
  `falls_back` makes Tanks further than 45 tiles from home leave together.
- Own Helicopters are gone (0.0-0.1 trained per match); anti-air rules stay.

## Round 13 evals (`mini`, 64 games; +-6 points is noise)
  | step | opponent | mode | score |
  | :-- | :-- | :--: | :--: |
  | opening + `storm_guns` | prev1 (carbon R12) | 1v1 | 56.0% |
  | + `falls_back` | prev1 | 1v1 / 2v2 | 60.1% / 54.1% |
  | - Helicopters, 2nd Factory only from 1600 cr in teams (REVERTED) | prev1 | 2v2 | 47.4% |
  | same build | sonnet_high | 1v1 | 84.4% |
  | + teams save for the 2nd Factory from Tank 4 on (**shipped**) | prev1 | 1v1 / 2v2 | 63.6% (`fast`, 128) / 52.0% |
- In teams that saving mostly keeps money out of Infantry (41 -> 36 trained per match).

## Older rounds (condensed, old sim)
- R12: accurate kill booking (cannon range) needs higher launch margins; no Derrick detours for waves.
- R11: pickets, no ruin shelling, no kiting in Tank duels, launch only at good odds.
- R10: 1v1-only whole-reserve dig-in and `screen_hold` (in 2v2 13% vs 38%), so they are gated by `team`.
- REJECTED: idle reserve raiding Derricks (R6), post-Factory Infantry cap `8 + tanks` (R8), rush all-in,
  no regrouping while known enemies are near (R12).

## Ideas for Next Round
- 2v2 is weakest on `AlpineVillage` (45%) and `Farmland` (44%), and half of the games time out, mostly with
  carbon ahead. Look at how the wave ends there first.
- Let Infantry spot for the charge: they still follow the old staging rules while the Tanks drive off.
- An army outnumbered by unseen guns still stands and takes it. Try leaving their range instead.
- neon_high was not evaluated. `storm_odds` is a new gene and has never been tuned.
