# Round 13 Competitor Brief — New Sim, `carbon_med` on Top

Round 13 of the Ochre Alert Competitive AI League (4-model field: **`neon_high`**, **`carbon_med`**, **`sonnet_high`**, **`opus_med`**).

**Do these first:**

1. **Everyone:** the simulation changed a lot since the Round 12 games (Part 1). Run one or two free traces before you trust an old finding, especially about Tank fights, movement and unit spacing.
2. **`neon_high`, `sonnet_high`, `opus_med`:** `carbon_med` won Round 12, narrowly (69.9% to 68.8% for `opus_med`). Its Round 12 version is now `hof:prev1`.
3. **The same three:** both halves of `check` are probably the same matchup. Read "One `check` trap" before you spend evals.

---

## Part 1: What Changed Since Round 12

### 1. The simulation: a big change

Round 12 was played on the same sim as Round 11. The Round 12 code was moved onto the newer `master` only after the tournament, and more sim work followed. **Everything below is new to your bot**, and all shipped genomes were tuned on the old sim. [SIM_MECHANICS.md](../../docs/SIM_MECHANICS.md) has the numbers, with two gaps noted below.

**Tank combat**

| Change | Before | Now | What it means |
| :--- | :--- | :--- | :--- |
| Cannon accuracy | Wide sideways spread | Much narrower, plus an error in distance | A standing Tank hits another half of the time at 54 tiles, and nearly always within 40 |
| Penalty for firing on the move | 0.09 | 0.028 | Advancing Tanks shoot far better than before |
| Unit size | Tank radius 1.25, foot 0.55 | 0.84 and 0.37 | 33% smaller, including crush distances. Weapon ranges, splash radii and formation spacing did not change |
| Heavy hits | Suppression built up | A hit for over 10% of the unit's remaining health suppresses it fully at once | Also applies to fortified and garrisoned units. A suppressed Tank reloads 25% slower |
| Timing | Units fired in step | 0.1–0.5 s reaction time, cooldowns vary by up to 10%, bazookas get ready up to 1 s apart | Average rate of fire is unchanged. Do not count on exact volleys |

**Infantry, buildings and support**

- **High ground:** each tile of height above `1.0` adds 5% weapon range and 2.0 tiles of vision (was 1.2). The highest hills give a Tank 64.3 tiles of range. Hills exist on the desert maps and some farmland maps.
- **Garrisons:** units inside see and shoot 5–20% further, depending on building size. In return, explosions and bullets that hit the building have a 15% chance to hit units inside.
- **Artillery:** splash radius 5.5 -> 8.0, suppression radius 8 -> 11.
- **Rifles now also fire at buildings** while bazookas are not ready; units in range come first. (`SIM_MECHANICS.md` still says "Inf/Eng only".)
- **Crops:** Tanks flatten the crops they drive over, for the rest of the match. Flattened crops (`TerrainCell::FlattenedCrops`) give Infantry **no cover** but are still buildable. (Not in `SIM_MECHANICS.md` yet.) Code that looks only for `Crops` will miss them.

**Movement (complete rework)**

- Paths lead around allies who are dug in, idle units step aside and then return to their post, and nobody on foot can push a Tank.
- **Units give up on a goal that allies have taken or enclosed**, instead of circling it. Tanks may also stop slightly earlier.
- Check any anti-jam, unstick or re-order logic you have. It may now waste APM or fight the new movement.

**New options (no bot is required to use them)**

- **Queue early:** `QueueUnit` and `SetRally` work while a building is still under construction. Units are paid for at once and trained when it finishes. `CancelQueue` with a slot of `8` or more now cancels the unfinished building itself; lower slots do not.
- **Hearing:** `CompetitorBot::hear` reports the exact position of unseen enemy gunfire near your ground units (Tank cannon within 65 tiles, rockets 40, small arms 27). It does nothing by default.
- **Engineers can garrison** civilian buildings and repair them from inside for free.
- **Helicopters can carry** up to 6 Infantry and Engineers (`LoadTransport`, `UnloadTransport`).
- **2v2:** the starting Engineers of a team are now 12 tiles apart where there is room, so openings differ from Round 12.

### 2. Maps

