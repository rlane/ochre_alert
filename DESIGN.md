# Project Design Document: Ochre Alert

> **Title:** Ochre Alert
> **Genre:** Real-Time Strategy (Large-Scale Isometric Team RTS)
> **Platform:** Desktop Web Browsers (WebAssembly + `SharedArrayBuffer` / Web Workers)
> **Core Stack:** Rust (Authoritative Server & Shared WASM Simulation) + TypeScript / Three.js WebGL2 Frontend (Clean boundary for optional future Rust/`wgpu` rewrite)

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
   - Falling behind or losing your base never removes you from the match: an Engineer automatically respawns at a teammate's Barracks (`12 s`) or falls back to any surviving friendly Factory or Helipad (`18 s`), and support roles (salvaging battlefield scrap, capturing Oil Derricks, field-repairing tanks, repairing frontline structures, assisting construction) remain high-impact all game.
4. **Modern Multi-Core Web Engineering**
   - Written in Rust for high-throughput multi-core simulation on both the authoritative server and browser WASM worker pool (`SharedArrayBuffer` + `wasm-bindgen-rayon`).
   - Server-authoritative architecture with Fog-of-War-culled delta snapshots ensures cheat resistance, seamless mid-match reconnection without AI takeover, spectator support, and smooth 32-player scaling.

---

## 2. Match Flow, Victory & Team Cooperation

### Match Modes & Lobbies
- **Offline Skirmish:** In-browser single-player skirmishes (`1v1`, `1v1v1v1` FFA, `2v2`, `4v4`, and a 2,000-unit performance benchmark) running locally in the WASM worker pool with per-slot AI profile selection and map size selection.
- **Host & Join Multiplayer:** Concurrent multi-match `rts-server` (`--max-matches`, default `8`) with auto-connecting Host and Join lobby tabs:
  - Flexible team configurations from `1v1` up to `16v16` and multi-team layouts (e.g., `4v4v4v4`, `8v8v8v8`) across up to 32 player slots.
  - Persistent 2-word petname Commander Names, live open-lobby directory, Host match settings (map type, map size, seed, team count), slot swapping, per-slot AI profile assignment, `Unoccupied` slots, and dedicated `Spectate` slots.
  - **Seamless Rejoin Without AI Takeover:** Disconnected human players never have their units hijacked by AI—their forces hold position and auto-defend while the server retains an empty-match grace window (`--empty-match-grace-secs 300`, 5 minutes) and restores full control via `match_session` / `rejoin_match` tokens.
- **Spectator Mode, Replays & Bug Reports:**
  - Live spectator switching between omniscient view and per-team Fog of War views.
  - Zstd-compressed replay recording/playback with keyframe scrubbing and forkable `.oastate` checkpoints.
  - **`F9` Bug Report Pause Dialog:** Freezes offline skirmish (or captures a live multiplayer snapshot), displays a live captured screenshot thumbnail alongside a problem description field, and saves a canonical `.oabug.json` bundle (state snapshot, replay/command log, live PNG screenshot, git commit, camera state, and client diagnostics). Bundles can be inspected via CLI (`rts-server --inspect-bug-report`) or loaded directly in-browser from the Lobby's **Load Bug Report** button.

### Starting State
- Each player spawns in their team's starting zone with:
  - **1 Engineer**
  - **`1,500` Starting Credits** (enough to immediately order a Barracks and start producing early units without downtime).

### Victory & Elimination Rules
- **Win Condition:** A team wins when **all enemy production buildings** (Barracks, Factories, and Helipads) on the map are destroyed. Indestructible Oil Derricks never count toward victory.
- **No Early Player Elimination (Fallback Engineer Auto-Respawn):**
  - If a player has **0 Engineers** and **0 Barracks**, a replacement Engineer automatically spawns after **`12 s`** at the safest/rear-most surviving teammate Barracks.
  - If the team has no Barracks remaining, respawn falls back to any surviving friendly **Factory or Helipad** after **`18 s`**.

