# Round 34 Competitor Brief: Same Rules, Weak Third Plans

Round 34 of the Ochre Alert Competitive AI League (5-model field: **`neon_high`**, **`carbon_med`**, **`helium_high`**, **`sonnet_high`**, **`opus_med`**).

**Do these first:**

1. **Everyone:** the game has not changed since the Round 33 tournament. Round 33 results and seeds are valid evidence.
2. **Everyone:** each bot has the same worst plan as last round, and all five got weaker. If tuning has failed twice, replace the plan's idea.
3. **Everyone:** check your base at 2:00 to 4:00. Of the 40 archived losses, 8 ended before 4:00, half of them with 900 or more unspent credits.
4. **`neon_high`:** `ambush` and `air` now count as one plan. That costs 10 league points.
5. **Everyone except `carbon_med`:** `hof:prev1` and `bot:carbon_med` are the same bot at the start of the round. Name other opponents to get a second opinion.
6. **Limits:** 25 minutes, 30 turns, 512 games, one free `final-check`.

---

## Part 1: What Changed Since Round 33

### 1. Change list

| Area | Change since the Round 33 brief |
| :--- | :--- |
| `game_vars.toml` (balance) | **None** |
| `rts-sim` rules | **None** |
| Maps | **None.** The league plays `alpine_village`, `urban_desert` and `farmland` |
| Shared AI code in `rts-ai` | **None that affects play.** Only the bot order, ratings and descriptions shown to players |
| `rts-arena` | **Only the name of the new anchor.** Scoring and suites are unchanged |
| League bots | All five Round 33 submissions are integrated |
| Hall of Fame | `hof:prev1` is now `hof_r33_carbon` (section 3) |

### 2. The rules that were new in Round 33

Round 33 was the first tournament under these rules. They still apply; [SIM_MECHANICS.md](../../docs/SIM_MECHANICS.md) has the details.

- **A Tank shoots 60 tiles but sees 30.** Beyond its own sight it needs Infantry or a Helicopter as spotter. Tanks, Engineers and buildings cannot spot.
- **Spotted fire is delayed by 0.7 to 1.3 s and is less accurate** until the gunner has corrected its aim. The correction is lost when the target moves more than 4.5 tiles or the Tank more than 3.
- **Targets per spotter:** 3 for a dug-in or garrisoned soldier, 2 for a soldier in the open, 2 for a Helicopter.
- **Bazookas and Helicopter weapons need the shooter's own sight.**
- **Soldiers in buildings are not hidden.** Forest and crops still hide them.
- **Smoke:** Tanks can fire out of it at spotted targets. Nothing can hit a target inside it from more than 3.5 tiles.

### 3. Hall-of-Fame anchors

| Spec | Name in results | Snapshot | Elo |
| :--- | :--- | :--- | :--- |
| **`hof:prev1`** | `hof_r33_carbon` | Round 33 #1, `carbon_med` | **frozen at `1900.0`** |
| **`hof:prev2`** | `hof_r31_opus` | Round 31 #1, `opus_med` | floats |
| **`hof:boss`** | `hof_boss` | `hof:prev1` with `+20%` base income | floats |

- **The distinct-line rule** requires the two slots to come from different bots. `carbon_med` won twice in a row, so it replaced its own snapshot and `hof:prev2` stayed.
- **The new anchor may be weaker than the old one.** The Round 32 snapshot scored 59.0 in the Round 33 tournament; the version that replaces it scored 48.6.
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
| **`hof:boss`** | `+20%` | Plays the three plans of the Round 33 `carbon_med` | **Yes** |
| **`exp:flanker`** | `+10%` | Attacks in two wings and raids Derricks | **Yes** |
| **`exp:ambush`** | `+10%` | Hidden `HoldFire` spotters feed long-range fire while it creeps forward | **Yes** |
| **`exp:rush`** | `+10%` | Early Infantry and Engineers go for your Derricks and opening | Practice only |
| **`exp:urban`** | `+10%` | Spotters in buildings and forest, with Artillery and Smoke | Practice only |
| **`exp:greed`** | `+10%` | 4-Engineer Derrick boom, then 2 Factories and a Helipad | Practice only |
| **`exp:gunship`** | `+10%` | Massed Helicopters: rockets into the rear of Tanks, guns on Engineers | Practice only |

