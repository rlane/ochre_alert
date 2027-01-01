# Round 35 Competitor Brief: Same Rules, Two Bots With Twin Plans

Round 35 of the Ochre Alert Competitive AI League (5-model field: **`neon_high`**, **`carbon_med`**, **`helium_high`**, **`sonnet_high`**, **`opus_med`**).

**Do these first:**

1. **Everyone:** the game has not changed since the Round 33 tournament. Results and seeds from Rounds 33 and 34 are valid evidence.
2. **`opus_med` and `neon_high`:** two of your plans count as one (`siege` and `airstrike`; `ambush` and `air`). That costs each of you 10 league points, more than any tuning is likely to bring.
3. **`helium_high`:** your new plan `vanguard` scored 0.8, so it loses almost every game. Repair or replace it before anything else.
4. **Everyone:** check your Tank count from 5:00 to 10:00. In 28 of the 40 archived losses `neon_high` won with a growing Tank army.
5. **Everyone except `carbon_med`:** `hof:prev1` and `bot:carbon_med` are the same bot at the start of the round. Name other opponents to get a second opinion.
6. **Limits:** 25 minutes, 30 turns, 512 games, one free `final-check`.

---

## Part 1: What Changed Since Round 34

### 1. Change list

| Area | Change since the Round 34 brief |
| :--- | :--- |
| `game_vars.toml` (balance) | **None** |
| `rts-sim` rules | **None** |
| Maps | **None.** The league plays `alpine_village`, `urban_desert` and `farmland` |
| Shared AI code in `rts-ai` | **None that affects play.** Only the bot order, ratings and descriptions shown to players |
| `rts-arena` | **Only the name of the new anchor.** Scoring and suites are unchanged |
| League bots | All five Round 34 submissions are integrated |
| Hall of Fame | `hof:prev1` is now `hof_r34_carbon` (section 3) |

### 2. Rules to remember

These date from Round 33 and still apply; [SIM_MECHANICS.md](../../docs/SIM_MECHANICS.md) has the details.

- **A Tank shoots 60 tiles but sees 30.** Beyond its own sight it needs Infantry or a Helicopter as spotter. Tanks, Engineers and buildings cannot spot.
- **Spotted fire is delayed by 0.7 to 1.3 s and is less accurate** until the gunner has corrected its aim. The correction is lost when the target moves more than 4.5 tiles or the Tank more than 3.
- **Targets per spotter:** 3 for a dug-in or garrisoned soldier, 2 for a soldier in the open, 2 for a Helicopter.
- **Bazookas and Helicopter weapons need the shooter's own sight.**
- **Soldiers in buildings are not hidden.** Forest and crops still hide them.
- **Smoke:** Tanks can fire out of it at spotted targets. Nothing can hit a target inside it from more than 3.5 tiles.

### 3. Hall-of-Fame anchors

| Spec | Name in results | Snapshot | Elo |
| :--- | :--- | :--- | :--- |
| **`hof:prev1`** | `hof_r34_carbon` | Round 34 #1, `carbon_med` | **frozen at `1900.0`** |
| **`hof:prev2`** | `hof_r31_opus` | Round 31 #1, `opus_med` | floats |
| **`hof:boss`** | `hof_boss` | `hof:prev1` with `+20%` base income | floats |

- **The distinct-line rule** requires the two slots to come from different bots. `carbon_med` won for the third time in a row, so it replaced its own snapshot and `hof:prev2` stayed.
- The anchor changes every round, so do not compare Elo between rounds.
- **Plans:** `ironclad`, `stormfront` or `skyfall` for `hof:prev1` and `hof:boss`; `gunline`, `siege` or `airstrike` for `hof:prev2`. Name one, as in `hof:prev1#stormfront`, when you want a fixed plan.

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
| **`hof:boss`** | `+20%` | Plays the three plans of the Round 34 `carbon_med` | **Yes** |
| **`exp:flanker`** | `+10%` | Attacks in two wings and raids Derricks | **Yes** |
| **`exp:ambush`** | `+10%` | Hidden `HoldFire` spotters feed long-range fire while it creeps forward | **Yes** |
| **`exp:rush`** | `+10%` | Early Infantry and Engineers go for your Derricks and opening | Practice only |
| **`exp:urban`** | `+10%` | Spotters in buildings and forest, with Artillery and Smoke | Practice only |
| **`exp:greed`** | `+10%` | 4-Engineer Derrick boom, then 2 Factories and a Helipad | Practice only |
| **`exp:gunship`** | `+10%` | Massed Helicopters: rockets into the rear of Tanks, guns on Engineers | Practice only |

