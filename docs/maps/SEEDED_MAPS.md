# Seeded map layouts

A seed gives a whole map: base positions, rivers, bridges, roads, hills, derricks, buildings, fields, and forests. This applies to every map (Alpine Village, Urban Desert, and Farmland), with two to four teams, in all four sizes.

![Four seeds each of three maps](images/seeded-layouts.webp)

*Four seeds of each map. White circles are bases, small red squares are derricks, and brown rings are hills with a white ramp. From left to right: Alpine Village with 2, 4, 2, and 3 teams, the other two maps with 2, 4, 3, and 4.*

## The rules

1. **The layout is the contract.** The match server, or the browser for a skirmish, turns the seed into a `MapLayout` once. Everyone else receives the finished layout and builds the terrain from it.
2. **One team's share is made and then copied**, so with two and four teams the ground is exactly the same for all. Only the models of civilian buildings differ, and with them the footprints by a tile or two.
3. **Every map is checked by the game's own rules.** A map that fails is thrown away and another attempt is made, in a fixed order. If every attempt fails, the seed gets the standard layout, and the menu says so.
4. **The seed never changes the number of derricks.** That number decides how rich a map is. It is the same for all seeds of one map, team count, and size.

Seed 0 is the **standard layout**: the 36 hand-checked files in `crates/rts-sim/maps/`.

## Where things are

| Part | File |
| :--- | :--- |
| Attempts, version, conversion to a layout | `crates/rts-sim/src/mapgen/mod.rs` |
| Random numbers, symmetry, geometry | `mapgen/kit.rs` |
| Recipes | `mapgen/alpine.rs`, `city.rs`, `farm.rs` |
| Models of the civilian buildings | `crates/rts-sim/src/civilian.rs` |
| Dirt roads to farmsteads and landmarks | `crates/rts-sim/src/farm_roads.rs` |
| `MapLayout`, its encoding, and the terrain made from it | `crates/rts-sim/src/map_layout.rs` |
| The checks and their limits | `crates/rts-sim/src/map_check.rs` |
| Generation on the server | `prepare_layout` in `crates/rts-server/src/server.rs` |
| Generation for the menu | `web/src/bridge/mapLayouts.ts`, `mapWorker.ts` |
| Picture, seed, and map code | `web/src/ui/mapPanel.ts` |

## Generating

Each decision has its own stream of random numbers, named after the decision. Adding a tree therefore never moves a river. The key is the generator version, map, team count, size, and seed.

A native build and a browser must make the same map from the same seed, because the menu's picture has to match what the server makes. So the generator and the checks use `f64` and the `libm` crate only, never the platform's own `sin` or `powf`. Nothing depends on elapsed time, threads, or the order of a hash map. `tools/check-map-parity.mjs` compares the encoded layouts byte for byte.

**Raise `GENERATOR_VERSION` with every change that gives an existing seed another map**, and `MAP_GENERATOR_VERSION` in `mapLayouts.ts` with it. Map codes carry the version.

### Attempts

| Attempt | What changes |
| :--- | :--- |
| 1 | The seed's own structure and scatter |
| 2 | Same structure, other scatter |
| 3–7 | Other structures |
| 8–10 | Other structures, with every range narrowed towards its middle |
| Then | The standard layout |

### What the seed controls

| Map | Choices |
| :--- | :--- |
| All | Quarter turn, mirror image, low hills, derrick positions; base angle ±45° with two or four teams (Urban Desert: two teams only) |
| Alpine Village | Moat with river arms, moat only, or arms only; village size, bends and angle of the river, bridge positions, ring road, outer roads, house count, forest lane width |
| Urban Desert | Street spacing, which streets are avenues, streets left out, hill and ramp positions, squares, parks, size of downtown. Three teams get a hexagonal ring city, varied the same way |
| Farmland | Bends and size of the lanes, streams, ponds, farms, woods, fields |

Not built: canals or a dry riverbed in the city, plateaus on Farmland, and a central lake in Alpine Village.

### Models of civilian buildings

A recipe decides where small, large, block, and tower buildings stand. `civilian::dress` then gives each one of the models for its biome, on seeded and on standard layouts:

- Up to nine landmarks per map, one for every eight buildings at most, each only once.
- Otherwise the model that is used least so far, and not the same one within 26 tiles if there is another choice.
- A footprint that differs from the plain one must be legal and keep one free tile around it. It may not narrow a lane between buildings below 3.5 tiles, or open a gap that was closed to Tanks to less than that. Two buildings that nearly touch get their models together.
- In Alpine Village and on Farmland, up to two large buildings of each team become blocks where there is room.

