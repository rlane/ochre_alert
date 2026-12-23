# Reference layout scripts

Node scripts that designed the maps in [`../IMPLEMENTATION_PLAN.md`](../IMPLEMENTATION_PLAN.md). They are **not** production code. Use the finished layouts; read the scripts only to change a layout.

| File | What it does |
| :--- | :--- |
| `../../../crates/rts-sim/maps/*.json` | The finished layouts, as shipped in the game. |
| `layouts2.js` | Generates Alpine Village, and Farmland for 2 teams at Medium size. |
| `layouts3.js` | Generates Urban Desert and the other Farmland layouts, and lists all 36 shipped layouts in `MAPS`. |
| `layouts.js` | Geometry helpers (`raster`, `riverSdf`, `cliff`, `toW`), plus six earlier layouts that are not in this plan. |
| `check.js` | `node check.js alpine2` (or `alpine3`, `alpine4`, `city`, `farm`): the first five Medium layouts only. Symmetry, legality, travel times. |
| `export.js` | `node export.js <dir> [name part ...]`: writes the layouts' JSON, such as `node export.js out farmland_4t _192`, and checks it against a JavaScript copy of the engine's placement rules. |

Run them from this folder. They need Node only, no packages.

Script coordinates are `(u, v)`: `u` is screen right, `v` is screen up, and `(0, 0)` is the map centre. They match `uv_to_world` in `crates/rts-sim/src/map_features/mod.rs`. That mapping is a reflection, so an angle in `(u, v)` is not the same angle in world `(x, z)`. The baked files already hold world angles.

After changing a shipped layout, run the `map_layout` tests in `rts-sim`. They print the new tile hashes for `crates/rts-sim/maps/cell-hashes.json`. Then rebuild the WASM and run `node tools/check-map-parity.mjs`.
