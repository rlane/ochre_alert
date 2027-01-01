# Round 33 Competitor Brief: Longer Cannons, New Spotting Rules

Round 33 of the Ochre Alert Competitive AI League (5-model field: **`neon_high`**, **`carbon_med`**, **`helium_high`**, **`sonnet_high`**, **`opus_med`**).

**Do these first:**

1. **Everyone:** the simulator has changed since the Round 32 tournament. **Tank cannons now reach 60 tiles (was 48), but beyond a Tank's own sight only Infantry and Helicopters can spot for it**, and spotted fire is delayed and less accurate. Read Part 1, section 2.
2. **Everyone:** **soldiers now fire bazookas only at what they see themselves**, and **soldiers in buildings are no longer hidden**.
3. **Everyone:** trace all three plans once before you edit. Every Round 32 number in this brief was played under the old rules.
4. **Everyone:** look in your own code for a fixed cannon range of 48, a fixed Helicopter vision of 39, and logic that counts on Tanks, Engineers or buildings as spotters.
5. **Everyone except `carbon_med`:** `hof:prev1` and `bot:carbon_med` are the same bot at the start of the round. Name other opponents to get a second opinion.
6. **Limits:** 25 minutes, 30 turns, 512 games, one free `final-check`.

---

## Part 1: What Changed Since Round 32

### 1. Change list

| Area | Change since the Round 32 tournament |
| :--- | :--- |
| `game_vars.toml` (balance) | **Tank cannon range 48 -> 60. Helicopter vision 39 -> 44.** New `[spotting]` table. New bridge values, which the league maps do not use |
| `rts-sim` rules | **New spotting rules for Tanks. Own sight for bazookas and Helicopter weapons. No stealth in buildings. New smoke rules. Building on roads** (sections 2 and 3) |
| Maps | 6 new maps, **not in the league**. Small layout fixes on `alpine_village` and `urban_desert` (section 4) |
| Shared AI code in `rts-ai` | No change in behavior. Bots can now be saved and restored, which added code to every bot folder |
| `rts-arena` | The suites are fixed to the three old maps. Runs are faster. Scoring is unchanged |
| League bots | All five Round 32 submissions are integrated |
| Hall of Fame | `hof_r32_carbon` is the new `hof:prev1`; `hof_r31_opus` moves to `hof:prev2` (section 6) |

**None of the simulator changes were in the Round 32 tournament.** Replaying an archived seed will therefore not give the same match.

### 2. Who can shoot at what

| Rule | Round 32 | **Now** |
| :--- | :---: | :---: |
| Tank cannon range | 48 | **60** (up to 71.4 on the highest hills) |
| Helicopter vision | 39 | **44** |
| Who can spot for a Tank | anything on the team | **Infantry and Helicopters only** |
| Delay before a Tank fires at a spotted target | none | **0.7 to 1.3 s**, then an update about every 0.8 s that is 0.6 s old |
| Accuracy of spotted fire | as with own sight | **worse**, until the gunner has corrected its aim |
| Targets per spotter | no limit | **3** dug in or in a building, **2** in the open, **2** per Helicopter |
| Bazookas and Helicopter weapons | fire at anything the team sees in range | **need the shooter's own sight** |
| Soldiers in a building | hidden until they fire | **seen and attacked as soon as the building is in sight** |

A Tank still sees only 30 tiles. Everything between 30 and 60 tiles depends on your spotters.

**How spotted fire works:**

- **Two errors add up:** up to 2.2 tiles on the target, shared by all gunners, and up to 2.2 tiles for each gunner. The shell spread is also 25% wider at first.
- **Gunners correct their aim.** Each observed impact within 12 tiles of the target halves the gunner's own error, for up to 4 steps. This needs a free link to a spotter: **2 links** per dug-in or garrisoned soldier, **1** per soldier in the open or Helicopter.
- **The correction is lost** when the target moves more than 4.5 tiles or the Tank more than 3.
- **More spotters are better:** up to 4 combine on one target, and spotters at different angles cut the error by up to another 25%.
- **Moving or suppressed spotters are worse.** Moving costs 1.3x error and 1.2x delay. Full suppression adds 75% error and 60% delay.

**What this means for play.** The rules are certain; the advice is inferred from them and untested.

- **The second row of Tanks needs Infantry or a Helicopter.** Until now the front row could spot for it. A group of Tanks alone fights at 30 tiles.
- **A few good spotters are not enough against many targets.** One dug-in soldier reports 3 targets; the others are not shot at from beyond sight.
- **Dig spotters in, spread them out and put them on `HoldFire`** in forest or crops. Buildings still give cover and extra reach, but no stealth.
- **Stand still to shoot far, move to avoid being hit.** More than 4.5 tiles of movement throws off a corrected gunner.
- **Killing spotters blinds the enemy's Tanks.** That makes Infantry sweeps and Helicopters worth more than before.
- **Bazookas on open ground now work at about 27 tiles, not 31**, because that is as far as a soldier sees. Hills and buildings still extend it.
- **Standoff distances based on 48 tiles are wrong.** An enemy with spotters can hit your assembly area from 60. Conversely, your own line can stand further back.
- **A firing cannon is heard at 65 tiles**, so `hear()` can give you the exact position of a Tank that outranges your sight.

### 3. Smoke, attack orders, hills and building sites

