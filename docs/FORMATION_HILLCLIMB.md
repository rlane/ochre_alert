# Formation System Hill-Climbing Log

This document records the quantitative metric design, deterministic 8-scenario benchmark, and every hill-climbing iteration conducted to fix formation bunching, early stopping, path crossings, and obstacle-snapping in `rts-sim`.

**Benchmark command:**
```bash
cargo test -p rts-sim formation_hillclimb_benchmark -- --nocapture
```
**Source:** [`crates/rts-sim/src/formation.rs`](../crates/rts-sim/src/formation.rs) & [`crates/rts-sim/src/sim.rs`](../crates/rts-sim/src/sim.rs)

---

## 1. Benchmark Suite & Composite Metric (`0..100`)

### 8 Deterministic Scenarios
1. **`inf_12_short_drag`** — 12 Infantry ordered onto a short 8-tile drag line (must wrap cleanly into multi-row ranks).
2. **`inf_20_scrambled_wide_line`** — 20 Infantry with heavily scrambled SoA indices vs a wide 48-tile line (tests optimal non-crossing assignment).
3. **`tank_10_rotate_90deg`** — 10 Tanks rotating 90° from a 2×5 N–S column into a 38-tile E–W firing line.
4. **`tank_10_reverse_180deg`** — 10 Tanks facing East reversing 180° into a 38-tile line directly behind them.
5. **`mixed_12inf_6tank_line`** — 12 Infantry starting ahead of 6 Tanks ordered into a 26-tile combined-arms line (different radii, speeds, and armored front rank).
6. **`inf_16_bunched_fanout`** — 16 tightly clustered Infantry fanning out into a 32-tile spaced line.
7. **`tank_10_near_river_forest`** — 10 Tanks on the 256×256 proving ground (`proving_ground.rs`; until December 2026, the removed Temperate River Town map) ordered onto a 38-tile line partially overlapping the continuous `river_sdf` bank and forest edge.
8. **`heli_6_air_line`** — 6 Helicopters in reversed order forming a 24-tile air strike line.

### Per-Scenario Metrics & Scoring Formula
| Component | Max Pts | Definition |
| :--- | :---: | :--- |
| **`Comp%` (Slot Completion)** | 35 | `%` of units finishing within `<= 0.75` tiles of their assigned formation slot |
| **`Early%` (No Early-Stop Bunching)** | 25 | `25 * (1 - early_stop_pct/100)`, where `early_stop` = unit stopped (`!MOVING`, empty order queue) while `> 1.5` tiles from its slot |
| **`MeanE` (Mean Final Slot Error)** | 20 | Full 20 pts at `mean_err <= 0.25` tiles, linear decay to 0 at `2.50` tiles |
| **`Tort` (Path Tortuosity)** | 10 | Average `arc_len / straight_line_dist` (full 10 pts at `<= 1.15`, linear decay to 0 at `2.00`) |
| **`t95s` (95% Formation Time)** | 10 | Seconds until `>= 95%` of units are within `0.85` tiles vs ideal `t_ideal + 1.5s` (full 10 pts at ratio `<= 1.55`) |
| **Hard Integrity Penalties** | `-∞` | `-10 * FPV` (footprint violations), `-5 * Ovl` (unit overlaps), `-3 * Slo` (overlapping assigned slots), `-2 * Thr` (angular thrash events `> 110°/0.5s`), `-15 * Move%` (still vibrating at settle) |

---

## 2. Iteration-by-Iteration Hill-Climb Progression

