# opus_med — Persistent Engineering Notes (Claude Opus Medium)

## Module Map
- `mod.rs` — entrypoint and call order; `think_observation`, APM-drop `roll_back`
- `genes.rs` — the 9 evolvable constants; `Params` (`genome.json` is tool-written)
- `memory.rs` — sightings, kill/loss booking; `refresh`, `track_enemies`, `enemy_army_prior`, `issue`
- `waves.rs` — attack timing; `update_wave`, `launch_need`, `break_off`, `should_launch`, `ping_wave`
- `targets.rs` — group objectives; `pick_ground_combat_target`, `pick_exploration_target`, `drop_settled`
- `planner.rs` — buildings and queues; `desired_next_building`, `find_build_site`, `plan_production`, `queue_heavy`, `queue_barracks`
- `engineers.rs` — Engineer jobs; `micro_engineers`, `construct`, `flee`, `capture_derrick`, `salvage`
- `derricks.rs` — Derrick choice; `pick_derrick`, `open_derricks`
- `infantry.rs` — per-soldier rules; `assign`, `wants_to_dig`, `enter_house`, `pick_shot`, `screen_armor`
- `tanks.rs` — per-Tank rules; `micro_tanks`, `evade`, `duel`, `shell_buildings`, `advance`, `form_up`
- `helicopters.rs` — reload, strike, recon; `micro_helicopters`
- `pickets.rs` — two dug-in spotters ahead of the home Tanks; `micro_pickets`
- `scout.rs` — early Derrick scouting; `scout_home_half`
- `support.rs` — Factory repairs; `dock_tanks`, `shield_docking`
- `orders.rs` — command constructors, `OrderDedupe`, `command_priority`
- `geom.rs` — distances, filters, `siege_arc_point`, `blast_zone`
- `thoughts.rs` — what the bot says about its strategy (reads state only, playbook 2c); `Mind::reflect`, `LINES`

## Current State (Round 12)
- **Identity:** Factory ~190-205s, small Infantry screen, Tanks that win the first fight at home behind
  spotters, then one superior wave straight at the base.
- Split of the long functions was verified with 4 identical traces (1v1 + 2v2) in its own commit.
- Removed: Artillery (0 uses in 4 traces), Smoke, debug output, Derrick raids (Derricks are indestructible).

## Round 12 evals (`mini`, 8 games per opponent, noisy; prev1 = own R11 version, so 50% = no change)
  | step | mode | prev1 | carbon_med |
  | :-- | :--: | :--: | :--: |
  | long-range kill booking + docking, old launch margins | 2v2 | 29.6% | - |
  | docking (`dock_hp`) alone | 2v2 | 48.9% | - |
  | kill booking + higher `prior_margin`, stricter launch | 2v2 / 1v1 | 63.1% / 59.0% | - |
  | + `form_up` | 1v1 | 57.9% | - |
  | + no Derrick detours, `divert_power` (**shipped**) | 1v1 / 2v2 | **64.8% / 58.4%** | - / **65.8%** |
  | + no regrouping while known enemies are near (REVERTED) | 2v2 | 51.7% | 68.2% |
- Kills were booked only within 26 tiles, but cannons reach 54: half were missed, so `prior` stayed ~150
  when the enemy had ~25. Accurate counts need higher margins: attacking near parity loses badly.
- Waves crawled (100 tiles in 150s) because every lone soldier in view changed their target.

## Older rounds (condensed)
- R11: pickets, no ruin shelling, no kiting in Tank duels, launch only at good odds: 36% -> 85% vs prev1.
- R10: real ranges are Tank 54 / Bazooka 28. 1v1-only whole-reserve dig-in and `screen_hold`
  (the same rules in 2v2 scored 13% vs 38%), so they are gated by `team`.
- R9: `OrderDedupe` drops orders still being executed. Late game the prior is bounded by sightings.
- REJECTED: standing $500 smoke fund, idle reserve raiding Derricks (R6), post-Factory Infantry cap
  `8 + tanks` (R8, old maps), rush all-in ending at 150s, looser rush wall rule.

## Ideas for Next Round
- Timeouts remain (7 of 8 vs prev1 in both modes, 6 of 8 vs carbon_med in 2v2). In a farmland 2v2, 29
  Tanks lost 22 against 6: they stall 50-70 tiles from the base, shelled by guns they cannot see. Give the
  wave its own spotters.
- Small `UrbanDesert` (seed 11219): Factory still 209s. One Engineer builds it alone while the other
  captures a Derrick; two would save ~16s. Not fixed. sonnet_high and neon_high were not evaluated.
- Hull facing is fixed while a Tank has a target, so front armor can only be arranged before a fight.
