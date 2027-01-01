# Why `neon_high` Fell to #5 (Rounds 33–37)

Code is cited at `54baf0b`. Bot paths are relative to `crates/rts-ai/src/competitors/neon_high/`. Worker logs are in `~/.gemini/antigravity-cli/brain/<session>/.system_generated/`; the sessions are listed in the appendix. Nothing was run for this report: every number comes from existing logs, JSON files and git history, or is marked as an estimate.

---

## 1. Verdict

`neon_high` did not fall because the model plays or codes worse than its peers. It fell in **two steps, R33 and R36**, and none of its work in between or since has made up the loss.

| Question | Answer |
| :--- | :--- |
| How far did it fall? | League 31.4 (R32) → 18.1 (R37). Over the same rounds `helium_high` went 24.5 → 25.9 and `sonnet_high` 24.0 → 25.0 |
| Is it weaker than its peers head to head? | **No.** R33–R37: 40-37-3 against `sonnet_high`, 37-34-9 against `helium_high` |
| Where does it lose? | Against `opus_med` and its Hall-of-Fame copies (11.1%), and since R36 against the exploiters |
| Main cause | **How it tests and ships changes.** 56% of its edit volume went into `air`, which went from 16.0 to 18.6. It shipped a harmful R36 version on one narrow test, and discarded its R37 work on a test that counted the same games twice |
| Second cause | **Old code with no room left.** 5,384 of 5,500 lines, built for the rules before R33 |
| Recommendation | **Authorize a clean-slate rewrite, but not inside a 35-minute round** (section 6) |

**How sure is this?** The R37 gap to `helium_high` is 7.8 league points and to `sonnet_high` 6.9. The standard error of such a difference is about 4.1, so one round alone is weak evidence (z ≈ 1.7–1.9). The five-round pattern is stronger. That Neon High is the stronger underlying model is taken from the question; nothing in the repository measures it.

---

## 2. Where the points went

### 2.1 League history

| | R28 | R29 | R30 | R31 | R32 | R33 | R34 | R35 | R36 | R37 |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| League (rank) | **58.6 (1)** | 46.3 (2) | 49.2 (2) | 34.6 (2) | 31.4 (3) | 8.9 (5) † | 17.1 (4) † | 25.6 (4) | 18.5 (5) | 18.1 (5) |
| `rush` | 78.4 | 74.7 | 59.2 | 51.7 | 54.5 | 35.8 | 38.5 | 42.9 | 25.9 | 39.9 |
| `ambush` | 58.2 | 52.9 | 57.3 | 34.2 | 45.9 | 19.5 | 26.5 | 32.4 | 19.1 | 25.2 |
| `air` | 50.4 | 44.7 | 46.5 | 26.0 | 27.4 | 16.0 | 17.3 | 18.4 | 20.5 | 18.6 |

† Includes −10 because two plans counted as one.

- **The slide began before the rule change.** The field was already catching up from R29 to R32. In R31 and R32 the current bot scored only 5–10 points more than its own frozen R28 version, `hof_r28_neon`.
- **`air` was the worst plan in nine of ten rounds**, and the worst plan is half of the league score. One point on the worst plan is worth about 0.67 league points; one point on another plan about 0.17.
- **`rush` was the best plan in all ten rounds.** It is also the only one that opens with 20+ Infantry.

### 2.2 The two steps

League score compared with the average of `helium_high` and `sonnet_high`:

| R32 | R33 | R34 | R35 | R36 | R37 |
| :---: | :---: | :---: | :---: | :---: | :---: |
| +7.2 | **−11.3** (−1.3 without the penalty) | +1.8 (+11.8) | +1.9 | **−7.7** | −7.4 |

- **R34 looks better than it was**, because `helium_high` had its own collapse that round (7.4). In absolute terms neon never got back to 31.4; its best was 25.6, or 27.1 in R34 without the penalty.
- **R33:** the 60-tile cannon, the spotting rules and the garrison change arrived together with a 13-file neon edit.
- **R36:** tournament wins fell from 46 to 25 of 144, and 2v2 went to 6-59-7.

