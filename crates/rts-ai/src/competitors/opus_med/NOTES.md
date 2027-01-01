## Module Map
- `mod.rs` — entrypoint and call order; `think_observation`, APM-drop `roll_back`
- `genes.rs` — the 12 evolvable constants (12 is the maximum); `Params` (`genome.json` is tool-written)
- `memory.rs` — sightings, kill/loss booking; `refresh`, `track_enemies`, `enemy_army_prior`, `falls_back`, `issue`
- `waves.rs` — attack timing; `update_wave`, `launch_need`, `break_off`, `lies_in_wait`, `should_launch`, `ping_wave`
- `plans.rs` — the three plans; `Playbook` (`mem.playbook`), `PLANS`
- `openings.rs` — buildings and queues of `siege` and `airstrike` until their Factory stands; `next_building`, `queue_opening`, `flies`, `RAID_GUARD`
- `rush.rs` — shared defence of `gunline` and `airstrike` against early Infantry; `watch_rush`, `guards_wanted`, `guard_post`
- `siege.rs` — marches, trenches, storm and houses of both new plans; `micro_siege`, `besiege`, `draw_rifles`, `lands_again`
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

## Round 33: what holds up the Factory (60-tile cannons, new spotting rules)
- **`RAID_GUARD` (all openings):** a raid used to cancel every saving. In 2v2 one Tank that kept coming back held the Factory up
  for 20 minutes (118 soldiers, 0 Tanks). With 16 soldiers we now save on. `airstrike` buys no shells before its Factory
  (`affordable`), and a flyer saves for it as soon as its first Helicopter is ordered.
- **Team flyer opens with a Barracks** and 6 guards, then the Helipad; alone with a pad it lost to a rush at 226s.
- Paired `ab`, `screen`: `airstrike` 2v2 (prev1, prev2, neon) 16.9 -> 22.9 (+6.1 +/- 8.1; neon 12 -> 50, prev2 32 -> 13);
  1v1, before the team changes (also exp:ambush), 45.7 -> 44.0 (-1.7 +/- 7.5: level). `siege` both modes 30.1 -> 31.6 (+1.4 +/- 1.6).
- **`final-check` FAILED its plans gate:** `airstrike` 12.8 against `carbon_med` (needs 30), gunline 66, siege 34.7. Its
  average Factory there is still at 7:01 (1v1 and 2v2): **the goal of 5:00 is missed.** Part 2 never ran;
  the same `ab` by hand (all plans, both modes, prev1 and prev2): 37.7 -> 33.0 (-4.7 +/- 4.6, z=-1.02), no gain overall.
- **`siege` and Round 32:** the only edit that touches it is `draw_rifles`. Without it 40.9 -> 37.8 (-3.1 +/- 3.1), so it stays.
  The fall from 63.5 comes from elsewhere (rules, opponents), not from our code.
- **Tried and reverted:** no landing of a lone flyer, no `flood`, guards at two posts: 45.7 -> 29.8 (-15.9 +/- 7.4).
  Two posts alone on gunline 1v1: 71.9 -> 71.9. Without landings in 2v2: 19 -> 7.
- **Seen in traces:** shells cannot be observed. On seed 105 `stormfront` killed 83 of 86 idle soldiers with artillery.

## Numbers from Round 32 and earlier were measured with 48-tile cannons and the old spotting rules

## Round 32: rifles in the trenches; Tanks for the flyer's partner
- **`siege`:** near a building soldiers take out Bazookas and cannot hit Infantry. `draw_rifles` (siege.rs) orders 2+ of them
  to shoot a soldier in rifle range: rifles are back in 0.45s and nobody leaves the trench.
  1v1, `screen`, prev1, neon, sonnet: 51.2 -> 59.5 (+8.3 +/- 5.0).
- **`airstrike`, 1v1 and 2v2 against prev1, neon, carbon (`ironclad` etc.): 23.4 -> 25.1 (+1.7 +/- 4.1), level.**
  1v1 33.8 -> 31.3 (+/- 6.8), 2v2 13.1 -> 18.9 (+/- 4.6; prev1 +17.5 +/- 10.1); timeouts 23 -> 16 of 96. **Still the worst plan.**
  - 2v2: the flyer's partner builds a Factory, not a second Helipad (once it had no Tank at t=1254s).
  - A rush alarm delays the Factory only while it is active and before `RUSH_OVER` (it came at 484s on seed 105).
  - `escort_power`: Helicopters and soldiers in houses count for our launch, as `enemy_army_prior` always counted them.
  - `lands_again`: 12+ idle soldiers march behind the Helicopters at 1.5x the estimated enemy.
- `final-check`: 42.6 -> 44.3 (+1.6 +/- 4.7, level). Plans 40 / 46 / 34.5. Average Factory of `airstrike` still 6:08.
- **Seen in traces:** the first landing (13 soldiers, ~1000 cr) was thrown back in nearly every 1v1 trace.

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
- **`airstrike` against `carbon_med`:** the guards gate (`crowd`, until 300s) delays Helipad and Factory. Try the Factory with 10
  soldiers although a crowd is near, and a 2v2 partner that builds it before the landing.
- `airstrike` as a siege with Helicopters (march first, Helipad at 15 soldiers, Factory at 22): never measured.
- Hidden pickets for `airstrike` and `siege` once they have Tanks: only `gunline` has spotters for the 60-tile cannons.
- Distances that still assume 48-tile cannons: `tanks.rs` (47, 48), `infantry.rs` (`screen_armor`), `TANK_STANDOFF` 38.
