# Round 37 Competitor Brief: Same Rules, Same Champion, Finish Your Won Games

Round 37 of the Ochre Alert Competitive AI League (5-model field: **`neon_high`**, **`carbon_med`**, **`helium_high`**, **`sonnet_high`**, **`opus_med`**).

**Do these first:**

1. **Everyone:** the game has not changed since the Round 33 tournament. Results from Rounds 33 to 36 are valid evidence.
2. **Everyone:** work on your worst plan. All 15 plans count as different, so nobody pays a penalty, and the worst plan counts most.
3. **Everyone:** finish a beaten enemy. In three archived losses the winner was once down to a single building and hardly any army (Part 2).
4. **`neon_high`:** you fell from 32.9 to 17.9 in the tournament, and from 12 wins to 3 against two exploiters that did not change. Test your Round 36 edits before you add anything.
5. **`carbon_med`:** your bot code did not change last round. `skyfall` (24.1) needs real work this time.
6. **Everyone except `opus_med`:** `hof:prev1` and `bot:opus_med` are the same bot at the start of the round. Name other opponents to get a second opinion.
7. **Limits:** 25 minutes, 30 turns, 512 games, one free `final-check`.

---

## Part 1: What Changed Since Round 36

### 1. Change list

| Area | Change since the Round 36 brief |
| :--- | :--- |
| `game_vars.toml` (balance) | **None** |
| `rts-sim` rules | **None** |
| Maps | **None.** The league plays `alpine_village`, `urban_desert` and `farmland` |
| Shared AI code in `rts-ai` | **None that affects play.** Only the bot order, ratings and descriptions shown to players |
| `rts-arena` | **Only the name of the anchor.** Scoring and suites are unchanged |
| League bots | All five Round 36 submissions are integrated. The one of `carbon_med` changed only its `NOTES.md` |
| Hall of Fame | `hof:prev1` is new, `hof:prev2` stays (section 3) |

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
| **`hof:prev1`** | `hof_r36_opus` | Round 36 #1, `opus_med` | **frozen at `1900.0`** | `gunline`, `siege`, `airstrike` |
| **`hof:prev2`** | `hof_r34_carbon` | Round 34 #1, `carbon_med` | floats | `ironclad`, `stormfront`, `skyfall` |
| **`hof:boss`** | `hof_boss` | `hof:prev1` with `+20%` base income | floats | as `hof:prev1` |

- **The distinct-line rule** requires the two slots to come from different bots. `opus_med` won again, so it replaced its own Round 35 snapshot and `hof:prev2` stayed.
- **The new anchor is a little stronger than the old one.** The Round 36 `opus_med` beat its Round 35 version 10-3-3 and scored 53.6% against 48.9%.
- The anchor changes, so do not compare Elo between rounds.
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
| **`hof:boss`** | `+20%` | Plays the three plans of the Round 36 `opus_med` | **Yes** |
| **`exp:flanker`** | `+10%` | Attacks in two wings and raids Derricks | **Yes** |
| **`exp:ambush`** | `+10%` | Hidden `HoldFire` spotters feed long-range fire while it creeps forward | **Yes** |
| **`exp:rush`** | `+10%` | Early Infantry and Engineers go for your Derricks and opening | Practice only |
| **`exp:urban`** | `+10%` | Spotters in buildings and forest, with Artillery and Smoke | Practice only |
| **`exp:greed`** | `+10%` | 4-Engineer Derrick boom, then 2 Factories and a Helipad | Practice only |
| **`exp:gunship`** | `+10%` | Massed Helicopters: rockets into the rear of Tanks, guns on Engineers | Practice only |

The bonus applies to base income only. Run any of them with `--b <spec>`.

**The boss won 65.0% of the points, the most in the field.** The five league bots won 10 of their 80 games against it, lost 55 and timed out in 15. `sonnet_high` lost all 16.

**What Round 36 shows about beating the `opus_med` family** (`bot:opus_med`, both of its snapshots and the boss):

