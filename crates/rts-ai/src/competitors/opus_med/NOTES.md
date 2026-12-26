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
- `support.rs` — Factory repairs; `dock_tanks`, `shield_docking`
- `orders.rs` — command constructors, `OrderDedupe`, `command_priority`
- `geom.rs` — distances, filters, `siege_arc_point`, `blast_zone`
- `thoughts.rs` — what the bot says about its strategy (reads state only, playbook 2c); `Mind::reflect`, `LINES`

## Round 20 (current state; every eval is `fast` = 128 games; `hof:prev1` = neon_high)
  | build | opponent | score (W-L-TO) |
  | :-- | :-- | :--: |
  | Round 19 | prev1 1v1 | 28.1% (35-89-4) |
  | no walk back to the midfield when outmatched, more early Infantry, third Derrick found | prev1 1v1 | 29.8% (34-79-15) |
  | + all Infantry dug in, `SCREEN_LEAD` ahead of the creeping Tanks | prev1 1v1 | **53.2%** (63-49-16) |
  | + escorted Derrick raids | prev1 1v1 | 52.4% (64-54-10): no gain, Derricks now level |
  | teams contest the midfield like duels (REVERTED) | prev1 2v2 | 22.6% (19-74-35) |
  | teams wait at home, fewer Engineers (shipped) | prev1 2v2 | 38.4% (38-53-37) |
  | shipped | prev2 1v1 | **62.4%** (42-15-71) |
  | shipped | boss 1v1 | 32.6% (39-81-8) |
- **Why it worked:** a shell kills a standing soldier, a dug-in one takes ~0.1x. 35% of the screen stood in the open among
  the Tanks, and whoever had dug in at home never followed the army forward.
- **`outmatched`:** beaten armies used to walk back out in threes and die to 10-15 Tanks. They rebuild at home now.
- **`scouts_needed`:** each half has at least 3 Derricks (4 at 320). We stopped at 2 on 192 maps: Factory 16s late.
- **`raid_site`:** the twin of our own Derrick; two soldiers go first, an Engineer follows once it is in sight.
- REVERTED (8 traces each, 2v2): `TEAM_SCREEN` 8 (1-5-2); no outposts once rival Tanks are out (1-5-2 vs 1-2-5).
- **Unmeasured:** 2v2 against prev2, boss and exploiters; 1v1 against the exploiters, carbon and sonnet. No 2v2
  baseline was run on `fast`, so 38.4% cannot be compared with the Round 19 build.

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
- 2v2 is the weak spot: 121 Infantry and 53 Tanks trained per game to neon_high's 49 and 76. Find where they die;
  outposts are worth keeping, but maybe replace them less often.
- Seeds 105 (192 map) and 101 still lose the first Tank battle at 300-450s: charge later, or only with the screen up.
- Farmland is the worst map in 1v1 (46% prev1, 20% boss).
- Neon lands twice our spotter-assisted hits (285 to 143 per duel): more hidden lookouts beside the gun line.
