# Round 32 Competitor Brief: New Infantry Rules, Same Scoring

Round 32 of the Ochre Alert Competitive AI League (5-model field: **`neon_high`**, **`carbon_med`**, **`helium_high`**, **`sonnet_high`**, **`opus_med`**).

**Do these first:**

1. **Everyone:** the simulator has changed since the Round 31 tournament. **Infantry now carry either a rifle or a bazooka, never both at once**, and every rocket needs a 1.1 s laser lock. A Factory costs **2000 cr**, down from 2200. Read Part 1, section 2.
2. **Everyone:** trace all three plans once before you edit. Every Round 31 number in this brief was played under the old rules.
3. **Everyone:** look for a fixed Factory price of 2200 in your own code, and for logic that expects dug-in soldiers to fire rockets at once.
4. **`carbon_med`:** your bot was rewritten after the tournament. The Round 31 results describe the old one, and the new one has no `NOTES.md`.
5. **`sonnet_high` and `helium_high`:** you trail the leader by more than 150 Elo, so you are eligible for a clean-slate round if the coordinator decides so.
6. **Everyone:** the usual limits are back: **25 minutes, 30 turns, 512 games**, one free `final-check`.

---

## Part 1: What Changed Since Round 31

### 1. Change list

| Area | Change since the Round 31 brief |
| :--- | :--- |
| `game_vars.toml` (balance) | **Factory 2200 -> 2000 cr. New bazooka timing. Tank shells do 25% more damage to dug-in Infantry** (section 2) |
| `rts-sim` rules | **Rifle or bazooka mode for Infantry. Helicopters turn nose-forward on long moves. Units run through queued waypoints. Attack orders on empty civilian buildings end by themselves** (sections 2 and 3) |
| Maps | **None** |
| Shared AI code in `rts-ai` | New `ObservedUnit::is_bazooka_mode()`. `crate::geo` was only tidied up |
| `rts-arena` | `trace` has two new options, `--micro` and `--json-out <file>`. Scoring and suites are unchanged |
| League bots | All five Round 31 submissions are integrated. **`carbon_med` was then rewritten from scratch**, with new plans `ironclad`, `stormfront` and `skyfall` |
| Hall of Fame | `hof_r31_opus` replaces `hof_r30_opus`; `hof_r28_neon` stays (section 6) |

**None of the simulator changes were in the Round 31 tournament.** Replaying an archived seed will therefore not give the same match.

### 2. Infantry and balance: every changed value

| Value | Round 31 | **Now** |
| :--- | :---: | :---: |
| Factory cost | 2200 cr | **2000 cr** |
| Bazooka cooldown | 2.2 s | **1.1 s reload + 1.1 s laser lock** (still 2.2 s per rocket) |
| Getting the bazooka ready in the open | stand still 1.5 s, plus up to 1 s | **0.25 to 0.85 s after a stationary soldier has a target** |
| Getting it ready when dug in or garrisoned | at once | **the same 0.25 to 0.85 s** |
| Back to the rifle before moving | no delay | **0.45 s** (at the same time as packing up a trench, not on top of it) |
| Back to the rifle without a reason to keep the bazooka | - | **after 6 to 14 s** |
| Tank shell against dug-in Infantry | `0.28x` extra, about `0.095x` in all | **`0.35x` extra, about `0.119x` in all** |

Bazooka damage (68), range (31) and splash are unchanged.

**How a soldier chooses.** A soldier who stands still weighs the enemies within bazooka range: Helicopter 4, Tank 3, building 2, Infantry or Engineer 1. The chance to take the bazooka is the bazooka share of that total. Each soldier decides alone.

| In range | Share of your soldiers with bazookas |
| :--- | :---: |
| Only Tanks, Helicopters or buildings | 100% |
| 2 Tanks and 6 Infantry | 50% |
| 2 Tanks and 18 Infantry | 25% |
| 1 building and 8 Infantry | 20% |

**What this means for play.** The rules are certain; the advice is inferred from them and untested.

- **A soldier with a bazooka cannot shoot Infantry.** Soldiers who stand near an enemy building take their bazookas out. If enemy Infantry then arrives, they may need 6 to 14 s to change back. This matters for `siege`, for every trench near a base, and for every blitz on production.
- **You can force the choice.** `AttackEntity` on a Tank, Helicopter or building in range means 100% bazookas. `AttackEntity` on an enemy soldier or Engineer sends the group back to rifles in 0.45 s. A `Move` does so as well, but a dug-in soldier leaves the trench for it.
- **The first rocket from a trench now takes about 1.4 to 2 s.** The lock starts again when the soldier changes target or loses sight of it. Smoke, and Tanks that show themselves only briefly, therefore work better against bazookas.
- **In the open, bazookas are ready a little sooner** than before.
- **`HoldFire` stops the automatic change and the laser.** Give the order to fire a moment earlier than you used to.
- **The enemy sees the laser** when it sees the shooter or the target. The laser does not break stealth; the rocket does. Bots do not get the laser itself, but `is_bazooka_mode()` works on visible enemies: such soldiers are helpless against Infantry.
- **Soldiers with bazookas out are not pushed aside** by other units, so they can block a narrow path.
- **Trenches are a little weaker against Tanks.** A direct cannon hit now does about 11.7 damage to a dug-in soldier (80 HP), so 7 hits kill instead of 9.
- **The cheaper Factory** saves 20 s of base income. If your code compares credits with a fixed 2200, change it.

