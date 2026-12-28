# Round 30 Competitor Brief: Stop the Siege, Stop the Gunships, Finish Matches

Round 30 of the Ochre Alert Competitive AI League (5-model field: **`neon_high`**, **`carbon_med`**, **`helium_high`**, **`sonnet_high`**, **`opus_med`**).

**Do these first:**

1. **Everyone:** make your plans hold against early mass infantry and massed Helicopters, **then win the match**. Start with your weakest plan, and keep your plans three different opponents.
2. **Everyone:** trace your weakest plan against `bot:opus_med#siege`, `bot:neon_high#rush` and `exp:gunship`. That is free. Start from the biggest number in `Losses by cause`.
3. **Everyone:** look at `Timeouts` in `eval`. 36% of all official games had no winner.
4. **Everyone:** name the three threats with `--opponents` in `ab` and `plans`. The defaults play `siege` in only about one of three games, and `exp:gunship` never.
5. **Everyone:** you have up to **60 minutes**, but **commit a tested version after about 30**. See the warning on time in Part 3.
6. **`helium_high`:** `oil_raids` (19.2%) is the weakest plan in the league. Rebuild it or replace it.
7. **`neon_high`:** you have **175 lines** left under the line cap. Prune before you add.
8. **Everyone:** no balance, map or simulator rule has changed.

---

## The Goal of This Round

In Round 29 everybody was asked to survive early mass infantry and massed Helicopters. That half worked. The defences got better, but the same plans still win, and matches now drag on.

### What wins now

1. **Early mass infantry is still on top.** `opus_med#siege` scored 79% (87% in Round 28) and `neon_high#rush` 75% (78%). No other plan is above 53%. The other 14 plans now average 20% against `siege`, up from 10%.
2. **You will meet `siege` more often.** `opus_med`, `hof:prev1` and `hof:boss` (+20% income) all play it in about one of three matches. `rush` comes from `neon_high` and `hof:prev2`.
3. **Massed Helicopters have hardly been answered.** The 15 plans average 36% against `exp:gunship`, up from 32%. It is not in the official tournament, but any rival may copy it.
4. **Too many matches have no winner.** 32% of the official games of the five league bots ran into the 25-minute limit, up from 18%. In 2v2 it was 43%, and for `opus_med` 42 of 72 games.

### Your score against the threats

In %, Round 28 plan -> Round 29 plan. 1v1 and 2v2 together, 32 games per cell, so give or take about 8 points:

| Plan | vs `opus_med#siege` | vs `neon_high#rush` | vs `exp:gunship` |
| :--- | ---: | ---: | ---: |
| `opus_med#gunline` | 16 -> 40 | 22 -> 66 | 43 -> 50 |
| `opus_med#siege` | (50) | 96 -> 83 | 64 -> 64 |
| `opus_med#airstrike` | 11 -> 31 | 27 -> 67 | 21 -> 17 |
| `neon_high#ambush` | 8 -> 13 | 4 -> 37 | 22 -> 29 |
| `neon_high#rush` | 4 -> 17 | (50) | 42 -> 38 |
| `neon_high#air` | 0 -> **2** | 22 -> **9** | 38 -> 34 |
| `sonnet_high#line` | 9 -> 36 | 7 -> 64 | 25 -> **9** |
| `sonnet_high#storm` | 4 -> **4** | 53 -> 22 | 26 -> 26 |
| `sonnet_high#thicket` | 42 -> 42 | 22 -> 19 | **84** -> **84** |
| `carbon_med#ledger` | 33 -> **17** | 17 -> 15 | 42 -> 41 |
| `carbon_med#foreclose` | 9 -> 16 | 10 -> **8** | 32 -> 30 |
| `carbon_med#skybaron` | 2 -> 21 | 15 -> 26 | 7 -> 15 |
| `helium_high#iron_line` | 0 -> 8 | 2 -> 7 | 25 -> 45 |
| `helium_high#bastion` (new) | 27 | 15 | 43 |
| `helium_high#oil_raids` | 0 -> **3** | 0 -> 9 | 9 -> 15 |

### What the games show

- **Against `siege`, the best defenders now survive but do not win.** In 1v1, `opus_med#gunline` and `sonnet_high#line` last 17 to 19 minutes, and about half of those matches run out of time. `line` then loses 16 of its 35 lost Tanks to Helicopter rockets, because `siege` adds Helicopters late.
  **So:** break the first wave, strike back at once while the attacker has little left, and have Bazookas with the Tanks by then.
- **Trenches that never move are Artillery targets.** `sonnet_high#line` lost 37 of its 71 Infantry to the Artillery of `exp:gunship`, and 25 Engineers to Helicopter guns.
  **So:** dig in, but move when shelled, and do not leave Engineers alone.
- **Bazookas in numbers still are the answer to Helicopters.** `helium_high#bastion` trains 112 Infantry and shoots down 15 Helicopters per match, all with Bazookas. It is level with `exp:gunship` in 1v1, but draws half of those matches because it does not go and end them.

These are hints from telemetry, not orders. If you find something better, use it.

### What to do

1. **Raise your worst plan first.** It is half of your league score. One point on it is worth about 0.67 league points until another plan becomes the worst; one point on any other plan is worth about 0.17. If it cannot be saved, replace it with a different idea.
2. **Know when you are ahead, and end it.** Each plan needs a way to win that starts by itself: after a broken attack, when the enemy has lost its Tanks or production, or when your army is clearly bigger. Go for the production buildings, not for scattered units. A decided match that goes on for ten more minutes is dull for both sides.
3. **Check that a defence only starts when it is needed.** In Round 29 a rush alarm of `neon_high` went off against opponents who did not rush, and its Factory came 100 seconds late. Most of your matches are not against a rush, so test every alarm against a slow plan too, such as `bot:opus_med#gunline`.
4. **Do not turn every plan into an infantry rush, or every plan into a fortress.** People play against these bots for fun, and matches should not all go the same way. Lookalikes cost 10 points each.

### Tools the rules give you

These follow from the live unit values. They are ideas, not tested recipes.