### Summary Trajectory
| Iteration | Key Change | Avg Score | Min Case | Comp% (Avg) | Early% (Avg) | MeanE (Avg) | Thr | Ovl | Slo | FPV |
| :---: | :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| **Iter 0** | Baseline (unmodified formation code) | **21.28** | 13.12 | 0.0% | 49.4% | 7.170 | 0 | 0 | 3 | 0 |
| **Iter 1** | Exact Hungarian (`O(N^3)`) squared-distance assignment | **21.12** | 8.50 | 0.0% | 52.2% | 4.000 | 1 | 0 | 3 | 0 |
| **Iter 2** | Radius-aware multi-row archetype grid & non-overlapping terrain snapping | **24.40** | 14.69 | 0.0% | 55.2% | 3.973 | 0 | 0 | **0** | 0 |
| **Iter 3** | Dedicated `UnitOrder::FormationSlot`, `stop_r=0.22`, zero crowd early-stop, pivot-turn & courtesy pass-around | **93.26** | 62.80 | 93.2% | 4.0% | 0.137 | 0 | 0 | **0** | 0 |
| **Iter 4** | Formation settling hysteresis (`0.22..0.34`), re-seating, & moving-ally courtesy yield | **91.73** | 53.10 | 95.3% | **0.0%** | 0.227 | 5 | 0 | **0** | 0 |
| **Iter 5a** | Parked-unit proactive sidestep + Right-Hand Rule (`COLREGs`) passing | **95.56** | 65.87 | **100.0%** | **0.0%** | **0.000** | 16 | 0 | **0** | 0 |
| **Iter 5b (Final)** | Omnidirectional infantry strafe sidestep (no torso spin) + Tank lateral corridor filter | **99.58** | **98.03** | **100.0%** | **0.0%** | **0.000** | **0** | **0** | **0** | **0** |

---

### Iteration 0 — Baseline (Unmodified Code)
Measured before any formation code changes. Confirms the exact player-reported bug: **0.0% of units reached their assigned slot** across all 8 cases, with **20%–87.5%** dropping orders and stopping bunched `> 1.5` tiles away.

```text
Scenario                      Comp%   MeanE    MaxE   Early%  Move%   Tort   t95s   Thr  Ovl  Slo  FPV  Score
------------------------------------------------------------------------------------------------------------------
inf_12_short_drag              0.0%   2.355   4.319    66.7%   0.0%  1.000 20.00s     0    0    0    0  19.63
inf_20_scrambled_wide_line     0.0%   7.036  15.199    65.0%   0.0%  1.004 20.00s     0    0    0    0  18.75
tank_10_rotate_90deg           0.0%   3.388  13.009    20.0%   0.0%  1.017 22.50s     0    0    0    0  30.00
tank_10_reverse_180deg         0.0%  16.347  27.275    30.0%   0.0%  1.062 22.50s     0    0    0    0  27.50
mixed_12inf_6tank_line         0.0%   9.046  30.827    55.6%   0.0%  1.029 22.50s     0    0    0    0  21.11
inf_16_bunched_fanout          0.0%   4.399  10.243    87.5%   0.0%  1.010 20.00s     0    0    0    0  13.12
tank_10_near_river_forest      0.0%   9.301  25.462    50.0%   0.0%  1.087 25.00s     0    0    3    0  13.50
heli_6_air_line                0.0%   5.457  10.832    33.3%   0.0%  1.000 20.00s     0    0    0    0  26.67
------------------------------------------------------------------------------------------------------------------
COMPOSITE AVERAGE SCORE: 21.28 / 100.00
```

**Root Causes Identified:**
1. Raw SoA-order slot assignment caused massive cross-formation traffic jams (`tank_10_reverse_180deg` `MeanE = 16.35`, `mixed` `MaxE = 30.83`).
2. Rigid `sqrt(N)` grid ignored the player's dragged line span, used cramped spacing (`max_r * 2.95`), and snapped obstacle-blocked slots directly on top of each other (`Slo = 3`).
3. `FormationMove` pushed generic `UnitOrder::Move`, triggering `stop_r = 1.6` (0% within `0.75` tiles!) and `crowd_r = 10.5` early crowd-arrival stops whenever any arrived teammate stood ahead.

---