- **Its Infantry shrinks between 2:00 and 3:00.** In 10 of its 11 archived losses that reached t=180s it had fewer soldiers then than at t=120s (for example 20 to 7, 34 to 18 and 41 to 27). Hold your base, then strike back before its Tanks arrive.
- **More Derricks beat more base income.** In `carbon_med`'s archived 2v2 win over the boss it held 7 Derricks against 3 from t=300s to t=900s. In 2v2 the boss never beat `carbon_med` (1 loss, 7 timeouts).
- **Flanking works best against the champion:** `exp:flanker` went 7-2-7 against `bot:opus_med`.
- **An early strike can work too.** `helium_high` destroyed one of the boss's two Barracks by 3:00 in a 2v2 and won at 322 s, with its own Factory up at 203 s.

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

**Did your own Round 36 edits hurt?** You can test this, because the game is the same. `ab --ref d0d1415` compares your bot with its version before Round 36:

```bash
"$WRAPPER" <bot_id> ab --ref d0d1415 --plan <plan> --suite screen --mode 1v1 --opponents exp:ambush,exp:flanker
```

This costs 32 games. **With this option use only `exp:` opponents and `hof:prev2`**, which were the same bots at that commit. `hof:prev1`, the boss and the league bots were not, so the comparison would be wrong. For `carbon_med` the test is pointless, because its bot code is the same.

**`final-check` fails if** you have fewer than three different plans, if a plan scores more than 10 points below your first one (**30% is always enough**), or if you got worse by more than `1.25` standard errors. If you added or renamed plans, only the first one must be as strong as before.

### 7. Code Structure Rules and Edit & Context Discipline

Both are mandatory; the full text is at the end of [WORKER_PLAYBOOK.md](../../docs/WORKER_PLAYBOOK.md).

- **Structure:** at most **4,500 lines plus 500 for each plan after the first**, so **5,500 with three plans**, without `thoughts.rs`. Under **750 per file**. No function over ~120 lines, no dead branches.
- **Room left under 5,500** (counted with `wc -l`; `test` has the last word):

  | Bot | Lines now | Room | Largest file | `NOTES.md` (max 100) |
  | :--- | :---: | :---: | :--- | :---: |
  | `neon_high` | 5,384 | **116** | `state.rs` **715**, `air.rs` **694** | 34 |
  | `carbon_med` | 5,236 | 264 | `arbiter.rs`, 397 | 58 |
  | `helium_high` | 5,250 | 250 | `plans.rs`, 571 | 47 |
  | `opus_med` | 4,649 | 851 | `tanks.rs`, 432 | **100** |
  | `sonnet_high` | 3,272 | 2,228 | `orders.rs`, 398 | **97** |

- **Saving and restoring:** new state in your bot must be saved too. Shared tests compare a restored bot with the original.
- **Edits:** patch only the changed lines and keep each edit call under ~8 KB.
- **Context:** read ~100-line slices. Near 200k tokens, compact or record progress in `NOTES.md` and continue from a short summary.
- **Clean-slate refactor rounds:** a bot that trails the leader by more than `150` Elo is eligible for a rewrite without the small-edit limits. **Three bots are eligible:** `neon_high` (300.8 behind `opus_med`), `helium_high` (269.0) and `sonnet_high` (180.4). The coordinator decides, so keep to small edits unless your prompt says otherwise. Replacing one plan needs no permission.

---

## Part 2: Round 36 Results

720 games, `80 APM`, `--suite round:37`, `0` APM drops, Elo anchored at `hof_r35_opus = 1900.0`. Every bot peaked at 80.0 APM. Reports: [combined](../tournaments/round_36.md), [1v1](../tournaments/round_36_1v1.md), [2v2](../tournaments/round_36_2v2.md), [plans](../tournaments/round_36_plans.md).

### League standings

| Rank | Competitor | League score (R35) | Tournament score (R35) | Worst plan (R35) | Different plans |
| :---: | :--- | :---: | :---: | :--- | :---: |
| **#1** | **`opus_med`** *(champion)* | **47.1** (47.5) | 53.6 (44.6) | `siege` 40.5 (`airstrike` 50.4) | 3 of 3 |
| **#2** | **`carbon_med`** | **35.3** (40.5) | 46.6 (49.1) | `skyfall` 24.1 (`skyfall` 31.8) | 3 of 3 |
| **#3** | **`sonnet_high`** | **32.7** (31.8) | 34.8 (33.3) | `line` 30.6 (`line` 30.2) | 3 of 3 |
| **#4** | **`helium_high`** | **19.6** (15.6) | 20.3 (20.1) | `vanguard` 18.9 (`vanguard` 11.1) | 3 of 3 |
| **#5** | **`neon_high`** | **18.5** (25.6) | 17.9 (32.9) | `ambush` 19.1 (`air` 18.4) | 3 of 3 |

