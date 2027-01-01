## Module Map
- `mod.rs` — entrypoint and call order; `think_observation`, APM-drop `roll_back`
- `genes.rs` — the 12 evolvable constants (12 is the maximum); `Params` (`genome.json` is tool-written)
- `memory.rs` — sightings, kill/loss booking; `refresh`, `track_enemies`, `enemy_army_prior`, `falls_back`, `issue`
- `waves.rs` — attack timing; `update_wave`, `launch_need`, `break_off`, `lies_in_wait`, `should_launch`, `ping_wave`
- `plans.rs` — the three plans; `Playbook` (`mem.playbook`), `PLANS`
- `openings.rs` — buildings and queues of `siege` and `airstrike` until their Factory stands; `next_building`, `queue_opening`, `RAID_GUARD`, `VANGUARD`
- `rush.rs` — defence of `gunline` against early Infantry; `watch_rush`, `guards_wanted`, `guard_post`
- `siege.rs` — marches, trenches, storm and houses of both new plans; `micro_siege`, `besiege`, `draw_rifles`, `side_road`, `overmatched`, `pull_back` (airstrike)
- `targets.rs` — group objectives; `pick_ground_combat_target`, `pick_exploration_target`, `drop_settled`
- `planner.rs` — buildings and queues; `desired_next_building`, `find_build_site`, `plan_production`, `flies_first`, `queue_helicopters`, `queue_heavy`, `queue_barracks`
- `engineers.rs` — Engineer jobs; `micro_engineers`, `construct`, `flee`, `flee_air`, `capture_derrick`, `salvage`
- `derricks.rs` — Derrick choice, escorted raids on the enemy half (1v1); `pick_derrick`, `open_derricks`, `raid_site`, `escort_raid`
- `infantry.rs` — per-soldier rules; `assign`, `wants_to_dig`, `screen_post`, `enter_house`, `pick_shot`, `screen_armor`
- `tanks.rs` — per-Tank rules; `micro_tanks`, `evade`, `duel`, `shell_buildings`, `advance`, `form_up`
- `flank.rs` — side road for one of two team waves, two-wing pincer of a lone player; `wing_point`, `ally_lags`, `update_pincer`, `pincer_post`
- `guns.rs` — charge at cannons heard in the fog; `hear_guns`, `storm_guns`
- `barrage.rs` — artillery on dug-in Infantry and parked armies; `shell_trenches`, `call_barrage`, `shell_camp` (idle credits), `war_chest`, `affordable`
- `helicopters.rs` — air strikes from spots few Bazookas reach, reloads; `micro_helicopters`, `pick_strike`, `outflown`, `grounded`, `flak`, `patrol_spot` (airstrike)
- `spy.rs` — hidden lookout beside the enemy camp, covered route by Dijkstra; `micro_spy`, `covert_route`, `their_camp`
- `pickets.rs` — two hidden spotters ahead of the gun line, outposts at the midline (8 in teams, 4 in duels nobody contests); `micro_pickets`, `hiding_place`, `release_outposts`
- `scout.rs` — early Derrick search by Infantry and Engineers; `scout_home_half`, `scout_with_engineer`, `next_goal`
- `support.rs` — Factory repairs, also for hurt Tanks far out at the front; `dock_tanks`, `shield_docking`
- `orders.rs` — command constructors, `OrderDedupe`, `command_priority`
- `geom.rs` — distances, filters, `siege_arc_point`, `blast_zone`
- `thoughts.rs` — what the bot says about its strategy (reads state only, playbook 2c); `Mind::reflect`, `LINES`

## Round 37: `siege` keeps training while it wins
- **Kept (1v1):** `winning` (siege.rs, 1.5x the defenders at their buildings) suspends saving for the Factory, and after `FACTORY_DUE`
  losses are replaced up to `SIEGE_GUARD` (18) first. **Kept (both modes):** the storm weighs everybody at the front (partner,
  Tanks), not only our own crew, and starts at 2.2x instead of 3x.