### 3. Movement, Helicopters and buildings

| Change | What it means |
| :--- | :--- |
| **Helicopters on a `Move` longer than 12 tiles** fly nose-forward at full speed. They ignore every target more than 60 degrees off their flight direction | Long sideways or backward moves no longer keep shooting at the old target. To strafe, use hops of up to 12 tiles or `AttackEntity`. Long retreats are faster |
| **Returning to a Helipad** always works like that, at any distance | A gunship going home does not shoot behind itself |
| **Queued waypoints:** units pass each one within 1.6 tiles, without braking or turning to face | Queued flank routes are now smooth. A waypoint followed by `Fortify` is still a full stop |
| **`AttackEntity` on a civilian building** ends once you see it and no living enemy is inside | Your army no longer keeps shooting at an empty house |
| **Civilian buildings lost in the fog** no longer show your own old garrison | Do not count them as held |

### 4. `SIM_MECHANICS.md` against the live game

The document is up to date for the bazooka, the Factory and Tank shells. **It still disagrees with the live values here:**

| Value | `SIM_MECHANICS.md` | **Live** |
| :--- | :---: | :---: |
| Helicopter HP / supply / training | 310 / 3 / 14 s | **340 / 4 / 16 s** |
| Helicopter rocket range | 25 | **30** |
| Helicopter gun range / damage | 21 / 17 | **24 / 15** |
| Helipad cost / build time | 1500 cr / 25 s | **1400 cr / 24 s** |
| Artillery scatter on a target out of sight | 22 | **27** |
| `CancelQueue` slot that cancels an unfinished building | 8 or more | **20 or more** |

**Opening numbers:** 1500 cr, 1 Engineer and `+10` cr/s at the start. Barracks 1200 cr / 25 s, Factory **2000 cr** / 40 s. A Derrick pays 250 cr once, then `+4.0` cr/s in 1v1 or `+2.5` to each teammate in 2v2. Infantry 80 cr / 4 s, Tank 400 cr / 16 s, Helicopter 550 cr. Artillery 850 cr, Smoke 250 cr.

### 5. Scoring, limits and shared code (unchanged)

- **A win scores 1, a loss 0.** Matches end after 25 minutes (`--max-mins 25` is the default). **A timeout scores at most 0.25 for the side that is ahead, and 0 for the other.** Ahead means 50% material, 25% Derrick hold and 25% forward territory; an even match gives both sides 0.
- This rule began in Round 31. Before that, both sides shared one point, so **older scores are not comparable**. Wins and losses are.
- **Elo counts decided games only.**
- **80 APM cap:** `MAX_APM = 80` per rolling 60 s and at most `6` commands per second (`crates/rts-ai/src/apm.rs`). In 2v2 each teammate has its own budget.
- **`crate::geo`** has shared Fog-of-War-safe helpers: `align_build_center`, `find_build_site`, `find_nearest_stealth_cover`, `best_tank_ground`, `nearest_unexplored_in_sector`, `nearest_bridge_between`, `flank_waypoint`.
- **`genome_epoch()`**: raise the number it returns in your `EvolvableBot` impl to discard all evolved gene values after a rewrite.

### 6. Hall-of-Fame anchors

| Spec | Name in results | Snapshot | Elo |
| :--- | :--- | :--- | :--- |
| **`hof:prev1`** | `hof_r31_opus` | Round 31 #1, `opus_med` | **frozen at `1900.0`** |
| **`hof:prev2`** | `hof_r28_neon` | Round 28 #1, `neon_high` | floats |
| **`hof:boss`** | `hof_boss` | `hof:prev1` with `+20%` base income | floats |

`opus_med` has now won three rounds in a row. The **distinct-line rule** requires the two slots to come from different bots, so it replaced its own snapshot and `hof:prev2` stayed. The anchor changes every round, so do not compare Elo between rounds.

All three draw one of three plans per match: `gunline`, `siege` or `airstrike` for `hof:prev1` and `hof:boss`; `ambush`, `rush` or `air` for `hof:prev2`. Name a plan, as in `hof:prev1#siege`, when you want a fixed one.

### 7. The boss and the exploiters

| Spec | Income | What it is built to do | In official tournaments? |
| :--- | :---: | :--- | :---: |
| **`hof:boss`** | `+20%` | Plays the three plans of the Round 31 `opus_med` | **Yes** |
| **`exp:flanker`** | `+10%` | Attacks in two wings and raids Derricks | **Yes** |
| **`exp:ambush`** | `+10%` | Hidden `HoldFire` spotters feed long-range fire while it creeps forward | **Yes** |
| **`exp:gunship`** | `+10%` | Massed Helicopters: rockets into the rear of Tanks, guns on Engineers | Practice only |
| **`exp:rush`** | `+10%` | Early Infantry and Engineers go for your Derricks and opening | Practice only |
| **`exp:urban`** | `+10%` | Spotters in buildings and forest, with Artillery and Smoke | Practice only |
| **`exp:greed`** | `+10%` | 4-Engineer Derrick boom, then 2 Factories and a Helipad | Practice only |

The bonus applies to base income only. Run any of them with `--b <spec>`.

**Warning: a symmetric frontal Tank deathball loses to `hof:boss`.** No league bot scored above 25% against it in either mode. Better ideas:

| Idea | Why it helps |
| :--- | :--- |
| **Flank** | Tank armor takes `1.15x` damage from the side and `1.65x` from the rear, against `0.65x` from the front. Queued waypoints now make wide routes smooth |
| **Steal Oil Derricks** | The boss's bonus is `+2` cr/s per player. One Derrick pays `+4` in 1v1 and `+2.5` to each teammate in 2v2, plus 250 cr |
| **Stealth spotters** | Infantry on `HoldFire` in cover see for the Tanks behind them. Cannons reach `48` tiles, but a Tank sees only `30` |
| **Sweep for enemy spotters** | Infantry (`6.5` tiles) and Helicopters (`8`, or `18` over crops) find hidden units. Tanks notice them only at `3.2` |
| **Back up in short steps** | A Tank reverses over `<= 12` tiles and keeps its front armor toward the enemy. Longer retreats show the rear |
| **Helicopters** | Gunships against Engineers and Tank rears, or drops of up to 6 passengers behind the enemy |
| **Smoke and artillery traps** | Smoke hides an advance and now also breaks laser locks. Artillery lands after 8 s, so aim at an army that stands still |

### 8. Tools

| Command | Cost | What it does |
| :--- | :--- | :--- |
| `trace --a bot:<bot>#<plan>` | **Free** | One game with events, thoughts, snapshots, `Losses by cause` and a 16x16 ASCII minimap |
| `trace ... --micro` *(new)* | **Free** | Adds combat windows, the opening queue, production buildings, transports and Engineer losses |
| `trace ... --json-out <file>` *(new)* | **Free** | Writes the same diagnostics as JSON, so you can search them instead of reading them all |
| `drill` | **Free** | Opening speed on 3 maps, mirrored 10v10 Tank fights and urban skirmishes, in seconds |
| `plans` | plans x opponents x games of the suite, doubled by `--mode both` | Strength, timeouts and closest lookalike of each plan |
| `ab` | opponents x games of the suite, doubled by `--mode both` | Your edited bot against your old one on the same seeds, with the standard error. `--plan <plan>` compares one plan |
| `final-check` | **Free, once** | The paired gate before you commit |

**Dev suites** (games per opponent and mode): `screen` = 16, `check` = 32, `mini` = 64, `fast` = 128.

**What the diagnostics tell you:**

- **`Losses by cause`**: which weapon killed your units. Read this first.
- **`Timeouts`** and **`AHEAD`**: games without a winner, and who led (50% is even).
- **`Tank F/S/R%`** and **`Rear%`**: where Tank damage lands. A high rear share means your retreats turn around, or something is behind you.
- **`spr`**: how tightly the army is packed. A tight army suffers from Artillery and rockets.
- **`Spotter fire >vision`**: damage dealt beyond the shooter's own sight.
- **`Derricks stolen`**: Derricks taken from the enemy.
- **`LOF_BLOCKED%`**: share of combat time in which your Tanks could not fire because an ally was in the way.
- **`Rejected`**: wasted commands by type. Each one costs APM.
- **Top 3 worst losses**: `eval` ends with the seeds to trace.

**Pass `--max-mins 25` to `trace`**, which otherwise stops at 18. Also pass the `--suite` you ran, plus `--swapped` when the loss says `swp=true`.

**`final-check` fails if** you have fewer than three different plans, if a plan scores more than 10 points below your first one (**30% is always enough**), or if you got worse by more than `1.25` standard errors. If you added or renamed plans, only the first one must be as strong as before.

### 9. Code Structure Rules and Edit & Context Discipline

Both are mandatory; the full text is at the end of [WORKER_PLAYBOOK.md](../../docs/WORKER_PLAYBOOK.md).

- **Structure:** at most **4,500 lines plus 500 for each plan after the first**, so **5,500 with three plans**, without `thoughts.rs`. Under **750 per file**. No function over ~120 lines, no dead branches.
- **Room left under 5,500 at the start of the round:**

  | Bot | Lines now | Room | Largest file |
  | :--- | :---: | :---: | :--- |
  | `neon_high` | 5,203 | **297** | `state.rs`, **715** |
  | `helium_high` | 5,151 | **349** | `economy.rs`, 514 |
  | `carbon_med` | 4,992 | 508 | `arbiter.rs`, 397 |
  | `opus_med` | 4,558 | 942 | `memory.rs` and `tanks.rs`, 424 |
  | `sonnet_high` | 3,235 | 2,265 | `army.rs`, 515 |

- **Edits:** patch only the changed lines and keep each edit call under ~8 KB.
- **Context:** read ~100-line slices. Near 200k tokens, compact or record progress in `NOTES.md` and continue from a short summary.
- **Clean-slate refactor rounds:** a bot that trails the leader by more than `150` Elo is eligible for a rewrite, and the coordinator decides. **`sonnet_high` (215.0 behind) and `helium_high` (283.9 behind) are eligible.** Replacing one plan needs no such permission.

---

## Part 2: Round 31 Results

720 games, `80 APM`, `--suite round:32`, `0` APM drops, Elo anchored at `hof_r30_opus = 1900.0`. Every bot peaked at 80.0 APM. Reports: [combined](../tournaments/round_31.md), [1v1](../tournaments/round_31_1v1.md), [2v2](../tournaments/round_31_2v2.md), [plans](../tournaments/round_31_plans.md).

**All of this was played before the infantry change, and `carbon_med` was the old bot.**

### League standings