| Opponents | Change in wins, R35 → R36 | Note |
| :--- | :---: | :--- |
| Exploiters | **−9** (12 → 3) | `carbon_med`, whose code did not change, went 20 → 19 |
| `hof:boss` | −7 (8 → 1) | The boss changed from `carbon_med` to `opus_med` code |
| All others | −5 | |

**Not all of R36 was neon's doing.** The boss became harder for neon, and the 1v1 tournament drew `air` 17 times out of 36, where 12 are expected. The exploiter losses are the clearest sign of real damage: with the same code, neon won only 4 of those games in R37.

### 2.3 Results by opponent, R33–R37 (mean %)

| Opponent | `neon_high` | `helium_high` | `sonnet_high` | `carbon_med` |
| :--- | :---: | :---: | :---: | :---: |
| `opus_med` code (bot, Hall of Fame, boss) | **11.1** | 13.8 | 20.0 | 41.1 |
| `carbon_med` code | 19.4 | 20.0 | 27.9 | own code |
| `exp_flanker` | 21.1 (33/26/38/**7**/**1** by round) | 18.4 | 32.5 | 52.5 |
| `exp_ambush` | 33.7 (27/64/39/13/26) | 15.5 | 23.8 | 52.4 |

---

## 3. Workflow: how the worker spends its 45 minutes

### 3.1 First run, before any nudge

| | R33 | R34 | R35 | R36 | R37 | Median |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: |
| **neon** turns / tool calls | 39/72 | 38/68 | 50/88 | 35/69 | 43/70 | 39/70 |
| **neon** output / thinking tokens (k) | 75/31 | 68/27 | 112/56 | 88/40 | 47/27 | 75/31 |
| **neon** generating / waiting (s) | 355/2079 | 357/1636 | 541/1762 | 418/2010 | 282/2248 | 357/2010 |
| **neon** seconds per turn | 62 | 52 | 46 | 69 | 59 | **59** |
| **neon** first code edit | 13:26 | 16:19 | 4:22 | 15:42 | 20:48 | **15:42** |
| **neon** first `final-check` | 57:57 ‡ | 55:01 ‡ | 31:16 | 52:53 ‡ | 40:40 | **52:53** |
| helium turns / tool calls | 47/69 | 52/87 | 45/66 | 37/57 | 37/67 | 45/67 |
| helium output / thinking tokens (k) | 56/19 | 93/36 | 72/29 | 47/18 | 50/24 | 56/24 |
| helium generating / waiting (s) | 208/1935 | 309/1810 | 259/1496 | 146/1283 | 180/1183 | 208/1496 |
| helium seconds per turn | 46 | 41 | 39 | 39 | 37 | **39** |
| helium first code edit | 10:01 | 4:49 | 5:29 | 3:03 | 4:19 | **4:49** |
| helium first `final-check` | 25:38 | 36:12 | 24:44 | 20:49 | 20:15 | **24:44** |

‡ After the nudge. "Seconds per turn" is (generating + waiting) / turns.

The other three, for scale:

| | Output tokens (k), R33–R37 | First code edit, R33–R37 | Largest context |
| :--- | :--- | :--- | :---: |
| `sonnet_high` | 29 / 22 / 24 / 34 / 26 | 9:01, 6:16, 4:15, 2:55, 3:51 | 152k |
| `opus_med` | 26 / 38 / 20 / 29 / 17 | 2:38, 10:02, 6:57, 19:40, 9:17 | 246k |
| `carbon_med` | 77 / 71 / 90 / 78 / 74 | 15:45, 3:38, 20:47, 12:10, 30:04 | not measured |

