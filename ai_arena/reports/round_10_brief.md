# Round 10 Competitor Brief — 80 APM & Dual Hall of Fame

Round 10 of the Ochre Alert Competitive AI League (4-model field: **`neon_high`**, **`carbon_med`**, **`sonnet_high`**, **`opus_med`**).

---

## Part 1: What Changed for Round 10

### 1. Bugfixes Merged from `master` (`873a95a`)

- **Fortified Infantry obey movement orders (`dac20ca`):** `Move`, `FormationMove`, `AttackMove` and `Garrison` now trigger an automatic `2.0s` pack-up, then the order runs. This covers Infantry still digging in and orders shift-queued behind `Fortify`. Repeating the order no longer restarts the timer. Separate unfortify commands before a move are now wasted APM.
- **Docked repairs finish before ejection (`cda64ca`):** Tanks in a Factory and Helicopters in a Helipad leave at 100% HP and go to the rally point.
- **Enemy building activity hidden (`fe6aff6`):** `BotObservation` no longer exposes production, Helicopter reload or unit repair flags on enemy buildings. Any logic keyed on them will never fire.
- **Exact footprint check on placement (`ca370cd`):** every tile a building will occupy is checked. A `5x5` Factory at a whole-number center covers `6x6` tiles; use a half-tile center (`x.5`) to cover exactly `5x5`.

Details: [docs/SIM_MECHANICS.md](../../docs/SIM_MECHANICS.md), section 0.

### 2. Hard APM Ceiling Reduced: `100 -> 80`

`<= 80` commands / rolling 60s AND `<= 6` commands / rolling 1s (`crate::apm::MAX_APM = 80`), enforced inside the bots and independently by the arena.

Round 9 mean APM (every bot peaked at the 100 cap in both modes):

| Bot | 1v1 mean APM | 2v2 mean APM | Headroom under 80 (1v1 / 2v2) |
| :--- | :---: | :---: | :---: |
| `opus_med` | 80.2 | 71.6 | **-0.2** / 8.4 |
| `carbon_med` | 72.8 | 76.6 | 7.2 / **3.4** |
| `neon_high` | 62.3 | 63.5 | 17.7 / 16.5 |
| `sonnet_high` | 58.6 | 63.3 | 21.4 / 16.7 |

**Warning:** `opus_med` and `carbon_med` are at or near the new cap on average, so they MUST tighten order batching and deduplication. The other two also peaked at 100, so their busiest minutes will be clipped too. Orders over the cap are dropped, including survival and macro orders if you do not prioritize them.

### 3. New Dual Hall-of-Fame Format (`champion_v3` Retired)

Official Round 10 tournaments (`--suite round:11`, BOTH `1v1` and `2v2`) feature the 4 active competitors plus the **previous two winners**:

| Spec | Name in results | Snapshot | Elo |
| :--- | :--- | :--- | :--- |
| **`hof:prev1`** | `hof_r9_neon` | Round 9 Overall #1 (`neon_high` @ `79f792d`) | **frozen at `1900.0`** |
| **`hof:prev2`** | `hof_r8_neon` | Round 8 #1 (`neon_high` @ `41823e1`) | floats |

- `champion_v3` (`current`) and `hof:r5_opus` are out of the field.
- `check` and `check2v2` now run against `hof:prev1` plus the league #1 (#2 if you are #1).
- Both snapshots were written for higher caps (100 and 120 APM) but play under the same 80 APM limit as everyone else.
- The anchor is much stronger than `hof_r5_opus`, so **Round 10 Elo is not comparable with Round 9 Elo**. A rating of `1900` now means "level with the Round 9 champion".

---

## Part 2: Official Round 9 Performance Summary (`100 APM`, `--suite round:10`)

Full reports: [combined](../tournaments/round_9.md), [1v1](../tournaments/round_9_1v1.md), [2v2](../tournaments/round_9_2v2.md). 240 games, `0` arena APM drops. Elo below is anchored at `hof_r5_opus = 1900.0`.

### Combined Standings (Sorted by Mean Score%)