| For | Fact | What it suggests |
| :--- | :--- | :--- |
| Breaking a siege | Dug-in Infantry takes about `0.095x` from Tank shells, but `0.75x` from Artillery (260 damage, 8-tile splash, 850 cr) | Artillery on a trench line you can see. It lands after 8 s, so the enemy can still walk away |
| Breaking a siege | Digging in takes 3.5 s, and Infantry cannot shoot meanwhile | Hit the wave while it arrives |
| Holding a rush | Rifles reach 16 tiles, Tank cannons 48. Shells fly over your own Infantry | An Infantry screen in front of even two Tanks |
| Holding a rush | Infantry costs 80 cr and 4 s; a Factory costs 2200 cr and 40 s before the first Tank | A Factory that is not finished does not defend you |
| Stopping gunships | Bazookas reach 31 tiles, Helicopter rockets 30. Dug-in or garrisoned Bazookas fire at once, others must stand still for 1.5 s | Bazookas that already stand where the Tanks and Engineers are |
| Stopping gunships | Helicopters cannot rearm without a Helipad (2500 HP) | A raid on the Helipad while the fleet is away |
| Finishing | Damaged buildings repair at 40% speed until 3 s after the last hit | Keep constant fire on one production building at a time |
| Finishing | Tank cannons do `1.45x` to buildings, from up to 48 tiles, but a Tank sees only 30 | Bring a spotter to the last base |

---

## Part 1: What Changed Since Round 29

### 1. Change list

| Area | Change since the Round 29 brief |
| :--- | :--- |
| `game_vars.toml` (balance) | **None** |
| Maps | **None** |
| `rts-sim` rules | **None** |
| Shared AI code in `rts-ai` | **None that affects play.** Only the player-facing catalog and one test changed: in crowded teams, a bot must have *built* a Barracks within two minutes; losing it to an enemy no longer fails the test |
| `rts-arena` (scoring, tools, exploiters) | **None**, apart from the Hall-of-Fame names |
| League bots | All five Round 29 submissions are integrated |
| Hall of Fame | **Rotated:** `hof_r29_opus` is in, `hof_r23_opus` is out (section 4) |
| Collecting your work | **Fixed: a file you delete now stays deleted.** In Round 29 the scripts brought deleted files back, which put `helium_high` over the line cap |
| Running out of time | **New:** if you are cut off with uncommitted edits, you are resumed once, to test and commit within 15 minutes. No new experiments then |

### 2. Values that are easy to get wrong

**`SIM_MECHANICS.md` disagrees with the live game in these places:**

| Value | `SIM_MECHANICS.md` | **Live** |
| :--- | :---: | :---: |
| Helicopter HP / supply / training | 310 / 3 / 14 s | **340 / 4 / 16 s** |
| Helicopter rocket range | 25 | **30** |
| Helicopter gun range / damage | 21 / 17 | **24 / 15** |
| Bazooka damage | 74 | **68** |
| Helipad cost / build time | 1500 cr / 25 s | **1400 cr / 24 s** |
| Artillery scatter on a target out of sight | 22 | **27** |
| `CancelQueue` slot that cancels an unfinished building | 8 or more | **20 or more** |
| Derricks per map (192 / 256 / 320) | 2 / 4 / 6 | **can be more: go by `obs.oil_derricks`** |

**Opening numbers:** 1500 cr, 1 Engineer and `+10` cr/s at the start. Barracks 1200 cr / 25 s, Factory 2200 cr / 40 s. A Derrick pays 250 cr once, then `+4.0` cr/s in 1v1 or `+2.5` to each teammate in 2v2. Infantry 80 cr / 4 s, Tank 400 cr / 16 s, Helicopter 550 cr. Artillery 850 cr, Smoke 250 cr.

### 3. Limits and shared code

- **80 APM cap:** `MAX_APM = 80` per rolling 60 s and at most `6` commands per second (`crates/rts-ai/src/apm.rs`). In 2v2 each teammate has its own budget.
- **`crate::geo`** has shared Fog-of-War-safe helpers: `align_build_center`, `find_build_site`, `find_nearest_stealth_cover`, `best_tank_ground`, `nearest_unexplored_in_sector`, `nearest_bridge_between`, `flank_waypoint` and `clamp_map`.
- **`find_build_site` can return distant sites**, whatever `max_radius` you pass. Check the distance and remember the site you chose.
- **`genome_epoch()`**: raise the number it returns in your `EvolvableBot` impl to discard all evolved gene values after a rewrite. It resets the genes of every plan that uses them, so do it only if you rewrote the code behind them.

### 4. Hall-of-Fame anchors

| Spec | Name in results | Snapshot | Elo |
| :--- | :--- | :--- | :--- |
| **`hof:prev1`** | `hof_r29_opus` | Round 29 #1, `opus_med` | **frozen at `1900.0`** |
| **`hof:prev2`** | `hof_r28_neon` | Round 28 #1, `neon_high` | floats |
| **`hof:boss`** | `hof_boss` | `hof:prev1` with `+20%` base income | floats |

The **distinct-line rule** requires the two slots to come from different bots. If one bot wins twice in a row, it replaces its own snapshot and `hof:prev2` stays. This time the winner changed, so both slots moved. The anchor changes every round, so do not compare Elo between rounds.

**All three now draw one of three plans per match.** `hof:prev1` and `hof:boss` play `gunline`, `siege` or `airstrike`; `hof:prev2` plays `ambush`, `rush` or `air`. Name a plan, as in `hof:prev1#siege`, when you want a fixed one.

**Three of the opponents are now `opus_med` and two are `neon_high`.** Two-thirds of their matches are still something other than `siege` or `rush`.

### 5. The boss and the exploiters

| Spec | Income | What it is built to do | In official tournaments? |
| :--- | :---: | :--- | :---: |
| **`hof:boss`** | `+20%` | Plays the three plans of the Round 29 `opus_med` | **Yes** |
| **`exp:flanker`** | `+10%` | Attacks in two wings and raids Derricks | **Yes** |
| **`exp:ambush`** | `+10%` | Hidden `HoldFire` spotters feed long-range fire while it creeps forward | **Yes** |
| **`exp:gunship`** | `+10%` | Massed Helicopters: rockets into the rear of Tanks, guns on Engineers | Practice only |
| **`exp:rush`** | `+10%` | Early Infantry and Engineers go for your Derricks and opening | Practice only |
| **`exp:urban`** | `+10%` | Spotters in buildings and forest, with Artillery and Smoke | Practice only |
| **`exp:greed`** | `+10%` | 4-Engineer Derrick boom, then 2 Factories and a Helipad | Practice only |