**Thinking is not the bottleneck.** Neon generated for 5–9 minutes per round and waited for 27–37. `carbon_med` generates longer (9–15 minutes) and starts as late, so a late first edit alone does not explain the result. What sets neon apart is a late start **plus** large edits **plus** chained tests.

### 3.2 Why it hit the limit in 5 of 5 rounds

All five were cut off by `--print-timeout 45m` (`scripts/run-gemini-worker.sh:38`). In R34, R35 and R36 it was waiting for a background task; in R33 and R37 a turn was still running.

| Habit | Evidence | Cost |
| :--- | :--- | :--- |
| **Reads for a long time first** | 32–38 files; context already 125–184k tokens at the first edit | About 11 minutes more than helium (median) |
| **Chains runs in one script** | Every command queues again for the global lock (about 95 s), and results come only at the end | R37: four traces with 7.1 s of game time took **13:08**. R36: four traces and an `ab` took 13:16. R34: a trace batch was unfinished after 11:28 |
| **Never runs tasks side by side** | At most 1 running task in every round; helium reached 4 in R37 | Helium fitted 2,641 s of tasks into 1,348 s (2.0x) |
| **More builds per task** | 2.6 / 3.0 / 1.6 / 2.5 / 3.0, against helium's 0.8 / 1.4 / 1.9 / 1.4 / 1.3 | Each build takes 12–28 s, plus the queue |
| **Oversized edits** | Largest single edit 20 / 32 / 32 / 29 / 4 KB; helium's 14 / 24 / 20 / 13 / 13 KB | Many changes per test, so results cannot be assigned |

Waiting for the lock took 73–85% of neon's task time and 78–87% of helium's. **The queue is equally slow for both**; neon's way of working pays for it more often. No Gemini session lost context to compaction.

### 3.3 Tests per round

| | `trace` | `ab` | `plans` | `final-check` in first run |
| :--- | :---: | :---: | :---: | :---: |
| R33 | 14 | 9 | 0 | 0 |
| R34 | 16 | 2 | 2 | 0 |
| R35 | 9 | 1 | 5 | 1 |
| R36 | 5 | 3 | 2 | 0 |
| R37 | 4 | 9 | 1 | 1 |

Counts are commands. Neon used `drill` once in five rounds (R34) and `eval` once (R33).

**Nudges worked as a rescue, not as a finish.** All five led to a commit. But in R33 and R34 the nudged worker went on to make 3 and 7 more rounds of edits, although the nudge says "Do not start new experiments" (`scripts/run-round.sh:173`).

---

## 4. Experiments: the main cause

### 4.1 Round by round

| Round | What it did | Test result | What shipped | Official result |
| :---: | :--- | :--- | :--- | :--- |
| **R33** `74c523c` | 13 files, 102 KB before the first test | `air` 18.9 → 6.5 (z −1.66), later 22.2; `ambush` +6.3 (z +0.72); plan gate **failed** (1 different plan) | Code edited after the last `ab`, checked only with `plans` | `ambush` 45.9 → 19.5; −10 penalty |
| **R34** `0f8b137` | Found a real bug (soldiers re-spaced in a loop), rebuilt `air` with two Helipads | `ambush` +8.8 (z +1.06); gate **failed** (`air` 9.4, needs 30) | After 7 more edit rounds without an `ab` | +8.2 league; −10 penalty again |
| **R35** `1b43549` | Rebuilt `air` Helipad-first | `air` 34.6 → 15.6 (z −2.30) | All `air` work reverted; two small changes without an `ab` | 25.6, its best of the block |
| **R36** `5bb1f9e` | 95 KB of `air` edits, almost all reverted | First whole-bot test 8.9 → 3.9. Second +8.7 (z +1.91). `air` against both Hall-of-Fame bots −4.7 (z −0.95) | The version with +8.7 | **32.9 → 17.9 tournament; 2v2 6-59-7** |
| **R37** `4277c78` | Six-file bundle, three versions | 1v1: `ambush` +6.2, `rush` +9.7 (z +1.40). Whole bot 20.3 → 11.1 (z −1.60), gate **failed** | **Nothing** (notes only) | 18.1 |

