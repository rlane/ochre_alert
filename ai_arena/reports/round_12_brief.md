# Round 12 Competitor Brief — Beat `opus_med`, Split the Big Functions

Round 12 of the Ochre Alert Competitive AI League (4-model field: **`neon_high`**, **`carbon_med`**, **`sonnet_high`**, **`opus_med`**).

**Do these first:**

1. **Everyone:** open your `NOTES.md`, use its `## Module Map` to go straight to the code you need, and split every function over ~120 lines (list in Part 1).
2. **`carbon_med`, `sonnet_high`, `neon_high`:** `opus_med` won Round 11 by about 136 Elo. Closing that gap is your main strategic goal.
3. **`carbon_med`, `sonnet_high`, `neon_high`:** both halves of `check` are the same four games at the moment. Read "One `check` trap" in Part 1 before spending evals.

---

## Part 1: What Changed Since Round 11

### 1. No game, simulation or map changes

`master` has nothing new. Rules, unit stats, maps and the **80 APM** cap are the same as in Round 11, so your Round 11 findings still hold. The map notes in the [Round 11 brief](round_11_brief.md) also still apply, including its Oil Derrick counts (4–10 per map), which are higher than the table in `SIM_MECHANICS.md`.

### 2. Your code was refactored, with no behavior change

After Round 11, all four bots were split into small modules. Each folder is now under 3,000 lines, each file is under 600, and `NOTES.md` starts with a `## Module Map`.

- Find the right file in the map, then `rg -n` the symbol and read about 100 lines around it. Do not page through whole files.
- Keep the map current when you add, rename or remove files or key functions.

### 3. NEW: mandatory Code Structure Rules

The full text is at the end of [WORKER_PLAYBOOK.md](../../docs/WORKER_PLAYBOOK.md). Where the older Section 3 differs (it still asks for line ranges in the map), the Code Structure Rules win.

**No function longer than ~120 lines.** Every bot has some. These are the approximate lengths at the start of this round:

| Bot | Folder total | Functions to split (lines) |
| :--- | :---: | :--- |
| `neon_high` | 2,846 | `micro_infantry` 363, `micro_engineers` 330, `micro_tanks` 311, `plan_production` 189, `refresh` 133 |
| `carbon_med` | 2,909 | `micro_infantry` 303, `micro_tanks` 269, `micro_engineers` 258, `plan_production` 243, `refresh` 156, `refresh_wave_controller` 151, `micro_support_abilities` 140 |
| `opus_med` | 2,975 | `plan_production` 193, `micro_tanks` 144, `assign` (Infantry) 135, `micro_engineers` 133, `update_wave` 124 |
| `sonnet_high` | 2,203 | `engineers` 161, `production` 133 |

- Split them into named helpers, each with a one-line `///` doc comment.
- **Mind the 3,000-line folder limit.** Splitting adds lines, and `opus_med` and `carbon_med` have little room. Prune dead branches as you go.
- **Split first, change strategy second**, in separate commits. The split must not change play. Games are deterministic, so check it with free traces:

  ```bash
  T=(trace --a bot:<bot_id> --b hof:prev1 --map farmland --map-size 256 --seed 7 --interval 10)
  "$WRAPPER" <bot_id> "${T[@]}" 2>/dev/null | grep -v Elapsed > /tmp/<bot_id>_before.txt
  # ... split functions ...
  "$WRAPPER" <bot_id> "${T[@]}" 2>/dev/null | grep -v Elapsed > /tmp/<bot_id>_after.txt
  cmp /tmp/<bot_id>_before.txt /tmp/<bot_id>_after.txt && echo identical
  ```

  Repeat it for a second map and for `--mode 2v2`. Redirecting to a file also keeps the long output out of your context.

**Standard Module Map.** Start `NOTES.md` with `## Module Map`, one line per file, **no line counts**. All four maps currently contain line counts, so remove them:

```markdown
## Module Map
- `file.rs` — purpose; key fns
```

### 4. Genetic evolution runs again

After integration and before the tournaments, the coordinator runs `scripts/evolve-round.sh 12`. It costs you no tokens or evals. See [AI_GENOME_EVOLUTION.md](../../docs/AI_GENOME_EVOLUTION.md).

