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
- `barrage.rs` — artillery on parked armies; `call_barrage`, `shell_camp` (idle credits), `war_chest`
- `spy.rs` — hidden lookout beside the enemy camp, covered route by Dijkstra; `micro_spy`, `covert_route`, `their_camp`
- `pickets.rs` — two dug-in spotters ahead of the home Tanks, hidden outposts at the midline (4 in duels, 8 in teams); `micro_pickets`, `hiding_place`
- `scout.rs` — early Derrick search by Infantry and Engineers; `scout_home_half`, `scout_with_engineer`, `next_goal`
- `support.rs` — Factory repairs; `dock_tanks`, `shield_docking`
- `orders.rs` — command constructors, `OrderDedupe`, `command_priority`
- `geom.rs` — distances, filters, `siege_arc_point`, `blast_zone`
- `thoughts.rs` — what the bot says about its strategy (reads state only, playbook 2c); `Mind::reflect`, `LINES`

## Round 18 (current state; `mini` = 64 games)
- **Diagnosis:** against our own line both armies park in close ranks until the hold ends (1000s / 1300s), then
  collide in the open, where the boss's extra income wins. Bots get no warning of artillery.
- **Spy + salvo (`spy.rs`, `barrage.rs`):** a HoldFire soldier walks under cover to a post 13-24 tiles from the
  enemy camp; both teammates bank 1000 cr while a spy is out and fire together at its first look. Tanks have no
  armor against artillery: one double salvo killed about 9 Tanks (seed 114). Most spies die on the way (enemy
  outposts see for the Tanks), so routes avoid earlier graves. Duels send one only from 28 Tanks on.
- **`shell_camp`:** above 2600 idle credits, barrages hit the camp unseen (needs explored ground).
- **Creep (1v1, `creeping`):** from 30 Tanks on the waiting army stands at ~41% of the way, at least 118 tiles
  from the enemy base. From 12 Tanks it was caught outnumbered (43.8%); 22 lost to mid-game attackers in traces.
- **Teams:** 8 outposts and `TEAM_SCREEN` 14. In 1v1 the extra Infantry cost early Tanks: reverted there.
- **Holds:** `team_hold_sec` 1150 (let the 1000s wave come), `hold_sec` 1450 (creep wins the timeouts).

  | step | opponent | mode | score (W-L-TO) |
  | :-- | :-- | :--: | :--: |
  | longer team hold only | boss | 2v2 | 36.0% (8-22-34) |
  | + spy and salvo | boss | 2v2 | 41.7% (9-15-40) |
  | + 8 outposts, savings no longer spent on Infantry | boss | 2v2 | 48.9% (13-11-40) |
  | final (`check2v2`, 32 games each) | prev1 / carbon_med | 2v2 | 57.4% (8-4-20) / 67.3% (15-4-13) |
  | hold 1380s | boss | 1v1 | 47.4% (3-3-58) |
  | creep from 12 Tanks, hold 1300s | boss | 1v1 | 43.8% (2-15-47) |
  | + gap 105, hold 1450s | boss | 1v1 | 49.2% (4-11-49) |
  | + from 22 Tanks, gap 118, `shell_camp` | boss | 1v1 | 52.3% (3-6-55) |
- **Unmeasured:** the shipped 1v1 build (creep from 30 Tanks, 10 Infantry, open-ground spy posts) has only 15
  traces: 3-0 vs flanker, 3-0 vs carbon_med, 1-2 vs ambush, 0-1 and 5 timeouts vs the boss.
- `sonnet_high` 1v1 is a hole: it stands at the midfield from 400s and strangles us (1-2 in traces of an earlier
  build; prev1 0-1 and 2 timeouts on the same seeds).

## Round 17 lessons
- `lies_in_wait` (hold until `strike_edge`), 1v1 pincer (60% / 40% at two posts 92 tiles out): 35.6 -> 63.4% vs
  the old boss in 1v1. Teams storm unseen guns only at half of `storm_odds` while waiting.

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
- `sonnet_high` 1v1: answer an army that parks at the midfield early (spy and barrage before 28 Tanks?).
- More spies that arrive: two at once from both sides, or behind a wave. Strike right after a good salvo: kills
  that nobody sees are not booked, so `strike_edge` misses them.
- Unspent credits at the 1v1 supply cap (up to 9000) are still large on desert maps.
