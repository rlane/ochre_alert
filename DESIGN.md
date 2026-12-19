# Project Design Document: Ochre Alert

> **Title:** Ochre Alert
> **Genre:** Real-Time Strategy (Large-Scale Isometric Team RTS)
> **Platform:** Desktop Web Browsers (WebAssembly + `SharedArrayBuffer` / Web Workers)
> **Core Stack:** Rust (Authoritative Server & Shared WASM Simulation) + TypeScript Frontend (Clean boundary for optional future Rust/`wgpu` rewrite)

---

## 1. Vision & Design Pillars

### High Concept
An isometric, *Red Alert 2*-inspired real-time strategy game built for massive team battles (up to **32 players**), featuring seamless *Supreme Commander*-style full-map strategic zoom. A tight, readable roster of four units and three buildable structures creates deep combined-arms tactics where positioning, terrain, and teamwork outweigh raw APM or tech-tree memorization.

### Core Pillars
1. **Readable, Iconic Aesthetics with Full-Map Scale**
   - Crisp isometric presentation inspired by *Red Alert 2*: bold team colors, chunky readable unit silhouettes, destructible civilian towns, and punchy explosions.
   - Continuous camera zoom from street-level skirmishes all the way out to the entire battlefield, transitioning smoothly to clean tactical icons at strategic altitudes.
2. **Tight Rock-Paper-Scissors Depth (No Bloat)**
   - Only **4 unit types** (Engineer, Infantry, Tank, Helicopter) and **3 buildable structures** (Barracks, Factory, Helipad).
   - No static defensive turrets—fortified infantry, stealth forests, garrisonable civilian buildings, and combined-arms positioning *are* the defense.
3. **Every Player Always Matters**
   - Designed for mixed-skill lobbies up to 16v16. Fixed passive credit income prevents economic zeroing-out.
   - Falling behind or losing your base never removes you from the match: an Engineer automatically respawns at a teammate's Barracks, and support roles (salvaging battlefield scrap, repairing frontline structures, assisting teammate construction, fortifying chokepoints) remain high-impact all game.
4. **Modern Multi-Core Web Engineering**
   - Written in Rust for high-throughput multi-core simulation on both the authoritative server and browser WASM worker pool (`SharedArrayBuffer` + Web Workers).
   - Server-authoritative architecture with Fog-of-War-culled delta snapshots ensures cheat resistance, instant reconnection, spectator support, and smooth 32-player scaling.

---

## 2. Match Flow, Victory & Team Cooperation

### Match Modes & Lobbies
- **Flexible Team Configurations:** Supports anything from 1v1 duels up to 16v16 team warfare, as well as multi-team matches (e.g., 4v4v4v4, 8v8v8v8) up to 32 total player slots.
- **AI Bots:** Available for offline single-player skirmish (running locally in the browser WASM worker pool), co-op vs. AI, and filling empty or disconnected slots in multiplayer lobbies.
- **Spectator Mode & Replays:** Dedicated spectator slots with live switching between omniscient view and team Fog of War views, plus full match replay saving/playback.

### Starting State
- Each player spawns in their team's starting zone with:
  - **1 Engineer**
  - **Starting Credits** (enough to immediately order the Engineer to construct a Barracks and begin producing early units without dead downtime).

### Victory & Elimination Rules
- **Win Condition:** A team wins when **all enemy production buildings** (Barracks, Factories, and Helipads) on the map are destroyed.
- **No Early Player Elimination (Engineer Respawn):**
  - If an individual player has **0 Engineers** and **0 Barracks**, a replacement Engineer automatically spawns for them at a surviving teammate's Barracks after a short cooldown (e.g., 10–15 seconds), prioritizing the safest/rear-most teammate Barracks.
  - Because production buildings are expensive and high-HP, teams naturally anchor around defended forward bases and fallback hubs.

