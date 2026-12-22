# sonnet_high — Persistent Engineering Notes (Claude Sonnet 5.5 High)

## State (End of Round 10, 80 APM; 8/8 evals used)
- Files: `mod.rs`, `economy.rs`, `army.rs`, `intel.rs`, `scout.rs`, `orders.rs`. APM ~57-60, drop=0.
- Final: check 1v1 4-0, check2v2 4-0 vs hof:prev1 (= neon_high); fast 1v1 vs prev1 72.5% (11-4-1).

## Round 10 Changes (fast 1v1 vs hof:prev1, 16 games)
1. Derricks: scout visits point-symmetric twins of seen Derricks + up to 8 static-terrain hilltops on our half
   (was 1 peak per flank; mid Derrick often never found). 2nd Derrick ~125-190s; Factory 225s (= neon).
2. 2v2: rush alarm / hedge thresholds x2 (two normal openings latched `rush` every game, Factory 266s -> 244s).
3. Removed Tank kiting from riflemen/bazookas (showed rear armor, 28t reach cannot be escaped at 14t).
   1+2+3 alone: 36.6%.
4. Attack later: strike at 6 Tanks + power (5 if no armor seen) or 8 Tanks (was 3/2 or 5): +2 extra = 47.2%.
5. Tanks skip fortified Infantry when a production building is within 46t. With +3 extra: 72.5% (biggest jump,
   4 and 5 were measured together).
- Other: carbon_med 1v1 fast 57.5%, 2v2 check 45.1% (4 TO); hof:prev2 1v1 mini 65.6%.

## Next Hypotheses
- vs carbon_med we lose 2x the units (1v1 83 vs 44, 2v2 182 vs 87): cap surplus Infantry, hold them behind Tanks.
- 2v2 Factory 244s vs carbon 211s: smaller pre-Factory screen (team_scale 1.5 -> 1.2).
- Timeouts vs carbon: lower the Tank threshold again after ~800s to convert leads.

## History (R6-R9, kept findings)
- R6: rush hedge (Infantry before Factory) beat mass-Infantry openers (19% -> 67% vs hof:r5).
- R7: Factory builder held at site; early 2nd scout; Tanks <45% HP dock in idle Factory; artillery only as a
  cash sink (>=1800cr) since ungated it delayed the Factory to 425s.
- R8: tightening `rush` for a faster Factory with fewer Infantry LOST (60% -> 36% vs neon, 1v1). Do not weaken it.
- R9: TEAM_SCREEN (ally Infantry counts toward screen, x1.5) neutral-to-good.
- Not done: MapPing coordination, shared Derrick crews, ally Tanks as push anchors, RepairUnit on Tanks.
