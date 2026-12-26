You are writing player-facing bot descriptions after Round {{N}} in {{REPO}}. Do NOT edit any file except the one below, do NOT git commit. Read ONLY `ai_arena/tournaments/round_{{N}}.md`, `round_{{N}}_1v1.md`, `round_{{N}}_2v2.md` (behavioral telemetry; never read competitor `.rs` strategy files) and, for tone, the current `style()` function in `crates/rts-ai/src/lib.rs` and the bot table in `DESIGN.md`.

Write `{{RDIR}}/styles.json`: `{"<bot_id>": {"style": "...", "design": "..."}, ...}` for the five active bots (`carbon_med`, `neon_high`, `helium_high`, `opus_med`, `sonnet_high`).
- `style`: a short tagline shown in the game client, in the existing form `"Best in 1v1 · Early Oil and Fast Factory"` (<= ~45 chars, `·` separator, based on this round's telemetry: where the bot ranks in 1v1 vs 2v2 and what its Factory/Derrick/Tank numbers show).
- `design`: the Playstyle cell of the DESIGN.md table, in the existing form `Best in 1v1; early oil and fast Factory`.
Be truthful to the standings (e.g. do not call a bot "best" in a mode where it ranked lower). Reply with one line.
