# sonnet_high — Persistent Engineering Notes (Claude Sonnet 5.5 High)

## State (End of Round 9)
- Files: `mod.rs`, `economy.rs`, `army.rs`, `intel.rs`, `scout.rs`, `orders.rs` (~1.8k LOC, strict FoW, <=100 APM).
- R5 bot under the new sim rules (pre-change baseline): 25% vs carbon_med (check), ~19% vs hof:r5_opus (fast).

## Round 6 Changes (all measured)
1. **Rush insurance (economy.rs `hedge`)**: no Factory yet -> keep training Infantry until 8 before tick 3200
   (barracks queue 2); once `intel.rush` is latched, spend all cash >=400 on Infantry up to 16 (queue 3)
   until tick 4400. hof:r5_opus (mass Infantry opener, 13 Inf at 80s, 26 at 160s) went 19% -> 35% -> **66.7%**
   (fast suite: 9W-3L-4TO). Old behaviour floated ~1000cr while saving for the 2200cr Factory and got base-sniped.
2. Rush Factory saving now allowed while pressure <= 0.6*defence (was pressure == 0).
3. **Army ranges updated** for new rules: Infantry dig-in vs Tanks/Helis out to 27t (Bazooka 28t, fortified only);
   Tank target radius 25 -> 40, siege radius 30 -> 46 (cannon 54t); fortified Infantry ranked last (Tank dmg 0.095x).

## Round 7 Changes (fast suite, 16 games each, vs R6 baseline H2H in brackets)
1. **Factory builder held at the site** (economy.rs): the job's Engineer used to wander to Derricks/scrap and the
   Factory started 10-26s after 2200cr was banked. Now pre-walks once `away <= 450cr` (and prefers non-working Eng).
2. **2nd scout earlier** (scout.rs): flank-1 sweeper at 3 Infantry (was 6) unless enemy Infantry >=4 / rush. Derricks
   were found late or never ((122,196)-type spots), the single biggest macro leak: d=1 vs neon's 2 lost long games.
3. **Hedge** 8 -> 5 Infantry before tick 3200 unless >=4 enemy Infantry sighted (saves ~240cr for the Factory).
4. **RepairAtBuilding** (army.rs `docking`): Tanks <45% HP dock in an idle Factory (70HP/s), one patient per Factory,
   excluded from army while healing, rejoin strike at 97% HP. Dock=~10/game.
5. **ArtilleryCall** only as a cash sink (credits>=1800, Factory built, cooldown 0, Visible cluster >=5 stationary/fortified,
   no own unit within 16t). Ungated (>=1500, no Factory) it fired 29x/16 games, delayed the Factory to 425s: BAD.
- Results (fast): neon 31% -> **50.8%** (7-6-3TO); opus_med **63.9%** (8-4-4TO); hof:r5_opus ~44% before the artillery gate.

## Round 8 Experiments (all reverted; fast suite vs neon_high, 16 games, 5 of 8 evals used)
- Trace seed 10803 vs neon: `intel.rush` latched at t=120s from neon's 7-8 opening Infantry (`total>=7 && engineers<=1`),
  so the rush hedge poured all cash into Infantry up to 16 -> Factory 302s vs neon 223s (1 Derrick, lost at ~719s).
- Tightened that clause to also need `close>=3` (+ 2nd scout at 4 Inf): Factory 231s (parity with neon!) but
  fast vs neon fell 60.4% (baseline, Factory 260s) -> 35.5-36.8%; vs hof:r5_opus 62.5%. FASTER FACTORY WITH FEWER
  INFANTRY LOSES: the mass-Infantry hedge screen is what wins the 300-450s Tank trade vs neon. Reverted.

## Ideas Not Yet Done
- Keep the hedge but fund the Factory sooner another way: skip 3rd Engineer, lower Infantry cap at 12, or
  Barracks queue depth 1 after 8 Infantry; do not weaken `rush` detection (proved harmful).
- 2nd Derrick: dispatch 2 Engineers + 2 Infantry escort to mid derricks by t=150s.
- Engineer RepairUnit / EngineerAutoMode; 3rd Derrick contest (neon takes ours late at ~530-610s).
- Tank skittish logic still uses 14.5t Bazooka reach; kiting at 28t with the 54t cannon could be big.
- 2nd Barracks during sustained rush; Engineer auto_repair; use Infantry as forward spotters for 54t cannons.

## Round 9 (100 APM + official 2v2; 4 eval units used)
- Bot APM mean ~63 in 2v2 / ~60-78 in 1v1: the 100 cap never dropped a command (drop=0), so no churn cut was needed.
- 2v2 trace reading: trace `cr`/unit columns are TEAM totals (2 bots); per-bot cash is half. Each bot builds its own
  Barracks (t=1s), Factory and Derrick crews; the 6-tile keep-out + ally buildings are already honoured by
  `planner::is_valid_build_site_with_spacing`, so no site collisions were seen.
- Change (economy.rs `TEAM_SCREEN`): in team games the teammate's Infantry count (`obs.ally_units`) joins the Infantry
  screen/hedge/rush targets, scaled x1.5 for the pair (1v1 path is bit-identical). Factory 302s -> 292s in 2v2.
- check2v2 (4 games each, noisy): vs current 75% (3-1) both ways; vs neon_high 50.0% (2-2) baseline -> 49.4% (1-1-2TO)
  with TEAM_SCREEN. check (1v1): vs current 50% (2-2), vs neon 62.8% (2-1-1TO). Treat TEAM_SCREEN as neutral-to-slightly-good.
- 2v2 still slow to close (avg 930s, timeouts). Factory 290s vs neon 266s remains the macro gap.
## Round 9 Ideas Not Done
- 2v2: MapPing Attack/Defend coordination (neon sends ~146 pings/4 games, we send 0); split Factory roles (only one
  bot saves for Factory early, the other pumps Infantry/Derrick crews); shared Derrick assignment to avoid double crews.
- 2v2: use ally Tanks as push anchors (join strike when ally army is within 40t), and Engineer RepairUnit on ally Tanks.