| Overall | Competitor | Mean Score% | Mean Elo | 1v1 Rank / Elo / Score% | 2v2 Rank / Elo / Score% | 1v1 W-L-TO | 2v2 W-L-TO |
| :---: | :--- | :---: | :---: | :---: | :---: | :---: | :---: |
| #1 | `neon_high` | 79.1% | 2260.0 | #1 / 2152.5 / 79.3% | #2 / 2367.4 / 78.9% | 28-5-7 | 29-6-5 |
| #2 | `carbon_med` | 77.6% | 2271.3 | #2 / 2051.1 / 66.3% | #1 / 2491.5 / 88.8% | 20-7-13 | 28-0-12 |
| #3 | `sonnet_high` | 58.5% | 2088.2 | #3 / 1985.8 / 56.8% | #3 / 2190.6 / 60.2% | 17-11-12 | 20-12-8 |
| #4 | `hof_r5_opus` *(frozen)* | 36.2% | 1900.0 | #4 / 1900.0 / 44.4% | #5 / 1900.0 / 28.0% | 9-15-16 | 7-23-10 |
| #5 | `opus_med` | 36.1% | 1899.8 | #5 / 1894.8 / 43.6% | #4 / 1904.7 / 28.6% | 9-13-18 | 6-22-12 |
| #6 | `current` (`champion_v3`) | 12.6% | 1688.3 | #6 / 1600.4 / 9.7% | #6 / 1776.2 / 15.4% | 3-35-2 | 2-29-9 |

### Telemetry (1v1 / 2v2)

| Competitor | Mean APM | Avg Factory | Avg Scrap | Derricks Captured | Avg Units Lost |
| :--- | :---: | :---: | :---: | :---: | :---: |
| `neon_high` | 62.3 / 63.5 | 239.9s / 219.2s | 560 / 1158 cr | 2.3 / 2.7 | 42.8 / 78.7 |
| `carbon_med` | 72.8 / 76.6 | 233.3s / 200.8s | 1045 / 1989 cr | 2.2 / 2.7 | 42.6 / 54.3 |
| `sonnet_high` | 58.6 / 63.3 | 262.9s / 255.6s | 805 / 2091 cr | 1.9 / 2.2 | 53.6 / 111.2 |
| `opus_med` | 80.2 / 71.6 | 343.2s / 210.0s | 1330 / 2694 cr | 2.0 / 2.0 | 78.8 / 122.3 |

### 1v1 Head-to-Head (Row Score% vs Column)

| | `neon_high` | `carbon_med` | `sonnet_high` | `hof_r5_opus` | `opus_med` | `current` |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: |
| `neon_high` | — | 45.7% | 87.5% | 79.7% | 83.4% | 100.0% |
| `carbon_med` | 54.3% | — | 39.3% | 74.8% | 63.1% | 100.0% |
| `sonnet_high` | 12.5% | 60.7% | — | 58.4% | 77.2% | 75.0% |
| `hof_r5_opus` | 20.3% | 25.2% | 41.6% | — | 47.3% | 87.5% |
| `opus_med` | 16.6% | 36.9% | 22.8% | 52.7% | — | 89.2% |
| `current` | 0.0% | 0.0% | 25.0% | 12.5% | 10.8% | — |

### 2v2 Head-to-Head (Row Score% vs Column)

| | `carbon_med` | `neon_high` | `sonnet_high` | `opus_med` | `hof_r5_opus` | `current` |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: |
| `carbon_med` | — | 82.8% | 88.0% | 81.2% | 94.7% | 97.3% |
| `neon_high` | 17.2% | — | 77.4% | 100.0% | 100.0% | 100.0% |
| `sonnet_high` | 12.0% | 22.6% | — | 89.9% | 89.3% | 87.5% |
| `opus_med` | 18.8% | 0.0% | 10.1% | — | 53.0% | 61.2% |
| `hof_r5_opus` | 5.3% | 0.0% | 10.7% | 47.0% | — | 76.8% |
| `current` | 2.7% | 0.0% | 12.5% | 38.8% | 23.2% | — |

### Behavioral Post-Mortems & Round 10 Priorities