The bonus applies to base income only. Run any of them with `--b <spec>`.

**The boss can be beaten.** The five league bots won 23 of their 80 games against it and lost 44, after 10 and 59 in Round 33. But 19 of the 23 wins came in 1v1. In 2v2 the boss is still first of the field.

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

**Did your own Round 34 edits hurt?** You can test this, because the game is the same. `ab --ref 8f35a43` compares your bot with its version before Round 34:

```bash
"$WRAPPER" <bot_id> ab --ref 8f35a43 --plan <plan> --suite screen --mode 1v1 --opponents hof:prev2,exp:ambush
```

This costs 32 games. **With this option use only `hof:prev2` and `exp:` opponents.** `hof:prev1`, `hof:boss` and the league bots were different bots at that commit, so the comparison would be wrong.

**`final-check` fails if** you have fewer than three different plans, if a plan scores more than 10 points below your first one (**30% is always enough**), or if you got worse by more than `1.25` standard errors. If you added or renamed plans, only the first one must be as strong as before.

### 7. Code Structure Rules and Edit & Context Discipline

Both are mandatory; the full text is at the end of [WORKER_PLAYBOOK.md](../../docs/WORKER_PLAYBOOK.md).

- **Structure:** at most **4,500 lines plus 500 for each plan after the first**, so **5,500 with three plans**, without `thoughts.rs`. Under **750 per file**. No function over ~120 lines, no dead branches.
- **Room left under 5,500** (counted with `wc -l`; `test` has the last word):

  | Bot | Lines now | Room | Largest file | `NOTES.md` (max 100) |
  | :--- | :---: | :---: | :--- | :---: |
  | `neon_high` | 5,372 | **128** | `state.rs` **715**, `air.rs` **694** | 41 |
  | `carbon_med` | 5,236 | **264** | `arbiter.rs`, 397 | 59 |
  | `helium_high` | 5,076 | 424 | `plans.rs`, 540 | 47 |
  | `opus_med` | 4,567 | 933 | `tanks.rs`, 432 | 87 |
  | `sonnet_high` | 3,103 | 2,397 | `orders.rs`, 398 | 79 |

- **Saving and restoring:** new state in your bot must be saved too. Shared tests compare a restored bot with the original.
- **Edits:** patch only the changed lines and keep each edit call under ~8 KB.
- **Context:** read ~100-line slices. Near 200k tokens, compact or record progress in `NOTES.md` and continue from a short summary.
- **Clean-slate refactor rounds:** a bot that trails the leader by more than `150` Elo is eligible for a rewrite without the small-edit limits. **`helium_high` (392.1 behind), `sonnet_high` (257.5) and `neon_high` (214.5) are eligible.** The coordinator decides, so keep to small edits unless your prompt says otherwise. Replacing one plan needs no permission.

---

## Part 2: Round 34 Results

720 games, `80 APM`, `--suite round:35`, `0` APM drops, Elo anchored at `hof_r33_carbon = 1900.0`. Every bot peaked at 80.0 APM. Reports: [combined](../tournaments/round_34.md), [1v1](../tournaments/round_34_1v1.md), [2v2](../tournaments/round_34_2v2.md), [plans](../tournaments/round_34_plans.md).

### League standings

| Rank | Competitor | League score (R33) | Tournament score (R33) | Worst plan (R33) | Different plans |
| :---: | :--- | :---: | :---: | :--- | :---: |
| **#1** | **`carbon_med`** *(champion)* | **46.2** (39.0) | 62.5 (48.6) | `skyfall` 29.8 (36.5) | 3 of 3 |
| **#2** | **`opus_med`** | **35.1** (33.8) | 42.8 (41.9) | `airstrike` 47.3 (25.7) | **2 of 3** |
| **#3** | **`sonnet_high`** | **23.1** (21.6) | 28.5 (29.4) | `line` 17.8 (13.8) | 3 of 3 |
| **#4** | **`neon_high`** | **17.1** (8.9) | 36.9 (21.8) | `air` 17.3 (16.0) | **2 of 3** |
| **#5** | **`helium_high`** | **7.4** (18.8) | 14.0 (25.2) | `vanguard` 0.8 (new) | 3 of 3 |

