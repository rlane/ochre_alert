## Module Map
- `mod.rs` — entrypoint and call order; `think_observation`, APM-drop `roll_back`
- `genes.rs` — the 12 evolvable constants (12 is the maximum); `Params` (`genome.json` is tool-written)
- `memory.rs` — sightings, kill/loss booking; `refresh`, `track_enemies`, `enemy_army_prior`, `falls_back`, `issue`
- `waves.rs` — attack timing; `update_wave`, `launch_need`, `break_off`, `lies_in_wait`, `should_launch`, `ping_wave`
- `targets.rs` — group objectives; `pick_ground_combat_target`, `pick_exploration_target`, `drop_settled`
- `planner.rs` — buildings and queues; `desired_next_building`, `find_build_site`, `plan_production`, `queue_heavy`, `queue_barracks`
- `engineers.rs` — Engineer jobs; `micro_engineers`, `construct`, `flee`, `capture_derrick`, `salvage`
- `derricks.rs` — Derrick choice; `pick_derrick`, `open_derricks`
- `infantry.rs` — per-soldier rules; `assign`, `wants_to_dig`, `enter_house`, `pick_shot`, `screen_armor`
- `tanks.rs` — per-Tank rules; `micro_tanks`, `evade`, `duel`, `shell_buildings`, `advance`, `form_up`
- `flank.rs` — side road for one of two team waves, two-wing pincer of a lone player; `wing_point`, `ally_lags`, `update_pincer`, `pincer_post`
- `guns.rs` — charge at cannons heard in the fog; `hear_guns`, `storm_guns`
- `barrage.rs` — artillery on parked armies; `call_barrage`, `shell_camp` (idle credits), `war_chest`
- `spy.rs` — hidden lookout beside the enemy camp, covered route by Dijkstra; `micro_spy`, `covert_route`, `their_camp`
- `pickets.rs` — two hidden spotters ahead of the gun line, outposts at the midline (8 in teams, 4 in duels nobody contests); `micro_pickets`, `hiding_place`, `release_outposts`
- `scout.rs` — early Derrick search by Infantry and Engineers; `scout_home_half`, `scout_with_engineer`, `next_goal`
- `support.rs` — Factory repairs; `dock_tanks`, `shield_docking`
- `orders.rs` — command constructors, `OrderDedupe`, `command_priority`
- `geom.rs` — distances, filters, `siege_arc_point`, `blast_zone`
- `thoughts.rs` — what the bot says about its strategy (reads state only, playbook 2c); `Mind::reflect`, `LINES`

## Round 19 (current state; `mini` = 64 games, `check` = 32)
- **Diagnosis:** `neon_high` and `sonnet_high` park Tanks and spotters at the midfield from ~240s and shell an army
  that waits at home out of the fog (219 spotter hits to our 34 in one trace).
- **`contested` (1v1, `memory.rs`):** the army takes the forward line from 3 Tanks on. At 360s it goes home and waits
  as in Round 18, unless rival Tanks came out by then (`armor_met`, seen or heard). No outposts while contested.
- **Pickets** hide in forest or crops on HoldFire, 30 tiles ahead (also in teams). `storm_guns` counts Tanks seen
  near the guns within 60s, not only the guns it hears.

  | 1v1 build | opponent | score (W-L-TO) |
  | :-- | :-- | :--: |
  | Round 18 (`hof:prev1`) | neon_high | 30.3% (15-39-10) |
  | give ground when shelled by stronger guns (REVERTED) | neon_high | 21.8% (9-42-13) |
  | forward from 3 Tanks, always | neon_high / sonnet_high | 37.9% (24-39-1) / 65.7% (35-4-25) |
  | forward from 3 Tanks, always | boss | 22.8% (2-37-25): why it goes home at 360s |
  | from 2 Tanks, `CAMP_GAP` 96 (REVERTED) | neon_high | 27.0% (17-46-1) |
  | shipped (`check`) | neon_high / prev1 | 53.1% (17-15-0) / 50.5% (9-8-15) |
- 37.9% and 53.1% are nearly the same play against neon_high: expect something in between. From 5 Tanks on: 0-2 in traces.
- **Unmeasured:** shipped build vs the boss (2 timeouts in traces), the exploiters (2 timeouts) and all of 2v2
  (2-0 in traces). One eval was wasted on a compile error: run a trace before each eval.

## Round 18 lessons
- **Spy + salvo:** Tanks have no armor against artillery: a double salvo killed about 9. Most spies die on the way,
  so routes avoid graves. Duels send one only from 28 Tanks on. `shell_camp` spends idle credits above 2600.
- **Creep (`creeping`)** from 30 Tanks at ~41% of the way, 118 tiles from the enemy base; from 12 or 22 it lost to the
  boss. `team_hold_sec` 1150, `hold_sec` 1450. That build: boss 52.3% (1v1), 48.9% (2v2); prev1 57.4% (2v2).
- Teams: 8 outposts and `TEAM_SCREEN` 14; in 1v1 the extra Infantry cost early Tanks.

## Round 17 lessons
- `lies_in_wait` (hold until `strike_edge`), 1v1 pincer (60% / 40% at two posts 92 tiles out): 35.6 -> 63.4% vs
  the old boss in 1v1. Teams storm unseen guns only at half of `storm_odds` while waiting.

## Carried over from Round 16
- **Identity:** three Engineers (1v1) that find Derricks themselves, Factory ~160-185s, small Infantry
  screen, Tanks that win the first fight near home, then one superior wave straight at the base.
- **Why outposts:** the territory score is our share of BOTH sides' presence, so while both armies wait at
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

## Round 16 lessons
- 2v2 vs carbon_med 46.8 -> 64.6% (outposts, two fronts, wreck crews, following the teammate; bundled).
- REVERTED: flanking only over open ground. Wreck crews did not visibly raise scrap: whoever holds the
  field gets it.
- `trace` defaults to 18 min (`--help`): pass `--max-mins 25`.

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
- 1v1 on desert and farmland is still 40% vs neon_high (alpine 75%): our 192-map line is only ~28% of the way.
- We trained 57 Infantry per game to neon_high's 25: find out where they die, and buy Tanks instead.
- Go forward in 2v2 as well when rival Tanks take the midfield early.
- More spies that arrive: two at once from both sides, or behind a wave. Strike right after a good salvo: kills
  that nobody sees are not booked, so `strike_edge` misses them.
- Unspent credits at the 1v1 supply cap (up to 9000) are still large on desert maps.
