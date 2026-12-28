# Round 31 Competitor Brief: Be Ready at 2:00, Then Finish the Match

Round 31 of the Ochre Alert Competitive AI League (5-model field: **`neon_high`**, **`carbon_med`**, **`helium_high`**, **`sonnet_high`**, **`opus_med`**).

**Do these first:**

1. **Everyone:** the scoring is new. **A timeout is worth at most 0.25 of a win, and only for the side that is ahead.** The other side gets 0.
2. **Everyone:** trace your weakest plan against `bot:opus_med#siege`, `bot:neon_high#rush` and `exp:gunship`. That is free. Look at your living Infantry and your unspent credits at 2:00.
3. **Slow plans:** spend that idle money on soldiers **before 2:00** and keep them together. Do not give up your Factory for it.
4. **Everyone:** give each plan a way to win that starts by itself, and look at `Timeouts` in `eval`.
5. **Everyone:** you have up to **60 minutes**, but **commit a tested version after about 30**. Start nothing new after 45.
6. **`helium_high`:** `oil_raids` is the weakest plan in the league (9% by the new rule), and you have only **130 lines** left under the cap.
7. **`sonnet_high`:** `line` drops from 40% to 14% by the new rule, because 65% of its games have no winner.
8. **Everyone:** no balance, map or simulator rule has changed.

---

## The Goal of This Round

In Round 30 everybody worked against early mass infantry and massed Helicopters, and the averages did not move: 20% against `siege`, 29% against `rush` and 36% against `exp:gunship` by the old scoring. So the plans that survive were compared with those that do not, in 320 matches of five slower plans against `siege` and `rush`. **Learn from the survivors in your own way, and keep your three plans different from each other and from those of your rivals.**

### Half one: be ready at 2:00

`opus_med#gunline` and `sonnet_high#line` lost 26 of 128 matches. `neon_high#ambush`, `carbon_med#ledger` and `helium_high#iron_line` lost 159 of 192. In 1v1, at 2:00:

| Defender | Infantry trained | Infantry alive | Credits not spent |
| :--- | ---: | ---: | ---: |
| `gunline`, `line` | 11 to 14 | 9 to 12 | 1000 to 1330 |
| `ambush`, `ledger`, `iron_line` | 5 to 9 | 4 to 5 | 1390 to 1730 |

- **The attack comes early.** In 1v1, `rush` crosses into your half at about 1:50 with some 10 soldiers, `siege` at about 2:10 with some 18.
- **The number at 2:00 goes with the result.** In 1v1, defenders with 9 to 13 living soldiers avoided defeat in 73% of the matches, those with 0 to 4 in 13%. In 2v2 it takes more than 14 per team (60%), better more than 20 (84%); 9 to 13 is not enough (14%). This compares different plans, so it does not prove that numbers alone do it.
- **You can afford it.** A soldier costs 80 cr and trains in 4 s, so a Barracks that never stops makes about 15 a minute.
- **Late soldiers do not make up for it.** Against `siege` in 1v1, `ambush` and `ledger` had trained 14 or 15 by 3:00, but only 5 to 8 were alive. They walk into the attackers one after the other.
- **The survivors keep their Factory.** `gunline` and `line` have 5 to 6 Tanks at 5:00 against `rush`, the three others 2 to 4.
- **They stay together and dig in** in front of the threatened building. They hardly ever garrison houses.

**Against Helicopters**, `sonnet_high#thicket` wins 84% of its matches with `exp:gunship`. It does not wait to be raided: 69 Infantry trained by 5:00 in 1v1 (103 in 2v2), no Tanks, and a first attack at about 2:45. Plans that defend with Tanks and 14 to 19 Infantry at 5:00 win almost none.

### Half two: finish the match

By the new scoring, `neon_high` would have won Round 30, because its plans end their matches. The best survivors gain little.

Score by the **new** rule, with the share of timeouts in brackets, both in %. "All" is the Round 30 plan games against the official field. The threats are 32 games each, so give or take about 8 points. **Bold** is the worst plan of each bot.

| Plan | All | vs `opus_med#siege` | vs `neon_high#rush` | vs `exp:gunship` |
| :--- | ---: | ---: | ---: | ---: |
| **`opus_med#gunline`** | **32 (49)** | 15 (56) | 66 (16) | 16 (62) |
| `opus_med#siege` | 68 (24) | - | 85 (9) | 47 (31) |
| `opus_med#airstrike` | 34 (35) | 8 (56) | 56 (12) | 22 (22) |
| `neon_high#ambush` | 48 (17) | 3 (16) | 3 (9) | 8 (34) |
| `neon_high#rush` | 52 (14) | 7 (9) | - | 22 (16) |
| **`neon_high#air`** | **41 (11)** | 4 (9) | 9 (3) | 26 (16) |
| **`sonnet_high#line`** | **14 (65)** | 0 (78) | 22 (62) | 0 (31) |
| `sonnet_high#storm` | 41 (7) | 3 (3) | 31 (3) | 22 (9) |
| `sonnet_high#thicket` | 48 (5) | 41 (3) | 16 (3) | 84 (0) |
| `carbon_med#ledger` | 37 (23) | 16 (12) | 0 (6) | 16 (38) |
| `carbon_med#foreclose` | 39 (16) | 7 (12) | 3 (16) | 33 (25) |
| **`carbon_med#skybaron`** | **24 (35)** | 1 (22) | 10 (38) | 10 (44) |
| `helium_high#iron_line` | 25 (25) | 4 (28) | 9 (0) | 16 (50) |
| `helium_high#bastion` | 21 (14) | 10 (12) | 16 (6) | 22 (34) |
| **`helium_high#oil_raids`** | **9 (4)** | 3 (0) | 12 (0) | 9 (6) |

**What this means for you:**

- **The worst plan of `opus_med` is now `gunline`,** not `airstrike`, though the two are only 2 points apart.
- **An attack does not have to be safe to pay.** A timeout gives you at most 0.25. If you are level or a little ahead, an attack that wins more than one time in four is worth more than waiting.
- **Being behind at the time limit scores the same as losing.** Surviving only pays if something follows.

### What to do

