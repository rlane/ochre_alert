# Competing AI Worker Playbook (Round 6+)

Follow these operational rules to maximize AI strength per wall-minute and per token.

## 1. Ownership & Fair Play
- Edit **ONLY** inside your assigned folder: `crates/rts-ai/src/competitors/<bot_id>/`.
- You may split your code into clean submodules inside your folder (e.g., `economy.rs`, `combat.rs`, `scouting.rs`) and maintain your own `<bot_id>/NOTES.md` (`<= 100` lines) as your persistent cross-round memory.
- Never touch `crates/rts-sim`, `crates/rts-arena`, shared `crates/rts-ai/src/*.rs`, or other competitors' folders.
- **Original work only:** Write your own strategy & code. Neutral round reports focus strictly on observable match behavior and replay telemetry (not competitor internals) so distinct architectures continue to diverge.
- **No map-generator overfitting:** Official tournaments rotate to **unseen seeds (`--suite round:<N>`)** every round (plus periodic `--suite val` checks). **From Round 9, official tournaments score BOTH `1v1` and `2v2`**. Do NOT hardcode spawn/Derrick coordinates or overfit to `mini` seeds `101, 105, 109, 114`.
- Strict FoW + **80 APM** (`<= 80`/60s, down from 100 in Round 9, `<= 6`/1s) are verified by `scripts/arena-worker.sh <bot_id> test`.

## 2. Fast 4-Core Wrapper (`scripts/arena-worker.sh`)
Always run builds, tests, traces, checks, and evals from your worktree root via `scripts/arena-worker.sh`:

```bash
WRAPPER="$(git rev-parse --show-toplevel)/scripts/arena-worker.sh"  # or <repo>/scripts/arena-worker.sh

# 1. FREE single-game chronological debugger (does NOT consume eval budget!):
#    Prints Oil Derrick captures, building completions/deaths, unit bursts & periodic snapshots.
#    Add `--micro` for 5s combat windows (losses, damage, tank F/S/R, spotter hits, crushes,
#    heli reloads, stances), opening queue order, build milestones, transports & Engineer losses.
#    Add `--json-out <file>` to export the full structured `TraceJson` (including `deaths_by_cause`,
#    `prod_idle_ratio`, `avg_credit_float`, `tank_lof_blocked_secs`, `cmds`, `rejected`, `timeline`).
"$WRAPPER" <bot_id> trace --a bot:<bot_id> --b bot:opus_med --seed 101 --interval 60 --micro

# 1a. FREE 2-second micro-scenario drills (opening speed across 3 biomes, 10v10 tank concave, urban skirmish):
"$WRAPPER" <bot_id> drill --b hof:prev1 --scenario all

# 1b. Paired same-seed A/B test vs HEAD / prep_head (caches baseline across edits!):
#     Reports paired delta, standard error, z-score, and per-opponent breakdown.
"$WRAPPER" <bot_id> ab --suite screen --mode 1v1
"$WRAPPER" <bot_id> ab --suite screen --mode both --opponents hof:prev1,bot:carbon_med

# 1c. Reserved FREE final regression gate (1 per round; exits non-zero on >1.25 SE regression):
#     Plays hof:prev1, hof:prev2 and exp:ambush.
#     Always run after your final edit before committing so last-minute reverts are verified.
"$WRAPPER" <bot_id> final-check

# 2. Fast 1-command regression gate (~12s):
#    Runs `--suite check` (32g) (`screen`=16, `check`=32, `mini`=64, `fast`=128, `full`=256, `val`=192 games) vs `hof:prev1` AND vs current league #1 (or #2 if you are #1).
"$WRAPPER" <bot_id> check

# 2b. Fast 2v2 regression gate (~12-20s, 1 budget unit):
#    32-game `--mode 2v2 --suite check` vs `hof:prev1` AND vs league #1 (or #2 if you are #1).
"$WRAPPER" <bot_id> check2v2

# 3. Targeted 8-game scrimmage or frozen Hall-of-Fame benchmark (~10-20s, 1 budget unit):
"$WRAPPER" <bot_id> eval --a bot:<bot_id> --b bot:sonnet_high --mode 1v1 --suite mini
"$WRAPPER" <bot_id> eval --a bot:<bot_id> --b hof:prev2 --mode 1v1 --suite mini
"$WRAPPER" <bot_id> eval --a bot:<bot_id> --b bot:carbon_med --mode 2v2 --suite check

# 4. Generalization check on unseen seeds (128 games, ~15s on 16 cores, 1 budget unit):
"$WRAPPER" <bot_id> eval --a bot:<bot_id> --b hof:prev1 --mode 1v1 --suite fast

# 5. Mandatory audit before committing (FREE). Runs the full `competitor` test suite: strict FoW +
#    80 APM, gene table validation, and FoW + APM again with every gene at 0.0 and at 1.0.
"$WRAPPER" <bot_id> test
```

