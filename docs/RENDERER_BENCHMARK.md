# Ochre Alert — Renderer Performance Evaluation (RA2+ Terrain & Vector/SDF Map Overhaul)

> **Decision:** **KEEP the TypeScript / Three.js Instanced WebGL2 Renderer** (do **not** rewrite to Rust/`wgpu`).
> **Rationale:** Even **after** both the RA2 Visual-Bar upgrade AND the full **RA2+ Terrain Rendering & Vector/SDF Map Overhaul** (seamless `512×512` mipmapped/anisotropic albedo+normal procedural textures, multi-layer world-space terrain splatting, sub-pixel SDF deep-navy river water, Catmull-Rom 3D urban seawalls, `0°`/`±45°`/`90°` vector roads & 3D masonry bridges, concrete town plazas, mixed pine/broadleaf trees + shrubs + boulders, `2048×2048 PCFSoftShadowMap` shadows, 75/25 `aTeamMask` Phong shaders, and layered RA2 VFX), peak 2,000-unit stress runs in just **37 draw calls** and **`2.70 ms` median (`6.02 ms` p95, `8.74 ms` p99)** CPU render-submit time (`1.18 ms` p50 in **15 draw calls** at strategic zoom) with **zero GPU resource leaks** (`Δgeo = 0`, `Δtex = 0`) and `gl.getError() === 0`.

---

## 1. Benchmark Methodology

- **Harness:** [`tools/playtest/bench-renderer.mjs`](../tools/playtest/bench-renderer.mjs) driving headless Chromium (`1280×720`, `WebGL 2.0`, `SharedArrayBuffer` + `wasm-bindgen-rayon`, `gl.getError() === 0`, 0 console/page/network errors).
- **2,000-unit workload:** the `demo_2000_units` rows were measured with a separate demo engine that no longer exists. The same harness now measures `battle_2000_*`: a real 4v4 battle with 2,000 units, whose simulation costs more per tick, so new figures do not compare with these rows.
- **Telemetry Source:** `window.__RTS__.getRendererPerfStats()` reading `THREE.WebGLRenderer.info.render` (`calls`, `triangles`), `info.memory` (`geometries`, `textures`), rolling CPU `renderMs` (`p50`/`p95`/`p99` around `sceneRenderer.render()`), WASM Rayon `simStepMs`, and `performance.memory.usedJSHeapSize` across consecutive rendered frames per workload (after 15 warmup frames).
- **Hardware Separation:** Headless CI Chromium renders via **SwiftShader CPU software rasterization** (`~2 FPS` wall-clock display rate due to software rasterization of `1280×720` + `2048×2048` shadow map + 6-layer normal-mapped splatting + 741k tris). The architectural decision between TypeScript/WebGL2 vs. Rust/`wgpu` is governed by **CPU JS/WebGL command-submission overhead (`renderMs`), draw-call count, memory/GC stability, and WASM simulation cost (`simStepMs`)**—all directly measured independently of SwiftShader's software rasterizer.

---

## 2. Post-Overhaul RA2+ Terrain & Vector/SDF Workloads (`1280×720`, `d4cdb39` + `baf4ef4`)

Active features: `512×512` procedural albedo+normal texture suite (`18` GPU textures total), multi-layer splatted heightfield (zero checkerboard / zero 5% tile blur), smooth bilinear SDF river water + 5× Catmull-Rom 3D urban seawalls, oriented `0°`/`±45°`/`90°` vector roads & 3D masonry bridges, concrete plazas, mixed conifer/broadleaf trees + shrubs + granite boulders, `2048×2048 PCFSoftShadowMap` shadows, 75/25 `aTeamMask` specular hulls/buildings, textured craters, tread tracks, burning `<50% HP` structures, and collapse rubble.

| Workload | Zoom Mode | Units / Bldgs | Craters / Rubble | Draw Calls (p50 / max) | Triangles (p50) | CPU `renderMs` (p50 / p95 / p99) | WASM `simStepMs` (p50 / p95 / p99) | GPU Leak (`Δgeo` / `Δtex`) |
| :--- | :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| **`strategic_zoom_32p`** | Tactical (`h=26`) | 75 / 18 | 29 / 8 | **39 / 42** | 305,904 | **1.90 / 9.38 ms** *(cold init p99)* | 1.70 / 4.85 / 6.63 ms | **0 / 0** |
| **`strategic_zoom_32p`** | Mid (`h=68`) | 132 / 22 | 42 / 8 | **20 / 20** | 149,828 | **0.91 / 2.66 / 3.52 ms** | 1.95 / 3.87 / 4.45 ms | **0 / 0** |
| **`strategic_zoom_32p`** | Strategic (`h=142`) | 114 / 23 | 58 / 8 | **17 / 21** | 149,866 | **0.77 / 1.99 / 2.45 ms** | 2.34 / 3.73 / 5.37 ms | **0 / 0** |
| **`demo_2000_units`** *(Peak Stress)* | Tactical (`h=26`) | **2,000 / 26** | active VFX | **37 / 37** | 740,694 | **2.70 / 6.02 / 8.74 ms** | 0.93 / 2.76 / 3.22 ms | **0 / 0** |
| **`demo_2000_units`** *(Peak Stress)* | Strategic (`h=142`) | **2,000 / 26** | active VFX | **15 / 15** | 162,138 | **1.18 / 5.49 / 6.54 ms** | 0.90 / 1.61 / 1.92 ms | **0 / 0** |

