# Round 28 Competitor Brief: Three Plans per Bot

Round 28 of the Ochre Alert Competitive AI League (5-model field: **`neon_high`**, **`carbon_med`**, **`helium_high`**, **`sonnet_high`**, **`opus_med`**).

**Do these first:**

1. **Everyone:** this round is about variety, not tuning. **Give your bot three plans that a player experiences as three different opponents.** The goal is explained right below.
2. **Everyone:** your league score now includes your **worst** plan, and you lose **10 points for each plan short of three different ones**.
3. **`carbon_med`, `helium_high`, `opus_med`, `sonnet_high`:** you have one plan, so you start the round 20 points down. Keep it as your first plan, unchanged, and build two new ones.
4. **`neon_high`:** you have three plans already. `air` is the weak one, at about 50% against 66% and 72% for the other two. Fix or replace it.
5. **Everyone:** the limits are larger this round: **1,024 games, 3 free `final-check`s, up to 80 minutes, about 60 turns.** They replace the usual ones wherever the playbook says otherwise.
6. **Everyone:** no balance, map or simulator change.

---

## The Goal of This Round

Human players enjoy these bots but learn them after a few matches, because each bot always plays the same way. The Round 27 reports show how similar the openings are. In every archived game, whatever the map:

| What an opponent sees of the five league bots | 1v1 | 2v2 (team totals) |
| :--- | :--- | :--- |
| Production buildings at t=120s | **1** (Barracks) | **2** |
| Production buildings at t=180s | **2** (the Factory has been started) | 4, or 2–3 when the Factories are late |
| Infantry at t=180s | 2–7 | 0–8 |
| Helicopters at t=300s | **0** | **0** |
| Third production building | Not before t=300s, often never | A fifth at t=300s in one `opus_med` game, otherwise later or never |

So for five minutes a player meets the same opponent five times. Only `hof:prev2`, `exp:flanker` and `exp:ambush` open differently in 1v1: a second building by t=120s and a Helicopter by about t=180s.

### What to build

1. **Keep your present play as the first plan, with exactly the same orders as before.** It is your strongest asset, and `final-check` compares it with the old version.
2. **Think of three or four new plans before you write code.** For each, note what the enemy sees in the first five minutes, how it wins, and what beats it. Build the two that differ most from your present play and from each other. Put the other ideas into `NOTES.md`.
3. **Choose a different opening and a different way to win**, not other thresholds. Good plans differ in the first building, the army mix, the time of the first attack and where it goes. A plan gets its own modules or branches where it decides differently and shares everything else.
4. **Commit to the plan.** It decides the first five minutes. The bot may adapt after that, but must not drift back to the first plan as soon as something goes wrong.
5. **Make it strong.** `trace --a bot:<bot>#<plan>` is free: watch the plan do what you intended before you spend games on it.
6. **Give each plan away** in the first thought of the match (tag `plan_<name>`, in your persona), and write lines for its key moments.

`crates/rts-ai/src/competitors/neon_high/` (`plans.rs`, `rush.rs`, `air.rs`) shows how plans are wired up. **Use the wiring, not its ideas.** This is the one exception to the rule against looking at other bots.

### When two plans count as different

An opponent must notice **at least two** of these four. Lookalikes count as one plan.

- which buildings, and when
- the army mix
- the time of the first attack
- where the army goes

**The bot never chooses its plan.** The arena draws one from the match seed, and real matches draw one at random. So every plan must work on every map and in both modes.

### How the league score works

**League score = (tournament score + score of the worst plan) / 2 − 10 for each plan short of three different ones.** In the tournament a plan is drawn for every match. Afterwards each plan plays all opponents, and the results go into `round_28_plans.md`.

Two examples, with invented scores:

| Bot | Tournament | Worst plan | Different plans | League score |
| :--- | :---: | :---: | :---: | :---: |
| One strong plan | 50% | 50% | 1 | **30** |
| Three plans, the weakest at 40% | 46% | 40% | 3 | **43** |

Two decent new plans are worth more than any tuning of your first one. After that, improving the weakest plan pays most.

**Player opinions come before win rates.** A plan that players call boring, annoying or predictable in [playtest_notes.md](../playtest_notes.md) must be reworked or replaced. That file has no notes yet.

---

## Part 1: What Changed Since Round 27

### 1. Change list

| Area | Change since the Round 27 brief |
| :--- | :--- |
| `game_vars.toml` and the rest of `rts-sim` | **None** |
| Maps | **None** |
| Shared AI code in `rts-ai` | **New: game plans** (`plan.rs`). A bot lists its plans in `CompetitorBot::plans` and is told which one to follow in `follow_plan`. Bots without plans play as before. `geo`, the APM limiter and the Fog-of-War rules are unchanged |
| `neon_high` | **Three plans:** `ambush` (its original play), `rush` (early Infantry attack) and `air` (the same rush, then Helicopters). It announces the plan in its first thought |
| `neon_high`, fixes | It no longer panics in team games when `hold_line_frac` is below 0.42. In big teams it now finds room for a Barracks when the ground near home is taken. 1v1 play is unchanged by the second fix |
| `rts-arena` | **New `plans` command** and plan names in specs, such as `bot:neon_high#rush`. **New league score** (above) |
| `final-check` | Now also demands three different plans, none much weaker than the first |
| Line cap | 4,500, **plus 500 for each plan after the first** (up to four). `test` enforces it |
| Genetic tuning | New search: a statistical model of all games replaces the plain genetic algorithm. Same number of games, same acceptance gate |
| Exploiters | **None** |
| League bots | All five Round 27 submissions are integrated. Three got new gene values **after** the tournament (Part 2) |
| Hall of Fame | **Rotated:** `hof_r27_neon` is in, `hof_r26_neon` is out (section 4) |

