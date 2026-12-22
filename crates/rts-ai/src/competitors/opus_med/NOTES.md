# opus_med — Persistent Engineering Notes (Claude Opus 5.5 Medium)

## Current State (Round 6, tag `opus-med-r6`)
- **Files:** `mod.rs`, `planner.rs`, `rush.rs`, `tactics.rs` (R5 snapshot frozen as `hof:r5_opus`).
- **Core Identity:** Adaptive 2-minute mass-Infantry rush (`rush.rs`) with abort / transition into Tank macro.
- **R5 result:** #1 on `mini` (77.8%), #3 on unseen `round:6` (67.1%, 12 timeouts, Factory 428s).

## Round 6 Diagnosis (new master rules, pre-R6 opponent snapshots)
- The rush still wins 100% of traces vs sonnet_high / carbon_med / neon_high (most end by 200-250s,
  Barracks now only 2000 HP). Mirror vs `hof:r5_opus`: 12/16 timeouts, ~50%.
- Trace `--seed` / `--biome` barely change the map: traces on seeds 101-114 were identical.
  Use `eval --suite fast` for diversity.
- Mid-game mirror: both sides hold 2 Derricks; armies trade evenly; waves rarely launch.
  We never see the enemy's Derricks (they stay NEUTRAL_ID in obs until they're visible).

## Round 6 Changes
1. `enemy_derrick_target` (tactics.rs): maps are point-symmetric, so we assume the mirror of each
   Derrick on our half that we have never seen belongs to the enemy. Observed enemy Derricks are used too.
   Only Derricks >50t from the foe base and >40t from its production count.
2. An attacking wave with no visible production/unit target goes to that Derrick before the
   remembered enemy buildings (`pick_ground_combat_target` step 4b).
3. `pick_derrick`: Engineers may capture Derricks on the enemy half when our troops hold them
   (our power >= 4 and more than 2x the enemy power within 26t).
- **Rejected:** sending the idle reserve to raid enemy Derricks (step 1b). It stole Derrick #4 at 345s in a
  trace, but bled the army: 42.3% (loose gate) / 47.0% (tight gate) vs hof:r5_opus.

## R6 Eval Log (ARENA_ROUND=6, 5 budget units)
- Baseline vs hof:r5_opus fast: 50.0% (2-2-12 TO).
- Final vs hof:r5_opus fast: 55.6% (+39 Elo, 1-1-14 TO, timeout edge 9/4, Derricks 2.0 vs 1.8).
- Final check: vs current 93.6% (3-0-1), vs carbon_med 100% (4-0, avg 275s).

## Ideas for Next Round
- Opponents will harden vs the rush (fortified Bazookas hit 28t; garrisons). Watch for rush stalls and
  make the Factory transition faster when the rush stalls.
- Mirror stalemates: use 54t Tank range with Infantry spotters to siege 2500-3000 HP buildings from
  outside Bazooka range, and use directional armor (attack Tanks from the flank).
- 0 Helicopters built so far. Moving Infantry can't fire Bazookas, so Helicopters may be strong vs Infantry blobs.