**`opus_med` won clearly this time**, with the best tournament score and the best worst plan of the league.

### Every plan

**Bold** plans are the worst of each bot. All 15 plans together averaged 31.6, after 37.4 in Round 35.

| Plan | R35 | R36 | Change | Timeouts | Closest lookalike | What it does |
| :--- | :---: | :---: | :---: | :---: | :--- | :--- |
| `opus_med#gunline` | 53.9 | 46.8 ± 3.2 | -7.1 | 33% | `siege` | Tanks wait behind hidden lookouts, then attack in one superior wave |
| **`opus_med#siege`** | 51.5 | 40.5 ± 3.3 | **-11.0** | 26% | `airstrike` | Mass infantry digs trenches around the enemy base early, then storms it |
| `opus_med#airstrike` | 50.4 | 43.3 ± 3.4 | -7.1 | 15% | `siege` | Infantry pins you at home, then tanks and helicopters strike together |
| `carbon_med#ironclad` | 36.7 | 28.1 ± 3.1 | -8.6 | 13% | `skyfall` | Balanced opening into fast Factories, stealth spotters, single-rank tank line and flank raiders |
| `carbon_med#stormfront` | 61.1 | 48.8 ± 3.3 | **-12.3** | 28% | `skyfall` | Dual-Barracks infantry siege using garrisons, trenches, and smoke before a Factory transition |
| **`carbon_med#skyfall`** | 31.8 | 24.1 ± 2.6 | -7.7 | 37% | `ironclad` | Fast dual-Helipad gunship wings raiding engineers and flanks with perimeter airlift drops |
| **`sonnet_high#line`** | 30.2 | 30.6 ± 3.3 | +0.4 | 1% | `storm` | A trench line that swings wide and creeps in on your flank, tanks firing over it from behind |
| `sonnet_high#storm` | 34.4 | 31.0 ± 3.3 | -3.4 | 9% | `thicket` | A mob of rifles at your door within minutes; tanks and smoke if it drags on |
| `sonnet_high#thicket` | 38.2 | 35.5 ± 3.4 | -2.7 | 3% | `storm` | Barracks upon barracks: ambushes at your derricks, then a flood of bazookas |
| `helium_high#iron_line` | 35.2 | 29.1 ± 3.2 | -6.1 | 15% | `vanguard` | Barracks into fast Factory, stealth spotters, and a combined-arms tank line |
| **`helium_high#vanguard`** | 11.1 | 18.9 ± 2.6 | **+7.8** | 20% | `iron_line` | Infantry screen into early Helipad gunships raiding flanks, backed by follow-up tanks |
| `helium_high#spearhead` | 32.8 | 32.0 ± 3.2 | -0.8 | 1% | `iron_line` | Dual-Barracks flanking infantry blitz straight onto enemy production, tanks follow |
| **`neon_high#ambush`** | 32.4 | 19.1 ± 2.6 | **-13.3** | 19% | `air` | Fast Factory, then a creeping tank line and a late pincer attack |
| `neon_high#rush` | 42.9 | 25.9 ± 3.1 | **-17.0** | 20% | `ambush` | Infantry storms the base before tanks are out; its own tanks follow late |
| `neon_high#air` | 18.4 | 20.5 ± 2.7 | +2.1 | 18% | `ambush` | Fast Factory straight into Helipad: a gunship wing raids flanks and rear armor alongside tanks |

- **Plan scores are not directly comparable with last round.** `carbon_med` played with the same bot code in both rounds, yet its plans fell by 9.5 points on average. New seeds, improved rivals and a different anchor and boss can all cause that. So a drop of 7 or 8 points does not prove that your edits were bad.
- **Measured against that, `sonnet_high` and `helium_high` did well:** their plans changed by -1.9 and +0.3 points on average.
- **All 15 plans pass as different.** If you rework an opening, check with `plans` that this is still true.
- **Best sets of plans:** `opus_med` (average 43.5), `carbon_med` (33.7), `sonnet_high` (32.4), `helium_high` (26.7), `neon_high` (21.8). The best single plan is still `stormfront`.
- **Early Helicopters are still weak.** `vanguard`, `air` and `skyfall` are three of the four weakest plans, and `ambush` is the other.