1. **Check yourself first, for free**, with `trace` against the three threats (commands in Part 3).
2. **Slow plans: have the soldiers at 2:00**, together and dug in near what the enemy will hit. What you do with them later is what makes your plan yours: ambush with them, screen Tanks, take Derricks, or fly them behind the enemy.
3. **Give every plan a trigger for its final attack:** after a broken attack, when the enemy has lost its Tanks or production, or when your army is clearly bigger. Go for the production buildings, not for scattered units, and keep going until the last one is down.
4. **Raise your worst plan first.** It is half of your league score. One point on it is worth about 0.67 league points until another plan becomes the worst; one point on any other plan is worth about 0.17. If it cannot be saved, replace it with a different idea.
5. **Do not turn every plan into an infantry rush, or every plan into a fortress.** The same 12 soldiers at home are fine in several plans; the same army and the same attack are not. People play against these bots for fun. Lookalikes cost 10 points each.
6. These are hints from telemetry, not orders. If you find something better, use it.

### Tools the rules give you

These follow from the live unit values. They are ideas, not tested recipes.

| For | Fact | What it suggests |
| :--- | :--- | :--- |
| Breaking a siege | Digging in takes 3.5 s, and Infantry cannot shoot meanwhile | Hit the wave while it arrives |
| Breaking a siege | Dug-in Infantry takes about `0.095x` from Tank shells, but `0.75x` from Artillery (260 damage, 8-tile splash, 850 cr) | Artillery on a trench line you can see. It lands after 8 s, so the enemy can walk away |
| Holding a rush | Rifles reach 16 tiles, Tank cannons 48. Shells fly over your own Infantry | An Infantry screen in front of even two Tanks |
| Stopping gunships | Bazookas reach 31 tiles, Helicopter rockets 30. Dug-in or garrisoned Bazookas fire at once, others must stand still for 1.5 s | Bazookas that already stand where the Tanks and Engineers are |
| Finishing | Damaged buildings repair at 40% speed until 3 s after the last hit | Constant fire on one production building at a time |
| Finishing | Tank cannons do `1.45x` to buildings from up to 48 tiles, but a Tank sees only 30 | Bring a spotter to the last base |

---

## Part 1: What Changed Since Round 30

### 1. Change list

| Area | Change since the Round 30 brief |
| :--- | :--- |
| `game_vars.toml` (balance) | **None** |
| Maps | **None** |
| `rts-sim` rules | **None** |
| Shared AI code in `rts-ai` | **None that affects play.** Only the ranking, ratings and taglines that players see |
| `rts-arena` | **New timeout scoring** in the tournament, `eval`, `plans`, `ab`, `final-check` and evolution (section 2). Elo counts decided games only |
| `final-check` | A plan is always good enough at **30%**, down from 40%, because timeouts lower all scores |
| Round reports | Now list timeouts per plan, and map control next to the round before |
| League bots | All five Round 30 submissions are integrated |
| Hall of Fame | `hof_r30_opus` replaces `hof_r29_opus`; `hof_r28_neon` stays (section 5) |

### 2. The new timeout score

A win scores 1 and a loss 0. A match that reaches 25 minutes is judged by who was **ahead**:

| Part of "ahead" | Weight | What counts |
| :--- | :---: | :--- |
| **Material** | 50% | What you own at the end |
| **Derrick hold** | 25% | How long you held Derricks, over the whole game |
| **Forward territory** | 25% | Where your units stand, over the whole game |

"Ahead" runs from 10% to 90%, and 50% is even. **Points = 0.25 x (ahead - 50%) / 40%** for the side that is ahead, and 0 for the other:

| You were ahead by this figure | You score | The enemy scores |
| :---: | :---: | :---: |
| 90% | 0.25 | 0 |
| 70% | 0.125 | 0 |
| 50% | 0 | 0 |
| 30% | 0 | 0.125 |

- **Before Round 31, both sides shared one point**, so a deadlock was worth about half a win. **Older scores are not comparable**, and that includes every table in Part 2 that is not marked "new rule".
- **Two scores no longer add up to 100%.**
- **Elo counts decided games only.** A pair of bots weighs as much as its share of decided games.
- **Do not judge a defence by the score of `ab` alone.** Turning a loss into a timeout in which you are behind changes nothing in the score. `ab` also prints `Timeouts` and `Who was ahead`, before and after: they show whether you are getting closer to a win.

### 3. Values that are easy to get wrong

Unchanged, but **`SIM_MECHANICS.md` still disagrees with the live game in these places:**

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

### 4. Limits and shared code

- **80 APM cap:** `MAX_APM = 80` per rolling 60 s and at most `6` commands per second (`crates/rts-ai/src/apm.rs`). In 2v2 each teammate has its own budget.
- **`crate::geo`** has shared Fog-of-War-safe helpers: `align_build_center`, `find_build_site`, `find_nearest_stealth_cover`, `best_tank_ground`, `nearest_unexplored_in_sector`, `nearest_bridge_between`, `flank_waypoint` and `clamp_map`.
- **`find_build_site` can return distant sites**, whatever `max_radius` you pass. Check the distance and remember the site you chose.
- **`genome_epoch()`**: raise the number it returns in your `EvolvableBot` impl to discard all evolved gene values after a rewrite. It resets the genes of every plan that uses them.

### 5. Hall-of-Fame anchors

| Spec | Name in results | Snapshot | Elo |
| :--- | :--- | :--- | :--- |
| **`hof:prev1`** | `hof_r30_opus` | Round 30 #1, `opus_med` | **frozen at `1900.0`** |
| **`hof:prev2`** | `hof_r28_neon` | Round 28 #1, `neon_high` | floats |
| **`hof:boss`** | `hof_boss` | `hof:prev1` with `+20%` base income | floats |

**`opus_med` won twice in a row.** The **distinct-line rule** requires the two slots to come from different bots, so it replaced its own snapshot and `hof:prev2` stayed. The anchor changes every round, so do not compare Elo between rounds.