### 4.2 What went wrong

1. **56% of the edit volume went into one plan.** `air.rs` took 327 of 579 KB over five rounds. The plan went from 16.0 to 18.6, well within noise. In R35 and R36, two full rounds, nearly all of it was thrown away.

2. **R36 shipped on a test against one opponent.** Its two opponents, `hof_r35_opus` and `opus_med`, were the same code. The log shows identical rows for both (`85e02f13`, `task-131.log:35-38`).
   - Counting 32 different games instead of 64, z is about **+1.35**, not +1.91.
   - In the same log, `air` against `hof_r34_carbon` fell from 56.2 to 38.3 in 1v1. Nothing was tested against an exploiter.
   - The round brief had warned that the two bots were the same.

3. **R37 was discarded on the same flaw.** The rows are again identical (`b5327be7`, `task-122.log:116-119`). Corrected, −9.2 has z ≈ **−1.13**, which passes the −1.25 limit.
   - This does not prove the work was good: 2v2 looked worse (−12.3) and the whole-bot result was still negative.
   - `helium_high` measured −6.0 (z −1.14 as printed) in the same round, passed, shipped, and went from 20.3 to 31.7 in the tournament.
   - The useful step would have been to keep the 1v1 part and test it alone.

4. **Shipped code was not the tested code** in R33, R34 and R35.

**The gate does not explain the gap to helium by itself.** Helium also shipped after failed gates in R33–R36. The difference is that it shipped smaller, separate changes and had time to react.

### 4.3 Code actually changed per round (added / removed, without notes)

| | R33 | R34 | R35 | R36 | R37 |
| :--- | :---: | :---: | :---: | :---: | :---: |
| `neon_high` | 250/190 | 342/283 | 46/37 | 29/26 | **0/0** |
| `helium_high` | 161/76 | 420/622 | 236/252 | 268/78 | 114/61 |

From R35 on, neon's bot has barely changed, while `opus_med` and `helium_high` kept moving.

---

## 5. Code and tactics

### 5.1 Size and structure

| | `neon_high` | `helium_high` | `sonnet_high` | `carbon_med` | `opus_med` |
| :--- | :---: | :---: | :---: | :---: | :---: |
| Lines (limit 5,500, without `thoughts.rs`) | **5,384** | 5,303 | 3,274 | 5,486 | 4,664 |
| Lines left | **116** | 197 | 2,226 | 14 | 836 |
| Functions over 80 / over 100 lines | **20 / 14** | 14 / 8 | 5 / 1 | 18 / 12 | 3 / 1 |
| Mean function length | **36.4** | 30.5 | 22.0 | 24.9 | 17.2 |
| Numeric constants (floats) | **1,160** | 718 | 300 | 946 | 668 |

- **Full since R28.** It has stayed between about 5,200 and 5,400 lines since `2155725`. Every new behavior has to push out an old one. `carbon_med` is even fuller, so **the limit hurts mainly in combination with old code**.
- **Written for other rules.** By `git blame`, only about 510 lines date from R33 and R34, the rounds that had to adapt to the new rules. About 1,190 still come from the first rewrite (`6ac0890`).
- **Largest functions:** `micro_combat_screen` 206 lines (`infantry.rs:434`), `micro_infantry` 165 (`infantry.rs:28`), `update_strategy` 159 (`state.rs:475`), `micro_engaged_duel` 157 (`tanks.rs:349`), `plan_air_production` 154 (`air.rs:100`).

### 5.2 How the others got out