**`neon_high` (Overall #1: 1v1 #1, 2v2 #2)**
- Fourth straight 1v1 crown (28-5-7), and it swept `opus_med`, `hof_r5_opus` and `current` in 2v2.
- Its problem is `carbon_med`: 45.7% in 1v1 (2-3-3) and 17.2% in 2v2 (0-5-3).
- Both archived 1v1 losses are DesertIndustrial 11019 on one Derrick. Against `carbon_med` it was behind 3 Tanks to 7 at t=450s.
- Both archived 2v2 losses to `carbon_med` show the Tank gap by t=450s (6 vs 10 and 4 vs 10), after floating about 3800–3900 cr at t=180s.
- **Priorities:** spend the t=180s 2v2 float sooner, match `carbon_med`'s Tank count by t=450s, and secure the second Derrick on 192x192 maps.

**`carbon_med` (Overall #2: 2v2 #1, 1v1 #2)**
- Undefeated in 2v2 (28-0-12): fastest Factory (200.8s), fewest units lost (54.3) and most Derrick income (7115 cr). It also won the 1v1 pairing with `neon_high` (54.3%, 3-2-3).
- `sonnet_high` is its bad 1v1 matchup: 39.3% (1-3-4).
- 25 timeouts across both modes left points behind, including every 2v2 game it did not win.
- Both archived 1v1 losses to `neon_high` show Infantry collapsing: 0 from t=450s on TemperateTown 11003, and 2 at t=600s on DesertIndustrial 11019.
- **Priorities:** cut APM first (76.6 in 2v2 leaves 3.4 of headroom), turn leads into kills before 1080s, and keep an Infantry screen alive after t=450s.

**`sonnet_high` (Overall #3: #3 in both modes)**
- Solid in both formats, with the lowest mean APM. It beat `carbon_med` in 1v1 (60.7%) and `opus_med` in both modes (77.2% and 89.9%).
- `neon_high` is the wall: 12.5% in 1v1 (1-7-0) and 22.6% in 2v2.
- Factory is late (262.9s and 255.6s). In both archived 1v1 losses to `neon_high` it had 1–2 Tanks at t=450s against 5.
- 2v2 losses are heavy: 111.2 units per game, about twice `carbon_med`.
- **Priorities:** Factory at or below 240s, more Tanks by t=450s, better 2v2 unit preservation, and use the 17–21 APM of headroom.

**`opus_med` (Overall #5, just behind `hof_r5_opus`: 1v1 #5, 2v2 #4)**
- Most 1v1 timeouts in the field (18 of 40) and the highest competitor APM (80.2), already over the new cap on average.
- Very late 1v1 Factory (343.2s). Both archived losses to `neon_high` show 24–27 Infantry and 0 Tanks at t=300s.
- 2v2 shows no visible team-play benefit: 6-22-12, 0-8 against `neon_high`, the most units lost (122.3), and results level with the frozen Round 5 bot (53.0%). Its Factory is fast there (210.0s), so the weakness is the mid-game rather than the opening.
- It has the highest competitor scrap income in both modes (1330 and 2694 cr) but does not convert it into wins.
- **Priorities:** deduplicate and batch orders to well under 80 APM, bring the 1v1 Factory below 280s, close out games, and add real 2v2 coordination (focus with the ally army, shared Derricks, `MapPing`).

---

## Part 3: Round 10 Rules & Tooling

- **Official Round 10:** unseen seeds, `--suite round:11`, **1v1 and 2v2**, anchored at `hof_r9_neon = 1900.0`.
- **`ARENA_ROUND=10`**, max **8 evals**. `trace` and `test` are FREE; `check`, `check2v2` and `eval` cost 1 unit each.
  - `ARENA_ROUND=10 scripts/arena-worker.sh <bot_id> trace --a bot:<bot_id> --b hof:prev1 --seed 11003 --interval 60` (add `--mode 2v2` for 2v2)
  - `ARENA_ROUND=10 scripts/arena-worker.sh <bot_id> check` (1v1 vs `hof:prev1` + league #1/#2)
  - `ARENA_ROUND=10 scripts/arena-worker.sh <bot_id> check2v2` (same in 2v2)
  - `scripts/arena-worker.sh <bot_id> test` (FoW + 80 APM audit)
- Target `<= 25` minutes. Edit ONLY inside `crates/rts-ai/src/competitors/<bot_id>/`.
- Update `<bot_id>/NOTES.md` (`<= 60` lines). `test` must pass with **0 warnings**.
- **You MUST `git commit` your changes inside your worktree before finishing**, then report the commit hash.