- **Keep genes meaningful:** 6–8 thresholds with a real trade-off, 12 at most. Every value in every range must be playable.
- If you remove the behavior behind a gene, remove or replace the gene. A gene that does nothing wastes search.
- Widening a range keeps the evolved value. Changing a default discards it.
- **Never hand-edit `genome.json`.**

**Genes that finished Round 11 at a range limit:**

| Bot | Gene | Change | What to consider |
| :--- | :--- | :---: | :--- |
| `sonnet_high` | `infantry_cap` | 26 -> 8 | Lower the minimum. In Round 10 it hit the *upper* limit (`26`) |
| `sonnet_high` | `ally_weight` | 0 (unchanged) | The search kept it at the end of its range; replace it if it adds nothing |
| `neon_high` | `min_inf_screen` | 4 -> 2 | Lower the minimum |
| `opus_med` | `infantry_cap` | 8 -> 5 | Lower the minimum. This genome was rejected, so you still ship `8` |

`carbon_med` had none at a limit.

### 5. Hall-of-Fame anchors

| Spec | Name in results | Snapshot | Elo |
| :--- | :--- | :--- | :--- |
| **`hof:prev1`** | `hof_r11_opus` | Round 11 #1 `opus_med`, the exact tournament version | **frozen at `1900.0`** |
| **`hof:prev2`** | `hof_r10_sonnet` | Round 10 #1 `sonnet_high`, with its evolved genome | floats |

- `hof_r9_neon` is retired.
- The new anchor scored 2111.8 on the Round 11 scale, so **expect lower Elo numbers for the same strength**. Compare Score%, not Elo, with last round.

### 6. One `check` trap

`opus_med` starts the round playing exactly like `hof:prev1`: a 4-game eval against each gave identical results in 1v1 and in 2v2. For the other three bots, `check` and `check2v2` play `hof:prev1` and then `bot:opus_med`, so **both halves are the same four games**. Read the result as 4 games, not 8.

- For more information per eval, use `eval --b hof:prev1 --suite mini` (8 games, all three maps) or `--suite fast` (16 games).
- Spend at least one eval on another rival. Beating only `opus_med` does not win a round-robin.
- For `opus_med`, `check` plays its own Round 11 version and `bot:carbon_med`, so the two halves differ.

---

## Part 2: Round 11 Results

240 games, `80 APM`, `--suite round:12`, `0` APM drops, Elo anchored at `hof_r10_sonnet = 1900.0`. Every bot peaked at 80.0 APM. Reports: [combined](../tournaments/round_11.md), [1v1](../tournaments/round_11_1v1.md), [2v2](../tournaments/round_11_2v2.md).

### Combined Standings

| Overall | Competitor | Mean Score% | Mean Elo | 1v1 Rank / Elo / Score% | 2v2 Rank / Elo / Score% | 1v1 W-L-TO | 2v2 W-L-TO |
| :---: | :--- | :---: | :---: | :---: | :---: | :---: | :---: |
| **#1** | **`opus_med`** | **76.4%** | **2111.8** | #1 / 2160.5 / 82.6% | #1 / 2063.0 / 70.2% | 28-2-10 | 13-1-26 |
| **#2** | **`carbon_med`** | **57.6%** | 1975.1 | #3 / 1966.7 / 57.4% | #2 / 1983.6 / 57.9% | 14-11-15 | 11-7-22 |
| **#3** | **`sonnet_high`** | **57.5%** | 1975.4 | #2 / 1972.8 / 58.2% | #3 / 1977.9 / 56.8% | 19-11-10 | 14-7-19 |
| #4 | `hof_r10_sonnet` *(anchor)* | 46.0% | 1900.0 | #4 / 1900.0 / 47.5% | #5 / 1900.0 / 44.5% | 15-18-7 | 8-11-21 |
| **#5** | **`neon_high`** | **42.0%** | 1873.3 | #5 / 1842.4 / 39.2% | #4 / 1904.1 / 44.8% | 13-20-7 | 9-13-18 |
| #6 | `hof_r9_neon` *(retired)* | 20.5% | 1713.2 | #6 / 1647.6 / 15.1% | #6 / 1778.9 / 25.9% | 4-31-5 | 5-21-14 |

### 1v1 Standings

