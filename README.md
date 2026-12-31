# Ochre Alert

An isometric, *Red Alert 2*-inspired combined-arms real-time strategy game with seamless *Supreme Commander*-style continuous strategic zoom, built on a multi-core Rust/WebAssembly simulation and supporting up to **32-player** team multiplayer (`1v1` to `16v16` and `8v8v8v8`).

**Play online:** [rlane.github.io/ochre_alert](https://rlane.github.io/ochre_alert/)

## Install Dependencies

On Ubuntu (22.04 / 24.04+), install all required system, Rust, WASM, and Node.js dependencies in one step:

```bash
./scripts/setup-ubuntu.sh
```

Or install manually:
- **Rust** through `rustup` (it installs the version in `rust-toolchain.toml` by itself, and `scripts/build-wasm.sh` installs the nightly version in `scripts/nightly-version`)
- **`wasm-pack`** (`cargo install wasm-pack`)
- **Node.js 20+** and `npm`

## Build

```bash
# Build multi-threaded WASM module (use --single for stable single-threaded fallback)
./scripts/build-wasm.sh

# Build web frontend
cd web && npm install && npm run build

# Build native authoritative multiplayer server
cargo build --release -p rts-server
```

The web client only connects to a server that was built from the same git commit. Build from a git checkout, or set `OA_GIT_COMMIT` for both builds. `rts-server --allow-any-version` turns the check off, for example while developing.

## Test

```bash
# Rust workspace unit & integration tests
cargo test --workspace

# Timing budgets and 32-player soak matches (run on an otherwise idle machine)
cargo test --workspace -- --ignored --test-threads=1

# Frontend type check, lint and unit tests
cd web && npm run typecheck && npm run lint && npm test

# Formatting (leaves the bots alone) and Clippy lints
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings

# Quick multi-player live WebSocket soak check
cargo run --release -p rts-soak -- --quick
```

CI runs these on every pull request, except the timing budgets.

To check formatting and Clippy before every commit that changes Rust code, install the pre-commit hook once per clone:

```bash
./scripts/install-hooks.sh
```

It checks the files as they are in your working tree, and skips commits that only change bots. `git commit --no-verify` skips it, and `./scripts/install-hooks.sh --uninstall` removes it.

**Golden files** (`crates/*/tests/golden/`) record exact simulation output and bot orders. A refactor must leave them unchanged. When you change behaviour or balance on purpose, regenerate them and commit the diff with your change:

```bash
UPDATE_GOLDEN=1 cargo test --workspace golden
```

They depend on how the C math library rounds, so they match on glibc 2.41+ (Debian 13, the CI image). If a failure says your math library differs, see `crates/rts-testkit`.

**Generated client constants** (`web/src/bridge/generated/`, `tools/playtest/lib/generated/`) hold the record layouts, flags, default game variables and other values that the web client shares with the simulation. Change them in Rust (game variables, such as costs, in `crates/rts-sim/src/game_vars.toml`), then run the command above; tests fail while the files are out of date. If a memory layout changes, also raise `ABI_VERSION` in `crates/rts-sim/src/abi.rs`, so that the client rejects an old WASM build. To share another value, add it to `crates/rts-sim/tests/client_constants.rs`.

## Run Locally

**Browser skirmish (dev server with COOP/COEP headers):**

```bash
cd web && npm run dev
```

**Single-origin dev environment (web assets + WebSockets + Tailscale Funnel):**

```bash
./scripts/dev-server.sh            # incremental build + local server + foreground Tailscale Funnel
./scripts/dev-server.sh --no-funnel --watch   # localhost-only with live web rebuilds
```

See [`docs/DEPLOYMENT.md`](docs/DEPLOYMENT.md) for incremental flags (`--web`, `--server`, `--wasm`, `--all`, `--no-build`) and one-time Tailscale setup.

**Authoritative multiplayer server (concurrent lobbies):**

TLS (`wss://`) is enabled by default and requires PEM certificate chain (`--tls-cert`) and private key (`--tls-key`) files:

```bash
# Production / TLS (wss://, default)
cargo run --release -p rts-server -- serve \
  --tls-cert /path/to/fullchain.pem \
  --tls-key /path/to/privkey.pem \
  --bind 0.0.0.0 --port 8080 --max-matches 8

# Local development / automated tests (explicit plain ws:// opt-out)
cargo run --release -p rts-server -- serve --no-tls --port 8080 --max-matches 8
```

With `--replay-dir DIR` (or `OCHRE_REPLAY_DIR`), the server saves the replay of every match in `DIR`, named after the time, the server's commit and the match ID. One of a match with 8 players takes about 7 MB per 10 minutes. A replay ends early when it reaches `--max-replay-mb` (default 64). When the replays in `DIR` exceed 1 GB, the server deletes the oldest ones. It does not record matches that start while less than 1 GB of the disk is free.

Bug reports submitted from the in-game `F9` dialog upload automatically via `POST /api/bug-reports` to the connected game server (or to `./bug-reports/` via the Vite dev/preview middleware when running locally), with a **Download Locally** button in the modal. Pass `--bug-report-dir <PATH>` to customize storage on `rts-server`, or `--no-bug-reports` to disable the endpoint.

`rts-server` also provides subcommands for replay, bug report, and benchmark workflows (`serve` is the default when omitted):

```bash
# Replay verification, scrubbing, and checkpoint extraction
rts-server replay verify match.oareplay
rts-server replay scrub match.oareplay --tick 200
rts-server replay extract-checkpoint match.oareplay --tick 200 --out slice.oastate

# Bug report inspection, listing, and export
rts-server bugreport inspect report.oabug.json [--extract-screenshot live.png]
rts-server bugreport list [bug-reports]
rts-server bugreport export match.oareplay --tick 200 --out report.oabug.json

# Headless simulation benchmark
rts-server benchmark --ticks 40 --units 2000
```

## Deployment

To release a commit, move the branch `live` to it: `git push origin master:live`. Several versions of the server run side by side, so an update neither locks players out nor ends their matches. See [`docs/DEPLOYMENT.md`](docs/DEPLOYMENT.md).

## Design Documentation

See [`DESIGN.md`](DESIGN.md) for full unit/building mechanics, economy, map tiers, networking, AI profiles, and architecture details.

## License

Licensed under the [Apache License, Version 2.0](LICENSE).