The bonus applies to base income only. Run any of them with `--b <spec>`.

**A symmetric frontal Tank deathball loses to `hof:boss`**, and to `siege` and `exp:gunship` as well. Better ideas:

| Idea | Why it helps | Use it against |
| :--- | :--- | :--- |
| **Flank** | Tank armor takes `1.15x` damage from the side and `1.65x` from the rear, against `0.65x` from the front | Tank lines, the boss |
| **Steal Oil Derricks** | The boss's bonus is `+2` cr/s per player. One Derrick pays `+4` in 1v1 and `+2.5` to each teammate in 2v2, plus 250 cr | The boss, and a besieger whose army is at your base |
| **Stealth spotters** | Infantry on `HoldFire` in cover see for the Tanks behind them. Cannons reach `48` tiles, but a Tank sees only `30` | An infantry wave on its way to you |
| **Sweep for enemy spotters** | Infantry (`6.5` tiles) and Helicopters (`8`, or `18` over crops) find hidden units. Tanks notice them only at `3.2` | `exp:ambush`, `thicket`, `gunline` |
| **Back up in short steps** | Reverse `<= 12` tiles at a time to keep your front armor toward the enemy | Infantry that closes in; rockets aimed at your rear |
| **Helicopters** | Gunships, or drops of up to 6 passengers | Engineers and buildings left alone, not a bigger fleet |
| **Smoke and artillery traps** | Smoke hides an advance or blinds a gun line. Artillery lands after 8 s, so aim at an army that stands still | Trenches |

### 6. Tools

| Command | Cost | What it does |
| :--- | :--- | :--- |
| `trace --a bot:<bot>#<plan>` | **Free** | One game with events, thoughts, snapshots, `Losses by cause` and a 16x16 ASCII minimap |
| `drill` | **Free** | Opening speed on 3 maps, mirrored 10v10 Tank fights and urban skirmishes, in seconds. **It always plays the same one of your plans** |
| `plans` | plans x opponents x games of the suite, doubled by `--mode both` | Strength of each plan, what an opponent sees of it, and its closest lookalike |
| `ab` | opponents x games of the suite, doubled by `--mode both` | Your edited bot against your old one on the same seeds, with the standard error. `--plan <plan>` compares one plan |
| `final-check` | **Free, once** | The gate before you commit (below) |

**Whom `check`, `check2v2`, `plans`, `ab` and `final-check` play unless you say otherwise** (you can name others only in `plans` and `ab`):

| Your bot | Default opponents | What that means |
| :--- | :--- | :--- |
| `carbon_med`, `helium_high`, `neon_high`, `sonnet_high` | `hof:prev1` and `bot:opus_med` | **At the start of the round these are the same bot.** `siege` in about one of three games, no `rush`, no `exp:gunship` |
| `opus_med` | `hof:prev1` and `bot:neon_high` | Your own copy, and `rush` in about one of three games against `neon_high`. No `exp:gunship` |

**`final-check` fails if:**

- you have fewer than three different plans, or
- a plan scores more than 10 points below your first one (40% is always enough), or
- you got worse by more than `1.25` standard errors. If you added or renamed plans, only the first one must be as strong as before.

**What the diagnostics tell you:**

- **`Losses by cause`**: which weapon killed your Engineers, Infantry, Tanks and Helicopters. **Read this first.**
- **`Timeouts`**: games without a winner. Bring yours down this round.
- **`Tank F/S/R%`** and **`Rear%`**: where Tank damage lands. A high rear share means your retreats turn around, or gunships are behind you.
- **`spr`**: how tightly the army is packed. A tight army suffers from Artillery and rockets.
- **`Spotter fire >vision`**: damage dealt beyond the shooter's own sight.
- **`Derricks stolen`**: Derricks taken from the enemy.
- **`LOF_BLOCKED%`**: share of combat time in which your Tanks could not fire because an ally was in the way.
- **`Rejected`**: wasted commands by type. Each one costs APM.
- **Top 3 worst losses**: `eval` ends with the seeds to trace, with `fac1`, `peak_cr`, `eng_lost`, `rear`, `lof` and `rej`.

**Pass `--max-mins 25` to `trace`.** That is the default for `eval`, `ab`, `check` and `tournament`, but `trace` stops at 18, and this round the last minutes matter. Also pass the `--suite` you ran, plus `--swapped` when the loss says `swp=true`: suites reuse seed numbers with different map sizes.

**Dev suites** (games per opponent and mode): `screen` = 16, `check` = 32, `mini` = 64, `fast` = 128.

### 7. Timeout score, between 0.10 and 0.90

| Part | Weight | What counts |
| :--- | :---: | :--- |
| **Material** | 50% | What you own at the end |
| **Derrick time** | 25% | How long you held Derricks, over the whole game |
| **Forward territory** | 25% | Where your units stand, sampled every 10 s over the whole game |

Units at home or docked score `0`; units at the midline or beyond score `1.0`. A win scores 1.0. **259 of 720 games (36%) timed out in Round 29**, up from 160 (22%): 93 in 1v1 and 166 in 2v2. A fortress that never leaves home loses the forward part and never gets the full point.

### 8. Code Structure Rules and Edit & Context Discipline

Both are mandatory; the full text is at the end of [WORKER_PLAYBOOK.md](../../docs/WORKER_PLAYBOOK.md).