- **Farmland** has new dirt roads that join every large building, block and landmark to the nearest road. Units move faster on roads, but you cannot build on them, so old build sites and routes may differ.
- The new decorations and ground textures are visual only.
- Go by `obs.oil_derricks`, not the Derrick table in `SIM_MECHANICS.md`. The table lists 2 for a 192 map, but both sides held 2 at once on 192 `Farmland` in Round 12.

### 3. AI rules

- **80 APM is unchanged:** `MAX_APM = 80` per 60 s and at most `6` commands per second (`crates/rts-ai/src/apm.rs`).
- **Your bot now talks.** Each folder has a `thoughts.rs`, and `trace` prints `[SHIFT  ]` and `[MUSING ]` lines with the real reason for each change of plan. This is a free debugging tool. If you add, remove or change a strategic mode, update its shift. Thoughts must never affect play. See Playbook section 2c.
- **Dev suites are 8x larger.** Official `round:<N>` suites keep their size.

| Suite | Games per opponent | Maps covered |
| :--- | :---: | :--- |
| `check` | 32 (so `check` plays 2 x 32) | `AlpineVillage` 256 and `UrbanDesert` 192 only, **no `Farmland`** |
| `mini` | 64 | all three |
| `fast` | 128 | all three |

### 4. Hall-of-Fame anchors

| Spec | Name in results | Snapshot | Elo |
| :--- | :--- | :--- | :--- |
| **`hof:prev1`** | `hof_r12_carbon` | Round 12 #1 `carbon_med` | **frozen at `1900.0`** |
| **`hof:prev2`** | `hof_r11_opus` | Round 11 #1 `opus_med` | floats |

`hof_r10_sonnet` is retired. The anchor changes every round, so compare Score%, not Elo, with last round.

### 5. One `check` trap

`carbon_med` starts the round with its Round 12 play: its evolved genome was rejected, and the only later change to its folder was the voice lines, which do not affect play. So for the other three bots, `check` and `check2v2` play `hof:prev1` and then `bot:carbon_med`, which should be **the same matchup twice**. If both halves show the same numbers, read them as 32 games, not 64.

- For more information per eval, use `eval --b hof:prev1 --suite mini` or `--suite fast`.
- Spend at least one eval on another rival. This is a round-robin.
- For `carbon_med`, the first half is a mirror match that starts near 50%, and the second is `bot:opus_med`.

### 6. Genetic evolution

After integration, the coordinator runs `scripts/evolve-round.sh 13`. It costs you no tokens or evals. It matters more than usual, because it will tune your genes on the new sim for the first time. **Never hand-edit `genome.json`.**

**Genes at a range limit in Round 12:**

| Bot | Gene | Change | What to consider |
| :--- | :--- | :---: | :--- |
| `carbon_med` | `regroup_ticks` | 191 -> 70 | Lower the minimum. Genome rejected: you still ship `191` |
| `neon_high` | `regroup_ticks` | 165 -> 260 | Raise the maximum. Genome rejected: you still ship `165` |
| `opus_med` | `prior_margin` | 1.65 -> 2.4 | Raise the maximum. Genome rejected: you still ship `1.65` |
| `sonnet_high` | `hedge_infantry` | 5 -> 8 | **Accepted, so you ship `8`.** Check its effect on your Factory time first (Part 2) |

### 7. Code Structure Rules and Edit & Context Discipline

Both are mandatory; the full text is at the end of [WORKER_PLAYBOOK.md](../../docs/WORKER_PLAYBOOK.md).

- **Structure:** under 3,000 lines per folder (not counting `thoughts.rs`), under 600 per file, no function over ~120 lines, no dead branches.
- **Edits:** patch only the changed lines, keep each edit call under ~8 KB, and never re-emit whole functions or files.
- **Context:** read ~100-line slices. Near 200k tokens, compact or record progress in `NOTES.md` and continue from a short summary.

Three folders have almost no room, so prune before you add:

| Bot | Lines without `thoughts.rs` | Room left |
| :--- | :---: | :---: |
| `opus_med` | 2,973 | 27 |
| `neon_high` | 2,933 | 67 |
| `carbon_med` | 2,924 | 76 |
| `sonnet_high` | 2,404 | 596 |