### Team Cooperation Mechanics
Economies and production queues remain **per-player**, keeping personal progression clear while rewarding physical battlefield cooperation:
- **Shared Team Vision:** All teammates share a unified Fog of War visibility map and sticky last-seen building/garrison memory.
- **Cooperative Engineering:** Any player's Engineer can repair damaged teammate buildings (`1.0 + 0.7 × (n - 1)` multi-Engineer scaling), assist teammate construction on-site, field-repair teammate Tanks, and co-capture Oil Derricks.
- **Tactical Communication:** Map pings (`Attack`, `Defend`, `Scrap`, `Repair`) and `Alt+Drag` freehand tactical drawing on the map overlay, color-coded per player with auto-fade timers.

---

## 3. Economy, Supply & Production

### Income Streams
1. **Fixed Passive Income (`+10 cr/s`):** Every player receives a constant base stream of **`+10 credits/sec`** with no harvesters to micromanage.
2. **Capturable Oil Derricks (Sub-Linear Team Scaling + Capture Bounty):**
   - Each captured neutral Oil Derrick grants passive income to **every player on the owning team**, scaled sub-linearly by team size:
     - **`+3 cr/s`** per player in `1v1` (`1` player/team)
     - **`+2 cr/s`** per player in `2v2–4v4` (`2–4` players/team)
     - **`+1 cr/s`** per player in `5v5+` (`>= 5` players/team)
   - Completing a capture also awards a one-time **`+$250` credit bounty** split across distinct contributing Engineer owners.
3. **Scrap Economy (50% Vehicle/Aircraft Wreckage Value):**
   - Destroyed **Tanks** (`200` scrap) and **Helicopters** (`325` scrap) leave behind persistent **Scrap** wreckage worth **50% of their credit cost** (**Infantry** and **Engineers** drop **0 scrap**).
   - **Engineer Reclamation:** Engineers channel for `1.5 s` on-site to convert wreckage into credits for their owner.
   - **Persistence & Destruction:** Scrap persists indefinitely unless reclaimed by an Engineer, obliterated by heavy explosives (tank shells, helicopter rockets), or crushed by Tanks.

### Weighted Supply Cap
Each player has a weighted supply cap scaled by team size to keep 32-player late games performant while encouraging combined-arms army composition:

| Unit | Supply Weight |
| :--- | :---: |
| **Engineer** | `1` |
| **Infantry** | `1` |
| **Tank** | `3` |
| **Helicopter** | `4` |

| Lobby Team Size | Per-Player Supply Cap |
| :--- | :---: |
| `<= 4` players/team (1v1–4v4) | **`120`** |
| `5–8` players/team (5v5–8v8) | **`100`** |
| `> 8` players/team (9v9–16v16) | **`90`** |

### Construction, Placement Rules & Production
- **Upfront Payment on Arrival:**
  - **Buildings:** An Engineer must physically reach the build site before the footprint is claimed and the full credit cost is deducted. Additional friendly or teammate Engineers can then assist on-site. Canceling an incomplete foundation refunds **`75%`** of remaining unbuilt value.
  - **Units:** Enqueuing a unit deducts its full credit cost immediately; canceling a queued unit refunds **`100%`**.
- **Building Placement & Keep-Out Rules:**
  - Must be placed on clear **`Open`** ground away from water/river shorelines—**no building on roads or bridges**.
  - **`6`-tile edge-to-edge keep-out** between alive production buildings belonging to the same team (prevents impassable base-walling and keeps Tank/unit egress lanes open).
  - **`4`-tile forest clearance** (Chebyshev distance from any footprint cell to any Forest tile), preventing buildings from sitting flush inside stealth tree lines.