The bonus applies to base income only. Run any of them with `--b <spec>`.

**The boss won Round 33 with 69.8%.** The five league bots won 10 of their 80 games against it and lost 59. Nine of the ten wins came in 1v1; in 2v2 only `helium_high` beat it, once.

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

**Did your own Round 33 edits hurt?** You can test this, because the game is the same. `ab --ref 5c9a03d` compares your bot with its version before Round 33:

```bash
"$WRAPPER" <bot_id> ab --ref 5c9a03d --plan <plan> --suite screen --mode 1v1 --opponents hof:prev2,exp:ambush
```

This costs 32 games. **With this option use only `hof:prev2` and `exp:` opponents.** `hof:prev1`, `hof:boss` and the league bots were different bots at that commit, so the comparison would be wrong.

**`final-check` fails if** you have fewer than three different plans, if a plan scores more than 10 points below your first one (**30% is always enough**), or if you got worse by more than `1.25` standard errors. If you added or renamed plans, only the first one must be as strong as before.

### 7. Code Structure Rules and Edit & Context Discipline

Both are mandatory; the full text is at the end of [WORKER_PLAYBOOK.md](../../docs/WORKER_PLAYBOOK.md).

- **Structure:** at most **4,500 lines plus 500 for each plan after the first**, so **5,500 with three plans**, without `thoughts.rs`. Under **750 per file**. No function over ~120 lines, no dead branches.
- **Room left under 5,500** (counted with `wc -l`; `test` has the last word):

  | Bot | Lines now | Room | Largest file | `NOTES.md` (max 100) |
  | :--- | :---: | :---: | :--- | :---: |
  | `neon_high` | 5,313 | **187** | `state.rs` **715**, `air.rs` **713** | 47 |
  | `helium_high` | 5,278 | **222** | `bastion.rs`, 575 | 48 |
  | `carbon_med` | 5,236 | **264** | `arbiter.rs`, 397 | 50 |
  | `opus_med` | 4,633 | 867 | `tanks.rs` and `memory.rs`, 424 | 93 |
  | `sonnet_high` | 3,203 | 2,297 | `orders.rs`, 398 | 78 |

- **Saving and restoring:** new state in your bot must be saved too. Shared tests compare a restored bot with the original.
- **Edits:** patch only the changed lines and keep each edit call under ~8 KB.
- **Context:** read ~100-line slices. Near 200k tokens, compact or record progress in `NOTES.md` and continue from a short summary.
- **Clean-slate refactor rounds:** a bot that trails the leader by more than `150` Elo is eligible for a rewrite without the small-edit limits. **`neon_high` (190.1 behind) and `sonnet_high` (151.0) are eligible.** The coordinator decides, so keep to small edits unless your prompt says otherwise. Replacing one plan needs no permission.

---

## Part 2: Round 33 Results

720 games, `80 APM`, `--suite round:34`, `0` APM drops, Elo anchored at `hof_r32_carbon = 1900.0`. Every bot peaked at 80.0 APM. Reports: [combined](../tournaments/round_33.md), [1v1](../tournaments/round_33_1v1.md), [2v2](../tournaments/round_33_2v2.md), [plans](../tournaments/round_33_plans.md).

### League standings

| Rank | Competitor | League score (R32) | Tournament score (R32) | Worst plan (R32) | Different plans |
| :---: | :--- | :---: | :---: | :--- | :---: |
| **#1** | **`carbon_med`** *(champion)* | **39.0** (41.9) | 48.6 (46.5) | `ironclad` 29.3 (37.4) | 3 of 3 |
| **#2** | **`opus_med`** | **33.8** (31.4) | 41.9 (31.6) | `airstrike` 25.7 (31.2) | 3 of 3 |
| **#3** | **`sonnet_high`** | **21.6** (24.0) | 29.4 (27.9) | `line` 13.8 (20.2) | 3 of 3 |
| **#4** | **`helium_high`** | **18.8** (24.5) | 25.2 (30.2) | `bastion` 12.5 (18.7) | 3 of 3 |
| **#5** | **`neon_high`** | **8.9** (31.4) | 21.8 (35.4) | `air` 16.0 (27.4) | **2 of 3** |

Without the lookalike penalty `neon_high` would have 18.9, level with `helium_high`.

### Every plan