### Iteration 1 — Exact Hungarian / Kuhn-Munkres Assignment
Added `assign_slots_optimal` (`O(N^3)` Kuhn-Munkres on $c_{ij} = \|p_i - s_j\|^2$ for $N \le 64$, greedy + 2-opt fallback for $N > 64$).

```text
Scenario                      Comp%   MeanE    MaxE   Early%  Move%   Tort   t95s   Thr  Ovl  Slo  FPV  Score
------------------------------------------------------------------------------------------------------------------
inf_12_short_drag              0.0%   2.355   4.319    66.7%   0.0%  1.000 20.00s     0    0    0    0  19.63
inf_20_scrambled_wide_line     0.0%   4.481  12.591    65.0%   0.0%  1.005 20.00s     0    0    0    0  18.75
tank_10_rotate_90deg           0.0%   4.759   8.811    80.0%   0.0%  1.016 22.50s     0    0    0    0  15.00
tank_10_reverse_180deg         0.0%   4.232  10.545    40.0%   0.0%  1.148 22.50s     0    0    0    0  25.00
mixed_12inf_6tank_line         0.0%   2.530  10.154    66.7%   0.0%  1.004 22.50s     0    0    0    0  18.33
inf_16_bunched_fanout          0.0%   3.790  10.078    43.8%   0.0%  1.018 20.00s     1    0    0    0  22.06
tank_10_near_river_forest      0.0%   8.553  15.444    70.0%   0.0%  1.060 25.00s     0    0    3    0   8.50
heli_6_air_line                0.0%   1.276   1.503    16.7%   0.0%  1.000 20.00s     0    0    0    0  41.71
------------------------------------------------------------------------------------------------------------------
COMPOSITE AVERAGE SCORE: 21.12 / 100.00
```

**Analysis:** Mean errors dropped **3–4×** on crossing-heavy cases (`tank_10_reverse_180deg` `16.35 -> 4.23`, `mixed` `9.05 -> 2.53`, `heli_6_air_line` `5.46 -> 1.28`), proving mathematically that assignment alone was capped by `stop_r = 1.6` + `crowd_r = 10.5` early stopping and cramped grid layout.

---

### Iteration 2 — Radius-Aware Multi-Row Archetype Layout & Terrain Slot Snapping
Added `compute_formation_assignments`:
- Recovers exact intended drag span `intended_span = spacing * (N - 1)`.
- Separates ground archetypes into tactical ranks (**Tank** front line `4.10`-tile spacing, **Infantry** main line `2.15`-tile spacing, **Engineer** rear support) and **Helicopters** on an independent air layer, wrapping cleanly into multi-row ranks behind Row 0 when `intended_span` is narrow.
- Snaps blocked ground slots (river, cliff, forest, building AABBs) via concentric inland-biased spiral search enforcing mutual slot separation `>= (r_i + r_j) * 1.56` (`Slo = 0`).
- Runs per-archetype Hungarian assignment so Tanks never receive Infantry-sized or forest slots.

```text
Scenario                      Comp%   MeanE    MaxE   Early%  Move%   Tort   t95s   Thr  Ovl  Slo  FPV  Score
------------------------------------------------------------------------------------------------------------------
inf_12_short_drag              0.0%   1.481   1.593    33.3%   0.0%  1.020 20.00s     0    0    0    0  35.72
inf_20_scrambled_wide_line     0.0%   1.514   1.969    35.0%   0.0%  1.012 20.00s     0    0    0    0  35.02
tank_10_rotate_90deg           0.0%   6.276  10.438    70.0%   0.0%  1.018 22.50s     0    0    0    0  17.50
tank_10_reverse_180deg         0.0%   3.466   6.615    80.0%   0.0%  1.167 22.50s     0    0    0    0  14.80
mixed_12inf_6tank_line         0.0%   4.147  10.466    72.2%   0.0%  1.010 22.50s     0    0    0    0  16.94
inf_16_bunched_fanout          0.0%   2.821   6.647    81.2%   0.0%  1.008 20.00s     0    0    0    0  14.69
tank_10_near_river_forest      0.0%  10.486  31.113    20.0%   0.0%  1.074 25.00s     0    0    0    0  30.00
heli_6_air_line                0.0%   1.594   2.143    50.0%   0.0%  1.000 20.00s     0    0    0    0  30.55
------------------------------------------------------------------------------------------------------------------
COMPOSITE AVERAGE SCORE: 24.40 / 100.00
```