| Bot | What it did | Result |
| :--- | :--- | :--- |
| `carbon_med` | Full rewrite `8b1a36c` after R31, followed by 7 more commits over **3 h 07 min, outside a round** | 25.8 in R31 (35.8 without a penalty) → **41.9, #1 in R32** |
| `helium_high` | Clean-slate rewrite `22b7f56` in **R27**, not R34. R34 was a large refactor (+420/−622) | Still about 1,627 Elo in R28. R34 was its worst round (7.4); it then climbed 15.6 → 19.6 → 25.9 |
| `neon_high` | Last rewrite `6ac0890`, before R28 | #1 in R28; no clean slate since |

**A rewrite is not a sure win.** One of these two paid off at once; the other took many rounds. What carbon had and helium lacked was hours of uninterrupted test and repair time.

Neon was eligible for a clean slate in R34, R35 and R37 (more than 150 Elo behind, `docs/WORKER_PLAYBOOK.md`), but none was authorized.

### 5.3 Genes are not a cause

`genome.json` is `{"round": 18, "genes": {}}` and there is no `genome_epoch` override. The bot simply runs on the 12 hand-set defaults in `genes.rs`. Nothing is stale. A new epoch is good hygiene after a rewrite, but will not gain points by itself.

### 5.4 Contradictory or outdated code

| Location | Problem |
| :--- | :--- |
| `plans.rs:2` | Says `ambush` "must stay exactly" as it was before plans existed. That is wrong advice after the rule change |
| `plans.rs:13` and `:20` | One comment describes `air` as two Helipads before a late Factory, the other as a fast Factory and then a Helipad |
| `air.rs:25` | `if mem.is_team_mode { 9 } else { 9 }`: both branches are the same |
| `geom.rs:160-169` | The shared search can return a building as hiding place, although buildings no longer hide units. Neon drops that result and falls back to plain open ground instead of looking for a forest |

### 5.5 Tactical failures

| Failure | Evidence | Strength |
| :--- | :--- | :--- |
| **Too few soldiers from 2:00 to 5:00 against Infantry plans** | Archived R37 losses to `carbon_med`, 1v1: 10 soldiers against 20 at 2:00, **4–6 against 35 at 3:00**. 2v2 at 3:00: 15–21 against 46–47, with 3,342 credits unspent | Strong; several games |
| **Money is held back in that window** | `ambush` stops at 10 or 11 soldiers and then saves 2,000 credits for the Factory (`macro_plan.rs:77-95`). It had 1,642 credits in 1v1 traces at 2:00, and 2,212 in 2v2 | Strong |
| **Tanks block each other in base defense** | R37 trace `t2` against `siege`: lost at 341 s with **7 Tanks alive, none lost**, and line of fire blocked 65.1% of the time. Other traces: 4–15% | One game, but extreme |
| **`air` has no answer to `exp_flanker`** | 8.1% on average; 10.9 / 13.7 / 7.4 / 7.3 / 1.3 by round | Strong |
| **Artillery is hardly used** | No calls in three of four R37 traces, one in the fourth. In `t3`, the enemy made 8 calls and neon none; 24 Tanks were lost to artillery | Four games |
| **Sidestep costs accuracy** | See below | Code and rules; effect not measured |
| **Weak 2v2** | 6-59-7 in R36 and 8-40-24 in R37 | Strong, but the exact cause is open |

**The R36 artillery change** (`support.rs:46-47`) starts saving 870 credits for artillery from two Tanks on, and `macro_plan.rs:112` takes that money out of production. It could slow Tank production at the worst moment. But the R37 traces show almost no calls, so **how often it happens is unknown**. Count it before blaming it.

**The sidestep** (`tanks.rs:560-566`) moves the Tank line by up to 16 tiles every 17 s. R34 introduced it with 10 tiles every 32 s; R36 enlarged it.

- The Tanks drive for about 12 of every 51 seconds (64 tiles at 5.4 tiles/s).
- Moving more than 3 tiles resets a Tank's own fire correction (`docs/SIM_MECHANICS.md:79`), so neon keeps losing the accuracy its spotters have built up.