### Repair Economy & Vehicle Docking
- **Proportional Repair Cost:** Full-HP repairs cost **`18%`** of the structure's or vehicle's credit cost. If the repairing player has **`< 50` credits** (or cannot cover the tick cost), repair continues at **`50%` speed for free** so broke players are never soft-locked.
- **Engineer Building Repair:** **`75 HP/s`** solo (scales cooperatively as `1.0 + 0.7 × (n - 1)` with multiple Engineers).
- **Engineer Tank Field Repair:** **`28 HP/s`** solo, **capped at `50%` max HP**—enough to keep battered armor fighting in the field while preserving Factory return logistics for full restoration.
- **Factory & Helipad Enter-and-Repair (`[R]` Return, `[U]` Eject):**
  - **Factory:** Docks one friendly Tank at a time inside the bay and repairs it to **`100%` HP at `70 HP/s`**.
  - **Helipad:** Docks one friendly Helicopter at a time, repairing it to **`100%` HP at `50 HP/s`** while replenishing its rocket salvo (`4.0 s` full reload).

---

## 4. Units, Buildings & Combat Mechanics

### Combined-Arms Rock-Paper-Scissors

```mermaid
graph LR
    Inf["Infantry\n(Rifles / 28t Bazookas / Fortify / Stealth)"]
    Tank["Tank\n(36t Cannon / Directional Armor / Crush / Siege)"]
    Heli["Helicopter\n(Fast / Terrain-Free / Chin Gun + Smart Rockets)"]
    Eng["Engineer\n(Build / Repair / Field-Fix / Scrap / Capture)"]
    Bldg["Production & Civilian Buildings"]

    Inf -- "Bazookas (AA + AT)\n& Forest/Building Ambushes" --> Tank
    Inf -- "Bazookas shred air (28t AA)" --> Heli
    Tank -- "36t long-range siege\n& crushes unfortified" --> Inf
    Tank -- "High siege damage" --> Bldg
    Heli -- "Mobility + Smart Rockets\n(manual Helipad reload)" --> Tank
    Heli -- "Rockets (air-to-air proximity fuze)" --> Heli
    Eng -. "Builds, Repairs, Captures & Reclaims 50% Scrap" .-> Bldg
```

### Combat, Ballistics & Suppression Model
- **Two-Tier Ballistic Simulation (20 Hz):**
  - **Swept-Ray Small Arms (Infantry Rifles & Helicopter Chin Guns):** Resolved within a single tick via physical swept line-segment raycast with angular spread, checking terrain, buildings, and any friendly or enemy unit in the line of fire.
  - **Multi-Tick Physical Ordnance (Tank Shells, Bazookas, Helicopter Rockets):** Simulated across ticks in 3D world space with velocity, gravity/arc (Tank shells), 1st-order ballistic lead for moving targets, swept-segment collision (`prev_pos -> next_pos`), and radial splash damage (`0.75×` non-direct splash multiplier).
- **Distance-Based Accuracy:**
  $$\text{SpreadAngle}(d) = \theta_{\text{base}} + k \cdot \left(\frac{d}{R_{\max}}\right)^p + \theta_{\text{move}}$$
  Point-blank engagements are decisive while max-range fire widens naturally; moving adds $\theta_{\text{move}}$ and fortifying tightens Infantry dispersion (`0.72×` rifle, `0.75×` bazooka).
- **Full Friendly Fire & LOF Discipline:** Stray swept rays and explosive splash damage allied units and buildings equally. Armed units automatically evaluate firing corridors and splash zones and hold fire (`LOF_BLOCKED` indicator) rather than shooting through teammates directly in front of them.
- **Suppression (All Units):**
  - Enemy shots and ordnance impacts within **`5.5` tiles** accumulate suppression (`+0.10` bullets, `+0.24` rockets, `+0.32` tank shells), holding **`0.5 s`** before decaying (`1.0 → 0.0` over `4.5 s`). Units at `>= 0.45` suppression display the `SUPPRESSED` state/badge.
  - At full suppression: **`-20%`** movement speed on Infantry & Engineers, **`+30%`** weapon dispersion on all armed units, and **`+25%`** Tank reload cooldown (`20%` slower fire rate).

### Unit Roster & Exact Shipped Stats

