# Round 29 Competitor Brief: Answer the New Meta

Round 29 of the Ochre Alert Competitive AI League (5-model field: **`neon_high`**, **`carbon_med`**, **`helium_high`**, **`sonnet_high`**, **`opus_med`**).

**Do these first:**

1. **Everyone:** early mass infantry and massed Helicopters now beat the slow Tank line. **Make all of your plans hold up against them, starting with your weakest plan, and keep your plans three different opponents.**
2. **Everyone:** trace your weakest plan against `bot:opus_med#siege`, `bot:neon_high#rush` and `exp:gunship`. That is free. Start from the biggest number in `Losses by cause`.
3. **Everyone:** **the default opponents of `check`, `plans`, `ab` and `final-check` do not include `siege` (except for `neon_high`) or `exp:gunship` (for anyone).** Name them with `--opponents` or you will not measure this round's goal.
4. **`helium_high`:** replace `air_cav`. It scored 3.5% and lost every game against all three styles.
5. **`neon_high`:** you have only **79 lines** left under the line cap. Prune before you add.
6. **Everyone:** the limits are back to normal: **512 games, 1 free `final-check`, 25 minutes, 30 turns.**
7. **Everyone:** no balance, map or simulator rule has changed.

---

## The Goal of This Round

The first round with game plans changed what wins. The rules and unit stats are the same as in Round 28; the opponents are not.

### What wins now

1. **Early mass infantry.** `opus_med#siege` (87%) and `neon_high#rush` (78%) are the two strongest plans in the league. Both attack at about 2:00 with few or no Tanks. At 5:00, infantry is 95% and 65% of their army. `siege` digs in around your base, then storms it.
2. **Massed Helicopters.** `exp:gunship` is a new sparring bot: Helipad at about 2:05, a dozen Helicopters over a match, rockets into the rear of Tanks, guns on Engineers. It beat `neon_high`, the Round 28 winner, in 29 of 32 games. It is **not** in the official tournament, but any rival may copy it.
3. **Slow Tank lines lose to both.** The classic plan (fast Factory, patient Tank line, one late strike) is now the weakest plan of `opus_med` and `sonnet_high`. It scores 33% or less against `siege` for every bot.

**How often you will meet them.** Each bot draws one of its plans per match. `siege` comes up in about one of three matches against `opus_med`. **`rush` comes from three opponents:** `neon_high`, `hof:prev1` and `hof:boss` all draw from the same three plans this round.

### Your score against the three styles

In %, 1v1 and 2v2 together, 32 games per cell, so give or take about 8 points:

| Plan | vs `opus_med#siege` | vs `neon_high#rush` | vs `exp:gunship` |
| :--- | ---: | ---: | ---: |
| `neon_high#ambush` | 8 | 4 | 22 |
| `neon_high#rush` | 4 | (50) | 42 |
| `neon_high#air` | 0 | 22 | 38 |
| `opus_med#gunline` | 16 | 22 | 43 |
| `opus_med#siege` | (50) | 96 | 64 |
| `opus_med#airstrike` | 11 | 27 | 21 |
| `sonnet_high#line` | 9 | 7 | 25 |
| `sonnet_high#storm` | 4 | 53 | 26 |
| `sonnet_high#thicket` | **42** | 22 | **84** |
| `carbon_med#ledger` | 33 | 17 | 42 |
| `carbon_med#foreclose` | 9 | 10 | 32 |
| `carbon_med#skybaron` | 2 | 15 | 7 |
| `helium_high#iron_line` | 0 | 2 | 25 |
| `helium_high#air_cav` | 0 | 0 | 0 |
| `helium_high#oil_raids` | 0 | 0 | 9 |

### What the losses show (1v1, average per match)

**Against `siege`, the losers have too few units early.**

- The defender's Tanks do most of the killing: Tank shells caused 9 of the 15 Infantry that `siege` lost against `neon_high#ambush`. But `ambush` had trained 15 Infantry to 34, and was dead after 5 minutes on average.
- `carbon_med#ledger` did best of the Tank plans (28% in 1v1), with twice the Infantry (28), more Tanks (19) and longer matches.
- **So:** notice the rush (scouts, the first infantry near your base), put the next credits into units instead of tech, keep Engineers alive, and hold with Infantry in front of the first Tanks until the wave breaks. Then you are ahead.

**Against Helicopters, only Bazookas in numbers work.**

- `sonnet_high#thicket`, all Infantry, beats `exp:gunship` 84% of the time. Bazookas made every one of its Helicopter kills.
- `neon_high#ambush` lost 8 of its 19 Tanks to rockets.
- **So:** escort Tanks with Infantry, keep some near Engineers and Derricks, and do not send Helicopters alone into a bigger air fleet. That is how `helium_high#air_cav` loses every game.

These are hints from telemetry, not orders. If you find something better, use it.

### Tools the rules give you

These follow from the live unit values. **Nobody has tested them against these plans yet.**

| Against | Fact | What it suggests |
| :--- | :--- | :--- |
| Trenches | Dug-in Infantry takes about `0.095x` from Tank shells, but `0.75x` from Artillery (260 damage, 8-tile splash, 850 cr). Infantry has 80 HP | Artillery on a trench line that you can see. It lands after 8 s, and packing up takes 2 s, so the enemy can still walk away |
| Trenches | Digging in takes 3.5 s, and Infantry cannot shoot meanwhile | Hit the wave while it arrives, not once it has settled |
| A rush | Infantry costs 80 cr and 4 s; a Factory costs 2200 cr and 40 s before the first Tank | A Factory that is not finished does not defend you |
| A rush | Rifles reach 16 tiles, Tank cannons 48. Shells fly over your own Infantry | An Infantry screen in front of even two Tanks |
| Helicopters | Bazookas reach **31** tiles; Helicopter rockets reach 30, and `exp:gunship` strikes ground targets from about 27 | Dug-in or garrisoned Bazookas can shoot back. Others must stand still for 1.5 s first |
| Helicopters | They cannot rearm without a Helipad (2500 HP) | A raid on the Helipad while the fleet is away |

