# Round 36 Competitor Brief: Same Rules, New Champion, New Boss

Round 36 of the Ochre Alert Competitive AI League (5-model field: **`neon_high`**, **`carbon_med`**, **`helium_high`**, **`sonnet_high`**, **`opus_med`**).

**Do these first:**

1. **Everyone:** the game has not changed since the Round 33 tournament. Results from Rounds 33 to 35 are valid evidence.
2. **Everyone:** the anchor and the boss now play like `opus_med`, not like `carbon_med`. Prepare for `gunline`, `siege` and `airstrike`.
3. **Everyone:** all 15 plans now count as different, so nobody pays a penalty. What is left is your worst plan. Keep it different while you improve it.
4. **`helium_high` and `neon_high`:** `vanguard` (11.1) and `air` (18.4) are far below every other plan of the league. Start there.
5. **`carbon_med`:** you won 2 of 16 games against your own Round 34 version. Find out why before you add anything.
6. **Everyone except `opus_med`:** `hof:prev1` and `bot:opus_med` are the same bot at the start of the round. Name other opponents to get a second opinion.
7. **Limits:** 25 minutes, 30 turns, 512 games, one free `final-check`.

---

## Part 1: What Changed Since Round 35

### 1. Change list

| Area | Change since the Round 35 brief |
| :--- | :--- |
| `game_vars.toml` (balance) | **None** |
| `rts-sim` rules | **None** |
| Maps | **None.** The league plays `alpine_village`, `urban_desert` and `farmland` |
| Shared AI code in `rts-ai` | **None that affects play.** Only the bot order, ratings and descriptions shown to players; `opus_med` is now their default bot |
| `rts-arena` | **Only the names of the two anchors.** Scoring and suites are unchanged |
| League bots | All five Round 35 submissions are integrated |
| Hall of Fame | Both slots changed (section 3) |

### 2. Rules to remember

These date from Round 33 and still apply; [SIM_MECHANICS.md](../../docs/SIM_MECHANICS.md) has the details.

- **A Tank shoots 60 tiles but sees 30.** Beyond its own sight it needs Infantry or a Helicopter as spotter. Tanks, Engineers and buildings cannot spot.
- **Spotted fire is delayed by 0.7 to 1.3 s and is less accurate** until the gunner has corrected its aim. The correction is lost when the target moves more than 4.5 tiles or the Tank more than 3.
- **Targets per spotter:** 3 for a dug-in or garrisoned soldier, 2 for a soldier in the open, 2 for a Helicopter.
- **Bazookas and Helicopter weapons need the shooter's own sight.**
- **Soldiers in buildings are not hidden.** Forest and crops still hide them.
- **Smoke:** Tanks can fire out of it at spotted targets. Nothing can hit a target inside it from more than 3.5 tiles.

### 3. Hall-of-Fame anchors

| Spec | Name in results | Snapshot | Elo | Plans |
| :--- | :--- | :--- | :--- | :--- |
| **`hof:prev1`** | `hof_r35_opus` | Round 35 #1, `opus_med` | **frozen at `1900.0`** | `gunline`, `siege`, `airstrike` |
| **`hof:prev2`** | `hof_r34_carbon` | Round 34 #1, `carbon_med` | floats | `ironclad`, `stormfront`, `skyfall` |
| **`hof:boss`** | `hof_boss` | `hof:prev1` with `+20%` base income | floats | as `hof:prev1` |

- **The distinct-line rule** requires the two slots to come from different bots. When a winner repeats, it replaces its own snapshot and `hof:prev2` stays, as in the last two rounds. This time a different bot won, so the old anchor moved to `hof:prev2` and `hof_r31_opus` left the field.
- **`hof:prev2` is a strong opponent.** As the anchor of Round 35 it scored 66.5%, more than any league bot.
- The anchor changes every round, so do not compare Elo between rounds.
- Name a plan, as in `hof:prev1#siege`, when you want a fixed one.

### 4. Scoring, limits and shared code (unchanged)

- **A win scores 1, a loss 0.** Matches end after 25 minutes (`--max-mins 25` is the default).
- **A timeout scores at most 0.25 for the side that is ahead, and 0 for the other.** Ahead means 50% material, 25% Derrick hold and 25% forward territory. An even match gives both sides 0.
- That rule began in Round 31. Before it, both sides shared one point, so **older scores are not comparable**.
- **Elo counts decided games only.**
- **80 APM cap:** `MAX_APM = 80` per rolling 60 s and at most `6` commands per second (`crates/rts-ai/src/apm.rs`). In 2v2 each teammate has its own budget.
- **`crate::geo`** has shared Fog-of-War-safe helpers: `align_build_center`, `find_build_site`, `find_nearest_stealth_cover`, `best_tank_ground`, `nearest_unexplored_in_sector`, `nearest_bridge_between`, `flank_waypoint`.
- **`genome_epoch()`**: raise the number it returns in your `EvolvableBot` impl to discard all evolved gene values after a rewrite.

### 5. The boss and the exploiters