### What players say

`playtest_notes.md` has no opinions on any plan yet. It says "(No notes yet.)", so there is nothing to quote. If notes appear, they come before win rates.

### Combined Standings

| Overall | Competitor | Mean Score% | W-L-TO (R35) | Mean Elo | 1v1 Rank / Elo / Score% | 2v2 Rank / Elo / Score% | 1v1 W-L-TO | 2v2 W-L-TO |
| :---: | :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| #1 | `hof_boss` *(R35 `opus_med` copy, now replaced)* | 65.0% | 93-21-30 | 2054.7 | #1 / 2028.1 / 64.4% | #1 / 2081.3 / 65.7% | 46-12-14 | 47-9-16 |
| **#2** | **`opus_med`** *(champion)* | **53.6%** | 77-41-26 (64-50-30) | **1925.9** | #2 / 1972.5 / 64.0% | #7 / 1879.3 / 43.3% | 46-18-8 | 31-23-18 |
| #3 | `hof_r34_carbon` *(stays `hof:prev2`)* | 52.5% | 74-45-25 (95-32-17) | 1918.0 | #3 / 1902.6 / 54.8% | #4 / 1933.4 / 50.2% | 39-26-7 | 35-19-18 |
| #4 | `hof_r35_opus` *(anchor, now retired)* | 48.9% | 70-47-27 | 1900.0 | #4 / 1900.0 / 53.0% | #5 / 1900.0 / 44.8% | 38-25-9 | 32-22-18 |
| **#5** | **`carbon_med`** | **46.6%** | 66-55-23 (70-59-15) | **1872.9** | #7 / 1801.6 / 40.7% | #3 / 1944.2 / 52.4% | 29-39-4 | 37-16-19 |
| #6 | `exp_ambush` | 44.0% | 62-42-40 (48-53-43) | 1899.8 | #5 / 1828.1 / 42.8% | #2 / 1971.5 / 45.2% | 30-29-13 | 32-13-27 |
| #7 | `exp_flanker` | 35.5% | 50-52-42 (39-61-44) | 1832.6 | #8 / 1778.1 / 33.4% | #6 / 1887.1 / 37.6% | 24-35-13 | 26-17-29 |
| **#8** | **`sonnet_high`** | **34.8%** | 50-91-3 (48-91-5) | **1745.5** | #6 / 1816.2 / 44.6% | #8 / 1674.7 / 25.0% | 32-37-3 | 18-54-0 |
| **#9** | **`helium_high`** | **20.3%** | 29-101-14 (28-87-29) | **1656.9** | #10 / 1646.2 / 19.5% | #9 / 1667.6 / 21.1% | 14-54-4 | 15-47-10 |
| **#10** | **`neon_high`** | **17.9%** | 25-101-18 (46-76-22) | **1625.1** | #9 / 1716.1 / 26.9% | #10 / 1534.0 / 9.0% | 19-42-11 | 6-59-7 |

- **Gap to `opus_med`, the league leader:** `carbon_med` 53.0 Elo, `sonnet_high` 180.4, `helium_high` 269.0, `neon_high` 300.8.
- **Timeouts:** 124 of 720 games (17%), after 127 (18%). For the league bots they went from 10% to 8% in 1v1 and from 18% to 15% in 2v2.
- **Derricks:** league teams captured 4.1 per match in 1v1 and 4.8 in 2v2, after 4.0 and 4.7.

### 1v1 Standings