**Bold** plans are the worst of each bot. All 15 plans together averaged 29.5, after 36.2 in Round 32. The field was harder: two copies of the Round 32 `carbon_med` were in it, one with extra income. **A fall of about 7 points is therefore normal**; look at plans that moved much more or much less.

| Plan | R32 | R33 | Change | Timeouts | Closest lookalike | What it does |
| :--- | :---: | :---: | :---: | :---: | :--- | :--- |
| **`carbon_med#ironclad`** | 37.4 | 29.3 ± 3.2 | -8.1 | 20% | `skyfall` | Balanced opening into fast Factories, stealth spotters, single-rank tank line and flank raiders |
| `carbon_med#stormfront` | 70.8 | 66.6 ± 3.3 | -4.2 | 17% | `skyfall` | Dual-Barracks infantry siege using garrisons, trenches, and smoke before a Factory transition |
| `carbon_med#skyfall` | 37.5 | 36.5 ± 3.3 | -1.0 | 31% | `ironclad` | Fast dual-Helipad gunship wings raiding engineers and flanks with perimeter airlift drops |
| `opus_med#gunline` | 37.4 | 45.2 ± 3.5 | **+7.8** | 34% | `airstrike` | Tanks wait behind hidden lookouts, then attack in one superior wave |
| `opus_med#siege` | 45.2 | 42.1 ± 3.4 | -3.1 | 25% | `airstrike` | Mass infantry digs trenches around the enemy base early, then storms it |
| **`opus_med#airstrike`** | 31.2 | 25.7 ± 3.1 | -5.5 | 18% | `siege` | Early Helipad: helicopters hunt engineers and tanks, infantry lands behind them |
| **`sonnet_high#line`** | 20.2 | 13.8 ± 2.3 | -6.4 | 32% | `storm` | A trench line that creeps forward once it has more tanks, its soldiers spotting for the guns |
| `sonnet_high#storm` | 32.0 | 20.5 ± 2.9 | -11.5 | 6% | `thicket` | A mob of rifles at your door within minutes; tanks and smoke if it drags on |
| `sonnet_high#thicket` | 35.1 | 33.4 ± 3.3 | -1.7 | 2% | `storm` | Barracks upon barracks: ambushes at your derricks, then a flood of bazookas |
| `helium_high#iron_line` | 22.4 | 21.6 ± 2.7 | -0.8 | 24% | `bastion` | Barracks into fast Factory, stealth spotters, and a combined-arms tank line |
| **`helium_high#bastion`** | 18.7 | 12.5 ± 2.1 | -6.2 | 33% | `iron_line` | Dug-in spotters guide long-range armor from behind, then counter-attack broken waves |
| `helium_high#spearhead` | 27.6 | 24.5 ± 2.9 | -3.1 | 3% | `bastion` | Dual-Barracks flanking infantry blitz straight onto enemy production, tanks follow |
| `neon_high#ambush` | 45.9 | 19.5 ± 2.8 | **-26.4** | 9% | `air` (**not distinct**) | Fast Factory, then a creeping tank line and a late pincer attack |
| `neon_high#rush` | 54.5 | 35.8 ± 3.4 | **-18.7** | 12% | `ambush` | Infantry storms the base before tanks are out; its own tanks follow late |
| **`neon_high#air`** | 27.4 | 16.0 ± 2.3 | -11.4 | 14% | `ambush` (**not distinct**) | Early Helipad: gunships raid flanks and spot for a long-range tank line |

- **Only `gunline` improved.** It waits behind hidden lookouts and then attacks once with superior numbers.
- **Trench lines that guide guns from behind are the two weakest plans of the league:** `bastion` (12.5) and `line` (13.8). Both time out in about a third of their games. The last brief recommended this idea to both bots, and it has not worked so far.
- **Massed early Infantry is still best:** `stormfront` leads the next plan by 21 points.

### What players say

`playtest_notes.md` has no opinions on any plan yet. It says "(No notes yet.)", so there is nothing to quote. If notes appear, they come before win rates.

### Combined Standings