| Unit | Built At | Cost / Time | Supply | HP | Speed (Open) | Sight | Primary / Secondary Range | Scrap |
| :--- | :--- | :---: | :---: | :---: | :---: | :---: | :--- | :---: |
| **Engineer** | Barracks *(auto-respawn)* | `100` / `6 s` | `1` | `60` | `3.6` t/s | `21.6` | Unarmed (Build, Repair, Salvage `1.5 s`, Capture) | `0` |
| **Infantry** | Barracks | `80` / `4 s` | `1` | `80` | `4.0` t/s | `27.0` | Rifle `16.0` (ground inf/eng) / Bazooka `28.0` (AT/AA/bldg) | `0` |
| **Tank** | Factory | `400` / `12 s` | `3` | `550` | `5.4` t/s | `30.0` | Cannon `36.0` (`88.0` t/s shell, `4`-shell ready rack) | `200` |
| **Helicopter** | Helipad | `650` / `16 s` | `4` | `260` | `10.5` t/s | `39.0` | Chin Gun `17.0` (ground) / `8` Rockets `21.0` (armor/air/bldg) | `325` |

*Terrain speed modifiers: Roads & Bridges grant **`1.28×`** speed to Tanks and **`1.20×`** to Infantry/Engineers; Forests slow Infantry & Engineers to **`0.85×`** (impassable to Tanks).*
*Strict sight hierarchy: Helicopter (`39.0`) > Tank (`30.0`) > Infantry (`27.0`) > Engineer (`21.6`, 80% of Infantry). Tank sight (`30.0`) is deliberately shorter than Tank cannon range (`36.0`), rewarding Infantry or Helicopter forward scouting.*

#### Detailed Unit Mechanics
- **Engineer:**
  - Builds Barracks (`B`), Factory (`V`), and Helipad (`N`); repairs buildings (`75 HP/s`), field-repairs Tanks (`28 HP/s` up to `50%` HP), captures Oil Derricks (`40 s`), and reclaims `50%` scrap wreckage (`1.5 s`).
  - Supports **Auto-Repair (`Q`)** and **Area-Scrap Collect (`G`)** automation toggles.
- **Infantry:**
  - **Rifle (`16.0` range, `13.0` dmg, `0.45 s` CD):** Engages ground Infantry and Engineers only (never fires rifles at Helicopters).
  - **Bazooka (`28.0` range, `68.0` dmg, `2.2 s` CD, `1.35` splash):** Exclusive anti-armor, anti-building, and **anti-air** weapon (`34.0` t/s AA rocket with `1.80`-tile proximity fuze vs. `26.0` t/s ground). Fires immediately (`0 s`) when **fortified or garrisoned**, or after **`3.0 s` stationary** when unfortified on open ground.
  - **Fortify (`F` / Unfortify `U`):** `3.5 s` dig-in and `2.0 s` pack-up. **Cannot shoot while actively fortifying or unfortifying.** While fortified: immobile, `0.34×` incoming damage (~3× effective HP), immune to Tank crushing, and instant Bazooka readiness.
  - **Cover & Stacking Floor:** Forest or Civilian Building cover grants `0.60×` incoming damage plus stealth (`2.5 s` reveal on firing, `3.2`-tile proximity detection). Stacking Fortify + Forest/Garrison cover floors at **`0.28×`** incoming damage.
  - **Hold-Fire / Ambush (`C`):** Suppresses automatic target acquisition (explicit `AttackEntity` orders still fire) to preserve stealth ambushes; **automatically clears immediately upon taking damage**.
  - **Passive Healing:** Regenerates **`1.0 HP/s`** after **`10.0 s`** without taking damage, capped at **`65%` max HP**.