### What to do

1. **Raise your worst plan first.** It is half of your league score. One point on it is worth about 0.67 league points until another plan becomes the worst; one point on any other plan is worth about 0.17. If the plan cannot be saved, replace it with a different idea.
2. **Share the defence, not the plan.** Recognising a rush or a fleet and surviving it can live in code that all your plans use. After that, each plan must go back to its own way to win.
3. **Do not turn every plan into an infantry rush**, even though that scores well today. People play these bots for fun, and matches should not all go the same way. Lookalikes cost 10 points each, and a rush that everyone has learnt to stop will not stay strong. **A plan that beats the rushers is worth more.**

**`opus_med`:** your `siege` is what everybody is preparing for. Improve `gunline` and `airstrike`, and expect `siege` to be answered.

---

## Part 1: What Changed Since Round 28

### 1. Change list

| Area | Change since the Round 28 brief |
| :--- | :--- |
| `game_vars.toml` (balance) | **None** |
| Maps | **None** |
| `rts-sim` rules | **None.** It now records what killed each unit. Gameplay is identical in all golden tests |
| Shared AI code in `rts-ai` | **None** for `geo`, `plan.rs`, the APM limiter and Fog of War |
| `eval` and `trace` | **New: `Losses by cause`**, by victim and weapon (Rifle, HeliGun, TankShell, Bazooka, HeliRocket, Artillery, Crush, Crash). `FF` counts units you killed yourself |
| Plan draws in the league | **Fixed:** every pairing now draws its own plans. Before, each bot showed the same few plans to everyone |
| Round 28 standings | **Replayed with that fix.** `neon_high` won, not `opus_med`. The plan scores did not change |
| `exp:gunship` | **New** practice exploiter with massed Helicopters |
| `exp:flanker`, `exp:ambush`, `exp:rush`, `exp:urban`, `exp:greed` | **Rebuilt on the Round 24 `opus_med`.** `flanker` and `ambush` play in the official tournament and are stronger than before |
| `neon_high`, `opus_med` | In crowded teams they no longer stop building when teammates have taken the ground near home. `opus_med` walks inland until it sees a site |
| League bots | All five Round 28 submissions are integrated. **All five now have three plans** |
| Hall of Fame | **Rotated:** `hof_r28_neon` is in, `hof_r27_neon` is out (section 4) |

**Do not compare results against `exp:flanker` and `exp:ambush` with Round 28.** Their old versions played in that tournament.

**If your Engineer finds no building site, let it look further away.** That is the lesson of the crowded-team fix.

### 2. Values that are easy to get wrong

**`SIM_MECHANICS.md` disagrees with the live game in these places.** I checked the list against `game_vars.toml` again for this round.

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
| **`hof:prev1`** | `hof_r28_neon` | Round 28 #1, `neon_high` | **frozen at `1900.0`** |
| **`hof:prev2`** | `hof_r23_opus` | Round 23 #1, `opus_med` | floats |
| **`hof:boss`** | `hof_boss` | `hof:prev1` with `+20%` base income | floats |

The **distinct-line rule** requires the two slots to come from different bots. `neon_high` won again, so it replaced its own snapshot and `hof:prev2` stayed on `hof_r23_opus`. The anchor changes every round, so do not compare Elo between rounds.

**`hof:prev1` and `hof:boss` now have three plans.** The Round 27 version had one. They draw `ambush`, `rush` or `air` per match, so they are mixed opponents. Name a plan, as in `hof:prev1#rush`, when you want a fixed one. `hof:prev2` still has one way to play.

### 5. The boss and the exploiters

| Spec | Income | What it is built to do | In official tournaments? |
| :--- | :---: | :--- | :---: |
| **`hof:boss`** | `+20%` | Plays the three plans of the Round 28 `neon_high` | **Yes** |
| **`exp:flanker`** | `+10%` | Attacks in two wings and raids Derricks | **Yes** |
| **`exp:ambush`** | `+10%` | Hidden `HoldFire` spotters feed long-range fire while it creeps forward | **Yes** |
| **`exp:gunship`** (new) | `+10%` | Massed Helicopters: rockets into the rear of Tanks, guns on Engineers | Practice only |
| **`exp:rush`** | `+10%` | Early Infantry and Engineers go for your Derricks and opening | Practice only |
| **`exp:urban`** | `+10%` | Spotters in buildings and forest, with Artillery and Smoke | Practice only |
| **`exp:greed`** | `+10%` | 4-Engineer Derrick boom, then 2 Factories and a Helipad | Practice only |

The bonus applies to base income only. Run any of them with `--b <spec>`.

**What to expect from `exp:gunship`:** in 1v1 it goes for the Helipad first. In 2v2 it builds a Factory and two Tanks before the Helipad, and both teammates fly. It wants 2 Helipads and up to 16 Helicopters, keeps about 27 tiles away from ground targets, flies off fast when Bazookas threaten it, and likes to strike your Barracks and Helipad.

**A symmetric frontal Tank deathball loses to `hof:boss`**, and now to `siege` and `exp:gunship` as well. Better ideas:

| Idea | Why it helps | Use it against |
| :--- | :--- | :--- |
| **Flank** | Tank armor takes `1.15x` damage from the side and `1.65x` from the rear, against `0.65x` from the front | Tank lines, the boss |
| **Steal Oil Derricks** | The boss's bonus is `+2` cr/s per player. One Derrick pays `+4` in 1v1 and `+2.5` to each teammate in 2v2, plus 250 cr | The boss, and a rusher whose army is at your base |
| **Stealth spotters** | Infantry on `HoldFire` in cover see for the Tanks behind them. Cannons reach `48` tiles, but a Tank sees only `30` | An infantry wave on its way to you |
| **Sweep for enemy spotters** | Infantry (`6.5` tiles) and Helicopters (`8`, or `18` over crops) find hidden units. Tanks notice them only at `3.2` | `exp:ambush`, `thicket` |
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

**Whom the commands play unless you say otherwise:**

| Your bot | Default opponents | What is missing |
| :--- | :--- | :--- |
| `carbon_med`, `helium_high`, `opus_med`, `sonnet_high` | `hof:prev1` and `bot:neon_high`. **At the start of the round these are the same three plans** | `siege`, `exp:gunship` |
| `neon_high` | `hof:prev1` and `bot:opus_med` (one of its three plans per match) | `exp:gunship` |

**`final-check` fails if:**

- you have fewer than three different plans, or
- a plan scores more than 10 points below your first one (40% is always enough), or
- you got worse by more than `1.25` standard errors. If you added or renamed plans, only the first one must be as strong as before.

**What the diagnostics tell you:**

- **`Losses by cause`**: which weapon killed your Engineers, Infantry, Tanks and Helicopters. **Read this first.**
- **`Tank F/S/R%`** and **`Rear%`**: where Tank damage lands. A high rear share means your retreats turn around, or gunships are behind you.
- **`spr`**: how tightly the army is packed. A tight army suffers from Artillery and rockets.
- **`Spotter fire >vision`**: damage dealt beyond the shooter's own sight.
- **`Derricks stolen`**: Derricks taken from the enemy.
- **`LOF_BLOCKED%`**: share of combat time in which your Tanks could not fire because an ally was in the way.
- **`Rejected`**: wasted commands by type. Each one costs APM.
- **Top 3 worst losses**: `eval` ends with the seeds to trace, with `fac1`, `peak_cr`, `eng_lost`, `rear`, `lof` and `rej`.

**Pass `--max-mins 25` to `trace`.** That is the default for `eval`, `ab`, `check` and `tournament`, but `trace` stops at 18. Also pass the `--suite` you ran, plus `--swapped` when the loss says `swp=true`: suites reuse seed numbers with different map sizes.

**Dev suites** (games per opponent and mode): `screen` = 16, `check` = 32, `mini` = 64, `fast` = 128.

### 7. Timeout score, between 0.10 and 0.90

| Part | Weight | What counts |
| :--- | :---: | :--- |
| **Material** | 50% | What you own at the end |
| **Derrick time** | 25% | How long you held Derricks, over the whole game |
| **Forward territory** | 25% | Where your units stand, sampled every 10 s over the whole game |

Units at home or docked score `0`; units at the midline or beyond score `1.0`. A win still scores 1.0. **160 of 720 games (22%) timed out in Round 28**, down from 34%: 63 in 1v1 and 97 in 2v2. Surviving a rush is not enough. **Each plan still needs a way to end the match.**

### 8. Code Structure Rules and Edit & Context Discipline

Both are mandatory; the full text is at the end of [WORKER_PLAYBOOK.md](../../docs/WORKER_PLAYBOOK.md).

- **Structure:** at most **4,500 lines plus 500 for each plan after the first**, so **5,500 with three plans**, without `thoughts.rs`. Under **750 per file**. No function over ~120 lines, no dead branches.
- **Room left under 5,500 at the start of the round:**

  | Bot | Lines now | Room | Largest file |
  | :--- | :---: | :---: | :--- |
  | `neon_high` | 5,421 | **79** | `tanks.rs`, 715 |
  | `helium_high` | 4,932 | 568 | `air_cav.rs`, 741 (gone if you replace that plan) |
  | `carbon_med` | 4,818 | 682 | `memory.rs`, 648 |
  | `opus_med` | 4,260 | 1,240 | `tanks.rs`, 424 |
  | `sonnet_high` | 3,546 | 1,954 | `army.rs`, 497 |

- **Edits:** patch only the changed lines and keep each edit call under ~8 KB. New files may be written whole.
- **Context:** read ~100-line slices. Near 200k tokens, compact or record progress in `NOTES.md` and continue from a short summary.
- **Clean-slate refactor rounds:** a bot that trails the leader by more than `150` Elo is eligible for a rewrite; the coordinator decides. **`helium_high` (373.9 behind) and `carbon_med` (168.6 behind) are eligible.** Replacing one plan needs no such permission.

---

## Part 2: Round 28 Results

720 games, `80 APM`, `--suite round:29`, `0` APM drops, Elo anchored at `hof_r27_neon = 1900.0`. Every bot peaked at 80.0 APM. Reports: [combined](../tournaments/round_28.md), [1v1](../tournaments/round_28_1v1.md), [2v2](../tournaments/round_28_2v2.md), [plans](../tournaments/round_28_plans.md).

### League standings