[`BUILDING_STUDY.md`](BUILDING_STUDY.md) shows all models. To add one, add it to the end of `DESIGNS` in Rust and to the TypeScript list; the tests compare the two.

### Dirt roads on Farmland

After the models are set, `farm_roads::connect` joins every large building, block, and landmark on Farmland to the nearest road, on seeded and on standard layouts. The nearest buildings come first, so those further away can join their roads. A road goes around water, slopes, bases, and other buildings, and rather around woods and fields than through them. Every team gets a copy, also of a road to a landmark that only one team has. A building without a way of reasonable length stays without a road.

### Three teams

A third of a turn does not fit a square grid. Each copy is placed by the engine's rules, and all three are dropped if one does not fit. The checks measure how fair the routes are.

## Checking

| Rule | Limit |
| :--- | :--- |
| Buildings | Each stands where the engine allows it; at most 600 |
| Symmetry | No differing tile with two or four teams, and each building has one of its kind opposite |
| Routes | A Tank reaches every base, derrick, and building |
| Fair routes | At most 3% longer for one team than another; 10% for the nearest derricks |
| Distance to the nearest enemy | At least 42% of the map's side |
| Detour | At most 1.6 times the straight line |
| Room for an army | A corridor 5.2 tiles wide from base to base, at most 1.35 times as long as a single Tank's route |
| Second way in | Exists when the narrowest point of the first is blocked, at most 1.6 times as long |
| Tracks side by side | At most 34 tiles with less than 3 tiles between them |
| Room to build | 100 Factory positions within 40 tiles of each base |
| Open ground | At least 30% of the map |

All 36 standard layouts pass the same rules.

The checks do not run the simulation. Unit movement uses `f32` maths that may round differently in a browser, and then a seed could mean two maps. The corridor rule stands in for driving a tank column. `map_sweep --drive` still drives 20 Tanks across every map, offline.

## Sending

`MapLayout::encode` gives zlib-compressed JSON: 64 KB at most, and about 23 KB for the largest layouts seen. Layouts come over the network, so `decode` limits the size before and after decompression and checks every coordinate and count.

`MatchStart` carries the encoded layout and a hash of the server's terrain tiles. That covers joining late, reconnecting, and spectating. A client whose tiles differ logs an error and tells the player. Replays (`OAR3`) store the layout in the header.

The server makes the layout on a worker thread whenever the host changes a setting, so it is normally ready at launch. If not, the match starts as soon as it is.

## Menus

- **Layout:** Random, the default, or Standard. Standard hides the seed.
- **Picture:** drawn from the layout itself, for the host and everyone in the lobby.
- **Map code:** `farmland-4-320-v3-81732` or `farmland-4-320-standard`. Pasting one sets map, teams, size, and seed. A code from another generator version is refused.
- After a skirmish the menu picks a new seed and offers the last map again.

## Testing

| Test | Command |
| :--- | :--- |
| Generated layouts keep their hashes; standard layouts pass the checks; damaged layouts are refused | `cargo test -p rts-sim` |
| Browser and native builds agree | `node tools/check-map-parity.mjs` |
| Many seeds: fallbacks, reasons, tank columns | `cargo run --release -p rts-sim --example map_sweep -- <seeds> [--drive]` |
| Menus, map codes, and the terrain that starts | `node tools/playtest/map-menu-verify.mjs` |
| Host, second player, and reconnecting | `node tools/playtest/map-lobby-verify.mjs` |
| Pictures of a seed in the game | `node tools/playtest/map-shots.mjs <outDir> farmland/4/320/81732` |
| Bots on a seed | `cargo run --release -p rts-ai --example bot_match -- farmland 4 4 10 320 81732` |

### Results

- **Fallbacks:** none in 1,440 seeds (40 for each of the 36 combinations). 95% or more pass on the first attempt for most combinations; the worst is Urban Desert with three teams on Small, at 70%.
- **Tank columns:** 360 seeds driven, one of them with a column that never fully arrived. Two Tanks crossed at a forest edge on Farmland (two teams, Medium, seed 1004) and pushed each other for good. That is a fault in unit movement and not in the map. On Alpine Village (two teams, Huge) one column arrived 475 ticks apart, above the limit of 400. The outer roads of that map have changed since.
- **Time:** up to 0.9 seconds in WASM and about the same natively for a map that passes on its first attempt. A seed that needs several attempts takes that many times longer.
- **Not tested:** nobody has played a seeded map. Bots have finished opening minutes on three of them, but no one has measured whether some seats win more often.