- **Tank:**
  - **Long-Range Cannon (`36.0` range, `98.0` dmg, `88.0` t/s shell, `2.00` splash):** Outranges Bazookas (`28.0`) and requires forward spotters to exploit full range beyond its `30.0` sight radius.
  - **4-Shell Internal Ready Rack:** Fires at **`2.4 s`** reload while ready-rack shells remain; once empty, reloads at **`80%` speed (`3.0 s`)**. Idle non-firing time replenishes `1` ready-rack shell every **`3.5 s`**.
  - **Directional Hull Armor & Fixed Combat Hull:** Incoming hits scale by angle against hull facing—**`0.65×` front (`±45°`)**, **`1.15×` side (`45°–135°`)**, and **`1.65×` rear (`>135°`)**. Independent turret tracks targets (`3.4 rad/s`) with **no automatic hull combat-pivot**, keeping player-set formation facing authoritative during firefights.
  - **Overhead Infantry Immunity & Anti-Fortification Weakness:** Tank shells fly overhead Infantry and Engineers mid-flight without direct body collision (hitting them via ground splash at the impact point), and deal heavily reduced damage (`0.28×` extra multiplier on top of `0.34×` fortify, **`~0.095×`** raw shell damage) against fortified Infantry—making fortified Infantry effective roadblocks while Tanks remain lethal vs. unfortified troops (crush), armor, and buildings.
  - **Crush Mechanic:** Driving over unfortified Infantry or Engineers crushes them instantly.
- **Helicopter:**
  - **Nose-Alignment Firing Cones:** Rockets require nose alignment within **`±9°`** (`5%` half-circle); the infinite ground-only chin gun (`17.0` range, `15.0` dmg, `0.35 s` CD) requires **`±22.5°`** (`25%` half-circle).
  - **Smart Auto-Rocket Discipline (`8` rockets, `21.0` range, `90.0` dmg, `1.05 s` CD, `2.05` splash, `1.80`-tile air proximity fuze):** Automatically fires rockets only at **Tanks, enemy Helicopters, and Buildings** (saving rockets while the chin gun handles Infantry/Engineers) unless given an explicit attack order.
  - **Strafing & Retreat Nose-Unlock:** Speed scales by angle between movement and nose heading: **`100%` forward**, **`55%` sideways strafe**, **`45%` reverse**. Issuing an explicit Move or Formation order strictly **`> 90°`** away from the combat target immediately unlocks nose-lock so the Helicopter turns forward and retreats at full `10.5` speed.
  - **Manual Helipad Reload & Repair (`[R]`):** Requires manual return to any friendly Helipad to reload all `8` rockets (`4.0 s`) and repair to `100%` HP (`50 HP/s`).

### Building Roster & Neutral Map Structures

| Building | Footprint | Cost / Build Time | HP | Sight | Key Traits & Hotkeys |
| :--- | :---: | :---: | :---: | :---: | :--- |
| **Barracks** | `4×4` | `1,200` / `25 s` | `4,000` | `18.0` | Trains `[Z]` Infantry, `[X]` Engineer; primary `12 s` Engineer auto-respawn anchor |
| **Factory** | `5×5` | `2,200` / `40 s` | `6,000` | `18.0` | Trains `[Z]` Tank; docks 1 Tank at a time for `70 HP/s` repair to `100%` HP (`[U]` Eject) |
| **Helipad** | `4×4` | `2,000` / `35 s` | `5,000` | `20.0` | Trains `[Z]` Helicopter; docks 1 Helicopter for `4.0 s` reload + `50 HP/s` repair (`[U]` Eject) |
| **Civilian House** *(Small)* | `3×3` | Neutral | `900` | `14.0` | Garrisonable (`6` Infantry); cover + stealth; ejects survivors at **`25%` HP** on collapse |
| **Civilian Block** *(Large)* | `5×4` | Neutral | `1,800` | `14.0` | Garrisonable (`12` Infantry); cover + stealth; ejects survivors at **`25%` HP** on collapse |
| **Oil Derrick** | `4×4` | Neutral | Indestructible | `10.0` | **`40 s`** cooperative Engineer capture (5 s hold before decay); **`+3/+2/+1 cr/s`** team income + **`+$250`** bounty |

*Note: There are intentionally no static turrets, walls, or power plants.*

- **Sticky FoW Garrison Memory:** Civilian buildings retain their last-seen garrison occupancy in explored Fog of War (`Shroud`) without leaking live state changes outside active team vision.

---

## 5. Maps, Terrain & Fog of War

### 4 Map Size Tiers & Symmetric Procedural Generation
Maps are generated deterministically from `(seed, width, height, team_count, biome)` with vector/SDF map features (`MapFeatures`) shared verbatim between simulation and renderer:

| Tier | Dimensions | Symmetric Oil Derricks | Auto-Default Lobby Size |
| :--- | :---: | :---: | :---: |
| **Small** | `192 × 192` | `2` | `<= 2` players (`1v1`) |
| **Medium** | `256 × 256` | `4` | `3–8` players (`2v2–4v4`) |
| **Large** | `320 × 320` | `6` | `9–16` players (`5v5–8v8`) |
| **Huge** | `384 × 384` | `8` | `17–32` players (`9v9–16v16` / `8v8v8v8`) |

- **Supported Map Styles:** `Temperate River Town` and `Moated Town Island` (plus biome metadata for `TemperateTown`, `DesertIndustrial`, `SnowyAlpine`, `UrbanRiver`).
- **Vector Roads, Junctions & 3D Bridges:** `1.5×` widened vector road ribbons (`Highway`, `UrbanStreet`, `DirtTrack`), mitered multi-road junctions, painted crosswalks, smooth Catmull-Rom river SDFs with natural banks and urban seawalls, and oriented 3D `StoneArch` / `ConcreteGirder` bridges with flat decks and smooth ramps aligned to exact screen angles (`0°`, `±45°`, `90°`).

### Terrain Types & Passability

| Terrain | Infantry / Engineer | Tank | Helicopter | Special Properties |
| :--- | :---: | :---: | :---: | :--- |
| **Open Ground** | `1.0×` | `1.0×` | `1.0×` | Buildable (subject to `6`-tile keep-out & `4`-tile forest clearance) |
| **Road / Bridge** | `1.20×` | `1.28×` | `1.0×` | Speed bonus; **non-buildable** |
| **Forest** | `0.85×` | **Impassable** | `1.0×` | `0.60×` cover + stealth for Infantry; `4`-tile building clearance |
| **Cliffs / Steep Slopes** | **Impassable** | **Impassable** | `1.0×` | Walkable plateaus via sloped access ramps; blocks low-ground LOS |
| **Water** | **Impassable** | **Impassable** | `1.0×` | Crossed via widened 3D bridges |
| **Civilian Building** | Garrisonable | **Impassable** | `1.0×` | `0.60×` cover + stealth (`6` / `12` cap); destructible (`25%` eject HP) |

### Fog of War & Stealth
- **Two-Layer Visibility:** `Unexplored`, `Shroud` (terrain, elevation, forests, last-seen buildings & sticky garrison state), and `Visible` (live enemy units, scrap piles, live HP/construction/production updates).
- **Stealth Reveal Rules:** Infantry in forests or civilian buildings remain hidden even inside enemy live vision until they fire (`2.5 s` reveal timer) or an enemy enters `3.2`-tile proximity.

---

## 6. Camera, Visuals, Audio & Controls

### Low-Poly 3D WebGL2 Renderer & Strategic Zoom
- **Renderer:** Custom Three.js WebGL2 instanced low-poly 3D isometric renderer with WebGL MSAA enabled on HiDPI displays, dynamic terrain/road/bridge meshes, grounded scorch craters and shock rings, independent tank turrets, helicopter altitude shadows + rocket-pod ammo indicators, and team-color striping.
- **Smooth Continuous Strategic Zoom Cross-Fade:** Mouse wheel zooms smoothly toward the cursor from street-level skirmishes to full-map overview (`Tab` toggles tactical / full map). Across `frustumHalfH 52 → 80`, 3D units, buildings, bars, and rings smoothly cross-fade (`1.0 → 0.0`) into crisp NATO-style strategic icons (`0.0 → 1.0`) with zero binary popping—while **3D conifers, broadleaf forests, and rocks remain 100% visible** at full strategic zoom for uninterrupted terrain reading.
- **2-Pass GPU Stencil Union Range Rings:** Selected armed units project subtle firing-range circles rendered through a 2-pass GPU stencil mask so overlapping selections draw only the clean outer union boundary.
- **Terrain-Draped Waypoints & Keep-Out Ghosts:** `Shift+RMB` multi-hop queued orders render as terrain-draped vertex-colored paths with diamond waypoint nodes; Engineer placement ghosts highlight legal ground, road blocks, `6`-tile same-team keep-out perimeters, and `4`-tile forest clearance.