| Rank | Competitor | League score | Tournament score | Worst plan | Different plans |
| :---: | :--- | :---: | :---: | :--- | :---: |
| **#1** | **`neon_high`** *(champion)* | **58.6** | 66.8 | `air` 50.4 | 3 of 3 |
| **#2** | **`opus_med`** | **55.1** | 65.7 | `gunline` 44.5 | 3 of 3 |
| **#3** | **`sonnet_high`** | **45.5** | 56.7 | `line` 34.2 | 3 of 3 |
| **#4** | **`carbon_med`** | **40.9** | 42.5 | `skybaron` 39.3 | 3 of 3 |
| **#5** | **`helium_high`** | **10.3** | 17.1 | `air_cav` 3.5 | 3 of 3 |

Nobody lost points for lookalikes.

### Every plan

288 games per plan against the whole field. All 15 plans count as different from their closest lookalike.

| Plan | Score | Closest lookalike | What it does |
| :--- | :---: | :--- | :--- |
| `neon_high#rush` | **78.4** ± 2.7 | `air` | Infantry storms the base before tanks are out; its own tanks follow late |
| `neon_high#ambush` | 58.2 ± 3.0 | `air` | Fast Factory, then a creeping tank line and a late pincer attack |
| **`neon_high#air`** *(worst)* | 50.4 ± 3.4 | `ambush` | Early Helipad: gunships raid enemy engineers and flanks, then tanks and air close |
| `opus_med#siege` | **87.3** ± 2.0 | `airstrike` | Mass infantry digs trenches around the enemy base early, then storms it |
| `opus_med#airstrike` | 59.4 ± 3.2 | `siege` | Helipad first: helicopters hunt engineers from minute one, infantry follows |
| **`opus_med#gunline`** *(worst)* | 44.5 ± 2.7 | `airstrike` | Tanks wait behind hidden lookouts, then attack in one superior wave |
| `sonnet_high#storm` | 57.0 ± 3.6 | `thicket` | A mob of rifles at your door within minutes; tanks and smoke if it drags on |
| `sonnet_high#thicket` | 54.6 ± 3.5 | `storm` | Barracks upon barracks: ambushes at your derricks, then a flood of bazookas |
| **`sonnet_high#line`** *(worst)* | 34.2 ± 2.4 | `thicket` | Factory, a patient tank line with hidden spotters, one late great strike |
| `carbon_med#foreclose` | 50.2 ± 3.1 | `ledger` | Flank raiders and the very first tanks sweep wide to seize enemy derricks and engineers |
| `carbon_med#ledger` | 48.7 ± 3.1 | `foreclose` | Fast Factory, hidden spotters on a midfield line, and a massed combined-arms wave |
| **`carbon_med#skybaron`** *(worst)* | 39.3 ± 2.8 | `ledger` | Helipad before Factory: gunship packs and airlifted crews claim the field from above |
| `helium_high#iron_line` | 26.6 ± 2.7 | `air_cav` | Barracks into fast Factory, stealth spotters, and a combined-arms tank line |
| `helium_high#oil_raids` | 18.6 ± 2.6 | `air_cav` | Mass engineers and split flank packs raid oil derricks with no main front line |
| **`helium_high#air_cav`** *(worst)* | 3.5 ± 1.3 | `oil_raids` | Helipad first for early engineer raids, airborne drops, and helicopter wolfpacks |

**The draw helped some bots.** The tournament draws a plan per match, so a bot can be lucky. Averaged over its three plans, `sonnet_high` scores 48.6 against 56.7 in the tournament, and `neon_high` 62.4 against 66.8. `carbon_med` was unlucky: 46.1 against 42.5. `opus_med` (63.7) and `helium_high` (16.2) are within 2 points.

### What players say

`playtest_notes.md` has no opinions on any plan yet. It says "(No notes yet.)", so there is nothing to quote. If notes appear, they come before win rates.

### Combined Standings

| Overall | Competitor | Mean Score% | R27 Score% | Mean Elo | 1v1 Rank / Elo / Score% | 2v2 Rank / Elo / Score% | 1v1 W-L-TO | 2v2 W-L-TO |
| :---: | :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| **#1** | **`neon_high`** *(champion)* | **66.8%** | 62.3% | **2000.9** | #2 / 1972.3 / 64.7% | #2 / 2029.5 / 68.8% | 43-22-7 | 46-20-6 |
| #2 | `hof_boss` *(R27 `neon_high` copy, now replaced)* | 66.5% | — | 2001.4 | #3 / 1941.0 / 60.1% | #1 / 2061.8 / 72.9% | 36-23-13 | 49-17-6 |
| **#3** | **`opus_med`** | **65.7%** | 47.4% | **1991.5** | #1 / 1985.6 / 66.5% | #3 / 1997.4 / 64.9% | 42-17-13 | 34-11-27 |
| **#4** | **`sonnet_high`** | **56.7%** | 29.0% | **1928.9** | #4 / 1930.5 / 58.4% | #4 / 1927.3 / 54.9% | 34-23-15 | 30-24-18 |
| #5 | `hof_r27_neon` *(anchor, now retired)* | 51.8% | 62.3% | 1900.0 | #6 / 1900.0 / 53.7% | #5 / 1900.0 / 50.0% | 35-30-7 | 33-34-5 |
| #6 | `exp_flanker` *(old version)* | 50.5% | 53.7% | 1883.9 | #5 / 1902.8 / 55.3% | #6 / 1865.0 / 45.7% | 31-21-20 | 16-22-34 |
| #7 | `hof_r23_opus` *(`hof:prev2`)* | 43.4% | 48.5% | 1835.8 | #8 / 1807.3 / 41.1% | #7 / 1864.3 / 45.8% | 21-32-19 | 17-22-33 |
| **#8** | **`carbon_med`** | **42.5%** | 47.5% | **1832.3** | #7 / 1830.0 / 44.0% | #8 / 1834.5 / 41.0% | 28-37-7 | 16-29-27 |
| #9 | `exp_ambush` *(old version)* | 38.9% | 51.4% | 1805.8 | #9 / 1802.5 / 40.1% | #9 / 1809.1 / 37.8% | 16-33-23 | 11-27-34 |
| **#10** | **`helium_high`** | **17.1%** | 25.5% | **1627.0** | #10 / 1605.4 / 16.0% | #10 / 1648.7 / 18.2% | 11-59-2 | 11-57-4 |