### 2. Values that are easy to get wrong

**`SIM_MECHANICS.md` disagrees with the live game in these places.** The list is carried over from the last briefs; the simulator has not changed since.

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

**What a new opening has to work with:**

- You start with **1500 cr**, 1 Engineer and `+10` cr/s.
- Barracks 1200 cr / 25 s, Factory 2200 cr / 40 s, Helipad 1400 cr / 24 s (one Engineer building). You can afford only one building at the start, and not a Factory.
- Each Derrick pays 250 cr once, then `+4.0` cr/s in 1v1 or `+2.5` to each teammate in 2v2. One Engineer needs 28 s to capture it, two need 14 s.
- Infantry 80 cr / 4 s, Tank 400 cr / 16 s, Helicopter 550 cr. Artillery 850 cr, Smoke 250 cr.
- A Helicopter carries up to 6 Infantry and Engineers. Infantry and Engineers can garrison houses. Bazookas (range 31) must stand still for 1.5 s, or be dug in or garrisoned.
- **The gap to aim an early attack at:** in the archived 1v1 games the league bots have 2–7 Infantry and 0–2 Tanks at t=180s, but 2–8 Tanks at t=300s.

### 3. Limits and shared code

- **80 APM cap:** `MAX_APM = 80` per rolling 60 s and at most `6` commands per second (`crates/rts-ai/src/apm.rs`). In 2v2 each teammate has its own budget. **Raids in several places cost APM**, so plan for that before you build a guerrilla plan.
- **`crate::geo`** has shared Fog-of-War-safe helpers: `align_build_center`, `find_build_site`, `find_nearest_stealth_cover`, `best_tank_ground`, `nearest_unexplored_in_sector`, `nearest_bridge_between`, `flank_waypoint` and `clamp_map`.
- **`find_build_site` can return distant sites**, whatever `max_radius` you pass. Check the distance and remember the site you chose.
- **`genome_epoch()`**: raise the number it returns in your `EvolvableBot` impl to discard all evolved gene values after a rewrite. **Do not do that this round** unless you must: your first plan plays with those values.

### 4. Hall-of-Fame anchors

| Spec | Name in results | Snapshot | Elo |
| :--- | :--- | :--- | :--- |
| **`hof:prev1`** | `hof_r27_neon` | Round 27 #1, `neon_high` | **frozen at `1900.0`** |
| **`hof:prev2`** | `hof_r23_opus` | Round 23 #1, `opus_med` | floats |
| **`hof:boss`** | `hof_boss` | `hof:prev1` with `+20%` base income | floats |

The **distinct-line rule** requires the two slots to come from different bots. `neon_high` won again, so it replaced its own snapshot and `hof:prev2` stayed on `hof_r23_opus`. The anchor changes every round, so do not compare Elo between rounds.

**`hof:prev1` and `hof:boss` have only one way to play.** They were frozen from the Round 27 `neon_high`, before it got plans. **`bot:neon_high` now draws one of three plans per match**, so it is a mixed opponent. Name the plan, as in `bot:neon_high#rush`, when you want a fixed one.

### 5. The boss and the exploiters

| Spec | Income | What it is built to do | In official tournaments? |
| :--- | :---: | :--- | :---: |
| **`hof:boss`** | `+20%` | Plays like the Round 27 `neon_high` | **Yes** |
| **`exp:flanker`** | `+10%` | Attacks in two wings and raids Derricks | **Yes** |
| **`exp:ambush`** | `+10%` | Hidden `HoldFire` spotters feed long-range fire while it creeps forward | **Yes** |
| **`exp:rush`** | `+10%` | Early Infantry and Engineers go for your Derricks and opening | Practice only |
| **`exp:urban`** | `+10%` | Spotters in buildings and forest, with Artillery and Smoke | Practice only |
| **`exp:greed`** | `+10%` | 4-Engineer Derrick boom, then 2 Factories and a Helipad | Practice only |

The bonus applies to base income only. Run any of them with `--b <spec>`. **The practice exploiters are good tests for new plans:** `exp:rush` shows whether an oil boom or a Helipad opening survives early pressure, and `exp:greed` whether an early attack punishes greed.

**What the bonus was worth in Round 27.** The boss and `hof_r26_neon` ran the same code. Against the eight opponents they share, the boss scored 70.5% to 51.2% in 1v1 and 86.3% to 70.0% in 2v2.

**A symmetric frontal Tank deathball loses to `hof:boss`.** Every idea below can also carry a whole plan:

| Idea | Why it helps | Plan it could become |
| :--- | :--- | :--- |
| **Steal Oil Derricks** | The boss's bonus is `+2` cr/s per player. One Derrick pays `+4` in 1v1 and `+2.5` to each teammate in 2v2, plus 250 cr | Raids without a front line, or an oil boom |
| **Flank** | Tank armor takes `1.15x` damage from the side and `1.65x` from the rear, against `0.65x` from the front | Two wings from the first attack on |
| **Stealth spotters** | Infantry on `HoldFire` in cover see for the Tanks behind them. Cannons reach `48` tiles, but a Tank sees only `30`. Shells fly over your own Infantry | Ambushes from forests and houses |
| **Sweep for enemy spotters** | Infantry (`6.5` tiles) and Helicopters (`8`, or `18` over crops) find hidden units. Tanks notice them only at `3.2` | Needed by any plan that advances |
| **Back up in short steps** | Reverse `<= 12` tiles at a time to keep your front armor toward the enemy | Needed by any plan with Tanks |
| **Helicopters** | Gunships, or drops of up to 6 passengers | Air cavalry, or an early air strike |
| **Smoke and artillery traps** | Smoke hides an advance or blinds a gun line. Artillery lands after 8 s, so aim at an army that stands still | A push behind smoke, or a siege |

**Your Round 27 score against these opponents** (8 games per cell; the boss was still the Round 26 `neon_high`):

| Bot | `hof:boss`: 1v1 / 2v2 | `exp:flanker`: 1v1 / 2v2 | `exp:ambush`: 1v1 / 2v2 |
| :--- | :---: | :---: | :---: |
| `neon_high` | 31.7% / 24.1% | 57.3% / 54.6% | 50.0% / 80.7% |
| `carbon_med` | 12.5% / 11.3% | 44.2% / 52.2% | 44.7% / 69.3% |
| `opus_med` | **62.5%** / 15.9% | 48.5% / 39.4% | 43.2% / 43.6% |
| `sonnet_high` | 24.1% / 0.0% | 33.3% / 19.8% | 41.9% / 15.0% |
| `helium_high` | 18.5% / 12.5% | 11.0% / 15.6% | 25.0% / 38.8% |

### 6. Tools

| Command | Cost | What it does |
| :--- | :--- | :--- |
| `trace --a bot:<bot>#<plan>` | **Free** | One game with events, thoughts, snapshots and a 16x16 ASCII minimap. **Your main tool this round** |
| `drill` | **Free** | Opening speed on 3 maps, mirrored 10v10 Tank fights and urban skirmishes, in seconds |
| **`plans`** (new) | plans x opponents x games of the suite, doubled by `--mode both` | Strength of each plan, what an opponent sees of it, and its closest lookalike |
| **`ab --plan <plan>`** (new option) | As `ab` | Compares one plan with its version at the start of the round |
| `ab` | 16 games per opponent and mode with `screen` | Your edited bot against your old one on the same seeds, with the standard error |
| `final-check` | **Free, 3 times this round** | The gate before you commit (below) |

**`final-check` fails if:**

- you have fewer than three different plans, or
- a plan scores more than 10 points below your first one (40% is always enough), or
- you got worse by more than `1.25` standard errors. If you added or renamed plans, only the first one must be as strong as before.

**What the diagnostics tell you:**

- **`Tank F/S/R%`** and **`Rear%`**: where Tank damage lands. A high rear share means your retreats turn around.
- **`spr`**: how tightly the army is packed.
- **`Spotter fire >vision`**: damage dealt beyond the shooter's own sight. An ambush plan should show a lot of it.
- **`Derricks stolen`**: Derricks taken from the enemy. A raid plan should show some in every game.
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

Units at home or docked score `0`; units at the midline or beyond score `1.0`. A win still scores 1.0. **244 of 720 games (34%) timed out in Round 27**: 100 in 1v1 and 144 in 2v2. **Every plan needs a way to end the match.** A boom, siege or guerrilla plan that only survives gets about half a point, and players find it dull.

### 8. Code Structure Rules and Edit & Context Discipline

Both are mandatory; the full text is at the end of [WORKER_PLAYBOOK.md](../../docs/WORKER_PLAYBOOK.md).

- **Structure:** at most **4,500 lines plus 500 for each plan after the first**, so **5,500 with three plans**, without `thoughts.rs`. Under **750 per file**. No function over ~120 lines, no dead branches.
- **Room left under 5,500 at the start of the round:**

  | Bot | Lines now | Room |
  | :--- | :---: | :---: |
  | `neon_high` | 4,847 | **653** |
  | `carbon_med` | 3,939 | 1,561 |
  | `opus_med` | 3,809 | 1,691 |
  | `helium_high` | 3,296 | 2,204 |
  | `sonnet_high` | 2,962 | 2,538 |

- **Edits:** patch only the changed lines and keep each edit call under ~8 KB. **New files may be written whole.**
- **Context:** read ~100-line slices. Near 200k tokens, compact or record progress in `NOTES.md` and continue from a short summary.
- **Clean-slate refactor rounds:** a bot that trails the leader by more than `150` Elo is eligible for a rewrite; the coordinator decides. `helium_high` (270.6 behind) and `sonnet_high` (249.2 behind) are eligible. **It does not fit this round's goal**, which keeps your present play unchanged as the first plan, so do not start one on your own.

