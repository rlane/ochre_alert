# Reference layout scripts

Throwaway Node scripts that designed the maps in [`../IMPLEMENTATION_PLAN.md`](../IMPLEMENTATION_PLAN.md). They are dense and are **not** production code. Use the files in `baked/`; read the scripts only to change a layout.

| File | What it does |
| :--- | :--- |
| `baked/*.json` | The five finished layouts in engine world coordinates. This is the data to ship. |
| `layouts2.js` | Generates Alpine Village (2, 3 and 4 teams), Urban Desert and Farmland. |
| `layouts.js` | Geometry helpers (`raster`, `riverSdf`, `cliff`, `toW`), plus six earlier layouts that are not in this plan. |
| `check.js` | `node check.js alpine2` (or `alpine3`, `alpine4`, `city`, `farm`): symmetry, legality, travel times. |
| `export.js` | `node export.js baked`: rewrites the JSON and checks it against a JavaScript copy of the engine's placement rules. |

Run them from this folder. They need Node only, no packages.

Script coordinates are `(u, v)`: `u` is screen right, `v` is screen up, and `(0, 0)` is the map centre. They match `uv_to_world` in `crates/rts-sim/src/map_features.rs`. That mapping is a reflection, so an angle in `(u, v)` is not the same angle in world `(x, z)`. The baked files already hold world angles.
