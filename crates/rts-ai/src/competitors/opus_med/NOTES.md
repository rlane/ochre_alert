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
- `barrage.rs` — artillery on parked gun lines (teams only); `call_barrage`, `war_chest`
- `pickets.rs` — two dug-in spotters ahead of the home Tanks, four hidden outposts at the midline; `micro_pickets`, `hiding_place`
- `scout.rs` — early Derrick search by Infantry and Engineers; `scout_home_half`, `scout_with_engineer`, `next_goal`
- `support.rs` — Factory repairs; `dock_tanks`, `shield_docking`
- `orders.rs` — command constructors, `OrderDedupe`, `command_priority`
- `geom.rs` — distances, filters, `siege_arc_point`, `blast_zone`
- `thoughts.rs` — what the bot says about its strategy (reads state only, playbook 2c); `Mind::reflect`, `LINES`

## Round 17 (current state; all evals `fast` = 128 games unless noted)
- **Lie in wait (`lies_in_wait`):** no wave leaves before `hold_sec` / `team_hold_sec` unless we lead by
  `strike_edge` in destroyed power. The rival's wave breaks on our spotted line, then we strike back.
  The idea comes from `exp:ambush`, a fork of our R16 bot.
- **Pincer (1v1):** the counterattack used to arrive strung out (19 Tanks lost to 10). Now 60% / 40% gather
  at two posts 92 tiles from the enemy base, 0.7 rad apart, and close in when 80% are there, when 3 enemy
  Tanks are near a post, or after 75s. Beaten stragglers on the road there do not trigger it.
- **Outposts:** 4 per player instead of 2, `INF_SCREEN` 10 for everyone (was 8 in 1v1, 6 in teams).
- **Teams:** a waiting army storms unseen guns only at half of `storm_odds`.
- **Genes:** `hold_sec`, `team_hold_sec`, `strike_edge` replaced `divert_power`, `chest_tanks`, `tank_cap`
  (now constants at their evolved values).

  | step | opponent | mode | score (W-L-TO) | alpine / urban / farmland |
  | :-- | :-- | :--: | :--: | :--: |
  | baseline | boss | 1v1 | 35.6% (16-47-65) | 33 / 35 / 39 |
  | + hold | boss | 1v1 | 55.0% (42-25-61) | 42 / 59 / 65 |
  | + pincer | boss | 1v1 | 63.4% (51-14-63) | 53 / 70 / 68 |
  | + team hold 1000s (`mini`) | boss | 2v2 | 34.9% (6-20-38) | 42 / 38 / 24 |
  | + 4 outposts, storm rule (`mini`) | boss | 2v2 | 39.4% (5-14-45) | 36 / 44 / 39 |
  | same, team hold 600s (not shipped) | boss | 2v2 | 37.8% (12-37-79) | 43 / 41 / 29 |
  | shipped build | carbon_med | 1v1 | 76.8% (89-22-17) | 75 / 75 / 80 |
  | shipped build | carbon_med | 2v2 | 80.4% (83-5-40) | 73 / 90 / 79 |
- 1v1 vs the boss was last measured before the two extra outposts: the shipped build is unmeasured there.
- There is no 2v2 baseline against the boss, and the team hold (39.4 vs 37.8%) is within noise.
- Not tested: `exp:ambush`, `exp:flanker`, prev1.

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
- **2v2 vs the boss is the hole** (~38%, farmland worst): it wins on forward ground (1223 vs 848 cr) and
  spotter fire. Try outposts in houses, and barrages on its parked line.
- The 1v1 strike still ends early with a lead (7 vs 5 Tanks: "wave depleted"). Compare with what is
  seen, not with a share of the launch need.
- The pincer's ring, angle and wing share are constants and untuned.