- Paired `ab` of `siege`, `screen`, carbon, flanker, ambush: 1v1 43.9 -> 50.0 (+6.1 +/- 5.4), 2v2 29.2 -> 27.1 (-2.1 +/- 3.6), timeouts 22 -> 20.
- Same build against prev1 and sonnet, both modes: 47.0 -> 48.6 (+1.6 +/- 3.5); sonnet up (+12, +6), **prev1 down (-6, -6)**. All
  160 games: about +2, inside the noise. Kept as a small gain, not a proven one.
- **Tried and dropped, all 2v2, same opponents (baseline 29.2):** replacing losses before the Factory also in teams 23.3; `pull_back` for
  `siege` 18.8; one partner pays for the Factory right after the march, the other replaces losses 16.8; both pay right after
  the march 16.8 (-25 against flanker each). So in teams **4:00 for both Factories stays**, and the money that waits then is their price.
- `final-check` passed: gunline 55.4, siege 34.5, airstrike 48.6; whole bot 39.3 -> 39.3 (-0.1 +/- 2.2). Tune with flanker and ambush too.
- 2v2 problem that is left: in seed 105 (flanker) 43 soldiers leave at 133s and 20 are left at 180s, for ~13 kills. Fix how they arrive.

## Round 36: `airstrike` crews walk home from soldier crowds (2v2 only)
- **Kept:** `overmatched` / `pull_back` (siege.rs): a crew facing 1.3x its strength in Infantry goes home and marches again with `CREW`
  (22). 2v2 `screen`, 5 opponents, 80 games: 29.0 -> 31.5 (+2.4, inside the noise), timeouts 16 -> 13. prev1 +12.5, prev2 and
  carbon +6.2, flanker -0.6, **ambush -12.3 (watch it)**. Counting Tanks too: flanker -7, ambush -19. Trenches stand up to Tanks.
- **Kept (waves.rs):** a team's wave is no longer "depleted" while it wins where it stands (gunline 2v2 28.6 -> 31.6 +/- 3.1);
  a follower no longer launches a wave that `break_off` recalls 5s later; `leads_by` ends the wait of `gunline` at 1.3x from 450s on
  (**no measurable effect**: 0.0, `enemy_army_prior` hardly ever admits a lead, so the real brake is the prior).
- `final-check`: whole bot 33.3 -> 40.9 (+7.7 +/- 4.0), all of it in 2v2 against prev1 (7.5 -> 38.1); 1v1 unchanged, timeouts 19 -> 13.
- The compute lock is shared by all bots: run `ab` in the background (5 minutes, mostly waiting). A killed `ab` still costs its games.

## Round 35: `siege` and `airstrike` are different plans again
- **`siege`** gathers `FIRST_CROWD` (24) soldiers before its first march (~165s, was 13 at ~90s) and pays for the Factory at
  `CROWD` (30) soldiers or from `FACTORY_DUE` (4:00) on. **`airstrike`** keeps its early march of 13.
- **Both:** the price of the Factory is no longer held back while it is being built (Barracks idled for 40s);
  `airstrike` only keeps `TANK_MONEY`.
- **Lookalike numbers, both modes, carbon** (1.0 = noticeable, two needed): buildings 3.4, army 1.2, first attack 1.9 (before: 2.1, 0.5, 0.9).
- **Strength:** siege 1v1 (prev1, flanker) 44.0 -> 47.1 (+3.1 +/- 8.3), airstrike 40.6 -> 40.6. `final-check` passed: gunline 65.8,
  siege 37.8, airstrike 46.9; whole bot 34.7 -> 37.8 (+3.1 +/- 3.8; 1v1 -5.8 +/- 4.0, 2v2 +11.9 +/- 6.0). prev1 and carbon were the same bot.
- **Timeouts NOT solved** (18 -> 18 of 64). `gunline` 2v2 against flanker: 5 of 6 traces time out. In seed 104 both waves turn back as
  "depleted" at 1021s with 14 Tanks to ~6, then wait with 22 to 11: `enemy_army_prior` misses kills in the fog and grows all match.
  Checking `depleted` against sightings, and launching on sightings after 2 minutes, did not help: 45.7 -> 44.0 (-1.7 +/- 1.6), 21 -> 21
  timeouts. The waves then really lose at the front: fix how they fight there, not when they leave.