**Analysis:** Eliminated all slot overlaps (`Slo: 3 -> 0`) and thrash (`Thr: 1 -> 0`). Every unit in `inf_12_short_drag` walked right up to the `stop_r = 1.60` brick wall (`MaxE = 1.593`), ready for Iteration 3's steering/arrival unlock.

---

### Iteration 3 — Formation-Aware Steering, Exact Arrival & Pivot-Turns
Introduced `UnitOrder::FormationSlot { x, z, facing_rad }`:
- Completely bypasses generic `Move` crowd early-stop (`crowd_r = 10.5`, `direct_arrived_blocker`, `yield_behind_blocker`).
- Tight arrival tolerance `stop_r = 0.22` tiles with smooth arrival deceleration (`decel_r = 1.35` tiles), exact final-step snap onto `(slot_x, slot_z)`, and final hull alignment toward `facing_rad`.
- Pivot-in-place turn for tracked Tanks & Helicopters when `|heading_err| > 0.85` rad (prevents wide looping U-turns on 90°/180° maneuvers).
- Tighter active-transit friendly contact damping (`1.24..1.28`) + courtesy tangential sidestep when head-on blocked.

```text
Scenario                      Comp%   MeanE    MaxE   Early%  Move%   Tort   t95s   Thr  Ovl  Slo  FPV  Score
------------------------------------------------------------------------------------------------------------------
inf_12_short_drag            100.0%   0.003   0.033     0.0%   0.0%  1.070  6.15s     0    0    0    0 100.00
inf_20_scrambled_wide_line   100.0%   0.000   0.000     0.0%   0.0%  1.051  6.75s     0    0    0    0 100.00
tank_10_rotate_90deg         100.0%   0.003   0.029     0.0%   0.0%  1.046 10.90s     0    0    0    0 100.00
tank_10_reverse_180deg       100.0%   0.000   0.000     0.0%   0.0%  1.065  6.15s     0    0    0    0 100.00
mixed_12inf_6tank_line        55.6%   0.898   4.815    22.2%   0.0%  1.177 22.50s     0    0    0    0  62.80
inf_16_bunched_fanout        100.0%   0.000   0.000     0.0%   0.0%  1.075  6.75s     0    0    0    0 100.00
tank_10_near_river_forest     90.0%   0.190   1.863    10.0%   0.0%  1.214 25.00s     0    0    0    0  83.25
heli_6_air_line              100.0%   0.000   0.000     0.0%   0.0%  1.000  4.40s     0    0    0    0 100.00
------------------------------------------------------------------------------------------------------------------
COMPOSITE AVERAGE SCORE: 93.26 / 100.00
```

**Analysis:** Massive **`+68.86`** jump! 6 of 8 scenarios hit a perfect **100.00 / 100.00**. Diagnosis of the two remaining cases (`mixed_12inf_6tank_line` and 1 Tank in `tank_10_near_river_forest`): units that arrived first popped their `FormationSlot` order while teammates were still crossing through their rank, then got nudged `1.8–4.8` tiles off-slot with no way to re-seat.

---