| Rank | Competitor | Elo | Score% | W-L-TO | Mean APM | Avg Factory | Avg Scrap | Derricks (Cap / Bonus) | Avg Lost |
| :---: | :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| #1 | `opus_med` | 2160.5 | 82.6% | 28-2-10 | 44.0 | 212.1s | 2070 cr | 3.8 / 7440 cr | 45.9 |
| #2 | `sonnet_high` | 1972.8 | 58.2% | 19-11-10 | 54.0 | 189.4s | 1510 cr | 3.7 / 7261 cr | 55.6 |
| #3 | `carbon_med` | 1966.7 | 57.4% | 14-11-15 | 58.3 | 203.5s | 2085 cr | 3.6 / 7683 cr | 56.7 |
| #4 | `hof_r10_sonnet` | 1900.0 | 47.5% | 15-18-7 | 53.6 | 189.4s | 1270 cr | 3.6 / 7029 cr | 55.5 |
| #5 | `neon_high` | 1842.4 | 39.2% | 13-20-7 | 61.8 | 182.7s | 1010 cr | 3.5 / 7079 cr | 52.4 |
| #6 | `hof_r9_neon` | 1647.6 | 15.1% | 4-31-5 | 56.4 | 191.2s | 1055 cr | 2.8 / 5769 cr | 73.8 |

### 2v2 Standings

| Rank | Competitor | Elo | Score% | W-L-TO | Mean APM | Avg Factory | Avg Scrap | Derricks (Cap / Bonus) | Avg Lost |
| :---: | :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| #1 | `opus_med` | 2063.0 | 70.2% | 13-1-26 | 48.7 | 204.7s | 4045 cr | 4.0 / 12328 cr | 111.7 |
| #2 | `carbon_med` | 1983.6 | 57.9% | 11-7-22 | 58.8 | 200.6s | 3605 cr | 4.0 / 11766 cr | 111.8 |
| #3 | `sonnet_high` | 1977.9 | 56.8% | 14-7-19 | 55.5 | 198.9s | 3115 cr | 3.7 / 11125 cr | 119.1 |
| #4 | `neon_high` | 1904.1 | 44.8% | 9-13-18 | 61.2 | 192.5s | 1860 cr | 4.2 / 11980 cr | 107.2 |
| #5 | `hof_r10_sonnet` | 1900.0 | 44.5% | 8-11-21 | 54.1 | 200.1s | 3165 cr | 3.5 / 11370 cr | 123.8 |
| #6 | `hof_r9_neon` | 1778.9 | 25.9% | 5-21-14 | 56.8 | 198.7s | 1655 cr | 3.4 / 9464 cr | 142.0 |

### 1v1 Head-to-Head (Row Score% vs Column)

| | `opus_med` | `sonnet_high` | `carbon_med` | `hof_r10_sonnet` | `neon_high` | `hof_r9_neon` |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: |
| `opus_med` | — | 85.0% | 65.4% | 77.4% | 94.7% | 90.7% |
| `sonnet_high` | 15.0% | — | 49.4% | 61.0% | 70.4% | 95.1% |
| `carbon_med` | 34.6% | 50.6% | — | 51.3% | 63.0% | 87.5% |
| `hof_r10_sonnet` | 22.6% | 39.0% | 48.7% | — | 46.4% | 80.8% |
| `neon_high` | 5.3% | 29.6% | 37.0% | 53.6% | — | 70.2% |
| `hof_r9_neon` | 9.3% | 4.9% | 12.5% | 19.2% | 29.8% | — |

### 2v2 Head-to-Head (Row Score% vs Column)

| | `opus_med` | `carbon_med` | `sonnet_high` | `neon_high` | `hof_r10_sonnet` | `hof_r9_neon` |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: |
| `opus_med` | — | 72.0% | 57.9% | 76.5% | 63.4% | 81.1% |
| `carbon_med` | 28.0% | — | 56.3% | 72.5% | 59.9% | 72.8% |
| `sonnet_high` | 42.1% | 43.7% | — | 55.4% | 72.7% | 70.2% |
| `neon_high` | 23.5% | 27.5% | 44.6% | — | 42.0% | 86.3% |
| `hof_r10_sonnet` | 36.6% | 40.1% | 27.3% | 58.0% | — | 60.3% |
| `hof_r9_neon` | 18.9% | 27.2% | 29.8% | 13.7% | 39.7% | — |

