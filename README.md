# Ochre Alert

An isometric, *Red Alert 2*-inspired combined-arms real-time strategy game with seamless *Supreme Commander*-style continuous strategic zoom, built on a multi-core Rust/WebAssembly simulation and supporting up to **32-player** team multiplayer (`1v1` to `16v16` and `8v8v8v8`).

**Play online:** [rlane.github.io/ochre_alert](https://rlane.github.io/ochre_alert/)

## Install Dependencies

On Ubuntu (22.04 / 24.04+), install all required system, Rust, WASM, and Node.js dependencies in one step:

```bash
./scripts/setup-ubuntu.sh
```

Or install manually:
- **Rust** (`stable` + `nightly` with `rust-src` and `wasm32-unknown-unknown` targets)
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

## Test

```bash
# Rust workspace unit & integration tests
cargo test --workspace -- --test-threads=1

# Clippy lints across all crates and targets
cargo clippy --workspace --all-targets -- -D warnings

# Quick multi-player live WebSocket soak check
cargo run --release -p rts-soak -- --quick
```

## Run Locally

**Browser skirmish (dev server with COOP/COEP headers):**

```bash
cd web && npm run dev
```

**Authoritative multiplayer server (concurrent lobbies):**

```bash
cargo run --release -p rts-server -- --port 8080 --max-matches 8
```

## Design Documentation

See [`DESIGN.md`](DESIGN.md) for full unit/building mechanics, economy, map tiers, networking, AI profiles, and architecture details.