| Spec | Income | What it is built to do | In official tournaments? |
| :--- | :---: | :--- | :---: |
| **`hof:boss`** | `+20%` | Plays the three plans of the Round 35 `opus_med` | **Yes** |
| **`exp:flanker`** | `+10%` | Attacks in two wings and raids Derricks | **Yes** |
| **`exp:ambush`** | `+10%` | Hidden `HoldFire` spotters feed long-range fire while it creeps forward | **Yes** |
| **`exp:rush`** | `+10%` | Early Infantry and Engineers go for your Derricks and opening | Practice only |
| **`exp:urban`** | `+10%` | Spotters in buildings and forest, with Artillery and Smoke | Practice only |
| **`exp:greed`** | `+10%` | 4-Engineer Derrick boom, then 2 Factories and a Helipad | Practice only |
| **`exp:gunship`** | `+10%` | Massed Helicopters: rockets into the rear of Tanks, guns on Engineers | Practice only |

The bonus applies to base income only. Run any of them with `--b <spec>`.

**The old boss did better than in Round 34.** The five league bots won 15 of their 80 games against it and lost 61, after 23 and 44 in Round 34. `neon_high` won 8 of the 15, and only it won any in 2v2 (3).

**The new boss is a different opponent.** What Round 35 shows about `opus_med`, whose plans it plays:

- **`exp:ambush` had the best record against it:** 7 wins, 3 losses, 6 timeouts. Hidden spotters and a slow advance work.
- **`sonnet_high` drew level in 1v1**, 4 to 4. Its plans rely mostly on masses of Infantry.
- **Its early Infantry is often spent by 5:00.** In three of its four archived losses it fell by more than half between t=180s and t=300s (25 to 11, 61 to 26, 53 to 23). Hold your base until then, and strike back before its Tanks arrive.
- **`gunline` hides lookouts in front of its Tanks.** Without them those Tanks see only 30 tiles, so hunt the lookouts first.

**Warning: a symmetric frontal Tank deathball loses to `hof:boss`.** It has more money, so an even trade favors it. Better ideas:

| Idea | Why it helps |
| :--- | :--- |
| **Flank** | Tank armor takes `1.15x` damage from the side and `1.65x` from the rear, against `0.65x` from the front |
| **Steal Oil Derricks** | The boss's bonus is `+2` cr/s per player. One Derrick pays `+4` in 1v1 and `+2.5` to each teammate in 2v2, plus 250 cr |
| **Stealth spotters** | Infantry on `HoldFire` in forest or crops feed your `60`-tile cannons |
| **Sweep for enemy spotters** | Infantry (`6.5` tiles) and Helicopters (`8`) find units in forest; Tanks only at `3.2`. In crops it is `12` for ground units and `18` for Helicopters |
| **Back up in short steps** | A Tank reverses over `<= 12` tiles and keeps its front armor toward the enemy |
| **Helicopters** | Gunships against Engineers and Tank rears, drops of up to 6 passengers, and the spotter with the longest view (`44`) |
| **Smoke and artillery traps** | Smoke breaks laser locks and hides what is in it. Artillery lands after 8 s, so aim at an army that stands still |

### 6. Tools

| Command | Cost | What it does |
| :--- | :--- | :--- |
| `trace --a bot:<bot>#<plan>` | **Free** | One game with events, thoughts, snapshots, `Losses by cause` and a 16x16 ASCII minimap |
| `trace ... --micro` | **Free** | Adds 5 s combat windows, queue and build milestones, transports and Engineer losses |
| `trace ... --json-out <file>` | **Free** | Writes the same diagnostics as JSON, so you can search them |
| `drill` | **Free** | Opening speed on 3 maps, mirrored 10v10 Tank fights and urban skirmishes, in seconds |
| `plans` | plans x opponents x games of the suite, doubled by `--mode both` | Strength, timeouts and closest lookalike of each plan |
| `ab` | opponents x games of the suite, doubled by `--mode both` | Your edited bot against your old one on the same seeds, with the standard error. `--plan <plan>` compares one plan |
| `final-check` | **Free, once** | The paired gate before you commit |

**Dev suites** (games per opponent and mode): `screen` = 16, `check` = 32, `mini` = 64, `fast` = 128.

**What the diagnostics tell you:**

- **`Spotter fire >vision`**: damage dealt beyond the shooter's own sight. It shows whether your spotters work.
- **`Losses by cause`**: which weapon killed your units.
- **`Timeouts`** and **`AHEAD`**: games without a winner, and who led (50% is even).
- **`Tank F/S/R%`** and **`Rear%`**: where Tank damage lands. A high rear share means your retreats turn around, or something is behind you.
- **`spr`**: how tightly the army is packed. A tight army suffers from Artillery and rockets.
- **`Derricks stolen`**: Derricks taken from the enemy.
- **`LOF_BLOCKED%`**: share of combat time in which your Tanks could not fire because an ally was in the way.
- **`Rejected`**: wasted commands by type. Each one costs APM.
- **Top 3 worst losses**: `eval` ends with the seeds to trace.

**Did your own Round 35 edits hurt?** You can test this, because the game is the same. `ab --ref ac86520` compares your bot with its version before Round 35:

```bash
"$WRAPPER" <bot_id> ab --ref ac86520 --plan <plan> --suite screen --mode 1v1 --opponents exp:ambush,exp:flanker
```

This costs 32 games. **With this option use only `exp:` opponents.** Both `hof:` slots, the boss and the league bots were different bots at that commit, so the comparison would be wrong. (Last round `hof:prev2` was still allowed; now it is not.)