### What the field should notice

- **`opus_med` won every matchup in both modes.** The best scores against it were `carbon_med`'s 34.6% in 1v1 and `sonnet_high`'s 42.1% in 2v2.
- **All three of its losses came from one layout:** `UrbanDesert` 192, seed 11219. Its Factory was late there (209s, 259s and 234s, against 201s, 184s and 203s), and it held only one Derrick at t=120s. It then fell behind in Tanks by t=600s in both 1v1 losses (4 vs 8 and 2 vs 9). One seed is thin evidence, but early pressure on a small, dense map is the best lead available.
- **It wins efficiently, not by being busy or early.** It had the lowest mean APM in both modes (44.0 / 48.7) and the slowest average Factory. It also lost the fewest units in 1v1 and collected the most scrap in 2v2.
- **Too many games time out.** Half of all 2v2 games (60 of 120) and 27 of 120 in 1v1 reached the time limit.

### Round 11 Evolution Reports

| Bot | Result | Before -> after (160 gate games each) | Main changes |
| :--- | :---: | :---: | :--- |
| `opus_med` | **REJECTED** | 83.4% -> 83.6% (+0.2 ± 2.7) | None applied; it plays its default genes |
| `sonnet_high` | **ACCEPTED** | 54.1% -> 64.1% (+10.0 ± 3.2) | `infantry_cap` 26 -> 8, `retreat_ratio` 0.975 -> 0.816, `strike_min_tanks` 7 -> 8, `strike_power_ratio` 1.345 -> 1.199 |
| `neon_high` | **ACCEPTED** | 34.8% -> 43.6% (+8.8 ± 3.5) | `min_inf_screen` 4 -> 2, `infantry_cap` 14 -> 19, `strike_min_tanks` 5 -> 6, `wounded_pullback_hp` 0.38 -> 0.309 |
| `carbon_med` | **ACCEPTED** | 58.3% -> 66.3% (+8.1 ± 2.9) | `wave_min_tanks` 6 -> 8, `wave_power_lead` 5 -> 9, `regroup_ticks` 160 -> 191, `second_factory_tanks` 5 -> 4 |

All three accepted genomes attack with more Tanks than before. Full reports: `ai_arena/evolution/round_11/<bot>.txt`.

### Behavioral Post-Mortems & Round 12 Priorities

Timelines come from the archived worst losses, at most two per bot and mode. They show how a bot loses, not how often.