## Round 34: `airstrike` is a new plan: vanguard, Factory, Helipad
- **What it does now:** 13 soldiers march at ~90s, Factory at 14 soldiers (~155-205s), first Tanks at 4:00-5:00, Helipad after 2 Tanks (`STRIKE_PAD_TANKS`).
  In teams the flyer's partner waits for `CREW` (22) soldiers. Old pad-first code (`flood`, `lands_again`, `flies`) is gone.
- Paired `ab`, `screen`: 1v1 (prev1, flanker) 34.6 -> 56.3 (+21.7 +/- 8.7). 2v2 (prev1, flanker, ambush) 14.9 -> 23.0 (+8.1 +/- 5.8)
  with the partner rule and `FOLLOW_ODDS` (a teammate who attacks is followed).
- `side_road`: the vanguard comes from the flank. `STRIKE_SCREEN` 8: Tanks before more Infantry.
- **Parked Tanks die to artillery:** in 2v2 traces against ambush 39 of 61 and 37 of 82 lost Tanks. `CAMP_SPACING` 8 (gunline, teams):
  37 -> 16 on seed 114. `gunline` 2v2 still level: 19.3 -> 21.3 (+2.0 +/- 5.5), **28 of 48 games time out: not solved.**
- `test` alone fails two shared restore tests: name all bots in its arguments (`test --with bot:neon_high,...,hof:prev1,exp:ambush`).

## Rounds 32 and 33
- **`RAID_GUARD`:** with 16 soldiers a raid no longer stops us from saving for the Factory (once held up for 20 minutes).

## Round 31 (new scoring): artillery on dug-in Infantry
- **Why waves failed:** 14 Tanks and 8 Helicopters could not enter a base with 48 dug-in soldiers (`sonnet_high#line`), and
  one lone barrage at t=1436s killed 23 of them. `shell_trenches` now shells any visible crowd of 8+ standing soldiers,
  at any time of the match, and `war_chest` saves for it from 11 (`BIG_NEST`) and 5 Tanks on.
- Kills by our own shells are booked (`mem.barrage`), so `enemy_army_prior` no longer overrates a shelled enemy.
- **`LAST_CALL` (1050s):** from then on a wave leaves at even strength and is not recalled as "depleted".
- Paired `ab`, 1v1 `screen`, prev1 and sonnet_high: airstrike 24 -> 45 (+21.4 +/- 7.1), gunline 37 -> 45 (+8.4 +/- 7.7).
  2v2: gunline 34 -> 53 (+18.1 +/- 7.6; also `team_hold_sec` 720 instead of 1150), airstrike 23 -> 25 (+2.3 +/- 5.2, level).

## Round 26: Factory first in 1v1, Tanks before Infantry
- **1v1 opening:** Barracks, Factory (~135s start since Round 29), Helipad only at 7 Tanks (`SOLO_PAD_TANKS`).

## Carried over from Rounds 16-23
- **Identity:** three Engineers (1v1) that find Derricks themselves, Factory ~140s, small Infantry
  screen, Tanks that win the first fight near home, then one superior wave straight at the base.
- **Why outposts:** the territory score is our share of BOTH sides' presence, so while both armies wait at
  home a few Infantry at the midline take most of it (320 vs 92 cr in traces; it was 0 vs 95). The old
  pickets stand at ~25% of the way, which scores nothing. Outposts hide in forest or crops on HoldFire.

## Ideas for Next Round
- Correct `enemy_army_prior` when a wave sees their whole base: it grows all match (175 against a real 70 at 1400s).
- `gunline` in 2v2: both armies are even from 900s on. Try artillery on THEIR parked Tanks right before a wave.
- Hidden pickets for `airstrike` and `siege` once they have Tanks: only `gunline` has spotters for the 60-tile cannons.
- Distances that still assume 48-tile cannons: `tanks.rs` (47, 48), `infantry.rs` (`screen_armor`), `TANK_STANDOFF` 38.