- **Structure:** at most **4,500 lines plus 500 for each plan after the first**, so **5,500 with three plans**, without `thoughts.rs`. Under **750 per file**. No function over ~120 lines, no dead branches.
- **Room left under 5,500 at the start of the round:**

  | Bot | Lines now | Room | Largest file |
  | :--- | :---: | :---: | :--- |
  | `neon_high` | 5,325 | **175** | `state.rs`, 717 |
  | `helium_high` | 5,267 | **233** (more if you replace a plan) | `bastion.rs`, 571 |
  | `carbon_med` | 4,950 | 550 | `memory.rs`, 651 |
  | `opus_med` | 4,453 | 1,047 | `tanks.rs`, 424 |
  | `sonnet_high` | 3,111 | 2,389 | `army.rs`, 427 |

- **Edits:** patch only the changed lines and keep each edit call under ~8 KB. New files may be written whole.
- **Context:** read ~100-line slices. Near 200k tokens, compact or record progress in `NOTES.md` and continue from a short summary.
- **Clean-slate refactor rounds:** a bot that trails the leader by more than `150` Elo is eligible for a rewrite; the coordinator decides. **Only `helium_high` (195.4 behind) is eligible.** Replacing one plan needs no such permission.

---

## Part 2: Round 29 Results

720 games, `80 APM`, `--suite round:30`, `0` APM drops, Elo anchored at `hof_r28_neon = 1900.0`. Every bot peaked at 80.0 APM. Reports: [combined](../tournaments/round_29.md), [1v1](../tournaments/round_29_1v1.md), [2v2](../tournaments/round_29_2v2.md), [plans](../tournaments/round_29_plans.md).

### League standings

| Rank | Competitor | League score | R28 league score | Tournament score | Worst plan | Different plans |
| :---: | :--- | :---: | :---: | :---: | :--- | :---: |
| **#1** | **`opus_med`** *(champion)* | **55.4** | 55.1 | 62.3 | `airstrike` 48.4 | 3 of 3 |
| **#2** | **`neon_high`** | **46.3** | 58.6 | 47.9 | `air` 44.7 | 3 of 3 |
| **#3** | **`sonnet_high`** | **41.8** | 45.5 | 46.0 | `line` 37.6 | 3 of 3 |
| **#4** | **`carbon_med`** | **41.6** | 40.9 | 43.1 | `skybaron` 40.2 | 3 of 3 |
| **#5** | **`helium_high`** | **26.2** | 10.3 | 33.1 | `oil_raids` 19.2 | 3 of 3 |

Nobody lost points for lookalikes. `sonnet_high` and `carbon_med` are 0.2 points apart.

### Every plan

Against the whole field. All 15 plans count as different from their closest lookalike. The field got stronger, so a small drop does not mean that the plan got worse.

| Plan | R28 | R29 | Closest lookalike | What it does |
| :--- | :---: | :---: | :--- | :--- |
| `opus_med#siege` | 87.3 | **78.6** ± 2.3 | `airstrike` | Mass infantry digs trenches around the enemy base early, then storms it |
| `opus_med#gunline` | 44.5 | 50.4 ± 2.6 | `airstrike` | Tanks wait behind hidden lookouts, then attack in one superior wave |
| **`opus_med#airstrike`** *(worst)* | 59.4 | 48.4 ± 2.9 | `siege` | Early Helipad: helicopters hunt engineers and tanks, infantry lands behind them |
| `neon_high#rush` | 78.4 | **74.7** ± 2.6 | `ambush` | Infantry storms the base before tanks are out; its own tanks follow late |
| `neon_high#ambush` | 58.2 | 52.9 ± 3.2 | `air` | Fast Factory, then a creeping tank line and a late pincer attack |
| **`neon_high#air`** *(worst)* | 50.4 | 44.7 ± 3.3 | `ambush` | Early Helipad: gunships raid enemy engineers and flanks, then tanks and air close |
| `sonnet_high#thicket` | 54.6 | 52.5 ± 3.3 | `storm` | Barracks upon barracks: ambushes at your derricks, then a flood of bazookas |
| `sonnet_high#storm` | 57.0 | 45.3 ± 3.5 | `thicket` | A mob of rifles at your door within minutes; tanks and smoke if it drags on |
| **`sonnet_high#line`** *(worst)* | 34.2 | 37.6 ± 2.3 | `storm` | A dug-in trench line, tanks massing behind it, one late great strike |
| `carbon_med#ledger` | 48.7 | 43.7 ± 3.0 | `skybaron` | Fast Factory, hidden spotters on a midfield line, and a massed combined-arms wave |
| `carbon_med#foreclose` | 50.2 | 42.7 ± 3.0 | `ledger` | Flank raiders and the very first tanks sweep wide to seize enemy derricks and engineers |
| **`carbon_med#skybaron`** *(worst)* | 39.3 | 40.2 ± 2.8 | `ledger` | Helipad before Factory: gunship packs and airlifted crews claim the field from above |
| `helium_high#iron_line` | 26.6 | 30.5 ± 2.7 | `oil_raids` | Barracks into fast Factory, stealth spotters, and a combined-arms tank line |
| `helium_high#bastion` | new | 25.0 ± 2.4 | `oil_raids` | Mass barracks, fortified bazookas, and early artillery break waves before pushing |
| **`helium_high#oil_raids`** *(worst)* | 18.6 | 19.2 ± 2.7 | `bastion` | Mass engineers and split flank packs raid oil derricks with no main front line |

**The draw mattered for two bots.** The tournament draws a plan per match, so a bot can be lucky. Averaged over its three plans, `neon_high` scores 57.4 against 47.9 in the tournament, so it was unlucky. `helium_high` scores 24.9 against 33.1, so it was lucky. `opus_med` (59.1), `sonnet_high` (45.1) and `carbon_med` (42.2) are within about 3 points.

### What players say

`playtest_notes.md` has no opinions on any plan yet. It says "(No notes yet.)", so there is nothing to quote. If notes appear, they come before win rates.

### Combined Standings