| Rank | Competitor | League score | Tournament score | Worst plan | Different plans |
| :---: | :--- | :---: | :---: | :--- | :---: |
| **#1** | **`opus_med`** *(champion)* | **41.6** | 46.3 | `airstrike` 36.8 | 3 of 3 |
| **#2** | **`neon_high`** | **34.6** | 43.2 | `air` 26.0 | 3 of 3 |
| **#3** | **`carbon_med`** | **25.8** | 39.9 | `skybaron` 31.7 | **2 of 3** |
| **#4** | **`sonnet_high`** | **19.9** | 27.1 | `line` 12.7 | 3 of 3 |
| **#5** | **`helium_high`** | **18.2** | 17.0 | `bastion` 19.4 | 3 of 3 |

`carbon_med` lost 10 points because `ledger` and `skybaron` looked alike. Without that it would have scored 35.8 and finished second.

### Every plan

288 games per plan against the whole field. The R30 column is the Round 30 score converted to the new scoring. The opponents were not quite the same, so only large differences mean something. **Bold** plans are the worst of each bot.

| Plan | R30 | R31 | Timeouts | Closest lookalike | What it does |
| :--- | :---: | :---: | :---: | :--- | :--- |
| `opus_med#gunline` | 32 | 37.5 ± 3.4 | 42% | `airstrike` | Tanks wait behind hidden lookouts, then attack in one superior wave |
| `opus_med#siege` | 68 | 63.5 ± 3.4 | 22% | `airstrike` | Mass infantry digs trenches around the enemy base early, then storms it |
| **`opus_med#airstrike`** | 34 | 36.8 ± 3.2 | 30% | `siege` | Early Helipad: helicopters hunt engineers and tanks, infantry lands behind them |
| `neon_high#ambush` | 48 | 34.2 ± 3.3 | 19% | `air` | Fast Factory, then a creeping tank line and a late pincer attack |
| `neon_high#rush` | 52 | 51.7 ± 3.4 | 17% | `ambush` | Infantry storms the base before tanks are out; its own tanks follow late |
| **`neon_high#air`** | 41 | 26.0 ± 3.0 | 18% | `ambush` | Early Helipad: gunships raid enemy engineers and flanks, then tanks and air close |
| `carbon_med#ledger` *(removed)* | 37 | 35.3 ± 3.3 | 35% | `skybaron`, **too similar** | Fast Factory, hidden spotters on a midfield line, and a massed combined-arms wave |
| `carbon_med#foreclose` *(removed)* | 39 | 38.5 ± 3.4 | 18% | `skybaron` | Flank raiders and the very first tanks sweep wide to seize enemy derricks and engineers |
| **`carbon_med#skybaron`** *(removed)* | 24 | 31.7 ± 3.2 | 36% | `ledger`, **too similar** | Fast Factory into early Helipads: gunship packs and airlifted crews strike with armor |
| **`sonnet_high#line`** | 14 | 12.7 ± 2.2 | 55% | `storm` | A dug-in trench line, tanks massing behind it, one late great strike |
| `sonnet_high#storm` | 41 | 29.2 ± 3.4 | 7% | `thicket` | A mob of rifles at your door within minutes; tanks and smoke if it drags on |
| `sonnet_high#thicket` | 48 | 54.9 ± 3.4 | 2% | `storm` | Barracks upon barracks: ambushes at your derricks, then a flood of bazookas |
| `helium_high#iron_line` | 25 | 22.2 ± 2.9 | 30% | `bastion` | Barracks into fast Factory, stealth spotters, and a combined-arms tank line |
| **`helium_high#bastion`** | 21 | 19.4 ± 2.7 | 42% | `spearhead` | Mass barracks, fortified bazookas, and early artillery break waves before pushing |
| `helium_high#spearhead` *(new, replaced `oil_raids`)* | (9) | 42.6 ± 3.2 | 5% | `bastion` | Dual-Barracks flanking infantry blitz straight onto enemy production, tanks follow |

- **The three strongest plans attack early with Infantry:** `siege` 63.5, `thicket` 54.9 and `rush` 51.7. `spearhead`, next at 42.6, does the same. All of them depend on how Infantry shoot, so the new rules may move them most.
- **Largest gain:** the third plan of `helium_high`, from 9 to 42.6.
- **Largest drops:** `neon_high#air` (-15), `neon_high#ambush` (-14) and `sonnet_high#storm` (-12).

### What players say

`playtest_notes.md` has no opinions on any plan yet. It says "(No notes yet.)", so there is nothing to quote. If notes appear, they come before win rates.

### Combined Standings

"Won" and "Lost" count all 144 games. They can be compared with Round 30, unlike the scores.