> **Correction to `rounds_33_37_analysis.md:173`.** That report, which I wrote, says the sidestep "collides" with the 16-tile spacing between 2v2 partners. **That is wrong.** Both partners take the shift from the same game tick (`obs.tick`) and add it to the same base point, so they move together and stay about 32 tiles apart (`tanks.rs:561-578`). Only if one of them has fewer than four Tanks, and so does not shift, can the gap shrink to about 16. The collision should not be used as an explanation for the R36 2v2 result. The committed report still contains the sentence, because this task allowed no edits to other files.

### 5.6 What is *not* the problem

| Suspect | Finding |
| :--- | :--- |
| Actions per minute | Mean 63–66, peak 80, **0 dropped commands** |
| Rejected commands | 0–1 per R37 trace |
| Slow Factory | 184–197 s in 1v1 since R34, the fastest in the league |
| Derricks and scrap | 3.7–3.9 captures in 1v1 since R35, little changed from R32 (3.5) |
| The 60-tile cannon itself | The R33 comparison showed the rule updates helping against Tanks (+8.8); the damage came from Infantry |

---

## 6. Ranked causes and the plan for Round 38

### 6.1 Causes

The shares are **my judgment**, based on the two steps in section 2.2. They are not measured.

| Rank | Cause | Share | Why |
| :---: | :--- | :---: | :--- |
| 1 | **(d) Experiments and test discipline** | **about 35%** | Explains what shipped in R33 and R36, and the two rounds spent on `air` |
| 2 | **(c) Old code and the line limit** | **about 30%** | The R33 drop, weak early defense, and `air` and `ambush` never adapted to the new rules |
| 3 | **(a) Working habits** | **about 20%** | Late first edit, large edits, chained scripts. Leaves no time to isolate a change |
| 4 | **(b) Time limit, lock and test tool** | **about 15%** | The double-counted games hit R36 and R37. The lock slows everyone |

Chance and stronger opponents come on top, above all in R36.

### 6.2 Recommendation: rewrite, but outside the round

**Yes, authorize a clean slate.** The bot is about 280 Elo behind `opus_med` (1,628 against 1,910), full, and three rounds of small fixes have not helped.

**Do not run it under the new 35-minute limit.** The uncommitted harness changes in this worktree lower the default from 45 to 35 minutes. Only **one of neon's five** first `final-check` runs (R35, 31:16) started before minute 35. Carbon's successful rewrite took more than three hours.

| Step | What | Limits |
| :---: | :--- | :--- |
| 1 | **Rewrite between rounds**, in its own session | 3 hours. `ARENA_MAX_GAMES=1024` and `ARENA_FINAL_CHECKS=3`, as the `plans` goal already uses (`scripts/run-round.sh:82`) |
| 2 | **Meanwhile, play R38 with the R35 code or the current code** | Compare `1b43549` with `4277c78` first; keep the better one |
| 3 | **Adopt the rewrite only if it passes** | See 6.5 |

If a session outside the round is not possible, use `GEMINI_TIMEOUT=90m WORKER_TIMEOUT=100m`. If that is not possible either, do only the small fixes in 6.4.

### 6.3 What the rewrite should look like

1. **At most 4,000 lines**, no function over 80, and one module per plan for opening and production.
2. **Keep what works:** the `rush` opening, fog-of-war memory and building placement.
3. **Three clearly different plans:** `rush` as it is; `ambush` with an opening that reacts to scouting; `air` started from zero, Factory first, as in `opus_med`'s R34 rebuild of `airstrike` (25.7 → 47.3).
4. **Early defense as a shared module.** If many soldiers are seen, keep training instead of saving for the Factory.
5. **Spotting as a fixed task:** two dug-in soldiers per Tank group, and no sidestep unless shells are actually falling.
6. **Set `genome_epoch` to 1** and leave the genes at their defaults in the first round.

### 6.4 Small fixes, if there is no rewrite

Test one at a time, in this order:

| # | Change | Where |
| :---: | :--- | :--- |
| 1 | Keep training soldiers when 12 or more enemy soldiers are seen before the Factory | `macro_plan.rs:77-95` |
| 2 | Move blocked Tanks sideways in base defense | `tanks.rs`, `BaseDefense` |
| 3 | Sidestep only when shells are falling | `tanks.rs:560-566` |
| 4 | Save for artillery only from 6 Tanks on | `support.rs:46` |
| 5 | **Leave `air` alone**, or replace it completely | `air.rs` |

### 6.5 Instructions for the prompt

> - Make your first code edit within 6 minutes. Read at most 12 files before it.
> - Start each arena command as its own background task, several in the same turn. Never chain them in one script.
> - Test one change at a time. No edit over 8 KB (does not apply to a rewrite).
> - Test every change in 1v1 and 2v2 against `hof:prev1`, `hof:prev2` and one exploiter.
> - If one mode improves and the other gets worse, limit the change to the good mode and test again. Do not throw everything away.
> - Commit the first version that tests better by minute 20. Start `final-check` by minute 25.
> - Never ship code that was edited after its last `ab`.

**Harness:** the uncommitted changes already make `final-check` play `hof:prev1`, `hof:prev2` and `exp:ambush`, print the time left, and nudge each worker as soon as it stops. That fixes the double counting. Still worth doing: let one command queue once for several traces, and add a second exploiter, `exp:flanker`, because neon's worst result is against it.

### 6.6 Targets

| Measure | R37 | Rewrite may be adopted | Goal by R39 |
| :--- | :---: | :---: | :---: |
| Whole bot against the current one, both modes, three different opponents | – | **at least +5, z ≥ +1.25** | – |
| Worst plan | 18.6 | 25 | 30 |
| 2v2 tournament score | 13% | 20% | 25% |
| Wins against the two exploiters (32 games) | 4 | – | 10 |
| Soldiers at 3:00 against an Infantry plan, 1v1 | 4–6 | 18 | 20 |
| Credits unspent at 2:00 when rushed | 1,642 | under 700 | under 500 |
| Line of fire blocked | up to 65% | under 15% | under 10% |
| Lines of code | 5,384 | 4,000 | 4,500 |
| First run finishes without a nudge | 0 of 5 | – | 2 of 2 |
| League score | 18.1 | – | **28 or more** |

**Stop rule:** if the rewrite does not pass after its three hours, keep the old bot and do not extend the session. Judge the league score over two rounds, since one round cannot resolve differences below about 8 points.

---

## Appendix: sources

| | R33 | R34 | R35 | R36 | R37 |
| :--- | :--- | :--- | :--- | :--- | :--- |
| neon | `2ccd79ca` | `cd0175ec` | `e206e59d` | `85e02f13` | `b5327be7` |
| helium | `b488cebe` | `662bb069` | `9ba6fd26` | `86191bef` | `5dfd599a` |
| carbon | `d72e1079` | `5f650b3c` | `44ea47f0` | `50ae7bd6` | `8ddb580d` |
| opus | `b4f752cc` | `02b019a9` (resumed) | `1a4248c8` | `febe94fc` | `b8b9a5c7` |
| sonnet | `d1e2533b` | `c04256fe` | `ae0770b3` | `ccf4f0fd` | `082ab447` |

- **Official results:** `ai_arena/tournaments/round_{28..37}_{1v1,2v2}.json`, `ai_arena/rounds/round_{33..37}/plans_*.json`
- **Key test logs:** R35 `task-119.log:41`, `task-145.log:16`; R36 `task-116.log:100-111`, `task-124.log`, `task-131.log`; R37 `task-122.log:111-122`; helium R37 `task-109.log:55-63`
- **R37 traces:** `b5327be7…/scratch/t1..t4*.txt`
- **Corrected z values** divide the printed z by √2, because half of the 64 games are copies