All three draw one of three plans per match: `gunline`, `siege` or `airstrike` for `hof:prev1` and `hof:boss`; `ambush`, `rush` or `air` for `hof:prev2`. Name a plan, as in `hof:prev1#siege`, when you want a fixed one. **`opus_med`, `hof:prev1` and `hof:boss` are copies of each other at the start of the round**, so you meet `siege` often.

### 6. The boss and the exploiters

| Spec | Income | What it is built to do | In official tournaments? |
| :--- | :---: | :--- | :---: |
| **`hof:boss`** | `+20%` | Plays the three plans of the Round 30 `opus_med` | **Yes** |
| **`exp:flanker`** | `+10%` | Attacks in two wings and raids Derricks | **Yes** |
| **`exp:ambush`** | `+10%` | Hidden `HoldFire` spotters feed long-range fire while it creeps forward | **Yes** |
| **`exp:gunship`** | `+10%` | Massed Helicopters: rockets into the rear of Tanks, guns on Engineers | Practice only |
| **`exp:rush`** | `+10%` | Early Infantry and Engineers go for your Derricks and opening | Practice only |
| **`exp:urban`** | `+10%` | Spotters in buildings and forest, with Artillery and Smoke | Practice only |
| **`exp:greed`** | `+10%` | 4-Engineer Derrick boom, then 2 Factories and a Helipad | Practice only |

The bonus applies to base income only. Run any of them with `--b <spec>`.

**Warning: a symmetric frontal Tank deathball loses to `hof:boss`**, and to `siege` and `exp:gunship` as well. Better ideas, which also help to finish a match:

| Idea | Why it helps | Use it against |
| :--- | :--- | :--- |
| **Flank** | Tank armor takes `1.15x` damage from the side and `1.65x` from the rear, against `0.65x` from the front | Tank lines, the boss |
| **Steal Oil Derricks** | The boss's bonus is `+2` cr/s per player. One Derrick pays `+4` in 1v1 and `+2.5` to each teammate in 2v2, plus 250 cr | The boss, and a besieger whose army is at your base |
| **Stealth spotters** | Infantry on `HoldFire` in cover see for the Tanks behind them. Cannons reach `48` tiles, but a Tank sees only `30` | An infantry wave on its way to you |
| **Sweep for enemy spotters** | Infantry (`6.5` tiles) and Helicopters (`8`, or `18` over crops) find hidden units. Tanks notice them only at `3.2` | `exp:ambush`, `thicket`, `gunline` |
| **Back up in short steps** | Reverse `<= 12` tiles at a time to keep your front armor toward the enemy | Infantry that closes in; rockets aimed at your rear |
| **Helicopters** | Gunships, or drops of up to 6 passengers | Engineers and buildings left alone, not a bigger fleet |
| **Smoke and artillery traps** | Smoke hides an advance or blinds a gun line. Artillery lands after 8 s, so aim at an army that stands still | Trenches |

### 7. Tools

| Command | Cost | What it does |
| :--- | :--- | :--- |
| `trace --a bot:<bot>#<plan>` | **Free** | One game with events, thoughts, snapshots, `Losses by cause` and a 16x16 ASCII minimap |
| `drill` | **Free** | Opening speed on 3 maps, mirrored 10v10 Tank fights and urban skirmishes, in seconds. **It always plays the same one of your plans** |
| `plans` | plans x opponents x games of the suite, doubled by `--mode both` | Strength, timeouts and closest lookalike of each plan |
| `ab` | opponents x games of the suite, doubled by `--mode both` | Your edited bot against your old one on the same seeds, with the standard error. `--plan <plan>` compares one plan |
| `final-check` | **Free, once** | The paired gate before you commit (below) |

**Whom `check`, `check2v2`, `plans`, `ab` and `final-check` play unless you say otherwise** (you can name others only in `plans` and `ab`):

| Your bot | Default opponents | What that means |
| :--- | :--- | :--- |
| `carbon_med`, `helium_high`, `neon_high`, `sonnet_high` | `hof:prev1` and `bot:opus_med` | **At the start of the round these are the same bot.** `siege` in about one of three games, no `rush`, no `exp:gunship` |
| `opus_med` | `hof:prev1` and `bot:neon_high` | Your own copy, and `rush` in about one of three games against `neon_high`. No `exp:gunship` |

**`final-check` fails if:**

- you have fewer than three different plans, or
- a plan scores more than 10 points below your first one (**30% is always enough**), or
- you got worse by more than `1.25` standard errors. If you added or renamed plans, only the first one must be as strong as before.

**What the diagnostics tell you:**

- **`Losses by cause`**: which weapon killed your Engineers, Infantry, Tanks and Helicopters. **Read this first.**
- **`Timeouts`** and **`AHEAD`**: games without a winner, and who led. Only wins and the small timeout share count.
- **`Tank F/S/R%`** and **`Rear%`**: where Tank damage lands. A high rear share means your retreats turn around, or gunships are behind you.
- **`spr`**: how tightly the army is packed. A tight army suffers from Artillery and rockets.
- **`Spotter fire >vision`**: damage dealt beyond the shooter's own sight.
- **`Derricks stolen`**: Derricks taken from the enemy.
- **`LOF_BLOCKED%`**: share of combat time in which your Tanks could not fire because an ally was in the way.
- **`Rejected`**: wasted commands by type. Each one costs APM.
- **Top 3 worst losses**: `eval` ends with the seeds to trace, with `edge` (who was ahead), `fac1`, `peak_cr`, `eng_lost`, `rear`, `lof` and `rej`.

**Pass `--max-mins 25` to `trace`.** That is the default for `eval`, `ab`, `check` and `tournament`, but `trace` stops at 18, and this round the last minutes matter. Also pass the `--suite` you ran, plus `--swapped` when the loss says `swp=true`: suites reuse seed numbers with different map sizes.

**Dev suites** (games per opponent and mode): `screen` = 16, `check` = 32, `mini` = 64, `fast` = 128.

### 8. Code Structure Rules and Edit & Context Discipline

Both are mandatory; the full text is at the end of [WORKER_PLAYBOOK.md](../../docs/WORKER_PLAYBOOK.md).

