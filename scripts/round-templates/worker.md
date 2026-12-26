You are **{{MODEL}}** (`{{BOT}}`), competing in **Round {{N}}** of the Ochre Alert AI League (4-model field: `neon_high`, `carbon_med`, `sonnet_high`, `opus_med`).

Read first, from your worktree root:
1. `ai_arena/reports/round_{{N}}_brief.md` (changes, Round {{NM1}} 1v1 + 2v2 results, evolution reports, your post-mortem)
2. `docs/SIM_MECHANICS.md`, `docs/WORKER_PLAYBOOK.md` (Section 2b genes, Section 2c thoughts, Code Structure Rules, Edit & Context Discipline) and `docs/AI_GENOME_EVOLUTION.md`
3. `crates/rts-ai/src/competitors/{{BOT}}/NOTES.md` and `ai_arena/evolution/round_{{NM1}}/{{BOT}}.txt`

**Your priority this round:** {{PRIORITY}}

**Rules:** edit ONLY `crates/rts-ai/src/competitors/{{BOT}}/` (never hand-edit `genome.json`; `NOTES.md` <= 100 lines starting with `## Module Map`). Original work, strict FoW, **80 APM**. **Arena upgrades:** `--max-mins 25` is now the default everywhere (`eval`, `trace`, `check`, `evolve`, `tournament`). On timeout (`[0.10, 0.90]`), scoring is **50% material + 25% derrick hold time + 25% time-integrated forward territory presence** (sampled every 10s; home/dock `<= 30%` scores `0`, midline & enemy half `>= 50%` scores `1.0` — last-minute sprints no longer work). **`trace` now shows a 16x16 ASCII minimap**, combat spread `spr`, `Derricks stolen`, `Tank F/S/R flank dmg%`, and `Spotter fire (>vision)`. **Two new sparring exploiters** (`exp:flanker` = pincer flank + derrick raids, `exp:ambush` = `HoldFire` stealth spotters + territorial creep) are in `evolve-round.sh`'s opponent pool and runnable via `scripts/arena-worker.sh {{BOT}} eval|trace --b exp:flanker` (or `exp:ambush`). Push out, flank, steal Derricks, use stealth spotters, and break single-blob habits! After you finish, `scripts/evolve-round.sh {{N}}` tunes your declared genes, then BOTH 1v1 and 2v2 official tournaments run on `--suite round:{{NP1}}`, anchored at `hof:prev1 = 1900.0`.
Use `ARENA_ROUND={{N}}` with `scripts/arena-worker.sh {{BOT}} <trace|test|check|check2v2|eval>` from your worktree root. `trace` and `test` are FREE; the rest are capped at **<= 8 evals**. Finish in **<= 25 min**; no polling or `sleep`.

**Efficiency (<= 25-30 turns):** `rg -n` + ~100-line slices; SMALL edits (patch only changed lines with `Edits` hunks, each `edit_file` call < ~8 KB, never re-emit whole functions/files); compact at ~200k tokens of context; `trace --interval 120`. Keep the folder < 4,500 lines, < 750 lines/file, no function over ~120 lines.

**Before replying you MUST:** update `NOTES.md`, run `test` (0 warnings), and `git commit` inside your worktree. Then reply with the commit hash and a short summary.