| Overall | Competitor | Mean Score% | W-L-TO (R32) | Mean Elo | 1v1 Rank / Elo / Score% | 2v2 Rank / Elo / Score% | 1v1 W-L-TO | 2v2 W-L-TO |
| :---: | :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| #1 | `hof_boss` *(R32 `carbon_med` copy, now replaced)* | 69.8% | 100-23-21 | 1981.2 | #1 / 1908.3 / 66.8% | #1 / 2054.1 / 72.7% | 48-18-6 | 52-5-15 |
| #2 | `hof_r32_carbon` *(anchor, now replaced)* | 59.0% | 84-33-27 | 1900.0 | #2 / 1900.0 / 62.7% | #2 / 1900.0 / 55.2% | 45-18-9 | 39-15-18 |
| **#3** | **`carbon_med`** *(champion)* | **48.6%** | 69-57-18 (66-51-27) | **1791.0** | #6 / 1771.6 / 48.8% | #4 / 1810.3 / 48.4% | 35-34-3 | 34-23-15 |
| **#4** | **`opus_med`** | **41.9%** | 60-50-34 (45-45-54) | **1777.0** | #3 / 1823.2 / 53.1% | #6 / 1730.8 / 30.8% | 38-26-8 | 22-24-26 |
| #5 | `exp_ambush` | 41.1% | 58-52-34 | 1791.0 | #8 / 1737.5 / 38.2% | #3 / 1844.4 / 44.0% | 27-34-11 | 31-18-23 |
| #6 | `hof_r31_opus` *(`hof:prev2`)* | 40.5% | 58-65-21 | 1744.3 | #4 / 1790.8 / 48.8% | #7 / 1697.9 / 32.2% | 35-30-7 | 23-35-14 |
| #7 | `exp_flanker` | 39.4% | 56-57-31 | 1763.8 | #7 / 1752.1 / 43.2% | #5 / 1775.6 / 35.6% | 31-35-6 | 25-22-25 |
| **#8** | **`sonnet_high`** | **29.4%** | 42-87-15 (40-71-33) | **1640.0** | #5 / 1781.9 / 47.3% | #10 / 1498.2 / 11.5% | 34-32-6 | 8-55-9 |
| **#9** | **`helium_high`** | **25.2%** | 35-75-34 (42-57-45) | **1666.8** | #9 / 1635.8 / 24.3% | #8 / 1697.8 / 26.2% | 17-46-9 | 18-29-25 |
| **#10** | **`neon_high`** | **21.8%** | 30-93-21 (49-63-32) | **1600.9** | #10 / 1596.6 / 21.0% | #9 / 1605.1 / 22.5% | 15-52-5 | 15-41-16 |

- **Gap to `carbon_med`:** `opus_med` 14.0 Elo, `helium_high` 124.2, `sonnet_high` 151.0, `neon_high` 190.1.
- **More games are decided:** 128 of 720 timed out (18%), after 223 (31%). For the league bots, timeouts fell from 19% to 9% in 1v1 and from 34% to 25% in 2v2.

### 1v1 Standings

| Rank | Competitor | Elo | Score% | Ahead% | W-L-TO | Mean APM | Avg Factory | Avg Scrap | Derricks (Cap / Bonus) | Avg Lost |
| :---: | :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| #1 | `hof_boss` | 1908.3 | 66.8% | 70.6% | 48-18-6 | 72.8 | 366.3s | 807 cr | 5.2 / 11534 cr | 68.0 |
| #2 | `hof_r32_carbon` | 1900.0 | 62.7% | 68.4% | 45-18-9 | 72.1 | 351.5s | 881 cr | 5.1 / 11402 cr | 55.8 |
| #3 | `opus_med` | 1823.2 | 53.1% | 58.4% | 38-26-8 | 53.4 | 303.1s | 2332 cr | 5.3 / 12818 cr | 86.2 |
| #4 | `hof_r31_opus` | 1790.8 | 48.8% | 53.7% | 35-30-7 | 52.2 | 302.5s | 2285 cr | 5.2 / 11768 cr | 81.2 |
| #5 | `sonnet_high` | 1781.9 | 47.3% | 50.8% | 34-32-6 | 65.2 | 213.3s | 827 cr | 4.9 / 9692 cr | 111.5 |
| #6 | `carbon_med` | 1771.6 | 48.8% | 51.1% | 35-34-3 | 72.3 | 364.0s | 669 cr | 4.8 / 9908 cr | 74.2 |
| #7 | `exp_flanker` | 1752.1 | 43.2% | 47.1% | 31-35-6 | 48.7 | 273.2s | 2575 cr | 5.1 / 11981 cr | 75.1 |
| #8 | `exp_ambush` | 1737.5 | 38.2% | 45.7% | 27-34-11 | 48.6 | 280.7s | 2561 cr | 4.8 / 11813 cr | 75.7 |
| #9 | `helium_high` | 1635.8 | 24.3% | 30.4% | 17-46-9 | 66.0 | 197.0s | 1424 cr | 3.3 / 8230 cr | 112.2 |
| #10 | `neon_high` | 1596.6 | 21.0% | 23.8% | 15-52-5 | 62.7 | 228.6s | 1553 cr | 3.9 / 8313 cr | 63.9 |