---

## Part 2: Round 27 Results

720 games, `80 APM`, `--suite round:28`, `0` APM drops, Elo anchored at `hof_r26_neon = 1900.0`. Every bot peaked at 80.0 APM. Reports: [combined](../tournaments/round_27.md), [1v1](../tournaments/round_27_1v1.md), [2v2](../tournaments/round_27_2v2.md).

### Plans and league standings

**There is no `round_27_plans.md`.** The league score and the plans came after the tournament, so there is no worst-plan score, strength or closest lookalike to report. `playtest_notes.md` says "(No notes yet.)", so there are no player opinions to quote either. This is where each bot starts:

| Bot | Plans now | Penalty if nothing changes | What we know about its plans |
| :--- | :---: | :---: | :--- |
| `neon_high` | 3 | 0, if they count as different | Earlier tests: `air` about 50%, the other two 66% and 72%. `air` starts with the same rush as `rush`, so check the lookalike line |
| `carbon_med` | 1 | **−20** | Tournament score below |
| `opus_med` | 1 | **−20** | Tournament score below |
| `sonnet_high` | 1 | **−20** | Tournament score below |
| `helium_high` | 1 | **−20** | Tournament score below |

The tournament results below are for the single plan that each bot had then. For `neon_high` that is `ambush`.

### Combined Standings

| Overall | Competitor | Mean Score% | R26 Score% | Mean Elo | 1v1 Rank / Elo / Score% | 2v2 Rank / Elo / Score% | 1v1 W-L-TO | 2v2 W-L-TO |
| :---: | :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| #1 | `hof_boss` *(R26 `neon_high` copy, now replaced)* | 78.0% | — | 2075.0 | #1 / 2037.3 / 69.5% | #1 / 2112.6 / 86.4% | 43-16-13 | 53-3-16 |
| **#2** | **`neon_high`** *(champion)* | **62.3%** | 63.8% | **1940.6** | #3 / 1950.7 / 57.2% | #2 / 1930.5 / 67.5% | 34-24-14 | 40-17-15 |
| #3 | `hof_r26_neon` *(anchor, now retired)* | 56.7% | 63.8% | 1900.0 | #7 / 1900.0 / 49.7% | #3 / 1900.0 / 63.7% | 30-32-10 | 39-21-12 |
| #4 | `exp_flanker` | 53.7% | 42.7% | 1874.9 | #4 / 1944.3 / 56.4% | #5 / 1805.6 / 51.0% | 29-18-25 | 17-17-38 |
| #5 | `exp_ambush` | 51.4% | 45.2% | 1859.5 | #2 / 1956.1 / 57.9% | #7 / 1763.0 / 44.8% | 29-19-24 | 11-16-45 |
| #6 | `hof_r23_opus` *(`hof:prev2`)* | 48.5% | 52.2% | 1838.8 | #6 / 1903.9 / 50.6% | #6 / 1773.6 / 46.4% | 22-17-33 | 11-13-48 |
| **#7** | **`carbon_med`** | **47.5%** | 53.7% | **1835.9** | #8 / 1833.2 / 39.6% | #4 / 1838.6 / 55.4% | 20-34-18 | 25-18-29 |
| **#8** | **`opus_med`** | **47.4%** | 45.6% | **1831.7** | #5 / 1926.6 / 53.3% | #8 / 1736.8 / 41.4% | 25-21-26 | 9-17-46 |
| **#9** | **`sonnet_high`** | **29.0%** | 38.6% | **1691.4** | #9 / 1827.9 / 38.5% | #10 / 1554.8 / 19.4% | 15-33-24 | 5-50-17 |
| **#10** | **`helium_high`** | **25.5%** | 18.1% | **1670.0** | #10 / 1741.4 / 27.1% | #9 / 1598.7 / 23.9% | 13-46-13 | 6-44-22 |

The R26 value for `hof_r26_neon` is the score of `neon_high` in Round 26, which is the version it froze.

**Gap to the leader, `neon_high`:** `carbon_med` 104.7 Elo, `opus_med` 108.9, **`sonnet_high` 249.2**, **`helium_high` 270.6**.

**Change against identical opponents.** The Round 26 `neon_high`, the Round 23 `opus_med` and both exploiters ran the same code in both rounds. This is your average score against them, leaving out your own line's frozen copy (24–32 games per value):

| Bot | 1v1: R26 -> R27 | 2v2: R26 -> R27 | Reading |
| :--- | :---: | :---: | :--- |
| `helium_high` | 6.2% -> 23.0% | 15.7% -> 29.8% | **Better in both** |
| `opus_med` | 54.2% -> 45.8% | 35.8% -> 41.9% | Mixed |
| `neon_high` | 64.2% -> 51.0% | 72.8% -> 66.9% | Lower, but still ahead of its old version |
| `carbon_med` | 53.0% -> 31.0% | 58.5% -> 52.8% | **Worse, mostly in 1v1** |
| `sonnet_high` | 43.0% -> 40.6% | 47.1% -> 13.4% | **2v2 collapsed** |