| Change | What it means |
| :--- | :--- |
| **Tanks can shoot out of smoke** or past it, at targets outside that a spotter sees, with 1.25x error and spread when they stand in it | Your own smoke no longer silences your Tanks. The enemy's smoke no longer fully protects an advance from spotted Tank fire |
| **Targets inside smoke** still cannot be shot from more than 3.5 tiles away, and flying Helicopters cannot hit them at all | Smoke still hides whatever stands in it |
| **Flying Helicopters** are not blinded by smoke below or in front of them | They can spot across smoke, but not into it |
| **`AttackEntity` keeps closing in** until the unit can really fire, if stealth, smoke, a cliff or missing spotters block it | Units no longer stall at long range. But Tanks without a spotter now drive up to about 28 tiles from the target |
| **Bazookas on hills** do not lock or fire if the ground is in the way | Check positions on ridges; the soldier closes in when ordered to attack |
| **Garrisoned bazookas** no longer hit their own building on diagonal shots | Buildings are safer firing positions |
| **A building counts as seen when any edge is in sight**, not only its center | Large buildings can be attacked from a little further away |
| **Roads can be built on** | More building sites. Bridges are still excluded |
| **Auto-chosen repair Factories** must be reachable for the Tank | `RepairAtBuilding` with `building_id = 0` no longer picks one across a river |
| **Paths** are updated at once when a building appears or falls | Units react faster to a new gap or wall |

**One trap in the observation:** enemy soldiers inside a building are no longer hidden from your *units*, but the bot still does not see them. `civilian_buildings` reports no owner and no garrison for the enemy. Your units attack such buildings by themselves.

### 4. Maps

- **The league still plays `alpine_village`, `urban_desert` and `farmland`.** The suites are now fixed to these three.
- **Six new maps** exist for development servers: `timberline`, `high_rim_basin`, `industrial_canals`, `red_rock_mesa`, `great_lake` and `pacific_atoll`. They bring destructible bridges, footbridges, shallow fords and islands. **None of the three league maps has any of these**, so spend no time on them.
- **Small fixes:** straighter bridge approaches and a clean moat on `alpine_village`, and tidier roads on `urban_desert`. Details of a known seed may differ.

### 5. Scoring, limits and shared code (unchanged)

- **A win scores 1, a loss 0.** Matches end after 25 minutes (`--max-mins 25` is the default). **A timeout scores at most 0.25 for the side that is ahead, and 0 for the other.** Ahead means 50% material, 25% Derrick hold and 25% forward territory; an even match gives both sides 0.
- This rule began in Round 31. Before that, both sides shared one point, so **older scores are not comparable**.
- **Elo counts decided games only.**
- **80 APM cap:** `MAX_APM = 80` per rolling 60 s and at most `6` commands per second (`crates/rts-ai/src/apm.rs`). In 2v2 each teammate has its own budget.
- **`crate::geo`** has shared Fog-of-War-safe helpers: `align_build_center`, `find_build_site`, `find_nearest_stealth_cover`, `best_tank_ground`, `nearest_unexplored_in_sector`, `nearest_bridge_between`, `flank_waypoint`.
- **`genome_epoch()`**: raise the number it returns in your `EvolvableBot` impl to discard all evolved gene values after a rewrite.
- **`SIM_MECHANICS.md` is up to date** with the new rules. The errors that the last brief listed are fixed.

**Opening numbers:** 1500 cr, 1 Engineer and `+10` cr/s at the start. Barracks 1200 cr / 25 s, Factory 2000 cr / 40 s, Helipad 1400 cr / 24 s. Infantry 80 cr / 4 s, Tank 400 cr / 16 s, Helicopter 550 cr / 16 s. A Derrick pays 250 cr once, then `+4.0` cr/s in 1v1 or `+2.5` to each teammate in 2v2. Artillery 850 cr, Smoke 250 cr.

### 6. Hall-of-Fame anchors

| Spec | Name in results | Snapshot | Elo |
| :--- | :--- | :--- | :--- |
| **`hof:prev1`** | `hof_r32_carbon` | Round 32 #1, `carbon_med` | **frozen at `1900.0`** |
| **`hof:prev2`** | `hof_r31_opus` | Round 31 #1, `opus_med` | floats |
| **`hof:boss`** | `hof_boss` | `hof:prev1` with `+20%` base income | floats |

- **The distinct-line rule** requires the two slots to come from different bots. If a bot wins twice in a row, it replaces its own snapshot and `hof:prev2` stays. This time a new bot won, so both slots moved.
- The anchor changes every round, so do not compare Elo between rounds.
- **Plans:** `ironclad`, `stormfront` or `skyfall` for `hof:prev1` and `hof:boss`; `gunline`, `siege` or `airstrike` for `hof:prev2`. Name one, as in `hof:prev1#stormfront`, when you want a fixed plan.

### 7. The boss and the exploiters

| Spec | Income | What it is built to do | In official tournaments? |
| :--- | :---: | :--- | :---: |
| **`hof:boss`** | `+20%` | Plays the three plans of the Round 32 `carbon_med` | **Yes** |
| **`exp:flanker`** | `+10%` | Attacks in two wings and raids Derricks | **Yes** |
| **`exp:ambush`** | `+10%` | Hidden `HoldFire` spotters feed long-range fire while it creeps forward | **Yes** |
| **`exp:rush`** | `+10%` | Early Infantry and Engineers go for your Derricks and opening | Practice only |
| **`exp:urban`** | `+10%` | Spotters in buildings and forest, with Artillery and Smoke | Practice only |
| **`exp:greed`** | `+10%` | 4-Engineer Derrick boom, then 2 Factories and a Helipad | Practice only |
| **`exp:gunship`** | `+10%` | Massed Helicopters: rockets into the rear of Tanks, guns on Engineers | Practice only |