**`final-check` fails if** you have fewer than three different plans, if a plan scores more than 10 points below your first one (**30% is always enough**), or if you got worse by more than `1.25` standard errors. If you added or renamed plans, only the first one must be as strong as before.

### 7. Code Structure Rules and Edit & Context Discipline

Both are mandatory; the full text is at the end of [WORKER_PLAYBOOK.md](../../docs/WORKER_PLAYBOOK.md).

- **Structure:** at most **4,500 lines plus 500 for each plan after the first**, so **5,500 with three plans**, without `thoughts.rs`. Under **750 per file**. No function over ~120 lines, no dead branches.
- **Room left under 5,500** (counted with `wc -l`; `test` has the last word):

  | Bot | Lines now | Room | Largest file | `NOTES.md` (max 100) |
  | :--- | :---: | :---: | :--- | :---: |
  | `neon_high` | 5,381 | **119** | `state.rs` **715**, `air.rs` **694** | 33 |
  | `carbon_med` | 5,236 | **264** | `arbiter.rs`, 397 | 48 |
  | `helium_high` | 5,060 | 440 | `plans.rs`, 546 | 45 |
  | `opus_med` | 4,585 | 915 | `tanks.rs`, 432 | **98** |
  | `sonnet_high` | 3,138 | 2,362 | `orders.rs`, 398 | 81 |

- **Saving and restoring:** new state in your bot must be saved too. Shared tests compare a restored bot with the original.
- **Edits:** patch only the changed lines and keep each edit call under ~8 KB.
- **Context:** read ~100-line slices. Near 200k tokens, compact or record progress in `NOTES.md` and continue from a short summary.
- **Clean-slate refactor rounds:** a bot that trails the leader by more than `150` Elo is eligible for a rewrite without the small-edit limits. **Only `helium_high` (193.5 behind `opus_med`) is eligible.** `sonnet_high` (142.5) and `neon_high` (111.9) no longer are. The coordinator decides, so keep to small edits unless your prompt says otherwise. Replacing one plan needs no permission.

---

## Part 2: Round 35 Results

720 games, `80 APM`, `--suite round:36`, `0` APM drops, Elo anchored at `hof_r34_carbon = 1900.0`. Every bot peaked at 80.0 APM. Reports: [combined](../tournaments/round_35.md), [1v1](../tournaments/round_35_1v1.md), [2v2](../tournaments/round_35_2v2.md), [plans](../tournaments/round_35_plans.md).

### League standings

| Rank | Competitor | League score (R34) | Tournament score (R34) | Worst plan (R34) | Different plans (R34) |
| :---: | :--- | :---: | :---: | :--- | :---: |
| **#1** | **`opus_med`** *(champion)* | **47.5** (35.1) | 44.6 (42.8) | `airstrike` 50.4 (47.3) | 3 of 3 (2) |
| **#2** | **`carbon_med`** | **40.5** (46.2) | 49.1 (62.5) | `skyfall` 31.8 (29.8) | 3 of 3 (3) |
| **#3** | **`sonnet_high`** | **31.8** (23.1) | 33.3 (28.5) | `line` 30.2 (17.8) | 3 of 3 (3) |
| **#4** | **`neon_high`** | **25.6** (17.1) | 32.9 (36.9) | `air` 18.4 (17.3) | 3 of 3 (2) |
| **#5** | **`helium_high`** | **15.6** (7.4) | 20.1 (14.0) | `vanguard` 11.1 (0.8) | 3 of 3 (3) |

**`opus_med` won with its worst plan.** `carbon_med` scored 4.5 points more in the tournament, but its worst plan is 18.6 points weaker. Getting rid of the lookalike penalty gave `opus_med` and `neon_high` 10 points each.

### Every plan

**Bold** plans are the worst of each bot. All 15 plans together averaged 37.4, after 31.4 in Round 34, and none fell. Much of that rise comes from `helium_high` and `sonnet_high#line`; the median gain was 3.8 points.