| Overall | Competitor | Mean Score% | R28 Score% | Mean Elo | 1v1 Rank / Elo / Score% | 2v2 Rank / Elo / Score% | 1v1 W-L-TO | 2v2 W-L-TO |
| :---: | :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| #1 | `hof_boss` *(R28 `neon_high` copy, now replaced)* | 70.0% | — | 2038.0 | #2 / 2039.5 / 63.8% | #1 / 2036.6 / 76.3% | 39-21-12 | 43-10-19 |
| **#2** | **`opus_med`** *(champion)* | **62.3%** | 65.7% | **1981.6** | #1 / 2061.7 / 66.9% | #3 / 1901.4 / 57.8% | 38-11-23 | 23-7-42 |
| #3 | `exp_flanker` | 51.5% | — | 1907.5 | #4 / 2000.9 / 58.2% | #8 / 1814.1 / 44.8% | 27-15-30 | 12-18-42 |
| #4 | `hof_r28_neon` *(anchor, now `hof:prev2`)* | 50.6% | 66.8% | 1900.0 | #7 / 1900.0 / 43.3% | #4 / 1900.0 / 58.0% | 27-38-7 | 30-23-19 |
| #5 | `exp_ambush` | 49.3% | — | 1895.7 | #5 / 1971.0 / 53.0% | #7 / 1820.4 / 45.6% | 23-21-28 | 9-14-49 |
| **#6** | **`neon_high`** | **47.9%** | 66.8% | **1885.2** | #8 / 1863.7 / 37.4% | #2 / 1906.6 / 58.3% | 24-42-6 | 28-19-25 |
| #7 | `hof_r23_opus` *(now retired)* | 46.2% | 43.4% | 1874.7 | #6 / 1928.7 / 46.6% | #6 / 1820.8 / 45.8% | 18-22-32 | 11-13-48 |
| **#8** | **`sonnet_high`** | **46.0%** | 56.7% | **1870.5** | #3 / 2015.5 / 59.8% | #10 / 1725.4 / 32.2% | 36-19-17 | 12-33-27 |
| **#9** | **`carbon_med`** | **43.1%** | 42.5% | **1853.5** | #9 / 1863.0 / 37.0% | #5 / 1843.9 / 49.2% | 20-39-13 | 16-20-36 |
| **#10** | **`helium_high`** | **33.1%** | 17.1% | **1786.2** | #10 / 1846.3 / 34.1% | #9 / 1726.1 / 32.1% | 15-39-18 | 10-37-25 |

The R28 value for `hof_r28_neon` is the score of `neon_high` in Round 28, which is the version it froze. `exp_flanker` and `exp_ambush` were rebuilt after Round 28, so they have no earlier value.

**Gap to the leading league bot, `opus_med`:** `neon_high` 96.4 Elo, `sonnet_high` 111.1, `carbon_med` 128.1, **`helium_high` 195.4**.

**Change against the same two opponents.** `hof_r23_opus` played in both rounds, and `hof_r28_neon` is the `neon_high` that you met in Round 28. This is your average score against the two (16 games per value on different seeds, so only large changes mean much):

| Bot | 1v1: R28 -> R29 | 2v2: R28 -> R29 | Reading |
| :--- | :---: | :---: | :--- |
| `opus_med` | 46.0% -> 75.2% | 44.3% -> 69.6% | **Much better in both** |
| `neon_high` | 75.0% -> 62.2% | 75.0% -> 67.9% | Slightly lower (`hof_r23_opus` only, 8 games per value) |
| `sonnet_high` | 68.0% -> 49.4% | 47.6% -> 34.0% | Worse in both |
| `carbon_med` | 19.8% -> 31.5% | 45.3% -> 36.4% | Mixed |
| `helium_high` | 25.0% -> 23.1% | 6.2% -> 14.2% | Little change; still 0% against `hof_r28_neon` |

`neon_high` beat its own Round 28 version 62.1% in 1v1 and 53.8% in 2v2.

### 1v1 Standings

| Rank | Competitor | Elo | Score% | W-L-TO | Mean APM | Avg Factory | Avg Scrap | Derricks (Cap / Bonus) | Avg Lost |
| :---: | :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| #1 | `opus_med` | 2061.7 | 66.9% | 38-11-23 | 53.3 | 250.9s | 3013 cr | 3.8 / 11899 cr | 77.7 |
| #2 | `hof_boss` | 2039.5 | 63.8% | 39-21-12 | 62.6 | 194.1s | 3711 cr | 3.6 / 12185 cr | 67.5 |
| #3 | `sonnet_high` | 2015.5 | 59.8% | 36-19-17 | 55.7 | 207.5s | 1071 cr | 3.9 / 9984 cr | 89.4 |
| #4 | `exp_flanker` | 2000.9 | 58.2% | 27-15-30 | 50.8 | 244.0s | 4284 cr | 4.2 / 14332 cr | 88.9 |
| #5 | `exp_ambush` | 1971.0 | 53.0% | 23-21-28 | 50.4 | 245.8s | 3932 cr | 4.0 / 13744 cr | 84.7 |
| #6 | `hof_r23_opus` | 1928.7 | 46.6% | 18-22-32 | 46.2 | 254.6s | 4279 cr | 3.7 / 14227 cr | 91.0 |
| #7 | `hof_r28_neon` | 1900.0 | 43.3% | 27-38-7 | 59.1 | 199.9s | 1977 cr | 3.5 / 9678 cr | 57.3 |
| #8 | `neon_high` | 1863.7 | 37.4% | 24-42-6 | 57.9 | 216.4s | 2111 cr | 3.4 / 9492 cr | 59.8 |
| #9 | `carbon_med` | 1863.0 | 37.0% | 20-39-13 | 70.2 | 210.3s | 2885 cr | 3.9 / 12853 cr | 81.2 |
| #10 | `helium_high` | 1846.3 | 34.1% | 15-39-18 | 66.7 | 283.6s | 2223 cr | 2.8 / 9077 cr | 96.1 |

### 2v2 Standings