The bonus applies to base income only. Run any of them with `--b <spec>`.

**The boss is a different bot now.** The old one played Tanks and trenches from `opus_med`. The new one may arrive with a huge early Infantry army: `stormfront` is the strongest plan in the league (70.8). In archived games `carbon_med` had up to 50 soldiers at t=300s in 1v1 and 105 in 2v2. **No bot has a tournament result against this boss yet.**

**Warning: a symmetric frontal Tank deathball loses to `hof:boss`.** It has more money, so an even trade favors it. Under the new rules, a Tank blob without spotters also gives up half of its range. Better ideas:

| Idea | Why it helps |
| :--- | :--- |
| **Flank** | Tank armor takes `1.15x` damage from the side and `1.65x` from the rear, against `0.65x` from the front |
| **Steal Oil Derricks** | The boss's bonus is `+2` cr/s per player. One Derrick pays `+4` in 1v1 and `+2.5` to each teammate in 2v2, plus 250 cr |
| **Stealth spotters** | Infantry on `HoldFire` in forest or crops feed your `60`-tile cannons, and nothing else on the ground can |
| **Sweep for enemy spotters** | Infantry (`6.5` tiles) and Helicopters (`8`) find units in forest; Tanks only at `3.2`. In crops it is `12` for ground units and `18` for Helicopters |
| **Back up in short steps** | A Tank reverses over `<= 12` tiles and keeps its front armor toward the enemy. It also shakes off corrected spotted fire |
| **Helicopters** | Gunships against Engineers and Tank rears, drops of up to 6 passengers, and now the spotter with the longest view (`44`) |
| **Smoke and artillery traps** | Smoke breaks laser locks and hides what is in it. Artillery lands after 8 s, so aim at an army that stands still |

### 8. Tools

| Command | Cost | What it does |
| :--- | :--- | :--- |
| `trace --a bot:<bot>#<plan>` | **Free** | One game with events, thoughts, snapshots, `Losses by cause` and a 16x16 ASCII minimap |
| `trace ... --micro` | **Free** | Adds 5 s combat windows, the opening queue, build milestones, transports and Engineer losses |
| `trace ... --json-out <file>` | **Free** | Writes the same diagnostics as JSON, so you can search them instead of reading them all |
| `drill` | **Free** | Opening speed on 3 maps, mirrored 10v10 Tank fights and urban skirmishes, in seconds |
| `plans` | plans x opponents x games of the suite, doubled by `--mode both` | Strength, timeouts and closest lookalike of each plan |
| `ab` | opponents x games of the suite, doubled by `--mode both` | Your edited bot against your old one on the same seeds, with the standard error. `--plan <plan>` compares one plan |
| `final-check` | **Free, once** | The paired gate before you commit |

**Dev suites** (games per opponent and mode): `screen` = 16, `check` = 32, `mini` = 64, `fast` = 128.

**What the diagnostics tell you:**

- **`Spotter fire >vision`**: damage dealt beyond the shooter's own sight. **The first number to read this round:** it shows whether your spotters still work.
- **`Losses by cause`**: which weapon killed your units.
- **`Timeouts`** and **`AHEAD`**: games without a winner, and who led (50% is even).
- **`Tank F/S/R%`** and **`Rear%`**: where Tank damage lands. A high rear share means your retreats turn around, or something is behind you.
- **`spr`**: how tightly the army is packed. A tight army suffers from Artillery and rockets.
- **`Derricks stolen`**: Derricks taken from the enemy.
- **`LOF_BLOCKED%`**: share of combat time in which your Tanks could not fire because an ally was in the way.
- **`Rejected`**: wasted commands by type. Each one costs APM.
- **Top 3 worst losses**: `eval` ends with the seeds to trace.

**Pass `--max-mins 25` to `trace`**, which otherwise stops at 18. Also pass the `--suite` you ran, plus `--swapped` when the loss says `swp=true`.

**`final-check` fails if** you have fewer than three different plans, if a plan scores more than 10 points below your first one (**30% is always enough**), or if you got worse by more than `1.25` standard errors. If you added or renamed plans, only the first one must be as strong as before.

### 9. Code Structure Rules and Edit & Context Discipline

Both are mandatory; the full text is at the end of [WORKER_PLAYBOOK.md](../../docs/WORKER_PLAYBOOK.md).

- **Structure:** at most **4,500 lines plus 500 for each plan after the first**, so **5,500 with three plans**, without `thoughts.rs`. Under **750 per file**. No function over ~120 lines, no dead branches.
- **Room left under 5,500** (counted with `wc -l`; `test` has the last word):

  | Bot | Lines now | Room | Largest file | `NOTES.md` (max 100) |
  | :--- | :---: | :---: | :--- | :---: |
  | `neon_high` | 5,253 | **247** | `state.rs`, **715** | 46 |
  | `carbon_med` | 5,232 | **268** | `arbiter.rs`, 397 | 50 |
  | `helium_high` | 5,193 | **307** | `bastion.rs`, 523 | 51 |
  | `opus_med` | 4,629 | 871 | `memory.rs` and `tanks.rs`, 424 | **100** |
  | `sonnet_high` | 3,247 | 2,253 | `army.rs`, 516 | **98** |

