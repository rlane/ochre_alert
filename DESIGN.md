# Project Design Document: Ochre Alert

> **Title:** Ochre Alert
> **Genre:** Real-Time Strategy (Large-Scale Isometric Team RTS)
> **Platform:** Desktop Web Browsers (WebAssembly + `SharedArrayBuffer` / Web Workers)
> **Core Stack:** Rust (Authoritative Server & Shared WASM Simulation) + TypeScript / Three.js WebGL2 Frontend (Clean boundary for optional future Rust/`wgpu` rewrite)

This document describes how the game is meant to work. Exact numbers (costs, HP, ranges, timings) are in
[docs/SIM_MECHANICS.md](docs/SIM_MECHANICS.md); the code in `crates/rts-sim/src/{types,combat}.rs` decides if they differ.

---

## 1. Vision & Design Pillars

### High Concept
An isometric, *Red Alert 2*-inspired real-time strategy game built for massive team battles (up to **32 players**), featuring seamless *Supreme Commander*-style full-map strategic zoom. A tight, readable roster of four units and three buildable structures creates deep combined-arms tactics where positioning, terrain, armor facing, and teamwork outweigh raw APM or tech-tree memorization.

### Core Pillars
1. **Readable, Iconic Aesthetics with Full-Map Scale**
   - Low-poly 3D isometric presentation inspired by *Red Alert 2*: bold team colors, chunky readable unit silhouettes, destructible civilian towns, widened vector roads & 3D bridges, persistent craters, and punchy explosions.
   - Continuous camera zoom from street-level skirmishes all the way out to the entire battlefield, smoothly cross-fading to clean NATO-style strategic icons while keeping 3D forests visible at every altitude.
2. **Tight Rock-Paper-Scissors Depth (No Bloat)**
   - Only **4 unit types** (Engineer, Infantry, Tank, Helicopter) and **3 buildable structures** (Barracks, Factory, Helipad).
   - No static defensive turrets—fortified infantry, stealth forests, garrisonable civilian buildings, directional tank armor, and combined-arms positioning *are* the defense.
3. **Every Player Always Matters**
   - Designed for mixed-skill lobbies up to 16v16 and multi-team battles (up to 8v8v8v8). Fixed passive credit income prevents economic zeroing-out.
   - Falling behind or losing your base never removes you from the match: an Engineer automatically respawns at a teammate's Barracks or falls back to any surviving friendly Factory or Helipad, and support roles (salvaging battlefield scrap, capturing Oil Derricks, field-repairing tanks, repairing frontline structures, assisting construction) remain high-impact all game.
4. **Modern Multi-Core Web Engineering**
   - Written in Rust for high-throughput multi-core simulation on both the authoritative server and browser WASM worker pool (`SharedArrayBuffer` + `wasm-bindgen-rayon`).
   - Server-authoritative architecture with Fog-of-War-culled delta snapshots ensures cheat resistance, seamless mid-match reconnection without AI takeover, spectator support, and smooth 32-player scaling.

---

## 2. Match Flow, Victory & Team Cooperation