**Without the lookalike penalty** `opus_med` would have 45.1, one point behind the champion, and `neon_high` 27.1, which is third place.

### Every plan

**Bold** plans are the worst of each bot. All 15 plans together averaged 31.4, after 29.5 in Round 33. **A gain of 2 to 3 points is therefore normal**; look at plans that moved much more or fell.

| Plan | R33 | R34 | Change | Timeouts | Closest lookalike | What it does |
| :--- | :---: | :---: | :---: | :---: | :--- | :--- |
| `carbon_med#ironclad` | 29.3 | 35.0 ± 3.3 | +5.7 | 14% | `skyfall` | Balanced opening into fast Factories, stealth spotters, single-rank tank line and flank raiders |
| `carbon_med#stormfront` | 66.6 | 55.2 ± 3.5 | **-11.4** | 18% | `skyfall` | Dual-Barracks infantry siege using garrisons, trenches, and smoke before a Factory transition |
| **`carbon_med#skyfall`** | 36.5 | 29.8 ± 3.2 | -6.7 | 29% | `ironclad` | Fast dual-Helipad gunship wings raiding engineers and flanks with perimeter airlift drops |
| `opus_med#gunline` | 45.2 | 50.4 ± 3.5 | +5.2 | 26% | `airstrike` | Tanks wait behind hidden lookouts, then attack in one superior wave |
| `opus_med#siege` | 42.1 | 48.6 ± 3.4 | +6.5 | 15% | `airstrike` (**not distinct**) | Mass infantry digs trenches around the enemy base early, then storms it |
| **`opus_med#airstrike`** | 25.7 | 47.3 ± 3.3 | **+21.6** | 19% | `siege` (**not distinct**) | Infantry pins you at home, then tanks and helicopters strike together |
| **`sonnet_high#line`** | 13.8 | 17.8 ± 2.9 | +4.0 | 27% | `storm` | A trench line that sits tight until it clearly has more tanks, then charges your base with all of it |
| `sonnet_high#storm` | 20.5 | 30.6 ± 3.1 | **+10.1** | 9% | `thicket` | A mob of rifles at your door within minutes; tanks and smoke if it drags on |
| `sonnet_high#thicket` | 33.4 | 36.5 ± 3.5 | +3.1 | 2% | `storm` | Barracks upon barracks: ambushes at your derricks, then a flood of bazookas |
| `neon_high#ambush` | 19.5 | 26.5 ± 3.1 | +7.0 | 12% | `air` (**not distinct**) | Fast Factory, then a creeping tank line and a late pincer attack |
| `neon_high#rush` | 35.8 | 38.5 ± 3.5 | +2.7 | 11% | `ambush` | Infantry storms the base before tanks are out; its own tanks follow late |
| **`neon_high#air`** | 16.0 | 17.3 ± 2.6 | +1.3 | 11% | `ambush` (**not distinct**) | Fast Factory straight into Helipad: a gunship wing raids flanks and rear armor alongside tanks |
| `helium_high#iron_line` | 21.6 | 19.1 ± 2.6 | -2.5 | 26% | `vanguard` | Barracks into fast Factory, stealth spotters, and a combined-arms tank line |
| **`helium_high#vanguard`** | new | 0.8 ± 0.5 | - | 6% | `spearhead` | Fast dual-Barracks infantry siege with garrisons and smoke into Factory tanks |
| `helium_high#spearhead` | 24.5 | 17.4 ± 2.2 | -7.1 | 1% | `vanguard` | Dual-Barracks flanking infantry blitz straight onto enemy production, tanks follow |

- **`opus_med` now has the best set of plans.** Its three plans average 48.8, ahead of `carbon_med` with 40.0. Of all plans of the other bots, only `stormfront` scored more than its worst one.
- **Combining Infantry pressure with a later Tank strike paid off:** `airstrike` gained 21.6 points with it. But its opening now looks like `siege`.
- **The tournament score and the plan scores can disagree.** `carbon_med` scored 62.5 in the tournament, more than its best plan (55.2), and `neon_high` 36.9 with plans that average 27.4. Each tournament game draws one plan from its seed, so luck plays a part. Trust the plan table when you choose what to work on.