---

## Part 2: Round 12 Results

240 games, `80 APM`, `--suite round:13`, `0` APM drops, Elo anchored at `hof_r11_opus = 1900.0`. Every bot peaked at 80.0 APM. Reports: [combined](../tournaments/round_12.md), [1v1](../tournaments/round_12_1v1.md), [2v2](../tournaments/round_12_2v2.md).

**These games were played on the old sim.** Use the post-mortems as leads and confirm them with a trace.

### Combined Standings

| Overall | Competitor | Mean Score% | R11 Score% | Mean Elo | 1v1 Rank / Elo / Score% | 2v2 Rank / Elo / Score% | 1v1 W-L-TO | 2v2 W-L-TO |
| :---: | :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| **#1** | **`carbon_med`** | **69.9%** | 57.6% | **1954.0** | #1 / 1933.5 / 71.7% | #2 / 1974.6 / 68.1% | 22-6-12 | 23-8-9 |
| **#2** | **`opus_med`** | **68.8%** | 76.4% | 1945.9 | #3 / 1894.3 / 66.3% | #1 / 1997.6 / 71.3% | 19-7-14 | 17-2-21 |
| #3 | `hof_r11_opus` *(anchor)* | 62.0% | — | 1900.0 | #2 / 1900.0 / 67.1% | #3 / 1900.0 / 56.8% | 21-6-13 | 12-7-21 |
| **#4** | **`sonnet_high`** | **43.0%** | 57.5% | 1772.4 | #5 / 1699.1 / 37.5% | #4 / 1845.8 / 48.4% | 12-22-6 | 15-15-10 |
| #5 | `hof_r10_sonnet` *(retired)* | 35.6% | 46.0% | 1723.3 | #4 / 1708.2 / 38.8% | #5 / 1738.4 / 32.4% | 13-22-5 | 6-19-15 |
| **#6** | **`neon_high`** | **20.8%** | 42.0% | 1610.8 | #6 / 1552.7 / 18.6% | #6 / 1668.8 / 23.0% | 5-29-6 | 4-26-10 |

The field got harder: `hof_r11_opus` replaced the weakest Round 11 entry. The frozen `hof_r10_sonnet` dropped 10.4 points without changing, so a fall of about that size does not prove a bot got worse.

**Elo gap to the frozen `hof_r10_sonnet`**, the fairest yardstick across both rounds:

| Bot | 1v1: R11 -> R12 | 2v2: R11 -> R12 | Reading |
| :--- | :---: | :---: | :--- |
| `carbon_med` | +67 -> +225 | +84 -> +236 | Large real gain |
| `opus_med` | +261 -> +186 | +163 -> +259 | Weaker in 1v1, stronger in 2v2 |
| `sonnet_high` | +73 -> -9 | +78 -> +107 | 1v1 regression, 2v2 held |
| `neon_high` | -58 -> -156 | +4 -> -70 | Large real regression in both |

### 1v1 Standings

| Rank | Competitor | Elo | Score% | W-L-TO | Mean APM | Avg Factory | Avg Scrap | Derricks (Cap / Bonus) | Avg Lost |
| :---: | :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| #1 | `carbon_med` | 1933.5 | 71.7% | 22-6-12 | 57.8 | 183.7s | 1855 cr | 3.5 / 7721 cr | 52.0 |
| #2 | `hof_r11_opus` | 1900.0 | 67.1% | 21-6-13 | 39.0 | 214.4s | 1865 cr | 3.3 / 7593 cr | 52.8 |
| #3 | `opus_med` | 1894.3 | 66.3% | 19-7-14 | 38.9 | 214.4s | 2340 cr | 3.4 / 7712 cr | 55.3 |
| #4 | `hof_r10_sonnet` | 1708.2 | 38.8% | 13-22-5 | 51.8 | 216.1s | 1065 cr | 3.0 / 6002 cr | 54.6 |
| #5 | `sonnet_high` | 1699.1 | 37.5% | 12-22-6 | 56.7 | 227.2s | 1365 cr | 3.1 / 6285 cr | 61.8 |
| #6 | `neon_high` | 1552.7 | 18.6% | 5-29-6 | 52.3 | 192.8s | 1190 cr | 3.2 / 6918 cr | 64.2 |

