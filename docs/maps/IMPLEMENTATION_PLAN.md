# Themed maps: implementation plan

> **Since this plan:** the layouts here are now the *standard* ones (seed 0). Other seeds generate their own, and layouts are sent over the network. See [SEEDED_MAPS.md](SEEDED_MAPS.md). The `Classic` maps that this plan keeps (Temperate River Town and Moated Town Island) and their generator have been removed, and Alpine Village is the default map.

Adds three maps to Ochre Alert: **Alpine Village**, **Urban Desert** and **Farmland**. The order is engine work first, then the three maps in the existing temperate look, then the snow biome, then the desert biome.

This document is meant to be enough for someone new to the project to do the work. Line numbers are from commit `cc8014b`; search for the function name if they have moved. `sim.rs`, `combat.rs` and `map_features.rs` have since become folders of the same names.

## Progress

| Phase | Status |
| :--- | :--- |
| 0 Lock down current maps | Done |
| 1 Map identity | Done |
| 2 Load authored maps | Done. `cargo test -p rts-sim map_layout`, then `node tools/check-map-parity.mjs` for WASM |
| 3 Crops | Done. Screenshots: `node tools/playtest/map-shots.mjs target/shots farmland/2` |
| 4 Larger civilian buildings | Done. `cargo test -p rts-sim big_civ`, and `map-shots.mjs target/shots urban_desert/2 --units` |
| 5 Brick streets | Done. `map-shots.mjs target/shots alpine_village/2 --views=mid,close`. Also draws the round village square, its fountain and cobbled bridge decks |
| 6 Alpine Village | Done. `node tools/playtest/map-menu-verify.mjs` starts it from the menu. The column test found and fixed a movement bug: a lone tree clipping a Tank's flank stopped it for good |
| 7 Urban Desert | Done. 16v16 bots: median step 2.4 ms and p99 17 ms, the same as a classic map (`cargo run --release -p rts-ai --example bot_match -- urban_desert 2 32 6`). Loads in about 0.4 s, also the same |
| 8 Farmland | Done, with barns in place of office buildings. Crop balance still needs people to play it |
| 9 Snow biome | Done. Palettes are in `web/src/renderer/biomes.ts`, civilian models in `civilianModels.ts`. `node tools/playtest/biome-verify.mjs target/shots` takes the battle and fog pictures and checks for texture leaks. Temperate maps are pixel-identical to before |
| 10 Desert biome | Done. `biome-verify.mjs target/shots urban_desert/2` checks it. The map has no forest tiles, so palms (at the corners of squares) and scrub are decoration only and never block or hide units |
| 11 All team counts and sizes | Done. 36 layouts: each map for 2, 3 and 4 teams in 192, 256, 320 and 384. See [Phase 11](#phase-11-all-team-counts-and-sizes) |

- [Pictures](#target-pictures)
- [Decisions already made](#decisions-already-made)
- [How maps work today](#how-maps-work-today)
- Engine work: [Phase 0](#phase-0-lock-down-current-behaviour), [1](#phase-1-give-maps-an-identity), [2](#phase-2-load-authored-maps), [3](#phase-3-crops), [4](#phase-4-larger-civilian-buildings), [5](#phase-5-brick-streets)
- Maps: [Phase 6 Alpine Village](#phase-6-alpine-village), [7 Urban Desert](#phase-7-urban-desert), [8 Farmland](#phase-8-farmland)
- Biomes: [Phase 9 snow](#phase-9-snow-biome), [10 desert](#phase-10-desert-biome)
- [Checks for every phase](#checks-for-every-phase), [risks](#risks), [open questions](#open-questions)

## Target pictures

These are concept renders, not game screenshots. Match the **layout** closely. Treat the colours and models as direction: the game's own art style wins. The same pictures, with routes and labels, are in the [map layouts report](https://claude.ai/artifact/94d7Fkgr78dZN1FZEQiZTw) (private to the repo owner).

| Map | Angled view | Plan |
| :--- | :--- | :--- |
| Alpine Village, 2 teams | [![angled](images/alpine-village-2t-angled.webp)](images/alpine-village-2t-angled.webp) | [![plan](images/alpine-village-2t-plan.webp)](images/alpine-village-2t-plan.webp) |
| Alpine Village, 3 teams | [![angled](images/alpine-village-3t-angled.webp)](images/alpine-village-3t-angled.webp) | [![plan](images/alpine-village-3t-plan.webp)](images/alpine-village-3t-plan.webp) |
| Alpine Village, 4 teams | [![angled](images/alpine-village-4t-angled.webp)](images/alpine-village-4t-angled.webp) | [![plan](images/alpine-village-4t-plan.webp)](images/alpine-village-4t-plan.webp) |
| Urban Desert | [![angled](images/urban-desert-angled.webp)](images/urban-desert-angled.webp) | [![plan](images/urban-desert-plan.webp)](images/urban-desert-plan.webp) |
| Farmland | [![angled](images/farmland-angled.webp)](images/farmland-angled.webp) | [![plan](images/farmland-plan.webp)](images/farmland-plan.webp) |

The angled view matches the in-game camera direction, so an in-game screenshot at full zoom-out can be compared side by side.

### The original brief

> **Alpine Village:** Snowy biome. A small village sits in an ellipse between two rivers (2 teams) or a circle between three or four rivers (3 or 4 teams). Bridges cross into the village, and also across each segment of river. Roads are dirt or gravel outside the village, and brick inside the village. Extensive forests cover most of the map as organic blobs, with space for tanks to pass between them. Oil derricks are located in small clearings in the forests, with dirt paths to them.
>
> **Urban Desert:** Desert biome. A large city covers the entire map with many buildings of various sizes, tending towards larger buildings in the middle. No rivers on this map. Oil derricks are scattered around the city. The roads are in a grid, with larger roads and smaller ones. There are open squares distributed throughout. A couple of hills with cliffs serve as strongholds.
>
> **Farmland:** Temperate biome. Most of this map is grass or fields where tanks can move freely. There are pockets of forest and lakes. Small buildings are scattered throughout, as are a few oil derricks. Many of the fields should hold crops like grain or corn, providing lesser cover and visibility reduction to infantry while still letting tanks move at full speed.

## Decisions already made

| Decision | Reason |
| :--- | :--- |
| **Ship the maps as data, not as a port of the generator.** Finished layouts are in [`crates/rts-sim/maps/`](../../crates/rts-sim/maps/). | The design scripts place things with seeded random numbers and trigonometry. A last-digit difference between native Rust and WASM could move a house, and the client would then disagree with the server. |
| **Forest and crops are stored as tile runs.** | Exact on every platform, and exactly symmetric. |
| **Medium size only (256 × 256) at first.** Phase 11 added the rest. | Scaling is not simple: gaps and bridges must keep their width while distances grow. |
| **The seed does not change these layouts.** | They are hand-tuned for equal travel times. |
| **All three maps use the temperate look until Phases 9 and 10.** | Keeps map bugs and art bugs apart. |
| **Layout and biome are separate settings in code.** | A layout should be able to use any biome later. |
| **Crops reuse the existing stealth flag.** | All 16 unit flag bits on the wire are taken. See [Phase 3](#phase-3-crops). |

Numbers marked *(proposed)* are starting points for playtesting, not settled balance.

## How maps work today

1. `World::new_match` (`crates/rts-sim/src/sim.rs:233`) calls `generate_procedural_map_with_features` (`terrain.rs:704`), which returns a `TerrainGrid`, a `MapMetadata` and a `MapFeatures`.
2. `build_temperate_map_features` (`map_features.rs:654`) picks the layout **from the team count alone**: 2 teams gets the river town, anything else gets the moated island.
3. The server runs that natively. The browser runs the same function in WASM to rebuild the terrain from seed, size and team count. **Terrain is never sent over the network**, so anything that changes a map must reach the client some other way.
4. The renderer builds the ground from the cells and heights, and the roads, bridges and plazas from `map_features_json()`.

Things that will surprise you:

- **The lobby's Map Type does almost nothing.** `map_type_to_biome` (`server.rs:1059`) turns it into a `MapBiome`, which only sets a label. The client always rebuilds with `TemperateTown` (`rts-wasm/src/lib.rs:241`).
- **The renderer ignores the biome** (fixed in Phase 9)**.** `BiomePalette` exists (`proceduralTextures.ts:8`), but `sceneRenderer.ts` never passes one, and most ground colours are written into the shader or texture code.
- **Illegal buildings are moved, not rejected.** `find_clear_civilian_site` shifts them by up to 14 tiles, or 22 for derricks.
- **Ground is not symmetric.** The rolling hills formula in `terrain.rs` has no rotational symmetry, and neither does the forest outline.
- **`can_place_building` tests more tiles than the footprint.** Even-sized buildings get an extra row and column. It also uses the x size for the z range. The baked data already passes this rule, so do not change it as part of this work.

## Phase 0: Lock down current behaviour

**Goal:** prove that later refactoring leaves the existing maps unchanged.

1. In `crates/rts-sim/src/lib.rs`, add a test that generates both existing maps for sizes 192, 256, 320 and 384, team counts 2, 3 and 4, and seeds 42 and 1337.
2. Hash `cells`, the bits of `heights` and `river_sdf`, the building list and `MapFeatures::to_json()`. Use a small fixed hash such as FNV-1a, because `DefaultHasher` is not guaranteed stable between Rust versions.
3. Store the hashes as constants in the test.

**Done when** the test passes on unmodified code. After that, a changed hash is a bug unless the commit says why. Adding a field to `MapFeatures` changes its JSON, so use `skip_serializing_if` for new fields that are empty on old maps.

## Phase 1: Give maps an identity

**Goal:** the chosen map reaches the server's world, the client's world, replays and bug reports. No new maps yet.

### Simulation

Add to `types.rs`:

```rust
pub enum MapId {
    Classic,        // today's rule: layout chosen from team count
    AlpineVillage,
    UrbanDesert,
    Farmland,
}
```

Give it `id()` and `from_id()` for stable strings (`classic`, `alpine_village`, `urban_desert`, `farmland`), `supports_teams(u8)`, `supports_size(u32)` and `biome()`.

- Add `#[serde(default)] pub map: MapId` to `MatchConfig`, with `Classic` as the default.
- `World::new_match` picks the generator from `config.map`.
- Update the two places that build `MatchConfig` by hand: `sim_adapter.rs:76` and `rts-wasm/src/lib.rs:237`.
- If a map does not support the team count or size, fall back to `Classic`. A bad request must never panic the server.

### Server and protocol

- `SUPPORTED_MAP_TYPES` (`lobby_json.rs:13`) keeps the two old names and gains `Alpine Village`, `Urban Desert` and `Farmland` as each map lands. Do not list a map before it works.
- Replace `map_type_to_biome` with `map_type_to_map_id`. Both old names map to `Classic`.
- Pass `MapId` through `finalize_match_start` and `create_match_world_with_biome`. The legacy lobby path (`server.rs:2849`) passes `Classic`.
- In both `create_match` and `update_lobby_settings`, correct the size and team count when the map changes, then broadcast the result. The server decides; the UI only reflects it.
- Add a trailing `map_id` short string to binary `0x82 MatchStart`, after `team_count`. Follow the way `team_count` itself was added: a missing value means `classic`.
- Store the ID in `ReplayHeader`. The header is followed directly by more data, so it cannot take an optional trailing field. Write a new magic (`OAR2`) and keep reading `OAR1` as `classic`.
- Add `#[serde(default)] map_id` to `BugReportInitialSetup`, and use it in `replay_bug_report_json` (`rts-wasm/src/lib.rs:652`).
- `rts-soak/src/client.rs:371` rebuilds terrain itself, so it must use the ID too.

### Browser

- Add a map ID to `init_multiplayer_map` and `new_skirmish_with_bots_sized`, or add `_v2` variants beside them. Update both callers: `wasmWorker.ts` and the direct path in `simBridge.ts`.
- Decode the new field in `decodeMatchStart` (`netClient.ts:1429`) and pass it through `onMatchStart` to `prepareMultiplayerTerrain`.
- `isMidMatchReconnect` in `main.ts` compares seed and size. **Add the map ID**, or two matches with the same seed could keep the wrong terrain.
- Add a map picker for offline skirmish. The host lobby already has one.
- Disable team counts and sizes the chosen map does not support. Mirror the names in `SUPPORTED_MAP_TYPES` (`netProtocol.ts:76`).

**Done when**
- Phase 0 hashes are unchanged.
- An integration test starts a match for each map ID and checks that the ID arrives in `MatchStart`.
- A round-trip test covers `MatchStart` with and without the field.
- An old `OAR1` replay still loads.
- `NET_PROTOCOL.md` and `WASM_BRIDGE_ABI.md` are updated.

> **Deployment:** the web client and server are released separately. An old client joining a new map would draw the wrong terrain. Release the client first, or raise `PROTOCOL_VERSION` when the first new map is listed.

## Phase 2: Load authored maps

**Goal:** turn a baked JSON file into a playable world.

### Data format

The layouts are in `crates/rts-sim/maps/*.json`. Embed them with `include_str!`. They total about 1.1 MB, or 340 KB compressed. All positions are world `(x, z)` in tiles.

| Key | Contents |
| :--- | :--- |
| `teams`, `size` | Team count and map side length |
| `rivers` | Lists of `[x, z, half_width]`. Already smoothed, so do not smooth again. Lakes are short rivers. |
| `bridges` | `{a, b, width, ramp_len}`, where `a` and `b` are the deck ends |
| `roads` | `{kind, width, points}`. Paved roads share a point wherever they cross, so `compute_road_junctions` finds the crossings. |
| `cliffs` | `{c, rx, rz, angle_rad, top_height, ramp_angle_rad}`, the same meaning as `CliffRidge` |
| `buildings` | `[kind, x, z]` |
| `forest_runs` | `[z, x_start, length]` |
| `crop_runs` | The same runs, under `grain` and `corn` (Farmland only) |
| `fields` | Field centre, half sizes and row angle, for drawing crop rows (Farmland only) |
| `squares` | Centres of open squares, with an angle where streets are not along the map's edges (Urban Desert only) |
| `village` | Radius of the village square (Alpine only) |

### Code

1. Split `generate_procedural_map_with_features` into **describe the map** and **build the terrain from a description**. The shared build steps are height, river, forest, roads, bridges, derrick pads and metadata.
2. Add `crates/rts-sim/src/authored_map.rs` with the serde structs and a function that returns a `MapFeatures` plus the building list and tile runs.
3. Keep `spawn_regions` in `terrain.rs`. The baked maps were built around those exact positions for 2, 3 and 4 teams.
4. For authored maps only:
   - **Forest and crops** come from the runs. Leave `MapFeatures.forests` empty.
   - **Ground height** must be symmetric. Average the hill formula over the map's rotations. For Urban Desert, use a flat `1.0` before adding cliffs.
   - **Buildings** go exactly where the file says. Return an error if a spot is illegal. Never call `find_clear_civilian_site`.
5. Add an optional `forest_species` to `MapFeatures`, so an authored map can ask for `Pine` or `Broadleaf`. Without it, `speciesAt` in `foliageProps.ts` returns `Mixed`.
6. Set `MapMetadata.name` from the map, not the fixed "Ochre River Valley".

**Done when** one parameterised test passes for every authored map:

- [ ] The file loads and every building is placed exactly where listed.
- [ ] A half-turn leaves every cell unchanged. Skip this for 3 teams.
- [ ] Heights match under the same half-turn, within `1e-3`. Skip this for 3 teams.
- [ ] A Tank-sized unit can reach every base from every other base, using `is_footprint_passable`.
- [ ] Each base has at least 100 legal Factory positions within 40 tiles, including the 4-tile forest rule.
- [ ] A 32-player world starts and runs 600 ticks without a panic.
- [ ] The snapshot from `init_multiplayer_map` equals the server's world.

That last check compares native code with native code. Also run the **real WASM build** once per map in the playtest harness: hash the browser's `terrainTypes` and compare it with the native value. No existing test does this.

## Phase 3: Crops

**Goal:** a terrain type that gives infantry some cover and concealment and does not slow tanks.

### Rules

| | Open | **Crops** | Forest |
| :--- | :---: | :---: | :---: |
| Tanks | full speed | **full speed** | blocked |
| Infantry and Engineer speed | 1.0× | **1.0×** | 0.85× |
| Damage to Infantry | 1.0× | **0.80×** *(proposed)* | 0.60× |
| Hidden Infantry spotted within | n/a | **12 tiles** *(proposed)* | 3.2 tiles |
| Buildable | yes | **yes** | no |
| Blocks sight or shots | no | **no** | no |

Infantry have an 18-tile weapon range, so at 12 tiles they get the first shot but cannot sit unseen next to a tank. As in a forest, firing reveals them for 2.5 seconds.

### Why reuse the stealth flag

Unit flags are sent as `u16`, and every bit is used (`pack_unit_wire_flags`, `delta.rs:333`). Setting `UNIT_FLAG_STEALTH` in crops means fog of war, targeting, network filtering, AI vision and the translucent unit effect all work without changes. Only the damage and detection distance differ.

### Changes

1. **`types.rs`:** add `TerrainCell::Crops = 6` in `from_u8`, `is_passable` and `speed_multiplier`. Add `CROP_DAMAGE_MULT = 0.80` and `CROP_DETECT_RADIUS = 12.0`.
2. **`types.rs`:** add `UNIT_FLAG_LIGHT_COVER = 0x0002_0000`. It is simulation-only, and `pack_unit_wire_flags` drops it automatically.
3. **`sim.rs`, three places** that set stealth from the terrain: spawning (`:1402`), unit stepping (`:7885`) and demo stepping (`:8102`). Move the logic to one helper. Forest sets `STEALTH`; crops set `STEALTH` and `LIGHT_COVER`; anything else clears both.
4. **`combat.rs`, two places:** `apply_unit_damage` (`:2326`) and `apply_ordnance_unit_damage`. If `LIGHT_COVER` is set and `GARRISONED` is not, use `0.80` in place of `0.60`.
5. **Garrisoning** sets stealth directly (`sim.rs:4761`). Clear `LIGHT_COVER` there, so a house beside a field still gives full cover. Also clear it where leaving a building clears `STEALTH` (`sim.rs:1713` and `:4644`).
6. **`step_stealth_and_fow`** (`sim.rs:5488`): use the larger radius when `LIGHT_COVER` is set and the unit is not garrisoned. Both spatial queries need it.
7. **`pathfind.rs:582`:** cost `10`, the same as open ground.
8. **`terrain.rs`:** let `can_place_building` accept `Crops`. The authored-map loader should still keep crops away from its own buildings.
9. **`rts-ai/src/planner.rs:184`:** accept `Crops` as buildable. Leave the frozen tournament bots in `competitors/` alone. They will avoid crops, which is harmless.
10. **`abi.ts`:** add `TerrainKind.Crops = 6`. Then allow it in `evaluateBuildingPlacementLocal` (`simBridge.ts:2080`).

### Drawing crops

- Draw them in `foliageProps.ts` as two instanced layers, grain and corn, reusing `createLayer` so fog dimming works.
- One instance should cover a clump of about 2 × 2 tiles, turned to the field's `row_angle_rad`. Farmland has 14,060 crop tiles, so this keeps it near 3,500 instances.
- Grain stands about 0.6 tiles high and corn about 1.1. Infantry must stay readable, and selection rings must show.
- Colours from the pictures: grain `#dcb347`, corn `#6d9a35`.
- Tint the ground under crops towards soil. The splat texture's four channels are all in use, so add a second small texture or bake the tint into vertex colours.
- Hide clumps under buildings and construction sites. Do not change the cell itself, because clients are not told about terrain edits.

**Done when** unit tests cover:
- [ ] Tank speed is the same in crops and in the open.
- [ ] Infantry take 0.80× damage in crops, 0.60× in forest and 0.60× when garrisoned.
- [ ] Hidden at 13 tiles, visible at 11, and visible after firing.
- [ ] Stacked with Fortify, the result respects `MIN_COVER_FORTIFY_DAMAGE_MULT`.
- [ ] The network filter hides a crop-hidden enemy from the other team.
- [ ] The Factory placement ghost and the server agree on crop tiles.

Update the terrain table in `DESIGN.md`, plus `SIM_MECHANICS.md` and the in-game help.

## Phase 4: Larger civilian buildings

**Goal:** the two extra building sizes Urban Desert needs.

| | Existing Small | Existing Large | **Block** | **Tower** |
| :--- | :---: | :---: | :---: | :---: |
| Kind value | 3 | 4 | **6** | **7** |
| Footprint | 3 × 3 | 5 × 4 | **6 × 6** | **8 × 8** |
| Health | 900 | 1,800 | **2,800** *(proposed)* | **4,500** *(proposed)* |
| Garrison | 6 | 12 | **16** *(proposed)* | **20** *(proposed)* |

Call them `CivilianBlock` and `CivilianTower`, which are the names the baked file uses.

### Simulation

1. Add both to every `match` on `BuildingKind` in `types.rs`, including `is_civilian`.
2. **`delta.rs:385` and `:550` list the civilian kinds by hand.** Replace both with `is_civilian()`. If you miss this, enemy garrisons in towers will not be masked or remembered correctly under fog of war.
3. **Several building searches assume a small building.** The spatial grid stores each building at its centre, and searches add a fixed margin of 2.5 to 3.8 tiles. A tower reaches 4 tiles from its centre, so units could clip into it and shots could miss it. Add `MAX_BUILDING_HALF_EXTENT = 4.0` and use it in place of the literals at:
   - `sim.rs` 754, 6196, 6221, 6257
   - `combat.rs` 1120, 1192, 1478, 1956, 2199, 2293
   - `formation.rs` 340

   One constant is enough because both `for_each_building` and `for_each_building_aabb` search a box of grid cells, not a circle. Read each place first: the exact distance test after the search must measure to the footprint edge, not the centre.
4. Check the garrison entry distance near `sim.rs:4744` with a tower. Infantry must be able to enter from every side.

### Browser

Search for `CivilianLarge` in `web/src`. It appears in `abi.ts`, `simBridge.ts`, `netClient.ts`, `netProtocol.ts`, `inputController.ts`, `hud.ts` and `sceneRenderer.ts`. Add one `isCivilian(kind)` helper and one table of name, footprint, garrison cap and flag height, then use those everywhere.

- Add two meshes in `geometries.ts`, with instance limits of 128 each.
- **Limit tower height to about 8 units.** The camera looks down at about 39°, so a tower of height `h` hides roughly `1.2 × h` tiles behind it. The concept pictures show towers of 14 to 23, which would hide units.
- **Helicopters fly at 4.2 units**, so they would pass through towers. Raise the *drawn* helicopter smoothly when it is over a tall building. Do not change the simulation height.

**Done when**
- [ ] A Tank driven around a tower never overlaps it, on all four sides and corners.
- [ ] A shell aimed through a tower's corner hits the tower.
- [ ] Infantry can garrison, fire from, be ejected from and collapse both kinds.
- [ ] Existing fog of war garrison tests also pass for both kinds.

Buildings block shots but not sight. That is today's rule for every building, and this plan keeps it.

## Phase 5: Brick streets

**Goal:** a road surface for the alpine village.

1. Add `RoadKind::BrickStreet` in `map_features.rs` and `mapFeatures.ts`. The cell stays `TerrainCell::Road`, so gameplay is unchanged.
2. `compute_road_junctions` includes every kind except `DirtTrack`, so junctions work already.
3. In `roadBridgeMesh.ts`, send brick streets and all-brick junctions to a new builder with a brick texture. Use a stone edge in place of the asphalt kerb, and no lane markings. Check each `=== 'DirtTrack'` and `=== 'Highway'` test in that file.
4. Add a tileable brick texture in `proceduralTextures.ts`. The pictures use a two-tone checker of `#b45d43` and `#94472f`.
5. Where brick meets a dirt road at a bridge, end the brick at the village side of the deck.

**Done when** a test map with a brick ring, a brick crossing and a brick-to-bridge join shows no gaps, overlaps or flickering at three zoom levels.

## Phase 6: Alpine Village

**Data:** [`alpine_village_2t_256.json`](../../crates/rts-sim/maps/alpine_village_2t_256.json), [`alpine_village_3t_256.json`](../../crates/rts-sim/maps/alpine_village_3t_256.json), [`alpine_village_4t_256.json`](../../crates/rts-sim/maps/alpine_village_4t_256.json). Pick the file by team count; other counts fall back to `Classic`.

**Needs:** Phases 1, 2 and 5.

**What must survive into the game**
- The village is an oval island for 2 teams (72 × 120 tiles) and a round one for 3 or 4.
- Water surrounds it, and one river per team runs from it to the map edge.
- **2 teams:** four bridges into the village, plus one over each river. **3 teams:** three plus three. **4 teams:** four plus four.
- Forest blobs have tank lanes between them. Do not fill the lanes when drawing trees.
- Each derrick sits in a clearing at the end of a narrow dirt path.

**Steps**
1. List the map, with 2, 3 and 4 teams allowed.
2. Set `forest_species` to `Pine`.
3. ~~Village square with a small fountain.~~ Done in Phase 5 as `round_squares` and `fountains`; the concept shows a round brick square, so it is not an `UrbanPlaza`.
4. Give houses pitched roofs if cheap. Otherwise the existing civilian models are fine until Phase 9.
5. Check bridges at unusual angles. The village bridges on the 2-team map and most bridges on the 3-team map are not at 0°, 45° or 90°, and the bridge code has only been used at those angles.
6. Measure tree cost. There are 27,764 forest tiles on the 2-team map, or about 3,000 trees.

**Expected results** (base centre to base centre, one unit at full speed)

| | Tank | Infantry | Helicopter | Derricks | Forest |
| :--- | :---: | :---: | :---: | :---: | :---: |
| 2 teams | 39.3 s | 55.5 s | 22.4 s | 6 | 42% |
| 3 teams | 25.6 s to both neighbours | 36.8 s | 15.2 s | 3 | 44% |
| 4 teams, next | 23.0 s | 33.1 s | 15.6 s | 8 | 38% |
| 4 teams, across | 33.3 s | 47.8 s | 22.1 s | | |

> The 3-team map cannot be tile-symmetric, because three-way symmetry does not fit a square grid. Test it by comparing travel times between each pair of bases instead. They should agree within 3%.

## Phase 7: Urban Desert

**Data:** [`urban_desert_2t_256.json`](../../crates/rts-sim/maps/urban_desert_2t_256.json), for 2 teams.

**Needs:** Phases 1, 2 and 4.

**What must survive into the game**
- The city reaches every edge. Buildings grow from houses at the rim, through blocks, to 18 towers around the centre.
- Avenues are 9.2 tiles wide and side streets 5.2, on a regular grid.
- Ten open squares, eight derricks and no water.
- Two round hills with cliffs, directly above and below the centre on screen (world `(96, 96)` and `(160, 160)`). Each has one ramp, facing **away** from the centre.

**Steps**
1. List the map for 2 teams.
2. Make a plaza from each entry in `squares`, with half sizes of about 11 tiles, with `angle_rad = 0` (streets run along the world axes). Six of the ten hold a derrick, so put fountains only in the other four.
3. Draw crosswalks at avenue crossings only, or there will be too many.
4. Check junction drawing. This map has far more crossings than any current map, and several road functions compare every road with every other. Measure the terrain build time.
5. Confirm the city still works after heavy damage. Collapsed buildings free their tiles, so the flow field cache is rebuilt often (`obstacle_version`). Run a 16v16 bot match and watch the step time.

**Expected results:** tank 39.8 s, infantry 55.4 s, helicopter 22.4 s. Tanks reach each hilltop in 23 s from either base. The file holds 230 civilian buildings (138 small, 48 large, 26 blocks, 18 towers) and 8 derricks.

## Phase 8: Farmland

**Data:** [`farmland_2t_256.json`](../../crates/rts-sim/maps/farmland_2t_256.json), for 2 teams.

**Needs:** Phases 1, 2 and 3.

**What must survive into the game**
- It feels open. A tank can leave the road almost anywhere.
- Six lakes, small woods, and farmsteads made of one large and a few small buildings.
- Grain and corn fields are clearly different, and cover about 21% of the map.

**Steps**
1. List the map for 2 teams.
2. Set `forest_species` to `Broadleaf`.
3. Check that lakes draw correctly as short closed shapes with sandy banks.
4. Optionally add a barn model for large buildings on this map. Red walls `#b8402f` and a dark roof `#5d5a58` match the picture.
5. Playtest crop balance here, since no other map has crops. Ask whether infantry ambushes happen at all, and whether tanks still win open fights.

**Expected results:** tank 35.9 s, infantry 51.7 s, helicopter 22.4 s, 6 derricks, 48 civilian buildings.

## Phase 9: Snow biome

**Goal:** the renderer supports biomes, and Alpine Village uses snow. This phase includes the shared work that Phase 10 reuses.

### Shared biome support

1. Pass a palette from `features.biome` into `createProceduralTextureSuite`, `buildTerrainVisuals` and `buildRoadBridgeVisuals`. `buildTerrainVisuals` already accepts one.
2. `sceneRenderer` creates its textures once, but `rebuildTerrain()` runs on every new match. **Recreate the textures when the biome changes, and dispose of the old ones.** Three terms must agree: the palette, the textures and the terrain.
3. Move the hard-coded ground colours into the palette. In `terrainMesh.ts` these include `warmTint`, `lushTint`, the forest floor multiplier and the wet sand band. `proceduralTextures.ts` has more.
4. Add light and sky colours to the palette, which `sceneRenderer` currently fixes.
5. Prove that the temperate palette looks the same as before, using screenshots of one fixed camera before and after.
6. Set `MapId::biome()` for Alpine Village to `SnowyAlpine`.

### Snow look

| Element | Colour or treatment |
| :--- | :--- |
| Ground | `#eef3f9` to `#cbdbea`, with faint blue drifts |
| Water | `#2d7596` shallow, `#143f5c` deep, with a thin icy bank |
| Gravel roads | `#8d7f6d` |
| Rock | `#69717e`, with snow `#f8fbff` on flat tops |
| Trees | Dark green pines with snow on the upper faces |
| Houses | Walls `#d9c3a0` and `#8f5a3a`, snowy roofs `#f7fbff`, warm windows `#ffcf7a` |

**Watch for**
- **Glare.** Pure white ground hides health bars, selection rings and pale effects. Keep the ground's brightness below that of the UI.
- **Fog of war.** Shroud and unexplored areas must still be easy to tell apart on white.
- **Tracks, craters and smoke** were tuned for grass. Smoke in particular may vanish against snow.
- **Team colours.** Check all four, blue most of all.

**Done when** the game matches the alpine pictures in mood, the points above are checked with screenshots, and switching between a temperate and a snow match ten times leaks no textures (`getRendererPerfStats()`).

## Phase 10: Desert biome

**Goal:** Urban Desert uses the desert look. Set its biome to `DesertIndustrial`.

| Element | Colour or treatment |
| :--- | :--- |
| Ground | `#ddb36c` to `#cfa05a`, with wind ripples in place of grass detail |
| Avenues and streets | `#4f4c4c` and `#7b736b`, avenue lines `#f1dfae` |
| Squares | Pale stone `#e9d3a2`, fountain water `#3aa6b2` |
| Cliffs | `#a87442`, tops `#efc77c` |
| House walls | `#ead9b5`; some have a teal dome `#4fa3a5` |
| Large and block walls | `#d6b078` and `#c9b9a0` |
| Tower walls | `#b9c4c9`, glass bands `#3f6b82` |
| Plants | Palms and dry scrub in place of broadleaf trees and green shrubs |

**Watch for**
- Gold team colour and the credit pop-ups against sand.
- Neutral derrick trim is a sandstone colour (`0xdfd6c5` in `sceneRenderer.ts`), so it may disappear.
- Dust, explosions and tracers against a bright, warm ground.
- Tower shadows. Long ones look good but can make streets hard to read.

**Done when** the game matches the desert pictures in mood and the points above are checked with screenshots.

## Phase 11: All team counts and sizes

Every map has a layout for 2, 3 and 4 teams in all four lobby sizes, 36 files in all, named `<map>_<teams>t_<size>.json`. The five layouts from Phases 6 to 8 did not change. `map_layout.rs` (then `authored_map.rs`) embeds the files; other team counts and sizes fall back to `Classic`.

Distances grow with the map, but roads, bridges, rivers, forest lanes and city blocks keep their width. What changes between versions:

- **Alpine Village:** the village grows more slowly than the map. Large and Huge have a second, outer bridge over each river arm.
- **Urban Desert, 2 and 4 teams:** more or fewer 32-tile blocks. Huge for 2 teams has four hills. With 4 teams, a hill stands between each pair of neighbours, with its ramp facing the centre.
- **Urban Desert, 3 teams:** a ring city of hexagonal avenues around a central square. A square grid cannot look the same from three sides. On Small and Medium the hills hold an Oil Derrick, as there are few open blocks.
- **Farmland:** placed by rule instead of by hand, except the first map (2 teams, Medium).

Oil Derricks per team:

| | Small | Medium | Large | Huge |
| :--- | :---: | :---: | :---: | :---: |
| Alpine Village and Farmland, 2 / 3 / 4 teams | 2 / 1 / 1 | 3 / 1 (Farmland 2) / 2 | 4 / 2 / 3 | 5 / 3 / 3 |
| Urban Desert, 2 / 3 / 4 teams | 3 / 1 / 2 | 4 / 3 / 3 | 5 / 3 / 4 | 6 / 4 / 4 |

Keep civilian buildings under about 600 per map. The game holds 1,024 buildings, and a full lobby needs its share. A test checks this.

## Checks for every phase

```bash
cargo test --workspace -- --test-threads=1
cargo clippy --workspace --all-targets -- -D warnings
./scripts/build-wasm.sh --both
(cd web && npm install && npm run build)
node tools/playtest/run-playtest.mjs --baseline-only
cargo run --release -p rts-soak -- --quick             # phases 1 to 4
```

For each new map, also:

1. Take screenshots at close, middle and full zoom, and compare the full view with the [target pictures](#target-pictures).
2. Play one match against a bot, and run one 16v16 bot match.
3. Join the same match from a second browser, then disconnect and rejoin. The terrain must match on both.
4. Save and load a replay, a checkpoint and a bug report.
5. Compare `bench-renderer.mjs` with the numbers in `docs/RENDERER_BENCHMARK.md`.
6. Run `rts-arena` with both sides swapped. **Add new maps as a separate suite.** The existing suites feed past Elo results, so changing them would break comparisons.

Commit each phase separately. Phases 3, 4 and 5 are independent of one another once Phase 2 is done, and so are 6, 7 and 8.

## Risks

| Risk | What to do |
| :--- | :--- |
| Client and server terrain differ | Baked data, plus the real-WASM hash check in Phase 2 |
| Tanks jam in forest lanes | Path test in Phase 6 with 20 tanks. Widen lanes in `layouts2.js` and re-export if needed |
| Bots play badly on new maps | Expected at first. Check that they expand, find derricks and attack. Follow the rule in `WORKER_PLAYBOOK.md` against hard-coding map positions |
| Towers hide units | Height limit in Phase 4. If it is still a problem, fade towers near selected units |
| Too many garrisons stall city fights | Lower garrison caps or health before changing the layout |
| Crops are too strong or pointless | Tune only the two crop constants |
| Frame rate drops from trees, crops or city roads | Measure each map as it lands, not at the end |

## What has and has not been checked

The layouts were tested in JavaScript copies of the engine's rules: legal building spots, tank access to every base, tile symmetry (except the 3-team map), travel times and room for Factories. The baked files were re-read and checked after export.

The `map_layout` tests repeat this in the Rust engine for all 36 layouts, and also drive a column of 20 Tanks between bases and start a 32-player match. Travel times in this document ignore turning, traffic and combat. Nobody has played these maps, so balance is unknown.

To change a layout, edit `reference/layouts2.js` or `layouts3.js`, run the checks described in the [reference README](reference/README.md), export again, and copy the new file to `crates/rts-sim/maps/`.

## Open questions

None of these blocks Phases 0 to 5.

1. ~~Should the maps support other sizes?~~ Yes, in Phase 11.
2. ~~Should Urban Desert and Farmland support 3 or 4 teams?~~ Yes, in Phase 11.
3. ~~What should "Moated Town Island" do with 2 teams?~~ The map is gone.
4. **Should tall buildings block sight?** It would suit the city but changes the rules on every map.