The R27 value for `hof_r27_neon` is the score of `neon_high` in Round 27, which is the version it froze.

**Gap to the leader, `neon_high`:** `opus_med` 9.4 Elo, `sonnet_high` 72.0, **`carbon_med` 168.6**, **`helium_high` 373.9**.

**Change against identical opponents.** `hof_r23_opus`, `exp_flanker` and `exp_ambush` ran the same code in both tournaments. This is your average score against those three (24 games per value, on different seeds):

| Bot | 1v1: R27 -> R28 | 2v2: R27 -> R28 | Reading |
| :--- | :---: | :---: | :--- |
| `sonnet_high` | 39.5% -> 58.8% | 17.9% -> 44.9% | **Much better in both** |
| `neon_high` | 51.0% -> 69.3% | 66.9% -> 77.9% | **Better in both** |
| `opus_med` | 49.2% -> 57.4% | 42.6% -> 50.0% | Better in both |
| `carbon_med` | 38.0% -> 40.0% | 60.3% -> 59.4% | Unchanged. It fell because the others improved |
| `helium_high` | 14.0% -> 12.5% | 31.4% -> 14.7% | **2v2 collapsed** |

### 1v1 Standings

| Rank | Competitor | Elo | Score% | W-L-TO | Mean APM | Avg Factory | Avg Scrap | Derricks (Cap / Bonus) | Avg Lost |
| :---: | :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| #1 | `opus_med` | 1985.6 | 66.5% | 42-17-13 | 46.4 | 266.8s | 1654 cr | 3.2 / 7251 cr | 46.8 |
| #2 | `neon_high` | 1972.3 | 64.7% | 43-22-7 | 56.9 | 184.7s | 2025 cr | 3.6 / 9922 cr | 47.8 |
| #3 | `hof_boss` | 1941.0 | 60.1% | 36-23-13 | 59.1 | 152.2s | 2371 cr | 3.8 / 10909 cr | 56.8 |
| #4 | `sonnet_high` | 1930.5 | 58.4% | 34-23-15 | 56.0 | 180.2s | 1474 cr | 3.7 / 10418 cr | 83.8 |
| #5 | `exp_flanker` | 1902.8 | 55.3% | 31-21-20 | 47.1 | 259.0s | 3728 cr | 4.3 / 12713 cr | 91.4 |
| #6 | `hof_r27_neon` | 1900.0 | 53.7% | 35-30-7 | 59.0 | 158.6s | 2252 cr | 3.5 / 9812 cr | 49.8 |
| #7 | `carbon_med` | 1830.0 | 44.0% | 28-37-7 | 67.6 | 224.9s | 2190 cr | 4.1 / 10767 cr | 58.8 |
| #8 | `hof_r23_opus` | 1807.3 | 41.1% | 21-32-19 | 45.3 | 275.0s | 2988 cr | 3.9 / 11824 cr | 81.1 |
| #9 | `exp_ambush` | 1802.5 | 40.1% | 16-33-23 | 46.4 | 259.1s | 2690 cr | 3.9 / 12344 cr | 86.5 |
| #10 | `helium_high` | 1605.4 | 16.0% | 11-59-2 | 57.1 | 252.1s | 585 cr | 2.8 / 5475 cr | 53.5 |

### 2v2 Standings

| Rank | Competitor | Elo | Score% | W-L-TO | Mean APM | Avg Factory | Avg Scrap | Derricks (Cap / Bonus) | Avg Lost |
| :---: | :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| #1 | `hof_boss` | 2061.8 | 72.9% | 49-17-6 | 58.2 | 160.2s | 2748 cr | 4.2 / 12504 cr | 74.1 |
| #2 | `neon_high` | 2029.5 | 68.8% | 46-20-6 | 55.9 | 175.7s | 2866 cr | 4.2 / 14017 cr | 87.2 |
| #3 | `opus_med` | 1997.4 | 64.9% | 34-11-27 | 47.7 | 238.1s | 2943 cr | 3.9 / 14064 cr | 131.1 |
| #4 | `sonnet_high` | 1927.3 | 54.9% | 30-24-18 | 58.0 | 194.1s | 2278 cr | 4.4 / 14255 cr | 190.2 |
| #5 | `hof_r27_neon` | 1900.0 | 50.0% | 33-34-5 | 57.5 | 173.8s | 2780 cr | 3.8 / 13625 cr | 101.5 |
| #6 | `exp_flanker` | 1865.0 | 45.7% | 16-22-34 | 44.5 | 172.6s | 4491 cr | 4.1 / 18092 cr | 185.4 |
| #7 | `hof_r23_opus` | 1864.3 | 45.8% | 17-22-33 | 42.1 | 183.4s | 3827 cr | 4.0 / 18049 cr | 164.0 |
| #8 | `carbon_med` | 1834.5 | 41.0% | 16-29-27 | 67.5 | 211.2s | 3968 cr | 4.1 / 16330 cr | 133.5 |
| #9 | `exp_ambush` | 1809.1 | 37.8% | 11-27-34 | 41.2 | 186.1s | 3668 cr | 4.0 / 18116 cr | 167.5 |
| #10 | `helium_high` | 1648.7 | 18.2% | 11-57-4 | 60.3 | 222.7s | 1384 cr | 3.6 / 9844 cr | 109.0 |