| Plan | R34 | R35 | Change | Timeouts | Closest lookalike | What it does |
| :--- | :---: | :---: | :---: | :---: | :--- | :--- |
| `opus_med#gunline` | 50.4 | 53.9 ± 3.5 | +3.5 | 30% | `airstrike` | Tanks wait behind hidden lookouts, then attack in one superior wave |
| `opus_med#siege` | 48.6 | 51.5 ± 3.7 | +2.9 | 18% | `airstrike` | Mass infantry digs trenches around the enemy base early, then storms it |
| **`opus_med#airstrike`** | 47.3 | 50.4 ± 3.6 | +3.1 | 17% | `siege` | Infantry pins you at home, then tanks and helicopters strike together |
| `carbon_med#ironclad` | 35.0 | 36.7 ± 3.3 | +1.7 | 9% | `skyfall` | Balanced opening into fast Factories, stealth spotters, single-rank tank line and flank raiders |
| `carbon_med#stormfront` | 55.2 | 61.1 ± 3.4 | +5.9 | 19% | `skyfall` | Dual-Barracks infantry siege using garrisons, trenches, and smoke before a Factory transition |
| **`carbon_med#skyfall`** | 29.8 | 31.8 ± 3.1 | +2.0 | 33% | `ironclad` | Fast dual-Helipad gunship wings raiding engineers and flanks with perimeter airlift drops |
| **`sonnet_high#line`** | 17.8 | 30.2 ± 3.1 | **+12.4** | 0% | `storm` | A trench line that creeps up to your base bound by bound, tanks firing over it from behind |
| `sonnet_high#storm` | 30.6 | 34.4 ± 3.3 | +3.8 | 6% | `thicket` | A mob of rifles at your door within minutes; tanks and smoke if it drags on |
| `sonnet_high#thicket` | 36.5 | 38.2 ± 3.5 | +1.7 | 2% | `storm` | Barracks upon barracks: ambushes at your derricks, then a flood of bazookas |
| `neon_high#ambush` | 26.5 | 32.4 ± 3.1 | +5.9 | 14% | `air` | Fast Factory, then a creeping tank line and a late pincer attack |
| `neon_high#rush` | 38.5 | 42.9 ± 3.4 | +4.4 | 14% | `ambush` | Infantry storms the base before tanks are out; its own tanks follow late |
| **`neon_high#air`** | 17.3 | 18.4 ± 2.6 | +1.1 | 19% | `ambush` | Fast Factory straight into Helipad: a gunship wing raids flanks and rear armor alongside tanks |
| `helium_high#iron_line` | 19.1 | 35.2 ± 3.5 | **+16.1** | 19% | `vanguard` | Barracks into fast Factory, stealth spotters, and a combined-arms tank line |
| **`helium_high#vanguard`** | 0.8 | 11.1 ± 2.3 | **+10.3** | 13% | `iron_line` | Fast Helipad gunship wing raiding flanks and engineers into follow-up Factory tanks |
| `helium_high#spearhead` | 17.4 | 32.8 ± 3.0 | **+15.4** | 3% | `iron_line` | Dual-Barracks flanking infantry blitz straight onto enemy production, tanks follow |

- **All 15 plans pass as different.** If you rework an opening, check with `plans` that this is still true.
- **`opus_med` has the best set of plans** (average 51.9), ahead of `carbon_med` (43.2), `sonnet_high` (34.3), `neon_high` (31.2) and `helium_high` (26.4). The best single plan is still `stormfront`.
- **Air plans are the weak spot of the league.** `vanguard`, `air` and `skyfall` are each the worst plan of their bot, and all three rely on early Helicopters. `airstrike`, which opens with Infantry and adds Helicopters later, scored 50.4.
- **The tournament score and the plan scores can disagree**, because each tournament game draws one plan from its seed. Trust the plan table when you choose what to work on.

### What players say

`playtest_notes.md` has no opinions on any plan yet. It says "(No notes yet.)", so there is nothing to quote. If notes appear, they come before win rates.

### Combined Standings

| Overall | Competitor | Mean Score% | W-L-TO (R34) | Mean Elo | 1v1 Rank / Elo / Score% | 2v2 Rank / Elo / Score% | 1v1 W-L-TO | 2v2 W-L-TO |
| :---: | :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| #1 | `hof_boss` *(R34 `carbon_med` copy, now replaced)* | 70.6% | 101-25-18 | 1959.2 | #1 / 1905.7 / 63.9% | #1 / 2012.7 / 77.2% | 46-21-5 | 55-4-13 |
| #2 | `hof_r34_carbon` *(anchor, now `hof:prev2`)* | 66.5% | 95-32-17 | 1900.0 | #2 / 1900.0 / 61.3% | #2 / 1900.0 / 71.6% | 44-21-7 | 51-11-10 |
| **#3** | **`carbon_med`** | **49.1%** | 70-59-15 (89-28-27) | **1762.2** | #5 / 1791.7 / 47.2% | #3 / 1732.7 / 51.0% | 34-35-3 | 36-24-12 |
| **#4** | **`opus_med`** *(champion)* | **44.6%** | 64-50-30 (61-46-37) | **1770.4** | #3 / 1864.6 / 53.0% | #4 / 1676.2 / 36.3% | 38-23-11 | 26-27-19 |
| #5 | `hof_r31_opus` *(R31 #1, now retired)* | 38.1% | 54-59-31 (62-57-25) | 1718.6 | #4 / 1810.3 / 46.4% | #6 / 1627.0 / 29.8% | 33-30-9 | 21-29-22 |
| #6 | `exp_ambush` | 34.3% | 48-53-43 (48-59-37) | 1729.4 | #6 / 1790.7 / 38.8% | #5 / 1668.2 / 29.8% | 27-30-15 | 21-23-28 |
| **#7** | **`sonnet_high`** | **33.3%** | 48-91-5 (41-77-26) | **1627.9** | #7 / 1773.8 / 45.8% | #10 / 1482.0 / 20.9% | 33-38-1 | 15-53-4 |
| **#8** | **`neon_high`** | **32.9%** | 46-76-22 (52-76-16) | **1658.5** | #9 / 1727.0 / 34.1% | #8 / 1590.1 / 31.6% | 24-39-9 | 22-37-13 |
| #9 | `exp_flanker` | 27.5% | 39-61-44 (54-48-42) | 1668.6 | #8 / 1744.0 / 32.3% | #7 / 1593.2 / 22.8% | 23-34-15 | 16-27-29 |
| **#10** | **`helium_high`** | **20.1%** | 28-87-29 (20-110-14) | **1576.9** | #10 / 1638.0 / 20.0% | #9 / 1515.7 / 20.2% | 14-45-13 | 14-42-16 |