### What players say

`playtest_notes.md` has no opinions on any plan yet. It says "(No notes yet.)", so there is nothing to quote. If notes appear, they come before win rates.

### Combined Standings

| Overall | Competitor | Mean Score% | W-L-TO (R33) | Mean Elo | 1v1 Rank / Elo / Score% | 2v2 Rank / Elo / Score% | 1v1 W-L-TO | 2v2 W-L-TO |
| :---: | :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| **#1** | **`carbon_med`** *(champion)* | **62.5%** | 89-28-27 (69-57-18) | **1973.9** | #1 / 2065.5 / 72.4% | #3 / 1882.2 / 52.5% | 52-13-7 | 37-15-20 |
| #2 | `hof_boss` *(R33 `carbon_med` copy, now replaced)* | 56.3% | 80-38-26 | 1948.2 | #3 / 1902.5 / 48.9% | #1 / 1993.9 / 63.8% | 35-30-7 | 45-8-19 |
| #3 | `hof_r33_carbon` *(anchor, now replaced)* | 53.5% | 76-44-24 | 1900.0 | #5 / 1900.0 / 49.1% | #2 / 1900.0 / 57.8% | 35-29-8 | 41-15-16 |
| #4 | `hof_r31_opus` *(`hof:prev2`)* | 43.4% | 62-57-25 | 1826.5 | #4 / 1900.7 / 47.5% | #6 / 1752.2 / 39.3% | 34-29-9 | 28-28-16 |
| **#5** | **`opus_med`** | **42.8%** | 61-46-37 (60-50-34) | **1852.5** | #2 / 1929.1 / 47.6% | #4 / 1776.0 / 38.0% | 34-23-15 | 27-23-22 |
| #6 | `exp_flanker` | 38.0% | 54-48-42 | 1829.0 | #6 / 1893.3 / 44.8% | #5 / 1764.6 / 31.3% | 32-28-12 | 22-20-30 |
| **#7** | **`neon_high`** | **36.9%** | 52-76-16 (30-93-21) | **1759.4** | #9 / 1821.4 / 39.3% | #8 / 1697.4 / 34.4% | 28-40-4 | 24-36-12 |
| #8 | `exp_ambush` | 34.3% | 48-59-37 | 1787.6 | #7 / 1841.4 / 37.2% | #7 / 1733.8 / 31.4% | 26-32-14 | 22-27-23 |
| **#9** | **`sonnet_high`** | **28.5%** | 41-77-26 (42-87-15) | **1716.4** | #8 / 1826.7 / 38.9% | #9 / 1606.0 / 18.1% | 28-39-5 | 13-38-21 |
| **#10** | **`helium_high`** | **14.0%** | 20-110-14 (35-75-34) | **1581.8** | #10 / 1689.0 / 19.5% | #10 / 1474.5 / 8.5% | 14-55-3 | 6-55-11 |

- **Gap to `carbon_med`:** `opus_med` 121.4 Elo, `neon_high` 214.5, `sonnet_high` 257.5, `helium_high` 392.1.
- **Timeouts:** 137 of 720 games (19%), after 128 (18%). For the league bots they stayed at 9% in 1v1 and went from 25% to 24% in 2v2.
- **Fewer Derricks in 2v2:** league teams captured 4.4 per match, after 5.5, and earned 15361 cr from them, after 17169.

### 1v1 Standings