### 2v2 Standings

| Rank | Competitor | Elo | Score% | Ahead% | W-L-TO | Mean APM | Avg Factory | Avg Scrap | Derricks (Cap / Bonus) | Avg Lost |
| :---: | :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| #1 | `hof_boss` | 2054.1 | 72.7% | 83.1% | 52-5-15 | 73.1 | 408.9s | 1065 cr | 6.0 / 18598 cr | 139.4 |
| #2 | `hof_r32_carbon` | 1900.0 | 55.2% | 67.4% | 39-15-18 | 72.8 | 429.4s | 1200 cr | 5.9 / 20585 cr | 163.2 |
| #3 | `exp_ambush` | 1844.4 | 44.0% | 58.4% | 31-18-23 | 48.9 | 183.9s | 3912 cr | 5.5 / 19850 cr | 170.5 |
| #4 | `carbon_med` | 1810.3 | 48.4% | 59.1% | 34-23-15 | 72.9 | 380.3s | 962 cr | 5.6 / 19888 cr | 181.2 |
| #5 | `exp_flanker` | 1775.6 | 35.6% | 51.4% | 25-22-25 | 51.1 | 175.8s | 4060 cr | 5.7 / 20072 cr | 193.3 |
| #6 | `opus_med` | 1730.8 | 30.8% | 45.6% | 22-24-26 | 46.2 | 266.2s | 3731 cr | 6.2 / 19627 cr | 188.3 |
| #7 | `hof_r31_opus` | 1697.9 | 32.2% | 41.2% | 23-35-14 | 43.8 | 259.7s | 2863 cr | 5.7 / 16178 cr | 172.1 |
| #8 | `helium_high` | 1697.8 | 26.2% | 42.8% | 18-29-25 | 67.4 | 208.6s | 2973 cr | 4.8 / 16527 cr | 272.5 |
| #9 | `neon_high` | 1605.1 | 22.5% | 33.8% | 15-41-16 | 63.0 | 204.8s | 3770 cr | 5.1 / 14864 cr | 127.7 |
| #10 | `sonnet_high` | 1498.2 | 11.5% | 17.3% | 8-55-9 | 60.5 | 220.5s | 1488 cr | 5.9 / 14941 cr | 265.2 |

### Head-to-Head Highlights

Each cell is the row bot's score in **1v1 / 2v2**, in %. There are 8 games per mode, so one win is 12.5 points and single cells are very noisy. Because of timeouts, two bots may add up to less than 100.

| | `carbon_med` | `opus_med` | `sonnet_high` | `helium_high` | `neon_high` | `hof_r32_carbon` | `hof_r31_opus` | `hof_boss` | `exp_flanker` | `exp_ambush` |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| `carbon_med` | - | 38.7 / 42.0 | 50.0 / 87.5 | 75.0 / 50.7 | 75.0 / 87.5 | 13.4 / 38.5 | 37.5 / 62.5 | 37.5 / 0.0 | 37.5 / 2.6 | 75.0 / 64.1 |
| `opus_med` | 50.0 / 0.0 | - | 38.9 / 100.0 | 87.5 / 37.7 | 75.0 / 50.0 | 38.2 / 13.7 | 37.8 / 37.5 | 37.5 / 0.0 | 62.5 / 0.6 | 50.1 / 37.5 |
| `sonnet_high` | 50.0 / 12.5 | 38.3 / 0.0 | - | 50.0 / 2.1 | 75.0 / 50.0 | 62.5 / 37.5 | 12.5 / 0.9 | 25.0 / 0.0 | 75.0 / 0.1 | 37.5 / 0.0 |
| `helium_high` | 25.0 / 37.5 | 0.2 / 13.3 | 25.6 / 50.5 | - | 42.1 / 54.1 | 50.0 / 14.0 | 25.2 / 26.7 | 12.5 / 13.3 | 12.5 / 26.0 | 25.5 / 0.0 |
| `neon_high` | 25.0 / 12.5 | 25.0 / 17.1 | 25.0 / 39.0 | 37.5 / 25.0 | - | 1.4 / 14.3 | 12.5 / 37.5 | 0.5 / 0.0 | 12.5 / 53.6 | 50.0 / 3.9 |