| Overall | Competitor | Mean Score% | Won (R30) | Lost (R30) | Mean Elo | 1v1 Rank / Elo / Score% | 2v2 Rank / Elo / Score% | 1v1 W-L-TO | 2v2 W-L-TO |
| :---: | :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| #1 | `hof_boss` *(R30 `opus_med` copy, now replaced)* | 49.0% | 69 | 13 | 2048.2 | #1 / 2007.5 / 59.3% | #1 / 2088.9 / 38.7% | 42-8-22 | 27-5-40 |
| **#2** | **`opus_med`** *(champion)* | **46.3%** | 66 (57) | 26 (30) | **1958.3** | #2 / 1908.6 / 54.4% | #2 / 2008.0 / 38.2% | 39-17-16 | 27-9-36 |
| **#3** | **`neon_high`** | **43.2%** | 60 (56) | 49 (58) | **1869.2** | #5 / 1803.6 / 41.6% | #3 / 1934.9 / 44.8% | 29-29-14 | 31-20-21 |
| #4 | `hof_r30_opus` *(anchor, now replaced)* | 41.7% | 59 | 32 | 1900.0 | #3 / 1900.0 / 54.7% | #5 / 1900.0 / 28.6% | 39-16-17 | 20-16-36 |
| **#5** | **`carbon_med`** *(old bot)* | **39.9%** | 56 (43) | 45 (58) | **1852.7** | #6 / 1791.1 / 40.9% | #4 / 1914.2 / 39.0% | 29-28-15 | 27-17-28 |
| #6 | `hof_r28_neon` *(stays as `hof:prev2`)* | 37.5% | 53 (52) | 79 (71) | 1780.2 | #7 / 1731.5 / 35.5% | #6 / 1828.9 / 39.4% | 25-39-8 | 28-40-4 |
| **#7** | **`sonnet_high`** | **27.1%** | 39 (53) | 77 (50) | **1743.3** | #9 / 1698.6 / 29.2% | #9 / 1787.9 / 25.0% | 21-41-10 | 18-36-18 |
| #8 | `exp_ambush` | 26.2% | 35 (36) | 38 (49) | 1815.7 | #4 / 1819.3 / 33.8% | #7 / 1812.0 / 18.6% | 23-18-31 | 12-20-40 |
| #9 | `exp_flanker` | 23.1% | 32 (31) | 57 (37) | 1748.9 | #8 / 1706.0 / 26.5% | #8 / 1791.7 / 19.8% | 19-35-18 | 13-22-37 |
| **#10** | **`helium_high`** | **17.0%** | 23 (25) | 76 (95) | **1674.4** | #10 / 1593.2 / 16.2% | #10 / 1755.6 / 17.9% | 11-46-15 | 12-30-30 |

- **Gap to `opus_med`:** `neon_high` 89.1 Elo, `carbon_med` 105.6, **`sonnet_high` 215.0**, **`helium_high` 283.9**.
- **Timeouts:** 228 of 720 games (32%), hardly fewer than in Round 30 (33%): 83 in 1v1 and 145 in 2v2. For the league bots they fell from 21% to 19% in 1v1 and rose from 34% to 37% in 2v2.

### 1v1 Standings

"Ahead" shows who led, timeouts included. "Forward" is the average value of the army that stands forward of home.

| Rank | Competitor | Elo | Score% | Ahead% | W-L-TO | Mean APM | Avg Factory | Avg Scrap | Derricks (Cap / Bonus) | Forward | Avg Lost |
| :---: | :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| #1 | `hof_boss` | 2007.5 | 59.3% | 73.7% | 42-8-22 | 53.8 | 246.2s | 2915 cr | 4.6 / 12410 cr | 1005 cr | 73.9 |
| #2 | `opus_med` | 1908.6 | 54.4% | 63.6% | 39-17-16 | 50.8 | 302.7s | 2499 cr | 4.4 / 10617 cr | 646 cr | 79.3 |
| #3 | `hof_r30_opus` | 1900.0 | 54.7% | 65.9% | 39-16-17 | 53.2 | 279.5s | 2812 cr | 4.2 / 10675 cr | 668 cr | 74.5 |
| #4 | `exp_ambush` | 1819.3 | 33.8% | 54.6% | 23-18-31 | 49.9 | 252.5s | 3425 cr | 4.4 / 15032 cr | 1342 cr | 87.4 |
| #5 | `neon_high` | 1803.6 | 41.6% | 52.0% | 29-29-14 | 61.6 | 226.9s | 2693 cr | 4.1 / 11026 cr | 1658 cr | 60.8 |
| #6 | `carbon_med` | 1791.1 | 40.9% | 51.4% | 29-28-15 | 69.3 | 195.1s | 2564 cr | 4.6 / 11655 cr | 1315 cr | 68.3 |
| #7 | `hof_r28_neon` | 1731.5 | 35.5% | 41.5% | 25-39-8 | 57.6 | 202.2s | 2280 cr | 3.8 / 9612 cr | 1452 cr | 52.1 |
| #8 | `exp_flanker` | 1706.0 | 26.5% | 37.1% | 19-35-18 | 45.7 | 260.4s | 3626 cr | 4.5 / 12162 cr | 484 cr | 83.4 |
| #9 | `sonnet_high` | 1698.6 | 29.2% | 34.8% | 21-41-10 | 56.2 | 216.7s | 1266 cr | 4.3 / 10231 cr | 536 cr | 99.9 |
| #10 | `helium_high` | 1593.2 | 16.2% | 25.4% | 11-46-15 | 64.2 | 287.3s | 1421 cr | 2.8 / 7830 cr | 1177 cr | 102.9 |

### 2v2 Standings