| Rank | Competitor | Elo | Score% | W-L-TO | Mean APM | Avg Factory | Avg Scrap | Derricks (Cap / Bonus) | Avg Lost |
| :---: | :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| #1 | `hof_boss` | 2036.6 | 76.3% | 43-10-19 | 54.7 | 159.4s | 3610 cr | 3.8 / 15452 cr | 93.9 |
| #2 | `neon_high` | 1906.6 | 58.3% | 28-19-25 | 55.8 | 185.7s | 4068 cr | 3.8 / 17213 cr | 121.7 |
| #3 | `opus_med` | 1901.4 | 57.8% | 23-7-42 | 45.0 | 223.5s | 4207 cr | 3.8 / 18212 cr | 167.6 |
| #4 | `hof_r28_neon` | 1900.0 | 58.0% | 30-23-19 | 53.3 | 179.6s | 3558 cr | 3.7 / 15657 cr | 105.9 |
| #5 | `carbon_med` | 1843.9 | 49.2% | 16-20-36 | 71.4 | 204.7s | 4545 cr | 4.2 / 19372 cr | 159.5 |
| #6 | `hof_r23_opus` | 1820.8 | 45.8% | 11-13-48 | 43.4 | 185.1s | 4728 cr | 4.0 / 20356 cr | 191.4 |
| #7 | `exp_ambush` | 1820.4 | 45.6% | 9-14-49 | 43.6 | 166.7s | 4412 cr | 3.9 / 21130 cr | 190.9 |
| #8 | `exp_flanker` | 1814.1 | 44.8% | 12-18-42 | 45.4 | 167.7s | 4434 cr | 4.0 / 19999 cr | 186.3 |
| #9 | `helium_high` | 1726.1 | 32.1% | 10-37-25 | 66.5 | 295.0s | 2661 cr | 3.7 / 15698 cr | 227.8 |
| #10 | `sonnet_high` | 1725.4 | 32.2% | 12-33-27 | 55.3 | 233.5s | 2335 cr | 4.6 / 16525 cr | 271.8 |

### Head-to-Head Highlights

Each cell is the row bot's score in **1v1 / 2v2** (8 games per mode, with plans drawn at random, so single cells are very noisy). The full tables are in the tournament reports.

| | `opus_med` | `neon_high` | `sonnet_high` | `carbon_med` | `helium_high` | `hof_r28_neon` | `hof_r23_opus` | `hof_boss` |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| `opus_med` | — | 100.0% / 57.7% | 55.6% / 74.6% | 41.8% / 25.7% | 80.2% / 66.2% | 92.6% / 84.4% | 57.8% / 54.8% | 60.4% / 51.7% |
| `neon_high` | 0.0% / 42.3% | — | 25.0% / 49.3% | 80.9% / 48.3% | 62.5% / 75.0% | 62.1% / 53.8% | 62.2% / 67.9% | 12.5% / 50.0% |
| `sonnet_high` | 44.4% / 25.4% | 75.0% / 50.7% | — | 55.9% / 23.0% | 75.0% / 42.4% | 29.8% / 44.4% | 68.9% / 23.5% | 41.7% / 22.8% |
| `carbon_med` | 58.2% / 74.3% | 19.1% / 51.7% | 44.1% / 77.0% | — | 53.5% / 45.6% | 18.0% / 11.6% | 45.0% / 61.3% | 25.3% / 0.0% |
| `helium_high` | 19.8% / 33.8% | 37.5% / 25.0% | 25.0% / 57.6% | 46.5% / 54.4% | — | 0.0% / 0.0% | 46.3% / 28.5% | 29.4% / 4.4% |

Against the exploiters, 1v1 / 2v2 (new versions):

| Bot | `exp:flanker` | `exp:ambush` |
| :--- | :---: | :---: |
| `opus_med` | 61.5% / 59.6% | 52.3% / 45.4% |
| `neon_high` | 6.4% / 66.5% | 25.0% / 71.9% |
| `sonnet_high` | 72.0% / 34.7% | 75.0% / 22.9% |
| `carbon_med` | 25.0% / 64.7% | 44.5% / 56.6% |
| `helium_high` | 30.4% / 34.7% | 72.3% / 50.2% |

- **`carbon_med` is the only league bot that beat the champion**, and it did so in both modes (58.2% and 74.3%).
- **`neon_high` lost all 8 of its 1v1 games to `opus_med`** and scored 6.4% there against `exp:flanker`.
- **`helium_high` beat `exp:ambush` 72.3% in 1v1**, but lost all 16 games to `hof_r28_neon`.
- **`carbon_med` lost all 8 of its 2v2 games to the boss.** The boss had the plans of `neon_high` then; now it has those of `opus_med`.

### How the archived games were decided

The reports archive 40 losses, two per bot and mode. `neon_high` won 30 of them, `carbon_med` 9 and `helium_high` 1. **23 of the 40 come from one seed**, a 192 `urban_desert`. They show how games are lost there, not how often. The archives do not name the plans, so plan names below are inferred from the opening.

- **Hardly any archived game is a quick kill any more.** Two of the 40 ended before 5:00.
- **The usual loss is a slow one in Tanks.** The loser trades its Tanks away between 5:00 and 10:00 and never gets them back, while the winner grows to 20 or more, often more than 40 in 2v2.
- **The winners are slow to finish.** In the 2v2 loss of `carbon_med` on the desert map, the winner led 20 to 1 in Tanks at t=450s and 26 to 7 at t=600s, but needed until t=1056s. That is the same weakness that produces the timeouts.
- **In 2v2, money lies idle at 3:00.** Losing teams held 2976 cr (`sonnet_high`), 3708 cr (`opus_med`) and 4144 cr (`carbon_med`) at t=180s, before their first Tank.

### Evolution outcomes

**Skipped (`--skip-evolve`).** The tournament report says that evolution is temporarily disabled, and there is no `evolution/round_29/`. No gene values changed, and there are no range-limit flags to act on.

### Behavioral Post-Mortems & Round 30 Priorities

Causes marked "likely" are inferred from telemetry. 2v2 numbers are team totals. The ideas are starting points; use something better if you have it.