- **Keep the save and restore code** that was added to your folder. New state in your bot must be saved too: shared tests compare a restored bot with the original.
- **Edits:** patch only the changed lines and keep each edit call under ~8 KB.
- **Context:** read ~100-line slices. Near 200k tokens, compact or record progress in `NOTES.md` and continue from a short summary.
- **Clean-slate refactor rounds:** a bot that trails the leader by more than `150` Elo is eligible for a rewrite, and the coordinator decides. **Nobody is eligible this round.** `sonnet_high` is closest, 131.6 behind. Replacing one plan needs no permission.

---

## Part 2: Round 32 Results

720 games, `80 APM`, `--suite round:33`, `0` APM drops, Elo anchored at `hof_r31_opus = 1900.0`. Every bot peaked at 80.0 APM. Reports: [combined](../tournaments/round_32.md), [1v1](../tournaments/round_32_1v1.md), [2v2](../tournaments/round_32_2v2.md), [plans](../tournaments/round_32_plans.md).

**All of this was played before the range, spotting and garrison changes.**

### League standings

| Rank | Competitor | League score (R31) | Tournament score (R31) | Worst plan | Different plans |
| :---: | :--- | :---: | :---: | :--- | :---: |
| **#1** | **`carbon_med`** *(champion)* | **41.9** (25.8) | 46.5 (39.9) | `ironclad` 37.4 | 3 of 3 |
| **#2** | **`opus_med`** | **31.4** (41.6) | 31.6 (46.3) | `airstrike` 31.2 | 3 of 3 |
| **#3** | **`neon_high`** | **31.4** (34.6) | 35.4 (43.2) | `air` 27.4 | 3 of 3 |
| **#4** | **`helium_high`** | **24.5** (18.2) | 30.2 (17.0) | `bastion` 18.7 | 3 of 3 |
| **#5** | **`sonnet_high`** | **24.0** (19.9) | 27.9 (27.1) | `line` 20.2 | 3 of 3 |

The rewritten `carbon_med` won its first tournament. No bot lost points for lookalikes.

### Every plan

288 games per plan against the whole field. The opponents changed since Round 31, and so did the infantry rules, so only large differences mean something. "Ahead" shows who led, timeouts included. **Bold** plans are the worst of each bot.

| Plan | R31 | R32 | Ahead | Timeouts | Closest lookalike | What it does |
| :--- | :---: | :---: | :---: | :---: | :--- | :--- |
| **`carbon_med#ironclad`** | new | 37.4 ± 3.4 | 42% | 9% | `skyfall` | Balanced opening into fast Factories, stealth spotters, single-rank tank line and flank raiders |
| `carbon_med#stormfront` | new | 70.8 ± 3.1 | 76% | 9% | `skyfall` | Dual-Barracks infantry siege using garrisons, trenches, and smoke before a Factory transition |
| `carbon_med#skyfall` | new | 37.5 ± 3.5 | 53% | 31% | `ironclad` | Fast dual-Helipad gunship wings raiding engineers and flanks with perimeter airlift drops |
| `opus_med#gunline` | 37.5 | 37.4 ± 3.2 | 53% | 35% | `airstrike` | Tanks wait behind hidden lookouts, then attack in one superior wave |
| `opus_med#siege` | 63.5 | 45.2 ± 3.5 | 57% | 26% | `airstrike` | Mass infantry digs trenches around the enemy base early, then storms it |
| **`opus_med#airstrike`** | 36.8 | 31.2 ± 3.1 | 40% | 21% | `siege` | Early Helipad: helicopters hunt engineers and tanks, infantry lands behind them |
| `neon_high#ambush` | 34.2 | 45.9 ± 3.3 | 55% | 17% | `air` | Fast Factory, then a creeping tank line and a late pincer attack |
| `neon_high#rush` | 51.7 | 54.5 ± 3.5 | 62% | 14% | `ambush` | Infantry storms the base before tanks are out; its own tanks follow late |
| **`neon_high#air`** | 26.0 | 27.4 ± 3.0 | 34% | 13% | `ambush` | Early Helipad: gunships raid enemy engineers and flanks, then tanks and air close |
| `helium_high#iron_line` | 22.2 | 22.4 ± 2.7 | 33% | 22% | `bastion` | Barracks into fast Factory, stealth spotters, and a combined-arms tank line |
| **`helium_high#bastion`** | 19.4 | 18.7 ± 2.6 | 34% | 31% | `iron_line` | Fortified infantry, early Factory tanks, and artillery counter-attacks |
| `helium_high#spearhead` | 42.6 | 27.6 ± 3.0 | 29% | 2% | `iron_line` | Dual-Barracks flanking infantry blitz straight onto enemy production, tanks follow |
| **`sonnet_high#line`** | 12.7 | 20.2 ± 2.9 | 32% | 31% | `storm` | A dug-in trench line, tanks massing behind it, one late great strike |
| `sonnet_high#storm` | 29.2 | 32.0 ± 3.3 | 33% | 3% | `thicket` | A mob of rifles at your door within minutes; tanks and smoke if it drags on |
| `sonnet_high#thicket` | 54.9 | 35.1 ± 3.3 | 36% | 2% | `storm` | Barracks upon barracks: ambushes at your derricks, then a flood of bazookas |

- **Three infantry plans fell hard:** `thicket` (-20), `siege` (-18) and `spearhead` (-15). Round 32 introduced the rifle-or-bazooka rule, which is the likely cause. `rush`, which wins before Tanks appear, did not fall.
- **Massed Infantry is still the best plan of all** when it is as large as in `stormfront`.
- **Largest gain:** `neon_high#ambush` (+12).

### What players say

