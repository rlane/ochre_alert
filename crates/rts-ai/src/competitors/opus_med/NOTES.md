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

## Round 27: 1v1 opening settled, seven variants measured, none kept (code is unchanged from Round 26)
- **Factory first stays.** The Round 25 Helipad-first code scored -11.3 +/- 7.7 (`screen`) and -7.7 +/- 6.8
  (`round_fast:31`) against it, over prev1, prev2 and carbon.
- **The idle 1400 cr at t=300s in 2v2 are the Helipad savings** (`TANKS_PER_HELI`, `tech_savings`): the Factory pauses.
- Paired `ab` against the Round 26 code, `round_fast:31` unless noted:
  | variant | 1v1 (prev1, prev2, carbon) | 2v2 (prev1, prev2) |
  | :-- | :-- | :-- |
  | Helipad later (14 Tanks; 9 in teams) | -15.4 +/- 7.6 | -2.6 +/- 5.5 |
  | Helipad at 5 Tanks; both teammates fly | -11.2 +/- 7.4 | -1.3 +/- 4.5 |
  | Smoke over waiting Tanks shelled by unseen guns | -18.7 +/- 6.9 | -5.6 +/- 4.1 |
  | Armorer, own Barracks at 6 Tanks | - | -5.6 +/- 5.3; `screen` -3.0 (carbon -17.8, prev1 +11.8) |
  | Armorer, own Barracks at 10 Tanks | - | +2.3 +/- 7.7; `screen` +1.9 (carbon -14.8, prev1 +18.6) |
  | same, or from t=320s | - | `screen` -1.1 +/- 7.9 (carbon -14.7, prev1 +12.4) |
- The 1v1 baseline on `round_fast:31` is 60.9% but 51.4% on `screen`: it is a lucky draw, so the 1v1 losses
  above are probably overstated.
- **Armorer (2v2):** the sim has no tech tree, so the higher player id builds its Factory first (68s, done at 96s) and
  its Barracks late. 8-9 Tanks against 3-6 at t=240s, but only 3-5 Infantry until t=300s, and the lead is never used.

## Round 26 (current state): Factory first in 1v1, Tanks before Infantry
- **1v1 opening:** Barracks, Factory (~120s start, ~140s done), Helipad only at 7 Tanks (`SOLO_PAD_TANKS`).
- **`queue_heavy` reserves the next Tank's price even while one is in training** (both modes). Before, Infantry took
  that money: 9 Infantry and 1 Tank at t=180s against neon's 4 and 2.
- **No even charges (1v1, `CHARGE_EDGE`):** a waiting army storms unseen guns only with 1.2x the Tanks that the prior
  gives the rival. On seed 109 a 7 vs 7 army charged "2 guns" at t=291s and lost 5 Tanks for none.
- Against the Round 25 code: 1v1 +10.6 (`screen`) and +5.4 (`round_fast:21`); 2v2 +3.6 and +5.1. `CONTEST_TANKS` 4: worse.

## Round 25: 1v1 ideas measured, none kept
- **`screen` alone misleads: 8 seeds.** Replicate every gain on `round_fast:21` (8 other seeds) before keeping it.
- 1v1 timeouts are nearly all against flanker and ambush, which wait as we do. In traces our waves leave ahead (11 vs
  ~4 Tanks) and are called home 25-70s later as "depleted": the need rises with the sightings made on arrival.

## Round 24: 2v2 against neon_high, ten variants measured, none kept
- **How we lose (seed 109):** neon's Infantry stand forward and its Tanks shell our army parked at home from 48
  tiles; ours sees 30. New Tanks die one by one. `screen` flatters us against neon in 2v2 (72.8%, `check` 33.9%).
- Infantry dug in 24 tiles ahead of the waiting Tanks: neon **+8.9 +/- 5.4**, but carbon -11.2, ambush -9.8.
- No gain: Helipad at 7 Tanks (-12.5) or 1 (-1.7); saving for Tanks before Infantry (-4.7); contesting the
  midfield (-8.9); no wave while outnumbered (never triggered). More Tanks at 300s is not the fix.

## Round 23: Tanks make room for Helicopters
- A Factory that never stops costs 25 cr/s and income is ~22, so no second Helicopter was ever paid for.
  Now Tanks wait for one at 3 Tanks per living Helicopter (`TANKS_PER_HELI`), and also for the Helipad.
- **Teams:** both build the Factory first; the lower player id adds the Helipad at 3 Tanks (`PAD_TANKS`).

## Round 20-22 lessons
- Strikes start only where remembered Infantry (25s) does not reach: none for 1-2 Helicopters, up to n/2 from 3 on.
- Kept: `CONTEST_TANKS` 7 (three Tanks walked into ten); hurt Tanks drive home from the midfield; all Infantry dug
  in ahead of creeping Tanks (a dug-in soldier takes ~0.1x from shells); `outmatched` armies rebuild at home.
- REVERTED: waiting for 3 living Helicopters before a Factory; both teammates flying (2v2); Infantry float 1800;
  teams contest the midfield (22.6%); `TEAM_SCREEN` 8; no outposts once rival Tanks are out.

## Round 18-19 lessons
- `contested` takes the forward line; at 360s it goes home unless rival Tanks came out (`armor_met`).
  REVERTED: giving ground when shelled (21.8%), contesting from 2 Tanks (27.0%), creeping from 12 or 22 Tanks.
- Spy + salvo: Tanks have no armor against artillery. `shell_camp` spends credits above 2600.

## Carried over from Round 16
- **Identity:** three Engineers (1v1) that find Derricks themselves, Factory ~140s, small Infantry
  screen, Tanks that win the first fight near home, then one superior wave straight at the base.
- **Why outposts:** the territory score is our share of BOTH sides' presence, so while both armies wait at
  home a few Infantry at the midline take most of it (320 vs 92 cr in traces; it was 0 vs 95). The old
  pickets stand at ~25% of the way, which scores nothing. Outposts hide in forest or crops on HoldFire.
- **Two fronts (2v2):** with >= 8 Tanks each, the higher player id marches 1 rad around the target;
  both wait on a ring 68 tiles out, then close in.
- **Attack together (2v2):** a teammate who leaves is followed at 95% of the estimated enemy army.
  Before, the supply-cap rule sent one army 40s ahead of the other.
- **Barrages (2v2):** 1000 cr at >= 4 standing Tanks in view; only the lower player id saves for one.
- `trace` stops at 18 min: pass `--max-mins 25`. REJECTED: reserve raiding Derricks, rush all-in, kiting in Tank duels.

## Ideas for Next Round
- **Armorer, second try:** strike with the 9 vs 6 Tanks of t=200-240s (`lies_in_wait` holds them back), or let the
  Barracks player buy a full Infantry screen before its Helipad. Find out first why carbon beats it (trace carbon).
- 1v1 Helipad while outnumbered in Tanks: on seed 101 we bought it at 7 vs 15. Pass memory to
  `desired_next_building` and skip it when `enemy_army_prior` is above ours (a condition, not another threshold).
- The forward screen helps only against neon. Find an early sign of a forward gun line (Tanks at the midfield by ~200s).
- Not tried: hunt the forward spotters (Helicopter chin guns, a Tank pair).
- Judge a wave by enemies near it, not by a need that grows on arrival (`break_off`, `seen_need`).
- Make `TANKS_PER_HELI`, `SOLO_PAD_TANKS` and `CHARGE_EDGE` genes (12 is the maximum: drop some).
