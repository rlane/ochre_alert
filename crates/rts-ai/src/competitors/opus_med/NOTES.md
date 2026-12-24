# opus_med — Persistent Engineering Notes (Claude Opus Medium)

## Current State (Round 11, tag `opus-med-r11`)
- **Files:** `mod.rs`, `genes.rs`, `planner.rs`, `rush.rs`, `tactics.rs`, `pickets.rs`, `support.rs`.
- **Identity:** Factory ~205s, small Infantry screen, Tanks that defend with forward spotters, win the
  first fight at home, then counter-attack the base together with the ally.
- The Infantry rush is OFF (`RUSH_ENABLED=false`); only Derrick scouting still runs in rush.rs.
- `test` alone fails ("sonnet_high is not compiled"): run `arena-worker.sh opus_med test sonnet_high`.

## Round 11 (new seeded maps, genes; hof:prev1 = sonnet_high R10, so both `check` halves are identical)
- **genes.rs (8):** launch_tanks, launch_power, prior_margin, team_power_scale, retreat_ratio, press_ratio,
  infantry_cap, picket_lead. Ported first with identical traces, then defaults changed by hand.
- Evals vs hof:prev1, `mini` (8 games each, noisy):
  | step | 1v1 | 2v2 |
  | :-- | :--: | :--: |
  | Derricks + team loss accounting + Infantry cap 12 | 35.4% | 26.1% |
  | safer Engineers, 2-Tank packets, cap 8, team march | - | 40.7% |
  | stable wave objective (base when ahead) | 36.6% | 36.2% |
  | launch only at even trades or better | - | 54.9% |
  | pickets, no ruin shelling, no kiting in Tank duels | **85.6% (6-0-2)** | **83.7% (5-0-3)** |
- Root causes found in traces (one combined step each, so single effects are not isolated):
  - Home Tanks (vision 30) were shelled from the fog at 54t. Two dug-in pickets ahead of them spot.
  - Any house below 92% HP counted as contested: 14 Tanks shelled one neutral house for minutes.
  - 2v2 prior booked team kills but only our own losses, so waves left while behind.
  - `waited >= 2400` was always true once Tanks existed: waves left with 3-5 Tanks at parity.
  - Wave objective flipped between far enemy Derricks and any unit blinking into view.
  - Derrick scouting stopped at 2 known; the new maps have 2-5 per half. Mirrors of seen ones count.
  - Barracks / Helipad sites used half-tile centres (needs 5x5 clear); far BuildOrders timed out at 11s.

## Older rounds (condensed)
- R10: real ranges are Tank 54 / Bazooka 28. 1v1-only whole-reserve dig-in and `screen_hold`
  (the same rules in 2v2 scored 13% vs 38%), so they are gated by `team`.
- R9: `OrderDedupe` drops orders still being executed. Late game the prior is bounded by sightings.
- R7-8: Factory docking (<40% HP), Artillery (>=330s), Smoke on live targets; all fire rarely.
- REJECTED: standing $500 smoke fund, idle reserve raiding Derricks (R6), post-Factory Infantry cap
  `8 + tanks` (R8, old maps), rush all-in ending at 150s, looser rush wall rule.

## Ideas for Next Round
- Only tested vs sonnet_high's R10 genome this round: check carbon_med and neon_high first.
- APM is still 43-45 of 80: per-Tank facing, field repair, a smoke screen for the counter-attack.
- Timeouts while far ahead (farmland 2v2): search for the last building faster.
- 2v2 still trains ~14 Engineers per player: they die salvaging near the front.
- Factory slips to ~215s+ when an Engineer dies before 180s.