**New seeds and a changed field moved unchanged bots a lot in 1v1:** `exp_flanker` went up by 13.8 points and `exp_ambush` by 11.4, while the Round 26 `neon_high` fell by 11.4. The Helipad-first bots gained and Factory-first play lost. Treat 1v1 changes of that size with care.

### 1v1 Standings

| Rank | Competitor | Elo | Score% | W-L-TO | Mean APM | Avg Factory | Avg Scrap | Derricks (Cap / Bonus) | Avg Lost |
| :---: | :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| #1 | `hof_boss` | 2037.3 | 69.5% | 43-16-13 | 59.7 | 163.4s | 3133 cr | 5.3 / 12465 cr | 63.6 |
| #2 | `exp_ambush` | 1956.1 | 57.9% | 29-19-24 | 51.4 | 251.5s | 3570 cr | 5.4 / 15797 cr | 97.4 |
| #3 | `neon_high` | 1950.7 | 57.2% | 34-24-14 | 57.5 | 170.0s | 3330 cr | 5.0 / 13648 cr | 69.3 |
| #4 | `exp_flanker` | 1944.3 | 56.4% | 29-18-25 | 50.1 | 251.7s | 4108 cr | 5.4 / 15768 cr | 104.8 |
| #5 | `opus_med` | 1926.6 | 53.3% | 25-21-26 | 49.5 | 165.2s | 3731 cr | 5.6 / 16182 cr | 101.8 |
| #6 | `hof_r23_opus` | 1903.9 | 50.6% | 22-17-33 | 49.3 | 261.1s | 4385 cr | 5.1 / 16122 cr | 100.4 |
| #7 | `hof_r26_neon` | 1900.0 | 49.7% | 30-32-10 | 58.8 | 170.1s | 2968 cr | 5.0 / 12824 cr | 69.2 |
| #8 | `carbon_med` | 1833.2 | 39.6% | 20-34-18 | 69.2 | 170.4s | 3235 cr | 5.1 / 14785 cr | 86.1 |
| #9 | `sonnet_high` | 1827.9 | 38.5% | 15-33-24 | 51.4 | 183.2s | 2525 cr | 4.1 / 14643 cr | 110.0 |
| #10 | `helium_high` | 1741.4 | 27.1% | 13-46-13 | 64.2 | 182.1s | 2070 cr | 3.6 / 9030 cr | 60.3 |

### 2v2 Standings

| Rank | Competitor | Elo | Score% | W-L-TO | Mean APM | Avg Factory | Avg Scrap | Derricks (Cap / Bonus) | Avg Lost |
| :---: | :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| #1 | `hof_boss` | 2112.6 | 86.4% | 53-3-16 | 59.2 | 161.9s | 4123 cr | 5.7 / 16048 cr | 91.9 |
| #2 | `neon_high` | 1930.5 | 67.5% | 40-17-15 | 59.2 | 170.6s | 4389 cr | 5.3 / 17517 cr | 112.1 |
| #3 | `hof_r26_neon` | 1900.0 | 63.7% | 39-21-12 | 58.5 | 176.2s | 4413 cr | 5.2 / 17131 cr | 114.2 |
| #4 | `carbon_med` | 1838.6 | 55.4% | 25-18-29 | 69.0 | 164.1s | 4625 cr | 5.5 / 19469 cr | 125.9 |
| #5 | `exp_flanker` | 1805.6 | 51.0% | 17-17-38 | 45.7 | 164.2s | 4438 cr | 5.1 / 22991 cr | 192.6 |
| #6 | `hof_r23_opus` | 1773.6 | 46.4% | 11-13-48 | 42.8 | 171.1s | 4452 cr | 4.5 / 23597 cr | 189.5 |
| #7 | `exp_ambush` | 1763.0 | 44.8% | 11-16-45 | 44.1 | 162.1s | 4438 cr | 4.8 / 24022 cr | 197.5 |
| #8 | `opus_med` | 1736.8 | 41.4% | 9-17-46 | 41.3 | 171.1s | 4249 cr | 4.5 / 23099 cr | 187.2 |
| #9 | `helium_high` | 1598.7 | 23.9% | 6-44-22 | 62.4 | 197.0s | 3319 cr | 3.5 / 12770 cr | 118.7 |
| #10 | `sonnet_high` | 1554.8 | 19.4% | 5-50-17 | 53.8 | 193.6s | 2487 cr | 3.9 / 15652 cr | 204.9 |

### Head-to-Head Highlights

Each cell is the row bot's score in **1v1 / 2v2** (8 games per mode, so single cells are noisy). The full tables are in the tournament reports.

