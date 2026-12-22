# sonnet_high — Persistent Engineering Notes (Claude Sonnet 5.5 High)

## State (End of Round 8; code unchanged vs R7)
- Files: `mod.rs`, `economy.rs`, `army.rs`, `intel.rs`, `scout.rs`, `orders.rs` (~1.8k LOC, strict FoW, <=120 APM).
- R5 bot under the new sim rules (pre-change baseline): 25% vs carbon_med (check), ~19% vs hof:r5_opus (fast).

## Round 6 Changes (all measured)
1. **Rush insurance (economy.rs `hedge`)**: no Factory yet -> keep training Infantry until 8 before tick 3200
   (barracks queue 2); once `intel.rush` is latched, spend all cash >=400 on Infantry up to 16 (queue 3)
   until tick 4400. hof:r5_opus (mass Infantry opener, 13 Inf at 80s, 26 at 160s) went 19% -> 35% -> **66.7%**
   (fast suite: 9W-3L-4TO). Old behaviour floated ~1000cr while saving for the 2200cr Factory and got base-sniped.
2. Rush Factory saving now allowed while pressure <= 0.6*defence (was pressure == 0).
3. **Army ranges updated** for new rules: Infantry dig-in vs Tanks/Helis out to 27t (Bazooka 28t, fortified only);
   Tank target radius 25 -> 40, siege radius 30 -> 46 (cannon 54t); fortified Infantry ranked last (Tank dmg 0.095x).
- Results: vs neon_high fast 16-0; vs carbon_med check 4-0 then 3-1; vs current 3-1; free traces vs carbon 3/3 wins.
- Factory timing ~225-250s (carbon ~225s); with a rush hedge vs opus ~300-312s.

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
- Single 1-game traces are chaotic (trace seed/biome args barely change the map); use `fast` evals to judge.

## Round 8 Experiments (all reverted; fast suite vs neon_high, 16 games, 5 of 8 evals used)
- Trace seed 10803 vs neon: `intel.rush` latched at t=120s from neon's 7-8 opening Infantry (`total>=7 && engineers<=1`),
  so the rush hedge poured all cash into Infantry up to 16 -> Factory 302s vs neon 223s (1 Derrick, lost at ~719s).
- Tightened that clause to also need `close>=3` (+ 2nd scout at 4 Inf): Factory 231s (parity with neon!) but
  fast vs neon fell 60.4% (baseline, Factory 260s) -> 35.5-36.8%; vs hof:r5_opus 62.5%. FASTER FACTORY WITH FEWER
  INFANTRY LOSES: the mass-Infantry hedge screen is what wins the 300-450s Tank trade vs neon. Reverted.
- Baseline R7 code measured 60.4% vs neon fast this round (official R7 was 25%; fast suite seeds differ, noisy).
- Neon also grabs a 2nd Derrick at ~167s (134,60-type mid spots); we stay at 1 until >400s. Unfixed macro leak.
- Trace shows Smoke by neon (1 call) and our Arty=0/Smk=0 even in 700s games.

## Ideas Not Yet Done
- Keep the hedge but fund the Factory sooner another way: skip 3rd Engineer, lower Infantry cap at 12, or
  Barracks queue depth 1 after 8 Infantry; do not weaken `rush` detection (proved harmful).
- 2nd Derrick: dispatch 2 Engineers + 2 Infantry escort to mid derricks by t=150s.
- Smoke/HoldFire spotters untouched; Tank vs fortified Bazooka (28t) trap: Tanks still target fortified Infantry (0.095x).
- Engineer RepairUnit / EngineerAutoMode; 3rd Derrick contest (neon takes ours late at ~530-610s).
- Tank skittish logic still uses 14.5t Bazooka reach; kiting at 28t with the 54t cannon could be big.
- Directional armor: face Tanks (FormationMove) / flank enemy Tanks from the rear (1.65x).
- 2nd Barracks during sustained rush; Engineer auto_repair; use Infantry as forward spotters for 54t cannons.
- Timeouts vs opus remain (4/16): closing out leads (siege Barracks 2000HP) still slow.
- Eval budget: `check` costs 2 units per call in practice — plan for it.