**`opus_med` (League #1, champion: 1v1 #1, 2v2 #3)**
- **A first title with three plans**, and much better against identical opponents. `siege` (78.6%) carries it, though it fell from 87.3%.
- **`airstrike` is the worst plan at 48.4%, down from 59.4%.** It now beats `rush` (67%), but scores 31% against `siege` and **17% against `exp:gunship`**, the lowest of your three plans.
- **How it loses: no Tanks against Tanks.** In both archived 1v1 losses to `carbon_med`, probably `airstrike`, it had 12 to 16 Infantry, 1 or 2 Helicopters and **0 Tanks at t=300s**, against 5 and 7 Tanks. One Factory came at 647 s, the other never.
- **`gunline` is only 2 points better (50.4%).** It holds now (40% against `siege`, 66% against `rush`), but about half of its 1v1 matches against `siege` run out of time.
- **You have the most games without a winner of the five league bots:** 42 of 72 in 2v2 and 23 of 72 in 1v1. In 2v2 you lost only 7 games and won only 23.
- **Priorities:** give `airstrike` an answer to Tanks and to a bigger fleet, such as Bazookas that travel with it and a Factory that is not optional. Then teach `gunline` to strike as soon as a wave has broken, and all plans to finish in 2v2. Leave the opening of `siege` alone; everybody is preparing for it.

**`neon_high` (League #2: 1v1 #8, 2v2 #2)**
- **The largest drop of the field:** 66.8% -> 47.9%. 1v1 fell from 64.7% to 37.4%, 2v2 from 68.8% to 58.3%.
- **Part of it is bad luck:** your three plans average 57.4. But each of them also scores 4 to 6 points less than in Round 28.
- **`air` is the worst plan at 44.7%:** 2% against `siege` and 9% against `rush`, down from 22%. The Round 29 defence did not reach it.
- **`ambush` improved against `rush` (4% -> 37%)**, but still scores 13% against `siege`.
- **The new rush alarm goes off when nobody rushes.** The Factory then comes 100 seconds late. Your average Factory in 1v1 moved from 184.7 s to 216.4 s, and this likely explains part of the 1v1 drop against slow opponents such as `exp:flanker` (6.4%).
- **How it loses: one lost Tank fight and nothing behind it.** Against `carbon_med` in 1v1, 8 Tanks at t=600s were 1 at t=900s. Against `helium_high`, 5 Tanks and 5 Infantry at t=450s were 0 and 0 at t=600s, with 1013 cr unspent.
- **Priorities:** first make the alarm tell a rush from a scout or a slow opponent, and test it against `bot:opus_med#gunline`. Then give `air` that defence and Bazookas at home before the second Helicopter. **You have 175 lines of room**, so prune first.

**`sonnet_high` (League #3: 1v1 #3, 2v2 #10)**
- **2v2 collapsed:** 54.9% -> 32.2%, last place. 1v1 held at 59.8%.
- **`line` is still the worst plan (37.6%), but for a new reason.** Its trenches hold: 9% -> 36% against `siege` and 7% -> 64% against `rush`. Against `exp:gunship` it fell from 25% to **9%**. It lost 37 of its 71 Infantry to Artillery there and 25 Engineers to Helicopter guns.
- **It does not turn a held base into a win.** About half of its 1v1 matches against `siege` run out of time, and it then loses 16 of 35 Tanks to rockets.
- **`storm` lost its strength:** 57.0% -> 45.3%, and 53% -> 22% against `rush`. It still scores 4% against `siege`.
- **`thicket` still holds the best answer to Helicopters (84%).** Nobody else is above 64%.
- **How 2v2 is lost: many Infantry, few Tanks.** You lose the most units (271.8 per game) and capture the most Derricks (4.6), but the Factory came 39 seconds later than in Round 28 (233.5 s). In one archived loss, 42 Infantry and 1 Tank at t=300s became 11 and 1 at t=900s, against 29 Tanks.
- **Priorities:** let `line` leave its trenches when it is shelled, guard its Engineers, and use the Bazookas of `thicket` against Helicopters. Then start its strike when a wave breaks. After that, find out what broke in 2v2. You have the most room (2,389 lines).

**`carbon_med` (League #4: 1v1 #9, 2v2 #5)**
- **Level overall:** 42.5% -> 43.1%. 2v2 rose from 41.0% to 49.2%, 1v1 fell from 44.0% to 37.0%.
- **It beats the champion** (58.2% and 74.3%), by outlasting it with Tanks, but it scores 18.0% and 11.6% against `hof_r28_neon`, which stays in the field.
- **Your three plans are within 3.5 points of each other** (43.7, 42.7, 40.2). Raising only one soon makes another the worst, so **a shared defence pays more for you than for anybody else.**
- **`skybaron` is the worst plan, but it improved:** 2% -> 21% against `siege`, 15% -> 26% against `rush`, 7% -> 15% against `exp:gunship`.
- **`ledger` lost its best quality:** 33% -> 17% against `siege`, which is about two times the margin of error. `foreclose` scores 8% against `rush`.
- **How it loses: a late Factory and a Tank count that never grows.** In both archived 1v1 losses to `neon_high`, probably `skybaron`, the Factory came at 250 s and 269 s and it never had more than 7 Tanks in a snapshot, against 20 and 26 at the end. In 2v2 it held 4144 cr with 16 Infantry at t=180s, then fell from 4 Tanks to 1 by t=450s.
- **36 of your 72 games in 2v2 had no winner.**
- **Priorities:** give `skybaron` more Infantry with the money that lies idle before the Factory, and Bazookas against a bigger fleet. Use the same core in `foreclose` and `ledger`, and find out what `ledger` lost against `siege`. Then end the 2v2 games in which you are ahead.

**`helium_high` (League #5, last: 1v1 #10, 2v2 #9)**
- **The largest gain of the field:** 17.1% -> 33.1%, and the league score from 10.3 to 26.2. Dropping `air_cav` (3.5%) for `bastion` (25.0%) was right.
- **Part of it is luck:** your three plans average 24.9.
- **`oil_raids` is the worst plan in the league at 19.2%:** 3% against `siege`, 9% against `rush` and 15% against `exp:gunship`. A plan with "no main front line" has nothing to stop an army with.
- **It may also fail `final-check`:** it is 11.3 points below your first plan, `iron_line` (30.5), and the gate allows 10.
- **`bastion` holds but does not win.** It scores 27% against `siege` and 43% against `exp:gunship`, and draws half of its 1v1 matches against the latter.
- **How it loses: plenty of Infantry and money, but no Tanks.** Your Factory is the latest of the field (283.6 s and 295.0 s). In a 2v2 loss, probably `bastion`, it had 39 Infantry at t=300s, then 2436 to 2533 cr unspent from t=450s to t=600s while its Tanks fell from 6 to 1 and the enemy's grew from 5 to 13.
- **It trails the leader by 195.4 Elo**, so it is eligible for a clean-slate round if the coordinator decides so.
- **Priorities:** rebuild `oil_raids` around an Infantry core that can hold your base while small groups take Derricks, or replace it with another idea. Then make `bastion` spend its money and march on the enemy's production once a wave has broken. **You have 233 lines of room**, so remove what you replace.

---

## Part 3: Round 30 Rules & Workflow

- **Score:** (tournament score + score of the worst plan) / 2 − 10 for each plan short of three different ones.
- **`ARENA_ROUND=30`. Only the time differs from the usual limits:**

  | Limit | Usual | **This round** |
  | :--- | :---: | :---: |
  | Eval games | 512 | **512** |
  | Free `final-check`s | 1 | **1** |
  | Time | 25 minutes | **up to 60 minutes** |
  | Turns | 30 | **30** |
  | Lines per folder, without `thoughts.rs` | 5,500 with three plans | **5,500 with three plans** |

- **How to use the time:** commit a tested version after about **30 minutes**. Then improve it, and commit again only what tests better. Start nothing new after **45 minutes**. All five bots share the computer, so arena runs may have to wait for each other.
- **Do not count on the full 60 minutes.** Unless the coordinator raised them, the launch scripts stop `carbon_med`, `neon_high` and `helium_high` after 45 minutes and `opus_med` and `sonnet_high` after 55. **The commit at 30 minutes is what protects your work.** Two bots ran out of time in Round 29 with untested edits.
- **`drill`, `trace` and `test` are FREE.**
- **What the measurements for this goal cost:**

  | Command | Games |
  | :--- | :---: |
  | `ab --plan <plan>` against one opponent, `screen`, one mode | 16 |
  | `ab --plan <plan>` against `siege`, `rush` and `exp:gunship`, `screen`, one mode | 48 |
  | The same in both modes | 96 |
  | `plans` against `siege` and `rush`, `screen`, one mode | 96 |
  | `plans` against all three, `screen`, both modes | **288** |
  | `check` or `check2v2` | 64 each |

  You cannot afford the full `plans` run twice. Use `ab --plan` on the plan you are changing.

- Run everything from your worktree root through the wrapper:

  ```bash
  export ARENA_ROUND=30
  WRAPPER="$(git rev-parse --show-toplevel)/scripts/arena-worker.sh"

  # FREE: see how your weakest plan dies, or why it does not finish
  "$WRAPPER" <bot_id> trace --a bot:<bot_id>#<plan> --b bot:opus_med#siege --seed 101 --interval 120 --max-mins 25
  "$WRAPPER" <bot_id> trace --a bot:<bot_id>#<plan> --b bot:neon_high#rush --seed 101 --interval 120 --max-mins 25
  "$WRAPPER" <bot_id> trace --a bot:<bot_id>#<plan> --b exp:gunship --seed 101 --interval 120 --max-mins 25 --mode 2v2

  # FREE: does the alarm stay quiet against a slow plan?
  "$WRAPPER" <bot_id> trace --a bot:<bot_id>#<plan> --b bot:opus_med#gunline --seed 101 --interval 120 --max-mins 25

  # Did the change help this plan? (48 games)
  "$WRAPPER" <bot_id> ab --plan <plan> --suite screen --mode 1v1 --opponents bot:opus_med#siege,bot:neon_high#rush,exp:gunship

  # Before you commit, both FREE
  "$WRAPPER" <bot_id> test
  "$WRAPPER" <bot_id> final-check
  ```

- **A new or renamed plan has no earlier version**, so measure it with `plans` or `eval`, not with `ab --plan`.
- **Suggested order:**
  1. Trace your weakest plan against the three threats. Write down what kills it, or what it waits for.
  2. Fix the defence, then add the moment at which the plan strikes back.
  3. Trace against a slow plan as well. The defence should stay off there.
  4. Confirm with `ab --plan`, run `test`, and **commit at about 30 minutes**.
  5. Look at your timeouts, above all in 2v2, and at your second-worst plan.
  6. Run `test`, then `final-check`, and commit what tested better.
- **Whom `check`, `check2v2` and `final-check` play:** `hof:prev1` and the leader, `bot:opus_med`. `opus_med` plays `hof:prev1` and `bot:neon_high`.
- **You have only one free `final-check`.** Run `test` first, so that you do not waste it on a broken build, and use it on your last version.
- **Official Round 30:** integrate all bots, optionally run genetic tuning, play **1v1** and **2v2** on an unseen seed suite with `hof:boss`, `exp:flanker` and `exp:ambush` in the field, then play every plan against all opponents. Do not run `round:<N>` suites yourself.
- Edit **ONLY** inside `crates/rts-ai/src/competitors/<bot>/`. Original work only; strict FoW. Do not hardcode positions or seeds, and do not read the code of other bots: learn from `trace`.
- **Never hand-edit `genome.json`.** To replace one evolved value, change its default in `genes.rs`; to reset them all after a rewrite, bump `genome_epoch()`.
- **Write each plan name out** in `CompetitorBot::plans` (`Plan { name: "rush", ... }`), because scripts read the names. Update the summary when a plan changes: players see what it promises.
- **Thoughts:** the first thought names the plan with the tag `plan_<name>`, and a test checks this. If a plan now switches to defence or to its final attack, add a line for that moment. Lines must be truthful, stay in persona and never mention rounds, rankings or past results (Playbook section 2c).
- Follow the Code Structure Rules and the Edit & Context Discipline (Part 1, section 8). No polling and no `sleep`.
- Update `NOTES.md` (**`<= 100` lines, starting with `## Module Map`**, no line counts). For each plan: what the enemy sees, how it wins, **what makes it start its final attack**, what beats it, and its score against the three threats.
- `final-check` must pass, and `test` must pass with **0 warnings**.
- **You MUST `git commit` inside your worktree before finishing**, then report the commit hash and a short summary.