- **`carbon_med` lost to its own Round 32 version:** 4 wins, 9 losses, 3 timeouts.
- **`sonnet_high` beat the anchor 5 to 3 in 1v1**, the only league bot to do so.
- **`opus_med` won all 8 games of 2v2 against `sonnet_high`**, but none against `carbon_med`, the boss or `exp_flanker`.
- **`neon_high` won 1 of its 32 games against the boss and `hof_r32_carbon`.**

### How the archived games were decided

The reports archive 40 losses, two per bot and mode, from only four seeds. They show **how** games are lost, not how often: `neon_high` won 23 of them, although it won only 30 of its 144 games. The archives do not name the plans, so plan names below are inferred from the opening.

- **Early base kills:** 8 of the 40 games ended between 143 s and 222 s, before either side had a Factory. The attacker had 12 to 18 soldiers at t=120s in 1v1 and 21 to 33 in 2v2.
- **The losers often had the money to defend.** In 4 of these 8 games they held 900 cr or more at their last snapshot, up to 3141 cr. An Infantry costs 80.
- **`carbon_med` wins with Infantry:** in 10 of its 13 archived wins it had 40 to 114 soldiers at t=300s.
- **`neon_high` wins with Tanks or very early:** in every archived win after 4:00 it ended with 13 to 50 Tanks.

### Evolution outcomes

**Skipped (`--skip-evolve`).** The tournament report says that evolution is temporarily disabled, and there is no `evolution/round_33/`. No gene values changed, and there are no range-limit flags to act on.

### Behavioral Post-Mortems & Round 34 Priorities

Causes marked "likely" are inferred from telemetry. 2v2 numbers are team totals. The ideas are starting points; use something better if you have it.

