## Module Map
- `mod.rs` — entrypoint and call order; `think_observation`, APM-drop `roll_back`
- `genes.rs` — the 12 evolvable constants (12 is the maximum); `Params` (`genome.json` is tool-written)
- `memory.rs` — sightings, kill/loss booking; `refresh`, `track_enemies`, `enemy_army_prior`, `falls_back`, `issue`
- `waves.rs` — attack timing; `update_wave`, `launch_need`, `break_off`, `lies_in_wait`, `should_launch`, `ping_wave`
- `plans.rs` — the three plans; `Playbook` (`mem.playbook`), `PLANS`
- `openings.rs` — buildings and queues of `siege` and `airstrike` until their Factory stands; `next_building`, `queue_opening`, `flies`
- `rush.rs` — shared defence of `gunline` and `airstrike` against early Infantry; `watch_rush`, `guards_wanted`, `guard_post`, `shell_trenches`
- `siege.rs` — marches, trenches, storm and houses of both new plans; `micro_siege`, `besiege`, `repelled`, `guarded`
- `targets.rs` — group objectives; `pick_ground_combat_target`, `pick_exploration_target`, `drop_settled`
- `planner.rs` — buildings and queues; `desired_next_building`, `find_build_site`, `plan_production`, `flies_first`, `queue_helicopters`, `queue_heavy`, `queue_barracks`
- `engineers.rs` — Engineer jobs; `micro_engineers`, `construct`, `flee`, `flee_air`, `capture_derrick`, `salvage`
- `derricks.rs` — Derrick choice, escorted raids on the enemy half (1v1); `pick_derrick`, `open_derricks`, `raid_site`, `escort_raid`
- `infantry.rs` — per-soldier rules; `assign`, `wants_to_dig`, `screen_post`, `enter_house`, `pick_shot`, `screen_armor`
- `tanks.rs` — per-Tank rules; `micro_tanks`, `evade`, `duel`, `shell_buildings`, `advance`, `form_up`
- `flank.rs` — side road for one of two team waves, two-wing pincer of a lone player; `wing_point`, `ally_lags`, `update_pincer`, `pincer_post`
- `guns.rs` — charge at cannons heard in the fog; `hear_guns`, `storm_guns`
- `barrage.rs` — artillery on parked armies; `call_barrage`, `shell_camp` (idle credits), `war_chest`
- `helicopters.rs` — air strikes from spots few Bazookas reach, reloads; `micro_helicopters`, `pick_strike`, `outflown`, `grounded`, `flak`, `patrol_spot` (airstrike)
- `spy.rs` — hidden lookout beside the enemy camp, covered route by Dijkstra; `micro_spy`, `covert_route`, `their_camp`
- `pickets.rs` — two hidden spotters ahead of the gun line, outposts at the midline (8 in teams, 4 in duels nobody contests); `micro_pickets`, `hiding_place`, `release_outposts`
- `scout.rs` — early Derrick search by Infantry and Engineers; `scout_home_half`, `scout_with_engineer`, `next_goal`
- `support.rs` — Factory repairs, also for hurt Tanks far out at the front; `dock_tanks`, `shield_docking`
- `orders.rs` — command constructors, `OrderDedupe`, `command_priority`
- `geom.rs` — distances, filters, `siege_arc_point`, `blast_zone`
- `thoughts.rs` — what the bot says about its strategy (reads state only, playbook 2c); `Mind::reflect`, `LINES`

## Round 30: `airstrike` answers fleets and gets Tanks (1v1); two attempts to finish matches failed
- **Bazooka march (`siege.flood`):** a lone flyer that sees 2+ enemy Helicopters, more than its own, before its Factory
  stands stops flying. 18 soldiers march and dig in at the enemy base; Factory at 22 Infantry, or 6 once `repelled`.
- **Factory after one Helicopter** and 8 soldiers, unless the rush alarm went off: then three Helicopters first, as before.
  One Helicopter first against everybody cost 21 points against `rush` (81 -> 60, +/- 14).
- Also new: Helicopters avoid larger fleets (`outflown`) and wait above our Infantry; a lone flyer presses a won trade only
  with 6 Tanks (3 were thrown back every time). Engineers of all plans run from Helicopters to our Bazookas (`flee_air`).
- Paired `ab`, `screen`, 1v1, 16 games per cell: gunship 12 -> 35 (+22.8 +/- 11.5), rush 81 -> 90, siege 47 -> 45, all three
  +9.5 +/- 5.8; ambush 33 -> 41, carbon 58 -> 56 (+2.6 +/- 7.7 together: level).