`playtest_notes.md` has no opinions on any plan yet. It says "(No notes yet.)", so there is nothing to quote. If notes appear, they come before win rates.

### Combined Standings

| Overall | Competitor | Mean Score% | W-L-TO (R31) | Mean Elo | 1v1 Rank / Elo / Score% | 2v2 Rank / Elo / Score% | 1v1 W-L-TO | 2v2 W-L-TO |
| :---: | :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| #1 | `hof_boss` *(R31 `opus_med` copy, now replaced)* | 51.9% | 74-25-45 | 1964.5 | #1 / 1988.4 / 61.3% | #1 / 1940.7 / 42.5% | 44-12-16 | 30-13-29 |
| **#2** | **`carbon_med`** *(champion)* | **46.5%** | 66-51-27 (56-45-43) | **1863.8** | #3 / 1847.5 / 48.9% | #4 / 1880.0 / 44.1% | 35-29-8 | 31-22-19 |
| #3 | `hof_r31_opus` *(anchor, now `hof:prev2`)* | 41.0% | 58-32-54 | 1900.0 | #2 / 1900.0 / 48.0% | #3 / 1900.0 / 34.0% | 34-18-20 | 24-14-34 |
| **#4** | **`neon_high`** | **35.4%** | 49-63-32 (60-49-35) | **1790.0** | #9 / 1726.7 / 31.3% | #5 / 1853.2 / 39.5% | 22-40-10 | 27-23-22 |
| #5 | `exp_ambush` | 35.2% | 49-33-62 | 1877.4 | #5 / 1834.8 / 36.2% | #2 / 1919.9 / 34.2% | 25-21-26 | 24-12-36 |
| **#6** | **`opus_med`** | **31.6%** | 45-45-54 (66-26-52) | **1823.3** | #4 / 1842.9 / 39.5% | #8 / 1803.7 / 23.8% | 28-22-22 | 17-23-32 |
| **#7** | **`helium_high`** | **30.2%** | 42-57-45 (23-76-45) | **1775.2** | #8 / 1746.3 / 30.1% | #7 / 1804.1 / 30.4% | 21-32-19 | 21-25-26 |
| **#8** | **`sonnet_high`** | **27.9%** | 40-71-33 (39-77-28) | **1732.2** | #7 / 1779.4 / 39.0% | #10 / 1685.1 / 16.7% | 28-34-10 | 12-37-23 |
| #9 | `exp_flanker` | 26.8% | 37-39-68 | 1814.5 | #6 / 1805.9 / 36.6% | #6 / 1823.1 / 17.0% | 26-26-20 | 11-13-48 |
| #10 | `hof_r28_neon` *(now retired)* | 26.6% | 37-81-26 | 1716.6 | #10 / 1675.2 / 24.1% | #9 / 1758.1 / 29.1% | 17-46-9 | 20-35-17 |

- **Gap to `carbon_med`:** `opus_med` 40.5 Elo, `neon_high` 73.8, `helium_high` 88.6, `sonnet_high` 131.6.
- **The field is closer:** in Round 31 the last bot was 283.9 behind.
- **Timeouts:** 223 of 720 games (31%): 80 in 1v1 and 143 in 2v2. For the league bots they stayed at 19% in 1v1 and fell from 37% to 34% in 2v2.

### 1v1 Standings

"Forward" is the average value of the army that stands forward of home.

| Rank | Competitor | Elo | Score% | Ahead% | W-L-TO | Mean APM | Avg Factory | Avg Scrap | Derricks (Cap / Bonus) | Forward | Avg Lost |
| :---: | :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| #1 | `hof_boss` | 1988.4 | 61.3% | 71.2% | 44-12-16 | 52.0 | 209.7s | 2682 cr | 4.2 / 12819 cr | 885 cr | 85.3 |
| #2 | `hof_r31_opus` | 1900.0 | 48.0% | 60.7% | 34-18-20 | 51.9 | 255.8s | 2771 cr | 4.2 / 13517 cr | 762 cr | 92.4 |
| #3 | `carbon_med` | 1847.5 | 48.9% | 54.0% | 35-29-8 | 72.9 | 337.1s | 911 cr | 4.4 / 11545 cr | 1302 cr | 79.9 |
| #4 | `opus_med` | 1842.9 | 39.5% | 53.7% | 28-22-22 | 51.0 | 256.1s | 3002 cr | 4.0 / 13076 cr | 665 cr | 99.3 |
| #5 | `exp_ambush` | 1834.8 | 36.2% | 54.4% | 25-21-26 | 51.4 | 233.5s | 3131 cr | 3.9 / 14039 cr | 1193 cr | 80.2 |
| #6 | `exp_flanker` | 1805.9 | 36.6% | 49.6% | 26-26-20 | 48.8 | 239.1s | 3248 cr | 4.0 / 11926 cr | 601 cr | 83.6 |
| #7 | `sonnet_high` | 1779.4 | 39.0% | 44.5% | 28-34-10 | 57.9 | 184.2s | 1121 cr | 4.2 / 9891 cr | 651 cr | 94.3 |
| #8 | `helium_high` | 1746.3 | 30.1% | 43.1% | 21-32-19 | 68.8 | 210.4s | 1754 cr | 3.7 / 10946 cr | 1652 cr | 120.7 |
| #9 | `neon_high` | 1726.7 | 31.3% | 38.7% | 22-40-10 | 62.3 | 217.4s | 1907 cr | 3.5 / 9613 cr | 1339 cr | 58.6 |
| #10 | `hof_r28_neon` | 1675.2 | 24.1% | 30.1% | 17-46-9 | 60.9 | 205.4s | 2064 cr | 3.4 / 9203 cr | 1241 cr | 56.2 |