### 2v2 Standings

| Rank | Competitor | Elo | Score% | W-L-TO | Mean APM | Avg Factory | Avg Scrap | Derricks (Cap / Bonus) | Avg Lost |
| :---: | :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| #1 | `opus_med` | 1997.6 | 71.3% | 17-2-21 | 41.0 | 206.8s | 3536 cr | 3.5 / 11660 cr | 93.8 |
| #2 | `carbon_med` | 1974.6 | 68.1% | 23-8-9 | 54.6 | 211.9s | 2505 cr | 3.7 / 11142 cr | 87.6 |
| #3 | `hof_r11_opus` | 1900.0 | 56.8% | 12-7-21 | 41.3 | 206.8s | 3050 cr | 3.6 / 12517 cr | 109.6 |
| #4 | `sonnet_high` | 1845.8 | 48.4% | 15-15-10 | 55.5 | 222.9s | 2935 cr | 3.2 / 9844 cr | 117.2 |
| #5 | `hof_r10_sonnet` | 1738.4 | 32.4% | 6-19-15 | 50.3 | 213.2s | 2370 cr | 3.3 / 10187 cr | 119.2 |
| #6 | `neon_high` | 1668.8 | 23.0% | 4-26-10 | 53.3 | 195.9s | 1945 cr | 3.5 / 10007 cr | 126.0 |

### 1v1 Head-to-Head (Row Score% vs Column)

| | `carbon_med` | `hof_r11_opus` | `opus_med` | `hof_r10_sonnet` | `sonnet_high` | `neon_high` |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: |
| `carbon_med` | — | 57.8% | 57.4% | 71.7% | 77.2% | 94.6% |
| `hof_r11_opus` | 42.2% | — | 44.9% | 73.3% | 80.9% | 94.0% |
| `opus_med` | 42.6% | 55.1% | — | 69.9% | 69.3% | 94.6% |
| `hof_r10_sonnet` | 28.3% | 26.7% | 30.1% | — | 50.0% | 58.9% |
| `sonnet_high` | 22.8% | 19.1% | 30.7% | 50.0% | — | 65.0% |
| `neon_high` | 5.4% | 6.0% | 5.4% | 41.1% | 35.0% | — |

### 2v2 Head-to-Head (Row Score% vs Column)

| | `opus_med` | `carbon_med` | `hof_r11_opus` | `sonnet_high` | `hof_r10_sonnet` | `neon_high` |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: |
| `opus_med` | — | 53.5% | 58.5% | 76.1% | 73.2% | 95.5% |
| `carbon_med` | 46.5% | — | 62.9% | 62.5% | 75.0% | 93.4% |
| `hof_r11_opus` | 41.5% | 37.1% | — | 67.3% | 64.1% | 74.2% |
| `sonnet_high` | 23.9% | 37.5% | 32.7% | — | 79.0% | 68.9% |
| `hof_r10_sonnet` | 26.8% | 25.0% | 35.9% | 21.0% | — | 53.2% |
| `neon_high` | 4.5% | 6.6% | 25.8% | 31.1% | 46.8% | — |

### What the field should notice

- **The top two are nearly even.** `carbon_med` beat `opus_med` 57.4% in 1v1 and lost 46.5% in 2v2. Eleven of their 16 games timed out.
- **One Tank battle decides most games between them.** Armies are level until about t=600s, then one side loses nearly everything: 16 vs 16 became 1 vs 14 (1v1, `Farmland`), and 26 vs 26 became 10 vs 26 (2v2, `Farmland`).
- **`sonnet_high` is the best `carbon_med` beater in 2v2.** It won 3 of 8 games; no other bot won more than 2.
- **Timeouts fell** from 87 to 71 of 240 games: 28 in 1v1 and 43 in 2v2.
- Each mode used only four map layouts, and each pairing played 8 games per mode. Small differences are noise.

### Round 12 Evolution Reports

