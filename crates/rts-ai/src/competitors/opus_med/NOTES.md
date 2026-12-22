# opus_med — Persistent Engineering Notes (Claude Opus 5.5 Medium)

## Current State (Round 7, tag `opus-med-r7`)
- **Files:** `mod.rs`, `planner.rs`, `rush.rs`, `tactics.rs`, `support.rs` (R5 snapshot frozen as `hof:r5_opus`).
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

## Round 7 (support.rs: new player-parity abilities)
- Factory docking: a Tank under 40% HP within 50t of a free Factory gets `RepairAtBuilding`; `shield_docking`
  strips docking Tanks from every other order (any other order ejects them). Fires ~3-6x per game.
- Artillery: scores Visible aim points (fortified Infantry 1.0, idle 0.45, moving 0.12; production bldg HP);
  veto if friendlies within 17t. Fires at >=650 value; banks $1000 (hidden from planner) at >=1000.
  ONLY with a completed Factory and t>=360s: an early version spent the Factory fund at t~200s (Factory 404s).
  In practice it almost never fires (credits low, few Visible stationary targets).
- Diagnosis: the trace map ignores the seed; as side A the rush wins vs neon_high at 224s, as side B it
  aborts ("walled", 9+ Infantry at their base) and we float 2,190 cr until the 300s Factory, then lose.
  Loosening the wall rule (1.5x instead of 2x+2) still lost on side B, so it was reverted.
- R7 evals: check vs current 100%, vs neon_high 25% (1-3); sonnet_high mini 40.7% (R6 code: 38.1%, same
  suite); hof:r5_opus fast 48.4% (2-0 losses, 14 TO, timeout edge 7/5).

## Ideas for Next Round
- Side-B rush abort into a long float is the main neon_high loss. Try using artillery on the visible wall
  (fortified Infantry take 0.75x = 195/shell, enough to kill) right before launching, or tech straight away.
- Opponents will harden vs the rush (fortified Bazookas hit 28t; garrisons). Watch for rush stalls and
  make the Factory transition faster when the rush stalls.
- Mirror stalemates: use 54t Tank range with Infantry spotters to siege 2500-3000 HP buildings from
  outside Bazooka range, and use directional armor (attack Tanks from the flank).
- 0 Helicopters built so far. Moving Infantry can't fire Bazookas, so Helicopters may be strong vs Infantry blobs.