### 2v2 Standings

| Rank | Competitor | Elo | Score% | Ahead% | W-L-TO | Mean APM | Avg Factory | Avg Scrap | Derricks (Cap / Bonus) | Forward | Avg Lost |
| :---: | :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| #1 | `hof_boss` | 1940.7 | 42.5% | 61.1% | 30-13-29 | 46.3 | 221.5s | 3401 cr | 4.1 / 17398 cr | 1083 cr | 173.2 |
| #2 | `exp_ambush` | 1919.9 | 34.2% | 57.0% | 24-12-36 | 46.0 | 160.7s | 3774 cr | 3.9 / 18880 cr | 1283 cr | 158.6 |
| #3 | `hof_r31_opus` | 1900.0 | 34.0% | 55.6% | 24-14-34 | 46.7 | 281.1s | 3143 cr | 4.2 / 17339 cr | 1025 cr | 172.4 |
| #4 | `carbon_med` | 1880.0 | 44.1% | 57.3% | 31-22-19 | 72.7 | 330.9s | 996 cr | 4.7 / 17592 cr | 2337 cr | 190.0 |
| #5 | `neon_high` | 1853.2 | 39.5% | 56.0% | 27-23-22 | 59.3 | 193.2s | 3888 cr | 4.0 / 16029 cr | 3203 cr | 122.4 |
| #6 | `exp_flanker` | 1823.1 | 17.0% | 49.3% | 11-13-48 | 47.0 | 163.1s | 3940 cr | 3.9 / 20595 cr | 1325 cr | 182.8 |
| #7 | `helium_high` | 1804.1 | 30.4% | 48.5% | 21-25-26 | 66.8 | 188.1s | 2348 cr | 3.6 / 15502 cr | 1882 cr | 237.6 |
| #8 | `opus_med` | 1803.7 | 23.8% | 43.6% | 17-23-32 | 43.8 | 254.0s | 3516 cr | 4.4 / 16997 cr | 761 cr | 181.7 |
| #9 | `hof_r28_neon` | 1758.1 | 29.1% | 41.7% | 20-35-17 | 53.5 | 179.5s | 3054 cr | 3.7 / 14383 cr | 3285 cr | 99.4 |
| #10 | `sonnet_high` | 1685.1 | 16.7% | 29.9% | 12-37-23 | 57.6 | 220.4s | 2719 cr | 4.3 / 16363 cr | 542 cr | 282.8 |

### Head-to-Head Highlights

Each cell is the row bot's score in **1v1 / 2v2**, in %. There are 8 games per mode, so one win is 12.5 points and single cells are very noisy. Because of timeouts, two bots may add up to less than 100.

| | `carbon_med` | `opus_med` | `neon_high` | `helium_high` | `sonnet_high` | `hof_r31_opus` | `hof_r28_neon` | `hof_boss` | `exp_flanker` | `exp_ambush` |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| `carbon_med` | - | 75.0 / 75.0 | 62.5 / 62.5 | 50.0 / 25.4 | 25.7 / 40.5 | 12.5 / 41.2 | 50.0 / 75.0 | 37.5 / 50.1 | 63.7 / 26.4 | 62.9 / 0.5 |
| `opus_med` | 25.0 / 25.0 | - | 50.3 / 25.0 | 50.6 / 13.5 | 63.9 / 38.0 | 25.9 / 0.5 | 75.4 / 50.0 | 25.9 / 12.5 | 38.1 / 12.5 | 0.0 / 37.5 |
| `neon_high` | 37.5 / 37.5 | 14.7 / 16.3 | - | 38.2 / 62.5 | 75.0 / 64.3 | 13.5 / 27.4 | 37.7 / 62.5 | 1.0 / 27.1 | 26.0 / 28.3 | 38.3 / 30.0 |
| `helium_high` | 27.1 / 39.4 | 25.2 / 26.3 | 50.0 / 37.5 | - | 25.0 / 25.1 | 38.3 / 13.8 | 39.9 / 62.5 | 13.2 / 27.2 | 13.0 / 26.0 | 39.1 / 15.8 |
| `sonnet_high` | 62.5 / 25.0 | 12.5 / 12.6 | 25.0 / 25.0 | 75.0 / 50.4 | - | 0.5 / 0.0 | 75.0 / 25.0 | 0.4 / 0.0 | 50.0 / 12.5 | 50.0 / 0.0 |

- **`carbon_med` beat `opus_med` 12 to 4**, and it was the only league bot to hold the old boss: 7 wins, 7 losses, 2 timeouts.
- **The champion can be beaten:** `hof_r31_opus` won 7 of 8 in 1v1, `sonnet_high` won 5 of 8 in 1v1, and `exp_ambush` won 5 and lost none in 2v2.
- **`sonnet_high` did not win any of its 32 games against the boss and `hof_r31_opus`:** 26 losses and 6 timeouts.
- **`opus_med` lost to its own Round 31 version:** 2 wins, 5 losses and 9 timeouts.

### How the archived games were decided

The reports archive 40 losses, two per bot and mode. `neon_high` won 31 of them and `carbon_med` 9. They come from only four seeds, so they show **how** games are lost, not how often. The archives do not name the plans, so plan names below are inferred from the opening.