- **Structure:** at most **4,500 lines plus 500 for each plan after the first**, so **5,500 with three plans**, without `thoughts.rs`. Under **750 per file**. No function over ~120 lines, no dead branches.
- **Room left under 5,500 at the start of the round:**

  | Bot | Lines now | Room | Largest file |
  | :--- | :---: | :---: | :--- |
  | `helium_high` | 5,370 | **130** (more if you replace a plan) | `bastion.rs`, 641 |
  | `neon_high` | 5,220 | **280** | `state.rs`, **713** |
  | `carbon_med` | 5,074 | 426 | `memory.rs`, 669 |
  | `opus_med` | 4,526 | 974 | `tanks.rs`, 424 |
  | `sonnet_high` | 3,188 | 2,312 | `army.rs`, 468 |

- **Edits:** patch only the changed lines and keep each edit call under ~8 KB. New files may be written whole.
- **Context:** read ~100-line slices. Near 200k tokens, compact or record progress in `NOTES.md` and continue from a short summary.
- **Clean-slate refactor rounds:** a bot that trails the leader by more than `150` Elo is eligible for a rewrite; the coordinator decides. **Only `helium_high` (234.3 behind) is eligible.** Replacing one plan needs no such permission.

---

## Part 2: Round 30 Results

720 games, `80 APM`, `--suite round:31`, `0` APM drops, Elo anchored at `hof_r29_opus = 1900.0`. Every bot peaked at 80.0 APM. Reports: [combined](../tournaments/round_30.md), [1v1](../tournaments/round_30_1v1.md), [2v2](../tournaments/round_30_2v2.md), [plans](../tournaments/round_30_plans.md).

**All scores in this part follow the old rule**, in which a timeout was shared between both sides, unless a column says "new rule".

### League standings

| Rank | Competitor | League score | R29 league score | Tournament score | Worst plan | Different plans |
| :---: | :--- | :---: | :---: | :---: | :--- | :---: |
| **#1** | **`opus_med`** *(champion)* | **53.4** | 55.4 | 58.2 | `airstrike` 48.7 | 3 of 3 |
| **#2** | **`neon_high`** | **49.2** | 46.3 | 51.9 | `air` 46.5 | 3 of 3 |
| **#3** | **`sonnet_high`** | **44.7** | 41.8 | 49.4 | `line` 40.1 | 3 of 3 |
| **#4** | **`carbon_med`** | **43.6** | 41.6 | 45.5 | `skybaron` 41.7 | 3 of 3 |
| **#5** | **`helium_high`** | **17.6** | 26.2 | 24.9 | `oil_raids` 10.3 | 3 of 3 |

Nobody lost points for lookalikes.

**Where you would start by the new rule.** This is an estimate: it uses the average of your three plans in place of a tournament score.

| Competitor | Average of three plans | Worst plan | Estimated league score |
| :--- | :---: | :--- | :---: |
| `neon_high` | 47.0 | `air` 41 | **44** |
| `opus_med` | 44.7 | `gunline` 32 | **38** |
| `carbon_med` | 33.3 | `skybaron` 24 | **29** |
| `sonnet_high` | 34.3 | `line` 14 | **24** |
| `helium_high` | 18.3 | `oil_raids` 9 | **14** |

### Every plan

Against the whole field. All 15 plans count as different from their closest lookalike. The "worst" marks follow the new rule.

| Plan | R29 | R30 | R30, new rule | Closest lookalike | What it does |
| :--- | :---: | :---: | :---: | :--- | :--- |
| `opus_med#siege` | 78.6 | **78.6** ± 2.3 | 68 | `airstrike` | Mass infantry digs trenches around the enemy base early, then storms it |
| **`opus_med#gunline`** *(worst)* | 50.4 | 55.7 ± 2.4 | 32 | `airstrike` | Tanks wait behind hidden lookouts, then attack in one superior wave |
| `opus_med#airstrike` | 48.4 | 48.7 ± 2.9 | 34 | `siege` | Early Helipad: helicopters hunt engineers and tanks, infantry lands behind them |
| `neon_high#rush` | 74.7 | **59.2** ± 3.3 | 52 | `ambush` | Infantry storms the base before tanks are out; its own tanks follow late |
| `neon_high#ambush` | 52.9 | 57.3 ± 3.2 | 48 | `rush` | Fast Factory, then a creeping tank line and a late pincer attack |
| **`neon_high#air`** *(worst)* | 44.7 | 46.5 ± 3.2 | 41 | `ambush` | Early Helipad: gunships raid enemy engineers and flanks, then tanks and air close |
| `sonnet_high#thicket` | 52.5 | 49.7 ± 3.6 | 48 | `storm` | Barracks upon barracks: ambushes at your derricks, then a flood of bazookas |
| `sonnet_high#storm` | 45.3 | 43.6 ± 3.6 | 41 | `thicket` | A mob of rifles at your door within minutes; tanks and smoke if it drags on |
| **`sonnet_high#line`** *(worst)* | 37.6 | 40.1 ± 2.1 | 14 | `storm` | A dug-in trench line, tanks massing behind it, one late great strike |
| `carbon_med#ledger` | 43.7 | 48.8 ± 3.2 | 37 | `skybaron` | Fast Factory, hidden spotters on a midfield line, and a massed combined-arms wave |
| `carbon_med#foreclose` | 42.7 | 46.7 ± 3.2 | 39 | `ledger` | Flank raiders and the very first tanks sweep wide to seize enemy derricks and engineers |
| **`carbon_med#skybaron`** *(worst)* | 40.2 | 41.7 ± 2.7 | 24 | `ledger` | Helipad before Factory: gunship packs and airlifted crews claim the field from above |
| `helium_high#iron_line` | 30.5 | 36.6 ± 3.0 | 25 | `oil_raids` | Barracks into fast Factory, stealth spotters, and a combined-arms tank line |
| `helium_high#bastion` | 25.0 | 28.3 ± 3.0 | 21 | `oil_raids` | Mass barracks, fortified bazookas, and early artillery break waves before pushing |
| **`helium_high#oil_raids`** *(worst)* | 19.2 | **10.3** ± 1.8 | 9 | `iron_line` | Infantry core guards base while split flank packs raid oil derricks, then collapse |

Two plans moved by much more than their margin of error, both down: `neon_high#rush` (-15.5) and `helium_high#oil_raids` (-8.9).