### Match Modes & Lobbies
- **Offline Skirmish:** In-browser single-player skirmishes (`1v1`, `1v1v1v1` FFA, `2v2`, `4v4`, and a 2,000-unit performance benchmark) running locally in the WASM worker pool with per-slot AI profile, AI difficulty and map size selection. With **Allow cheats** on, the console takes commands that change credits, fog and game variables (see [Shared Rust Simulation](#shared-rust-simulation-rts-sim)).
- **Host & Join Multiplayer:** Concurrent multi-match `rts-server` (`--max-matches`, default `8`) with auto-connecting Host and Join lobby tabs:
  - Flexible team configurations from `1v1` up to `16v16` and multi-team layouts (e.g., `4v4v4v4`, `8v8v8v8`) across up to 32 player slots.
  - Persistent 2-word petname Commander Names, live open-lobby directory, Host match settings (map type, map size, seed, team count), slot swapping, per-slot AI profile assignment, `Unoccupied` slots, and dedicated `Spectate` slots.
  - **Seamless Rejoin Without AI Takeover:** Disconnected human players never have their units hijacked by AI—their forces hold position and auto-defend while the server retains an empty-match grace window (`--empty-match-grace-secs 300`, 5 minutes) and restores full control via `match_session` / `rejoin_match` tokens.
- **Spectator Mode, Replays & Bug Reports:**
  - Live spectator switching between omniscient view and per-team Fog of War views.
  - Spectators and replay viewers see the health, stealth and suppression of every visible unit as its owner does, and can select anything to inspect it, but not give orders.
  - Zstd-compressed replay recording/playback with keyframe scrubbing and forkable `.oastate` checkpoints.
  - **`F9` Bug Report Pause Dialog:** Freezes offline skirmish (or captures a live multiplayer snapshot), displays a live captured screenshot thumbnail alongside a problem description field, and saves a canonical `.oabug.json` bundle (state snapshot, replay/command log, live PNG screenshot, git commit, camera state, and client diagnostics). Bundles can be inspected via CLI (`rts-server bugreport inspect`) or loaded directly in-browser from the Lobby's **Load Bug Report** button.

### Starting State
- Each player spawns in their team's starting zone, some way from their teammates, with one Engineer and enough credits to order a Barracks at once and start producing without downtime.

### Victory & Elimination Rules
- **Win Condition:** A team wins when **all enemy production buildings** (Barracks, Factories, and Helipads) on the map are destroyed. Indestructible Oil Derricks never count toward victory.
- **No Early Player Elimination (Fallback Engineer Auto-Respawn):**
  - If a player has **0 Engineers** and **0 Barracks**, a replacement Engineer automatically spawns after a short delay at the safest/rear-most surviving teammate Barracks.
  - If the team has no Barracks remaining, respawn falls back to any surviving friendly **Factory or Helipad** after a longer delay.

### Team Cooperation Mechanics
Economies and production queues remain **per-player**, keeping personal progression clear while rewarding physical battlefield cooperation:
- **Shared Team Vision:** All teammates share a unified Fog of War visibility map and sticky last-seen building/garrison memory.
- **Cooperative Engineering:** Any player's Engineer can repair damaged teammate buildings (each extra Engineer adds half as much as the one before), assist teammate construction on-site, field-repair teammate Tanks, and co-capture Oil Derricks.
- **Tactical Communication:** Map pings (`Attack`, `Defend`, `Scrap`, `Repair`) and `Alt+Drag` freehand tactical drawing on the map overlay, color-coded per player with auto-fade timers.

---

## 3. Economy, Supply & Production

### Income Streams
1. **Fixed Passive Income:** Every player receives the same constant income with no harvesters to micromanage. AI players' income is scaled by the chosen difficulty (`Easy`, `Normal`, `Hard`, `Brutal`); humans always get the full rate.
2. **Capturable Oil Derricks:** Each captured neutral Oil Derrick gives income to **every player on the owning team**, with a smaller share per player in larger teams. Completing a capture also pays a one-time bounty, split across the Engineer owners who took part.
3. **Scrap Economy:**
   - Destroyed **Tanks** and **Helicopters** leave **Scrap** worth half their credit cost. **Infantry** and **Engineers** leave none.
   - **Engineer Reclamation:** Engineers channel briefly on-site to convert wreckage into credits for their owner.
   - **Persistence & Destruction:** Scrap persists indefinitely unless reclaimed by an Engineer, obliterated by heavy explosives, or crushed by Tanks.

### Weighted Supply Cap
Each player has a supply cap in which heavier units weigh more. The cap shrinks as teams grow, which keeps 32-player late games performant while encouraging combined-arms armies.

### Construction, Placement Rules & Production
- **Upfront Payment on Arrival:**
  - **Buildings:** An Engineer must physically reach the build site before the footprint is claimed and the full credit cost is deducted. Additional friendly or teammate Engineers can then assist on-site. Canceling an incomplete foundation refunds most of the remaining unbuilt value.
  - **Units:** Enqueuing a unit deducts its full credit cost immediately; canceling a queued unit refunds all of it. Units can be queued and rally points set while the building is still under construction; training starts when it is finished.
- **Building Placement & Keep-Out Rules:**
  - Must be placed on clear **`Open`** ground away from water/river shorelines—**no building on roads or bridges**.
  - Production buildings of the same team must keep a gap between them (prevents impassable base-walling and keeps Tank/unit egress lanes open).
  - Buildings must keep clear of forests, so they cannot sit flush inside stealth tree lines.

### Repair Economy & Vehicle Docking
- **Proportional Repair Cost:** Repairs cost a fraction of the structure's or vehicle's price. A player who cannot pay still repairs, at reduced speed and for free, so broke players are never soft-locked.
- **Engineer Tank Field Repair** stops at half HP—enough to keep battered armor fighting in the field while preserving Factory return logistics for full restoration.
- **Factory & Helipad Enter-and-Repair (`[R]` Return, `[U]` Eject):** A Factory docks one friendly Tank at a time and a Helipad one friendly Helicopter, repairing it fully. The Helipad also replenishes its rockets.

### Off-Map Support
Two paid abilities, each with its own cooldown, can target any explored ground:
- **Artillery (`K`):** After a visible warning, a barrage of heavy shells lands around the target. Shells scatter more widely when the target is not in live vision, and do nearly full damage to fortified Infantry. This is the answer to dug-in positions.
- **Smoke (`M`):** Smoke shells create clouds that block ground sight lines and protect anything inside from distant fire (and from airborne Helicopters entirely). Ground Tanks can still fire *out* of smoke at spotted targets outside using external spotters, while airborne Helicopters ignore smoke under themselves or along the way.

---

## 4. Units, Buildings & Combat Mechanics

### Combined-Arms Rock-Paper-Scissors

```mermaid
graph LR
    Inf["Infantry\n(Rifles / Bazookas / Fortify / Stealth)"]
    Tank["Tank\n(Long-Range Cannon / Directional Armor / Crush / Siege)"]
    Heli["Helicopter\n(Fast / Terrain-Free / Chin Gun + Smart Rockets)"]
    Eng["Engineer\n(Build / Repair / Field-Fix / Scrap / Capture)"]
    Bldg["Production & Civilian Buildings"]

    Inf -- "Bazookas (AA + AT)\n& Forest/Building Ambushes" --> Tank
    Inf -- "Bazookas shred air" --> Heli
    Tank -- "Long-range siege\n& crushes unfortified" --> Inf
    Tank -- "High siege damage" --> Bldg
    Heli -- "Mobility + Smart Rockets\n(manual Helipad reload)" --> Tank
    Heli -- "Rockets (air-to-air proximity fuze)" --> Heli
    Eng -. "Builds, Repairs, Captures & Reclaims 50% Scrap" .-> Bldg
```

### Combat, Ballistics & Suppression Model
- **Two-Tier Ballistic Simulation:**
  - **Swept-Ray Small Arms (Infantry Rifles & Helicopter Chin Guns):** Resolved within a single tick via physical swept line-segment raycast with angular spread, checking terrain, buildings, and any friendly or enemy unit in the line of fire.
  - **Multi-Tick Physical Ordnance (Tank Shells, Bazookas, Helicopter Rockets):** Simulated across ticks in 3D world space with velocity, gravity/arc (Tank shells), 1st-order ballistic lead for moving targets, swept-segment collision (`prev_pos -> next_pos`), and radial splash damage.
- **Distance-Based Accuracy:**
  $$\text{SpreadAngle}(d) = \theta_{\text{base}} + k \cdot \left(\frac{d}{R_{\max}}\right)^p + \theta_{\text{move}}$$
  Point-blank engagements are decisive while max-range fire widens naturally; moving adds $\theta_{\text{move}}$ and fortifying tightens Infantry dispersion. Tank shells also fall short or go too far, by a little more than they stray to the side.
- **Reaction Time:** A unit takes a random fraction of a second to fire at the first enemy it meets, infantry that stop or dig in together don't get their Bazookas ready together, and every cooldown varies a little. Groups therefore don't fire in step, while their average rate of fire stays the same.
- **Full Friendly Fire & LOF Discipline:** Stray swept rays and explosive splash damage allied units and buildings equally. Armed units automatically evaluate firing corridors and splash zones and hold fire (`LOF_BLOCKED` indicator) rather than shooting through teammates directly in front of them.
- **Suppression (All Units):** Nearby enemy shots and impacts build up suppression, more for heavier weapons, which fades after a short hold. Suppressed Infantry and Engineers move slower, all armed units shoot less accurately, and Tanks reload slower. A single hit that takes a large part of a unit's remaining health suppresses it fully.

### Unit Mechanics
- **Sight hierarchy:** Helicopter > Tank > Infantry > Engineer. Tank sight is deliberately much shorter than Tank cannon range, rewarding forward scouting by Infantry or Helicopters.
- **Engineer:**
  - Builds Barracks (`B`), Factory (`V`), and Helipad (`N`); repairs buildings, field-repairs Tanks, captures Oil Derricks, and reclaims scrap.
  - Can garrison Civilian Buildings, which it repairs slowly and for free from inside while nobody shoots at them.
  - Supports **Auto-Repair (`Q`)** and **Area-Scrap Collect (`G`)** automation toggles.
- **Infantry:**
  - **Rifle:** Engages ground Infantry and Engineers, never Helicopters in the air. Until the Bazooka is ready, also buildings, even on the move.
  - **Bazooka:** Exclusive anti-armor, anti-building, and **anti-air** weapon, with a proximity fuze against Helicopters. Ready within a second when **fortified or garrisoned**, or after standing still for a while on open ground.
  - **Fortify (`F` / Unfortify `U`):** Takes time to dig in and pack up, and **cannot shoot while doing either.** While fortified: immobile, takes far less damage, immune to Tank crushing, and instant Bazooka readiness.
  - **Cover:** Forests and Civilian Buildings reduce damage and grant stealth, broken by firing or by an enemy coming close. Crops are light cover: less protection, and enemies see through it from further away. Fortify and cover stack down to a floor.
  - **Hold-Fire / Ambush (`C`):** Suppresses automatic target acquisition (explicit `AttackEntity` orders still fire) to preserve stealth ambushes; **automatically clears immediately upon taking damage**.
  - **Passive Healing:** Slowly regenerates to part of its HP after a while out of combat.
- **Tank:**
  - **Long-Range Cannon:** Outranges every other weapon but needs forward spotters to use that range.
  - **Internal Ready Rack:** Fires at full rate while ready-rack shells remain, then reloads slower. Time without firing refills the rack.
  - **Directional Hull Armor & Fixed Combat Hull:** Front hits do reduced damage, side hits slightly more than normal, and rear hits the most. The turret turns slowly and tracks targets independently, with **no automatic hull combat-pivot**, keeping player-set formation facing authoritative during firefights.
  - **Overhead Infantry Immunity & Anti-Fortification Weakness:** Tank shells fly over Infantry and Engineers mid-flight without direct body collision (hitting them via ground splash at the impact point), and do very little damage to fortified Infantry—making fortified Infantry effective roadblocks while Tanks remain lethal vs. unfortified troops (crush), armor, and buildings.
  - **Crush Mechanic:** Driving over unfortified Infantry or Engineers crushes them instantly.
- **Helicopter:**
  - **Nose-Alignment Firing Cones:** Rockets need the nose close to the target; the chin gun (ground only, unlimited ammo) has a wider cone.
  - **Smart Auto-Rocket Discipline:** Automatically fires its limited rockets only at **Tanks, enemy Helicopters, and Buildings** (the chin gun handles Infantry and Engineers) unless given an explicit attack order.
  - **Strafing & Retreat Nose-Unlock:** Flies slower sideways and slowest in reverse. An explicit Move or Formation order strictly **`> 90°`** away from the combat target immediately unlocks the nose so the Helicopter turns and retreats at full speed.
  - **Manual Helipad Reload & Repair (`[R]`):** Must return to a friendly Helipad to reload rockets and repair.
  - **Transport (`[L]` Load, `[U]` Unload):** Carries a squad of Infantry and Engineers behind enemy lines and keeps its weapons in the air. It must land to load and unload, and on the ground it cannot shoot and any ground weapon can hit it. Passengers see and shoot nothing, and all die with the Helicopter. Enemies cannot tell whether it carries anyone.

### Buildings & Neutral Map Structures

| Building | Role |
| :--- | :--- |
| **Barracks** | Trains `[Z]` Infantry, `[X]` Engineer; primary Engineer auto-respawn anchor |
| **Factory** | Trains `[Z]` Tank; repairs one docked Tank at a time (`[U]` Eject) |
| **Helipad** | Trains `[Z]` Helicopter; reloads and repairs one docked Helicopter at a time (`[U]` Eject) |
| **Civilian House** *(Small)*, **Civilian Block** *(Large)*, **Apartment Block** and **Office Tower** | Neutral; garrisonable by Infantry and Engineers for cover and a slightly longer view and weapon range, more so in larger buildings; enemy occupancy is visible whenever the building is in live vision (no stealth garrisoning); some shots and explosions still reach the units inside; ejects survivors when close to collapse. All of them block shots but not sight; Helicopters are drawn rising over the tall ones, but fly at their normal height in the simulation |
| **Oil Derrick** | Neutral, indestructible; captured by Engineers, faster together. Progress holds briefly before it decays |

*Note: There are intentionally no static turrets, walls, or power plants.*

- **Sticky FoW Garrison Memory:** Civilian buildings retain their last-seen garrison occupancy in explored Fog of War (`Shroud`) without leaking live state changes outside active team vision.

---

## 5. Maps, Terrain & Fog of War

### Map Sizes & Seeded Layouts
A match's map comes from `(map, seed, size, team_count)` as a `MapLayout`, from which both simulation and renderer build their terrain and vector features (`MapFeatures`). There are four sizes; the lobby picks one from the player count, and larger maps have more Oil Derricks.

- **Maps:** `Alpine Village` (the default), `Urban Desert` and `Farmland`. The layout comes from the match seed or, with seed 0, from a hand-checked file, for 2, 3 and 4 teams in every size (see `docs/maps/SEEDED_MAPS.md`). On Farmland, dirt roads lead from the lanes to the farmsteads, large buildings and landmarks.
- **Biome Looks:** `web/src/renderer/biomes.ts` holds one palette per biome (light, ground textures, water, plants). `Alpine Village` is drawn in snow, with snow-laden pines, chalets and inns. Small trees, rocks, snowdrifts and snowmen stand along its brick streets and in its yards (`villageDecor.ts`). They are the client's alone: the simulation doesn't know them, buildings take their place, and tanks that the player sees flatten them until the map is loaded again. `Urban Desert` has rippled sand, adobe houses with teal domes, and palms. `Farmland` is temperate. The open ground of every map has meadows, ponds, fences, bales, carts and more, so that its texture doesn't repeat all over (`web/src/renderer/decor/`). Many have places of their own: signposts where dirt roads fork, lanterns along brick streets, wheel tracks from a road to a field, pumpkins beside farmhouses (`spots.ts`). They are the client's alone too, and drawn to scale: the hull of the Tank counts as 26 ft. Tanks flatten just what they drive over, and buildings take the place of what is under them. The look never affects gameplay.
- **Vector Roads, Junctions & 3D Bridges:** Wide vector road ribbons (`Highway`, `UrbanStreet`, `DirtTrack`), mitered multi-road junctions, painted crosswalks, smooth Catmull-Rom river SDFs with natural banks, and oriented 3D bridges with flat decks and smooth ramps.

### Terrain Types & Passability

| Terrain | Infantry / Engineer | Tank | Helicopter | Special Properties |
| :--- | :---: | :---: | :---: | :--- |
| **Open Ground** | Normal | Normal | Normal | Buildable (subject to the keep-out rules) |
| **Road / Bridge** | Faster | Fastest | Normal | **Non-buildable** |
| **Crops** | Normal | Normal | Normal | Light cover for Infantry; buildable; does not block sight or shots |
| **Flattened Crops** | Normal | Normal | Normal | What Tanks leave behind where they drive over Crops, for the rest of the match. Like Crops, but **no cover** |
| **Forest** | Slower | **Impassable** | Normal | Cover + stealth for Infantry |
| **Cliffs / Steep Slopes** | **Impassable** | **Impassable** | Normal | Walkable plateaus via sloped access ramps; block low-ground LOS; ground units on them see and shoot further |
| **Water** | **Impassable** | **Impassable** | Normal | Crossed via bridges |
| **Civilian Building** | Garrisonable | **Impassable** | Normal | Cover (no stealth; occupancy visible in live vision); destructible |

### Fog of War & Stealth
- **Two-Layer Visibility:** `Unexplored`, `Shroud` (terrain, elevation, forests, last-seen buildings & sticky garrison state), and `Visible` (live enemy units, scrap piles, live HP/construction/production updates).
- **Stealth Reveal & Spotting:** Infantry in forests remain hidden even inside enemy live vision until they fire or an enemy comes close. In crops, "close" is much further. Civilian buildings do **not** grant stealth: whenever a garrisoned building is in live vision, the opposing team knows it is occupied and units auto-attack it. Rifles, Bazookas, and Helicopter weapons require direct sight; Tank Cannons firing without direct sight (beyond self-vision, over cliffs, through or out of smoke, or at unrevealed-by-firing stealth exposed by a close ally) rely on finite-capacity Infantry (open or garrisoned) and Helicopter spotters with call-in delay, localization error, multi-spotter triangulation, and per-shooter bracketing. Tanks, Engineers, and buildings cannot spot. (Tanks' 50% full-range hit rate applies under direct sight.)
- **Tracks:** A team sees that crops were flattened only once the place is in its live vision, so tracks don't give away tanks in the Fog of War.
- **Noise:** Ground units hear enemy gunfire from further away than they can see, louder weapons the furthest. A short pulse shows the team the shooter's exact position and kind of weapon. Units can't aim at it, but it says where to scout, shell or run from.

---

## 6. Camera, Visuals, Audio & Controls

### Low-Poly 3D WebGL2 Renderer & Strategic Zoom
- **Renderer:** Custom Three.js WebGL2 instanced low-poly 3D isometric renderer with WebGL MSAA enabled on HiDPI displays, dynamic terrain/road/bridge meshes, grounded scorch craters and shock rings, infantry and engineers with walk cycles in the vertex shader, independent tank turrets, helicopter altitude shadows + rocket-pod ammo indicators, and team-color striping.
- **Smooth Continuous Strategic Zoom Cross-Fade:** Mouse wheel zooms smoothly toward the cursor from street-level skirmishes to full-map overview (`Tab` toggles tactical / full map). Across `frustumHalfH 52 → 80`, 3D units, buildings, bars, and rings smoothly cross-fade (`1.0 → 0.0`) into crisp NATO-style strategic icons (`0.0 → 1.0`) with zero binary popping—while **3D conifers, broadleaf forests, and rocks remain 100% visible** at full strategic zoom for uninterrupted terrain reading.
- **2-Pass GPU Stencil Union Range Rings:** Selected armed units project subtle firing-range circles rendered through a 2-pass GPU stencil mask so overlapping selections draw only the clean outer union boundary.
- **Terrain-Draped Waypoints & Keep-Out Ghosts:** `Shift+RMB` multi-hop queued orders render as terrain-draped vertex-colored paths with diamond waypoint nodes; Engineer placement ghosts highlight legal ground, road blocks, same-team keep-out perimeters, and forest clearance.

### Procedural Tactical Audio (`sfxEngine.ts`)
- Zero external audio assets: Web Audio API synthesizer generates rifle cracks, tank cannons, rocket whooshes, layered explosions, building collapse rumbles, Engineer welds, derrick capture chimes, pings, and UI confirmations.
- **Distance- & Zoom-Muffled Low-Pass Filtering:** Spatial gain plus a dynamic low-pass filter rolls high frequencies smoothly from punchy close-up tactical combat (`~3600 Hz`) down to muffled distant/strategic-altitude ambience (`~500 Hz`), guarded by a 12-voice polyphony cap, per-SFX cooldowns, and master compressor (the HUD speaker button toggles mute).

### Controls, Formations & Keybindings
- **Reversed-Axis RMB Formation Drag:** Anchored at drag start (`x0, z0`) with units facing directly along the drag direction (`x0, z0 → x1, z1`):
  - Short drags (`<= 4` tiles) deploy wide lines (up to `8` abreast at generous `2.70×` spacing).
  - Long drags (`>= 22` tiles) narrow continuously down to a single-file column (`1` abreast at `1.0×` spacing).
  - Ranked front-to-back (Tanks → Infantry → Engineers; Helicopters on an independent air layer), terrain-snapped clear of obstacles, and matched via exact non-crossing Hungarian (`O(N³)`) / 2-opt assignment.
- **Core Hotkeys:**
  - **Camera:** `WASD` / Arrows / MMB pan, Wheel zoom, `Tab` full-map toggle, `H` home base, `Space` jump to last alert/ping.
  - **Selection:** LMB / drag box, double-click same type, `Shift+Click` add/remove, `Ctrl+1..9` / `1..9` control groups, `E` cycle Engineer.
  - **Unit Orders:** `RMB` Move/Context, `RMB Drag` reversed-axis formation, `Shift+RMB` waypoint queue, `F` Fortify, `C` Infantry Hold-Fire, `U` Unfortify / Ungarrison / Eject / Unload, `L` Load (or `RMB` own Helicopter), `Ctrl+RMB` land and unload there, `R` Return Helicopter to Helipad / Tank to Factory, `X` Stop.
  - **Engineer & Production:** `B` Barracks, `V` Factory, `N` Helipad, `Q` Auto-Repair, `G` Area-Scrap, `K` Artillery, `M` Smoke; Production buildings: `Z` / `X` (`Barracks: Z=Infantry, X=Engineer`), `RMB` rally point.
  - **Team & System:** `Alt+Drag` freehand draw, `P` pause offline skirmish, `F9` Bug Report dialog, `Shift+F9` GPU/perf stats JSON, `?` Controls help modal, `/` console, `Esc` cancel.

---

## 7. Technical Architecture

### Architectural Overview
The system separates deterministic/authoritative Rust simulation (`rts-sim`) from the TypeScript WebGL2 frontend (`web/`) via a strict zero-copy `SharedArrayBuffer` interface (ABI v2), keeping all game logic, collision, and pathfinding in Rust. In multiplayer, TypeScript decodes the binary protocol and fills the same buffers; `wireGolden.test.ts` checks it against the Rust encoder.

```mermaid
flowchart TB
    subgraph Server["Authoritative Game Server (Rust / rts-server)"]
        NetSrv["Multi-Match WebSocket Server (tokio)\n--max-matches & 300s empty-match grace"]
        SimSrv["rts-sim (Rust + rayon)\nFixed 20Hz Multi-Core Sim"]
        AISrv["rts-ai (8 FoW-Honest Profiles, 120 APM)"]
        FoWCull["Per-Team FoW Culler & Quantized Delta Encoder"]
        ReplayRec["Zstd Replay Recorder & .oabug.json Tools"]

        NetSrv <--> SimSrv
        AISrv --> SimSrv
        SimSrv --> FoWCull
        FoWCull --> NetSrv
        SimSrv --> ReplayRec
    end

    subgraph Browser["Browser Client (COOP/COEP + SharedArrayBuffer)"]
        subgraph MainThread["Main Thread (TypeScript)"]
            Input["Input / Reversed Formation Drag / HUD / Lobby / F9 Bug Modal"]
            NetCli["Binary WebSocket Client & Rejoin Session"]
            Renderer["Three.js WebGL2 Low-Poly 3D Renderer\n(Smooth Cross-Fade, GPU Stencil Rings, Procedural SFX)"]
        end

        SAB[("SharedArrayBuffer (ABI v2)\nDouble-Buffered Render State, FoW Grid, Command Ring")]

        subgraph Workers["WASM Worker Pool (Rust + wasm-bindgen-rayon)"]
            SimCli["rts-wasm + rts-sim + rts-ai\n(Offline Skirmish, Snapshot Interp, Replay & Bug Loader)"]
            PathW["Parallel Flow-Field & FoW Workers"]
        end

        Input --> SAB
        NetCli <--> SAB
        SAB --> Renderer
        SAB <--> SimCli
        SimCli <--> PathW
    end

    NetSrv <== "Binary Commands + 0x0B/0x8A Lobby JSON\nFoW-Culled Quantized Delta Snapshots" ==> NetCli
```

### Shared Rust Simulation (`rts-sim`)
- **Structure-of-Arrays (SoA) Storage** with generational IDs and parallel `rayon` tick stages at **20 Hz** (`50 ms` tick budget):
  1. Command ingestion & validation
  2. Uniform 2D spatial hash rebuild (ground, air, buildings, scrap)
  3. Movement (`pathfind.rs` and `sim/steering`):
     - **Flow fields** at tile resolution, by goal, team and unit size (`Infantry` and `Tank`). They lead around allies who are dug in, unless crossing them is shorter by far. The search stops once it reaches the units that need it. When a field is refreshed depends only on state that checkpoints hold, so that a restored match goes on exactly like the original.
     - **Steering** picks the heading that avoids others best. Idle units step aside for allies who want to pass, ask those behind them to do the same, and go back to their post afterwards.
     - **Separation** pushes apart whoever still overlaps, by averaging the corrections of all contacts. `steering/contact.rs` has the rules for both on who gives way: nobody on foot can push a tank.
     - `cargo test -p rts-sim crowd_benchmark -- --nocapture` measures jams, jitter and shoving. `cargo run --profile arena -p rts-ai --example bot_match` measures them in matches between bots.
  4. Per-team FoW visibility bitgrids, stealth proximity/fire reveal, and sticky explored-shroud garrison memory
  5. Parallel read-only target acquisition & LOF safety checks → deterministic batched swept-ray / ballistic ordnance execution
  6. Multi-tick projectile stepping, directional armor, tank crush, suppression buildup/decay, 50% scrap spawn/obliteration, and building collapse ejection
  7. Economy (passive income + Oil Derricks), Engineer build/repair/salvage/capture, Factory/Helipad docking repair & reload, ready-rack refill, passive Infantry regen, fallback Engineer respawn, and victory checks.
- **Game Variables:** The numbers that balance the game are not constants, but read every tick from `World::vars` (`GameVars` in `vars.rs`). `game_vars.toml` holds the defaults and explains each one. In a skirmish with cheats on, the console's `list`, `get`, `set`, `import` and `export` work with them. A change applies to existing units too, lasts until the end of the match, and is part of checkpoints and bug reports. Bots plan with the defaults. The rest stays constant: movement and pathfinding internals, map generation, sizes and limits, and the bots' own tuning.

### Networking (`rts-proto` & `rts-server`)
- **Transport:** Binary WebSockets carrying quantized delta snapshots, one-shot `ShotFX` / `FireBallistic` / `ImpactEvent` / `CreditPopup` / `TacticalAlert` FX streams, and framed Host/Join lobby JSON (`0x0B ClientLobbyJson` / `0x8A ServerLobbyJson`).
- **Fog-of-War Security:** Server strictly culls hidden enemy units, unrevealed stealth Infantry, and unseen scrap per team before encoding deltas.
- **Multi-Match Hosting & Reconnect:** Supports multiple concurrent lobbies/matches on a single server (`--max-matches`), preserves active matches for `--empty-match-grace-secs 300` if all humans disconnect, and restores returning clients via `match_session` → `MatchStart` → `FullBaselineSnapshot` without AI takeover.

### FoW-Honest AI Roster (`rts-ai` & `rts-arena`)
All bots observe strictly their own team's Fog of War (`BotObservation`), issue identical validated `PlayerCommand` payloads, and obey a human-fair **`80 APM`** rolling rate limiter (`<= 6` commands/sec burst). Players can choose among five bots, offline and in the slots of a multiplayer lobby. The order comes from the newest self-play tournament ([Round 33](ai_arena/tournaments/round_33.md)), over both `1v1` and `2v2` games:

| Profile ID | Display Name | Elo | Playstyle |
| :--- | :--- | :---: | :--- |
| `carbon_med` | **Carbon Med** (default) | 1791 | Best of the five by Elo in 2v2 and third in 1v1; most games won and highest oil income in 2v2, with the latest Factory in both modes |
| `opus_med` | **Opus Med** | 1777 | Best of the five by Elo in 1v1 and second in 2v2; most Derricks in both modes and highest oil income in 1v1, with a late Factory and the most timeouts in 2v2 |
| `sonnet_high` | **Sonnet High** | 1640 | Second of the five by Elo in 1v1 but last in 2v2; second-most Derricks in both modes and second-earliest Factory in 1v1, with heavy unit losses |
| `helium_high` | **Helium High** | 1667 | Third of the five by Elo in 2v2 and fourth in 1v1; earliest Factory in 1v1 and second-earliest in 2v2, with the fewest Derricks and most units lost in both modes |
| `neon_high` | **Neon High** | 1601 | Fourth of the five by Elo in 2v2 and last in 1v1; fewest units lost in both modes and earliest Factory in 2v2, with few Derricks and the lowest oil income in 2v2 |

The descriptions are in `BotProfile` (`crates/rts-ai/src/lib.rs`), from which the client's copy is generated. A test fails when `ai_arena/tournaments` has a newer round than they are based on. One retired competitor, `hydrogen_high`, is no longer developed and only plays in `rts-arena`.

---

## 8. Repository Structure & Implementation Status

### Repository Layout
```text
ochre_alert/
├── Cargo.toml                  # Rust workspace root
├── crates/
│   ├── rts-sim/                # Shared multi-core simulation (SoA, combat, flow-fields, FoW, terrain, formations)
│   ├── rts-proto/              # Binary network protocol, delta encoder/decoder, Lobby JSON, BugReportBundle
│   ├── rts-ai/                 # FoW-honest AI bots (80 APM limiter)
│   ├── rts-arena/              # Headless multi-bot tournament runner & Elo evaluator
│   ├── rts-server/             # Native authoritative multi-match server (tokio + rayon + replays + bug CLI)
│   ├── rts-soak/               # 32-player live WebSocket stress & soak verification harness
│   ├── rts-skirmish/           # How a skirmish starts and is repeated, shared by rts-wasm and rts-server
│   ├── rts-testkit/            # Golden-file checks shared by the crates' tests
│   └── rts-wasm/               # wasm-bindgen + wasm-bindgen-rayon browser runtime & SAB ABI v2 bridge
├── web/                        # TypeScript + Vite + Three.js browser frontend (COOP/COEP headers)
│   └── src/
│       ├── audio/              # Procedural Web Audio SFX engine with distance/zoom low-pass muffling
│       ├── bridge/             # SharedArrayBuffer typed-array views, ABI v2 & WASM worker bootstrap
│       ├── input/              # Camera pan/zoom, box-select, reversed formation drag, Shift+RMB queues, hotkeys
│       ├── net/                # Binary WebSocket client, session storage & rejoin, replay player
│       ├── renderer/           # WebGL2 low-poly 3D renderer, smooth cross-fade, GPU stencil rings, terrain/roads
│       └── ui/                 # HUD, Host/Join/Skirmish/Replay Lobby modal, F9 Bug Report modal, petnames
├── scripts/                    # setup-ubuntu.sh, build-wasm.sh, arena tournament helpers
└── docs/                       # NET_PROTOCOL.md, WASM_BRIDGE_ABI.md, SIM_MECHANICS.md, AI_SELFPLAY_LOG.md, etc.
```

### Implementation Status

| Milestone | Status | Delivered Scope |
| :--- | :---: | :--- |
| **Phase 0: Foundation & Strategic Camera** | **Complete** | Rust workspace, Vite/TS app with COOP/COEP headers, multi-threaded WASM + `SharedArrayBuffer` ABI v2, continuous strategic zoom with smooth opacity cross-fade, 2,000-unit 60 FPS benchmark. |
| **Phase 1: Core Combat, Economy & Maps** | **Complete** | All 4 units & 3 production buildings, destructible civilian buildings, indestructible Oil Derricks, weighted supply, directional tank armor, tank ready rack, suppression, hold-fire, passive regen, field/docking repairs, keep-out rules, 4 map sizes (`192`–`384`), widened vector roads & 3D bridges, Fog of War & stealth. |
| **Phase 2: Authoritative Multi-Match Multiplayer** | **Complete** | Concurrent multi-match `rts-server`, binary WebSocket protocol (`0x0B`/`0x8A` Host & Join lobbies), FoW-culled quantized delta snapshots, slot swapping/spectators/petnames, 5-minute empty-match grace window & seamless rejoin without AI takeover, team pings & freehand drawing, fallback Engineer auto-respawn. |
| **Phase 3: 32-Player Scale, AI & Replays** | **Complete** | 8 FoW-honest tournament AI profiles (`rts-ai` + `rts-arena`), `rts-soak` 32-player live WebSocket verification, Zstd replays & `.oastate` checkpoints, `F9` Bug Report Pause Dialog (`.oabug.json` with live screenshot) & in-browser Bug Report loader, reversed-axis Hungarian formations, `Shift+RMB` terrain-draped waypoints. |
| **Phase 4: Visual, Audio & UX Polish** | **Complete** | Low-poly 3D WebGL2 renderer with HiDPI MSAA, persistent 3D forests at strategic zoom, 2-pass GPU stencil union range rings, grounded craters, procedural Web Audio SFX with distance/zoom low-pass muffling, comprehensive automated playtest suites. |

### Future Exploration
- **Transport Upgrade:** Optional WebTransport / WebRTC DataChannels for unreliable delta datagrams alongside reliable command streams.
- **Map Ecosystem:** Additional handcrafted maps, a choice of biome for any map, and an in-browser map editor.
- **Native / `wgpu` Renderer Option:** The zero-copy `SharedArrayBuffer` ABI v2 boundary remains intact if a pure Rust/`wgpu` renderer is ever desired.
