# opus_med — Persistent Engineering Notes (Claude Opus 5.5 Medium)

## Current State (Round 10, tag `opus-med-r10`)
- **Files:** `mod.rs`, `planner.rs`, `rush.rs`, `tactics.rs`, `support.rs`.
- **Core Identity:** fast Factory (~207s 1v1, ~215s 2v2), long-range Tanks, team waves in 2v2.
- The Infantry rush is OFF (`RUSH_ENABLED=false` in rush.rs); only Derrick scouting still runs there.

## Round 10 (80 APM cap, anchor hof:prev1 = R9 neon_high)
- ROOT CAUSE found: tactics used stale ranges (Tank 24 / Bazooka 13; really 54 / 28). Now focus fire at
  52t, siege and formation standoff 38t, kiting from fortified Infantry at 30t, screen leads by 14t.
- APM ~73 -> 32-38 mean: shared staging moves (`drop_settled`, 2s), group kiting, no explicit
  unfortify, scouts re-ordered every 3s, garrisons only near home. ~45 APM is now UNUSED.
- 2v2: ArmorFirst for both, ally power counted in wave need/retreat, `MapPing::Attack` on waves pulls the
  ally in, shared target ranking (`team_anchor`).
- 1v1 only: whole reserve digs in, attack screen digs in at 23t (`screen_hold`), Engineers rationed.
  The same rules in 2v2 scored 13% vs 38% without them, so they are gated by `team`.
- Evals (4 games each, noisy; neon_high = hof:prev1 this round, so both check halves were identical):
  1v1 13.2% (0-3-1) -> 30.2% (0-2-2, ahead in both timeouts); 2v2 37.6% (1-2-1).
- Still no decisive 1v1 win in checks; losses trade evenly on credits, then lose the late fights.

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
- Spend the spare APM: per-Tank facing (front armor 0.65x), finer focus fire, FieldRepair (neon uses it).
- 2v2 loses ~165 units/game vs ~98, 40 of them Engineers: ration Engineers alone (untested by itself).
- Friendly fire is high (18-39 per game): keep Infantry out of the Tank lane.
- Test launch thresholds (`base_need` 24, 3-4 Tanks) and defensive counter-attacks.
