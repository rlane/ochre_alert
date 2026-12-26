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

## Round 24: 2v2 against neon_high, ten variants measured, none kept (bot code = Round 23)
- **How we lose (seed 109, `trace --interval 8`):** not by marching out. neon's Infantry stand forward and its Tanks
  shell our army parked at home from 48 tiles; ours sees 30 (spotter hits 922 vs 311). New Tanks die one by one.
- All 2v2, paired `ab` against Round 23. neon_high on `check` (32 games, base 33.9%); others on `screen` (16 each).
  **`screen` flatters us against neon (72.8%): use `check`.**
  | idea | neon_high | others |
  | :-- | :--: | :-- |
  | Helipad at 7 Tanks, not 3 | -12.5 +/- 6.8 | |
  | Helipad at 1 Tank | -1.7 +/- 6.4 | |
  | Save for the next Tank before more Infantry (to 7 Tanks) | -4.7 +/- 4.7 | |
  | No wave while lookouts count more Tanks than the team has | 0.0, never triggered | |
  | Teams contest the midfield unless outnumbered | -8.9 +/- 7.5 | |
  | Infantry dug in 24 tiles ahead of the waiting Tanks | **+8.9 +/- 5.4** | carbon -11.2, ambush -9.8, boss +2.4 |
  | the same, only once besieged by as many Tanks as ours | -8.5 +/- 6.0 | carbon +3.2, ambush -2.7, boss +1.1 |
  | the same, until 450s, longer if besieged by then | +8.9 +/- 5.4 | carbon -9.6, ambush -15.1, boss -1.9 |
- The first and third together gave 10 vs 10 Tanks at 300s instead of 7 vs 10 and still lost 11.0 +/- 6.0 (neon and
  boss, `screen`). More Tanks at 300s is not the fix. A lead of 34 tiles: +2.3; screen plus saving for Tanks: -5.8.

## Round 23 (current state): Tanks make room for Helicopters
- A Factory that never stops costs 25 cr/s and income is ~22, so no second Helicopter was ever paid for.
  Now Tanks wait for one at 3 Tanks per living Helicopter (`TANKS_PER_HELI`), and in teams also for the Helipad.
- **1v1 opening:** Barracks, Helipad (~105s), one Helicopter, Factory (~250s). **Teams:** both build the Factory
  first; the lower player id adds the Helipad at 3 Tanks (`PAD_TANKS`).
- Paired `ab` against the Round 22 code (`screen`, 16 games per cell, SE 5-10 points), 1v1 and 2v2: neon 67 -> 91%,
  74 -> 85%; boss 61 -> 81%, 57 -> 56%; ambush 27 -> 42%, 41 -> 58%; sonnet 72 -> 94%, 65 -> 77%; carbon 94 -> 87%, 63 -> 68%.
- **Earlier 1v1 Factory, three tries (48 games each: prev1, boss, ambush; base 51.5%, kept version 71.5%), all REVERTED:**
  - Factory first, Helipad at 3 Tanks but never paid for: 43.0% (ambush 60%, boss 19%).
  - Helipad, then Factory before the Helicopter: 33.1%.
  - Factory first, Tanks wait for the Helipad: 63.7%. Close; it lost all 4 neon/boss games on seed 111 (urban_desert 256).

## Round 22 lessons
- Strikes start only where remembered Infantry (25s) does not reach: none for 1-2 Helicopters, up to n/2 from 3 on.
- `CONTEST_TANKS` 3 -> 7 (three Tanks walked into ten; sonnet 63 -> 85%).
- REVERTED: waiting for 3 living Helicopters before a Factory; both teammates flying (2v2); Infantry float 1800.
- Teams no longer save for a second Factory from Tank 4 on: income hardly feeds one.

## Round 21 lessons
- Hurt Tanks at the midfield drive home for repair: 51 -> 67% against our Round 20 code; docking reached only 50 tiles.
- REVERTED: hopping to turn the front to the guns (45%); Factory before Barracks rush (18%); `team_hold_sec` 950 (47%).

## Round 20 lessons
- All Infantry dug in ahead of the creeping Tanks: 29.8 -> 53.2% vs neon_high. A dug-in soldier takes ~0.1x from shells.
- Never trust two traces: a rush won 2 of 2, then lost 91 of 128 (R21).
- `outmatched`: beaten armies rebuild at home instead of walking back out in threes.
- REVERTED: teams contest the midfield (22.6%); `TEAM_SCREEN` 8; no outposts once rival Tanks are out.

## Round 18-19 lessons
- `contested` takes the forward line; at 360s it goes home unless rival Tanks came out (`armor_met`).
  REVERTED: giving ground when shelled (21.8%), contesting from 2 Tanks (27.0%), creeping from 12 or 22 Tanks.
- Spy + salvo: Tanks have no armor against artillery. `shell_camp` spends credits above 2600.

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
- **`closing` (1425-1500s):** the reserve goes to the edge of the midfield.

## Older rounds (condensed)
- R16: outposts, two fronts and following the teammate: 2v2 carbon 46.8 -> 64.6%. `trace` stops at 18 min: pass `--max-mins 25`.
- R12-13: scouting Engineers, `storm_guns`, `falls_back`; accurate kill booking needs higher launch margins.
- REJECTED: flanking only over open ground, idle reserve raiding Derricks, rush all-in, kiting in Tank duels.

## Ideas for Next Round
- The forward screen helps only against neon, and must stand before it arrives. Find an early sign of a forward gun
  line (Tanks at the midfield by ~200s), or make its lead a gene and let `evolve` weigh the field.
- Not tried: hunt the forward spotters (Helicopter chin guns, a Tank pair), or smoke on their line of sight.
- 2v2 against the exploiters still times out at ~0.5: collect more scrap (3300 vs 6475 cr in a trace) or strike earlier.
- 1v1 opening by map size; make `TANKS_PER_HELI` and `PAD_TANKS` genes.