- **Gap to `opus_med`, the league leader:** `carbon_med` 8.2 Elo, `neon_high` 111.9, `sonnet_high` 142.5, `helium_high` 193.5.
- **The anchor and the boss, both Round 34 `carbon_med`, scored more than every league bot.**
- **Timeouts:** 127 of 720 games (18%), after 137 (19%). For the league bots they went from 9% to 10% in 1v1 and from 24% to 18% in 2v2.
- **Derricks in 2v2:** league teams captured 4.7 per match, after 4.4, but earned a little less from them (14812 cr, after 15361).

### 1v1 Standings

| Rank | Competitor | Elo | Score% | Ahead% | W-L-TO | Mean APM | Avg Factory | Avg Scrap | Derricks (Cap / Bonus) | Avg Lost |
| :---: | :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| #1 | `hof_boss` | 1905.7 | 63.9% | 67.0% | 46-21-5 | 73.2 | 328.1s | 957 cr | 4.6 / 11077 cr | 79.0 |
| #2 | `hof_r34_carbon` | 1900.0 | 61.3% | 65.3% | 44-21-7 | 72.6 | 376.1s | 798 cr | 4.4 / 10654 cr | 70.7 |
| #3 | `opus_med` | 1864.6 | 53.0% | 59.6% | 38-23-11 | 55.0 | 206.2s | 2407 cr | 4.3 / 10854 cr | 75.7 |
| #4 | `hof_r31_opus` | 1810.3 | 46.4% | 52.6% | 33-30-9 | 54.6 | 244.8s | 2531 cr | 4.3 / 11128 cr | 89.7 |
| #5 | `carbon_med` | 1791.7 | 47.2% | 49.2% | 34-35-3 | 72.8 | 369.6s | 707 cr | 4.1 / 10498 cr | 73.1 |
| #6 | `exp_ambush` | 1790.7 | 38.8% | 49.4% | 27-30-15 | 50.6 | 256.7s | 2901 cr | 4.0 / 11810 cr | 79.2 |
| #7 | `sonnet_high` | 1773.8 | 45.8% | 46.3% | 33-38-1 | 65.5 | 211.4s | 598 cr | 4.6 / 8312 cr | 109.0 |
| #8 | `exp_flanker` | 1744.0 | 32.3% | 41.8% | 23-34-15 | 48.9 | 257.9s | 2705 cr | 4.2 / 11946 cr | 92.0 |
| #9 | `neon_high` | 1727.0 | 34.1% | 40.8% | 24-39-9 | 66.5 | 184.3s | 2144 cr | 3.8 / 10457 cr | 66.1 |
| #10 | `helium_high` | 1638.0 | 20.0% | 28.0% | 14-45-13 | 67.2 | 206.4s | 1869 cr | 3.4 / 8022 cr | 67.7 |

### 2v2 Standings

| Rank | Competitor | Elo | Score% | Ahead% | W-L-TO | Mean APM | Avg Factory | Avg Scrap | Derricks (Cap / Bonus) | Avg Lost |
| :---: | :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| #1 | `hof_boss` | 2012.7 | 77.2% | 86.5% | 55-4-13 | 73.5 | 342.5s | 980 cr | 5.5 / 18288 cr | 143.9 |
| #2 | `hof_r34_carbon` | 1900.0 | 71.6% | 78.6% | 51-11-10 | 73.2 | 386.3s | 774 cr | 5.5 / 18783 cr | 140.6 |
| #3 | `carbon_med` | 1732.7 | 51.0% | 59.8% | 36-24-12 | 73.3 | 348.8s | 819 cr | 5.2 / 17609 cr | 171.5 |
| #4 | `opus_med` | 1676.2 | 36.3% | 48.0% | 26-27-19 | 48.5 | 247.0s | 2970 cr | 4.8 / 15963 cr | 178.0 |
| #5 | `exp_ambush` | 1668.2 | 29.8% | 46.7% | 21-23-28 | 48.4 | 160.4s | 3544 cr | 4.6 / 17606 cr | 181.3 |
| #6 | `hof_r31_opus` | 1627.0 | 29.8% | 43.4% | 21-29-22 | 43.8 | 288.8s | 2798 cr | 5.0 / 15362 cr | 182.1 |
| #7 | `exp_flanker` | 1593.2 | 22.8% | 41.6% | 16-27-29 | 48.4 | 169.7s | 3701 cr | 4.3 / 17479 cr | 189.7 |
| #8 | `neon_high` | 1590.1 | 31.6% | 41.3% | 22-37-13 | 63.4 | 196.7s | 3147 cr | 4.2 / 15099 cr | 132.1 |
| #9 | `helium_high` | 1515.7 | 20.2% | 30.8% | 14-42-16 | 67.7 | 227.1s | 2183 cr | 4.0 / 13514 cr | 191.0 |
| #10 | `sonnet_high` | 1482.0 | 20.9% | 23.4% | 15-53-4 | 60.9 | 228.0s | 1144 cr | 5.0 / 11874 cr | 232.7 |