| Rank | Competitor | Elo | Score% | Ahead% | W-L-TO | Mean APM | Avg Factory | Avg Scrap | Derricks (Cap / Bonus) | Avg Lost |
| :---: | :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| #1 | `carbon_med` | 2065.5 | 72.4% | 76.9% | 52-13-7 | 73.1 | 388.5s | 781 cr | 4.5 / 11190 cr | 62.0 |
| #2 | `opus_med` | 1929.1 | 47.6% | 56.9% | 34-23-15 | 52.2 | 214.6s | 2763 cr | 4.5 / 11429 cr | 84.1 |
| #3 | `hof_boss` | 1902.5 | 48.9% | 53.4% | 35-30-7 | 73.1 | 400.9s | 744 cr | 3.9 / 9883 cr | 81.3 |
| #4 | `hof_r31_opus` | 1900.7 | 47.5% | 52.8% | 34-29-9 | 49.9 | 302.4s | 1976 cr | 4.1 / 10195 cr | 76.4 |
| #5 | `hof_r33_carbon` | 1900.0 | 49.1% | 54.9% | 35-29-8 | 72.9 | 364.6s | 861 cr | 4.0 / 10688 cr | 83.6 |
| #6 | `exp_flanker` | 1893.3 | 44.8% | 52.5% | 32-28-12 | 49.3 | 270.6s | 2783 cr | 4.3 / 11477 cr | 77.0 |
| #7 | `exp_ambush` | 1841.4 | 37.2% | 46.9% | 26-32-14 | 49.6 | 297.6s | 2477 cr | 4.1 / 11862 cr | 74.9 |
| #8 | `sonnet_high` | 1826.7 | 38.9% | 41.8% | 28-39-5 | 61.1 | 197.9s | 1302 cr | 4.3 / 10038 cr | 113.1 |
| #9 | `neon_high` | 1821.4 | 39.3% | 42.4% | 28-40-4 | 62.6 | 187.8s | 1873 cr | 4.1 / 9674 cr | 55.8 |
| #10 | `helium_high` | 1689.0 | 19.5% | 21.5% | 14-55-3 | 70.2 | 294.5s | 934 cr | 3.1 / 6619 cr | 101.1 |

### 2v2 Standings

| Rank | Competitor | Elo | Score% | Ahead% | W-L-TO | Mean APM | Avg Factory | Avg Scrap | Derricks (Cap / Bonus) | Avg Lost |
| :---: | :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| #1 | `hof_boss` | 1993.9 | 63.8% | 77.4% | 45-8-19 | 73.5 | 427.8s | 979 cr | 4.8 / 17169 cr | 173.5 |
| #2 | `hof_r33_carbon` | 1900.0 | 57.8% | 69.3% | 41-15-16 | 72.9 | 371.5s | 1034 cr | 5.1 / 17099 cr | 164.6 |
| #3 | `carbon_med` | 1882.2 | 52.5% | 66.5% | 37-15-20 | 73.3 | 431.4s | 1375 cr | 4.8 / 19126 cr | 200.1 |
| #4 | `opus_med` | 1776.0 | 38.0% | 51.4% | 27-23-22 | 46.4 | 242.3s | 3053 cr | 4.7 / 16546 cr | 163.7 |
| #5 | `exp_flanker` | 1764.6 | 31.3% | 50.6% | 22-20-30 | 48.7 | 164.1s | 4019 cr | 4.5 / 18077 cr | 180.0 |
| #6 | `hof_r31_opus` | 1752.2 | 39.3% | 49.6% | 28-28-16 | 43.4 | 292.8s | 2541 cr | 4.5 / 15265 cr | 158.4 |
| #7 | `exp_ambush` | 1733.8 | 31.4% | 46.8% | 22-27-23 | 47.9 | 174.5s | 3211 cr | 4.5 / 17903 cr | 168.5 |
| #8 | `neon_high` | 1697.4 | 34.4% | 43.1% | 24-36-12 | 63.9 | 205.2s | 3181 cr | 4.5 / 14864 cr | 126.3 |
| #9 | `sonnet_high` | 1606.0 | 18.1% | 30.1% | 13-38-21 | 59.0 | 217.3s | 2237 cr | 4.9 / 15092 cr | 251.1 |
| #10 | `helium_high` | 1474.5 | 8.5% | 15.3% | 6-55-11 | 69.2 | 316.1s | 1525 cr | 3.2 / 11178 cr | 240.3 |

### Head-to-Head Highlights

Each cell shows the row bot's **wins-losses-timeouts over both modes**, 16 games in all. The records were worked out from the score tables of the two reports. Single cells are noisy.