### Team Cooperation Mechanics
Economies and production queues remain **per-player** (no direct credit gifting or queuing units inside a teammate's building), keeping personal progression clear while making physical battlefield cooperation vital:
- **Shared Team Vision:** All teammates share a unified Fog of War visibility map.
- **Cooperative Engineering:** Any player's Engineer can repair damaged teammate buildings and assist in constructing teammate buildings once started on-site (multiple Engineers stack build/repair speed).
- **Tactical Communication:** Map pings (attack, defend, scrap here, need repair) and freehand tactical drawing directly on the strategic zoom overlay, visible to teammates with player colors and auto-fade timers.

---

## 3. Economy & Production

### Income Streams
1. **Fixed Passive Income & Capturable Oil Derricks:** Every player receives a constant base stream of credits per second (`+10 credits/sec`), augmented by **`+1 credit/sec` to every player on a team** for each neutral **Oil Derrick** that team controls. There are no harvesters to manage; macro attention stays focused on spending, map control, and contested secondary objectives.
2. **Scrap Economy (50% Vehicle/Aircraft Wreckage Value):**
   - Whenever a heavy vehicle or aircraft (**Tank** or **Helicopter**) is destroyed, it leaves behind a **Scrap** wreckage pile worth **50% of the dead unit's credit cost** (**Infantry** and **Engineers** drop **0 scrap**).
   - **Engineer Reclamation:** Only **Engineers** can collect scrap (channeling briefly on-site to convert wreckage into credits for their owner).
   - **Persistence & Destruction:** Scrap persists indefinitely on the battlefield unless collected by an Engineer or obliterated by heavy explosives (tank shells, helicopter rockets) or crushed by tanks. This creates intense secondary objectives over contested battlefields—winning a fight and securing the wreckage yields a massive economic swing.

### Construction & Production Rules
- **Upfront Payment:**
  - **Buildings:** A specific Engineer must be ordered to construct a building at a target location; the site is **not reserved** until that Engineer physically arrives on-site. Upon arrival, if the footprint is valid and clear, the location is claimed, the full credit cost is deducted upfront, and the construction foundation spawns (allowing additional friendly or teammate Engineers to assist and speed up construction). If the location is blocked upon arrival, the order fails without reserving the site or charging credits. Canceling an incomplete structure refunds credits proportional to remaining unbuilt HP (e.g., 75% of unbuilt value).
  - **Units:** Enqueuing a unit at a specific Barracks, Factory, or Helipad deducts its full credit cost immediately. Canceling a queued unit refunds 100% of its cost.
- **Expensive, High-HP Structures:** Buildings are very expensive compared to individual units and possess deep health pools. Losing a Factory or Helipad is a major strategic setback; defending and repairing damaged buildings with Engineers is heavily rewarded.
- **Per-Player Unit Cap:** Each player has a fixed unit cap (e.g., 40–60 units, tunable by lobby size). This keeps 32-player matches performant (bounded max entity count ~1,500–2,000 units), prevents a single player from crowding out teammates, and encourages investing surplus credits into expensive units (Tanks/Helicopters) or forward production hubs.

---

## 4. Units, Buildings & Combat Mechanics

### Combined-Arms Rock-Paper-Scissors

```mermaid
graph LR
    Inf["Infantry\n(Bazookas / Rifles / Fortify / Stealth)"]
    Tank["Tank\n(Long-Range Cannon / Crush / Siege)"]
    Heli["Helicopter\n(Fast / Ignores Terrain / Ground Gun + Air/Ground Rockets)"]
    Eng["Engineer\n(Build / Repair / Scrap)"]
    Bldg["Production & Civilian Buildings"]

    Inf -- "Bazookas (close range)\n& Forest/Building Ambushes" --> Tank
    Inf -- "Rifles shred air" --> Heli
    Tank -- "Outranges fortified infantry\n& crushes unfortified" --> Inf
    Tank -- "High siege damage" --> Bldg
    Heli -- "Mobility + Rockets\n(manual Helipad reload)" --> Tank
    Heli -- "Rockets (effective air-to-air)" --> Heli
    Eng -. "Builds, Repairs & Reclaims 50% Scrap" .-> Bldg
```

### Combat & Ballistics Model
- **Two-Tier Ballistic Simulation:**
  - **Swept-Ray Small Arms (Infantry Rifles & Helicopter Autocannons):** Resolved within a single simulation tick as a physical swept line-segment raycast with angular spread. Shots still check physical obstruction along the path (terrain, buildings, and any friendly or enemy unit in the line of fire), keeping full friendly fire and stray-shot behavior without multi-tick bullet entity overhead. Rendered client-side via a single instanced tracer draw call.
  - **Multi-Tick Physical Ordnance (Tank Shells, Bazookas, Helicopter Rockets):** Simulated across multiple ticks in 3D world space with velocity, arc/trajectory, swept-segment collision (`prev_pos -> next_pos` to prevent tunneling at 20 Hz), and radial splash damage.
- **Distance-Based Accuracy:** Accuracy scales inversely with distance to target:
  $$\text{SpreadAngle}(d) = \theta_{\text{base}} + k \cdot \left(\frac{d}{R_{\max}}\right)^p + \theta_{\text{move}}$$
  - Point-blank engagements are highly accurate and lethal.
  - At max range, dispersion widens substantially—favoring sustained bombardment (Tanks shelling fortified Infantry or buildings) over reliable burst kills.
  - Moving while firing (e.g., Tanks) adds $\theta_{\text{move}}$, rewarding stationary firing positions when contesting range.
- **Splash & Friendly Fire:** **Full friendly fire** is enabled across both swept-ray small arms and explosive ordnance (tank shells, helicopter rockets, bazookas). Stray shots and blast radii damage allied units and buildings equally, rewarding clean firing lines, spread formations, and deliberate positioning over blind unit blobbing.

### Unit Roster

| Unit | Built At | Role | Strengths | Weaknesses / Counters |
| :--- | :--- | :--- | :--- | :--- |
| **Engineer** | Barracks *(auto-respawn fallback)* | Builder, repairer, scrap collector | Builds/repairs own & teammate buildings; collects 50% scrap; automated repair/reclaim patrols | Unarmed, fragile, crushed by tanks |
| **Infantry** | Barracks | Core anti-tank, anti-air, area defense | Rifles shred Helicopters & Infantry; Bazookas melt Tanks up close; **Fortify** for high damage resistance; **Stealth** in forests & civilian buildings | Short accurate range; immobile while fortified; slowly worn down by distant Tanks; crushed by Tanks if unfortified |
| **Tank** | Factory | Siege, frontline anchor, anti-fortification | Long-range cannon wears down fortified Infantry outside bazooka range; high damage vs. production & civilian buildings; independent rotating turret (fires while moving); crushes unfortified Infantry & Engineers | Blocked by forests/cliffs/water; ambushed by close-range Infantry; hunted by Helicopters |
| **Helicopter** | Helipad | Fast raider, anti-armor, air-to-air interceptor | High speed; flies over all terrain/obstacles; infinite ground-only gun ammo + automatic high-damage splash **Rockets** (effective vs. Tanks and enemy Helicopters) | Very expensive (high 50% scrap risk); easily shot down by Infantry; cannot engage enemy air without rockets; requires manual return to a friendly Helipad to replenish rockets |

#### Detailed Unit Mechanics
- **Engineer:**
  - Must be specifically ordered to construct a building at a target location; the site is only claimed and paid for once the Engineer arrives on-site. Additional friendly or teammate Engineers can then assist construction on-site to accelerate build speed (diminishing returns optional to prevent instant frontline pop-up).
  - Supports **Auto-Repair** (repairs damaged friendly/teammate buildings within radius) and **Area Scrap Collect** (automatically harvests scrap in a designated zone or along a patrol route).
- **Infantry:**
  - Individual controllable units (not rigid squads), allowing fine spread against splash damage.
  - **Fortify Ability:** Toggle command. Takes ~3–5 seconds to dig in (visual sandbag/entrenchment ring) and ~2–3 seconds to pack up. While fortified: immobile, massively increased damage resistance (especially vs. rifles and splash), immune to tank crushing, and slight stability/accuracy bonus.
  - **Forest & Civilian Building Cover:** Inside forests or garrisoned inside civilian buildings, Infantry gain cover damage reduction and become **invisible** to enemies until they open fire (brief reveal timer) or an enemy unit enters very short proximity detection range.
- **Tank:**
  - Hull and turret rotate independently; hull turn speed matters for maneuvering around chokepoints, while the turret tracks targets and fires on the move with reduced accuracy.
  - **Crush Mechanic:** Moving directly over unfortified Infantry or Engineers kills them instantly, creating intense micro tension (Infantry must fortify in time, stay in forests/buildings, or kite with bazookas).
- **Helicopter:**
  - Hovers freely in airspace (can strafe, kite, and hold position over cliffs or water).
  - **Dual Weapon Loop:** Uses an infinite-ammo autocannon/machine gun continuously against **ground targets only**, and automatically fires **Rockets** (high damage + splash) against both **ground targets and enemy Helicopters**. Rockets are highly effective air-to-air, allowing loaded Helicopters to intercept enemy air. Once rockets are depleted, the Helicopter can still skirmish ground units with its gun (but cannot engage enemy air) and requires a **manual return** order to any friendly Helipad to reload its rocket pods.

### Building Roster

| Building | Produces | Key Traits |
| :--- | :--- | :--- |
| **Barracks** | Engineer, Infantry | Lowest building cost; acts as automatic Engineer respawn anchor for teammates who lose all Engineers & Barracks. |
| **Factory** | Tank | Expensive, large footprint, very high HP; requires clear ground egress for tanks. |
| **Helipad** | Helicopter | Expensive, high HP; functions as both production pad and **rocket replenishment station** for friendly Helicopters (multiple helicopters queue/rotate onto open pads). |

*Note: There are intentionally no static turrets, walls, or power plants.*

#### Neutral Map Structures: Civilian Buildings & Oil Derricks
- **Civilian Buildings:** Scattered across maps (town squares, rural houses, industrial warehouses, bridge guardhouses) in classic *Red Alert 2* style.
  - **Garrisoning:** Friendly Infantry can enter unoccupied (or friendly-occupied) civilian buildings up to a per-building capacity scaled by structure size (e.g., 4–6 Infantry for small houses, 10–12 for large buildings).
  - **Effect:** Identical to forests—grants defensive cover and **stealth** until firing or an enemy approaches within very short range.
  - **Destructibility:** Unlike forests, civilian buildings have HP and can be shelled and demolished by Tanks or Helicopter rockets. When a civilian building is destroyed, surviving garrisoned Infantry are **ejected into the rubble at low HP**, turning urban fights into tense siege puzzles with brief scramble and follow-up moments.
- **Oil Derricks (`4×4`, Indestructible Secondary Objective):** Placed symmetrically in off-main-road hilltop plateaus and flank countryside clearings (4 per map).
  - **Indestructible:** Immune to all weapon fire and splash damage; never auto-targeted by combat units; never counts toward production-building victory checks.
  - **60-Second Cooperative Engineer Capture:** Any Engineer can channel capture via `RepairOrAssist` (60.0 engineer-seconds solo; scales linearly with multiple friendly/teammate Engineers: 2 Engineers = 30 s, 3 Engineers = 20 s). Abandoned progress holds for 5 seconds before gently decaying; enemy Engineers can recapture owned Derricks.
  - **Team-Wide Income & Local Vision:** Each captured Oil Derrick grants **`+1 credit/sec` to every player on the owning team** plus modest local vision (`10.0` tiles) to spot contesting Engineers.

### Baseline Tuning Targets *(Starting Point for Playtesting)*
*Assuming fixed income of `10 credits/sec` per player:*

| Entity | Cost (Credits) | Build Time | Relative HP | Notes |
| :--- | :---: | :---: | :---: | :--- |
| **Engineer** | 100 | 6 s | Low (60) | 0 scrap on death |
| **Infantry** | 80 | 4 s | Low (80; ~3x effective HP fortified) | 0 scrap on death |
| **Tank** | 400 | 12 s | High (550) | 200 scrap on death |
| **Helicopter** | 650 | 16 s | Medium-Low (260) | 325 scrap on death; e.g. 6–8 rockets per reload |
| **Barracks** | 1,200 | 25 s (1 Eng) | Very High (4,000) | Starting credits ~1,500 |
| **Factory** | 2,200 | 40 s (1 Eng) | Very High (6,000) | Forward placement is high risk/reward |
| **Helipad** | 2,000 | 35 s (1 Eng) | Very High (5,000) | Reloads 1 helicopter at a time (~4 s full reload) |

---

## 5. Map, Terrain & Fog of War

### Fog of War & Stealth
- **Two-Layer Visibility:**
  - **Shroud (Explored):** Terrain, elevation, forests, and last-seen state of civilian/enemy buildings remain visible once explored.
  - **Live Vision:** Provided by all friendly and teammate units and buildings. Enemy units, scrap piles, and live building construction/health updates are only visible inside live team vision.
- **Line of Sight & Elevation:** High ground extends vision radius and can block low-ground sightlines across cliffs.
- **Stealth Reveal Rules:** Infantry in forests or civilian buildings are invisible even inside enemy live vision, revealed only when:
  1. They fire a weapon (brief reveal window, e.g., 2.5 seconds), OR
  2. An enemy unit enters very close proximity (e.g., 2–3 tile detection radius).

### Terrain Types & Passability

| Terrain | Infantry / Engineer | Tank | Helicopter | Special Properties |
| :--- | :---: | :---: | :---: | :--- |
| **Open Ground / Roads** | Passable | Passable | Passable | Roads grant slight movement speed bonus |
| **Forest** | Passable | **Impassable** | Passable | Cover bonus + Stealth for Infantry |
| **Cliffs / Steep Slopes** | Impassable | Impassable | Passable | Blocks ground movement & low-ground LOS |
| **Water** | Impassable | Impassable | Passable | Bridges create ground chokepoints |
| **Civilian Building** | Garrisonable | Impassable | Passable | Cover + Stealth for Infantry; destructible |

### Map Format & Generation
- **Data-Driven Map Schema:** Maps are stored in a compact versioned format (JSON metadata + binary tile/height/nav layers) containing:
  - Heightmap & terrain classification grid
  - Civilian building placements & presets
  - Team spawn regions (scalable from 2 to 32 players)
  - Visual biome metadata (temperate European town, desert industrial, snowy alpine, urban river crossing)
- **Handcrafted + Procedural Support:** Supports both curated competitive/team maps and symmetric procedural map generation (e.g., seeded mirrored terrain, towns, forests, and river crossings) so 32-player lobbies never get stale, plus a future browser-based map editor.

---

## 6. Camera, Visual Direction & Controls

### Visual Direction (*Red Alert 2* Inspiration)
- **Low-Poly 3D Isometric Presentation:** Low-poly 3D unit, building, and terrain meshes rendered through a fixed-angle orthographic isometric camera (classic 2:1 dimetric feel). Styled with *Red Alert 2*'s vibrant industrial palette and chunky readable silhouettes, enabling smooth independent tank turret rotation, helicopter tilt/altitude shadows, bold team-color striping (32 distinct player shades grouped by clear team palettes, with a team-color toggle), muzzle flashes, smoke trails, and persistent scorch craters.
- **Visual Readability First:** Every unit state must be legible at a glance:
  - Fortified Infantry display sandbags/entrenchment rings.
  - Tanks clearly separate hull facing from turret facing.
  - Helicopters show ground shadow offset for altitude and a clear rocket-pod ammo indicator (both on the 3D model and on strategic icons) so players can immediately tell which Helicopters need a manual Helipad reload.
  - Scrap piles visually reflect their source wreckage (twisted tank hulls, rotor blades, gear crates) scaled by credit value.

### Strategic Zoom (*Supreme Commander* Style)
- **Continuous Smooth Zoom:** Mouse wheel smoothly zooms from close-up tactical isometric combat all the way out to the full map in one unbroken motion, zooming toward the cursor position.
- **Dynamic LOD & Tactical Icons:**
  - **Close Zoom:** Full detailed unit/building rendering, animations, muzzle flashes, terrain props, health/progress bars on hover or damage.
  - **Mid Zoom:** Simplified unit silhouettes, crisp team outlines, emphasized projectile tracers.
  - **Strategic Zoom (Full Map):** Units and buildings seamlessly morph into clean, high-contrast **tactical icons** (distinct geometric shapes for Engineer, Infantry, Fortified Infantry, Tank, Helicopter, Barracks, Factory, Helipad, Scrap), overlaid with order paths, team pings, tactical drawings, and Fog of War boundaries.
- **Command Parity:** All selection, movement, formation drag, production, and ping commands work identically at every zoom level.

### Controls & Quality-of-Life UX
- **Selection & Groups:** Box-select, Shift-add/remove, double-click (or Ctrl-click) to select all visible units of the same type, `Ctrl+1..9` control groups, and idle-Engineer cycling hotkey.
- **Orders & Formations:**
  - **Formation Drag-Move:** Right-click-and-drag draws a formation line/facing preview so players can quickly spread Infantry against splash damage or form a concave of Tanks.
  - **Attack-Move, Patrol, Stop, Fortify (`F`):** Standard hotkeys with clear cursor feedback.
  - **Shift-Queuing:** Chain movement, construction, repair, fortify, and scrap collection orders with visible queued waypoints.
  - **Rally Points:** Set per-structure rally points (including rallying new Engineers directly onto an active construction site or scrap zone).
- **Support Automation:** One-click toggles/commands on Engineers for **Auto-Repair** nearby structures and **Area Scrap Reclaim**, reducing tedious micro for low-APM and support players.
- **HUD Layout:** Minimalist bottom/side command bar inspired by classic C&C clarity—showing current credits, passive rate, unit cap (`24/50`), quick-access selected-building production queue, team status/ping tools, and optional minimap (though strategic zoom makes full-map awareness effortless).

---

## 7. Technical Architecture

### Architectural Overview
The system separates **deterministic/authoritative Rust simulation** from a **TypeScript browser renderer/UI** via a strict, zero-copy shared-memory interface. This allows rapid frontend iteration in TypeScript while preserving a clean migration path to a pure Rust/`wgpu` renderer if rendering performance ever becomes a bottleneck at 32 players.

```mermaid
flowchart TB
    subgraph Server["Authoritative Game Server (Rust / Native Multi-Core)"]
        NetSrv["Network Layer (tokio)\nWebSocket / WebTransport"]
        SimSrv["rts-sim (Rust + rayon)\nFixed 20Hz Multi-Core Sim"]
        AISrv["AI Bot Controller"]
        FoWCull["Per-Team FoW Visibility Culler\n& Delta Snapshot Encoder"]
        ReplayRec["Replay Recorder\n(Command Log + Keyframes)"]

        NetSrv <--> SimSrv
        AISrv --> SimSrv
        SimSrv --> FoWCull
        FoWCull --> NetSrv
        SimSrv --> ReplayRec
    end

    subgraph Browser["Browser Client (COOP/COEP + SharedArrayBuffer)"]
        subgraph MainThread["Main Thread (TypeScript)"]
            Input["Input / Selection / Hotkeys / HUD"]
            NetCli["Network Client\n(Binary Frames)"]
            Renderer["TS Low-Poly 3D Renderer\n(WebGL2 / Three.js)\n(Replaceable with Rust/wgpu)"]
        end

        SAB[("SharedArrayBuffer\nZero-Copy Render State,\nFoW Grid, Command Ring")]

        subgraph Workers["WASM Worker Pool (Rust + wasm-bindgen-rayon)"]
            SimCli["rts-sim WASM\n(Snapshot Interpolation, Local Skirmish,\nReplay Playback, Spatial Queries)"]
            PathW["Parallel Flow-Field &\nFoW / Icon Layout Workers"]
        end

        Input --> SAB
        NetCli <--> SAB
        SAB --> Renderer
        SAB <--> SimCli
        SimCli <--> PathW
    end

    NetSrv <== "Binary Commands (Up)\nFoW-Culled Delta Snapshots (Down)" ==> NetCli
```

### Shared Rust Simulation (`rts-sim`)
A single platform-independent Rust crate (`rts-sim`) powers:
1. **Authoritative Multiplayer Server** (compiled native x86_64/ARM64 with full native `rayon` thread pools).
2. **Browser Client WASM Runtime** (compiled to `wasm32-unknown-unknown` with atomics + `wasm-bindgen-rayon`) for:
   - Offline single-player skirmish (with local AI bots)
   - Replay playback
   - Client-side snapshot interpolation, visual projectile prediction, spatial hit-testing (box select / cursor hover), and tactical icon clustering.

#### Data-Oriented Multi-Core Design
To scale comfortably to 32 players (~2,000 units + thousands of projectiles) at **20 Hz simulation ticks (50 ms budget)**:
- **Structure-of-Arrays (SoA) Storage:** Entity attributes (positions, velocities, health, weapon cooldowns, stance, team/owner) are stored in contiguous flat arrays/generational arenas for cache efficiency and clean parallel slicing.
- **Parallel Tick Pipeline:**
  1. **Command Ingestion:** Validate and apply player & AI commands for the current tick.
  2. **Spatial Index Rebuild:** Build a uniform 2D spatial hash grid (for ground units, air units, buildings, and scrap) in parallel.
  3. **Pathfinding & Steering:**
     - **Flow Fields** for group movement across terrain (shared per destination cell & movement layer: `InfantryLayer`, `TankLayer`; Helicopters use direct vector steering). Flow fields are cached with LRU eviction and computed asynchronously/in parallel across worker threads.
     - Local collision avoidance / separation forces computed in parallel per unit chunk using read-only spatial grid lookups.
  4. **Vision, Fog of War & Stealth:** Compute per-team visibility bitgrids in parallel (one task per team, up to 32 teams/usually 2–4 teams), applying elevation LOS and stealth detection checks.
  5. **Combat & Targeting:** Parallel target acquisition (read-only spatial & FoW grids) -> emit fire events -> spawn physical projectiles in a deterministic batched merge step.
  6. **Projectiles, Damage & Scrap:** Step projectiles in parallel, resolve impacts/splash damage, handle tank crush checks, spawn 50% value scrap, destroy obliterated scrap, and update civilian building collapses.
  7. **Economy, Construction & Victory:** Tick fixed credit income, Engineer build/repair/reclaim progress, production queues, Helicopter rocket reloads, automatic Engineer respawns, and win-condition checks.

### Browser Multi-Core & WASM-to-TypeScript Boundary
- **Mandatory Cross-Origin Isolation:** The web host serves `Cross-Origin-Opener-Policy: same-origin` and `Cross-Origin-Embedder-Policy: require-corp` headers so modern desktop browsers enable `SharedArrayBuffer` and WASM multi-threading (`+atomics,+bulk-memory,+mutable-globals`).
- **Clean Rewrite Boundary (TS -> Optional Rust/`wgpu`):**
  - TypeScript **never** implements game logic, collision, pathfinding, or network state parsing.
  - WASM exposes a tiny, stable FFI + shared-memory layout:
    - **Inbound Ring Buffer:** UI/input events (box select coords, move/attack/fortify/build orders, ping/draw strokes, camera bounds) and incoming network binary packets.
    - **Outbound Render Snapshot (Double-Buffered in `SharedArrayBuffer`):** Flat typed arrays (`Float32Array` / `Uint32Array`) containing interpolated unit transforms, turret angles, animation/stance flags, health/ammo ratios, active projectiles, explosions/VFX events, scrap piles, building states, and a packed FoW texture byte array.
  - TypeScript reads these typed array views directly each `requestAnimationFrame` with **zero JS object allocation per frame** and submits instanced low-poly 3D draw calls via WebGL2 (e.g., Three.js `InstancedMesh` or a custom WebGL2 instanced renderer), a single instanced tracer/projectile batch, and screen-space tactical icon billboards at strategic zoom.
  - If profiling shows JS/TS rendering overhead at 32-player unit counts, the entire renderer & HUD can be replaced with Rust/`wgpu` consuming the exact same render snapshot buffers.

### Server-Authoritative Networking & Delta State Snapshots
A server-authoritative model for an RTS with up to 32 players and ~2,000 units requires deliberate bandwidth engineering:

1. **Transport:**
   - **MVP:** Binary WebSockets (reliable, easy browser/proxy traversal, works everywhere).
   - **Scale Upgrade Path:** WebTransport or WebRTC DataChannels (unreliable/unordered datagrams for delta state snapshots to eliminate head-of-line blocking, plus a reliable stream for player commands, pings, and chat).
2. **Fog-of-War Visibility Culling (Security + Bandwidth):**
   - The server maintains each team's live visibility grid and **never sends hidden enemy units, scrap, or unrevealed stealth infantry** to opposing clients. This eliminates maphacks at the protocol level and drastically cuts per-client snapshot size.
3. **Quantized Delta Compression & Fire-and-Forget Ballistic Events:**
   - Server tracks the last acknowledged snapshot tick per client and sends only **created, destroyed, and mutated entities** with per-field dirty bitmasks.
   - Aggressive quantization: positions packed as 16-bit fixed-point world coordinates (or delta offsets), hull/turret angles as 8-bit (`0..255`), HP/progress as quantized ratios, flags bitpacked into a single `u16`.
   - Typical changed unit delta: ~8–14 bytes. Even with 400 actively moving visible units at 15 Hz, compressed bandwidth stays well under ~50–100 KB/s per player.
   - **Zero Per-Tick Projectile Tracking:** Bullets and heavy ordnance are **not** replicated as tracked delta entities. For small arms, the server sends compact one-shot `ShotFX` events (or batches muzzle/impact endpoints) within team vision; for rockets and shells, the server sends a one-shot `FireBallistic` spawn event `(origin, velocity, weapon_type)` plus an `ImpactEvent` on detonation, and clients step the visual projectile locally along the matching ballistic curve.
4. **Interest & Priority Tiers:**
   - Clients periodically report their camera frustum & zoom level.
   - Entities inside the player's viewport (or actively in combat) replicate at full snapshot rate (15–20 Hz).
   - Off-screen friendly/visible units replicate at a lower cadence (5–8 Hz), smoothed via client-side velocity extrapolation and interpolation.
5. **Client Interpolation & Input Responsiveness:**
   - Clients render remote state interpolated ~1–2 ticks behind the latest snapshot (~75–100 ms buffer) for silky-smooth motion.
   - Local commands show instant visual confirmation (order waypoints, queued build-order ghost preview, UI audio feedback) while awaiting server acknowledgment.
6. **Reconnection & Spectators:**
   - Disconnected players can reconnect mid-match and receive a single compressed baseline snapshot (filtered to their team's FoW + explored shroud) to resume immediately.
   - Spectators subscribe to an omniscient (or chosen team's) snapshot stream.

### AI Bots & Replay System
- **AI Bots:** Implemented in a Rust `rts-ai` crate (runs on server for multiplayer fill, or in a WASM worker for offline skirmish). Bots issue the exact same validated `PlayerCommand` structs as human players and only read their own team's Fog of War, ensuring fair behavior and reusable testing bots for 32-player load tests!
- **Replays:** Because `rts-sim` is server-authoritative with delta snapshots, replays record the server's omniscient keyframe + delta stream (or command stream + periodic state keyframes), compressed with Zstd. Clients load replay files directly in the browser and scrub cleanly across keyframes.

---

## 8. Proposed Repository Structure & Phased Roadmap

### Repository Layout
```text
/home/rlane/rts/
├── Cargo.toml                  # Rust workspace root
├── crates/
│   ├── rts-sim/                # Shared multi-core simulation (SoA ECS, combat, flow-fields, FoW, maps)
│   ├── rts-proto/              # Binary network protocol, delta encoder/decoder, quantization
│   ├── rts-ai/                 # Skirmish & backfill AI bots (uses rts-sim command interface)
│   ├── rts-server/             # Native authoritative server (tokio + rayon + lobbies + replays)
│   └── rts-wasm/               # wasm-bindgen + wasm-bindgen-rayon client runtime & SAB bridge
├── web/                        # TypeScript browser frontend (Vite + COOP/COEP dev headers)
│   ├── src/
│   │   ├── bridge/             # SharedArrayBuffer typed-array views & worker bootstrap
│   │   ├── renderer/           # Low-poly 3D WebGL2 isometric renderer, strategic zoom LOD, tactical icons
│   │   ├── input/              # Camera pan/zoom, box-select, formation drag, hotkeys
│   │   └── ui/                 # Lobby, HUD, production queue, team pings/drawing
│   └── assets/                 # Maps, low-poly 3D meshes (glTF), tactical icon atlases, SFX
└── docs/                       # Additional specs, balance sheets, map schemas
```

### Phased Development Milestones

| Phase | Goal | Key Deliverables |
| :--- | :--- | :--- |
| **Phase 0: Foundation & Camera** | Prove the WASM multi-core bridge and strategic zoom feel | Cargo workspace + Vite TS app with COOP/COEP headers; `SharedArrayBuffer` worker pool; isometric camera with continuous zoom to full map + tactical icon transition; 2,000 dummy moving units at 60 FPS. |
| **Phase 1: Core Vertical Slice (Offline Skirmish)** | Playable core combat & economy loop in-browser | All 4 units (Engineer, Infantry, Tank, Helicopter) & 3 buildings (Barracks, Factory, Helipad); flow-field pathfinding; physical projectiles & distance accuracy; fortify, tank crush, helicopter rocket reload; forests & destructible civilian buildings; Fog of War; scrap & fixed income. |
| **Phase 2: Authoritative Multiplayer** | Playable online matches over `rts-server` | `rts-proto` binary WebSockets; FoW-culled quantized delta snapshots; client interpolation; lobbies (up to 32 slots); team shared vision, cooperative engineer repair/build, pings/drawing, Engineer auto-respawn; mid-match reconnect. |
| **Phase 3: 32-Player Scale, AI & Replays** | Validate 32-player performance & full feature set | AI bots (skirmish + 32-bot headless stress test harness); procedural + handcrafted maps; spectator mode & Zstd replay recording/playback; Engineer auto-repair & area-collect QoL; formation drag-move & shift-queues. |
| **Phase 4: Polish & Renderer Evaluation** | Art, audio, balance & performance audit | Red Alert 2-inspired art pass (chunky units, destructible towns, explosions, craters, audio SFX); balance tuning pass; benchmark TS renderer under full 32-player late-game load to decide whether to keep TS or swap renderer to Rust/`wgpu`. |

---

## 9. Playtest Tuning Targets

All major architectural and gameplay design decisions are locked in above. The following numerical and feel parameters should be iterated on during Phase 1–3 playtesting:

1. **Accuracy & Dispersion Curves:** Tuning $\theta_{\text{base}}$, distance falloff exponent $p$, and tank move-fire penalty $\theta_{\text{move}}$ so Tanks reliably outrange fortified Infantry without feeling frustratingly random, while close-range Infantry ambushes remain decisive.
2. **Friendly Fire Splash Radii:** Balancing explosive blast radii (tank shells, helicopter rockets, bazookas) so full friendly fire rewards smart positioning and spread formations without making accidental self-wipes feel unfair.
3. **Helicopter Rocket Salvo & Reload Tempo:** Tuning rocket count per Helipad load, air-to-air tracking/damage vs. enemy Helicopters, and manual Helipad reload time so hit-and-run micro feels rewarding.
4. **Building Cost / HP Ratios & Multi-Engineer Scaling:** Calibrating building costs, HP pools, and diminishing-returns curves for multi-Engineer construction/repair so forward bases are high-stakes investments that teammates can meaningfully save.
5. **Civilian Building Capacity & Ejection HP:** Tuning capacity per building archetype (e.g., 4–6 vs. 10–12 Infantry) and exact post-collapse ejection HP so urban sieges feel tense and readable.
6. **Per-Player Unit Cap vs. Lobby Size:** Testing whether unit caps should scale dynamically with player count (e.g., 80 per player in 1v1–4v4 vs. 40–50 per player in 16v16) to keep performance locked at 60 FPS across all match sizes.