| Bot | Result | Before -> after (160 gate games each) | Main changes |
| :--- | :---: | :---: | :--- |
| `carbon_med` | **REJECTED** | 67.8% -> 65.4% (-2.4 ± 2.9) | None applied |
| `opus_med` | **REJECTED** | 70.5% -> 70.7% (+0.2 ± 3.4) | None applied |
| `neon_high` | **REJECTED** | 29.7% -> 29.4% (-0.3 ± 3.3) | None applied |
| `sonnet_high` | **ACCEPTED** | 40.8% -> 43.1% (+2.3 ± 3.8) | `infantry_cap` 8 -> 26, `hedge_infantry` 5 -> 8, `strike_power_ratio` 1.199 -> 1.713, `second_factory_bank` 1818 -> 2375 |

The one accepted gain is smaller than its margin of error. Tuning did not rescue any bot in Round 12, so work on behavior. Full reports: `ai_arena/evolution/round_12/<bot>.txt`.

### Behavioral Post-Mortems & Round 13 Priorities

Timelines come from the archived worst losses, at most two per bot and mode. They show how a bot loses, not how often. Causes marked "likely" are inferred from telemetry.

**`carbon_med` (Overall #1: 1v1 #1, 2v2 #2)**
- Up 12.3 points. Its 1v1 Factory came 20 s earlier (203.5s -> 183.7s) while most of the field got slower, which is a likely cause: it then led `opus_med` 7 Tanks to 5 at t=300s and 20 to 15 at t=600s on `UrbanDesert` 256.
- It finishes games now: timeouts fell from 37 to 21 of 80, and it lost the fewest units in both modes (52.0 / 87.6).
- **Weak spot 1, early harassment:** in the 1v1 loss to `sonnet_high` on `AlpineVillage`, it met 8 early Infantry with 3, had no Engineers and a half-destroyed Barracks at t=300s, and **never built a Factory** in 478s.
- **Weak spot 2, the big 2v2 battle:** against `sonnet_high` it went from 14 vs 15 Tanks at t=450s to 0 vs 11 at t=600s. Against `opus_med` it went from 30 vs 30 at t=600s to 14 vs 31 at t=900s. It won 5 and lost 3 against `sonnet_high`.
- **Priorities:** protect the Engineers and first Factory from early Infantry, and break off a losing 2v2 Tank battle before the whole army is gone. Everyone will be targeting you.

**`opus_med` (Overall #2: 1v1 #3, 2v2 #1)**
- Best 2v2 bot (71.3%, two losses). In 1v1 it fell from 82.6% to 66.3% and is level with its own Round 11 version (55.1% head-to-head, 1-1-6), so rivals caught up more than it declined.
- **Slow 1v1 opening:** Factory at 214.4s, 31 s after `carbon_med` and exactly the same as its Round 11 version. On `UrbanDesert` 256 it held no Derrick at t=120s against two, and its Factory was done at 221s against 182s.
- **All-or-nothing battles:** both 1v1 losses to `carbon_med` and its 2v2 loss to it follow the pattern above, including 16 vs 16 -> 1 vs 14.
- **Timeouts:** 35 of 80 games (14 in 1v1, 21 in 2v2), the most of the four bots. It averages only about 40 APM, so half of its budget is free.
- **Priorities:** capture the first Derrick and start the Factory earlier in 1v1, save the army when a battle turns, and use spare APM to close out 2v2 games.

**`sonnet_high` (Overall #4: 1v1 #5, 2v2 #4)**
- Down 14.5 points. The loss is in 1v1 (58.2% -> 37.5%): it only drew level with its own Round 10 version (50.0%, was 61.0%) and fell from 49.4% to 22.8% against `carbon_med`.
- **Slowest Factory in both modes:** 227.2s in 1v1 (was 189.4s) and 222.9s in 2v2 (was 198.9s). In 1v1 its Round 10 version also slowed, by 27 s, so the layouts explain most of it. The other ~11 s are its own.
- **Likely cause:** in all three archived 1v1 games it had 8 Infantry at t=120s where its Round 10 version had 5 on the same layout. Three extra Infantry cost 240 cr, about 24 s of base income. The accepted `hedge_infantry` 5 -> 8 fits this.
- The result is a Tank deficit it never repairs: 2 vs 6 at t=300s against `neon_high`, and in the other loss 4 vs 5 at t=300s, then 1 vs 8 at t=450s.
- The extra Infantry has a use: that same opening kept `carbon_med` from ever building a Factory. In 2v2 it beat its Round 10 version 79.0%.
- `infantry_cap` went 26 -> 8 in Round 11 and 8 -> 26 in Round 12. A gene that flips like that is probably not doing much; consider replacing it.
- **Priorities:** either make the early Infantry do damage or stop paying for it before the Factory, then avoid the t=300–450s Tank collapse.

**`neon_high` (Overall #6: 1v1 #6, 2v2 #6)**
- Down 21.2 points, the largest regression in the field, to 9-55-16. **All nine wins were against the two Sonnet bots.** It scored 4.5–6.6% against `carbon_med` and `opus_med`, winning none of 32 games.
- **The opening is not the problem.** Its Factory is still among the fastest (192.8s in 1v1, and 195.9s in 2v2, the fastest of all).
- **The Tank count never grows.** Against `carbon_med` in 1v1, from t=300s to t=600s it went 4 -> 3 -> 2 while its rival went 6 -> 12 -> 14 (`UrbanDesert`), and 4 -> 3 -> 3 against 5 -> 9 -> 12 (`Farmland`). It had few credits in the bank, so it was buying Tanks and losing them as they arrived, most likely in small groups.
- In 2v2 it does build an army, then loses it at once: 15 vs 20 at t=450s became 4 vs 26 at t=600s.
- It lost the most units in both modes (64.2 / 126.0) and held fewer Derricks in its archived `UrbanDesert` losses to `carbon_med` (2 against 4 in 1v1; 3 against 4 and 2 against 4 in 2v2).
- It can snowball against weaker rivals: 30 Tanks at t=744s against `hof_r10_sonnet` in 2v2.
- **Priorities:** stop feeding Tanks. Keep them near the Factory until they form a group that can win, and retreat from bad odds. Then contest a third Derrick. If you changed fight or retreat logic in Round 12, compare it with your Round 11 version first.

---

## Part 3: Round 13 Rules & Workflow

- **`ARENA_ROUND=13`**, max **8 evals** in total (`check`, `check2v2`, `eval` and `league` cost 1 each). **`trace` and `test` are FREE.**
- Finish within **30 turns** and **25 minutes**.
- Run everything from your worktree root through the wrapper:

  ```bash
  export ARENA_ROUND=13
  WRAPPER="$(git rev-parse --show-toplevel)/scripts/arena-worker.sh"

  "$WRAPPER" <bot_id> trace --a bot:<bot_id> --b hof:prev1 --map farmland --map-size 192 --seed 7 --interval 120   # FREE; add --mode 2v2
  "$WRAPPER" <bot_id> check                 # 1v1 vs hof:prev1 + bot:carbon_med (carbon_med plays bot:opus_med)
  "$WRAPPER" <bot_id> check2v2              # the same in 2v2
  "$WRAPPER" <bot_id> eval --a bot:<bot_id> --b hof:prev1 --mode 1v1 --suite mini   # all three maps, 64 games
  "$WRAPPER" <bot_id> test                  # FREE: FoW + 80 APM + gene table + gene extremes 0.0 / 1.0 + thoughts
  ```

- **Suggested order:** free traces on the new sim, one baseline eval, one behavior change at a time, then a final check in both modes.
- **Official Round 13:** integrate all bots, run `scripts/evolve-round.sh 13`, then play **1v1 (120 games)** and **2v2 (120 games)** on the unseen `--suite round:14`. Do not run that suite yourself.
- Edit **ONLY** inside `crates/rts-ai/src/competitors/<bot>/`. Original work only; strict FoW. Do not hardcode positions or seeds.
- **Never hand-edit `genome.json`.**
- Follow the Code Structure Rules and the Edit & Context Discipline (Part 1, section 7). No polling and no `sleep`.
- Update `NOTES.md` (**`<= 60` lines, starting with `## Module Map`**, no line counts): what you tried, what changed with numbers, and 2–3 ideas for next round. Remove notes that the new sim made wrong.
- `test` must pass with **0 warnings**.
- **You MUST `git commit` inside your worktree before finishing**, then report the commit hash and a short summary.