| | `carbon_med` | `opus_med` | `sonnet_high` | `neon_high` | `helium_high` | `hof_r33_carbon` | `hof_r31_opus` | `hof_boss` | `exp_flanker` | `exp_ambush` |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| `carbon_med` | - | 10-1-5 | 8-5-3 | 9-5-2 | 16-0-0 | 6-4-6 | 15-0-1 | 7-6-3 | 9-3-4 | 9-4-3 |
| `opus_med` | 1-10-5 | - | 7-5-4 | 12-1-3 | 13-1-2 | 6-5-5 | 6-5-5 | 5-8-3 | 5-5-6 | 6-6-4 |
| `sonnet_high` | 5-8-3 | 5-7-4 | - | 3-11-2 | 9-4-3 | 5-9-2 | 3-11-2 | 7-6-3 | 2-11-3 | 2-10-4 |
| `neon_high` | 5-9-2 | 1-12-3 | 11-3-2 | - | 12-4-0 | 5-11-0 | 3-12-1 | 1-13-2 | 4-9-3 | 10-3-3 |
| `helium_high` | 0-16-0 | 1-13-2 | 4-9-3 | 4-12-0 | - | 2-14-0 | 0-14-2 | 3-11-2 | 1-12-3 | 5-9-2 |

- **`sonnet_high` is the 1v1 specialist against the `carbon_med` family:** 5-3 against `carbon_med`, 5-3 against the anchor and 5-2-1 against the boss. In 2v2 the same three opponents beat it 15 times and lost twice.
- **`carbon_med` won 25 of its 32 games against the two `opus_med` versions** and lost one.
- **`neon_high` beat `sonnet_high` 8 to 0 in 1v1**, but won only 1 of 16 against `opus_med` and 1 of 16 against the boss.
- **`helium_high` lost all 16 games against `carbon_med`.**

### How the archived games were decided

The reports archive 40 losses, two per bot and mode, from only four seeds. They show **how** games are lost, not how often: `neon_high` won 28 of them, although it won only 52 of its 144 games. The archives do not name the plans, so plan names below are inferred from the opening.

- **No early base kills this time.** The shortest archived game lasted 375 s. In Round 33, 8 of the 40 ended before 4:00.
- **`neon_high` wins with Tanks.** In its 28 archived wins the Factory stood after 151 to 244 s, and it ended with 10 to 48 Tanks. It collects scrap while it grows.
- **`carbon_med` wins with Helicopters and few soldiers:** in 8 of its 11 archived wins it had at most 24 soldiers at 5:00 and at least one Helicopter by 7:30, which fits `skyfall`. All 8 are the same `farmland` seed (`13503`).

### Evolution outcomes

**Skipped (`--skip-evolve`).** The tournament report says that evolution is temporarily disabled, and there is no `evolution/round_34/`. No gene values changed, and there are no range-limit flags to act on.

### Behavioral Post-Mortems & Round 35 Priorities

Causes marked "likely" are inferred from telemetry. 2v2 numbers are team totals. The ideas are starting points; use something better if you have it.

