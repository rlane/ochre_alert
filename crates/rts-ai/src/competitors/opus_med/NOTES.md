# opus_med — Persistent Engineering Notes (Claude Opus 5.5 Medium)

## Current State (Round 9, tag `opus-med-r8`)
- **Files:** `mod.rs`, `planner.rs`, `rush.rs`, `tactics.rs`, `support.rs` (R5 snapshot frozen as `hof:r5_opus`).
- **Core Identity:** Adaptive 2-minute mass-Infantry rush (`rush.rs`) with abort / transition into Tank macro.
- **R5 result:** #1 on `mini` (77.8%), #3 on unseen `round:6` (67.1%, 12 timeouts, Factory 428s).

## Rounds 6-7 (condensed)
- R6: `enemy_derrick_target` (mirror of unseen own-half Derricks) as wave target; Engineers capture
  enemy-half Derricks under escort. Rejected: idle reserve raiding Derricks (bled army, 42-47%).
- Trace map ignores the seed in old builds; R8 trace auto-resolves biome/size from suite seeds.

## Rounds 7-8 (condensed; support.rs)
- Factory docking (Tank <40% HP -> RepairAtBuilding; `shield_docking` protects it), Artillery (t>=330s,
  Factory required, banks $1000 only at >=1000 value) and SmokeCall (Tank clusters near our base/Tanks,
  fires >=3.0 value, banks $500 only while a target is live). All rarely fire; cheap, unproven.
- REJECTED: standing $500 smoke fund (-5 Tanks/game), post-Factory Inf cap `8 + tanks`, looser rush wall rule.
- R8 final: check vs current 100%, vs neon_high 0-3-1; official #2 (58.1%, 19 TO, APM 99.4, Factory 320s).

## Round 9 (100 APM cap + official 2v2)
- `OrderDedupe` (mod.rs): drops Move/AttackMove/FormationMove/AttackEntity/Fortify(true) when every unit
  already got the same order (<=3t, same target) within 240 ticks AND is still executing it (moving /
  fortified). Records only APM-admitted commands. Mean APM 99 -> ~73-77, drop=0, budget 4-6 spare.
- tactics.rs wave `need`: after t=480s the symmetric-economy prior is capped at `enemy_power*1.6+8`. It
  ignored the enemy's lost buildings: trace 10903 had 15 Inf/9 Tanks vs 0 Inf/1 Tank retreating
  ("depleted") at 850s -> timeout instead of win.
- REJECTED: ending rush all-in at 150s unless winning (Factory 300->285s vs neon, but vs current on
  seed 105 the unfed wave died, the Derrick was lost at 184s, and income collapsed: check 53.8%).
- Evals: check vs current 75% (3-1), vs neon 0-4; check2v2 vs current 76.3% (2-0-2), vs neon 0-4.
- 2v2: rush is disabled with allies; `has_many_allies` -> TechFocus::for_player (p1 AirFirst, Heli ~188s,
  Factory ~215s). Not yet using team_pings / shared-Derrick plans.

## Ideas for Next Round
- Factory delay after the rush is partly Engineer travel (117t from a far Derrick ~32s): pre-stage a
  builder at home once credits >= cost-800. 2v2: ping Attack on wave targets, split Derricks with ally.
- Smoke only pays off when affordable: pre-bank $500 right before a committed wave push (not a standing fund).
- Side-B rush abort into a long float is the main neon_high loss. Try using artillery on the visible wall
  (fortified Infantry take 0.75x = 195/shell, enough to kill) right before launching, or tech straight away.
- Opponents will harden vs the rush (fortified Bazookas hit 28t; garrisons). Watch for rush stalls and
  make the Factory transition faster when the rush stalls.
- Mirror stalemates: use 54t Tank range with Infantry spotters to siege 2500-3000 HP buildings from
  outside Bazooka range, and use directional armor (attack Tanks from the flank).
- 0 Helicopters built so far. Moving Infantry can't fire Bazookas, so Helicopters may be strong vs Infantry blobs.
