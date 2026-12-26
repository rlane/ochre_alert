## Module Map
- `mod.rs` — entrypoint and call order; `think_observation`, APM-drop `roll_back`
- `genes.rs` — the 12 evolvable constants (12 is the maximum); `Params` (`genome.json` is tool-written)
- `memory.rs` — sightings, kill/loss booking; `refresh`, `track_enemies`, `enemy_army_prior`, `falls_back`, `issue`
- `waves.rs` — attack timing; `update_wave`, `launch_need`, `break_off`, `lies_in_wait`, `should_launch`, `ping_wave`
- `targets.rs` — group objectives; `pick_ground_combat_target`, `pick_exploration_target`, `drop_settled`
- `planner.rs` — buildings and queues; `desired_next_building`, `find_build_site`, `plan_production`, `flies_first`, `queue_helicopters`, `queue_heavy`, `queue_barracks`
- `engineers.rs` — Engineer jobs; `micro_engineers`, `construct`, `flee`, `capture_derrick`, `salvage`
- `derricks.rs` — Derrick choice, escorted raids on the enemy half (1v1); `pick_derrick`, `open_derricks`, `raid_site`, `escort_raid`
- `infantry.rs` — per-soldier rules; `assign`, `wants_to_dig`, `screen_post`, `enter_house`, `pick_shot`, `screen_armor`
- `tanks.rs` — per-Tank rules; `micro_tanks`, `evade`, `duel`, `shell_buildings`, `advance`, `form_up`
- `flank.rs` — side road for one of two team waves, two-wing pincer of a lone player; `wing_point`, `ally_lags`, `update_pincer`, `pincer_post`
- `guns.rs` — charge at cannons heard in the fog; `hear_guns`, `storm_guns`
- `barrage.rs` — artillery on parked armies; `call_barrage`, `shell_camp` (idle credits), `war_chest`
- `helicopters.rs` — air strikes from spots few Bazookas reach, reloads; `micro_helicopters`, `pick_strike`, `flak`
- `spy.rs` — hidden lookout beside the enemy camp, covered route by Dijkstra; `micro_spy`, `covert_route`, `their_camp`
- `pickets.rs` — two hidden spotters ahead of the gun line, outposts at the midline (8 in teams, 4 in duels nobody contests); `micro_pickets`, `hiding_place`, `release_outposts`
- `scout.rs` — early Derrick search by Infantry and Engineers; `scout_home_half`, `scout_with_engineer`, `next_goal`
- `support.rs` — Factory repairs, also for hurt Tanks far out at the front; `dock_tanks`, `shield_docking`
- `orders.rs` — command constructors, `OrderDedupe`, `command_priority`
- `geom.rs` — distances, filters, `siege_arc_point`, `blast_zone`
- `thoughts.rs` — what the bot says about its strategy (reads state only, playbook 2c); `Mind::reflect`, `LINES`

## Round 23 (current state): Tanks make room for Helicopters
- A Factory that never stops costs 25 cr/s and income is ~22, so no second Helicopter was ever paid for.
  Now Tanks wait for one at 3 Tanks per living Helicopter (`TANKS_PER_HELI`), and in teams also for the Helipad.
- **1v1 opening:** Barracks, Helipad (~105s), one Helicopter, Factory (~250s). **Teams:** both build the Factory
  first; the lower player id adds the Helipad at 3 Tanks (`PAD_TANKS`).
- Paired `ab` against the Round 22 code (`screen`, 16 games per cell, SE 5-10 points; base -> new):
  | opponent | 1v1 | 2v2 |
  | :-- | :--: | :--: |
  | hof:prev1 (neon) | 67 -> 91% | 74 -> 85% |
  | hof:boss | 61 -> 81% | 57 -> 56% |
  | exp:ambush | 27 -> 42% | 41 -> 58% |
  | exp:flanker | 39 -> 43% | 47 -> 47% |
  | carbon_med | 94 -> 87% | 63 -> 68% |
  | sonnet_high | 72 -> 94% | 65 -> 77% |
- **Earlier 1v1 Factory, three tries (48 games each: prev1, boss, ambush; base 51.5%, kept version 71.5%), all REVERTED:**
  - Factory first, Helipad at 3 Tanks but never paid for: 43.0% (ambush 60%, boss 19%).
  - Helipad, then Factory before the Helicopter: 33.1%.
  - Factory first, Tanks wait for the Helipad: 63.7%. Close; it lost all 4 neon/boss games on seed 111 (urban_desert 256).
- 4 Tanks per Helicopter was too rare to matter against neon (55.9%).

## Round 22 lessons
- Strikes start only where remembered Infantry (25s) does not reach: none for 1-2 Helicopters, up to n/2 from 3 on.
- `CONTEST_TANKS` 3 -> 7 (three Tanks walked into ten; sonnet 63 -> 85%).
- REVERTED: waiting for 3 living Helicopters before a Factory; both teammates flying (2v2); Infantry float 1800.
- Teams no longer save for a second Factory from Tank 4 on: income hardly feeds one.

## Round 21 lessons
- Hurt Tanks at the midfield drive home for repair: 51 -> 67% against our Round 20 code; docking reached only 50 tiles.
- REVERTED: hopping to turn the front to the guns (45%); Factory before Barracks rush (18%); `team_hold_sec` 950 (47%).
- Never trust two traces: the rush won 2 of 2 and then lost 91 of 128.

## Round 20 lessons
- All Infantry dug in ahead of the creeping Tanks: 29.8 -> 53.2% vs neon_high. A dug-in soldier takes ~0.1x from shells.
- `outmatched`: beaten armies rebuild at home instead of walking back out in threes.
- Escorted Derrick raids: no gain, Derricks level. `scouts_needed`: each half has at least 3 Derricks (4 at 320).
- REVERTED: teams contest the midfield (22.6%); `TEAM_SCREEN` 8; no outposts once rival Tanks are out.

## Round 18-19 lessons
- R19: `contested` takes the forward line from 3 Tanks on; at 360s it goes home unless rival Tanks came out (`armor_met`).
  Giving ground when shelled: 21.8% (REVERTED). Contesting from 2 Tanks: 27.0% (REVERTED).
- Spy + salvo: Tanks have no armor against artillery; most spies die on the way. `shell_camp` spends credits above 2600.
- Creep from 30 Tanks at ~41% of the way; from 12 or 22 it lost to the old boss.
- `lies_in_wait` + 1v1 pincer (R17): 35.6 -> 63.4% vs the old boss.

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

## Older rounds (condensed)
- R13: scouting Engineers, `storm_guns`, `falls_back`.
- R12: accurate kill booking needs higher launch margins; no Derrick detours for waves.
- R11: pickets, no ruin shelling, no kiting in Tank duels. R10: `screen_hold` is 1v1 only.
- REJECTED: idle reserve raiding Derricks (R6), rush all-in, no regrouping near known enemies (R12).

## Ideas for Next Round
- 2v2 against the exploiters (our own code base) still times out in most games at ~0.5: collect more scrap in teams
  (3300 vs 6475 cr in a trace), or strike earlier. Neither was tested this round.
- 2v2 losses to neon and the boss sit on seed 111 (urban_desert 256) and 114 (farmland 192), before t=900s.
- Choose the 1v1 opening by map or by what the scouts see; make `TANKS_PER_HELI` and `PAD_TANKS` genes.
- No drops or smoke yet.