### Procedural Tactical Audio (`sfxEngine.ts`)
- Zero external audio assets: Web Audio API synthesizer generates rifle cracks, tank cannons, rocket whooshes, layered explosions, building collapse rumbles, Engineer welds, derrick capture chimes, pings, and UI confirmations.
- **Distance- & Zoom-Muffled Low-Pass Filtering:** Spatial gain plus a dynamic low-pass filter rolls high frequencies smoothly from punchy close-up tactical combat (`~3600 Hz`) down to muffled distant/strategic-altitude ambience (`~500 Hz`), guarded by a 12-voice polyphony cap, per-SFX cooldowns, and master compressor (`M` toggles mute).

### Controls, Formations & Keybindings
- **Reversed-Axis RMB Formation Drag:** Anchored at drag start (`x0, z0`) with units facing directly along the drag direction (`x0, z0 → x1, z1`):
  - Short drags (`<= 4` tiles) deploy wide lines (up to `8` abreast at generous `2.70×` spacing).
  - Long drags (`>= 22` tiles) narrow continuously down to a single-file column (`1` abreast at `1.0×` spacing).
  - Ranked front-to-back (Tanks → Infantry → Engineers; Helicopters on an independent air layer), terrain-snapped clear of obstacles, and matched via exact non-crossing Hungarian (`O(N³)`) / 2-opt assignment.
- **Core Hotkeys:**
  - **Camera:** `WASD` / Arrows / MMB pan, Wheel zoom, `Tab` full-map toggle, `H` home base, `Space` jump to last alert/ping.
  - **Selection:** LMB / drag box, double-click same type, `Shift+Click` add/remove, `Ctrl+1..9` / `1..9` control groups, `E` cycle Engineer.
  - **Unit Orders:** `RMB` Move/Context, `RMB Drag` reversed-axis formation, `Shift+RMB` waypoint queue, `F` Fortify, `C` Infantry Hold-Fire, `U` Unfortify / Ungarrison / Eject, `R` Return Helicopter to Helipad / Tank to Factory, `X` Stop.
  - **Engineer & Production:** `B` Barracks, `V` Factory, `N` Helipad, `Q` Auto-Repair, `G` Area-Scrap; Production buildings: `Z` / `X` (`Barracks: Z=Infantry, X=Engineer`), `RMB` rally point.
  - **Team & System:** `Alt+Drag` freehand draw, `P` pause offline skirmish, `M` mute, `F9` Bug Report dialog, `Shift+F9` GPU/perf stats JSON, `?` Controls help modal, `Esc` cancel.

---

## 7. Technical Architecture

### Architectural Overview
The system separates deterministic/authoritative Rust simulation (`rts-sim`) from the TypeScript WebGL2 frontend (`web/`) via a strict zero-copy `SharedArrayBuffer` interface (ABI v2), keeping all game logic, collision, pathfinding, and protocol decoding in Rust.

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
  3. Flow-field pathfinding (`Infantry` and `Tank` nav layers, LRU-cached with obstacle-version invalidation) & parallel local separation
  4. Per-team FoW visibility bitgrids, stealth proximity/fire reveal, and sticky explored-shroud garrison memory
  5. Parallel read-only target acquisition & LOF safety checks → deterministic batched swept-ray / ballistic ordnance execution
  6. Multi-tick projectile stepping, directional armor, tank crush, suppression buildup/decay, 50% scrap spawn/obliteration, and building collapse ejection
  7. Economy (`+10 cr/s` + sub-linear Oil Derricks), Engineer build/repair/salvage/capture, Factory/Helipad docking repair & reload, ready-rack refill, passive Infantry regen, fallback Engineer respawn, and victory checks.