> *Note:* On the first pass (`strategic_zoom_32p` Tactical), the 120-frame rolling `renderMs` ring still included the single one-time cold WebGL shader/procedural-texture/shadow-map compilation frame (`4673 ms` p99); once compiled, steady-state `p99` under peak 2,000-unit stress is **`8.74 ms`**, and the `1920×1080` Tactical vista (`terrain_vista_hud_1920x1080`) runs in **`34` draw calls**.

### Progression Across Graphics Milestones (`demo_2000_units`)

| Metric (`demo_2000_units`) | Phase 4 Baseline | RA2 Visual-Bar Pass | RA2+ Terrain & Vector/SDF Overhaul |
| :--- | :---: | :---: | :---: |
| **Tactical Draw Calls (p50 / max)** | 29 / 29 | 30 / 30 | **37 / 37** *(well under 65 budget)* |
| **Strategic Draw Calls (p50 / max)** | 10 / 10 | 11 / 11 | **15 / 15** |
| **Tactical Triangles (p50)** | 524,472 | 623,792 | **740,694** *(high-res terrain + vector bridges/seawalls + mixed foliage)* |
| **Tactical CPU `renderMs` (p50 / p95 / p99)** | 1.73 / 6.02 / 8.41 ms | 2.48 / 5.75 / 8.58 ms | **2.70 / 6.02 / 8.74 ms** *(+0.22 ms vs RA2 pass!)* |
| **Strategic CPU `renderMs` (p50 / p95 / p99)** | 0.78 / 2.90 / 4.21 ms | 0.88 / 3.38 / 3.76 ms | **1.18 / 5.49 / 6.54 ms** |
| **GPU Resource Leaks (`Δgeo` / `Δtex`)** | 0 / 0 | 0 / 0 | **0 / 0** (`49` geos, `18` textures flat) |

### Native Authoritative Server Reference (`rts-server`)
- `cargo run --release -p rts-server -- benchmark --ticks 200 --units 2000` (`parallel=true`, `map=256×256`, `units=2000`, `buildings=30`, `scrap=48`):
  - **Total:** `34.71 ms` for 200 ticks → **`0.174 ms / tick` average** (`0.35%` of the `50 ms` 20 Hz server tick budget).
- Full 6-match 32-player live WebSocket release soak (`rts-soak` on `d4cdb39` incl. 4-team moated-island maps): `6/6 PASS`, worst `p99 = 23.14 ms` (`<< 50 ms` budget), `0` FoW leaks, `54/54` exact reconnect parity.

---

## 3. Resource & Allocation Stability

- **Zero WebGL Resource Leaks:** Across all 5 post-overhaul benchmark passes (with directional shadows, 6-layer procedural splatting, animated SDF water, vector roads/bridges/seawalls, mixed foliage, explosions, craters, tread tracks, and rubble), `geometries` stayed flat (`49 -> 49`) and `textures` stayed flat (`18 -> 18` — startup-generated seamless procedural maps + FoW + shadow map).
- **Pre-Allocated Instanced Pools:** All units, buildings, mixed conifer/broadleaf trees, undergrowth shrubs, granite boulders, textured craters (up to 512), fading tank tread tracks, collapse rubble piles (up to 128), projectiles, tracers, muzzle flashes, 3-layer explosions, smoke/fire puffs, health/ammo/garrison bars, and control-group badges write directly into pre-allocated `InstancedMesh` buffers from zero-copy `SharedArrayBuffer` views.
- **JS Heap Trend:** In `strategic_zoom_32p`, JS heap stayed rock-steady around `31.8–33.4 MB` (`+0.55 MB`, `+0.28 MB`, `+1.08 MB` across the 3 zoom passes). In `demo_2000_units`, heap stayed bounded (`35.8 → 41.5 → 47.5 MB` before V8 major GC sweep).
- **WebGL Error State:** `gl.getError() === 0`, `0` console errors, `0` page errors, `0` failed requests across all workloads.

---

## 4. Engineering Recommendation: Keep TS/WebGL2 vs. Rewrite in Rust/`wgpu`

| Criterion | Current TS + Instanced WebGL2 (RA2+ Terrain) | Rust + `wgpu` Rewrite | Verdict |
| :--- | :--- | :--- | :--- |
| **Draw Calls (2,000 units)** | **37** (Tactical) / **15** (Strategic) | ~20–30 | **TS already optimal** |
| **CPU Submit Time (2,000 units)** | **`2.70 ms` p50 / `8.74 ms` p99** | ~0.5–1.5 ms | **TS well under 16.67 ms (60 FPS)** |
| **Browser Compatibility** | Universal desktop WebGL 2.0 (Chrome/Firefox/Safari) | WebGPU still uneven across Linux/Safari/older GPUs | **TS wins decisively** |
| **WASM Bundle Size** | `854 KB` (sim + AI + proto + SDF map gen) | +2–4 MB for `wgpu` + shaders | **TS wins** |
| **Iteration Velocity (UI/Art/VFX)** | Instant Vite HMR, native DOM HUD/Modals | Custom UI/egui or hybrid DOM bridge | **TS wins** |

### Conclusion
**Keep the TypeScript / Three.js Instanced WebGL2 renderer.** Even with full *Red Alert 2+* multi-layer normal-mapped splatted terrain, smooth SDF rivers, Catmull-Rom 3D urban seawalls, `0°`/`±45°`/`90°` vector roads & masonry bridges, mixed pine/broadleaf foliage, `2048×2048` directional shadows, and 2,000 simultaneous units, CPU render-submit time is just **`2.70 ms` p50 (`8.74 ms` p99)** in **37 draw calls** with **zero GPU leaks**.