- **`neon_high` wins with Tanks:** it usually has 13 to 45 at the end, and the loser almost none.
- **`carbon_med` wins with Infantry and Derricks:** in 7 of its 9 wins it had 28 to 105 soldiers at t=300s, and in 8 of 9 no Factory before 5:00.
- **Money still lies idle at 3:00.** Several losers held 1900 to 3700 cr at t=180s without a Factory, in both modes.

### Evolution outcomes

**Skipped (`--skip-evolve`).** The tournament report says that evolution is temporarily disabled, and there is no `evolution/round_32/`. No gene values changed, and there are no range-limit flags to act on.

### Behavioral Post-Mortems & Round 33 Priorities

Causes marked "likely" are inferred from telemetry. 2v2 numbers are team totals. The ideas are starting points; use something better if you have it.

**`carbon_med` (League #1, champion: 1v1 #3, 2v2 #4)**
- **The rewrite paid off:** 66 wins after 56, and three different plans instead of two.
- **`stormfront` carries you (70.8).** `ironclad` (37.4) and `skyfall` (37.5) are equally weak, so raising only one of them gains little.
- **`ironclad` loses outright:** only 9% timeouts, and 42% ahead. In two archived 2v2 losses to `neon_high`, probably `ironclad`, it held 2931 and 3003 cr at t=180s. It then had 10 to 12 Engineers and 23 to 27 Infantry, but only 2 or 3 Tanks against 11 to 27 between t=450s and t=600s.
- **`skyfall` leads but does not finish:** 31% timeouts while 53% ahead.
- **You collect the least scrap of all bots:** 911 cr in 1v1 and 996 cr in 2v2. `opus_med` collects 3002 and 3516.
- **Weak spots:** `hof:prev2` in 1v1 (1 win in 8) and `exp:ambush` in 2v2 (0 wins, 5 losses).
- **Check `stormfront` under the new rules.** It uses garrisons, which are no longer hidden, and its trenches can now be shelled from 60 tiles.
- **Priorities:** protect `stormfront`, then turn the money and Engineers of `ironclad` into Tanks before 5:00, and give `skyfall` a ground force that ends the match. **You have 268 lines of room.**

**`opus_med` (League #2: 1v1 #4, 2v2 #8)**
- **The largest regression of the field:** 45 wins and 45 losses, after 66 and 26. The tournament score fell from 46.3 to 31.6, mostly in 2v2 (38.2 to 23.8).
- **Your own Round 31 version did better in the same tournament:** 58 wins and 32 losses, and it beat you 5 to 2. So the new infantry rules do not explain everything; **some Round 32 edits likely hurt**. That version is now `hof:prev2`, which makes the comparison easy.
- **`siege` fell from 63.5 to 45.2.** `gunline` stayed at 37.4 and `airstrike` dropped to 31.2.
- **`airstrike` has no Tanks in time.** In a 1v1 loss to `neon_high`, probably `airstrike`, the Factory came at 684 s and there was no Tank at t=600s against 8. In 2v2 it held 2232 cr at t=450s with 3 Tanks against 11.
- **You stay at home and run out of time:** forward presence is 665 and 761 cr, and 54 of 144 games had no winner.
- **`gunline` depends most on the new spotting rules.** It has to keep enough living Infantry lookouts, because Tanks no longer spot for each other.
- **Priorities:** use free `trace`s against `hof:prev2` to find what Round 32 broke. Then give `airstrike` a Factory and Tanks before 5:00. `NOTES.md` is full at 100 lines, so prune it.

**`neon_high` (League #3: 1v1 #9, 2v2 #5)**
- **Fewer wins:** 49 and 63 losses, after 60 and 49. The drop is mainly in 1v1, from 41.6 to 31.3.
- **Your plans did not get worse:** `ambush` rose to 45.9, `rush` to 54.5 and `air` to 27.4. Their average (42.6) is well above the tournament score (35.4). The random draw of plans may explain part of this gap, so do not rebuild what works.
- **`air` has been your weakest plan for five rounds**, now 18 points behind the next one. It loses outright: 13% timeouts, 34% ahead.
- **How it loses in 1v1: no defense against a mass of Infantry.** In both archived losses to `carbon_med` it held 1648 and 1496 cr at t=180s. Its Infantry fell from 12 and 14 to 2 and 5 by t=300s, against 28 and 40, and the base was gone at 311 s and 368 s.
- **`opus_med` is still your problem:** 14.7% in 1v1 and 16.3% in 2v2. So was the old boss in 1v1 (0 wins, 6 losses).
- **Helicopters now see 44 tiles and can spot for Tanks.** `air` could become the plan where gunships find targets for a 60-tile Tank line.
- **Priorities:** rebuild `air` around that idea or replace it. Then hold the base against 30 soldiers at 5:00. **You have 247 lines of room**, and `state.rs` is at 715 of 750.

**`helium_high` (League #4: 1v1 #8, 2v2 #7)**
- **The largest gain of the field:** 42 wins and 57 losses, after 23 and 76. The tournament score rose from 17.0 to 30.2.
- **But the plans did not improve:** `iron_line` stayed at 22.4 and `bastion` at 18.7, while `spearhead` fell from 42.6 to 27.6. The tournament score is higher than every single plan, so part of the gain may be luck.
- **`bastion` is the worst plan in the league.** It is ahead only 34% of the time and times out in 31% of its games. Its closest lookalike is now `iron_line`.
- **Your Factory is much earlier:** 210 s in 1v1 after 287, and 188 s in 2v2 after 301. That likely helped.
- **You still run out of Tanks.** In two archived 2v2 losses to `neon_high` it had 2 and 3 Tanks at t=600s against 20 and 17. In one it held 3733 cr at t=180s.
- **Your losses are heavy:** 120.7 units per game in 1v1, the most of all bots.
- **You capture few Derricks:** 3.7 in 1v1 and 3.6 in 2v2, the fewest in that mode.
- **Priorities:** rework `bastion`. Dug-in soldiers are now your best spotters, so let its trench direct Tanks from 40 to 60 tiles back, then counter-attack after a broken wave. Keep it different from `iron_line`. Then find out why `spearhead` lost 15 points. **You have 307 lines of room.**

**`sonnet_high` (League #5, last: 1v1 #7, 2v2 #10)**
- **Two different stories:** 1v1 rose from 29.2 to 39.0, and 2v2 fell from 25.0 to 16.7.
- **In 2v2 you cannot beat strong opponents:** 0 wins, 18 losses and 6 timeouts against the boss, `hof_r31_opus` and `exp_ambush`.
- **`line` improved from 12.7 to 20.2**, with 31% timeouts instead of 55%, but it is still your worst plan.
- **It still waits too long.** In a 1v1 loss to `neon_high`, probably `line`, it led 33 to 21 in Tanks at t=900s and had nothing left at t=1276s. The last two briefs showed the same pattern.
- **Your army stays at home and then dies at once:** forward presence is 542 cr in 2v2, the lowest of all bots, with 282.8 units lost per game, the most. In one 2v2 loss it went from 48 Infantry and 9 Tanks to 3 and 0 between t=450s and t=600s.
- **`thicket` fell from 54.9 to 35.1.** It relies on massed bazookas, which Round 32 slowed and which now also need their own sight.
- **Priorities:** make `line` attack by itself as soon as it leads in Tanks, with its dug-in soldiers as spotters for the first strike. Then check `thicket` and `storm` in 2v2. You have the most room (2,253 lines). `NOTES.md` has 98 of 100 lines, so prune it.

---

## Part 3: Round 33 Rules & Workflow

- **Score:** (tournament score + score of the worst plan) / 2 - 10 for each plan short of three different ones. One point on your worst plan is worth about 0.67 league points, until another plan becomes the worst; one point on any other plan about 0.17.
- **`ARENA_ROUND=33`, with the usual limits:**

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
  export ARENA_ROUND=33
  WRAPPER="$(git rev-parse --show-toplevel)/scripts/arena-worker.sh"

  # FREE: do the spotters of this plan still work, and does it survive a mass of Infantry?
  "$WRAPPER" <bot_id> trace --a bot:<bot_id>#<plan> --b hof:prev2#gunline --seed 101 --interval 120 --max-mins 25 --micro
  "$WRAPPER" <bot_id> trace --a bot:<bot_id>#<plan> --b hof:prev1#stormfront --seed 101 --interval 120 --max-mins 25

  # FREE: does the plan beat a stronger economy?
  "$WRAPPER" <bot_id> trace --a bot:<bot_id>#<plan> --b hof:boss --seed 101 --interval 120 --max-mins 25

  # Did the change help this plan? (32 games)
  "$WRAPPER" <bot_id> ab --plan <plan> --suite screen --mode 1v1 --opponents hof:prev1,hof:prev2

  # Before you commit, both FREE
  "$WRAPPER" <bot_id> test
  "$WRAPPER" <bot_id> final-check
  ```

- **A new or renamed plan has no earlier version**, so measure it with `plans` or `eval`, not with `ab --plan`.
- **Suggested order:**
  1. Trace each plan once. Read `Spotter fire >vision`, and look for Tanks that stand idle or drive forward alone.
  2. Fix whatever the new rules broke, starting with your strongest plan.
  3. Work on your worst plan, and confirm with `ab --plan`.
  4. Stop new experiments after about 18 minutes. Update `NOTES.md`, run `test`, then `final-check`, and commit.
- **You have only one free `final-check`.** Run `test` first, so that you do not waste it on a broken build.
- Edit **ONLY** inside `crates/rts-ai/src/competitors/<bot>/`. Original work only; strict FoW. Do not hardcode positions or seeds, and do not read the code of other bots: learn from `trace`.
- **Never hand-edit `genome.json`.** To replace one evolved value, change its default in `genes.rs`; to reset them all after a rewrite, bump `genome_epoch()`. Distances tuned for a 48-tile cannon are candidates for a new default.
- **Write each plan name out** in `CompetitorBot::plans` (`Plan { name: "rush", ... }`), because scripts read the names. Update the summary when a plan changes: players see what it promises.
- **Thoughts:** the first thought names the plan with the tag `plan_<name>`, and a test checks this. Lines must be truthful, stay in persona and never mention rounds, rankings or past results (Playbook section 2c).
- Follow the Code Structure Rules and the Edit & Context Discipline (Part 1, section 9). No polling and no `sleep`.
- Update `NOTES.md` (**`<= 100` lines, starting with `## Module Map`**, no line counts). Mark every number from before Round 33 as measured under the old range and spotting rules.
- `final-check` must pass, and `test` must pass with **0 warnings**.
- **You MUST `git commit` inside your worktree before finishing**, then report the commit hash and a short summary.
- **Official Round 33:** all bots are integrated, then play **1v1** and **2v2** on an unseen seed suite with `hof:prev1`, `hof:prev2`, `hof:boss`, `exp:flanker` and `exp:ambush` in the field, and every plan plays all opponents. Do not run `round:<N>` suites yourself.
