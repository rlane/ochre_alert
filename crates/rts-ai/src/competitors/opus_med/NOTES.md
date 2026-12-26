## Module Map
- `mod.rs` — entrypoint and call order; `think_observation`, APM-drop `roll_back`
- `genes.rs` — the 12 evolvable constants (12 is the maximum); `Params` (`genome.json` is tool-written)
- `memory.rs` — sightings, kill/loss booking; `refresh`, `track_enemies`, `enemy_army_prior`, `falls_back`, `issue`
- `waves.rs` — attack timing; `update_wave`, `launch_need`, `break_off`, `lies_in_wait`, `should_launch`, `ping_wave`
- `targets.rs` — group objectives; `pick_ground_combat_target`, `pick_exploration_target`, `drop_settled`
- `planner.rs` — buildings and queues; `desired_next_building`, `find_build_site`, `plan_production`, `queue_heavy`, `queue_barracks`
- `engineers.rs` — Engineer jobs; `micro_engineers`, `construct`, `flee`, `capture_derrick`, `salvage`
- `derricks.rs` — Derrick choice, escorted raids on the enemy half (1v1); `pick_derrick`, `open_derricks`, `raid_site`, `escort_raid`
- `infantry.rs` — per-soldier rules; `assign`, `wants_to_dig`, `screen_post`, `enter_house`, `pick_shot`, `screen_armor`
- `tanks.rs` — per-Tank rules; `micro_tanks`, `evade`, `duel`, `shell_buildings`, `advance`, `form_up`
- `flank.rs` — side road for one of two team waves, two-wing pincer of a lone player; `wing_point`, `ally_lags`, `update_pincer`, `pincer_post`
- `guns.rs` — charge at cannons heard in the fog; `hear_guns`, `storm_guns`
- `barrage.rs` — artillery on parked armies; `call_barrage`, `shell_camp` (idle credits), `war_chest`
- `spy.rs` — hidden lookout beside the enemy camp, covered route by Dijkstra; `micro_spy`, `covert_route`, `their_camp`
- `pickets.rs` — two hidden spotters ahead of the gun line, outposts at the midline (8 in teams, 4 in duels nobody contests); `micro_pickets`, `hiding_place`, `release_outposts`
- `scout.rs` — early Derrick search by Infantry and Engineers; `scout_home_half`, `scout_with_engineer`, `next_goal`
- `support.rs` — Factory repairs, also for hurt Tanks far out at the front; `dock_tanks`, `shield_docking`
- `orders.rs` — command constructors, `OrderDedupe`, `command_priority`
- `geom.rs` — distances, filters, `siege_arc_point`, `blast_zone`
- `thoughts.rs` — what the bot says about its strategy (reads state only, playbook 2c); `Mind::reflect`, `LINES`

## Round 21 (current state; `hof:prev1` = our own Round 20 code, so 50% means no change)
  | build | opponent | score (W-L-TO) |
  | :-- | :-- | :--: |
  | parked Tanks hop to turn their front to the guns (REVERTED) | prev1 1v1, 128 | 45.0% (42-55-31) |
  | smaller screen before Tank 5, no first march while more rival Tanks are known | prev1 1v1, 256 | 51.4% (99-96-61) |
  | + Infantry 23 tiles ahead of the Tanks instead of 14 (REVERTED) | prev1 1v1, 256 | 50.7% (98-96-62) |
  | Factory before Barracks, 3 Tanks raid at 160s (REVERTED) | prev1 1v1, 128 | 18.4% (13-91-24) |
  | **+ hurt Tanks at the midfield drive home for repair** | prev1 1v1, 256 | **66.7%** (143-60-53) |
  | + the same for waves and teams (shipped) | prev1 2v2, 128 | 55.3% (24-11-93) |
  | + `team_hold_sec` 1150 -> 950 (REVERTED) | prev1 2v2, 128 | 46.5% (11-21-96) |
  | shipped | carbon 1v1, 128 | 55.5% (62-45-21) |
- **Why repair works:** docking reached only 50 tiles, but the duel army stands ~100 tiles out, so no front Tank was
  ever repaired. A full repair costs 18% of a new Tank.
- **Hull facing hardly matters:** the side/rear share stayed at 55%. Missed shells count by where they land.
- **The rush** beat carbon in 2 of 2 traces, then failed: 8 dug-in Infantry stop it. Never trust two traces.
- **Unmeasured:** shipped 1v1 against prev1 (waves got repair after the 66.7% run), and boss and exploiters by eval.
  One trace each: 4 of 4 boss duels timed out with fewer Tanks than the boss (17-32, 6-32, 5-21, 1-25).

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
- R13: scouting Engineers, `storm_guns`, `falls_back`; teams save for a 2nd Factory from Tank 4 on.
- R12: accurate kill booking needs higher launch margins; no Derrick detours for waves.
- R11: pickets, no ruin shelling, no kiting in Tank duels. R10: `screen_hold` is 1v1 only.
- REJECTED: idle reserve raiding Derricks (R6), rush all-in, no regrouping near known enemies (R12).

## Ideas for Next Round
- Tune the repair runs: `FRONT_HP` (0.5) and `FRONT_R` (150) are guesses and could be genes; a forward second Factory.
- 2v2 times out in 93 of 128 games. Teams sit at home with 60+ Tanks from ~1000s: find a gain that is not an early march.
- Boss: we survive to the end but far behind on Tanks. Spend APM (40 of 80) on Derricks or its Engineers.
- We lose 82 units per duel to carbon's 58, mostly Infantry: find out where they die.