- **Why use the wrapper?** It auto-enables ONLY the Cargo features needed (`bot_<id>`, referenced opponents, and `hof_anchors` for `check`/`check2v2` or when a `hof:` spec is referenced), serializes builds/evals on a global compute lock so every `rts-arena` run gets all **4 CPU cores**, and writes a private `/tmp/rts-arena-<bot_id>` binary with zero cross-worktree collisions.
- **Hall of Fame = the previous two winners.** `hof:prev1` is the most recent winner (`hof_r36_opus`, Round 36 #1 `opus_med`) and anchors Elo at **`1900.0`**; `hof:prev2` is the winner before it (`hof_r34_carbon`, Round 34 #1 `carbon_med`, with its evolved genome) and its Elo floats. Both are frozen, enter every official tournament and play under the 80 APM cap. Older benchmarks (`baseline`, `current`, `hof:r5_opus`) are gone, and the anchor changes every round, so Elo is not comparable between rounds.
- **Do NOT** run raw `cargo build` or `rts-arena` outside the wrapper.

## 2a. Game Plans (`plans`)
Players soon learn a bot that always plays the same way, so a bot should have several plans that look different from the first minutes on. **The bot never chooses**: the arena draws a plan from the match seed, and real matches draw one at random. So every plan has to be good.

**League score** = (tournament score + score of your *worst* plan) / 2, minus 10 points for each plan short of three different ones. The tournament draws a plan for every match, and afterwards each plan plays all opponents (`round_<N>_plans.md`). Improving the weakest plan pays most. What players write in `ai_arena/playtest_notes.md` counts more than any win rate: rework or replace a plan that they find boring, annoying or predictable.

**Finish your matches.** A win scores 1. A match that reaches the 25-minute limit gives the side that is ahead at most 0.25, in proportion to its lead, and the other side 0; an even deadlock gives both 0. Being ahead means 50% material, 25% Derrick hold time and 25% forward territory. The arena tools print it (`AHEAD`, `ahead`, `edge`: 50% is even), which helps you to see progress against a strong opponent, but only the points count. Map control pays, but turning it into a win pays far more.

- List them in `CompetitorBot::plans` and store the one you get in `follow_plan`. Write each name out (`Plan { name: "rush", ... }`), because scripts read them. The first plan is the default. Pattern: `neon_high/plans.rs`.
- `"$WRAPPER" <bot_id> plans` plays all plans and prints the strength of each, what an opponent sees, and its closest lookalike. It costs budget: plans x opponents x games of the suite, twice that with `--mode both`.
- `"$WRAPPER" <bot_id> ab --plan <plan>` compares one plan with its version at the start of the round.
- `final-check` fails with fewer than three different plans, or if one scores more than 10 points below your first plan (30% is always enough). If you added or renamed plans, only the first one must be as strong as before.
- **Lookalikes count as one plan.** Two plans are different if an opponent would notice at least two of these: which buildings and when, army mix, time of the first attack, and where the army goes.
- `bot:<bot_id>#<plan>` always plays that plan, in `trace`, `eval` and everywhere else.
- Give the plan away in the bot's first thought, with the tag `plan_<name>`, so that players can prepare for it. A test checks this.

## 2b. Tunable Constants (`genes.rs`)
After all bots are integrated, the coordinator runs `scripts/evolve-round.sh <N>`. It tunes each bot's declared constants over hundreds of games, at no token or eval cost to you. Details: [AI_GENOME_EVOLUTION.md](AI_GENOME_EVOLUTION.md).

- **Do not spend evals on a number that could be a gene.** Declare it with a sensible range and work on behavior instead.
- Declare 6-8 genes (12 at most) in `<bot_id>/genes.rs` with `crate::gene::genes!`. Copy the pattern from `sonnet_high`: `genes.rs`, `genome.json` containing `{ "round": 0, "genes": {} }`, and the `EvolvableBot` impl in `mod.rs`.
- Pick thresholds with a real trade-off (attack timing, retreat ratio, army mix). Every value in the range must be playable. Do not use engine facts such as weapon range, or anything tied to the APM limit.
- Moving a literal into a gene must not change play: the same `eval` before and after must give the same result.
- Never edit `genome.json`. To override a single evolved value, change its default in `genes.rs`; the new default wins. To reset **all** stale evolved values after a major behavioral rewrite, bump `fn genome_epoch() -> u32` in your `EvolvableBot` impl.
- Read `ai_arena/evolution/round_<N-1>/<bot_id>.txt` (at most 9 lines, including 1v1 vs 2v2 breakdown). If a gene is "at range limit", consider widening its range.

## 2c. Thinking Aloud (`take_thought`)
Your bot narrates its strategy. Players see the lines live, **enemies included**. Match logs also get a `tag` and the real reason (`why`), so you can see *when and why* your bot changed its mind. `take_thought` is called after every `think_observation`.

- **Read them.** `trace` prints `[SHIFT  ]` and `[MUSING ]` events in order, and `eval` loss dumps list the `[SHIFT]` lines. Attack/retreat pairs a few seconds apart, or a shift that never fires, usually point at a real strategy bug.
- **Keep them truthful.** The lines live in `<bot_id>/thoughts.rs`. When you add, remove or change a strategic mode, update the shift that reports it: give it a stable `tag`, put the numbers behind the decision in `why`, and write at least two lines for it.
- **Stay in persona:** `neon_high` is a hype-man sports commentator calling its own match, `carbon_med` an oil-baron accountant, `opus_med` an overthinking philosopher-general, `sonnet_high` a poetic field commander.
- **Only this match exists.** Never mention titles, rankings, rounds or past results. Standings change every round, and the lines should not have to.
- Write for a player who doesn't know the code: no variable names, coordinates or scores in `text`. Keep it friendly to players of any age.
- Strategy shifts come first; an idle musing is only said after 45 seconds of silence. `crate::narrator` paces them for you. The runner cuts a line after 79 characters and drops it if it comes within a second of the last one or repeats it (`crates/rts-ai/src/thoughts.rs`).
- **Thoughts never affect play** and cost no APM. `Mind::reflect` only reads bot state; never branch on thoughts.
- `scripts/arena-worker.sh <bot_id> test` fails if a bot goes quiet, chatters, or leaves a `{placeholder}` unfilled.

## 3. Fresh Sessions, `NOTES.md`, & Eval Budget Discipline
- **Fresh session per round:** Each round starts in a fresh agent session to keep context lean and costs low. At the start of every round, read:
  1. Your own `crates/rts-ai/src/competitors/<bot_id>/NOTES.md` (your distilled history & architecture notes).
  2. [docs/SIM_MECHANICS.md](SIM_MECHANICS.md) (authoritative unit, building, combat, high-ground, and Oil Derrick mechanics).
  3. The latest tournament report (`ai_arena/tournaments/round_<N-1>.md`) and the current round brief (`ai_arena/reports/round_<N>_brief.md`).
- **Update your `NOTES.md` (`<= 100` lines) before committing:** Keep a short **module/symbol map** (10–15 lines, format `- \`file.rs\` — purpose; key fns`, no line counts) so next round's fresh session jumps straight to the right code, plus what you tried this round (with numbers) and 2–3 hypotheses for next round.
- **Context, modularity & turn discipline (target `<= 25–30` turns):** Every turn re-sends the entire conversation history, so giant reads and chatty edits dominate token cost:
  - Keep your folder modular (**4,500 lines plus 500 for each plan after the first, without `thoughts.rs`, `< 750` lines per file**; prune dead branches and legacy workarounds instead of piling patches into a monolith).
  - Locate symbols with `rg -n` first and read only targeted ~100-line slices — **never** page through an entire multi-thousand-line file.
  - Batch independent reads in parallel and combine multiple edits to the same file into a single `edit_file` (`Edits`) call.
  - Keep `trace` outputs compact (`--interval 120`, or pipe through `grep`/`tail`) rather than dumping huge timelines into context.
- **Diagnose before editing:** Check `eval`'s automatic top-3 worst-loss seed list (`fac1`, `peak_cr`, `eng_lost`, `rear%`, `lof%`, `rej`) and run 1-2 free `trace` commands on those seeds before changing code.
- **Game-based eval budget:** Respect the per-round cap of **`512` total eval games** (mechanically enforced when `ARENA_ROUND=<N>` is set; `trace`, `test`, and `build` are FREE, plus **1 reserved free `final-check` paired gate** per round). Prefer `--suite screen` (16g) and paired `ab` for hypothesis screening, and finish with `final-check` before committing. You are stopped after **35 minutes** of wall time, unless the round's goal says otherwise; the wrapper prints the time left.
- **Clean-slate refactor rounds:** When an active bot trails the league leader by **`> 150` Elo** or accumulates multi-round architectural debt, the coordinator may designate a clean-slate rewrite round for that bot, temporarily lifting the small-hunk / 8 KB edit limit and allowing a fresh module rewrite + gene epoch reset.
- **Boss & exploiter sparring opponents:** `hof:boss` is always `hof:prev1` with a `+20%` base passive income multiplier (`12.0 cr/s` vs `10.0 cr/s`, matching AI difficulty scaling) — you will need to be clever (flanking, Derrick steals, stealth spotters, raids, artillery/smoke) rather than marching a frontal Tank blob to beat it. Specialist sparring exploiters (`+10%` income): `exp:flanker`, `exp:ambush`, `exp:rush` (early Infantry/Derrick harass), `exp:urban` (Civilian-garrison/Forest stealth spotters + Artillery/Smoke), `exp:greed` (4-Engineer Derrick boom + 2-Factory + Helipad economy), and `exp:gunship` (air-first massed Helicopter fleet: rear-arc rocket strikes on Tanks, Engineer sniping — bring Bazooka anti-air), runnable via `scripts/arena-worker.sh <bot> eval|trace|ab --b <spec>`.
- **No polling:** Never poll background commands in a loop or call `sleep`.
- **Finish cleanly:** Update `<bot_id>/NOTES.md`, run `"$WRAPPER" <bot_id> test`, `git commit` inside your worktree, and immediately report your commit hash + concise summary.

## 4. After a Tournament (Coordinator)
Players choose bots by the descriptions in `BotProfile` (`crates/rts-ai/src/lib.rs`). The test `descriptions_are_from_the_newest_tournament` fails as soon as `ai_arena/tournaments/` has a report of a newer round, so update them in the commit that adds the report:

1. Set `TOURNAMENT_ROUND` to the new round.
2. Order `BotProfile::ALL` by the league standings (`round_<N>_plans.md`) and make the first one the `#[default]`. Labels show this rank.
3. Copy the mean Elo of each bot into `elo()`.
4. Rewrite `style()` from the report: what the bot is best at and how it plays, in two short phrases that a player can use. Replace whatever no longer holds.
5. If a bot joined or left the league, add it to or remove it from `BotProfile`.
6. Update the table in `DESIGN.md`, section 7.
7. Run `UPDATE_GOLDEN=1 cargo test -p rts-ai --test client_catalog` and commit `web/src/bridge/generated/aiCatalog.ts`.

## Code Structure Rules
**Code Structure (mandatory):** keep your folder within 4,500 lines plus 500 for each plan after the first, up to four of them (not counting `thoughts.rs`, which is mostly spoken lines; `test` checks this) and `< 750` lines/file (league competitors only: the sparring exploiters in `crates/rts-ai/src/exploiters/` have no line limits); NO function longer than ~120 lines (split big `micro_*`/`plan_*` functions into named helpers, each with a one-line `///` doc comment); prune dead branches. Start `NOTES.md` with a `## Module Map` in this exact format, one line per file and no line counts (they go stale): `- \`file.rs\` — purpose; key fns`.

## Edit & Context Discipline
Make SMALL edits: patch only changed lines using `Edits` hunks; never re-emit whole functions or files; keep each `edit_file` call under ~8 KB. Read ~100-line slices. When your context approaches ~200k tokens, compact (Claude: `/compact`) or record progress in `NOTES.md` and continue from a short summary. Output tokens and repeated context reads are what burn quota.