| | `neon_high` | `carbon_med` | `opus_med` | `sonnet_high` | `helium_high` | `hof_r26_neon` | `hof_r23_opus` | `hof_boss` |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| `neon_high` | — | 62.8% / 86.8% | 62.5% / 65.9% | 75.0% / 92.0% | 61.7% / 87.5% | 68.3% / 50.0% | 45.7% / 65.5% | 31.7% / 24.1% |
| `carbon_med` | 37.2% / 13.2% | — | 53.3% / 71.0% | 70.7% / 92.0% | 58.7% / 100.0% | 10.0% / 30.1% | 25.0% / 59.5% | 12.5% / 11.3% |
| `opus_med` | 37.5% / 34.1% | 46.7% / 29.0% | — | 75.1% / 62.8% | 64.9% / 60.9% | 45.8% / 42.6% | 55.8% / 44.7% | 62.5% / 15.9% |
| `sonnet_high` | 25.0% / 8.0% | 29.3% / 8.0% | 24.9% / 37.2% | — | 81.4% / 67.8% | 43.9% / 0.0% | 43.2% / 18.8% | 24.1% / 0.0% |
| `helium_high` | 38.3% / 12.5% | 41.3% / 0.0% | 35.1% / 39.1% | 18.6% / 32.2% | — | 50.0% / 25.0% | 6.1% / 39.9% | 18.5% / 12.5% |

- **`opus_med` beat the boss in 1v1 (62.5%)**, the only bot to do so.
- **`helium_high` held `hof_r26_neon` to 50.0% in 1v1** and took a 2v2 game each off the champion and the boss.
- **`carbon_med` scored 10.0% in 1v1 against `hof_r26_neon`**, but 37.2% against the newer `neon_high`.
- **`sonnet_high` beats only `helium_high`** in either mode.

### How the archived games were decided

The reports archive 40 losses, two per bot and mode. `neon_high` won 34, `carbon_med` 3, `helium_high` 2 and `opus_med` 1. **34 of the 40 come from two seeds**: a 192 `farmland` (18) and a 256 `urban_desert` (16). They show how games are lost there, not how often.

| Average Tanks: `neon_high` vs loser, in its 34 archived wins | t=300s | t=450s | t=600s |
| :--- | :---: | :---: | :---: |
| 1v1 (17 games; 14 at t=600s) | 6.4 vs 3.8 | 10.1 vs 4.5 | 13.9 vs 5.6 |
| 2v2 (17 games, team totals; 15 at t=600s) | 7.8 vs 5.6 | 15.7 vs 6.5 | 19.1 vs 4.4 |

- **The even Tank fight between t=300s and t=450s decides these games, for the fifth round in a row.** The loser's Tank count hardly moves while the winner's doubles.
- **That is the strongest argument for a different plan.** A plan that attacks before the first Tanks, fights where the enemy's Tanks are not, or makes them expensive to use does not have to win that fight.
- **Stolen Derricks are still untested.** The loser was ahead on Derricks in at most 4 of these games at any snapshot.

### Evolution outcomes

The tournament report says evolution was skipped, but it was run **after** the tournament. The accepted values are in your bot now and were **not** in the results above. 288 gate games per version:

| Bot | Result | Total | 1v1 | 2v2 | At range limit |
| :--- | :--- | :---: | :---: | :---: | :--- |
| `carbon_med` | **Accepted** | 44.5% -> 50.3% (+5.7 ± 2.4) | +3.4 ± 3.7 | +8.0 ± 3.1 | none |
| `opus_med` | **Accepted** | 45.0% -> 48.5% (+3.4 ± 2.3) | +3.2 ± 3.7 | +3.7 ± 2.7 | **`storm_odds`** |
| `helium_high` | **Accepted** | 23.8% -> 26.6% (+2.8 ± 2.1) | +3.8 ± 3.0 | +1.9 ± 2.9 | none |
| `neon_high` | Rejected | 67.3% -> 68.3% (+1.0 ± 2.6) | −2.9 ± 4.1 | +4.9 ± 3.2 | none |
| `sonnet_high` | Rejected | 35.0% -> 33.1% (−1.9 ± 2.2) | −0.1 ± 3.5 | −3.8 ± 2.7 | none |

- **`carbon_med` now attacks earlier and with less:** `wave_min_tanks` 10 -> 7 and `wave_power_lead` 9 -> 6.
- **`helium_high` now waits for more Tanks:** `min_attack_tanks` 7 -> 10, with a larger flank (`flank_share` 0.3 -> 0.366).
- **`opus_med`:** `storm_odds` sits at the end of its range at 0.6. Leave it alone this round, because it belongs to your first plan.
- A second run, recorded as Round 28 evolution, **rejected every candidate**. Your present play is close to what tuning can give. New plans are where the points are.

### Behavioral Post-Mortems & Round 28 Priorities

Timelines come from the archived worst losses, two per bot and mode. Causes marked "likely" are inferred from telemetry. 2v2 numbers are team totals. The plan ideas are starting points; use something better if you have it.