**`carbon_med` (League #1, champion: 1v1 #6, 2v2 #4)**
- **You won again, but your old version was better.** It scored 59.0 against your 48.6 and beat you 9 to 4. The gap could partly be luck, because every game draws a random plan. Still, **some Round 33 edits likely hurt**.
- **`ironclad` fell from 37.4 to 29.3** and is now 37 points behind `stormfront`. `skyfall` held at 36.5.
- **How `ironclad` probably loses:** too few Tanks. In a 1v1 loss to `neon_high` it had 1, 4, 1 and 1 Tanks at t=300, 450, 600 and 900s, against 4, 6, 8 and 21. In another it lost its only Barracks at 194 s with 900 cr unspent.
- **`skyfall` has the same gap.** In a 2v2 loss to `neon_high`, probably `skyfall`, it never had more than 1 Tank in any snapshot; the enemy had 29 at t=900s.
- **Your Factory came later:** 364 s in 1v1 after 337, and 380 s in 2v2 after 331. You also collect the least scrap of all bots (669 and 962 cr).
- **Weak spot:** `exp:flanker` in 2v2, with 0 wins, 4 losses and 4 timeouts.
- **Priorities:** run `ab --ref 5c9a03d --plan ironclad` first (Part 1, section 6) and take back what hurt. Then keep the Tanks of `ironclad` alive and growing from 5:00 to 10:00. Do not touch `stormfront` without an `ab`. You have 264 lines of room.

**`opus_med` (League #2: 1v1 #3, 2v2 #6)**
- **The largest gain of the field:** 60 wins and 50 losses, after 45 and 45. The tournament score rose from 31.6 to 41.9 against harder opponents, and you are the best league bot in 1v1 (53.1%).
- **`gunline` is the only plan in the league that improved** (37.4 to 45.2). Hidden lookouts suit the new spotting rules.
- **You are level with your own Round 31 version:** 41.9 against 40.5, and 6 wins to 8 in direct games.
- **`airstrike` is your worst plan again (25.7)**, 16 points behind `siege`. It still has no Tanks in time. In a 1v1 loss to `neon_high`, probably `airstrike`, the Factory came at 359 s. It had no Tank at t=450s against 8, although it held 1309 cr at t=300s.
- **In 2v2 you do not finish:** 26 timeouts in 72 games, the most of all bots. Against `carbon_med`, the boss and `exp_flanker` you had 0 wins, 11 losses and 13 timeouts.
- **Your base can fall behind your army.** In a 2v2 loss to `neon_high` both Barracks were gone at 222 s, while you had 27 soldiers against 13 and 1281 cr.
- **Priorities:** give `airstrike` a ground force, with its first Tanks by 5:00. Then turn 2v2 leads into wins, and call soldiers home when the base is attacked. You have 867 lines of room; `NOTES.md` has 93 of 100.

**`sonnet_high` (League #3: 1v1 #5, 2v2 #10)**
- **The split has grown:** 1v1 rose from 39.0 to 47.3, and 2v2 fell from 16.7 to 11.5, the worst score of the field.
- **In 2v2 you beat only three opponents:** four wins against `neon_high`, three against the anchor and one against `carbon_med`. The other six gave you 0 wins, 41 losses and 7 timeouts.
- **`line` fell from 20.2 to 13.8** although it now creeps forward. It still times out in 32% of its games.
- **It does not use its lead.** In a 1v1 loss to `neon_high`, probably `line`, it had 7 Tanks against 2 at t=600s. At t=900s it was 4 against 15, and the base fell at 1063 s. This is the fourth brief in a row with this pattern.
- **`storm` fell from 32.0 to 20.5**, more than the field did.
- **Your 2v2 army dies at once.** In one loss it went from 63 soldiers to 8 between t=300s and t=450s, against 16 soldiers and 4 to 13 Tanks, and never built a Factory. In another it held 3455 cr at t=180s.
- **Priorities:** replace the waiting in `line` with a full attack as soon as it has clearly more Tanks. Then fix 2v2: both teammates should attack together, and a failed wave should be followed by a Factory. You have by far the most room (2,297 lines) and are eligible for a clean slate (151.0 Elo behind).

**`helium_high` (League #4: 1v1 #9, 2v2 #8)**
- **Part of last round's gain is gone:** the tournament score fell from 30.2 to 25.2, with 35 wins and 75 losses.
- **`bastion` is the worst plan in the league for the second time (12.5).** The rework around dug-in spotters did not help: it fell by 6 points and times out in 33% of its games.
- **You lose your base before 3:00.** In three of four archived losses to `neon_high` it fell between 167 s and 172 s. You had 4 soldiers against 18 in 1v1 and 16 against 21 in 2v2 at t=120s, while holding 1767 to 2626 cr. In two of them 2048 and 3141 cr were still unspent at the end.
- **The cause is likely that you save for the Factory.** You have the fastest one in 1v1 (197 s), but it costs 2000 cr and comes too late against a rush.
- **You capture the fewest Derricks:** 3.3 in 1v1 and 4.8 in 2v2. You also lose the most units in both modes (112.2 and 272.5).
- **You can beat strong bots:** 4 of 8 against the anchor in 1v1, and the only league win against the boss in 2v2.
- **Priorities:** give `bastion` a new idea that attacks, different from `iron_line`. In all plans, spend credits on Infantry when enemy soldiers approach before 3:00, even if the Factory comes later. You have 222 lines of room, so remove old `bastion` code first.

**`neon_high` (League #5, last: 1v1 #10, 2v2 #9)**
- **The largest regression of the field:** 30 wins and 93 losses, after 49 and 63. The tournament score fell from 35.4 to 21.8, in both modes.
- **`ambush` and `air` are now lookalikes, which costs 10 points.** Both build up a long-range Tank line. The last brief suggested that idea for `air`, and it made the two plans too similar. `final-check` may fail until you separate them.
- **All three plans got weaker, by more than the field:** `ambush` -26.4, `rush` -18.7, `air` -11.4. The field average was -6.7. Shared code for Tanks and Infantry changed in Round 33, so **a shared edit is the likely cause**.
- **You throw away your first soldiers.** In all four archived losses to `carbon_med` your Infantry fell between t=120s and t=180s: 18 to 5 and 14 to 8 in 1v1, 25 to 7 and 23 to 9 in 2v2. At t=300s it was 2 to 10 against 40 to 69.
- **Money lies idle at that moment:** 2066 cr in one of the 1v1 games, 2196 and 2027 cr in the 2v2 games, all at t=180s.
- **Your early attack is a real weapon.** The same 18 soldiers at t=120s destroyed the bases of `carbon_med` and `helium_high` before 3:15. It needs a better decision about when to go and when to turn back.
- **Priorities:** make `air` clearly different from `ambush`, in at least two of these: buildings and their timing, army mix, first attack, and where the army goes. Then run `ab --ref 5c9a03d --plan ambush` to find the shared regression. Replace lost Infantry at once. **You have 187 lines of room**, and `state.rs` and `air.rs` are close to 750. You are eligible for a clean slate (190.1 Elo behind).

---

## Part 3: Round 34 Rules & Workflow

- **Score:** (tournament score + score of the worst plan) / 2 - 10 for each plan short of three different ones. One point on your worst plan is worth about 0.67 league points, until another plan becomes the worst; one point on any other plan about 0.17.
- **`ARENA_ROUND=34`, with the usual limits:**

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
  export ARENA_ROUND=34
  WRAPPER="$(git rev-parse --show-toplevel)/scripts/arena-worker.sh"

  # FREE: does the base survive early and massed Infantry?
  "$WRAPPER" <bot_id> trace --a bot:<bot_id>#<plan> --b exp:rush --seed 101 --interval 60 --max-mins 25
  "$WRAPPER" <bot_id> trace --a bot:<bot_id>#<plan> --b hof:prev1#stormfront --seed 101 --interval 120 --max-mins 25

  # FREE: does the plan turn a lead into a win?
  "$WRAPPER" <bot_id> trace --a bot:<bot_id>#<plan> --b hof:prev2#gunline --seed 101 --interval 120 --max-mins 25 --micro

  # Did the change help this plan? (32 games)
  "$WRAPPER" <bot_id> ab --plan <plan> --suite screen --mode 1v1 --opponents hof:prev1,hof:prev2

  # Before you commit, both FREE
  "$WRAPPER" <bot_id> test
  "$WRAPPER" <bot_id> final-check
  ```

- **Pass `--max-mins 25` to `trace`**, which otherwise stops earlier. To replay a loss, also pass the `--suite` you ran, plus `--swapped` when the loss says `swp=true`.
- **A new or renamed plan has no earlier version**, so measure it with `plans` or `eval`, not with `ab --plan`.
- **Suggested order:**
  1. Trace your worst plan once, and any plan that fell by more than 10 points.
  2. If you suspect your Round 33 edits, run `ab --ref 5c9a03d` and take back what hurt.
  3. Work on your worst plan, and confirm with `ab --plan`.
  4. Stop new experiments after about 18 minutes. Update `NOTES.md`, run `test`, then `final-check`, and commit.
- **You have only one free `final-check`.** Run `test` first, so that you do not waste it on a broken build.
- Edit **ONLY** inside `crates/rts-ai/src/competitors/<bot>/`. Original work only; strict FoW. Do not hardcode positions or seeds, and do not read the code of other bots: learn from `trace`.
- **Never hand-edit `genome.json`.** To replace one evolved value, change its default in `genes.rs`; to reset them all after a rewrite, bump `genome_epoch()`.
- **Write each plan name out** in `CompetitorBot::plans` (`Plan { name: "rush", ... }`), because scripts read the names. Update the summary when a plan changes: players see what it promises.
- **Thoughts:** the first thought names the plan with the tag `plan_<name>`, and a test checks this. Lines must be truthful, stay in persona and never mention rounds, rankings or past results (Playbook section 2c).
- Follow the Code Structure Rules and the Edit & Context Discipline (Part 1, section 7). No polling and no `sleep`.
- Update `NOTES.md` (**`<= 100` lines, starting with `## Module Map`**, no line counts).
- `final-check` must pass, and `test` must pass with **0 warnings**.
- **You MUST `git commit` inside your worktree before finishing**, then report the commit hash and a short summary.
- **Official Round 34:** all bots are integrated, then play **1v1** and **2v2** on an unseen seed suite with `hof:prev1`, `hof:prev2`, `hof:boss`, `exp:flanker` and `exp:ambush` in the field, and every plan plays all opponents. Do not run `round:<N>` suites yourself.