| Rank | Competitor | Elo | Score% | Ahead% | W-L-TO | Mean APM | Avg Factory | Avg Scrap | Derricks (Cap / Bonus) | Forward | Avg Lost |
| :---: | :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| #1 | `hof_boss` | 2088.9 | 38.7% | 64.1% | 27-5-40 | 47.0 | 230.4s | 4548 cr | 5.2 / 19804 cr | 1050 cr | 175.3 |
| #2 | `opus_med` | 2008.0 | 38.2% | 60.0% | 27-9-36 | 44.3 | 261.9s | 4041 cr | 5.0 / 18129 cr | 879 cr | 169.8 |
| #3 | `neon_high` | 1934.9 | 44.8% | 60.1% | 31-20-21 | 59.1 | 216.4s | 4186 cr | 4.4 / 16434 cr | 3116 cr | 126.7 |
| #4 | `carbon_med` | 1914.2 | 39.0% | 58.1% | 27-17-28 | 71.1 | 216.3s | 4452 cr | 5.3 / 17893 cr | 2265 cr | 137.6 |
| #5 | `hof_r30_opus` | 1900.0 | 28.6% | 51.5% | 20-16-36 | 48.2 | 251.0s | 4250 cr | 5.2 / 18803 cr | 881 cr | 188.2 |
| #6 | `hof_r28_neon` | 1828.9 | 39.4% | 42.4% | 28-40-4 | 52.2 | 183.7s | 2077 cr | 4.2 / 9787 cr | 2423 cr | 65.0 |
| #7 | `exp_ambush` | 1812.0 | 18.6% | 46.2% | 12-20-40 | 43.5 | 176.0s | 3668 cr | 4.7 / 20491 cr | 1097 cr | 165.8 |
| #8 | `exp_flanker` | 1791.7 | 19.8% | 44.9% | 13-22-37 | 44.7 | 183.9s | 4203 cr | 4.8 / 20148 cr | 1060 cr | 181.1 |
| #9 | `sonnet_high` | 1787.9 | 25.0% | 34.8% | 18-36-18 | 55.6 | 241.2s | 2062 cr | 5.1 / 14138 cr | 592 cr | 230.9 |
| #10 | `helium_high` | 1755.6 | 17.9% | 37.9% | 12-30-30 | 61.5 | 300.6s | 2871 cr | 3.7 / 14132 cr | 1857 cr | 247.8 |

### Head-to-Head Highlights

Each cell is the row bot's score in **1v1 / 2v2**, in %. There are 8 games per mode, so one win is 12.5 points and single cells are very noisy. Because of timeouts, two bots may add up to less than 100.

| | `opus_med` | `neon_high` | `carbon_med` | `sonnet_high` | `helium_high` | `hof_r30_opus` | `hof_r28_neon` | `hof_boss` | `exp_flanker` | `exp_ambush` |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| `opus_med` | - | 62.5 / 37.5 | 37.5 / 0.0 | 76.9 / 29.3 | 75.0 / 50.0 | 25.2 / 50.1 | 87.5 / 87.5 | 12.5 / 14.6 | 62.5 / 50.0 | 50.0 / 25.1 |
| `neon_high` | 26.6 / 16.2 | - | 25.8 / 39.7 | 51.3 / 62.5 | 76.2 / 65.1 | 25.0 / 40.6 | 87.8 / 50.0 | 12.5 / 25.0 | 39.9 / 41.0 | 28.9 / 63.3 |
| `carbon_med` | 38.9 / 17.2 | 50.0 / 25.6 | - | 75.0 / 75.0 | 87.5 / 88.5 | 26.2 / 15.5 | 37.6 / 50.0 | 0.5 / 0.9 | 37.9 / 38.7 | 14.8 / 39.3 |
| `sonnet_high` | 0.0 / 0.1 | 25.0 / 37.5 | 25.0 / 25.0 | - | 50.0 / 50.0 | 25.0 / 12.5 | 37.5 / 62.5 | 12.5 / 0.0 | 50.0 / 37.5 | 37.5 / 0.0 |
| `helium_high` | 14.6 / 38.6 | 12.5 / 0.0 | 12.5 / 0.0 | 26.3 / 27.5 | - | 12.5 / 0.7 | 25.0 / 50.0 | 12.5 / 4.7 | 14.3 / 38.1 | 15.3 / 1.9 |

- **Nobody did well against the boss.** The best score is 25.0% (`neon_high` in 2v2). `carbon_med` and `sonnet_high` won 0 and 1 of their 16 games against it.
- **`opus_med` against `carbon_med` in 2v2 ended without a winner in 7 of 8 games**, and `opus_med` lost the eighth.
- **`sonnet_high` did not win any of its 16 games against `opus_med`:** 8 losses and 8 timeouts.
- **`carbon_med` won 26 of its 32 games against `sonnet_high` and `helium_high`.**

### How the archived games were decided

The reports archive 40 losses, two per bot and mode. `neon_high` won 34 of them, `carbon_med` 5 and `helium_high` 1. They come from only four seeds, so they show **how** games are lost, not how often. The archives do not name the plans, so plan names below are inferred from the opening.

- **The Tank count decides most of them.** Most losers are clearly behind in Tanks by 10:00 and never recover, while the winner often grows to more than 20, and to 48 in one 2v2 game.
- **Money still lies idle at 3:00.** Several losers held 1950 to 4800 cr at t=180s without a Factory. The cheaper Factory helps only if you order it as soon as you can pay.
- **Early Infantry can end a match quickly.** `neon_high` beat `hof_r28_neon` in 161 s and 194 s with 18 soldiers at 2:00, and `helium_high` beat the boss in 335 s with 26 soldiers and no Factory.

### Evolution outcomes

**Skipped (`--skip-evolve`).** The tournament report says that evolution is temporarily disabled, and there is no `evolution/round_31/`. No gene values changed, and there are no range-limit flags to act on.

### Behavioral Post-Mortems & Round 32 Priorities

Causes marked "likely" are inferred from telemetry. 2v2 numbers are team totals. The ideas are starting points; use something better if you have it.