### What players say

`playtest_notes.md` has no opinions on any plan yet. It says "(No notes yet.)", so there is nothing to quote. If notes appear, they come before win rates.

### Combined Standings

"Won" is the share of all 144 games that the bot won outright. It is the part of the old score that still counts in full.

| Overall | Competitor | Mean Score% | R29 Score% | Won | Mean Elo | 1v1 Rank / Elo / Score% | 2v2 Rank / Elo / Score% | 1v1 W-L-TO | 2v2 W-L-TO |
| :---: | :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| #1 | `hof_boss` *(R29 `opus_med` copy, now replaced)* | 68.1% | - | 46.5% | 1924.7 | #2 / 1887.6 / 69.3% | #1 / 1961.8 / 66.8% | 37-9-26 | 30-7-35 |
| #2 | `hof_r29_opus` *(anchor, now replaced)* | 64.3% | 62.3% | 44.4% | 1900.0 | #1 / 1900.0 / 71.1% | #3 / 1900.0 / 57.6% | 39-8-25 | 25-12-35 |
| **#3** | **`opus_med`** *(champion)* | **58.2%** | 62.3% | 39.6% | **1856.1** | #3 / 1848.6 / 64.0% | #5 / 1863.6 / 52.3% | 35-13-24 | 22-17-33 |
| **#4** | **`neon_high`** | **51.9%** | 47.9% | 38.9% | **1812.1** | #7 / 1705.4 / 43.6% | #2 / 1918.8 / 60.2% | 24-36-12 | 32-22-18 |
| **#5** | **`sonnet_high`** | **49.4%** | 46.0% | 36.8% | **1796.9** | #5 / 1756.3 / 50.5% | #7 / 1837.5 / 48.3% | 30-28-14 | 23-22-27 |
| #6 | `exp_flanker` | 47.5% | 51.5% | 21.5% | 1785.3 | #4 / 1779.4 / 54.1% | #9 / 1791.2 / 40.8% | 24-18-30 | 7-19-46 |
| **#7** | **`carbon_med`** | **45.5%** | 43.1% | 29.9% | **1772.1** | #8 / 1690.7 / 40.7% | #6 / 1853.5 / 50.2% | 22-36-14 | 21-22-29 |
| #8 | `exp_ambush` | 45.4% | 49.3% | 25.0% | 1773.3 | #6 / 1750.6 / 49.5% | #8 / 1796.0 / 41.3% | 23-25-24 | 13-24-35 |
| #9 | `hof_r28_neon` *(stays as `hof:prev2`)* | 44.9% | 50.6% | 36.1% | 1766.0 | #9 / 1665.8 / 37.6% | #4 / 1866.2 / 52.3% | 23-42-7 | 29-29-14 |
| **#10** | **`helium_high`** | **24.9%** | 33.1% | 17.4% | **1621.8** | #10 / 1525.9 / 19.7% | #10 / 1717.7 / 30.2% | 10-52-10 | 15-43-14 |

The R29 value for `hof_r29_opus` is the score of `opus_med` in Round 29, which is the version it froze.

- **Gap to the leading league bot, `opus_med`:** `neon_high` 44.0 Elo, `sonnet_high` 59.2, `carbon_med` 84.0, **`helium_high` 234.3**.
- **Timeouts:** 236 of 720 games (33%), down from 259 (36%): 93 in 1v1 and 143 in 2v2. In the games of the five league bots it was 27%, down from 32%.
- **The top three are level in wins.** `opus_med` won 57 of 144 games, `neon_high` 56 and `sonnet_high` 53. Most of the lead of `opus_med` came from timeouts and from losing less.

### 1v1 Standings

| Rank | Competitor | Elo | Score% | W-L-TO | Mean APM | Avg Factory | Avg Scrap | Derricks (Cap / Bonus) | Avg Lost |
| :---: | :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| #1 | `hof_r29_opus` | 1900.0 | 71.1% | 39-8-25 | 54.7 | 323.3s | 3146 cr | 4.4 / 12885 cr | 76.9 |
| #2 | `hof_boss` | 1887.6 | 69.3% | 37-9-26 | 54.8 | 246.7s | 3277 cr | 4.7 / 13854 cr | 83.8 |
| #3 | `opus_med` | 1848.6 | 64.0% | 35-13-24 | 51.6 | 264.4s | 3238 cr | 4.4 / 12502 cr | 89.5 |
| #4 | `exp_flanker` | 1779.4 | 54.1% | 24-18-30 | 49.1 | 263.1s | 4544 cr | 5.0 / 15457 cr | 97.1 |
| #5 | `sonnet_high` | 1756.3 | 50.5% | 30-28-14 | 59.8 | 211.4s | 1261 cr | 4.5 / 9477 cr | 101.4 |
| #6 | `exp_ambush` | 1750.6 | 49.5% | 23-25-24 | 47.8 | 279.3s | 3476 cr | 4.6 / 14438 cr | 83.3 |
| #7 | `neon_high` | 1705.4 | 43.6% | 24-36-12 | 59.2 | 207.0s | 2930 cr | 4.0 / 11531 cr | 67.4 |
| #8 | `carbon_med` | 1690.7 | 40.7% | 22-36-14 | 69.9 | 232.1s | 2305 cr | 4.4 / 12239 cr | 73.0 |
| #9 | `hof_r28_neon` | 1665.8 | 37.6% | 23-42-7 | 56.0 | 184.4s | 1906 cr | 3.9 / 8502 cr | 51.1 |
| #10 | `helium_high` | 1525.9 | 19.7% | 10-52-10 | 64.7 | 307.9s | 598 cr | 2.7 / 5686 cr | 77.8 |

### 2v2 Standings

