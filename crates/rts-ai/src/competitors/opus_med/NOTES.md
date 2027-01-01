## Module Map
- `mod.rs` — entrypoint and call order; `think_observation`, APM-drop `roll_back`
- `genes.rs` — the 12 evolvable constants (12 is the maximum); `Params` (`genome.json` is tool-written)
- `memory.rs` — sightings, kill/loss booking; `refresh`, `track_enemies`, `enemy_army_prior`, `falls_back`, `issue`
- `waves.rs` — attack timing; `update_wave`, `launch_need`, `break_off`, `lies_in_wait`, `should_launch`, `ping_wave`
- `plans.rs` — the three plans; `Playbook` (`mem.playbook`), `PLANS`
- `openings.rs` — buildings and queues of `siege` and `airstrike` until their Factory stands; `next_building`, `queue_opening`, `RAID_GUARD`, `VANGUARD`
- `rush.rs` — defence of `gunline` against early Infantry; `watch_rush`, `guards_wanted`, `guard_post`
- `siege.rs` — marches, trenches, storm and houses of both new plans; `micro_siege`, `besiege`, `draw_rifles`, `side_road` (airstrike)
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

## Round 34: `airstrike` is a new plan: vanguard, Factory, Helipad
- **What it does now:** 13 soldiers march at ~90s, Factory at 14 soldiers (~155-205s), first Tanks at 4:00-5:00, Helipad after 2 Tanks (`STRIKE_PAD_TANKS`).
  In teams the flyer's partner waits for `CREW` (22) soldiers. Old pad-first code (`flood`, `lands_again`, `flies`) is gone.
- Paired `ab`, `screen`: 1v1 (prev1, flanker) 34.6 -> 56.3 (+21.7 +/- 8.7). 2v2 (prev1, flanker, ambush) 14.9 -> 23.0 (+8.1 +/- 5.8)
  with the partner rule and `FOLLOW_ODDS` (a teammate who attacks is followed).
- **`final-check` FAILED (used up):** strength fine (gunline 69.0, siege 40.6, airstrike 43.8 against carbon; 12.8 last round), but
  `airstrike` and `siege` were lookalikes: only the Factory time differed. Part 2 (regression) never ran.
- **Added after it, strength NOT measured:** `side_road` (vanguard comes from the flank), `STRIKE_SCREEN` 8 (Tanks before more
  Infantry), `siege` Factory at 26 soldiers instead of 22. Six pairs of traces with the gate's formula: Factory 1.31 and
  first attack 1.49 times noticeable, so probably different. **Run `plans` first next round.**
- **Parked Tanks die to artillery:** in 2v2 traces against ambush 39 of 61 and 37 of 82 lost Tanks. `CAMP_SPACING` 8 (gunline, teams):
  37 -> 16 on seed 114. `gunline` 2v2 still level: 19.3 -> 21.3 (+2.0 +/- 5.5), **28 of 48 games time out: not solved.**
- **Tried and dropped:** Factory first without a march (12.5 against ambush, looks like gunline); all-in waves every 2 minutes from
  960s (gunline 21.1, no fewer timeouts); Helipad after 1 Tank with reserved money for both players (43.8 -> 31.2).
- `test` alone fails two shared restore tests: name all bots in its arguments (`test --with bot:neon_high,...,hof:prev1,exp:ambush`).

## Round 33 (60-tile cannons, new spotting rules)
- **`RAID_GUARD`:** with 16 soldiers a raid no longer stops us from saving for the Factory (once it held it up for 20 minutes).
- **`siege`:** `draw_rifles` stays: without it 40.9 -> 37.8 (-3.1 +/- 3.1).

## Numbers from Round 32 and earlier were measured with 48-tile cannons and the old spotting rules

## Round 32: rifles in the trenches; Tanks for the flyer's partner
- **`siege`:** near a building soldiers take out Bazookas and cannot hit Infantry. `draw_rifles` (siege.rs) orders 2+ of them
  to shoot a soldier in rifle range: rifles are back in 0.45s and nobody leaves the trench.
  1v1, `screen`, prev1, neon, sonnet: 51.2 -> 59.5 (+8.3 +/- 5.0).

## Round 31 (new scoring): artillery on dug-in Infantry
- **Why waves failed:** 14 Tanks and 8 Helicopters could not enter a base with 48 dug-in soldiers (`sonnet_high#line`), and
  one lone barrage at t=1436s killed 23 of them. `shell_trenches` now shells any visible crowd of 8+ standing soldiers,
  at any time of the match, and `war_chest` saves for it from 11 (`BIG_NEST`) and 5 Tanks on.
- Kills by our own shells are booked (`mem.barrage`), so `enemy_army_prior` no longer overrates a shelled enemy.
- **`LAST_CALL` (1050s):** from then on a wave leaves at even strength and is not recalled as "depleted".
- Paired `ab`, 1v1 `screen`, prev1 and sonnet_high: airstrike 24 -> 45 (+21.4 +/- 7.1), gunline 37 -> 45 (+8.4 +/- 7.7).
  2v2: gunline 34 -> 53 (+18.1 +/- 7.6; also `team_hold_sec` 720 instead of 1150), airstrike 23 -> 25 (+2.3 +/- 5.2, level).
- **Tried and reverted:** `hold_sec` 660 with `strike_edge` 14; airstrike on foot after a broken rush;
  no recall of a "depleted" wave; saving for nests of 8 already (prev1 -6 +/- 10).

## Round 29: a shared defence against rushes (`rush.rs`); `siege` never uses it
- 8 soldiers before saving, a lookout halfway from 5 soldiers on, 12-16 guards dug in 14 tiles in front of the threatened
  building, artillery on 5+ dug-in soldiers. `gunline` strikes back with 2+ Tanks once `rush.broken`.

## Round 26: Factory first in 1v1, Tanks before Infantry
- **1v1 opening:** Barracks, Factory (~135s start since Round 29), Helipad only at 7 Tanks (`SOLO_PAD_TANKS`).
- **`queue_heavy` reserves the next Tank's price even while one is in training** (both modes). Before, Infantry took
  that money: 9 Infantry and 1 Tank at t=180s against neon's 4 and 2.
- **No even charges (1v1, `CHARGE_EDGE`):** a waiting army storms unseen guns only with 1.2x the Tanks that the prior
  gives the rival. On seed 109 a 7 vs 7 army charged "2 guns" at t=291s and lost 5 Tanks for none.

## Carried over from Rounds 16-23
- **Identity:** three Engineers (1v1) that find Derricks themselves, Factory ~140s, small Infantry
  screen, Tanks that win the first fight near home, then one superior wave straight at the base.
- **Why outposts:** the territory score is our share of BOTH sides' presence, so while both armies wait at
  home a few Infantry at the midline take most of it (320 vs 92 cr in traces; it was 0 vs 95). The old
  pickets stand at ~25% of the way, which scores nothing. Outposts hide in forest or crops on HoldFire.

## Ideas for Next Round
- `gunline` in 2v2: both armies are even from 900s on. Try artillery on THEIR parked Tanks right before a wave.
- Hidden pickets for `airstrike` and `siege` once they have Tanks: only `gunline` has spotters for the 60-tile cannons.
- Distances that still assume 48-tile cannons: `tanks.rs` (47, 48), `infantry.rs` (`screen_armor`), `TANK_STANDOFF` 38.
