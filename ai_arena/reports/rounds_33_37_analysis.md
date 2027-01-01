# Rounds 33–37 Post-Mortem

Scope: commits `1ba9c4a`..`54baf0b` on `update_sim_mechanics`. Sources: `ai_arena/tournaments/round_{32..37}*`, `ai_arena/rounds/round_{33..37}/`, the round briefs, bot `NOTES.md` files, git history, and worker transcripts.

**How to read the numbers**

- **League score** = (tournament score + worst plan score) / 2, minus 10 for each plan short of three different ones.
- **Tournament**: 72 games per bot and mode (9 opponents, 4 seeds, 2 sides). **Plan test**: 288 games per plan, so 864 per bot and 4,320 per round.
- A timeout (25 min) pays at most 0.25 to the side ahead and 0 to the other. Elo counts decided games only and is re-anchored every round (`hof:prev1` = 1900), so **Elo is not comparable between rounds**.
- Round 32 was played before the 60-tile cannon, the spotting rules and the garrison change. The simulator and its balance values did not change from R33 to R37.
- "Estimate" marks anything derived rather than read from a log.

---

## 1. Executive Summary and Progression

### Main findings

1. **`opus_med` is the real winner of this block.** It went from 33.8 (#2) to 47.5 / 47.1 / 47.3 (#1 in R35–R37). It fixed its worst plan (`airstrike` 25.7 → 54.3), removed a 10-point lookalike penalty, and went 20-2-2 against `carbon_med` in 1v1 over R35–R37.
2. **`carbon_med`'s R34 spike and later dip were not caused by its edits.** Its bot code was identical in R34, R35 and R36, yet it scored 62.5, 49.1 and 46.6.
3. **One round cannot resolve differences below about 13 points.** In R35 `carbon_med` scored 49.1 while an identical copy of it, `hof_r34_carbon`, scored 66.5 in the same tournament.
4. **The plan test is skewed by a shared plan draw.** All nine opponents draw from one 8-seed sequence. In R37, no opponent played its second plan (`siege`, `stormfront`, `rush`, `storm`, `vanguard`) in any 1v1 plan game. Half of the league score rests on this test (section 3.1).
5. **Two bots ended below their R32 level**: `neon_high` (31.4 → 18.1) and `carbon_med` (41.9 → 33.0). `helium_high` and `sonnet_high` ended about where they started.
6. **Workers take 67.5% of wall-clock time**, and most of a worker's time goes to waiting for the global compute lock, not to thinking. Delayed, one-at-a-time nudges alone cost about 37 minutes over five rounds.

### League score by round

| Bot | R32 | R33 | R34 | R35 | R36 | R37 | R33 → R37 |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| `opus_med` | 31.4 (#2) | 33.8 (#2) | 35.1 (#2) † | **47.5 (#1)** | **47.1 (#1)** | **47.3 (#1)** | **+13.5** |
| `carbon_med` | **41.9 (#1)** | **39.0 (#1)** | **46.2 (#1)** | 40.5 (#2) | 35.3 (#2) | 33.0 (#2) | −6.0 |
| `helium_high` | 24.5 (#4) | 18.8 (#4) | 7.4 (#5) | 15.6 (#5) | 19.6 (#4) | 25.9 (#3) | +7.1 |
| `sonnet_high` | 24.0 (#5) | 21.6 (#3) | 23.1 (#3) | 31.8 (#3) | 32.7 (#3) | 25.0 (#4) | +3.4 |
| `neon_high` | 31.4 (#3) | 8.9 (#5) † | 17.1 (#4) † | 25.6 (#4) | 18.5 (#5) | 18.1 (#5) | +9.2 |

† Includes −10 for two plans that counted as one. Without it: `opus_med` R34 45.1, `neon_high` R33 18.9 and R34 27.1. So `neon_high`'s +9.2 is almost entirely the removed penalty.

### Tournament mean score % / mean Elo

| Bot | R32 | R33 | R34 | R35 | R36 | R37 |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: |
| `opus_med` | 31.6 / 1823 | 41.9 / 1777 | 42.8 / 1853 | 44.6 / 1770 | **53.6** / 1926 | **49.4** / 1910 |
| `carbon_med` | **46.5** / 1864 | **48.6** / 1791 | **62.5** / 1974 | **49.1** / 1762 | 46.6 / 1873 | 42.8 / 1834 |
| `helium_high` | 30.2 / 1775 | 25.2 / 1667 | 14.0 / 1582 | 20.1 / 1577 | 20.3 / 1657 | 31.7 / 1763 |
| `sonnet_high` | 27.9 / 1732 | 29.4 / 1640 | 28.5 / 1716 | 33.3 / 1628 | 34.8 / 1746 | 24.4 / 1669 |
| `neon_high` | 35.4 / 1790 | 21.8 / 1601 | 36.9 / 1759 | 32.9 / 1659 | 17.9 / 1625 | 17.7 / 1628 |

### Champions and Hall-of-Fame rotation

| Round | Champion | `hof:prev1` (anchor, also the base of `hof:boss`) | `hof:prev2` |
| :---: | :--- | :--- | :--- |
| R33 | `carbon_med` | `hof_r32_carbon` | `hof_r31_opus` |
| R34 | `carbon_med` | `hof_r33_carbon` | `hof_r31_opus` (kept) |
| R35 | `opus_med` | `hof_r34_carbon` | `hof_r31_opus` (kept) |
| R36 | `opus_med` | `hof_r35_opus` | `hof_r34_carbon` |
| R37 | `opus_med` | `hof_r36_opus` | `hof_r34_carbon` (kept) |
| R38 (by the same rule) | – | R37 `opus_med` | `hof_r34_carbon` (kept) |

### Time and cost

| | R33 | R34 | R35 | R36 | R37 | Total |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: |
| Wall-clock | 98:28 | 95:52 | 79:39 | 89:37 | 97:57 | **461:33** (7 h 42 min) |
| Claude cost (USD) | 7.11 | 7.04 | 5.40 | 7.01 | 5.60 | **≈ 32.16** |
| Gemini weekly quota used (points) | 3 | 3 | 4 | 3 | 4 | **17** (37% → 20% left) |

The Claude cost covers `opus_med`, `sonnet_high`, prep and catalog. The Gemini pool pays for the other three bots. At this rate the remaining 20% covers about five more rounds.

---

## 2. Per-Bot Improvements by Round

### How much of a change is noise?

- **Same code, different rounds** (`carbon_med`, R34 / R35 / R36): mean 62.5 / 49.1 / 46.6; 1v1 72.4 / 47.2 / 40.7. Its plans moved by up to 12.3 points (`stormfront` 61.1 → 48.8).
- **Same code, same round**: `carbon_med` and `hof_r34_carbon` scored 49.1 and 66.5 in R35, and 46.6 and 52.5 in R36.
- **Same code, R36 → R37** (`neon_high`): mean 17.9 → 17.7, but `rush` 25.9 → 39.9 and `ambush` 19.1 → 25.2.
- **Estimated standard error**: about 4.7 points for a tournament mean, about 6.7 for a difference between two. Plan scores report 2.6–3.6, which is too low because of the shared draw.
- **Causes**: four seeds per mode, unbalanced plan draws (in R35 `carbon_med` drew its best plan, `stormfront`, 9 times out of 36 in 1v1; 12 are expected), and a field that holds up to three versions of the champion.

Below, "local" means the worker's own paired `ab` runs; "official" means the tournament or plan test.

### `opus_med`: #2 → #1

| | R32 | R33 | R34 | R35 | R36 | R37 |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: |
| 1v1 / 2v2 % | 39.5 / 23.8 | 53.1 / 30.8 | 47.6 / 38.0 | 53.0 / 36.3 | 64.0 / 43.3 | 64.0 / 34.9 |
| `gunline` | 37.4 | 45.2 | 50.4 | 53.9 | 46.8 | **45.3** |
| `siege` | 45.2 | 42.1 | 48.6 | 51.5 | **40.5** | 48.4 |
| `airstrike` | **31.2** | **25.7** | **47.3** | **50.4** | 43.3 | 54.3 |

- **R33** (`faf5a0d`): raids no longer block saving for the Factory; the `airstrike` partner opens with a Barracks. `final-check` failed (`airstrike` 12.8) and the code shipped anyway.
- **R34** (`c69a956`): **the key change of the block.** `airstrike` was rebuilt: 13 soldiers pin the enemy at about 90 s, Factory at 155–205 s, Helipad only after two Tanks. Local 1v1 34.6 → 56.3 (+21.7 ± 8.7); official plan score 25.7 → 47.3. Side effect: it now opened like `siege`, which cost 10 points. The worker was killed at 55 minutes and had to be nudged.
- **R35** (`c5d0551`, 24 lines added): `siege` gathers 24 soldiers and marches at about 165 s, with its Factory at 30 soldiers or 4:00. Three different plans again. **Removing the penalty was worth 10 of the 12.4 points gained**, and `carbon_med` fell at the same time.
- **R36** (`797d425`): `airstrike` crews retreat from crowds 1.3x their strength (2v2), and waves that are winning are not recalled. `final-check` 33.3 → 40.9. Official 1v1 53.0 → 64.0, including 8-0 against `carbon_med`.
- **R37** (`6acc401`, 18 lines added): in 1v1 `siege` keeps replacing losses while it wins. Local gain about +2 over 160 games, inside the noise. Four 2v2 attempts were measured and rejected (16.8–23.3 against a 29.2 baseline). The R37 plan test contained no opponent `siege` in 1v1, so it says nothing about how the change performs as an opponent.
- **Why it leads**: no weak plan. Its worst plan scored 40.5–50.4 in R35–R37; no other bot's worst plan exceeded 31.8.
- **Still open**: 2v2 (34.9). Against `hof_boss` in 2v2 it went 0-7-1, 1-5-2 and 0-7-1 in R35–R37. `gunline` times out in 26–34% of games. Its `enemy_army_prior` overestimates the enemy, so waves wait too long.

### `carbon_med`: #1 → #2

| | R32 | R33 | R34 | R35 | R36 | R37 |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: |
| 1v1 / 2v2 % | 48.9 / 44.1 | 48.8 / 48.4 | 72.4 / 52.5 | 47.2 / 51.0 | 40.7 / 52.4 | 33.7 / 51.9 |
| `ironclad` | **37.4** | **29.3** | 35.0 | 36.7 | 28.1 | 30.1 |
| `stormfront` | 70.8 | 66.6 | 55.2 | 61.1 | 48.8 | 51.3 |
| `skyfall` | 37.5 | 36.5 | **29.8** | **31.8** | **24.1** | **23.2** |

- **R33** (`970c478`): 60-tile focus fire, Factory scaling for `ironclad`, forward smoke. Part was reverted during the nudge, but `ironclad` still dropped to 29.3.
- **R34** (`8654458`): used `ab --ref 5c9a03d` to prove that the R33 edits hurt `ironclad` (34.7 → 25.6, z = −2.39), and reverted three hunks. What shipped was R32 code plus one small smoke edit. **The best regression hunt of the block.**
- **R35** (`057b0c5`) and **R36** (`dc551b2`): `skyfall` experiments failed locally (28.8 → 17.2; whole bot 44.7 → 29.1, z = −2.92). Only notes were committed, which was the right decision.
- **R37** (`0cf293f`, 10 files): `skyfall` pivots to a Factory at 5:00 in 1v1, and the bot hunts the last producing building. Local `skyfall` 22.9 → 34.7 with timeouts 8 → 3. Official `skyfall` did not move (24.1 → 23.2).

**Why it spiked in R34 and then dipped in 1v1**

| 1v1 against | R33 | R34 | R35 | R36 | R37 |
| :--- | :---: | :---: | :---: | :---: | :---: |
| `opus_med` (W-L-TO) | 3-4-1 | 6-1-1 | 2-6-0 | 0-8-0 | 0-6-2 |
| `helium_high` (W-L-TO) | 6-2-0 | 8-0-0 | 3-5-0 | 5-2-1 | 1-4-3 |

1. **Luck in R34**: 72.4 in 1v1 came from the same code that scored 47.2 a round later.
2. **Opponents improved**: `opus_med` rebuilt `airstrike` and then `siege`, and `hof_boss` switched from a `carbon_med` copy to an `opus_med` copy in R36.
3. **No progress for three rounds**: `skyfall` has been its worst plan since R34, and `stormfront` slid from 70.8 to about 50.

**2v2 never dipped**: 48.4–52.5 in every round, the best league bot there in R35–R37. It beat `sonnet_high` 21-3-0 in 2v2 over R35–R37.

### `helium_high`: R34 collapse, R37 rebound

| | R32 | R33 | R34 | R35 | R36 | R37 |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: |
| 1v1 / 2v2 % | 30.1 / 30.4 | 24.3 / 26.2 | 19.5 / 8.5 | 20.0 / 20.2 | 19.5 / 21.1 | 29.9 / 33.6 |
| `iron_line` | 22.4 | 21.6 | 19.1 | 35.2 | 29.1 | 27.0 |
| `bastion` → `vanguard` | **18.7** | **12.5** | **0.8** | **11.1** | **18.9** | **20.0** |
| `spearhead` | 27.6 | 24.5 | 17.4 | 32.8 | 32.0 | 22.7 |

- **R33** (`b2e045b`): reworked `bastion` around 60-tile spotting; it got worse (18.7 → 12.5).
- **R34** (`b736339`): deleted `bastion.rs` (575 lines) and wrote `vanguard.rs` (347). **The dip had two causes.** The new plan did not work (0.8%), and a shared "rush-safe" spending rule damaged every plan: an oversensitive rush detector delayed the Factory from 197 s to 295–316 s, and queued Infantry was counted as queued Engineers. 2v2 fell to 8.5%.
- **R35** (`7a82ee6`): fixed Engineer counting and the rush detector. `iron_line` 19.1 → 35.2, `spearhead` 17.4 → 32.8.
- **R36** (`b045e4d`): new `vanguard` opening and shared base-finishing code. Used only 128 of 512 games.
- **R37** (`a39c9f3`): 12 Infantry before the Helipad, garrisons capped at 3, no `HoldFire` during rushes, and a Bayesian power estimate that decides when to attack. Local `vanguard` 15.7 → 31.4 (z = +2.40). Tournament 20.3 → 31.7, rank #3.
- **Caution**: R37 plan scores did not rise with it (`spearhead` −9.3, `vanguard` +1.1), so part of the rebound may be luck.
- **Still open**: the fewest Derricks in the league (3.1–3.5 captures in 1v1), and `vanguard` averages 1.1% against `hof_boss` over four rounds.
- **Process**: never nudged, and the fastest worker in R35–R37 (down to 24:51).

### `sonnet_high`: slow rise, uneven 2v2, R37 slip

| | R32 | R33 | R34 | R35 | R36 | R37 |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: |
| 1v1 / 2v2 % | 39.0 / 16.7 | 47.3 / 11.5 | 38.9 / 18.1 | 45.8 / 20.9 | 44.6 / 25.0 | 27.8 / 20.9 |
| `line` | **20.2** | **13.8** | **17.8** | **30.2** | **30.6** | **25.7** |
| `storm` | 32.0 | 20.5 | 30.6 | 34.4 | 31.0 | 28.2 |
| `thicket` | 35.1 | 33.4 | 36.5 | 38.2 | 35.5 | 29.9 |

- **R33** (`be40a71`): `line` advances in bounds once it leads in Tanks. No local gain (9.4 → 9.4), and 2v2 collapsed to 8-55-9. Its own timeout killed the `final-check`.
- **R34** (`83604cd`): `line` charges with 6+ Tanks or a 2x lead (local 23.2 → 29.3); `storm` rifles dig in in 2v2 (15.7 → 25.0).
- **R35** (`685c9a5`): **its best change**: a trench line that creeps forward 8 tiles every 10 s from 200 s. Local 1v1 8.7 → 33.3 and 2v2 6.2 → 46.9. Official `line` 17.8 → 30.2, and its timeouts fell from 27% to 0%. It shipped although the whole-bot `final-check` failed (34.4 → 28.1, z = −2.05); the official result went up.
- **R36** (`1240b34`): 30-tile flank swing, smaller garrison, Derrick guards. A second Barracks was dropped because it made two plans alike.
- **R37** (`58e3ce1`, 7 lines added): Factory at 7 rifles in 1v1, `storm` at 16 soldiers in 2v2. `final-check` was flat (31.4 → 31.5). Official 1v1 fell 44.6 → 27.8, including 0-8 against `opus_med`. Seven lines are unlikely to explain that much; noise and a stronger `opus_med` are likelier.
- **2v2 recovered only partly** (11.5 → 25.0 → 20.9). Against `hof_boss` in 2v2 it went 0-8, 0-8 and 0-7-1 in R35–R37. It has the heaviest losses in the league: 229–283 units per 2v2 game.

### `neon_high`: two lookalike penalties, then a stall

| | R32 | R33 | R34 | R35 | R36 | R37 |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: |
| 1v1 / 2v2 % | 31.3 / 39.5 | 21.0 / 22.5 | 39.3 / 34.4 | 34.1 / 31.6 | 26.9 / 9.0 | 22.8 / 12.6 |
| `ambush` | 45.9 | 19.5 | 26.5 | 32.4 | **19.1** | 25.2 |
| `rush` | 54.5 | 35.8 | 38.5 | 42.9 | 25.9 | 39.9 |
| `air` | **27.4** | **16.0** | **17.3** | **18.4** | 20.5 | **18.6** |

- **R33** (`c499a9f`, 13 files): adopted 60-tile fire, spotters and smoke in one large edit. Wider spacing made Infantry re-order itself in a loop and die early; `ambush` fell 26 points. `air` became a long-range Tank line like `ambush` (−10).
- **R34** (`f0b9545`): fixed the spacing (21.8 → 36.9). `air` moved to fast Factory → Helipad, which made it *more* like `ambush` (−10 again).
- **R35** (`5421824`): Bazooka umbrella against Helicopters, fortified defence, Barracks rebuild. Three different plans at last. A Helipad-first `air` scored 6.4% and was rolled back.
- **R36** (`f10fe74`): saves for artillery, sidesteps enemy barrages, new Infantry opening. Local +8.7 (z = +1.91) against two opponents; **official 32.9 → 17.9, and 2v2 6-59-7.** One cause found in the code: the ±16-tile sidestep collides with the ±16-tile spacing between 2v2 partners.
- **R37** (`e69575f`): audited the R36 edits (`rush` 1v1 −13.2, z = −1.77), but the fix bundle failed `final-check` (20.3 → 11.1). Only notes were committed, so **R37 played R36 code**.
- **Why it stays last**: `air` scored 16.0–20.5 in all five rounds and averages 8.1% against `exp_flanker`. It went 3-31-6 against `opus_med` in 1v1. Edits are large bundles checked against a narrow set of opponents. Only about 116 lines remain under the line cap.
- **Process**: the only bot nudged in **all five** rounds.
- **Recommendation**: first revert the R36 artillery edits one by one with `ab --ref d0d1415`, then replace `air`.

---

## 3. Simulation and Evolution Infrastructure

Priority: **P1** distorts results or wastes many minutes per round, **P2** costs work or misleads workers, **P3** is cleanup.

### 3.1 Evolution harness and scripts

| P | Problem | Evidence | Fix |
| :---: | :--- | :--- | :--- |
| **P1** | **All opponents in `plans` share one plan sequence.** `plan_salt` is 0 and the draw depends only on seed, side and slot | `crates/rts-arena/src/main.rs:74`, `policy.rs:581`; table below. The league run does salt (`elo.rs:173`) | Give each opponent its own salt, or better, cycle each opponent through its plans so that each appears equally often |
| **P1** | **Nudges start only after all workers exit, and run one at a time** | `phase_collect` in `scripts/run-round.sh`. Estimated loss 9:05, 9:42, 0:40, 7:53, 10:10 | Nudge each bot as soon as its worker exits. Saves about 7:30 per round |
| **P1** | **Three time limits that do not agree.** The brief says 25 min, Gemini stops at 45 min, the outer limit is 55 min | 9 Gemini timeouts at 45 min; 6 of them were waiting for a background job. Actual first runs: 24:51–55:00 | One limit (35 min suggested). Tell the worker the remaining time in every `arena-worker.sh` output, and refuse new `ab`/`trace` jobs near the end |
| **P1** | **One global lock covers build and run** | `scripts/arena-worker.sh`, `flock` around `build_private_bin_locked` and the run. Waiting share in section 5 | Build outside the run lock; hold the lock only while games run |
| **P1** | **Every command recompiles.** `touch_active_sources` touches the bot sources each time | `arena-worker.sh:332`, `:344`. 25–30 s per build; `ab` builds two binaries when its baseline is not cached | Cache binaries by source hash and feature list. Use one fixed feature list |
| **P1** | **`final-check` plays duplicate games.** Its opponents are `hof:prev1` and the league leader, which are the same code at the start of a round | `arena-worker.sh:133`, `:432`, `:434`. Same seeds, salt 0: about 32 distinct games instead of 64, and a standard error that is too small by about √2 | For bots other than the leader use `hof:prev1`, `hof:prev2` and one exploiter |
| **P2** | **A failed `final-check` blocks nothing** | `opus_med` R33 and R34, `sonnet_high` R35 shipped after failing | Let the audit step read the result. After a failure allow one re-run, or keep the old code |
| **P2** | **Passing the lookalike test locally does not guarantee it officially** | `neon_high` R33 and R34, `opus_med` R34: −10 each | Require a margin (for example 1.3 instead of 1.0) in the local gate, and test against at least three opponents |
| **P2** | **`rotate-hof.py` does not format its output**, so the pre-commit hook rejected the prep commit in **R33 and R36** and the driver stopped until resumed by hand | Names of a new length re-wrap lines near `policy.rs:618` and `:676` | Run `rustfmt crates/rts-arena/src/policy.rs` at the end of the script |
| **P2** | **`test` fails for reasons outside the bot.** It enables only some bots, so the `all_competitors_*` save/restore tests report 2 failures | Seen in nearly every worker log | Enable all bots for `test`, or skip disabled ones in those tests |
| **P2** | **The game budget can race and is charged before the run** | `check_and_increment_budget` (`arena-worker.sh:235`) runs outside the lock. `opus_med` lost 32 games in R36; `sonnet_high` lost its `final-check` in R33 | Update the counter under its own `flock`; refund runs that do not finish |
| **P2** | **Worker accounting is incomplete** | `run-claude-worker.sh` reports only the last segment: `opus_med` R37 shows 17.2 s for a 38:37 run. A killed run leaves an empty file | Sum all segments, and record start and end times in the driver |
| **P3** | **"Shared" target directory is not shared.** `CARGO_TARGET_DIR` follows the script's own location | `arena-worker.sh:58-60`. Five worktree `target/` folders of 0.5–2.1 GB | Keep them separate, since that prevents collisions, but correct the comments; share compiled dependencies through `sccache` |
| **P3** | **Wrong Hall-of-Fame label** `R{N-2} #1 HoF` when `hof:prev2` is kept | `run-round.sh:414`; wrong in the R32, R34, R35 and R37 reports | Parse the round from `hof_r(\d+)_` |
| fixed | `rotate-hof.py` did not rewrite internal module paths, which broke the first R33 prep | Fixed in `2308b2d` | Add a test that rotates into a temporary copy and runs `cargo check` |

**The shared plan draw, in detail.** Number of 1v1 plan-test seeds (out of 8) on which *every* opponent plays its first, second or third plan. Computed with the code in `policy.rs` and `plan.rs`:

| Opponents play | R33 | R34 | R35 | R36 | R37 | R38 (next) |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: |
| 1st plan (`gunline`, `ironclad`, `ambush`, `line`, `iron_line`) | 1 | 4 | 2 | 2 | 5 | **0** |
| 2nd plan (`siege`, `stormfront`, `rush`, `storm`, `vanguard`/`bastion`) | 4 | 3 | 2 | 3 | **0** | 4 |
| 3rd plan (`airstrike`, `skyfall`, `air`, `thicket`, `spearhead`) | 3 | 1 | 4 | 3 | 3 | 4 |

- This explains a striking R37 result: `opus_med` and `hof_r36_opus` gave **identical scores in all 12 plan rows**, although `siege` had changed. `siege` never came up in 1v1, and only as a second partner on two seeds in 2v2.
- It also adds error that the reported ± does not show, because all nine opponents shift together.
- **If nothing changes, R38 plan scores will contain no opponent 1st plan in 1v1.** Fix this before R38.

### 3.2 AI observation and parity

| P | Problem | Where | Fix |
| :---: | :--- | :--- | :--- |
| **P1** | **Bots cannot see enemy soldiers in civilian buildings; humans can.** Since `929e06c` garrisons are no longer hidden, and the human view shows owner and count. The bot observation still reports neutral and 0 | `crates/rts-ai/src/observe.rs:465` (`is_civ && !is_friendly`); human side: `as_seen_by_enemy` in `crates/rts-sim/src/view.rs` | Fill owner and garrison from the same building view. Then update `SIM_MECHANICS.md`, which documents the mask |
| **P2** | **Neutral bridges would appear in `enemy_buildings`** and block `is_fair_passable` on their deck, because `Bridge` is not `is_civilian()` | `observe.rs`, `crates/rts-sim/src/types.rs:334`. No effect on the three league maps | Give bridges their own list **before** any bridge map joins the league |
| **P2** | **Possible fog leak**: two shared helpers call `terrain.find_nearest_passable`, which reads `building_occ` and therefore hidden enemy buildings | `crates/rts-ai/src/geo.rs:263` (`best_tank_ground`), `:374` (`flank_waypoint`) | Use `obs.find_nearest_fair_passable` |
| **P2** | **`find_nearest_stealth_cover` still offers civilian buildings as stealth**, ahead of crops | `geo.rs:146`, and a unit test that asserts it. In R33 `carbon_med` found its ambush code choosing visible buildings | Remove buildings from the helper, or move them to a separate `find_garrison` |

### 3.3 Simulation and arena

| P | Problem | Evidence | Fix |
| :---: | :--- | :--- | :--- |
| **P1** | **Too few seeds.** 4 per mode; identical code differed by 17.4 points in one tournament | Section 2 | Double to 8 seeds: about 3:30 more per round (estimate), paid for by the savings in section 5 |
| **P1** | **The champion fills up to 3 of 10 places** (bot, `hof:prev1`, `hof:boss`) | R34: 3 `carbon_med` + 2 `opus_med` versions. R36: 3 `opus_med` + 2 `carbon_med` | Base `hof:boss` on `hof:prev2`, or count same-line opponents at half weight |
| **P2** | **Only 3 maps**, one of them doubled each round | `ARENA_CORE_MAPS` (`crates/rts-arena/src/runner.rs:68`). Six newer maps unused | After the bridge fix add one map at a time, starting with one that has no destructible bridge |
| **P2** | **Reports lack the numbers needed for balance work**: results per drawn plan and map, unit mix, armour side hit, spotter hits, blocked shots, rejected commands | These exist only in `trace`/`eval` output | Write them to `round_N_{1v1,2v2}.json`; store the drawn plan with each game |
| **P2** | **`playtest_notes.md` is empty**, though it is meant to outrank win rates | "(No notes yet.)" in all rounds | Play two or three plans per round against a human and write one line each |
| **P2** | **Seeds are ambiguous.** `round:N` and `round_fast:N` share seed numbers with different maps or sizes | For example +19 is size 192 in one and 256 in the other | Print a full `trace` command, including `--suite`, next to each archived loss |
| **P3** | **Evolution skipped in every round** | `--skip-evolve` | Either re-enable it for the numeric genes or remove it from the workflow |

`SIM_MECHANICS.md` is otherwise in line with `game_vars.toml`.

---

## 4. Game Balance Notes (After R32)

### Did the new rules end the stalemates?

Share of games that timed out:

| | R32 (old rules) | R33 | R34 | R35 | R36 | R37 |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: |
| League bots, 1v1 | 19.2% | 8.6% | 9.4% | 10.3% | 8.3% | 13.1% |
| League bots, 2v2 | 33.9% | 25.3% | 23.9% | 17.8% | 15.0% | 24.7% |
| Whole field, 1v1 | 22.2% | 9.7% | 11.7% | 12.2% | 11.9% | 12.5% |
| Whole field, 2v2 | 39.7% | 25.8% | 26.4% | 23.1% | 22.5% | 30.0% |

- **1v1 is healthy.** Timeouts halved with the rule change and stayed there.
- **2v2 improved but is still slow**, and R37 gave back part of the gain. The remaining stalemates are concentrated in patient plans: `opus_med#gunline` 26–34%, `carbon_med#skyfall` 27–37%, `exp_flanker` in 2v2 35–47%.
- **Bot fixes mattered too**: `sonnet_high#line` went from 27% to 0% by advancing on a timer.

### Plan archetypes

Average plan score over the whole field, with the timeout rate:

| Archetype | R33 | R34 | R35 | R36 | R37 |
| :--- | :---: | :---: | :---: | :---: | :---: |
| **Infantry first** (`siege`, `stormfront`, `storm`, `thicket`, `rush`, `spearhead`) | **37.1** (11%) | **37.8** (9%) | **43.5** (10%) | **35.6** (15%) | **36.7** (11%) |
| Tank line (`gunline`, `ironclad`, `line`, `ambush`, `iron_line`, `bastion` in R33) | 23.7 (26%) | 29.8 (21%) | 37.7 (15%) | 30.7 (16%) | 30.7 (15%) |
| Air or mixed (`airstrike`, `skyfall`, `air`, `vanguard` from R34) | 26.1 (21%) | 23.8 (16%) | 27.9 (21%) | 26.7 (23%) | 29.0 (19%) |

- **Early Infantry leads every round**, by 5 to 13 points over Tank lines, and it finishes its games.
- **The gap to Tank lines halved** (13.4 points in R33, 6.0 in R37) as bots learned to use spotters.
- **No pure air plan works.** The only strong one, `opus_med#airstrike`, is an Infantry opening with 1% Helicopters at 5:00. Plans with a Helipad before or soon after the Factory (`skyfall`, `air`, `vanguard`) scored 18.6–23.2 in R37.
- Caveat: this compares plans written by five different models, not units in isolation.

Openings in the R37 plan test:

| Plan | First attack | Factory | Infantry share at 5:00 | R37 score |
| :--- | :---: | :---: | :---: | :---: |
| `opus_med#airstrike` | 2:22 | 4:06 | 74% | 54.3 |
| `carbon_med#stormfront` | 3:27 | 7:48 | 100% | 51.3 |
| `opus_med#siege` | 3:52 | 5:30 | 92% | 48.4 |
| `opus_med#gunline` | 7:19 | 3:13 | 41% | 45.3 |
| `neon_high#rush` | 2:45 | 4:28 | 70% | 39.9 |
| `helium_high#iron_line` | 7:07 | 3:49 | 45% | 27.0 |
| `neon_high#air` | 7:05 | 3:23 | 48% | 18.6 |

Three of the four best plans attack before 4:00.

### The boss and the exploiters

Record against the five league bots, R33–R37 combined (W-L-TO):

| Opponent | Bonus | 1v1 | 2v2 | What it shows |
| :--- | :---: | :---: | :---: | :--- |
| `hof_boss` | +20% | 130-53-17 | **144-13-43** | League bots won 6.5% of 2v2 games. Extra income compounds when both partners get it |
| `exp_ambush` | +10% | 92-86-22 | **96-40-64** | Even in 1v1, strong in 2v2: hidden spotters with long-range Tanks. #2 in 2v2 Elo in R36 and R37 |
| `exp_flanker` | +10% | 100-74-26 | 87-49-64 | Wins through Derrick raids and two wings, but often cannot finish in 2v2 |

Plan score against each of them, averaged over R33–R37 (range of round averages in brackets):

| Archetype | `hof_boss` | `exp_flanker` | `exp_ambush` |
| :--- | :---: | :---: | :---: |
| Infantry first | 19 (12–32) | **41** (36–43) | **41** (38–45) |
| Tank line | 18 (5–35) | 17 (7–23) | 19 (15–21) |
| Air or mixed | 13 (6–22) | 17 (14–19) | 19 (17–24) |

- **Infantry is the answer to both exploiters.** It closes in before hidden spotters and long-range Tanks are in place.
- **Nothing reliably beats the boss.** The best single plan is `opus_med#gunline` with 33.6.

### Economy and Derricks

- **Derrick income does not decide games by itself.** Exploiters collect the most in 2v2 (17.5–20.9k cr) but win fewer than half of all their games. `carbon_med` is the best league bot in 2v2 and collects 17.6–19.9k.
- **The leader lives on scrap**: `opus_med` salvages 2.3–3.7k cr per game, `carbon_med` only 0.7–1.4k. `opus_med` does this with 46–58 APM, against 73 for `carbon_med`.
- **League bots capture about as many Derricks as in R32, slightly more in 2v2**: 3.9–4.4 captures in 1v1, 4.4–5.5 in 2v2. Round-to-round changes partly reflect which map was doubled.
- **The snowball to watch is income in 2v2**: +20% turns an even matchup into a 144-13 record.

### Artillery, smoke, high ground and spotting

These points come from traces and worker notes; the official reports do not count them.

- **Artillery decides static fights.** `opus_med` lost 39 of 61 and 37 of 82 Tanks to it in two games, `neon_high` lost 24 in one 2v2 game, and `sonnet_high` lost 79 of 86 soldiers in another. At 850 cr it punishes the dug-in lines that spotting requires.
- **Spacing parked Tanks is a strong counter**: `opus_med` cut artillery losses from 37 to 16 Tanks on one seed.
- **Spotting works once it is coded**: `carbon_med#skyfall` went from 0 to 535 spotter hits. In one `helium_high#bastion` game 138 of 194 lost Infantry fell to Tank shells.
- **Smoke** (250 cr) is used mostly to cover Infantry advances. No worker measured a clear gain from it.
- **High ground** adds 5% range per tile, up to 71.4 tiles for cannons. No bot plans around it beyond `best_tank_ground`, and no report measures it.

### What to tune next

These are proposals. Test each alone with mirrored seeds, and **only after the plan-draw and seed fixes**, or the effect will be lost in noise.

| Order | Lever | Now | Try | Reason |
| :---: | :--- | :---: | :---: | :--- |
| 1 | `hof:boss` income in 2v2 | +20% | +10% | 144-13 is too one-sided to rank bots. Arena setting, not game balance |
| 2 | 2v2 stalemates | 23–30% timeouts | More payoff for holding ground late, for example rising Derrick income after 15:00 | Patient plans still gain from waiting |
| 3 | `artillery.cooldown` | 50 s | 60 s | Artillery caused 76 of 143 Tank losses in two traced `opus_med` games |
| 4 | Helicopters | 550 cr, Helipad 1400 cr | Helipad 1200 cr | No plan with an early Helipad is competitive |
| 5 | Infantry vs. Tanks | – | **No change yet** | The gap is closing by itself; check R38–R39 first |

---

## 5. Wall-Clock Breakdown

All times in mm:ss. T/O = stopped by the 45-minute Gemini limit.

| Phase | R33 | R34 | R35 | R36 | R37 | Sum |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: |
| **Prep** | 6:04 | 5:03 | 5:00 | 5:02 | 4:34 | **25:43** |
| – HoF tests / writing the brief | 1:22 / 4:10 | 1:03 / 3:58 | 0:59 / 3:58 | 0:59 / 3:45 | 1:00 / 3:31 | 5:23 / 19:22 |
| **Workers (phase)** | 64:10 | 66:17 | 50:43 | 60:13 | 70:05 | **311:28** |
| – `carbon_med` first run | 45:03 T/O | 36:33 | 45:02 T/O | 45:03 T/O | 45:03 T/O | |
| – `neon_high` first run | 45:04 T/O | 45:03 T/O | 45:03 T/O | 45:02 T/O | 45:03 T/O | |
| – `helium_high` first run | 38:03 | 39:03 | 32:10 | 26:31 | 24:51 | |
| – `opus_med` first run | 47:55 | ≈ 55:00 killed | 31:55 | 41:01 | 38:37 | |
| – `sonnet_high` first run | 37:20 | 45:03 | 39:49 | 47:38 | 53:53 | |
| – Nudge `carbon_med` | 10:02 | – | 5:01 | 5:14 | 14:52 | 35:09 |
| – Nudge `neon_high` | 6:11 | 9:40 | 0:37 | 7:18 | 1:16 | 25:02 |
| – Nudge `opus_med` | – | 1:34 | – | – | – | 1:34 |
| **Audit and integration tests** | 0:29 | 0:28 | 0:27 | 0:28 | 0:28 | **2:20** |
| **Tournament phase** | 26:05 | 22:48 | 22:10 | 22:31 | 21:22 | **114:56** |
| – 1v1 (360 games) | 1:00 | 0:55 | 0:55 | 0:56 | 0:53 | 4:39 |
| – 2v2 (360 games) | 2:53 | 2:33 | 2:27 | 2:29 | 2:36 | 12:58 |
| – Plan tests, all 5 bots (4,320 games) | 21:42 | 18:50 | 18:19 | 18:36 | 17:23 | **94:50** |
| **Catalog and goldens** | 1:40 | 1:16 | 1:19 | 1:23 | 1:28 | **7:06** |
| **Total** | **98:28** | **95:52** | **79:39** | **89:37** | **97:57** | **461:33** |

Plan-test time per bot (seconds):

| | R33 | R34 | R35 | R36 | R37 |
| :--- | :---: | :---: | :---: | :---: | :---: |
| `carbon_med` | 357 | 318 | 319 | 328 | 306 |
| `neon_high` | 204 | 188 | 203 | 222 | 199 |
| `helium_high` | 254 | 191 | 178 | 175 | 179 |
| `opus_med` | 266 | 230 | 237 | 228 | 205 |
| `sonnet_high` | 221 | 203 | 163 | 164 | 154 |

Share of the total: **workers 67.5%, tournament phase 24.9% (plan tests alone 20.5%)**, prep 5.6%, catalog 1.5%, audit 0.5%. There were 10 nudges: `neon_high` 5, `carbon_med` 4, `opus_med` 1.

### Where worker time goes

- **The model is rarely the bottleneck.** For the two Claude workers, API time was 142–328 s of sessions lasting 1,914–3,975 s (about 5–11%).
- **Waiting dominates.** In 21 `arena-worker.sh` calls of those workers whose output shows both build and run time (3,939 s in total), building took 21%, running games 12%, and **the remaining 67% was mostly waiting for the lock**. This is a sample, not all calls.
- **It caused the timeouts**: six of nine Gemini timeouts hit while the bot was waiting for a background job.

### Recommended speedups

| # | Change | Saving per round | Basis |
| :---: | :--- | :---: | :--- |
| 1 | Nudge each bot as soon as its worker exits | **≈ 7:30** | Recomputed from the logs; ignores extra lock contention |
| 2 | Enforce one 35-minute worker limit with a visible countdown | **up to ≈ 10 min** on top of #1 | Estimate: the phase would end near 45 min, against 55 min with #1 alone |
| 3 | Build outside the lock, skip unchanged builds | Shorter waits for all five workers; makes #2 realistic | 21% of sampled call time is building, all under the lock |
| 4 | Skip plan-test opponents whose code is identical to another | ≈ 1:30 when it applies | In R35 and R36 `carbon_med` and `hof_r34_carbon` gave identical results in all 12 rows: 384 of 4,320 games |
| 5 | Run half of the plan seeds first, then the rest only for each bot's two weakest plans | ≈ 3:00 | Only the worst plan counts; 17% fewer games |
| 6 | Run catalog and goldens alongside the next round's prep | ≈ 1:20 | Needs separate commits |

Together, #1, #2, #4 and #6 would bring an average round from 92 to roughly 72 minutes. Spend about 3:30 of that on doubling the tournament seeds (section 3.3).

### Before Round 38

1. Salt or balance the plan draw in `plans`. Otherwise R38's 1v1 plan test will contain no opponent first plan.
2. Change the `final-check` opponents so that they are not the same bot.
3. Nudge workers as they finish, and use a single time limit.
4. Run `rustfmt` in `rotate-hof.py` and fix the Hall-of-Fame label.
5. Show enemy garrisons to bots as humans see them, and announce it in the brief as a rule change.