### Iteration 4 → 5a → 5b (Final) — Formation Settling, Re-Seating & Armor-Courtesy Passing
1. **Iter 4 (`91.73`):** Added formation settling hysteresis (`arrive <= 0.22`, hold quietly up to `0.34`, re-seat if displaced `> 0.34`, pop only once nearby teammates finish moving and facing is aligned) + allied foot-soldier separation yield (`0.75/0.25`) to moving Tanks. Dropped `Early%` to **`0.0%`** across all 8 cases, while revealing that parked Infantry at `dist <= 0.34` still stood statically in front of Tanks rolling to the front rank.
2. **Iter 5a (`95.56`):** Added **proactive parked-unit courtesy sidestep** (parked units step perpendicular to an oncoming ally's velocity and smoothly re-seat once it passes) + **COLREGs Right-Hand Rule** for oncoming head-on units + dual-angle detour probing (`44°` / `74°`) for narrow riverbanks. Hit **`100.0%` completion, `0.000` mean/max error, `0.0%` early stops, `0.0%` still-moving** across all 8 scenarios (`tank_10_near_river_forest` jumped `79.93 -> 98.62`), leaving only 16 Infantry torso-spin thrash events in `mixed_12inf_6tank_line`.
3. **Iter 5b (Final — `99.58`):** Kept Infantry/Engineer hull facing steady during lateral courtesy sidesteps (omnidirectional footwork without spinning torso 180° back and forth) and filtered proactive armor-courtesy sidesteps to Tanks whose lateral corridor (`< (r_i + r_tank) * 1.55`) actually intersects the unit. Eliminated **all 16 thrash events (`Thr: 16 -> 0`)**!

```text
Scenario                      Comp%   MeanE    MaxE   Early%  Move%   Tort   t95s   Thr  Ovl  Slo  FPV  Score
------------------------------------------------------------------------------------------------------------------
inf_12_short_drag            100.0%   0.000   0.000     0.0%   0.0%  1.065  5.85s     0    0    0    0 100.00
inf_20_scrambled_wide_line   100.0%   0.000   0.000     0.0%   0.0%  1.051  6.75s     0    0    0    0 100.00
tank_10_rotate_90deg         100.0%   0.000   0.000     0.0%   0.0%  1.088 10.95s     0    0    0    0 100.00
tank_10_reverse_180deg       100.0%   0.000   0.000     0.0%   0.0%  1.089  6.10s     0    0    0    0 100.00
mixed_12inf_6tank_line       100.0%   0.000   0.000     0.0%   0.0%  1.318  8.65s     0    0    0    0  98.03
inf_16_bunched_fanout        100.0%   0.000   0.000     0.0%   0.0%  1.075  6.75s     0    0    0    0 100.00
tank_10_near_river_forest    100.0%   0.000   0.000     0.0%   0.0%  1.267 11.60s     0    0    0    0  98.62
heli_6_air_line              100.0%   0.000   0.000     0.0%   0.0%  1.000  4.40s     0    0    0    0 100.00
------------------------------------------------------------------------------------------------------------------
COMPOSITE AVERAGE SCORE: 99.58 / 100.00
```

---

## 3. WASM Preview Parity & Regression Gates

- Exported **`SimBridge::preview_formation_slots(x0: f32, z0: f32, x1: f32, z1: f32) -> Float32Array`** (`Vec<f32>` of `[x0, z0, x1, z1, ...]`) backed by the exact same `drag_line_to_formation_params` + `compute_formation_assignments` pipeline used by `PlayerCommand::FormationMove`.
- Added automated regression tests in `crates/rts-sim/src/formation.rs` and `crates/rts-wasm/src/lib.rs` enforcing:
  - Composite score `>= 97.0 / 100.0` (actual: **`99.58 / 100.0`**)
  - `early_stop_bunched_pct == 0.0%` across all 8 cases
  - `completion_pct >= 98.0%` (actual: **`100.0%`**) and `mean_err < 0.25` (actual: **`0.000`**)
  - `fp_violations == 0`, `overlap_pairs == 0`, `slot_overlap_pairs == 0`, `thrash_events == 0`
  - Bit-for-bit parity between `preview_formation_slots(x0, z0, x1, z1)` and executed `FormationMove` slots.