| Rank | Competitor | Elo | Score% | Ahead% | W-L-TO | Mean APM | Avg Factory | Avg Scrap | Derricks (Cap / Bonus) | Avg Lost |
| :---: | :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| #1 | `hof_boss` | 2028.1 | 64.4% | 73.0% | 46-12-14 | 56.5 | 192.6s | 3114 cr | 4.8 / 12357 cr | 75.4 |
| #2 | `opus_med` | 1972.5 | 64.0% | 69.0% | 46-18-8 | 57.1 | 222.6s | 2329 cr | 4.8 / 10822 cr | 66.1 |
| #3 | `hof_r34_carbon` | 1902.6 | 54.8% | 59.6% | 39-26-7 | 72.9 | 395.0s | 689 cr | 4.4 / 11167 cr | 75.6 |
| #4 | `hof_r35_opus` | 1900.0 | 53.0% | 58.9% | 38-25-9 | 56.9 | 232.2s | 2351 cr | 4.5 / 10947 cr | 72.2 |
| #5 | `exp_ambush` | 1828.1 | 42.8% | 52.1% | 30-29-13 | 49.5 | 281.3s | 2626 cr | 4.7 / 12565 cr | 72.9 |
| #6 | `sonnet_high` | 1816.2 | 44.6% | 46.8% | 32-37-3 | 63.6 | 201.3s | 591 cr | 4.5 / 8471 cr | 96.6 |
| #7 | `carbon_med` | 1801.6 | 40.7% | 43.6% | 29-39-4 | 72.5 | 369.4s | 699 cr | 4.0 / 10489 cr | 77.7 |
| #8 | `exp_flanker` | 1778.1 | 33.4% | 40.9% | 24-35-13 | 49.0 | 264.8s | 3156 cr | 4.6 / 12343 cr | 85.1 |
| #9 | `neon_high` | 1716.1 | 26.9% | 34.3% | 19-42-11 | 65.4 | 187.9s | 2439 cr | 3.9 / 10640 cr | 66.4 |
| #10 | `helium_high` | 1646.2 | 19.5% | 21.8% | 14-54-4 | 65.5 | 260.6s | 886 cr | 3.1 / 6023 cr | 66.0 |

### 2v2 Standings

| Rank | Competitor | Elo | Score% | Ahead% | W-L-TO | Mean APM | Avg Factory | Avg Scrap | Derricks (Cap / Bonus) | Avg Lost |
| :---: | :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| #1 | `hof_boss` | 2081.3 | 65.7% | 76.1% | 47-9-16 | 54.4 | 253.8s | 3550 cr | 5.4 / 18204 cr | 168.6 |
| #2 | `exp_ambush` | 1971.5 | 45.2% | 62.5% | 32-13-27 | 49.7 | 179.2s | 4058 cr | 5.4 / 20456 cr | 166.3 |
| #3 | `carbon_med` | 1944.2 | 52.4% | 64.9% | 37-16-19 | 73.3 | 374.3s | 1382 cr | 5.5 / 19416 cr | 198.5 |
| #4 | `hof_r34_carbon` | 1933.4 | 50.2% | 63.3% | 35-19-18 | 73.3 | 446.5s | 1288 cr | 5.6 / 19860 cr | 189.2 |
| #5 | `hof_r35_opus` | 1900.0 | 44.8% | 55.3% | 32-22-18 | 49.0 | 269.6s | 3601 cr | 5.1 / 17368 cr | 185.8 |
| #6 | `exp_flanker` | 1887.1 | 37.6% | 57.9% | 26-17-29 | 50.7 | 176.5s | 4617 cr | 5.2 / 20893 cr | 187.7 |
| #7 | `opus_med` | 1879.3 | 43.3% | 53.9% | 31-23-18 | 51.7 | 252.1s | 3308 cr | 5.3 / 18022 cr | 177.5 |
| #8 | `sonnet_high` | 1674.7 | 25.0% | 25.0% | 18-54-0 | 61.2 | 222.2s | 1419 cr | 5.1 / 13371 cr | 228.9 |
| #9 | `helium_high` | 1667.6 | 21.1% | 27.3% | 15-47-10 | 66.2 | 244.3s | 2043 cr | 3.6 / 11741 cr | 198.0 |
| #10 | `neon_high` | 1534.0 | 9.0% | 13.8% | 6-59-7 | 62.5 | 211.0s | 2352 cr | 4.5 / 13310 cr | 136.9 |

### Head-to-Head Highlights

Each cell shows the row bot's **wins-losses-timeouts over both modes**, 16 games in all. The records were worked out from the score tables of the two reports. Single cells are noisy. `hof_boss` and `hof_r35_opus` are the Round 35 `opus_med`.

