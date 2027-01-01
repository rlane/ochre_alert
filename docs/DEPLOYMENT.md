# Deployment

The web client and the server must come from the same commit, but they cannot be updated at the same moment, and browsers keep old pages open. So the host runs one server process per version, and each client connects to the one of its own version. Everything in `deploy/host` runs as user services of `gameserver`.

```
 browser > Tailscale Funnel :8443 > nginx :8090 ┬ /v/<commit> > $XDG_RUNTIME_DIR/ochre/<commit>.sock
                                                └ /           > …/current.sock (a symlink)
```

- **Release** (`.github/workflows/pages.yml`), when the branch `live` moves: builds server and client, creates the GitHub release, waits until the agent has started the server, and only then publishes the website. If the server does not come up within 15 minutes, the website stays as it was.
- **Client:** connects to `/`. If that server has another version, it tries `/v/<its own commit>`, and otherwise looks again every 10 seconds. So it also works with a single server without a router.
- **Agent** (`agent.py`, every 30 seconds): starts the server of the commit that the branch `live` is at, from the GitHub release `build-<commit>`, makes the version that the website's `version.json` names the default, and retires the others.
- **Retired server:** after 15 minutes it gets `SIGUSR1`: it refuses new lobbies, and exits after its last match. After 4 more hours it is stopped. `SIGUSR2` takes the first signal back.
- **Replays:** all versions save the replay of every match in `~/ochre/replays` (`.part` while the match runs). The oldest are deleted when all together exceed 1 GB. Matches that start while less than 1 GB of the disk is free are not recorded. A replay can only be read by a build with the same replay format and protocol version, such as the one named in its file name.
- **Stats logs:** `rts-server` emits single-line `key=value` telemetry events (`event=...`, whitespace-free values) to stdout for `journalctl --user -u 'rts-server@*'`: `server_started`, `lobby_created`, `lobby_closed`, `lobby_rejected`, `match_started`, `match_rejoined`, `match_finished`, `skirmish_upload`, `server_stopped`, and periodic `server_status` snapshots (every `--stats-interval-secs`, default 60s; `0` disables) whenever matches are active or ran during that interval. `server_status` reports concurrent games, peak concurrency, connected humans/spectators, bots, alive units, process CPU (`cpu_pct`, where 100% = 1 core), host CPU (`sys_cpu_pct` on Linux), tick timings, and bytes sent.
- **Skirmish replays:** clients upload the skirmishes that people play on their own, unless they turn "Share replays" off. For each one the server runs `rts-server replay check-skirmish` with the lowest priority, which simulates it again and only saves it if the result is the same. At most one runs at a time per version, and it is stopped after 4 minutes of processor time or at 2 GB of memory. Saved ones go to `~/ochre/replays/skirmish`, with limits of their own that are the same as above, so that uploads can't push out the replays of real matches.
- Browsers and the server have to calculate exactly alike for that. After updating Rust or `libm`, run `node tools/check-skirmish-replays.mjs target/x86_64-unknown-linux-musl/release/rts-server`.
- **Website** (`scripts/assemble-site.mjs`): has the newest build at the top, and all recent builds at `/v/<commit>/`. A player who reloads during a match is sent there to rejoin.
- `server_info` is the only message that clients read from servers of other versions. Do not change its format.

| Task | How |
|---|---|
| Release | `git push origin master:live` (or any other commit instead of `master`). Pushing to `master` only runs the tests |
| Roll back | `git push --force origin <commit>:live` with the commit of an earlier release, which is not built again. For `e0f8cc5b7151`, whose workflow does not know `live`, also run the *Release* workflow by hand from `master` |
| Update the agent or router | `./scripts/setup-server-host.sh` (also lists what root has to do once on a new host) |
| See what runs | `systemctl --user list-units 'rts-server@*'` |
| See what happened | `journalctl --user -u ochre-agent -u 'rts-server@*'` |
| Get the replays | `scp 'gameserver@ochre-alert:ochre/replays/*.oareplay' .` (skirmishes: `ochre/replays/skirmish/`) |
| Test an update during a match | `node tools/playtest/version-update-verify.mjs` |

GitHub has to allow deployments from both `master` and `live` (repository settings, *Environments*, `github-pages`).

At most 3 versions run at once, unless the website needs another one. If old versions still have matches, a release may have to wait and fail; re-run its failed jobs later. Crashes and reboots still end the matches of that server. Whoever can push to `live` can run programs as `gameserver` on the host.

## Dev Environment (Local Workstation + Tailscale Funnel)

For day-to-day testing without pushing to `live` or involving GitHub Pages, `rts-server` can serve the static web client and WebSockets from a single port (`--web-dir <DIR>`):

```text
 browser > Tailscale Funnel :443 > 127.0.0.1:8091 (rts-server --web-dir web/dist --env-label dev --allow-any-version)
```

- **Start the dev environment:** `./scripts/dev-server.sh` (auto-rebuilds only missing/stale artifacts, starts `rts-server`, and runs foreground `tailscale funnel --https=443 http://127.0.0.1:8091`, which tears down public access on Ctrl-C).
- **Incremental rebuild flags:**
  - `--web` — rebuild only `web/dist/` (no WASM rebuild; skips `wasm-single/`).
  - `--server` — rebuild only `rts-server` (`--profile arena` by default; `debug` and `release` also supported).
  - `--wasm` — rebuild only multi-threaded `web/public/wasm/` (`./scripts/build-wasm.sh --threads`) and sync directly to `web/dist/wasm/` without re-running Vite.
  - `--watch` — run `vite build --watch --emptyOutDir=false` alongside the server (preserves `web/dist/wasm/`).
  - `--all` / `--no-build` / `--no-typecheck` / `--no-funnel` / `--funnel-port <443|8443|10000>`.
- **Native COOP/COEP headers:** `rts-server --web-dir` sets `Cross-Origin-Opener-Policy: same-origin`, `Cross-Origin-Embedder-Policy: require-corp`, and `Cross-Origin-Resource-Policy: same-origin` on every response, so `SharedArrayBuffer` and multi-threaded `WASM_RAYON` work on first load. `coi-serviceworker.js` is a no-op and `wasm-single/` is not needed.
- **Zero-rebuild client discovery:** When serving `index.html`, `rts-server` injects `<meta name="ochre-server" content="same-origin">` (and `<meta name="ochre-env" content="dev">` when `--env-label` is set). The same web build therefore targets its own origin in dev (showing a `DEV` label and `[DEV]` title) while still defaulting to `wss://ochre-alert.snowfinch-hue.ts.net:8443` on GitHub Pages.
- **One-time workstation Tailscale setup:** enable `funnel` for the node in your Tailscale ACL policy, and optionally run `sudo tailscale set --operator="$USER"` so `tailscale funnel` runs without `sudo`.
- **Optional VM deployment:** the exact same `rts-server --web-dir` binary can also run persistently on a host (e.g. `ochre-alert` behind `tailscale funnel --bg --https=10000 http://127.0.0.1:8091`) if always-on access is ever needed.