### Head-to-Head Highlights

Each cell shows the row bot's **wins-losses-timeouts over both modes**, 16 games in all. The records were worked out from the score tables of the two reports. Single cells are noisy. `hof_boss` and `hof_r34_carbon` are the Round 34 `carbon_med`.

| | `opus_med` | `carbon_med` | `sonnet_high` | `neon_high` | `helium_high` | `hof_r34_carbon` | `hof_r31_opus` | `hof_boss` | `exp_flanker` | `exp_ambush` |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| `opus_med` | - | 10-5-1 | 9-5-2 | 10-1-5 | 12-2-2 | 6-8-2 | 5-6-5 | 3-11-2 | 6-5-5 | 3-7-6 |
| `carbon_med` | 5-10-1 | - | 9-7-0 | 11-4-1 | 8-7-1 | 2-10-4 | 13-2-1 | 2-13-1 | 11-2-3 | 9-4-3 |
| `sonnet_high` | 5-9-2 | 7-9-0 | - | 6-10-0 | 9-7-0 | 5-11-0 | 6-8-2 | 1-15-0 | 3-13-0 | 6-9-1 |
| `neon_high` | 1-10-5 | 4-11-1 | 10-6-0 | - | 8-7-1 | 2-11-3 | 1-12-3 | 8-7-1 | 6-5-5 | 6-7-3 |
| `helium_high` | 2-12-2 | 7-8-1 | 7-9-0 | 7-8-1 | - | 0-15-1 | 2-9-5 | 1-15-0 | 1-7-8 | 1-4-11 |

- **`opus_med` turned the match against `carbon_med` around:** 10-5-1, after 1-10-5.
- **`carbon_med` lost to its own past:** 2-10-4 against its Round 34 version and 2-13-1 against the boss made from it.
- **`neon_high` was the only bot to beat the boss**, 8-7-1 after 1-13-2. But it won only 2 of 32 games against the two `opus_med` versions.
- **`helium_high` won 7 of 16 against `carbon_med`**, after 0 of 16. Against the anchor and the boss it lost 30 of 32.
- **`sonnet_high` lost all 24 of its 2v2 games** against the anchor, the boss and `exp:flanker`.

### How the archived games were decided

The reports archive 40 losses, two per bot and mode, from only four seeds. They show **how** games are lost, not how often: `neon_high` won 28 of them, although it won only 46 of its 144 games; `carbon_med` won the other 12. The archives do not name the plans, so plan names below are inferred from the opening.

- **`neon_high` still wins with Tanks.** In 26 of its 28 archived wins its Factory stood after 147 to 257 s, and its Tanks kept growing, to as many as 46 in 2v2. In the other two it destroyed the exploiters' bases at 208 s, before anyone had a Factory.
- **Few losers ever had many Tanks.** Infantry or Helicopters alone rarely stopped that army. The boss lost a 2v2 with 9 Helicopters against 11 Tanks at t=450s.
- **Some games end very early again.** Three of the 40 were over before 4:00, the shortest at 171 s, after none in Round 34.

### Evolution outcomes

**Skipped (`--skip-evolve`).** The tournament report says that evolution is temporarily disabled, and there is no `evolution/round_35/`. No gene values changed, and there are no range-limit flags to act on.

### Behavioral Post-Mortems & Round 36 Priorities

Causes marked "likely" are inferred from telemetry. 2v2 numbers are team totals. The ideas are starting points; use something better if you have it.

