# Ochre Alert — Stepped Real-Input Playtest Harness

Automated Playwright + Chromium playtest runner for **Ochre Alert** that exercises real mouse/keyboard inputs, stepped deterministic simulation slices, pathing/anti-bunching telemetry, HUD layout audits (`1280x720` and `1920x1080`), and stitched multi-timestamp visual filmstrips.

## Usage

Make sure `web/dist` is built (`cd web && npm run build`), then run:

```bash
# Run all 6 curated scenarios + 1920x1080 HUD audit
node tools/playtest/run-playtest.mjs --slices=bridge_pathing,opening_build,forest_garrison_ambush,heli_reload_micro,strategic_zoom_32p,combat_ui_stress

# Include a forked 32-player mid-battle .oastate checkpoint
node tools/playtest/run-playtest.mjs --slices=all --checkpoint=/path/to/slice.oastate --out-dir=/path/to/artifacts

# Quick boot + HUD baseline audit (1280x720 and 1920x1080)
node tools/playtest/run-playtest.mjs --baseline-only
```

## Slices
1. `bridge_pathing` — 20 Tanks + 20 Infantry river-bridge congestion, separation, stuck/jitter & crossing throughput.
2. `opening_build` — Real click-picking Engineer, `[B]` Barracks placement ghost, arrival credit deduction & building click-pick.
3. `forest_garrison_ambush` — FoW forest masking, Infantry `[F]` fortify, stealth reveal & urban siege.
4. `heli_reload_micro` — Helicopter altitude click-picking, air-layer separation, `[R]` manual Helipad reload.
5. `strategic_zoom_32p` — 16v16 scale, scroll-wheel zoom-to-cursor drift check, `[Tab]` full-map strategic icons.
6. `combat_ui_stress` — Mixed-selection command card, right-drag formation line move, production queue HUD stress.
7. `replay_32p_checkpoint` — Forked live 32-player mid-battle `.oastate` checkpoint.
