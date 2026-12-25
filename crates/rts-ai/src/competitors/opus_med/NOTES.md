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

## Current State (Round 14, same sim as Round 13)
- **Identity:** three Engineers (1v1) that find Derricks themselves, Factory ~160-185s, small Infantry
  screen, Tanks that win the first fight near home, then one superior wave straight at the base.
- **The defender wins an even Tank battle.** Attacking first at parity is the worst thing we tried, so
  teams wait for the rival's wave, break it, and press only with a real edge (`press_margin`).
- **Barrages (2v2):** 1000 cr at >= 4 standing Tanks in view, paid from money the single Factory cannot
  spend; `chest_tanks` starts saving for one. 1v1 plays as in Round 13 except for the salvage rule.
- **Salvage:** Engineers skip wrecks within 56 tiles of two firing guns (they fell 6 -> 0 per battle).
- `storm_guns` drives at guns heard in the fog; `falls_back` makes a beaten wave leave together.

## Round 14 evals (`mini`, 64 games; +-6 points is noise)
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
- Two patient teams still time out (58 of 64 vs prev1). Attack only after a barrage has landed.
- Both teams' waves arrive strung out at the rival base and lose to parked guns there: gather out of
  cannon range (60 tiles) before the last leg.
- Kill booking looks too optimistic: the prior sat ~20 power under the real enemy after big battles.