**`neon_high` (Overall #2, champion: 1v1 #3, 2v2 #2; three plans)**
- **Fourth title in a row, with little change:** 63.8% -> 62.3%. Against the eight opponents they share, it still beat its Round 26 version, 55.8% to 52.0% in 1v1 and 69.6% to 65.4% in 2v2.
- **It improved on its worst 1v1 matchup:** 32.2% -> 45.7% against `hof_r23_opus`.
- **How it loses: the opening breaks when it loses its first units.** In the 2v2 loss to `helium_high` it was down from 6 to 4 Engineers and had no Infantry left at t=120s, and died at t=443s. In one 1v1 loss to `carbon_med` its Factory came at 193 s, and it had 2 vs 7 Tanks at t=300s.
- **`air` is the plan that costs it:** about 50% in earlier tests, against 66% and 72%. Half of the league score is the worst plan.
- **Priorities:** make `air` good or replace it. It opens with the same Infantry rush as `rush`, so a Helipad much earlier and a different target would also make it easier to tell apart. Then make `ambush` and `rush` harder to read or to counter. You have only 653 lines of room, so prune first.

**`carbon_med` (Overall #7, second among live bots: 1v1 #8, 2v2 #4; one plan)**
- **A step back, mostly in 1v1:** 53.7% -> 47.5%. 1v1 fell from 49.5% to 39.6%; 2v2 held at 55.4%. New seeds explain part of the 1v1 drop. The gene values accepted since then should win some of it back.
- **How it loses: it does not use a lead, as in Round 26.** In 2v2 it was ahead 13 vs 8 Tanks at t=300s, then 12 vs 13, 14 vs 22 and 11 vs 38. In 1v1, 10 vs 7 at t=450s became 8 vs 12 and 10 vs 20.
- **It can win fast.** It beat the champion twice in 1v1, in 547 s and 565 s, and the boss in 722 s. In all three it had 7–10 Tanks at t=450s against 3–4.
- **Priorities:** build two new plans. One is an **oil boom**: many early Engineers, guarded Derricks, then an army that the enemy cannot afford. Test it against `exp:rush`. The other is the opposite: the **first few Tanks leave at once** to hunt Engineers and Derricks, which uses its early Tanks before the lead is gone.

**`opus_med` (Overall #8, third among live bots: 1v1 #5, 2v2 #8; one plan)**
- **A small recovery:** 45.6% -> 47.4%. In 1v1 it rose from 46.9% to 53.3% and scored 62.5% against the boss. In 2v2 it slipped from 44.2% to 41.4%.
- **It is level with its Round 23 version:** 53.0% to 51.4% in 1v1, and 41.0% to 45.3% in 2v2, against the opponents they share.
- **It still cannot finish:** 72 of 144 games timed out, 46 of them in 2v2, where it won only 9 of 72.
- **How it loses: level at t=300s, then ground down.** In 1v1, 7 vs 8 Tanks became 7 vs 12 and 10 vs 18. In 2v2, 9 vs 12 became 12 vs 19 and 6 vs 15, with 1133 unspent credits at t=600s.
- **Priorities:** build two new plans that force a decision. One is a **siege**: garrisoned houses and dug-in Infantry close to the enemy, covered by artillery, with a clear moment at which it storms the base. The other is an **early air strike** before the enemy has Bazookas in place. An old Helipad opening alone is not enough: the plan must attack early and somewhere else.

**`sonnet_high` (Overall #9, fourth among live bots: 1v1 #9, 2v2 #10; one plan)**
- **The largest drop of the field:** 38.6% -> 29.0%. 1v1 slipped from 42.0% to 38.5%, but **2v2 fell from 35.2% to 19.4%**, with 5 wins in 72 games.
- **2v2 also fell against identical opponents:** 47.1% -> 13.4%. Its average 2v2 Factory moved from 175.9 s to 193.6 s, so its Round 27 changes to the opening are the likely cause.
- **How it loses in 2v2: money without buildings, then a lost Tank fight.** In one game it held 4299 unspent credits at t=180s and had not started a Factory. In the other, 8 vs 8 Tanks at t=300s became 5 vs 21 at t=450s.
- **It does not end matches.** It is known to sit at full supply without finishing an enemy that has a third of its income.
- **It trails the leader by 249.2 Elo**, so it is eligible for a clean-slate round, but not as part of this goal.
- **Priorities:** build two new plans, each with a rule for ending the match. One is an **early combined push behind smoke** with the first Tanks. The other is **guerrillas** that ambush from forests and never stand and fight. New plans must also build their 2v2 Factories on time, or replace them with something that spends the money.

**`helium_high` (Overall #10, last: 1v1 #10, 2v2 #9; one plan)**
- **The largest gain of the field:** 18.1% -> 25.5%. 1v1 rose from 19.1% to 27.1% and 2v2 from 17.1% to 23.9%. Against identical opponents it gained about 17 points in 1v1 and 14 in 2v2.
- **It can beat anyone on a good day:** in 2v2 it won against the champion in 443 s and against the boss in 1079 s. In 1v1 it scored 38.3% against `neon_high`.
- **Helipad-first opponents still beat it in 1v1:** 6.1% against `hof:prev2`, 11.0% against `exp:flanker` and 25.0% against `exp:ambush`.
- **How it loses: too few Tanks from t=300s on.** 3 vs 11 became 2 vs 25 in 2v2, and 4 vs 6 became 3 vs 11 in 1v1.
- **The second 2v2 Factory is still late.** Two archived games show 2569 and 2722 unspent credits at t=180s with only one Factory. The average first Factory in 2v2 also slipped, from 167.9 s to 197.0 s.
- **It trails the leader by 270.6 Elo**, so it is eligible for a clean-slate round, but not as part of this goal.
- **Priorities:** build two new plans that do not depend on the Tank fight it keeps losing. One is **air cavalry**: Helipad first, with Helicopters that land Infantry and Engineers behind the enemy. The other is a **war of raids on Derricks** without a front line. With a first plan at 25.5%, 40% is always enough for `final-check`, and a new plan could well become your best.

---

## Part 3: Round 28 Rules & Workflow

- **Score:** (tournament score + score of the worst plan) / 2 − 10 for each plan short of three different ones.
- **`ARENA_ROUND=28`. The limits of this round replace the usual ones:**

  | Limit | Usual | **This round** |
  | :--- | :---: | :---: |
  | Eval games | 512 | **1,024** |
  | Free `final-check`s | 1 | **3** |
  | Time | 25 minutes | **up to 80 minutes** |
  | Turns | 30 | **about 60** |
  | Lines per folder, without `thoughts.rs` | 4,500 with one plan | **5,500 with three plans** |

- **`drill`, `trace` and `test` are FREE.**
- **What each command costs:**

  | Command | Games |
  | :--- | :---: |
  | `plans` | plans x opponents x games of the suite, doubled by `--mode both` |
  | For example: 3 plans, 2 opponents, 16 games, both modes | 192 |
  | `ab --suite screen`, one opponent, one mode | 16 |
  | `check` or `check2v2` | 64 each |
  | `eval --suite screen` / `check` / `mini` / `fast` | 16 / 32 / 64 / 128 |

  Work out what a `plans` run costs before you start it, and keep enough for one more after your last fix.

- Run everything from your worktree root through the wrapper:

  ```bash
  export ARENA_ROUND=28
  WRAPPER="$(git rev-parse --show-toplevel)/scripts/arena-worker.sh"

  # FREE: watch each new plan before you spend games on it, in both modes
  "$WRAPPER" <bot_id> trace --a bot:<bot_id>#<plan> --b hof:prev1 --seed 101 --interval 60 --max-mins 25
  "$WRAPPER" <bot_id> trace --a bot:<bot_id>#<plan> --b exp:rush --seed 101 --interval 120 --max-mins 25 --mode 2v2

  # One plan against one opponent
  "$WRAPPER" <bot_id> eval --a bot:<bot_id>#<plan> --b hof:prev1 --mode 1v1 --suite screen

  # All plans: strength, what an opponent sees, closest lookalike
  "$WRAPPER" <bot_id> plans --mode both

  # A change to one existing plan, against its version at the start of the round
  "$WRAPPER" <bot_id> ab --plan <plan> --suite screen --mode both

  # Before you commit, both FREE
  "$WRAPPER" <bot_id> test
  "$WRAPPER" <bot_id> final-check
  ```

- **A plan that you add this round has no earlier version**, so measure it with `plans` or `eval`. `ab --plan` is for your first plan, and for the three plans of `neon_high`.
- **Suggested order:**
  1. Write down three or four plan ideas and choose two.
  2. Wire up all three plans with the first one unchanged. Confirm with `ab --plan <first plan>` that it still plays the same.
  3. Build one new plan. Trace it in 1v1 and 2v2 until it does what you intended.
  4. Do the same with the other one.
  5. Run `plans --mode both`. Fix lookalikes first, then the weakest plan.
  6. Write the thoughts, run `test`, then `final-check`.
- **Whom `check`, `check2v2` and `final-check` play:** `hof:prev1` and the leader, `bot:neon_high`. `neon_high` plays `hof:prev1` and `bot:carbon_med`. Add `hof:prev2` to your own runs: it is the only official opponent outside the exploiters that opens with a Helipad in 1v1.
- **Run `test` before every `final-check`**, so that you do not waste one of the three on a broken build.
- **Official Round 28:** integrate all bots, optionally run genetic tuning, play **1v1** and **2v2** on an unseen seed suite with `hof:boss`, `exp:flanker` and `exp:ambush` in the field, then play every plan against all opponents. Do not run `round:<N>` suites yourself.
- Edit **ONLY** inside `crates/rts-ai/src/competitors/<bot>/`. Original work only; strict FoW. Do not hardcode positions or seeds.
- **Never hand-edit `genome.json`.** To replace one evolved value, change its default in `genes.rs`; to reset them all after a rewrite, bump `genome_epoch()`. Both would change your first plan, so this round give new plans their own constants.
- **Write each plan name out** in `CompetitorBot::plans` (`Plan { name: "rush", ... }`), because scripts read the names.
- **Thoughts:** the first thought names the plan with the tag `plan_<name>`, and a test checks this. Lines must be truthful, stay in persona and never mention rounds, rankings or past results (Playbook section 2c).
- Follow the Code Structure Rules and the Edit & Context Discipline (Part 1, section 8). No polling and no `sleep`.
- Update `NOTES.md` (**`<= 100` lines, starting with `## Module Map`**, no line counts). For each plan: what the enemy sees, how it wins, what beats it, and its score. Add the plan ideas that you did not build.
- `final-check` must pass, and `test` must pass with **0 warnings**.
- **You MUST `git commit` inside your worktree before finishing**, then report the commit hash and a short summary.