### Networking (`rts-proto` & `rts-server`)
- **Transport:** Binary WebSockets carrying quantized delta snapshots, one-shot `ShotFX` / `FireBallistic` / `ImpactEvent` / `CreditPopup` / `TacticalAlert` FX streams, and framed Host/Join lobby JSON (`0x0B ClientLobbyJson` / `0x8A ServerLobbyJson`).
- **Fog-of-War Security:** Server strictly culls hidden enemy units, unrevealed stealth Infantry, and unseen scrap per team before encoding deltas.
- **Multi-Match Hosting & Reconnect:** Supports multiple concurrent lobbies/matches on a single server (`--max-matches`), preserves active matches for `--empty-match-grace-secs 300` if all humans disconnect, and restores returning clients via `match_session` → `MatchStart` → `FullBaselineSnapshot` without AI takeover.

### FoW-Honest AI Roster (`rts-ai` & `rts-arena`)
All bots observe strictly their own team's Fog of War (`BotObservation`), issue identical validated `PlayerCommand` payloads, and obey a human-fair **`120 APM`** rolling rate limiter (`<= 6` commands/sec burst). Eight selectable profiles from the Official Round 5 self-play tournament are built into both offline skirmish and multiplayer AI fill:

| Profile ID | Display Name | Round 5 Standing / Elo | Playstyle |
| :--- | :--- | :---: | :--- |
| `opus_med` | **Opus Med** | R5 #1 · `1905` | Relentless rush & micro |
| `sonnet_high` | **Sonnet High** | R5 #2 · `1876` | Macro & scrap king |
| `carbon_med` | **Carbon Med** | R5 #3 · `1848` | Fast Factory & efficiency |
| `helium_high` | **Helium High** | R5 #4 · `1827` | High-scrap armor pressure |
| `neon_high` | **Neon High** | R5 #5 · `1671` | Fast armor timing |
| `hydrogen_high` | **Hydrogen High** | R5 #6 · `1457` | High-tempo skirmisher |
| `standard` | **Standard (Champ v3)** | R5 #7 · `1340` | Balanced combined-arms default (1v1 & 32p teams) |
| `baseline_v0` | **Baseline v0** | R5 #8 · `1000` | Beginner anchor opponent |

---

## 8. Repository Structure & Implementation Status

### Repository Layout
```text
/home/rlane/rts/
├── Cargo.toml                  # Rust workspace root (7 crates)
├── crates/
│   ├── rts-sim/                # Shared multi-core simulation (SoA, combat, flow-fields, FoW, terrain, formations)
│   ├── rts-proto/              # Binary network protocol, delta encoder/decoder, Lobby JSON, BugReportBundle
│   ├── rts-ai/                 # 8 FoW-honest AI profiles (120 APM limiter, Round 5 tournament roster)
│   ├── rts-arena/              # Headless multi-bot tournament runner & Elo evaluator
│   ├── rts-server/             # Native authoritative multi-match server (tokio + rayon + replays + bug CLI)
│   ├── rts-soak/               # 32-player live WebSocket stress & soak verification harness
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
| **Phase 3: 32-Player Scale, AI & Replays** | **Complete** | 8 FoW-honest Round 5 tournament AI profiles (`rts-ai` + `rts-arena`), `rts-soak` 32-player live WebSocket verification, Zstd replays & `.oastate` checkpoints, `F9` Bug Report Pause Dialog (`.oabug.json` with live screenshot) & in-browser Bug Report loader, reversed-axis Hungarian formations, `Shift+RMB` terrain-draped waypoints. |
| **Phase 4: Visual, Audio & UX Polish** | **Complete** | Low-poly 3D WebGL2 renderer with HiDPI MSAA, persistent 3D forests at strategic zoom, 2-pass GPU stencil union range rings, grounded craters, procedural Web Audio SFX with distance/zoom low-pass muffling, comprehensive automated playtest suites. |

### Future Exploration
- **Transport Upgrade:** Optional WebTransport / WebRTC DataChannels for unreliable delta datagrams alongside reliable command streams.
- **Map Ecosystem:** Additional handcrafted maps, full Desert/Snow biome visual passes, and an in-browser map editor.
- **Native / `wgpu` Renderer Option:** The zero-copy `SharedArrayBuffer` ABI v2 boundary remains intact if a pure Rust/`wgpu` renderer is ever desired.
