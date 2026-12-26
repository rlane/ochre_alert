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
- `flank.rs` — side road for one of two team waves; `wing_point`, `ally_lags`
- `guns.rs` — charge at cannons heard in the fog; `hear_guns`, `storm_guns`
- `barrage.rs` — artillery on parked gun lines (teams only); `call_barrage`, `war_chest`
- `pickets.rs` — two dug-in spotters ahead of the home Tanks, two hidden outposts at the midline; `micro_pickets`, `hiding_place`
- `scout.rs` — early Derrick search by Infantry and Engineers; `scout_home_half`, `scout_with_engineer`, `next_goal`
- `support.rs` — Factory repairs; `dock_tanks`, `shield_docking`
- `orders.rs` — command constructors, `OrderDedupe`, `command_priority`
- `geom.rs` — distances, filters, `siege_arc_point`, `blast_zone`
- `thoughts.rs` — what the bot says about its strategy (reads state only, playbook 2c); `Mind::reflect`, `LINES`

## Current State (Round 16; timeouts: 50% material, 25% Derrick time, 25% forward territory over time)
- **Identity:** three Engineers (1v1) that find Derricks themselves, Factory ~160-185s, small Infantry
  screen, Tanks that win the first fight near home, then one superior wave straight at the base.
- **Outposts:** the territory score is our share of BOTH sides' presence, so while both armies wait at
  home a few Infantry at the midline take most of it (320 vs 92 cr in traces; it was 0 vs 95). The old
  pickets stand at ~25% of the way, which scores nothing. Outposts hide in forest or crops on HoldFire.
- **Two fronts (2v2):** with >= 8 Tanks each, the higher player id marches 1 rad around the target;
  both wait on a ring 68 tiles out, then close in.
- **Attack together (2v2):** a teammate who leaves is followed at 95% of the estimated enemy army.
  Before, the supply-cap rule sent one army 40s ahead of the other.
- **Barrages (2v2):** 1000 cr at >= 4 standing Tanks in view; only the lower player id saves for one.
- **Retreat "wave depleted"** also needs less than 90% of the estimated enemy army.
- **`closing` (1425-1500s):** the reserve goes to the edge of the midfield. **`may_raid`:** one idle
  Engineer captures enemy-half Derricks already in view; pauses 60s after a loss.

## Round 16 evals (`mini`, 64 games, `--max-mins 25`; +-6 points is noise)
  | step | opponent | mode | score (W-L-TO) | alpine / urban / farmland |
  | :-- | :-- | :--: | :--: | :--: |
  | baseline | carbon_med | 2v2 | 46.8% (20-22-22) | 35 / 71 / 32 |
  | + outposts, two fronts, wreck crews, team screen 8 -> 6 Infantry | carbon_med | 2v2 | 60.7% (27-13-24) | 36 / 75 / 72 |
  | same build | prev1 | 1v1 | 59.7% (20-8-36) | 58 / 65 / 56 |
  | + parity 780 -> 850s, one chest, retreat rule | carbon_med | 2v2 | 60.0% (28-15-21) | 40 / 72 / 68 |
  | + follow the teammate (**shipped**) | carbon_med | 2v2 | 64.6% (32-12-20) | 36 / 81 / 78 |
  | same build | carbon_med | 1v1 | 58.9% (30-19-15) | 43 / 70 / 65 |
  | + flank only over open ground (REVERTED) | carbon_med | 2v2 | 62.4% (31-14-19) | 32 / 76 / 81 |
  | shipped build | prev1 | 2v2 | 56.5% (11-4-49) | 56 / 58 / 56 |
- Steps bundle several changes: their separate effects were not measured.
- Wreck crews (up to 2 more Engineers while >= 4 / 8 piles lie around) did not visibly raise scrap
  (4188 -> 4294 cr). Whoever holds the field after the battle gets it.
- `eval` defaults to 25 min, but `trace` still to 18: pass `--max-mins 25` there.

## Round 15 lessons
- REVERTED: the whole army waiting at the midfield (39-44% vs prev1); walking an Engineer to the mirror
  image of a known Derrick (enemy pickets kill him). `tank_cap` 21 -> 32 and `may_raid`: no measurable change.

## Round 14 lessons (old scoring)
- Teams attacking at parity from 570s: 33.5% vs prev2 (REVERTED); 780s was fine.
- `launch_tanks` (6) and `infantry_cap` (8) never moved in evolution: now constants.
- REJECTED: Infantry running after the charging Tanks; a soldier sent to spot the parked army.

## Older rounds (condensed)
- R13: scouting Engineers, `storm_guns`, `falls_back`; teams save for a 2nd Factory from Tank 4 on.
- R12: accurate kill booking needs higher launch margins; no Derrick detours for waves.
- R11: pickets, no ruin shelling, no kiting in Tank duels. R10: `screen_hold` is 1v1 only.
- REJECTED: idle reserve raiding Derricks (R6), rush all-in, no regrouping near known enemies (R12).

## Ideas for Next Round
- **Alpine is the hole** (32-40% vs carbon_med in 2v2, 43% in 1v1): even in Tanks until ~780s, then we
  lose the field and the scrap. Dense forest: try holding a road mouth and letting them come.
- `flank.rs` constants (`ANGLE`, `RING`, `MIN_TANKS`) could become genes; the table is full (12), so
  drop `tank_cap` or `chest_tanks` first.
- More outposts cost 80 cr each: compare 2, 3 and 4 per player.
