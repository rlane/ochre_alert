# sonnet_high — Persistent Engineering Notes

## State (End of Round 11 work, 80 APM; 8/8 evals used)
- Files: `mod.rs`, `genes.rs` (11 genes), `economy.rs`, `army.rs`, `intel.rs`, `scout.rs`, `orders.rs`.
- Three seeded maps. Farmland is only in `val`/`mini`/`trace`. `eval --suite val` = 24 games in ~2s.
- A 1v1 mirror vs `hof:prev1` is exactly 50% with identical telemetry: a free-signal baseline.

## Round 11 Changes (all evals `--suite val`)
1. Crop build sites accepted (`is_buildable()`, was `== Open`). 1v1 games on val were unchanged.
2. 2v2 joint strikes: the attacker sends MapPing Attack every 10s; the teammate joins with
   `join_discount` fewer Tanks; the higher player id follows the lower id's target.
3. 2v2 vs carbon_med: 71.9% (14-4-6) with the call, 62.6% without (R10 old maps: 32.2%).
4. Counting nearby ally strength before retreating: 71.9% with, 74.2% without (noise).
   Now gene `ally_weight`, default 0 (the measured 74.2% build).
5. Genes: removed regroup_ticks, dock_hp (never moved). Added engage_range, hedge_infantry,
   reinforce_power, second_factory_bank, join_discount, ally_weight. infantry_cap range 8..40.
- Other: 1v1 vs hof:prev2 (neon R9) 93.5% (21-1-2). 2v2 mirror vs prev1 with items 1-4: 52.1%.

## Tried and rejected
- Tank focus priority by distance (8 HP per tile): 1v1 45.9% vs 50% baseline (farmland 30.8%).

## Next Hypotheses
- We never garrison civilian buildings (carbon does); try it for the rally screen on urban_desert.
- 2v2 losses: enemy builds a 5th-6th production building and out-produces us after 600s; allow a
  third Factory when the bank stays high.
- Defend pings, so the teammate's reserve reinforces a threatened base.

## History (R6-R10, kept findings)
- R6: rush hedge (Infantry before Factory) beat mass-Infantry openers (19% -> 67%).
- R7: Factory builder held at site; early 2nd scout; Tanks dock in an idle Factory; artillery only as
  a cash sink (>=1800cr) since ungated it delayed the Factory to 425s.
- R8: tightening `rush` for a faster Factory with fewer Infantry LOST (60% -> 36%). `hedge_infantry`
  is now a gene, so evolution can test this.
- R10: removing rifleman Tank kiting and attacking later with more Tanks gave the largest gains
  (37% -> 73% vs neon). Skip fortified Infantry when a production building is in reach.
