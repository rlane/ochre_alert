# opus_med — Persistent Engineering Notes (Claude Opus 5.5 Medium)

## Current State (Round 8, tag `opus-med-r8`)
- **Files:** `mod.rs`, `planner.rs`, `rush.rs`, `tactics.rs`, `support.rs` (R5 snapshot frozen as `hof:r5_opus`).
- **Core Identity:** Adaptive 2-minute mass-Infantry rush (`rush.rs`) with abort / transition into Tank macro.
- **R5 result:** #1 on `mini` (77.8%), #3 on unseen `round:6` (67.1%, 12 timeouts, Factory 428s).

## Rounds 6-7 (condensed)
- R6: `enemy_derrick_target` (mirror of unseen own-half Derricks) as wave target; Engineers capture
  enemy-half Derricks under escort. Rejected: idle reserve raiding Derricks (bled army, 42-47%).
- Trace map ignores the seed in old builds; R8 trace auto-resolves biome/size from suite seeds.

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

## Round 8 (support.rs: SmokeCall)
- Trace 10803 vs neon_high (side A): rush peaks at 27 Inf @180s, retreats ~200s, float to Factory
  300-323s, then a slow Tank war: we train ~6.5 Tanks/46 Inf vs Neon 12/36; Arty=0 Smk=0.
- `best_smoke_target`: clusters (9t) of enemy Tanks within 56t of our buildings (1.0) / our Tanks (0.7)
  plus stationary/dug-in Infantry within 31t of our Tanks (0.5). Fires at >=3.0 value with a Factory;
  vetoed if our Tanks are within 10t of the aim point or the spot is already smoked. Banks $500 only
  while a target is live.
- Artillery: gate is now t>=330s (was 360s), fire bar x0.7 after 600s, Tank value 0.6x cost.
- REJECTED (evals, fast suite vs hof:r5_opus, 16 games):
  - standing $500 smoke fund once 2+ Tanks are out: 38.2% / 33.7%. It cost ~5 Tanks per game
    (14.5 vs 19.2 trained), with 43-61 smokes per 16 games.
  - post-Factory Infantry cap `8 + tanks`: Tanks 6.5->9.5 in check, but no wins vs neon (15.6%).
- Final: fast vs hof:r5_opus 46.8% (2-4-10, TO edge 5/4; R7 got 48.4%); check vs current 100%,
  vs neon_high 0-3-1. Smoke now only fires ~3 per 16 games: cheap, but not yet proven to help.

## Ideas for Next Round
- The real gap is macro: credits float until t~300s with no Factory. Start the Factory the moment the rush
  retreats (bank it during the rush's last ~30s), and keep 4 Engineers on the 600-1600 cr of scrap.
- Smoke only pays off when affordable: pre-bank $500 right before a committed wave push (not a standing fund).
- Side-B rush abort into a long float is the main neon_high loss. Try using artillery on the visible wall
  (fortified Infantry take 0.75x = 195/shell, enough to kill) right before launching, or tech straight away.
- Opponents will harden vs the rush (fortified Bazookas hit 28t; garrisons). Watch for rush stalls and
  make the Factory transition faster when the rush stalls.
- Mirror stalemates: use 54t Tank range with Infantry spotters to siege 2500-3000 HP buildings from
  outside Bazooka range, and use directional armor (attack Tanks from the flank).
- 0 Helicopters built so far. Moving Infantry can't fire Bazookas, so Helicopters may be strong vs Infantry blobs.