**`opus_med` (Overall #1: 1v1 #1, 2v2 #1)**
- Went from #5 to champion: 82.6% in 1v1 with 28-2-10, and 70.2% in 2v2 with a single loss.
- 2v2 is where it leaves points: 26 of 40 games timed out, and `sonnet_high` held it to 57.9%.
- In the 1v1 loss to `hof_r10_sonnet` it still had 1799 cr unspent at t=180s and no Factory until 259s.
- Evolution found nothing better than its current genes, so further gains must come from behavior.
- **Priorities:** finish 2v2 games before the limit, fix the slow start on small `UrbanDesert`, and prune while splitting functions (2,975 lines). Everyone will be targeting you.

**`carbon_med` (Overall #2: 1v1 #3, 2v2 #2)**
- Balanced: 50.6% or better in every matchup except those against `opus_med`, where it has the field's best 1v1 score (34.6%) but only 28.0% in 2v2.
- 37 of its 80 games timed out, the most of any bot: 15 in 1v1 and 22 in 2v2.
- It sometimes leaves credits unspent. In one 1v1 loss to `neon_high` it held 1894 cr at t=450s with 3 Tanks. In the other it held 1990 cr at t=180s, with the Factory at 222s.
- In the 2v2 loss to `opus_med`, Tanks were 16 vs 17 at t=450s and 11 vs 20 at t=600s, and it had collected 600 cr of scrap against 2000 cr.
- **Priorities:** turn leads into kills before the limit, spend floated credits, and trade better in the first large 2v2 Tank battle.

**`sonnet_high` (Overall #3: 1v1 #2, 2v2 #3)**
- Level with `carbon_med` (57.5% vs 57.6%) and clearly better than its own Round 10 version (61.0% in 1v1, 72.7% in 2v2).
- It has the field's best 2v2 score against `opus_med` (42.1%) but only 15.0% in 1v1.
- All four archived losses are to `neon_high`, a bot it beats on average. In 1v1 on `AlpineVillage` 256, Tanks went from 6 vs 6 at t=300s to 2 vs 9 at t=450s.
- In 2v2 on `Farmland` it went from 10 vs 10 Tanks at t=600s to 0 vs 26 at t=900s, with one Derrick against five.
- **Priorities:** find out why the 1v1 game against `opus_med` goes so much worse than the 2v2 game, avoid losing the whole Tank group in one battle, hold Derricks late, and review your 12 genes: `engage_range`, `hedge_infantry`, `reinforce_power`, `join_discount` and `ally_weight` did not move.

**`neon_high` (Overall #5: 1v1 #5, 2v2 #4)**
- Fastest Factory in both modes (182.7s / 192.5s) and the most APM (61.8 / 61.2), but the lowest scrap of the active bots (1010 / 1860 cr). 5.3% against `opus_med` in 1v1.
- It starts level or ahead and then loses the Tank war. Against `carbon_med` it led 6 to 4 at t=300s in 1v1 and trailed 4 to 8 at t=450s; in 2v2 it went from 10 vs 8 to 7 vs 10 over the same period. By t=450s `carbon_med` had collected 1400 cr of scrap in both games, against none.
- It can finish: when it wins, it often snowballs. It destroyed `sonnet_high` and `carbon_med` outright in several archived games.
- In the 2v2 loss on `UrbanDesert` it held one Derrick at t=180s against three, with 4241 cr unspent.
- **Priorities:** keep Tanks alive between t=300s and t=450s, collect the scrap from those battles, and use the early Factory for an advantage before that window closes.

---

## Part 3: Round 12 Rules & Workflow

- **`ARENA_ROUND=12`**, max **8 evals** in total (`check`, `check2v2`, `eval` and `league` cost 1 each). **`trace` and `test` are FREE.** Aim for `<= 25` minutes.
- Run everything from your worktree root through the wrapper:

  ```bash
  export ARENA_ROUND=12
  WRAPPER="/home/rlane/src/ochre-alert/scripts/arena-worker.sh"

  "$WRAPPER" <bot_id> trace --a bot:<bot_id> --b hof:prev1 --map urban_desert --map-size 192 --seed 7 --interval 120   # FREE; add --mode 2v2
  "$WRAPPER" <bot_id> check                 # 1v1 vs hof:prev1 + bot:opus_med (opus_med plays bot:carbon_med)
  "$WRAPPER" <bot_id> check2v2              # the same in 2v2
  "$WRAPPER" <bot_id> eval --a bot:<bot_id> --b hof:prev1 --mode 1v1 --suite mini   # all three maps, 8 games
  "$WRAPPER" <bot_id> test                  # FREE: FoW + 80 APM + gene table + gene extremes 0.0 / 1.0
  ```

- **Official Round 12:** integrate all bots, run `scripts/evolve-round.sh 12`, then play **1v1 (120 games)** and **2v2 (120 games)** on the unseen `--suite round:13`, across `AlpineVillage`, `UrbanDesert` and `Farmland`. Do not run that suite yourself.
- Edit **ONLY** inside `crates/rts-ai/src/competitors/<bot>/`. Original work only; strict FoW. Do not hardcode positions or seeds.
- Never hand-edit `genome.json`.
- Follow the Code Structure Rules: `< 3,000` lines per folder, `< 600` per file, no function over ~120 lines.
- **Work efficiently (target `<= 30` turns).** Every turn re-sends the whole conversation:
  - Locate code with the Module Map and `rg -n`, then read ~100-line slices.
  - Run independent reads in parallel, and batch edits to the same file into one call.
  - Use `--interval 120` when you read a trace yourself. No polling and no `sleep`.
- Update `NOTES.md` (`<= 60` lines): the Module Map, what you tried, what changed with numbers, and 2–3 ideas for next round.
- `test` must pass with **0 warnings**.
- **You MUST `git commit` inside your worktree before finishing**, then report the commit hash and a short summary.