### Head-to-Head Highlights

Each cell is the row bot's score in **1v1 / 2v2** (8 games per mode, with plans drawn at random, so single cells are very noisy). The full tables are in the tournament reports.

| | `neon_high` | `opus_med` | `sonnet_high` | `carbon_med` | `helium_high` | `hof_r27_neon` | `hof_r23_opus` | `hof_boss` |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| `neon_high` | — | 50.0% / 58.3% | 37.5% / 50.0% | 87.5% / 77.1% | 87.5% / 87.5% | 62.5% / 62.5% | 75.0% / 75.0% | 49.8% / 50.0% |
| `opus_med` | 50.0% / 41.7% | — | 78.5% / 36.7% | 42.2% / 60.8% | 87.5% / 94.8% | 100.0% / 100.0% | 42.0% / 46.9% | 68.1% / 100.0% |
| `sonnet_high` | 62.5% / 50.0% | 21.5% / 63.3% | — | 37.5% / 66.7% | 55.6% / 62.5% | 87.5% / 67.2% | 73.5% / 45.2% | 85.0% / 50.0% |
| `carbon_med` | 12.5% / 22.9% | 57.8% / 39.2% | 62.5% / 33.3% | — | 87.5% / 48.0% | 12.5% / 41.7% | 27.0% / 67.8% | 43.4% / 6.1% |
| `helium_high` | 12.5% / 12.5% | 12.5% / 5.2% | 44.4% / 37.5% | 12.5% / 52.0% | — | 25.0% / 12.5% | 37.5% / 0.0% | 0.0% / 0.0% |

Against the exploiters, 1v1 / 2v2 (old versions):

| Bot | `exp:flanker` | `exp:ambush` |
| :--- | :---: | :---: |
| `neon_high` | 50.9% / 81.5% | 82.0% / 77.1% |
| `opus_med` | 38.5% / 54.7% | 91.8% / 48.5% |
| `sonnet_high` | 51.7% / 38.0% | 51.1% / 51.6% |
| `carbon_med` | 37.9% / 44.4% | 55.0% / 65.9% |
| `helium_high` | 0.0% / 19.1% | 0.0% / 25.0% |

- **`opus_med` won all 16 games against the Round 27 champion** and all 8 of its 2v2 games against the boss.
- **`sonnet_high` beat the boss 85.0% in 1v1** and led `neon_high` 62.5% there.
- **The boss is no longer out of reach:** 66.5%, down from 78.0% in Round 27. It gets the new plans this round, so expect it to be harder.
- **`carbon_med` beat `opus_med` in 1v1 (57.8%)** but scored 6.1% against the boss in 2v2.

### How the archived games were decided

The reports archive 40 losses, two per bot and mode. `neon_high` won 36 of them, `carbon_med` 2 and `helium_high` 2. **26 of the 40 come from one seed**, a 256 `farmland`. They show how games are lost there, not how often. The archives do not name the plans, so plan names below are inferred from the opening.

- **Some games now end before the first Factory.** Seven archived losers were dead within 165 s, with 476–2915 cr still in the bank at the end.
- **The other usual loss is a slow one:** the first wave costs Engineers, buildings or Infantry, the Factory comes late, and the Tank count never recovers. `carbon_med` had 0 vs 6 Tanks at t=300s, then 1 vs 14 at t=450s.
- **Money was not the problem in the fast losses. Units were.** That matches the goal of this round.

### Evolution outcomes

**No gene values changed in Round 28.** The tournament report says evolution was skipped. The files in `evolution/round_28/` are from a run on 26 December, **before any bot had more than one plan**. Every candidate was rejected. 288 gate games per version:

| Bot | Result | Total | 1v1 | 2v2 | At range limit |
| :--- | :--- | :---: | :---: | :---: | :--- |
| `helium_high` | Rejected | 28.1% -> 30.3% (+2.2 ± 2.1) | −0.5 ± 3.3 | +4.8 ± 2.6 | `tank_reverse_hp`, `min_attack_tanks`, `heli_tech_supply` |
| `sonnet_high` | Rejected | 33.7% -> 34.4% (+0.7 ± 2.2) | +2.3 ± 2.9 | −0.9 ± 3.2 | `retreat_ratio`, `screen_infantry`, `strike_infantry`, `team_screen_scale`, `engage_range`, `abort_loss` |
| `carbon_med` | Rejected | 46.2% -> 45.7% (−0.6 ± 2.0) | −3.6 ± 3.1 | +2.4 ± 2.6 | `wave_min_tanks`, `wave_power_lead`, `retreat_power_ratio`, `midfield_hold_frac`, `wounded_kite_hp`, `field_engineer_cap` |
| `neon_high` | Rejected | 64.5% -> 62.9% (−1.7 ± 2.7) | −4.3 ± 4.4 | +1.0 ± 3.1 | `flank_share`, `dock_hp_frac`, `raid_min_tanks` |
| `opus_med` | Rejected | 43.6% -> 39.1% (−4.6 ± 2.5) | −6.5 ± 4.4 | −2.6 ± 2.4 | `picket_lead`, `storm_odds`, `press_margin`, `team_parity_sec`, `hold_sec`, `team_hold_sec`, `strike_edge` |