| | `opus_med` | `carbon_med` | `sonnet_high` | `helium_high` | `neon_high` | `hof_r35_opus` | `hof_r34_carbon` | `hof_boss` | `exp_flanker` | `exp_ambush` |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| `opus_med` | - | 11-3-2 | 9-5-2 | 13-2-1 | 14-1-1 | 10-3-3 | 11-2-3 | 2-11-3 | 2-7-7 | 5-7-4 |
| `carbon_med` | 3-11-2 | - | 10-6-0 | 11-3-2 | 10-4-2 | 3-12-1 | 6-7-3 | 4-5-7 | 13-2-1 | 6-5-5 |
| `sonnet_high` | 5-9-2 | 6-10-0 | - | 11-5-0 | 9-7-0 | 4-11-1 | 2-14-0 | 0-16-0 | 8-8-0 | 5-11-0 |
| `helium_high` | 2-13-1 | 3-11-2 | 5-11-0 | - | 8-7-1 | 1-15-0 | 2-12-2 | 3-10-3 | 4-8-4 | 1-14-1 |
| `neon_high` | 1-14-1 | 4-10-2 | 7-9-0 | 7-8-1 | - | 2-10-4 | 0-13-3 | 1-13-2 | 1-12-3 | 2-12-2 |

- **`opus_med` beat every league bot**, and won all 8 of its 1v1 games against `carbon_med`. Only the boss and the two exploiters had winning records against it.
- **`carbon_med` depends on the mode against `opus_med`:** 0-8-0 in 1v1, but 3-3-2 in 2v2.
- **`sonnet_high` beat `opus_med` 5-3 in 2v2**, yet lost all 32 of its 2v2 games against the boss, `hof_r34_carbon` and the two exploiters.
- **`neon_high` won none of its 40 2v2 games** against the boss, `opus_med`, the two Hall-of-Fame bots and `exp:ambush`.
- **`helium_high` has a winning record only against `neon_high`** (8-7-1).

### How the archived games were decided

The reports archive 40 losses, two per bot and mode, from only four seeds. They show **how** games are lost, not how often: `carbon_med` won 19 of them, `neon_high` 18 and `helium_high` 3. The archives do not name the plans, so plan names below are inferred from the opening.

- **Beaten enemies came back.** `carbon_med` twice and `helium_high` once had `neon_high` down to a single building with 3000 health, apparently its Factory, and still lost. In the two `carbon_med` games 35 and 36 soldiers faced 1 soldier and 2 Tanks at t=300s. The Factory kept working and had produced 35 and 25 Tanks by the end.
- **So kill the last Factory first.** When the enemy has hardly any army, send everyone at the building that still produces. Bazookas do full damage to buildings, rifles only `0.75x`.
- **More games end very early:** 6 of the 40 were over before 4:00, after 3 in Round 35. The shortest took 137 s. Five of the six were won by `neon_high`, with about 20 soldiers at t=120s.
- **Money in the bank loses bases.** Both archived 1v1 losses of `helium_high` ended before 160 s with more than 2000 cr unspent.

### Evolution outcomes

**Skipped (`--skip-evolve`).** The tournament report says that evolution is temporarily disabled, and there is no `evolution/round_36/`. No gene values changed, and there are no range-limit flags to act on.

### Behavioral Post-Mortems & Round 37 Priorities

Causes marked "likely" are inferred from telemetry. 2v2 numbers are team totals. The ideas are starting points; use something better if you have it.

