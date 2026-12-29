## Module Map
- `mod.rs` — entrypoint and call order; `think_observation`, APM-drop `roll_back`
- `genes.rs` — the 12 evolvable constants (12 is the maximum); `Params` (`genome.json` is tool-written)
- `memory.rs` — sightings, kill/loss booking; `refresh`, `track_enemies`, `enemy_army_prior`, `falls_back`, `issue`
- `waves.rs` — attack timing; `update_wave`, `launch_need`, `break_off`, `lies_in_wait`, `should_launch`, `ping_wave`
- `plans.rs` — the three plans; `Playbook` (`mem.playbook`), `PLANS`
- `openings.rs` — buildings and queues of `siege` and `airstrike` until their Factory stands; `next_building`, `queue_opening`, `flies`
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
- `barrage.rs` — artillery on dug-in Infantry and parked armies; `shell_trenches`, `call_barrage`, `shell_camp` (idle credits), `war_chest`
- `helicopters.rs` — air strikes from spots few Bazookas reach, reloads; `micro_helicopters`, `pick_strike`, `outflown`, `grounded`, `flak`, `patrol_spot` (airstrike)
- `spy.rs` — hidden lookout beside the enemy camp, covered route by Dijkstra; `micro_spy`, `covert_route`, `their_camp`
- `pickets.rs` — two hidden spotters ahead of the gun line, outposts at the midline (8 in teams, 4 in duels nobody contests); `micro_pickets`, `hiding_place`, `release_outposts`
- `scout.rs` — early Derrick search by Infantry and Engineers; `scout_home_half`, `scout_with_engineer`, `next_goal`
- `support.rs` — Factory repairs, also for hurt Tanks far out at the front; `dock_tanks`, `shield_docking`
- `orders.rs` — command constructors, `OrderDedupe`, `command_priority`
- `geom.rs` — distances, filters, `siege_arc_point`, `blast_zone`
- `thoughts.rs` — what the bot says about its strategy (reads state only, playbook 2c); `Mind::reflect`, `LINES`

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

## Round 30: `airstrike` answers fleets and gets Tanks (1v1); two attempts to finish matches failed
- **Bazooka march (`siege.flood`):** a lone flyer that sees 2+ enemy Helicopters, more than its own, before its Factory
  stands stops flying. 18 soldiers march and dig in at the enemy base; Factory at 22 Infantry, or 6 once `repelled`.
- **Factory after one Helicopter** and 8 soldiers, unless the rush alarm went off: then three Helicopters first, as before.
  One Helicopter first against everybody cost 21 points against `rush` (81 -> 60, +/- 14).
- Paired `ab`, `screen`, 1v1, 16 games per cell: gunship 12 -> 35 (+22.8 +/- 11.5), rush 81 -> 90, siege 47 -> 45, all three
  +9.5 +/- 5.8; ambush 33 -> 41, carbon 58 -> 56 (+2.6 +/- 7.7 together: level).
- **What starts the last attack:** gunline: `hold_sec`, `strike_edge` or `rush.broken`; siege: few defenders (`storm`), later
  Tank waves; airstrike: landing or Bazooka march, later Tank waves. What beats them: gunline: siege; siege: early
  Tanks; airstrike: fleets with Tanks behind them.
- **Timeouts are NOT solved.** Tried on gunline 2v2 (carbon, prev1; 32 games), both reverted:
  - attack at 800s instead of 1150s: -7.4 +/- 4.4; judge a wave by its power at launch, not by `need`: **-13.3 +/- 4.8**.
    The recall saves armies that should not have left. Better: do not launch them.

## Round 29: a shared defence against rushes (`rush.rs`); `siege` never uses it and is unchanged
- **Now:** 8 soldiers before saving, a lookout halfway from 5 soldiers on (alarm at ~105s), 12-16 guards dug in 14 tiles
  in front of the threatened building, artillery on 5+ dug-in soldiers, no escorts meanwhile. `gunline` strikes back
  with 2+ Tanks once `rush.broken`. A counterattack on foot (17 soldiers) was thrown back: seed 105.
- **`airstrike` in 1v1:** Barracks and 6 soldiers first, Helipad ~100-120s, three Helicopters before the Factory, landing
  only behind a Helicopter. In 2v2 the flyer still opens with the Helipad.
- Paired `ab`, `screen`, 16 games per cell (+/- 7 to 17 each), old -> new:
  | plan, mode | all | siege | rush | gunship | ambush | ledger |
  | :-- | :-- | :-- | :-- | :-- | :-- | :-- |
  | gunline 1v1 | 41 -> 54 (+13.5 +/- 5.8) | 15 -> 36 | 33 -> 80 | 37 -> 48 | 58 -> 36 | 60 -> 70 |
  | gunline 2v2 | 38 -> 53 (+15.0 +/- 6.7) | 20 -> 64 | 50 -> 47 | - | 43 -> 47 | - |
  | airstrike 1v1 | 33 -> 43 (+9.7 +/- 7.0) | 0 -> 47 | 0 -> 67 | 14 -> 12 | **100 -> 42** | 53 -> 48 |
  | airstrike 2v2 | 66 -> 66 (+0.4 +/- 4.8) | 22 -> 29 | 80 -> 70 | - | 96 -> 100 | - |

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
- **First: `airstrike` as a siege with Helicopters. Written in Round 32, never measured (time ran out), not in the code.**
  Barracks first, 13 march at once as in `siege`, Helipad at 15 soldiers, Factory at 22 or once `repelled`; no rush alarm
  until then. Its Helicopters should beat the early Tanks that beat `siege`. Check that the plans stay different.
- `airstrike` against massed Helicopters: Engineers still die to chin guns (17 on seed 101), then the Derricks go.
- 28 soldiers of `airstrike` idle at home from 300s to 780s (seed 105 vs `siege`) while the enemy has 2: find a use for them.
- Not tried: hunt the forward spotters (Helicopter chin guns, a Tank pair).