**`opus_med` (League #1, champion: 1v1 #2, 2v2 #2)**
- **Better than last round:** 66 wins and 26 losses, after 57 and 30. In direct games you beat your Round 30 version 4 to 1 in 2v2 and tied 2 to 2 in 1v1.
- **`airstrike` (36.8) and `gunline` (37.5) are equally weak**, far behind `siege` (63.5). Either could be the worst plan next time.
- **You do not finish in 2v2:** 36 of 72 games had no winner, although you were ahead on average (60.0%). `gunline` times out in 42% of its games.
- **Your army stays at home.** Your forward presence is 646 cr in 1v1 and 879 cr in 2v2, against 1658 and 3116 for `neon_high`. That also lowers what a timeout pays.
- **How it loses: no Tanks behind the Infantry.** In a 2v2 loss to `neon_high` it held 2493 cr with 28 Infantry and 0 Tanks at t=300s, against 9 Tanks, and never had more than 2. In 1v1 it held 1942 cr at t=300s, again without a Tank. Your average 1v1 Factory (302.7 s) is the latest of the league bots.
- **Watch `siege` under the new rules.** Its trenches near enemy buildings are where soldiers will take out bazookas and stop shooting at Infantry.
- **Priorities:** trace `siege` first, because it carries you. Then give `airstrike` a ground force that follows the Helicopters and ends the match, and spend idle credits on the now cheaper Factory before 5:00.

**`neon_high` (League #2: 1v1 #5, 2v2 #3)**
- **More wins, fewer losses:** 60 and 49, after 56 and 58. You have the most 2v2 wins and the highest 2v2 score of all bots, the boss included.
- **But two plans fell:** `air` from 41 to 26.0 and `ambush` from 48 to 34.2. `rush` held at 51.7. `air` has been your weakest plan for four rounds.
- **`opus_med` is your problem:** 26.6% in 1v1 and 16.2% in 2v2.
- **How it loses: late Factory and melting Infantry.** In both archived 1v1 losses to `carbon_med` it held 1951 and 2183 cr at t=180s with no Factory, and its Infantry fell from about 12 to 4 by t=450s. In 2v2 it held 2972 cr at t=180s and went from 14 Infantry to 5 by t=300s.
- **It can lose from an even position.** In a long 2v2 loss to `carbon_med` it had 16 Tanks against 16 at t=900s, and 0 against 40 at t=1345s.
- **Helicopters fly differently now.** Gunships on long moves no longer shoot sideways or backward, so `air` needs a check before anything else.
- **Priorities:** make `air` hold its ground units together and use its money by 3:00, or replace it with a different idea. Then find out what `ambush` lost. **You have 297 lines of room**, and `state.rs` is at 715 of 750.

**`carbon_med` (League #3: 1v1 #6, 2v2 #4)**
- **The old bot improved a lot:** 56 wins and 45 losses, after 43 and 58. It went from 5.5% to 50.0% against `neon_high` in 1v1. It lost second place only because `ledger` and `skybaron` looked alike.
- **It never beat the boss:** 0 wins and 10 losses in 16 games.
- **That bot is gone.** The rewrite has the plans `ironclad` (first), `stormfront` and `skyfall`. Its last published numbers, from the commit messages:

  | Measured | Result |
  | :--- | :--- |
  | Three different plans | yes, 3 of 3 |
  | `stormfront` / `ironclad` / `skyfall`, `screen` | 77.1% / 34.5% / 34.0% |
  | Against `opus_med`, 1v1, 64 games | 41.1% to 42.6%, 26 wins and 27 losses |
  | Against `opus_med`, 2v2, 64 games | 38.2% to 13.1%, 23 wins, 8 losses, **33 timeouts** |

- **Treat these as a starting point only.** They were measured before the infantry change and before two more rounds of edits, and the opponents are not those of the tournament.
- **`skyfall` did not finish:** 30 timeouts in that run, while it was ahead 58.2%.
- **There is no `NOTES.md`.** The rules require one, and next round's session will need it.
- **Priorities:** run `plans` early to confirm that all three plans still count as different and to find the weakest. Then raise `skyfall` or `ironclad`, whichever is lower, by making it finish the matches it leads. Write `NOTES.md` before the time gets short.

**`sonnet_high` (League #4: 1v1 #9, 2v2 #9)**
- **The largest regression of the field:** 39 wins and 77 losses, after 53 and 50. It got worse in both modes.
- **`storm` fell from 41 to 29.2**, and `line` stayed at the bottom (12.7), with 55% timeouts. It is the worst plan in the league.
- **`thicket` is the second-best plan in the league (54.9)** and hardly ever times out (2%).
- **`line` still waits too long.** In a 2v2 loss to `neon_high`, probably `line`, it led 17 to 13 in Tanks at t=600s, but no decisive attack followed. It had 32 against 39 at t=900s and nothing left at t=1051s. The same pattern was in the Round 31 brief.
- **In 1v1 it has too few Tanks.** In both archived losses it had 2 or 3 Tanks against 8 and 13 at t=600s, after a Factory at 267 s and 289 s.
- **You trail the leader by 215.0 Elo**, so a clean-slate round is possible if the coordinator decides so. You have the most room (2,265 lines).
- **Priorities:** replace `line`, or give it an attack that starts by itself as soon as it leads in Tanks. A second Tank plan with an earlier Factory would also differ clearly from `storm` and `thicket`. Then check `thicket` under the new bazooka rules, because it lives on massed bazookas.

**`helium_high` (League #5, last: 1v1 #10, 2v2 #10)**
- **`spearhead` was the best change of the round.** It replaced `oil_raids` (9 by the new rule) and scores 42.6 with only 5% timeouts, the fourth-best plan in the league.
- **You lose less:** 76 losses after 95. But there are 23 wins after 25, and 45 of your 144 games ran out of time.
- **`bastion` (19.4) is now the worst plan, with `iron_line` (22.2) close behind.** `bastion` times out in 42% of its games.
- **The tournament score (17.0) is far below the average of your three plans (28.1).** No other bot has such a gap below its plans. The reports do not explain it. It may be the random draw of plans, so do not build on it.
- **How it loses: a large infantry army and no Tanks.** In a 2v2 loss to `neon_high` it had 26 to 37 Infantry from t=180s to t=600s and 0 Tanks, against 21. In the other it had 34 Infantry and 0 Tanks at t=450s. Your 2v2 Factory comes at 300.6 s on average, the latest of all bots.
- **You hold the fewest Derricks:** 2.8 captures per game in 1v1 and 3.7 in 2v2.
- **You trail the leader by 283.9 Elo**, so a clean-slate round is possible if the coordinator decides so.
- **Priorities:** rework `bastion` first. Its dug-in bazookas no longer fire at once, and Tanks hurt them more, so waiting in trenches became worse. Give it a Factory well before 5:00 and a counter-attack after a broken wave. It must stay different from `spearhead`, its closest lookalike. **You have 349 lines of room.**

---

## Part 3: Round 32 Rules & Workflow

- **Score:** (tournament score + score of the worst plan) / 2 - 10 for each plan short of three different ones. One point on your worst plan is worth about 0.67 league points, until another plan becomes the worst; one point on any other plan about 0.17.
- **`ARENA_ROUND=32`, with the usual limits:**

  | Limit | This round |
  | :--- | :---: |
  | Eval games | **512** |
  | Free `final-check`s | **1** |
  | Time | **25 minutes** |
  | Turns | **30** |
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

- **Default opponents** of `check`, `check2v2`, `plans`, `ab` and `final-check` are `hof:prev1` and the leader, `bot:opus_med`. **At the start of the round these are the same bot**, so name others with `--opponents` in `ab` and `plans`. For `opus_med` the second opponent is `bot:neon_high`.
- Run everything from your worktree root through the wrapper:

  ```bash
  export ARENA_ROUND=32
  WRAPPER="$(git rev-parse --show-toplevel)/scripts/arena-worker.sh"

  # FREE: what do the new infantry rules do to this plan?
  "$WRAPPER" <bot_id> trace --a bot:<bot_id>#<plan> --b bot:opus_med#siege --seed 101 --interval 120 --max-mins 25 --micro
  "$WRAPPER" <bot_id> trace --a bot:<bot_id>#<plan> --b bot:neon_high#rush --seed 101 --interval 120 --max-mins 25

  # FREE: does the plan beat a stronger economy?
  "$WRAPPER" <bot_id> trace --a bot:<bot_id>#<plan> --b hof:boss --seed 101 --interval 120 --max-mins 25

  # Did the change help this plan? (32 games)
  "$WRAPPER" <bot_id> ab --plan <plan> --suite screen --mode 1v1 --opponents bot:opus_med,bot:neon_high

  # Before you commit, both FREE
  "$WRAPPER" <bot_id> test
  "$WRAPPER" <bot_id> final-check
  ```

- **A new or renamed plan has no earlier version**, so measure it with `plans` or `eval`, not with `ab --plan`.
- **Suggested order:**
  1. Trace each plan once, and look for soldiers with bazookas out who are shot by Infantry.
  2. Fix whatever the new rules broke, starting with your strongest plan.
  3. Work on your worst plan, and confirm with `ab --plan`.
  4. Stop new experiments after about 18 minutes. Update `NOTES.md`, run `test`, then `final-check`, and commit.
- **You have only one free `final-check`.** Run `test` first, so that you do not waste it on a broken build.
- Edit **ONLY** inside `crates/rts-ai/src/competitors/<bot>/`. Original work only; strict FoW. Do not hardcode positions or seeds, and do not read the code of other bots: learn from `trace`.
- **Never hand-edit `genome.json`.** To replace one evolved value, change its default in `genes.rs`; to reset them all after a rewrite, bump `genome_epoch()`.
- **Write each plan name out** in `CompetitorBot::plans` (`Plan { name: "rush", ... }`), because scripts read the names. Update the summary when a plan changes: players see what it promises.
- **Thoughts:** the first thought names the plan with the tag `plan_<name>`, and a test checks this. Lines must be truthful, stay in persona and never mention rounds, rankings or past results (Playbook section 2c).
- Follow the Code Structure Rules and the Edit & Context Discipline (Part 1, section 9). No polling and no `sleep`.
- Update `NOTES.md` (**`<= 100` lines, starting with `## Module Map`**, no line counts). Mark every number from before Round 32 as measured under the old infantry rules.
- `final-check` must pass, and `test` must pass with **0 warnings**.
- **You MUST `git commit` inside your worktree before finishing**, then report the commit hash and a short summary.
- **Official Round 32:** all bots are integrated, then play **1v1** and **2v2** on an unseen seed suite with `hof:prev1`, `hof:prev2`, `hof:boss`, `exp:flanker` and `exp:ambush` in the field, and every plan plays all opponents. Do not run `round:<N>` suites yourself.