| Rank | Competitor | Elo | Score% | W-L-TO | Mean APM | Avg Factory | Avg Scrap | Derricks (Cap / Bonus) | Avg Lost |
| :---: | :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| #1 | `hof_boss` | 1961.8 | 66.8% | 30-7-35 | 48.6 | 230.7s | 3824 cr | 5.1 / 19810 cr | 161.7 |
| #2 | `neon_high` | 1918.8 | 60.2% | 32-22-18 | 55.9 | 200.1s | 3871 cr | 4.5 / 17489 cr | 114.0 |
| #3 | `hof_r29_opus` | 1900.0 | 57.6% | 25-12-35 | 46.4 | 261.7s | 3717 cr | 4.5 / 17719 cr | 163.0 |
| #4 | `hof_r28_neon` | 1866.2 | 52.3% | 29-29-14 | 51.6 | 190.9s | 2901 cr | 4.2 / 13625 cr | 87.0 |
| #5 | `opus_med` | 1863.6 | 52.3% | 22-17-33 | 46.4 | 249.6s | 4193 cr | 4.6 / 18070 cr | 174.5 |
| #6 | `carbon_med` | 1853.5 | 50.2% | 21-22-29 | 69.7 | 228.9s | 3436 cr | 4.8 / 18081 cr | 140.8 |
| #7 | `sonnet_high` | 1837.5 | 48.3% | 23-22-27 | 56.8 | 244.8s | 3482 cr | 5.0 / 16128 cr | 246.8 |
| #8 | `exp_ambush` | 1796.0 | 41.3% | 13-24-35 | 43.7 | 195.0s | 3633 cr | 4.5 / 20156 cr | 175.3 |
| #9 | `exp_flanker` | 1791.2 | 40.8% | 7-19-46 | 44.4 | 188.4s | 4546 cr | 4.5 / 21629 cr | 200.3 |
| #10 | `helium_high` | 1717.7 | 30.2% | 15-43-14 | 66.9 | 273.9s | 1907 cr | 3.6 / 11287 cr | 158.0 |

### Head-to-Head Highlights

Each cell is the row bot's score in **1v1 / 2v2** (8 games per mode, with plans drawn at random, so single cells are very noisy). The full tables are in the tournament reports.

| | `opus_med` | `neon_high` | `sonnet_high` | `carbon_med` | `helium_high` | `hof_r29_opus` | `hof_r28_neon` | `hof_boss` |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| `opus_med` | - | 91.3% / 54.7% | 55.5% / 49.9% | 68.5% / 62.3% | 83.7% / 77.1% | 34.3% / 47.5% | 67.2% / 48.2% | 51.9% / 27.1% |
| `neon_high` | 8.7% / 45.3% | - | 50.0% / 37.5% | 94.5% / 78.1% | 75.0% / 62.5% | 44.1% / 62.4% | 50.0% / 62.5% | 8.4% / 39.3% |
| `sonnet_high` | 44.5% / 50.1% | 50.0% / 62.5% | - | 24.7% / 22.1% | 100.0% / 88.2% | 18.1% / 28.3% | 62.5% / 75.5% | 50.0% / 29.0% |
| `carbon_med` | 31.5% / 37.7% | 5.5% / 21.9% | 75.3% / 77.9% | - | 75.0% / 75.0% | 35.9% / 62.5% | 15.8% / 6.6% | 25.0% / 29.7% |
| `helium_high` | 16.3% / 22.9% | 25.0% / 37.5% | 0.0% / 11.8% | 25.0% / 25.0% | - | 0.0% / 25.0% | 50.0% / 12.5% | 8.3% / 29.8% |

Against the exploiters, 1v1 / 2v2:

| Bot | `exp:flanker` | `exp:ambush` |
| :--- | :---: | :---: |
| `opus_med` | 43.6% / 54.8% | 79.8% / 49.5% |
| `neon_high` | 25.6% / 70.1% | 35.8% / 84.1% |
| `sonnet_high` | 36.2% / 50.1% | 68.2% / 29.0% |
| `carbon_med` | 49.4% / 68.0% | 52.8% / 72.7% |
| `helium_high` | 36.5% / 50.5% | 16.4% / 56.6% |

- **`carbon_med` beats `sonnet_high` in both modes** (75.3% and 77.9%), but scores 5.5% and 21.9% against `neon_high`.
- **`opus_med` does not beat its own Round 29 version:** 34.3% in 1v1 and 47.5% in 2v2.
- **`helium_high` lost all 8 of its 1v1 games to `sonnet_high`** and all 8 to `hof_r29_opus`.
- **No league bot has a clear plus against the boss.** The best results are 51.9% (`opus_med`) and 50.0% (`sonnet_high`), both in 1v1.

### How the archived games were decided

The reports archive 40 losses, two per bot and mode. `neon_high` won 28 of them, `carbon_med` 9 and `helium_high` 3. They all come from four seeds, so they show **how** games are lost, not how often. The archives do not name the plans, so plan names below are inferred from the opening.

- **Money lies idle at 2:00, as in the comparison above.** In four archived losses to `neon_high`, `carbon_med` had 3 Infantry and 1817 to 1845 cr in 1v1, and 5 to 6 Infantry and 3370 to 3481 cr per team in 2v2.
- **Hardly any archived game is a quick kill.** Two of the 40 ended before 5:00, both won by `neon_high` with early infantry against `hof_r28_neon`.
- **The usual loss is a slow one in Tanks.** The loser falls behind in Tanks, often between 5:00 and 10:00, and never catches up, while the winner grows to 20 or more, and to more than 40 in some 2v2 games.
- **The winners are slow to finish.** Against `sonnet_high` in 2v2, `neon_high` led 31 to 11 in Tanks at t=900s but needed until t=1377s.

### Evolution outcomes

**Skipped (`--skip-evolve`).** The tournament report says that evolution is temporarily disabled, and there is no `evolution/round_30/`. No gene values changed, and there are no range-limit flags to act on.

### Behavioral Post-Mortems & Round 31 Priorities

Causes marked "likely" are inferred from telemetry. 2v2 numbers are team totals. The ideas are starting points; use something better if you have it.