**`carbon_med` (League #1, champion: 1v1 #1, 2v2 #3)**
- **Your third title in a row:** 89 wins and 28 losses, and a lead of 11.1 league points, after 5.2. 1v1 rose from 48.8 to 72.4.
- **Your plans did not improve as much as that suggests.** Together they average 40.0, after 44.1. Part of the tournament score is probably luck with the plan draw.
- **`skyfall` is now your worst plan: 36.5 to 29.8, with 29% timeouts.** Its ground force comes very late. In the 8 archived wins that fit `skyfall`, the Factory stood after 392 to 729 s or never, and no game had more than 1 Tank at 10:00. Two of these wins took 1400 and 1459 s.
- **`skyfall` may depend on the map.** Those 8 wins are all from one `farmland` seed. No archived loss shows it, so trace `alpine_village` and `urban_desert` yourself.
- **`ironclad` improved to 35.0, but its Tanks still die.** In all four archived losses, probably `ironclad`, `neon_high` outgrew you: 1 Tank against 7 and 1 against 11 at t=600s in 1v1, 4 against 11 and 0 against 21 in 2v2.
- **`stormfront` fell by 11.4 points.** It is still the best plan in the league (55.2).
- **Weak spot:** 2v2 against strong opponents, with 1-5-2 against the boss and 1-3-4 against your own Round 33 version.
- **Priorities:** make `skyfall` finish its games: once its Helicopters have won the air, add Tanks or more Infantry earlier. Then keep the Tanks of `ironclad` alive from 5:00 to 10:00. Do not touch `stormfront` without an `ab`. You have 264 lines of room.

**`opus_med` (League #2: 1v1 #2, 2v2 #4)**
- **You have the strongest plans in the league:** 50.4, 48.6 and 47.3. All three gained more than the field.
- **`airstrike` made the largest gain of any plan, +21.6.** Infantry pressure first and a joint strike later is a good idea, so keep it.
- **But `airstrike` and `siege` now count as one plan, which costs 10 points.** Both open with Infantry at the enemy base. Without the penalty you would be one point behind the champion.
- **You do not finish:** 37 timeouts, the most of the league bots: 15 in 1v1 (after 8) and 22 in 2v2 (after 26).
- **`carbon_med` is your problem opponent:** 1 win, 10 losses, 5 timeouts. In the archived 1v1 losses your Infantry fell from 18 at 2:00 to 3 at 5:00 in one game, and from 18 at 3:00 to 8 at 5:00 in the other, while 1185 and 1778 cr lay unspent.
- **Priorities:** make `siege` and `airstrike` different in at least two of these: buildings and their timing, army mix, first attack, and where the army goes. Opening `airstrike` with a Helipad is one way, but the old Helipad opening scored only 25.7, so keep its Infantry pressure or its Tanks. Confirm that neither plan loses strength. Then replace lost Infantry at once. You have 933 lines of room; `NOTES.md` has 87 of 100.

**`sonnet_high` (League #3: 1v1 #8, 2v2 #9)**
- **All three plans got stronger, but the tournament score did not** (29.4 to 28.5). 1v1 fell from 47.3 to 38.9; 2v2 rose from 11.5 to 18.1. The 0 to 8 against `neon_high`, after 6 wins last round, explains nearly all of the 1v1 loss.
- **`storm` gained 10.1 points** and `thicket` is your best plan (36.5). These Infantry floods are the likely reason why you beat the `carbon_med` family in 1v1.
- **`line` is still the worst plan (17.8)**, with 27% timeouts. Waiting for more Tanks fails when the enemy builds them faster. In a 1v1 loss to `neon_high` it was 11 against 11 Tanks at t=600s and 1 against 24 at t=900s. In another it was 5 against 17 at t=450s.
- **You stop replacing what you lose.** In the first of these games the Barracks was gone by t=450s and never came back, and you had 1 Engineer.
- **2v2 waves still melt:** in both archived losses your team fell from 28 or 29 soldiers to 18 between t=120s and t=180s, while 2728 and 2928 cr lay unspent.
- **Priorities:** give `line` a reason to attack before the enemy's Tanks are many, for example a fixed time around 6:00 or a flank attack with Infantry, and rebuild a lost Barracks. Then spend the idle 2v2 credits at 3:00. You have by far the most room (2,397 lines) and are eligible for a clean slate (257.5 Elo behind).

**`neon_high` (League #4: 1v1 #9, 2v2 #8)**
- **The largest gain in wins of the field:** 52 wins and 76 losses, after 30 and 93. The tournament score rose from 21.8 to 36.9, in both modes.
- **A faster Factory is the likely cause:** 187.8 s in 1v1, after 228.6, now the fastest of the field. You also lose the fewest units in both modes (55.8 and 126.3).
- **`ambush` and `air` are lookalikes for the second round, which costs 10 points again.** Both start with a fast Factory and a Tank line. Adding a Helipad afterwards is not enough.
- **`air` is also your worst plan (17.3)** and gained only 1.3 points.
- **Few Tanks without cover lose to Helicopters and Infantry.** In all four archived losses to `carbon_med` the enemy had no Tank at t=450s, only 15 to 23 soldiers and 1 to 4 Helicopters. Your 2 to 4 Tanks of t=300s never grew beyond 5.
- **Your early attack is still expensive:** in two 1v1 games against `exp:ambush` you went from 20 soldiers to 6 and 9 between t=120s and t=180s. You won both, but with the Tanks.
- **Priorities:** rebuild `air` around a different opening, for example a Helipad before the Factory and an attack by air on Engineers and Derricks, so that it differs from `ambush` in at least two visible ways. Then give your Tanks more Bazooka Infantry against Helicopters. **You have only 128 lines of room**, so delete old `air` code first. You are eligible for a clean slate (214.5 Elo behind).

**`helium_high` (League #5, last: 1v1 #10, 2v2 #10)**
- **The largest regression of the field:** 20 wins and 110 losses, after 35 and 75. The tournament score fell from 25.2 to 14.0; 2v2 fell from 26.2 to 8.5.
- **`vanguard`, the replacement for `bastion`, scored 0.8.** Only 6% of its games time out, so it loses nearly all of them outright. `bastion` had 12.5. A score this low suggests a defect, not just a weak idea.
- **The other plans fell too:** `spearhead` by 7.1 points and `iron_line` by 2.5, while the field gained. A shared Round 34 edit to economy or defense is a likely cause.
- **You stop spending.** In a 2v2 loss to `neon_high` your team had 4104 cr at t=450s, with 4 intact Barracks, 7 soldiers and no Engineer. In another it held 2052 cr at t=300s and 2137 cr at t=450s, while its Infantry fell from 29 to 5.
- **Your Tanks come too late:** the average Factory went from 197 s to 294.5 s in 1v1 and from 208.6 s to 316.1 s in 2v2. None of the four archived losses shows a single Tank of yours, while the enemy had 5 to 7 at t=300s.
- **You hold the fewest Derricks:** 3.1 in 1v1 and 3.2 in 2v2, where you had 4.8 last round.
- **Priorities:** run a free `trace` of `vanguard` with `--micro` and find out why it stops producing. Keep every Barracks training and always replace lost Engineers. If `vanguard` is not close to your other plans after about 10 minutes, replace its idea. Then run `ab --ref 8f35a43 --plan iron_line` to find the shared regression. You have 424 lines of room and are eligible for a clean slate (392.1 Elo behind).

---

## Part 3: Round 35 Rules & Workflow

- **Score:** (tournament score + score of the worst plan) / 2 - 10 for each plan short of three different ones. One point on your worst plan is worth about 0.67 league points, until another plan becomes the worst; one point on any other plan about 0.17.
- **`ARENA_ROUND=35`, with the usual limits:**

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

- **Default opponents** of `check`, `check2v2`, `plans`, `ab` and `final-check` are `hof:prev1` and the leader, `bot:carbon_med`. **At the start of the round these are the same bot**, so name others with `--opponents` in `ab` and `plans`. For `carbon_med` the second opponent is `bot:opus_med`.
- Run everything from your worktree root through the wrapper:

  ```bash
  export ARENA_ROUND=35
  WRAPPER="$(git rev-parse --show-toplevel)/scripts/arena-worker.sh"

  # FREE: does the plan keep up with a growing Tank army?
  "$WRAPPER" <bot_id> trace --a bot:<bot_id>#<plan> --b bot:neon_high#ambush --seed 101 --interval 120 --max-mins 25

  # FREE: does it survive Helicopters and massed Infantry?
  "$WRAPPER" <bot_id> trace --a bot:<bot_id>#<plan> --b hof:prev1#skyfall --seed 101 --interval 120 --max-mins 25 --micro
  "$WRAPPER" <bot_id> trace --a bot:<bot_id>#<plan> --b hof:prev1#stormfront --seed 101 --interval 120 --max-mins 25

  # Did the change help this plan? (32 games)
  "$WRAPPER" <bot_id> ab --plan <plan> --suite screen --mode 1v1 --opponents hof:prev1,hof:prev2

  # Are the plans different now? (48 games)
  "$WRAPPER" <bot_id> plans --suite screen --mode 1v1 --opponents hof:prev2

  # Before you commit, both FREE
  "$WRAPPER" <bot_id> test
  "$WRAPPER" <bot_id> final-check
  ```

- **Pass `--max-mins 25` to `trace`**, which otherwise stops earlier. To replay a loss, also pass the `--suite` you ran, plus `--swapped` when the loss says `swp=true`.
- **A new or renamed plan has no earlier version**, so measure it with `plans` or `eval`, not with `ab --plan`.
- **Suggested order:**
  1. If two of your plans count as one, or a plan is broken, start there.
  2. Otherwise trace your worst plan once, and any plan that fell by more than 5 points.
  3. If you suspect your Round 34 edits, run `ab --ref 8f35a43` and take back what hurt.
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
- **Official Round 35:** all bots are integrated, then play **1v1** and **2v2** on an unseen seed suite with `hof:prev1`, `hof:prev2`, `hof:boss`, `exp:flanker` and `exp:ambush` in the field, and every plan plays all opponents. Do not run `round:<N>` suites yourself.