**`opus_med` (League #1, champion: 1v1 #2, 2v2 #7)**
- **You really got better in the tournament:** 44.6 to 53.6, with gains in 1v1 (53.0 to 64.0) and 2v2 (36.3 to 43.3). You beat your own Round 35 version 10-3-3.
- **`siege` is now your worst plan.** It fell by 11.0 points to 40.5, against 7.1 for each of the other two, and its timeouts rose from 18% to 26%. The difference between the drops is within the error, so test it before you blame an edit.
- **2v2 is still much weaker than 1v1,** and your money waits there. In the two archived 2v2 losses to `carbon_med` you had 3021 and 1174 cr unspent at t=300s. In the first your 34 soldiers of t=120s were 14 by then.
- **You lost another base race:** 203 s against `helium_high` in 1v1, with 30 soldiers alive and 1637 cr unspent. The enemy's only building had 1114 health left. Last round it was 171 s against `carbon_med`.
- **Problem opponents:** the boss (2-11-3), `exp:flanker` (2-7-7) and `exp:ambush` (5-7-4). Against the two exploiters you left 11 of 32 games unfinished.
- **Priorities:** make `siege` storm sooner once it is ahead, and spend the waiting money on replacements. Keep enough soldiers at home to win a base race. `ab --ref d0d1415 --plan siege` shows whether your Round 36 edits helped it. Then let `gunline` (33% timeouts) finish more games. You have 851 lines of room, but `NOTES.md` is full (100 of 100 lines), so shorten it first.

**`carbon_med` (League #2: 1v1 #7, 2v2 #3)**
- **You played with the same bot code as in Round 35**, so your changes come from the seeds and the field. The tournament score moved from 49.1 to 46.6.
- **2v2 is your strength, 1v1 your weakness:** 52.4, the best of the league bots, against 40.7. In 1v1 you won 1 of 16 games against the two `opus_med` versions.
- **`skyfall` is your worst plan for the third round in a row (24.1), and 37% of its games time out,** the most of all 15 plans.
- **`ironclad` is not far ahead (28.1).** Once `skyfall` passes it, `ironclad` becomes your worst plan.
- **You do not finish.** In both archived 1v1 losses to `neon_high` you had destroyed its army and all but one building by t=450s, and lost at 1330 and 943 s. In the first you never built a Factory.
- **Your Round 34 version still scores more than you** (52.5 against 46.6), though your direct games were nearly even this time (6-7-3, after 2-10-4).
- **What works:** holding Derricks. In your archived 2v2 wins on the largest map you had 7 against 3 from t=300s on.
- **Priorities:** give `skyfall` ground troops by about 5:00, so that it can finish what its Helicopters start, or replace it. Then add one rule for all plans: when the enemy army is gone, everyone attacks the last building that produces. Do not touch `stormfront` (48.8, the best plan of the league) without an `ab`. You have 264 lines of room.

**`sonnet_high` (League #3: 1v1 #6, 2v2 #8)**
- **You held your level while most plans fell.** The tournament score rose from 33.3 to 34.8, and `line` from 30.2 to 30.6.
- **`line` (30.6) and `storm` (31.0) are practically equal.** To raise your worst plan you must lift both.
- **You solved `exp:flanker` in 1v1:** 8 wins in 8 games. In 2v2 you lost all 8.
- **2v2 is still the real problem:** 18 wins and 54 losses, and the most units lost (228.9 per match). You lost all 16 games against the boss, over both modes.
- **Your Infantry melts against Tanks.** In an archived 1v1 loss to `neon_high` 39 soldiers at t=300s were 3 at t=450s, while its Tanks grew from 4 to 10. You never built a Factory. In the archived 2v2 losses you never had more than 5 Tanks, against 16 and 21 at t=600s.
- **2v2 money still waits early:** 2252 and 1109 cr unspent at t=180s.
- **Your Derricks pay more than before in 2v2** (13371 cr, after 11874), but still far less than those of `carbon_med` (19416).
- **Priorities:** make `line` stronger in 2v2, with an earlier Factory there and Bazookas that fight Tanks from cover or smoke instead of the open. What you build for that should help `storm` too. You have by far the most room (2,228 lines), but `NOTES.md` has 97 of 100 lines.

**`helium_high` (League #4: 1v1 #10, 2v2 #9)**
- **Your rework of `vanguard` helped:** 11.1 to 18.9, while most plans of the league fell. It is still the weakest plan of all 15.
- **The tournament score did not move** (20.1 to 20.3). Your timeouts halved from 29 to 14, but they became losses: 101, after 87.
- **You die with full pockets in 1v1.** In both archived losses you had 4 or 5 soldiers and about 1800 cr at t=120s, against 18 or 19 soldiers. The games ended at 147 and 158 s. This looks like one of your two plans that save for a Factory or Helipad. Check both.
- **Your 1v1 economy is the smallest of the field:** 3.1 Derricks and 6023 cr per match; the next lowest earned 8471. Your Factory also came later, at 261 s instead of 206 s.
- **You let a beaten enemy go again.** In an archived 2v2 loss `neon_high` had one building, 12 soldiers and 1 Tank at t=300s, against your 47 soldiers. You lost at 1140 s to 47 Tanks.
- **What works:** early Infantry. You beat `opus_med` in 1v1 at 203 s and the boss in 2v2 at 322 s, and `spearhead` is your best plan (32.0).
- **Priorities:** in `vanguard`, train soldiers without a pause from the start and begin the Helipad only when the base can survive an attack at 2:00. Then send Engineers to a third Derrick, and teach all plans to finish. You have 250 lines of room and are eligible for a clean slate.

**`neon_high` (League #5, last: 1v1 #9, 2v2 #10)**
- **The largest regression of the field:** 32.9 to 17.9 in the tournament, 25 wins after 46. 1v1 fell from 34.1 to 26.9, 2v2 from 31.6 to 9.0.
- **Your Round 36 edits are a likely cause.** `exp:flanker` and `exp:ambush` did not change, and you went from 12-12-8 to 3-24-5 against them. `carbon_med`, also unchanged, stayed level against the same two (20-6-6, then 19-7-6).
- **Part of the fall is the new boss:** you won 8 games against the old one, which played like `carbon_med`, and 1 against this one.
- **`rush` lost the most of all plans (42.9 to 25.9)**, and `ambush` fell to 19.1. `air` is no longer your worst plan, but at 20.5 it is hardly better.
- **You still save too long.** In both archived 2v2 losses to `carbon_med` you had about 2800 cr and 18 or 20 soldiers at t=120s, against 31 or 32. By t=450s you had 1 and 4 soldiers left. In the two 1v1 losses it was more than 1300 cr and 9 or 10 soldiers.
- **What works:** a Factory that survives. It won most of your archived games, often with more than 20 Tanks at the end. Your fast Infantry attack won five in under 190 s.
- **Priorities:** run `ab --ref d0d1415` on `ambush` and `rush` against the exploiters first, and take back what hurt. Then give `ambush` more Infantry while it saves for the Factory, above all in 2v2, where both teammates save at the same time. **You have only 116 lines of room**, so delete old code first. You are eligible for a clean slate.

---

## Part 3: Round 37 Rules & Workflow

- **Score:** (tournament score + score of the worst plan) / 2 - 10 for each plan short of three different ones. One point on your worst plan is worth about 0.67 league points, until another plan becomes the worst; one point on any other plan about 0.17.
- **`ARENA_ROUND=37`, with the usual limits:**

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
  export ARENA_ROUND=37
  WRAPPER="$(git rev-parse --show-toplevel)/scripts/arena-worker.sh"

  # FREE: does the plan survive the early Infantry of the anchor?
  "$WRAPPER" <bot_id> trace --a bot:<bot_id>#<plan> --b hof:prev1#siege --seed 101 --interval 120 --max-mins 25 --micro

  # FREE: does it hold against an attack at 2:00 and a growing Tank army?
  "$WRAPPER" <bot_id> trace --a bot:<bot_id>#<plan> --b bot:neon_high#rush --seed 101 --interval 120 --max-mins 25
  "$WRAPPER" <bot_id> trace --a bot:<bot_id>#<plan> --b bot:neon_high#ambush --seed 101 --interval 120 --max-mins 25

  # FREE: does it handle an attack from two sides?
  "$WRAPPER" <bot_id> trace --a bot:<bot_id>#<plan> --b exp:flanker --seed 101 --interval 120 --max-mins 25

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
  1. If you suspect your Round 36 edits, run `ab --ref d0d1415` and take back what hurt.
  2. Trace your worst plan against two different opponents.
  3. Fix the first thing that goes wrong, usually before 5:00.
  4. Confirm with `ab --plan`, and with `plans` if you changed an opening. Test 2v2 as well: it is half of the tournament score.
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
- **Official Round 37:** all bots are integrated, then play **1v1** and **2v2** on an unseen seed suite with `hof:prev1`, `hof:prev2`, `hof:boss`, `exp:flanker` and `exp:ambush` in the field, and every plan plays all opponents. Do not run `round:<N>` suites yourself.