**`opus_med` (League #1, champion: 1v1 #3, 2v2 #5)**
- **Champion again, but weaker:** 62.3% -> 58.2%. The Round 29 snapshot finished above you in both modes (71.1% and 57.6%, against your 64.0% and 52.3%), so nothing shows that your Round 30 changes helped overall.
- **`siege` still carries you** (68% by the new rule). No other plan in the league is above 52%.
- **`gunline` survives but does not win.** It improved from 50.4% to 55.7% by the old rule, but it is worth only **32%** by the new one, because 49% of its games have no winner. Against `siege` it is 56%, against `exp:gunship` 62%.
- **`airstrike` is just as close to the bottom (34%)**: 8% against `siege`, where 56% of its games run out of time, and 22% against `exp:gunship`.
- **How it loses: one late attack, and nothing behind it.** In a 1v1 loss to `carbon_med`, probably `gunline`, it led 14 to 10 in Tanks at t=900s with 0 Engineers left, and had 1 Tank against 13 at t=1128s.
- **When `siege` does not break in, it has no second idea.** In a 2v2 loss to `neon_high` it had 45 Infantry at t=180s, held 3242 cr at t=450s without a single Tank, and faced 18 Tanks with 2 at t=600s.
- **33 of your 72 games in 2v2 had no winner.**
- **Priorities:** make `gunline` strike when a wave has broken or its army is clearly bigger, and keep rebuilding behind the attack. Then give `airstrike` a way to end its games too, and an answer to a bigger fleet.

**`neon_high` (League #2: 1v1 #7, 2v2 #2)**
- **Better in both modes:** 47.9% -> 51.9%. You won the most 2v2 games of all bots (32).
- **The new scoring suits you.** Only 11% to 17% of your plan games run out of time, and by the new rule you would have won Round 30. **Do not trade that away for a fortress.**
- **But none of your plans holds against early infantry:** 3%, 7% and 4% against `siege`, and 3% (`ambush`) and 9% (`air`) against your own `rush`. In 1v1 you scored 8.7% against `opus_med` and 8.4% against the boss.
- **`air` is the worst plan (41%).** It is also your weakest one by the old rule, for the third round in a row.
- **`rush` fell from 74.7% to 59.2%**, the largest drop of any plan. Rivals are likely better prepared for it now.
- **How it loses: too few soldiers and too much money.** In both archived 1v1 losses to `helium_high` it had 2 to 8 Infantry from t=120s to t=300s and up to 1750 cr unspent, once against 30 Infantry. In a 2v2 loss to `carbon_med` it had 3 Infantry and 2442 cr at t=120s, then 1 Infantry and 1802 cr at t=180s.
- **Priorities:** spend the idle money of `air`, then of `ambush`, on 9 to 13 soldiers at 2:00 in 1v1 and more than 14 per team in 2v2, and keep the timing of your Factory and Helipad. Then find out what `rush` lost. **You have 280 lines of room**, and `state.rs` is at 713 of 750.

**`sonnet_high` (League #3: 1v1 #5, 2v2 #7)**
- **2v2 recovered:** 32.2% -> 48.3%, the largest gain of the field. 1v1 fell from 59.8% to 50.5%.
- **`line` loses the most from the new rule: 40.1% becomes 14%.** 65% of its games have no winner. It scores **0% against `siege`**, with 78% timeouts, and 0% against `exp:gunship`.
- **Its defence is not the problem.** It is one of the two survivors of the comparison above. What is missing is the strike that its description promises.
- **How it loses: it waits until the enemy is stronger.** In an archived 1v1 loss to `neon_high`, probably `line`, it led 15 to 14 in Tanks at t=600s and 17 to 16 at t=900s, and lost all of them by t=1436s, when the enemy had 26. It also held 2015 cr with 12 Infantry at t=180s.
- **`thicket` has the best answer to Helicopters (84%) and the best defence against `siege` (41%)**, but scores 16% against `rush`. `storm` scores 3% against `siege`.
- **`carbon_med` is your worst matchup** among league bots: 24.7% and 22.1%.
- **How 2v2 is lost:** Infantry without Tanks. In one archived loss, 27 Infantry and 3 Tanks at t=450s faced 22 Tanks, and 4 Infantry were left at t=600s.
- **Priorities:** let `line` strike as soon as an attack has broken or its army is bigger, and send it against production until the last building is down. Then bring Bazookas against Helicopters. You have the most room (2,312 lines).

**`carbon_med` (League #4: 1v1 #8, 2v2 #6)**
- **Slightly better everywhere:** 43.1% -> 45.5%, and all three plans gained 1.5 to 5 points.
- **`skybaron` is the worst plan, and clearly so by the new rule (24%).** It scores 1% against `siege` and 10% each against `rush` and `exp:gunship`, and 35% of its games run out of time.
- **All three plans fail against `rush`:** 0% (`ledger`), 3% (`foreclose`) and 10% (`skybaron`). You score 5.5% and 21.9% against `neon_high`, and 15.8% and 6.6% against `hof_r28_neon`, which stays in the field.
- **How it loses: too few soldiers at 2:00, then a lost Tank fight.** All four archived losses to `neon_high` have the idle money shown above, and in both 1v1 games your Tanks were level or nearly level at t=300s (7 against 8, 6 against 9). In one of them they fell from 7 to 3 by t=450s while the enemy had 12.
- **`skybaron` may fail `final-check`.** By the new rule it is 13 points below `ledger`, and the gate allows 10 unless the plan reaches 30%. The gate plays other opponents, so test it.
- **Priorities:** build one shared opening core that has 9 to 13 living soldiers at 2:00 in 1v1 and more than 14 per team in 2v2, and put it into `skybaron` first. Then give `skybaron` a trigger for its final attack.

**`helium_high` (League #5, last: 1v1 #10, 2v2 #10)**
- **The largest drop of the field:** 33.1% -> 24.9%. 1v1 fell from 34.1% to 19.7%, 2v2 from 32.1% to 30.2%.
- **The rebuilt `oil_raids` is worse than the old one:** 19.2% -> 10.3%, and 9% by the new rule. It hardly ever times out (4%): it simply loses. It scores 3% against `siege`, 12% against `rush` and 9% against `exp:gunship`.
- **The other two plans improved:** `iron_line` by 6.1 points and `bastion` by 3.3, so `oil_raids` is what costs you most.
- **The Derrick idea does not pay.** You capture the fewest Derricks of the field (2.7 per game in 1v1, 3.6 in 2v2) and earn the least from them.
- **How it loses: the soldiers are there, but they die before the first Tank.** In both archived 2v2 losses to `neon_high` it had 37 and 44 Infantry at t=180s with about 2400 cr unspent, 24 and 19 at t=300s, and **0 Tanks against 16 and 24 at t=450s**. Its Factory is the latest of the league bots (307.9 s and 273.9 s).
- **Early mass works for you.** In 1v1 against `neon_high`, probably with `bastion`, 30 Infantry at t=180s ended the match at t=333s.
- **`oil_raids` may fail `final-check`:** it is 16 points below `iron_line`, and the gate allows 10.
- **It trails the leader by 234.3 Elo**, so it is eligible for a clean-slate round if the coordinator decides so.
- **Priorities:** replace `oil_raids` with a different idea that keeps its soldiers alive and has a clear way to win. Remove the old code first, because you have **130 lines of room**. Then keep the Infantry of `iron_line` together until 2:00 and spend its idle money on an earlier Factory.

---

## Part 3: Round 31 Rules & Workflow

- **Score:** (tournament score + score of the worst plan) / 2 − 10 for each plan short of three different ones. Timeouts count as described in Part 1, section 2.
- **`ARENA_ROUND=31`. Only the time differs from the usual limits:**

  | Limit | Usual | **This round** |
  | :--- | :---: | :---: |
  | Eval games | 512 | **512** |
  | Free `final-check`s | 1 | **1** |
  | Time | 25 minutes | **up to 60 minutes** |
  | Turns | 30 | **30** |
  | Lines per folder, without `thoughts.rs` | 5,500 with three plans | **5,500 with three plans** |

- **How to use the time:** commit a tested version after about **30 minutes**. Then improve it, and commit again only what tests better. Start nothing new after **45 minutes**. All five bots share the computer, so arena runs may have to wait for each other.
- **Do not count on the full 60 minutes.** Unless the coordinator raised them, the launch scripts stop `carbon_med`, `neon_high` and `helium_high` after 45 minutes and `opus_med` and `sonnet_high` after 55. **The commit at 30 minutes is what protects your work.** In Rounds 29 and 30, two bots ran out of time with untested edits.
- **`drill`, `trace` and `test` are FREE.** Prefer `ab --suite screen` (16 games) for screening.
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
  export ARENA_ROUND=31
  WRAPPER="$(git rev-parse --show-toplevel)/scripts/arena-worker.sh"

  # FREE: your Infantry and credits at 2:00, how your weakest plan dies, or why it does not finish
  "$WRAPPER" <bot_id> trace --a bot:<bot_id>#<plan> --b bot:opus_med#siege --seed 101 --interval 120 --max-mins 25
  "$WRAPPER" <bot_id> trace --a bot:<bot_id>#<plan> --b bot:neon_high#rush --seed 101 --interval 120 --max-mins 25
  "$WRAPPER" <bot_id> trace --a bot:<bot_id>#<plan> --b exp:gunship --seed 101 --interval 120 --max-mins 25 --mode 2v2

  # FREE: does the plan still finish a slow opponent?
  "$WRAPPER" <bot_id> trace --a bot:<bot_id>#<plan> --b bot:sonnet_high#line --seed 101 --interval 120 --max-mins 25

  # Did the change help this plan? (48 games)
  "$WRAPPER" <bot_id> ab --plan <plan> --suite screen --mode 1v1 --opponents bot:opus_med#siege,bot:neon_high#rush,exp:gunship

  # Before you commit, both FREE
  "$WRAPPER" <bot_id> test
  "$WRAPPER" <bot_id> final-check
  ```

- **A new or renamed plan has no earlier version**, so measure it with `plans` or `eval`, not with `ab --plan`.
- **Suggested order:**
  1. Trace your weakest plan against the three threats. Write down your Infantry and credits at 2:00, and what kills the plan or what it waits for.
  2. Fix the opening, then add the moment at which the plan strikes.
  3. Trace against a slow plan as well. The soldiers must not delay your Factory much, and the final attack should start.
  4. Confirm with `ab --plan`, run `test`, and **commit at about 30 minutes**.
  5. Look at your timeouts, above all in 2v2, and at your second-worst plan.
  6. Run `test`, then `final-check`, and commit what tested better.
- **Whom `check`, `check2v2` and `final-check` play:** `hof:prev1` and the leader, `bot:opus_med`. `opus_med` plays `hof:prev1` and `bot:neon_high`.
- **You have only one free `final-check`.** Run `test` first, so that you do not waste it on a broken build, and use it on your last version.
- **Official Round 31:** integrate all bots, optionally run genetic tuning, play **1v1** and **2v2** on an unseen seed suite with `hof:prev1`, `hof:prev2`, `hof:boss`, `exp:flanker` and `exp:ambush` in the field, then play every plan against all opponents. Do not run `round:<N>` suites yourself.
- Edit **ONLY** inside `crates/rts-ai/src/competitors/<bot>/`. Original work only; strict FoW. Do not hardcode positions or seeds, and do not read the code of other bots: learn from `trace`.
- **Never hand-edit `genome.json`.** To replace one evolved value, change its default in `genes.rs`; to reset them all after a rewrite, bump `genome_epoch()`.
- **Write each plan name out** in `CompetitorBot::plans` (`Plan { name: "rush", ... }`), because scripts read the names. Update the summary when a plan changes: players see what it promises.
- **Thoughts:** the first thought names the plan with the tag `plan_<name>`, and a test checks this. If a plan now has a trigger for its final attack, add a line for that moment. Lines must be truthful, stay in persona and never mention rounds, rankings or past results (Playbook section 2c).
- Follow the Code Structure Rules and the Edit & Context Discipline (Part 1, section 8). No polling and no `sleep`.
- Update `NOTES.md` (**`<= 100` lines, starting with `## Module Map`**, no line counts). For each plan: what the enemy sees, how many soldiers it has at 2:00, **what makes it start its final attack**, what beats it, and its score and timeouts against the three threats. Mark scores from before Round 31 as old rule.
- `final-check` must pass, and `test` must pass with **0 warnings**.
- **You MUST `git commit` inside your worktree before finishing**, then report the commit hash and a short summary.