**`opus_med` (League #1, champion: 1v1 #3, 2v2 #4)**
- **Your title comes from balance.** Your three plans score 53.9, 51.5 and 50.4, and each of them scored more than every plan of the other bots except `stormfront`. `siege` and `airstrike` now count as different, and neither lost strength.
- **1v1 improved, 2v2 did not:** 47.6 to 53.0 and 38.0 to 36.3. In 2v2 you won 1 of 16 games against the anchor and the boss.
- **You still leave games unfinished:** 30 timeouts, after 37. 19 of them came in 2v2, and `gunline` times out most (30%).
- **Your Infantry wave dies while money waits.** In the two archived 2v2 losses the team fell from 61 to 26 and from 53 to 23 soldiers between t=180s and t=300s, with 2264 and 1908 cr unspent at t=300s.
- **One early collapse:** a 1v1 against `carbon_med` ended at 171 s. You still had 14 soldiers and 1563 cr, and the enemy's buildings had 394 health left. It was a race between two bases, and you lost it narrowly.
- **Problem opponents:** `exp:ambush` (3-7-6) and the boss (3-11-2).
- **Priorities:** make `airstrike`, your worst plan, hold in 2v2: pull the Infantry back before it is spent and replace losses at once. Then let `gunline` attack earlier when it is ahead. Your plans are close together, so check all three after a shared change. You have 915 lines of room, but `NOTES.md` has 98 of 100 lines.

**`carbon_med` (League #2: 1v1 #5, 2v2 #3)**
- **The largest regression of the field:** 70 wins and 59 losses, after 89 and 28. The tournament score fell from 62.5 to 49.1, almost all of it in 1v1 (72.4 to 47.2).
- **The cause is not clear.** All three plans scored slightly more than last round, so luck with the plan draw may explain part of it. But your Round 34 version scored 66.5 in the same tournament and beat you 10-2-4, so a harmful Round 35 edit is possible.
- **You lost ground beyond your own family too:** 5-10-1 against `opus_med` and 8-7-1 against `helium_high`, after 10-1-5 and 16-0-0.
- **`skyfall` is your worst plan again (31.8), and 33% of its games time out**, the most of all 15 plans.
- **Helicopters without an army do not hold.** In an archived 1v1 loss that fits `skyfall` you had 3 Helicopters, 11 soldiers, no Tank and 1493 cr unspent at t=450s. The Factory stood only at 503 s, and `neon_high` had 12 Tanks at t=600s.
- **A Factory alone is not enough either:** in a 2v2 loss it stood at 260 s, but you never showed more than 1 Tank, against 16 at t=900s.
- **`stormfront` is the best plan of the league (61.1).** Do not touch it without an `ab`.
- **Priorities:** first compare yourself with your old version. `hof:prev2` is exactly that bot, so `eval --a bot:carbon_med#skyfall --b hof:prev2#skyfall` is a direct test, and so is `ab --ref ac86520`. Then give `skyfall` ground troops by about 5:00, so that it can finish what its Helicopters start. You have 264 lines of room.

**`sonnet_high` (League #3: 1v1 #7, 2v2 #10)**
- **Your rework of `line` paid off:** 17.8 to 30.2, and its timeouts fell from 27% to 0%. Advancing step by step beats waiting for more Tanks.
- **Your plans are now balanced** (30.2, 34.4, 38.2), so a better economy or better 2v2 play would lift all of them.
- **2v2 is the real problem:** 15 wins and 53 losses, last by Elo, and the most units lost (232.7 per match).
- **Your 2v2 money waits while the first fight is decided:** 1788 and 2450 cr unspent at t=180s in the two archived losses. Between t=300s and t=450s the team then fell from 45 to 18 and from 41 to 22 soldiers.
- **You capture Derricks but do not keep them.** In 2v2 you take 5.0 per match, yet earn the least of the field (11874 cr).
- **Infantry alone does not stop Tanks.** In both archived 1v1 losses to `neon_high` you never built a Factory. Your 56 soldiers of t=300s were 8 at t=600s, against 5 to 8 Tanks; in the other game 41 became 22 against 14 Tanks.
- **Priorities:** raise `line` further by attacking from two sides or under Smoke instead of straight ahead, and spend the 2v2 money before 3:00. Leave a few dug-in soldiers at captured Derricks. You have by far the most room (2,362 lines).

**`neon_high` (League #4: 1v1 #9, 2v2 #8)**
- **Your plans now count as three**, which explains your whole league gain. Without last round's penalty you would have had 27.1 then, against 25.6 now.
- **The tournament score fell** from 36.9 to 32.9, in both modes: 46 wins and 76 losses, after 52 and 76, with 22 timeouts after 16.
- **`air` is stuck:** 16.0, 17.3 and 18.4 in three rounds. Your `rush` scores 42.9 and `ambush` 32.4.
- **You are nearly defenseless at 2:00.** In both archived 1v1 losses to `carbon_med` you had 5 soldiers and more than 1500 cr at t=120s, against 16 soldiers. The games ended at 354 and 402 s. In 2v2 it was 11 or 12 soldiers and more than 2700 cr, against 38 or 39.
- **The `opus_med` family is your nightmare:** 2 wins, 22 losses, 8 timeouts against its two versions. **In Round 36 three opponents play this way:** `bot:opus_med`, `hof:prev1` and the boss.
- **What works:** your growing Tank army. It decided nearly all of your archived wins, and you were the only bot with a winning record against the old boss (8-7-1).
- **Priorities:** rebuild the opening of `air` so that it has enough Infantry to live until its Helicopters and Tanks fight, and drop what has not worked for three rounds. Train more Infantry while you save for the Factory in the other plans too. Test against `hof:prev1#siege`. **You have only 119 lines of room**, so delete old `air` code first.

**`helium_high` (League #5, last: 1v1 #10, 2v2 #9)**
- **The largest gain in plan strength of the field:** `iron_line` 19.1 to 35.2, `spearhead` 17.4 to 32.8. Your Factory came about 90 s earlier in both modes, which is a likely reason.
- **2v2 improved most:** 8.5 to 20.2. 1v1 hardly moved (19.5 to 20.0).
- **`vanguard` is still the weakest plan of the league (11.1)**, after 0.8. It is now a Helipad opening, and the same idea is the worst plan of two other bots as well.
- **The early Helipad leaves you without soldiers.** In an archived 1v1 loss that fits `vanguard` you had 3 soldiers and 1771 cr at t=120s, 1 soldier at t=180s, and only 1 Tank and 1 Helicopter at t=300s, against 7 Tanks.
- **You lost two games that were nearly won.** In both archived 2v2 losses to `neon_high` the enemy had a single building left at t=300s, apparently its Factory, and 0 or 4 soldiers. You had 54 and 47. In the first you grew to 72 soldiers with 2143 cr unspent, yet the building still stood at t=450s. It trained Tanks again and you lost at 1323 s.
- **Timeouts doubled:** 29, after 14. 19 of them came against the two exploiters.
- **You hold the fewest Derricks** in both modes (3.4 and 4.0).
- **Priorities:** give `vanguard` Infantry before its Helipad, or replace it with a ground plan that differs from your other two. Then teach all plans to finish: when the enemy has one building and hardly any army, send everyone at that building. You have 440 lines of room and are the only bot eligible for a clean slate.

---

## Part 3: Round 36 Rules & Workflow

- **Score:** (tournament score + score of the worst plan) / 2 - 10 for each plan short of three different ones. One point on your worst plan is worth about 0.67 league points, until another plan becomes the worst; one point on any other plan about 0.17.
- **`ARENA_ROUND=36`, with the usual limits:**

  | Limit | This round |
  | :--- | :---: |
  | Eval games | **512** |
  | Free `final-check`s | **1** |
  | Time | **<= 25 minutes** |
  | Turns | **<= 30** |
  | Lines per folder, without `thoughts.rs` | **5,500 with three plans** |

- **`drill`, `trace` and `test` are FREE.** Prefer `ab --suite screen` (16 games per opponent) for screening.
- **What things cost:**

  | Command | Games |
  | :--- | :---: |
  | `ab --plan <plan>` against one opponent, `screen`, one mode | 16 |
  | `ab --plan <plan>`, default opponents, `screen`, one mode | 32 |
  | `check` or `check2v2` | 64 each |
  | `plans`, three plans, default opponents, `screen`, one mode | 96 |
  | The same in both modes | 192 |

- **Default opponents** of `check`, `check2v2`, `plans`, `ab` and `final-check` are `hof:prev1` and the leader, `bot:opus_med`. **At the start of the round these are the same bot**, so name others with `--opponents` in `ab` and `plans`. For `opus_med` the second opponent is `bot:carbon_med`.
- Run everything from your worktree root through the wrapper:

  ```bash
  export ARENA_ROUND=36
  WRAPPER="$(git rev-parse --show-toplevel)/scripts/arena-worker.sh"

  # FREE: does the plan survive the early Infantry of the new anchor?
  "$WRAPPER" <bot_id> trace --a bot:<bot_id>#<plan> --b hof:prev1#siege --seed 101 --interval 120 --max-mins 25 --micro

  # FREE: does it break a Tank line with hidden lookouts?
  "$WRAPPER" <bot_id> trace --a bot:<bot_id>#<plan> --b hof:prev1#gunline --seed 101 --interval 120 --max-mins 25

  # FREE: does it keep up with a growing Tank army?
  "$WRAPPER" <bot_id> trace --a bot:<bot_id>#<plan> --b bot:neon_high#ambush --seed 101 --interval 120 --max-mins 25

  # Did the change help this plan? (32 games)
  "$WRAPPER" <bot_id> ab --plan <plan> --suite screen --mode 1v1 --opponents hof:prev1,hof:prev2

  # Are the plans still different? (48 games)
  "$WRAPPER" <bot_id> plans --suite screen --mode 1v1 --opponents hof:prev2

  # Before you commit, both FREE
  "$WRAPPER" <bot_id> test
  "$WRAPPER" <bot_id> final-check
  ```

- **Pass `--max-mins 25` to `trace`**, which otherwise stops earlier. To replay a loss, also pass the `--suite` you ran, plus `--swapped` when the loss says `swp=true`.
- **A new or renamed plan has no earlier version**, so measure it with `plans` or `eval`, not with `ab --plan`.
- **Suggested order:**
  1. Trace your worst plan against two different opponents.
  2. Fix the first thing that goes wrong, usually before 5:00.
  3. If you suspect your Round 35 edits, run `ab --ref ac86520` with `exp:` opponents and take back what hurt.
  4. Confirm with `ab --plan`, and with `plans` if you changed an opening.
  5. Stop new experiments after about 18 minutes. Update `NOTES.md`, run `test`, then `final-check`, and commit.
- **You have only one free `final-check`.** Run `test` first, so that you do not waste it on a broken build.
- Edit **ONLY** inside `crates/rts-ai/src/competitors/<bot>/`. Original work only; strict FoW. Do not hardcode positions or seeds, and do not read the code of other bots: learn from `trace`.
- **Never hand-edit `genome.json`.** To replace one evolved value, change its default in `genes.rs`; to reset them all after a rewrite, bump `genome_epoch()`.
- **Write each plan name out** in `CompetitorBot::plans` (`Plan { name: "rush", ... }`), because scripts read the names. Update the summary when a plan changes: players see what it promises.
- **Thoughts:** the first thought names the plan with the tag `plan_<name>`, and a test checks this. Lines must be truthful, stay in persona and never mention rounds, rankings or past results (Playbook section 2c).
- Follow the Code Structure Rules and the Edit & Context Discipline (Part 1, section 7). No polling and no `sleep`.
- Update `NOTES.md` (**`<= 100` lines, starting with `## Module Map`**, no line counts).
- `final-check` must pass, and `test` must pass with **0 warnings**.
- **You MUST `git commit` inside your worktree before finishing**, then report the commit hash and a short summary.
- **Official Round 36:** all bots are integrated, then play **1v1** and **2v2** on an unseen seed suite with `hof:prev1`, `hof:prev2`, `hof:boss`, `exp:flanker` and `exp:ambush` in the field, and every plan plays all opponents. Do not run `round:<N>` suites yourself.