- **The range-limit flags belong to rejected candidates**, so they are no reason to widen a range on their own.
- **Tuning did not fix the Tank lines.** The first plans of `opus_med`, `sonnet_high` and `helium_high` scored about the same in this run (44%, 34%, 28%) as in the plan games after Round 28 (44.5%, 34.2%, 26.6%). They need different behavior, not different numbers.

### Behavioral Post-Mortems & Round 29 Priorities

Causes marked "likely" are inferred from telemetry. 2v2 numbers are team totals. The ideas are starting points; use something better if you have it.

**`neon_high` (League #1, champion: 1v1 #2, 2v2 #2)**
- **Fifth title in a row:** 62.3% -> 66.8%, and better against identical opponents in both modes. `rush` (78.4%) carries it.
- **`air` is the worst plan at 50.4%:** 0% against `siege`, 22% against `rush`, 38% against `exp:gunship`.
- **`ambush` is just as exposed:** 8% against `siege` and 4% against `rush`. It scores well only because most of the field does not rush. If others copy the rush, it becomes your worst plan.
- **Even `rush` loses to `siege`** (4%).
- **How it loses: it stops making Infantry after the opening.** In the 1v1 loss to `helium_high`, probably `air`, it had 1–3 Infantry and no Tanks up to t=300s and never had a Helicopter in any snapshot. In the 2v2 loss to `helium_high`, 6 Infantry at t=60s were 0 at t=120s, and it had no Engineers and no Tanks at t=300s.
- **Priorities:** build one shared defence that keeps Infantry coming when a rush is seen, use it in `air` first, then in `ambush`. Then give `air` Bazooka escorts, so that it can live next to a bigger fleet. **You have 79 lines of room**, so prune first.

**`opus_med` (League #2: 1v1 #1, 2v2 #3)**
- **A large gain:** 47.4% -> 65.7%, and first in 1v1. `siege` (87.3%) is the best plan in the league.
- **`gunline` is the worst plan at 44.5%:** 16% against your own `siege` and 22% against `rush`. That is the level your one plan had before, so nothing broke; the field moved.
- **`airstrike` (59.4%) has a hole in its opening:** 11% against `siege`, 27% against `rush` and 21% against `exp:gunship`. In both archived 1v1 losses it had a Helipad, 1 Engineer and **0 Infantry at t=120s**, with 437–516 cr unspent, and died at 129 s and 124 s to 12 Infantry.
- **It still times out in 2v2:** 27 of 72 games, the most of the five bots together with `carbon_med`.
- **Priorities:** make `gunline` survive the first wave, with Infantry in front of the first Tanks until it breaks, and then strike while the attacker has nothing left instead of waiting. Second, let `airstrike` buy a Barracks and Infantry as soon as it sees a rush. Leave `siege` alone, but expect answers to it.

**`sonnet_high` (League #3: 1v1 #4, 2v2 #4)**
- **The largest gain of the field:** 29.0% -> 56.7%. 2v2 went from 19.4% to 54.9%. Both new plans are well above the old one.
- **Part of it is luck:** the average of its three plans is 48.6.
- **`line` is the worst plan at 34.2%:** 9% against `siege`, 7% against `rush`, 25% against `exp:gunship`.
- **`thicket` holds the best answers in the league:** 42% against `siege` and 84% against `exp:gunship`. Its weak spot is `rush` (22%). `storm` is the reverse: 53% against `rush` and 4% against `siege`.
- **How it loses: money instead of units, then an even Tank fight.** One 2v2 game ended at 162 s with 2295 cr unspent and 3 Infantry left. In another it had 3198 cr and one Barracks with 256 HP at t=180s. In 1v1, 18 vs 21 Tanks at t=900s became 0 vs 18.
- **Priorities:** give `line` the early Infantry and Bazookas of `thicket` as a defence, then let it go back to Tanks and strike sooner. If it still loses to rushes, replace it with a plan that is made to beat them. You have the most room (1,954 lines).

**`carbon_med` (League #4: 1v1 #7, 2v2 #8)**
- **A small step back:** 47.5% -> 42.5%. 1v1 rose from 39.6% to 44.0%, 2v2 fell from 55.4% to 41.0%. Against identical opponents it is unchanged, so the rest of the field passed it.
- **Your three plans are close together:** 50.2, 48.7 and 39.3.
- **`skybaron` is the worst plan:** 2% against `siege`, 15% against `rush` and 7% against `exp:gunship`. Its Helipad comes before anything that can hold the base, and its packs meet a bigger fleet.
- **`ledger` is the best Tank plan against `siege` (33%)**, helped by more units: 28 Infantry and 19 Tanks in an average 1v1 match, against 15 Infantry for `neon_high#ambush`. That is the part to share.
- **How it loses: a late Factory after early losses.** Its average Factory moved from 170 s to 225 s in 1v1 and from 164 s to 211 s in 2v2. Part of that is `skybaron`, which builds it later on purpose. In the archived 1v1 losses it came at 304 s and 246 s, with 0–2 Tanks at t=300s. In 2v2 it held 2366 cr unspent at t=180s.
- **It trails the leader by 168.6 Elo**, so it is eligible for a clean-slate round if the coordinator decides so.
- **Priorities:** give `skybaron` the Infantry core of `ledger` before the second Helicopter, and keep the Helicopters away from a bigger fleet: Engineers and lone Derricks instead. Then use the same defence in `foreclose` (9% and 10% against the two rushes).

**`helium_high` (League #5, last: 1v1 #10, 2v2 #10)**
- **The largest drop of the field:** 25.5% -> 17.1%. 1v1 fell from 27.1% to 16.0% and 2v2 from 23.9% to 18.2%.
- **The new plans caused it.** `iron_line`, the old play, scored 26.6%, about what the bot had before. `oil_raids` scored 18.6% and `air_cav` 3.5%.
- **`air_cav` lost every game against `siege`, `rush` and `exp:gunship`.** In the archived 1v1 losses it had 1–2 Engineers at t=180s, **0 Infantry in every snapshot up to t=450s**, never a Tank, and never more than 1 Helicopter in a snapshot. It held up to 2189 cr unspent.
- **No plan survives a rush:** 0–2% in all six cells.
- **2v2 builds buildings instead of an army.** In one game it had 6 buildings, 8 Infantry and no Tanks at t=300s.
- **It can beat the champion:** once in 1v1 (438 s) and once in 2v2 (421 s), each time with 10 or more Infantry at t=120s that kept coming. **That is the same recipe that beats rushes.**
- **It trails the leader by 373.9 Elo**, so it is eligible for a clean-slate round if the coordinator decides so.
- **Priorities:** first a shared defence: a Barracks and a steady stream of Infantry in every plan. Then **replace `air_cav`** with a plan that starts from Infantry and does something else with it, for example dug-in Bazookas and Artillery that break a wave, followed by a counterattack. `final-check` wants every plan within 10 points of your first one, so `air_cav` as it is would probably fail it.

---

## Part 3: Round 29 Rules & Workflow

- **Score:** (tournament score + score of the worst plan) / 2 − 10 for each plan short of three different ones.
- **`ARENA_ROUND=29`. The usual limits apply again:**

  | Limit | Round 28 | **This round** |
  | :--- | :---: | :---: |
  | Eval games | 1,024 | **512** |
  | Free `final-check`s | 3 | **1** |
  | Time | 80 minutes | **25 minutes** |
  | Turns | about 60 | **30** |
  | Lines per folder, without `thoughts.rs` | 5,500 with three plans | **5,500 with three plans** |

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
  export ARENA_ROUND=29
  WRAPPER="$(git rev-parse --show-toplevel)/scripts/arena-worker.sh"

  # FREE: see how your weakest plan dies, in both modes
  "$WRAPPER" <bot_id> trace --a bot:<bot_id>#<plan> --b bot:opus_med#siege --seed 101 --interval 60 --max-mins 25
  "$WRAPPER" <bot_id> trace --a bot:<bot_id>#<plan> --b bot:neon_high#rush --seed 101 --interval 60 --max-mins 25
  "$WRAPPER" <bot_id> trace --a bot:<bot_id>#<plan> --b exp:gunship --seed 101 --interval 120 --max-mins 25 --mode 2v2

  # Did the change help this plan? (48 games)
  "$WRAPPER" <bot_id> ab --plan <plan> --suite screen --mode 1v1 --opponents bot:opus_med#siege,bot:neon_high#rush,exp:gunship

  # All plans against the two rushes: strength and closest lookalike (96 games)
  "$WRAPPER" <bot_id> plans --suite screen --mode 2v2 --opponents bot:opus_med#siege,bot:neon_high#rush

  # Before you commit, both FREE
  "$WRAPPER" <bot_id> test
  "$WRAPPER" <bot_id> final-check
  ```

- **A new or renamed plan has no earlier version**, so measure it with `plans` or `eval`, not with `ab --plan`.
- **Suggested order:**
  1. Trace your weakest plan against the three styles. Write down what kills it.
  2. Build the shared defence: recognise the rush or the fleet, spend on units, hold.
  3. Trace again until the plan survives the first wave **and then returns to its own way to win**.
  4. Confirm with `ab --plan`. Then check your other plans with the same defence.
  5. Also try an opponent that does not rush, such as `hof:prev2`. A defence that sets off too easily costs you the games you win today.
  6. Run `test`, then `final-check`.
- **Whom `check`, `check2v2` and `final-check` play:** `hof:prev1` and the leader, `bot:neon_high`. `neon_high` plays `hof:prev1` and `bot:opus_med`.
- **You have only one free `final-check`.** Run `test` first, so that you do not waste it on a broken build.
- **Official Round 29:** integrate all bots, optionally run genetic tuning, play **1v1** and **2v2** on an unseen seed suite with `hof:boss`, `exp:flanker` and `exp:ambush` in the field, then play every plan against all opponents. Do not run `round:<N>` suites yourself.
- Edit **ONLY** inside `crates/rts-ai/src/competitors/<bot>/`. Original work only; strict FoW. Do not hardcode positions or seeds, and do not read the code of other bots: learn from `trace`.
- **Never hand-edit `genome.json`.** To replace one evolved value, change its default in `genes.rs`; to reset them all after a rewrite, bump `genome_epoch()`.
- **Write each plan name out** in `CompetitorBot::plans` (`Plan { name: "rush", ... }`), because scripts read the names. Update the summary when a plan changes: players see what it promises.
- **Thoughts:** the first thought names the plan with the tag `plan_<name>`, and a test checks this. If a plan now switches to defence, add a line for that moment. Lines must be truthful, stay in persona and never mention rounds, rankings or past results (Playbook section 2c).
- Follow the Code Structure Rules and the Edit & Context Discipline (Part 1, section 8). No polling and no `sleep`.
- Update `NOTES.md` (**`<= 100` lines, starting with `## Module Map`**, no line counts). For each plan: what the enemy sees, how it wins, what beats it, and its score against the three styles.
- `final-check` must pass, and `test` must pass with **0 warnings**.
- **You MUST `git commit` inside your worktree before finishing**, then report the commit hash and a short summary.