- `final-check` (whole bot, prev1 and neon_high): 57 -> 67 (+10.0 +/- 3.9); 1v1 +14.5 +/- 6.8, 2v2 +5.5 +/- 3.9.
- **What starts the last attack:** gunline: `hold_sec`, `strike_edge` or `rush.broken`; siege: few defenders (`storm`), later
  Tank waves; airstrike: landing or Bazooka march, later Tank waves. What beats them: gunline: siege; siege: early
  Tanks; airstrike: fleets with Tanks behind them.
- **Timeouts are NOT solved.** Tried on gunline 2v2 (carbon, prev1; 32 games), both reverted:
  - attack at 800s instead of 1150s (`team_hold_sec`, with `hold_sec` 900): -7.4 +/- 4.4
  - judge a wave by its power at launch, not by `need`, which jumps at launch and recalls it after ~15s: **-13.3 +/- 4.8**.
    The recall saves armies that should not have left. Better: do not launch them (check `break_off` before launching).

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

## Round 28: three plans
- **`siege`:** one Barracks, 3 Engineers, 13 Infantry leave at ~90s, dig in 28 tiles from the nearest enemy building and
  storm once few defenders are left. Factory only at 22 Infantry, or after a beaten march (`repelled`).
- **`airstrike`:** Helicopters hunt Engineers and the Barracks, 9 Infantry land. In teams every other player flies, the
  others march at once. `guarded` (5 soldiers seen) calls off the landing (1v1) and dives at the base.
- Marches that trickle into Tanks all game lose (carbon 15%): they end after the first defeat.
- `screen`: siege beats boss 98, flanker 80, carbon 70 (1v1). League: siege 87, airstrike 59, gunline 45.

## Round 27: 1v1 opening of the Tank line, seven variants measured, none kept
- Helipad first -11.3 +/- 7.7; Helipad later -15.4 +/- 7.6; Helipad at 5 Tanks -11.2 +/- 7.4; smoke over waiting Tanks
  -18.7 +/- 6.9; Armorer in 2v2 (one player Factory first) -5.6 to +2.3, always worse against carbon.
- **The idle 1400 cr at t=300s in 2v2 are the Helipad savings** (`TANKS_PER_HELI`, `tech_savings`): the Factory pauses.

## Round 26: Factory first in 1v1, Tanks before Infantry
- **1v1 opening:** Barracks, Factory (~135s start since Round 29), Helipad only at 7 Tanks (`SOLO_PAD_TANKS`).
- **`queue_heavy` reserves the next Tank's price even while one is in training** (both modes). Before, Infantry took
  that money: 9 Infantry and 1 Tank at t=180s against neon's 4 and 2.
- **No even charges (1v1, `CHARGE_EDGE`):** a waiting army storms unseen guns only with 1.2x the Tanks that the prior
  gives the rival. On seed 109 a 7 vs 7 army charged "2 guns" at t=291s and lost 5 Tanks for none.
- Against the Round 25 code: 1v1 +10.6 (`screen`) and +5.4 (`round_fast:21`); 2v2 +3.6 and +5.1. `CONTEST_TANKS` 4: worse.

## Round 24: 2v2 against neon_high, ten variants measured, none kept
- neon's Infantry stand forward and its Tanks shell our parked army from 48 tiles; ours sees 30. No gain from Helipad timing,
  contesting the midfield, or Infantry dug in 24 tiles ahead (neon +8.9, but carbon -11.2, ambush -9.8).

## Carried over from Rounds 16-23
- Tanks wait for a Helicopter at 3 Tanks per living one (`TANKS_PER_HELI`): a Factory that never stops eats all income.
- **Identity:** three Engineers (1v1) that find Derricks themselves, Factory ~140s, small Infantry
  screen, Tanks that win the first fight near home, then one superior wave straight at the base.
- **Why outposts:** the territory score is our share of BOTH sides' presence, so while both armies wait at
  home a few Infantry at the midline take most of it (320 vs 92 cr in traces; it was 0 vs 95). The old
  pickets stand at ~25% of the way, which scores nothing. Outposts hide in forest or crops on HoldFire.
- **Two fronts (2v2):** with >= 8 Tanks each, the higher player id marches 1 rad around the target;
  both wait on a ring 68 tiles out, then close in.
- `screen` alone misleads (8 seeds): replicate a gain on `round_fast:<N>` before keeping it.

## Ideas for Next Round
- `airstrike` against massed Helicopters: Engineers still die to chin guns (17 on seed 101), then the Derricks go.
- `exp:gunship` shells the Infantry line (43 soldiers and 13 Tanks on seed 105): spread out, or move when shelled.
- `gunline` against ambush (1v1): try `WATCH` 6, or make it a gene (12 is the maximum: drop one). It buys the Factory ~12s earlier.
- Not tried: hunt the forward spotters (Helicopter chin guns, a Tank pair).
