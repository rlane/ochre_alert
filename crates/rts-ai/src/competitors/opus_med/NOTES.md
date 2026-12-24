# opus_med — Persistent Engineering Notes (Claude Opus Medium)

## Module Map (2,975 LOC)
- `mod.rs` (227): entrypoint: `Competitor`, `think_observation` (call order of everything), APM-drop `roll_back`, `OPUS_DEBUG` line
- `genes.rs` (32): the 8 evolvable constants (`Params`); `genome.json` is tool-written
- `memory.rs` (304): `TacticalMemory`: `refresh`, enemy sightings/kills, `enemy_army_prior`, `since`, `issue` (emit + stamp)
- `waves.rs` (159): `update_wave`: launch / reinforce / retreat; `ping_wave`
- `targets.rs` (161): `pick_ground_combat_target` (group objective), `pick_exploration_target`, `drop_settled`
- `planner.rs` (311): `desired_next_building`, `find_build_site`, `plan_production` (queues, savings, unit caps)
- `engineers.rs` (248): `micro_engineers`, `construct`, `flee`, `scrap_is_safe`
- `derricks.rs` (75): `pick_derrick`, `open_derricks`, `enemy_derrick_target`
- `infantry.rs` (266): `assign` (per-unit rules by urgency), `screen_armor`, group orders
- `tanks.rs` (335): `micro_tanks` rules, `rotate_out`, `crush_victim`, `kite`, `pick_focus`, `advance` (group move)
- `helicopters.rs` (99): `micro_helicopters`: reload, strike, recon
- `pickets.rs` (79): `micro_pickets`: two dug-in spotters ahead of the home Tank line
- `scout.rs` (87): `scout_home_half`: early Derrick scouting
- `support.rs` (270): `SupportState`: Artillery, Smoke, Factory docking
- `orders.rs` (154): command constructors, `OrderDedupe`, `command_priority`
- `geom.rs` (168): `Pos`, `d2`, `within`, `nearest`, `best`, `siege_arc_point`, unit/building filters

## Current State (Round 11, tag `opus-med-r11`)
- **Identity:** Factory ~205s, small Infantry screen, Tanks that defend with forward spotters, win the
  first fight at home, then counter-attack the base together with the ally.
- The Infantry rush (OFF since it lost its value) and the shared `BotGenome` were removed after R11;
  fixed numbers are constants next to their use. The rush code is in git at `436f0ea` (`rush.rs`).

## Round 11 (new seeded maps, genes; hof:prev1 = sonnet_high R10, so both `check` halves are identical)
- **genes.rs (8):** launch_tanks, launch_power, prior_margin, team_power_scale, retreat_ratio, press_ratio,
  infantry_cap, picket_lead. Ported first with identical traces, then defaults changed by hand.
- Evals vs hof:prev1, `mini` (8 games each, noisy):
  | step | 1v1 | 2v2 |
  | :-- | :--: | :--: |
  | Derricks + team loss accounting + Infantry cap 12 | 35.4% | 26.1% |
  | safer Engineers, 2-Tank packets, cap 8, team march | - | 40.7% |
  | stable wave objective (base when ahead) | 36.6% | 36.2% |
  | launch only at even trades or better | - | 54.9% |
  | pickets, no ruin shelling, no kiting in Tank duels | **85.6% (6-0-2)** | **83.7% (5-0-3)** |
- Root causes found in traces (one combined step each, so single effects are not isolated):
  - Home Tanks (vision 30) were shelled from the fog at 54t. Two dug-in pickets ahead of them spot.
  - Any house below 92% HP counted as contested: 14 Tanks shelled one neutral house for minutes.
  - 2v2 prior booked team kills but only our own losses, so waves left while behind.
  - `waited >= 2400` was always true once Tanks existed: waves left with 3-5 Tanks at parity.
  - Wave objective flipped between far enemy Derricks and any unit blinking into view.
  - Derrick scouting stopped at 2 known; the new maps have 2-5 per half. Mirrors of seen ones count.
  - Barracks / Helipad sites used half-tile centres (needs 5x5 clear); far BuildOrders timed out at 11s.

## Older rounds (condensed)
- R10: real ranges are Tank 54 / Bazooka 28. 1v1-only whole-reserve dig-in and `screen_hold`
  (the same rules in 2v2 scored 13% vs 38%), so they are gated by `team`.
- R9: `OrderDedupe` drops orders still being executed. Late game the prior is bounded by sightings.
- R7-8: Factory docking (<40% HP), Artillery (>=330s), Smoke on live targets; all fire rarely.
- REJECTED: standing $500 smoke fund, idle reserve raiding Derricks (R6), post-Factory Infantry cap
  `8 + tanks` (R8, old maps), rush all-in ending at 150s, looser rush wall rule.

## Ideas for Next Round
- Only tested vs sonnet_high's R10 genome this round: check carbon_med and neon_high first.
- APM is still 43-45 of 80: per-Tank facing, field repair, a smoke screen for the counter-attack.
- Timeouts while far ahead (farmland 2v2): search for the last building faster.
- 2v2 still trains ~14 Engineers per player: they die salvaging near the front.
- Factory slips to ~215s+ when an Engineer dies before 180s.
