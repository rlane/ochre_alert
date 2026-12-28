# Ochre Alert — Stepped Real-Input Playtest Harness

Automated Playwright + Chromium playtest runner for **Ochre Alert** that exercises real mouse/keyboard inputs, stepped deterministic simulation slices, pathing/anti-bunching telemetry, HUD layout audits (`1280x720` and `1920x1080`), and stitched multi-timestamp visual filmstrips.

## Usage

Chromium must be installed; set `CHROMIUM_PATH` if it is not found. Results go to `target/playtest/` unless you pass `--out-dir`.

Make sure `web/dist` is built (`cd web && npm run build`), then run:

```bash
# Run 6 curated scenarios + 1920x1080 HUD audit
node tools/playtest/run-playtest.mjs --slices=bridge_pathing,opening_build,forest_garrison_ambush,heli_reload_micro,strategic_zoom_32p,combat_ui_stress

# Include a forked 32-player mid-battle .oastate checkpoint
node tools/playtest/run-playtest.mjs --slices=all --checkpoint=/path/to/slice.oastate --out-dir=/path/to/artifacts

# Lobby, F9 dialog and rejoin (mp_rejoin and leave_match need `cargo build -p rts-server`)
node tools/playtest/run-playtest.mjs --slices=lobby_ai_picker,lobby_bug_report,bug_report_dialog,mp_rejoin,load_failure,mode_switching,mode_switching_main_thread,console,leave_match

# Quick boot + HUD baseline audit (1280x720 and 1920x1080)
node tools/playtest/run-playtest.mjs --baseline-only
```

## Maps

```bash
node tools/playtest/map-shots.mjs target/shots alpine_village/2 --views=mid,close   # pictures of a map
node tools/playtest/map-menu-verify.mjs target/shots                                # start each map from the menu
node tools/playtest/biome-verify.mjs target/shots alpine_village/4                  # battle and fog readability, texture leaks
```

## Slices
1. `bridge_pathing` — 20 Tanks + 20 Infantry river-bridge congestion, separation, stuck/jitter & crossing throughput.
2. `opening_build` — Real click-picking Engineer, `[B]` Barracks placement ghost, arrival credit deduction & building click-pick.
3. `forest_garrison_ambush` — FoW forest masking, Infantry `[F]` fortify, stealth reveal & urban siege.
4. `heli_reload_micro` — Helicopter altitude click-picking, air-layer separation, `[R]` manual Helipad reload.
5. `strategic_zoom_32p` — 16v16 scale, scroll-wheel zoom-to-cursor drift check, `[Tab]` full-map strategic icons.
6. `combat_ui_stress` — Mixed-selection command card, right-drag formation line move, production queue HUD stress.
7. `replay_32p_checkpoint` — Forked live 32-player mid-battle `.oastate` checkpoint.
8. `lobby_ai_picker` — Every bot can be picked, slot counts per preset, the picked bots play, nothing moves the human's units.
9. `lobby_bug_report` — Loads a bug report from the lobby, twice, and shows an error for a bad file.
10. `bug_report_dialog` — `F9` freezes the game, hotkeys stay in the text box, the saved report is complete, pause state is restored.
11. `mp_rejoin` — Two browsers host and join through the lobby; the joiner rejoins after a page reload and after a dropped connection.
12. `console` — `/` opens the console; cheats, game variables, export and import work with "Allow cheats" on, and are refused without.
13. `leave_match` — The new map is all that shows when a match starts; leaving a skirmish and a server match, and rejoining the latter.
14. `queue_early` — Units queued and a rally point set while a Barracks is under construction take effect once it is finished.
15. `skirmish_replay` and `skirmish_replay_main_thread` — Skirmishes that were left or lost are uploaded, and `rts-server` accepts them; nothing is sent after cheating or with "Share replays" off.
16. `watching` — In a replay and as a spectator, any unit or building can be selected to inspect it, but not ordered (needs `rts-server`).

## Other scripts
- `mp-playtest.mjs` — 32-player match through `ws-proxy.mjs`, which adds latency and jitter and drops the connection. Its burst-span check fails on machines without a GPU.
- `messy-play.mjs` — Erratic play: overlapping orders, deselecting, zooming.
- `formation-drag-verify.mjs` — Right-drag formation orders.
- `bench-renderer.mjs` — Renderer benchmark; see `docs/RENDERER_BENCHMARK.md`.
- `render-compare.mjs` — Checks that a change to the renderer draws exactly what it drew before. Copy `web/dist` before the change; the usage is at the top of the script.
- `bugreport-render.mjs --dir=DIR` — Renders screenshots from saved bug reports.

Add a new check as a slice in `slices/`, not as another script.
