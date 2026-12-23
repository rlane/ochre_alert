# Seeded map layouts: design

**Status:** proposal, nothing here is built yet. The numbers come from a throwaway experiment described under [Evidence](#evidence).

**Goal:** a new seed should give a new map: different base positions, rivers, bridges, roads, hills, derricks, buildings, and forests. No seed may ever give a broken or unfair one.

## The short version

1. **Turn the seed into a layout once, then treat the layout as data.** The match server, or the browser for a skirmish, generates it. Everyone else receives the finished layout. Two machines never have to generate the same map independently.
2. **Vary the structure, not only the decoration.** Each map gets a *recipe*: a set of named choices with tested ranges.
3. **Build one team's share and rotate it.** For two and four teams this makes the map exactly fair by construction.
4. **Check every map with the game's own rules before anyone plays it.** If a check fails, try again in a fixed order. If every try fails, use the hand-checked layout we ship today.
5. **Keep today's 36 layouts as "Standard".** Seeded maps are a second choice beside them, so nobody loses a map they know.

In the experiment, 337 of 360 seeded maps (94%) passed every check on the first try, before any retry or repair existed.

![Four seeds each of six map types](images/seeded-layouts-study.webp)

*Experiment output, four seeds per row. White circles are bases, red squares are derricks, purple is large buildings, and brown rings are hills. Rows: Alpine Village 2 and 4 teams, Urban Desert 2 and 4 teams, Farmland 2 and 3 teams.*

## What the seed does today

| Map | Effect of the seed |
| :--- | :--- |
| Alpine Village, Urban Desert, Farmland | None. `authored_map::build` stores it and nothing else reads it. |
| Classic | Shifts the low hills. With two teams it also moves two river bends by up to 2.8 tiles (Medium), in 17 steps. |

## Evidence

I copied the layout scripts and the engine's map checks into a scratch folder, added a seed and about 30 layout settings, and ran the results through the real placement, route, symmetry, and driving checks. The experiment covered all three maps, 2 to 4 teams, and all four sizes.

### How often does a random map pass?

| Variation | Maps | Passed first try | Script gave up | Failed a map check | Only failed the tank-column drive |
| :--- | ---: | ---: | ---: | ---: | ---: |
| Decoration only (trees, houses, fields, lakes, derrick spots) | 108 | 104 (96%) | 1 | 2 | 1 |
| Decoration and structure | 360 | 337 (94%) | 8 | 11 | 4 |

Varying the structure costs almost nothing in reliability. Failures are concentrated: 10 of the 23 came from Farmland with three teams, mostly from finding no room for a derrick.

| What went wrong | Maps | How the design deals with it |
| :--- | ---: | :--- |
| No room for a derrick (Farmland, 3 teams) | 8 | Place derricks earlier; retry |
| Tank column too slow or incomplete | 4 | Corridor width rule, then the drive check |
| Building on illegal ground (Alpine, 3 teams: derrick too near the edge) | 3 | Every rotated copy goes through the same placement rules |
| Three-team routes differ by more than 3% | 3 | Rejected; retry |
| Building walled in | 2 | Repair: remove that building and its copies |
| More than 600 buildings | 2 | Hard cap while placing |
| Tiles not symmetric | 1 | Impossible once tiles are copied instead of recomputed |

### How different are two seeds?

Share of non-open tiles that differ between two seeds, Medium size, averaged over ten pairs:

| Map | Decoration only | Decoration and structure |
| :--- | ---: | ---: |
| Alpine Village (2 / 3 / 4 teams) | 38% / 40% / 36% | 69% / 61% / 71% |
| Farmland | 71% / 73% / 70% | 89% / 86% / 90% |
| Urban Desert | 0% / 0% / 0% | 25% / **0%** / 19% |

This measures terrain, so it does not count buildings. It shows where work is needed: Urban Desert barely changes, and with three teams its streets do not change at all at this size.

### Do the native and browser builds agree?

Not exactly. For 48 Classic maps built by both, **every tile matched, but the stored ground heights differed in all 48.** The comparison was exact, so even a rounding difference counts; I did not measure the size of the differences.

That is harmless today. It would not be harmless in a generator, where a tiny difference can flip one "does this house fit?" decision and change everything placed after it. This is the reason for rule 1 above. (The comment on `new_multiplayer_map` that promises a bit-for-bit match is wrong and should be corrected.)

### What does it cost?

Measured natively on a four-core machine with four maps checked at once and map generation running beside them, so a single map should be faster:

| Size | Build terrain, median / worst | Map checks, median / worst | Tank-column drive, median / worst |
| :--- | ---: | ---: | ---: |
| 192 | 36 / 135 ms | 115 / 283 ms | 426 / 1,369 ms |
| 256 | 82 / 220 ms | 200 / 433 ms | 688 / 1,014 ms |
| 320 | 177 / 545 ms | 344 / 681 ms | 987 / 1,387 ms |
| 384 | 291 / 825 ms | 533 / 1,192 ms | 1,373 / 2,012 ms |

The JavaScript scripts take 0.2 to 5 seconds more to place things and paint forest and crop tiles. I have not measured a Rust version or any of this in a browser.

A layout file is at most 76 KB, or 24 KB compressed (median 7 KB).

## What must always hold

These are guarantees, not targets. Each has a check, and a map that fails is never shown to a player.

1. Generation always finishes, and always returns a playable map.
2. The same seed, settings, and generator version give the same map.
3. Everyone in a match, and anyone watching its replay, sees the same map.
4. With two or four teams, every team's share is an exact rotation of the others.
5. With three teams, routes and derrick distances are equal within the limits below.
6. Every base can reach every other base, derrick, and building with a Tank.
7. Every building stands where the engine would allow it.

Balance between *unit types* is not guaranteed. A seed may give a map that suits infantry or helicopters, equally for every team.

## Architecture

```text
seed + map + teams + size + generator version
        │
        ▼
  1. Recipe      choose structure: base angle, river, roads, hills …
  2. Place       derricks, buildings, forests, fields (one team's share)
  3. Snap        round coordinates, rotate to the other teams
  4. Check       the game's own rules ── fail ──► next attempt, else Standard layout
        │ pass
        ▼
     MapLayout   finished data, with a hash
        │
        ├──► World (server, or browser skirmish)
        ├──► MapLayout message ──► every client builds its terrain from it
        └──► replay header and bug report
```

### The layout is the contract

`MapLayout` is today's `MapFile` in `authored_map.rs`, made public, with these additions:

| Field | Why |
| :--- | :--- |
| `generator_version` | Tells which generator made it. 0 means a Standard layout. |
| `map`, `seed`, `attempt` | For display, sharing, and bug reports. |
| `bases` | Bases can now move, so `team_spawn_regions` no longer knows where they are. |
| `hill_phase`, `hill_height` | Lets the seed shape the low hills. |

Coordinates are stored as whole numbers of 1/64 tile. The largest map then needs 24,576 steps, so they fit in 16 bits. Encode it as compact binary and compress it.

After this point nothing depends on the seed. `build` takes a `&MapLayout`, so Standard and seeded maps share one path from layout to terrain, and today's tests cover both.

### Where generation runs

| Situation | Who generates | Notes |
| :--- | :--- | :--- |
| Multiplayer | Server | On a worker thread, never in the match loop. Generate when the host changes a setting, so it is ready at launch. |
| Skirmish | Browser, in the existing WASM worker | Same Rust code. Show "Preparing map…". |
| Joining late, reconnecting, spectating | Nobody | The server sends the stored layout. |
| Replay | Nobody | Read from the replay. |
| Arena, soak, tests | The tool itself | Same function. |

### Protocol

- Add a server message `MapLayout { hash, bytes }`, sent just before `MatchStart`, and add `layout_hash` to the end of `MatchStart`, which already grows that way. Limit `bytes` to 64 KB and reject anything larger.
- Raise `PROTOCOL_VERSION`. Replays check it, so decide first whether old replays must stay readable. If so, a replay without a layout takes today's path.
- `hash` covers the layout and the finished tiles. A client whose tiles differ asks for the exact tiles instead of playing on a wrong map, and logs the mismatch.
- Clients must treat the layout as untrusted input: check lengths, coordinates, and counts before building.

Checkpoints already store the terrain and features, so they need no change.

## Generating a layout

### Random numbers

One shared stream is fragile: add one tree and every later river moves. Give each decision its own stream instead.

```rust
/// Independent stream for one named decision.
fn stream(key: &LayoutKey, attempt: u32, name: &str) -> LayoutRng
// key = (generator_version, map, teams, size, seed)
```

- Use SplitMix64 for mixing. The scripts' current generator (`sd * 16807 % 2147483647`) gives similar results for neighbouring seeds and sticks at zero.
- Make choices with whole numbers where possible. Where angles are needed, use one pinned software maths library (`libm`) on every platform, never the built-in `f32::sin` and friends. Enforce that in the generator module with Clippy's `disallowed_methods`.
- Never iterate over a `HashMap`, and never let threads decide order.
- **Never stop because of elapsed time.** A slow computer would then get a different map for the same seed. Count attempts and tries instead.

### Symmetry

- **Two and four teams:** generate one share, snap it to 1/64 tile, then rotate by half or quarter turns, which are exact on whole numbers. Compute forest, crop, water, and cliff *tiles* for one share as well and copy them. The experiment's one asymmetric map came from computing the copies separately.
- **Three teams:** a third of a turn does not fit a square grid. Rotate, snap each copy, and run every copy through the placement rules. If any copy fails, drop all three. The exception is scenery beyond the area all three teams share, which may exist for only some of them, as it does today.

### Order of work

Big things first, because they are the hardest to fit:

1. Base angle and distance
2. Rivers, lakes, hills
3. Main roads and bridges
4. **Derricks**, before anything optional
5. Side roads, squares
6. Buildings
7. Forests, then fields

Each step may only add things that keep a list of reserved ground clear: base areas, road corridors, bridge approaches, hill ramps, and derrick surroundings. Every loop has a fixed limit. (`random()` in the Farmland script currently loops without one.)

## What the seed controls

"Tested" ranges are the ones used in the experiment. "New" items are ideas that still need the same test before they ship. A range may only be widened with a new sweep.

### Every map

| Choice | Range | State |
| :--- | :--- | :--- |
| Base angle, 2 and 4 teams | ±45°, distance shortened so the base keeps about 38 tiles to the edge. Urban Desert: 2 teams only, two positions | Tested |
| Base angle, 3 teams | Small turns only; distances to the edge become unequal | New |
| Mirror image | Yes or no | New |
| Low hills: position and height | Kept away from bases and bridges | New |
| Derricks: positions | Anywhere legal. Farmland: 42 to 105 tiles from the nearest base, Alpine Village: 44 to 100 | Tested |
| Derricks: number per team | Today's table, or one more | New |

The number of derricks should stay the same for all seeds of one map and size at first. It changes the economy more than any other choice.

### Alpine Village

| Choice | Range | State |
| :--- | :--- | :--- |
| Village size | 85% to 115% | Tested |
| River arms: angle and bends | ±8°, bends up to 8 tiles either way | Tested |
| Outer bridge distance from the village | 31 to 46 tiles (Medium) | Tested |
| Village bridges, 2 teams: spread | 24° to 49° each side | Tested |
| Ring road size, outer road curve, house count | 42–60%, 0.86–1.2, 60–150% | Tested |
| Forest lane width | 4.2 to 7.5 tiles | Tested |
| River pattern: ring with arms, ring only, or arms meeting at a central lake | Pick one | New |
| Ford or extra footbridge | 0 to 1 per team | New |
| Village without a moat on one side per team | Yes or no | New |

### Urban Desert

This map needs the most new work.

| Choice | Range | State |
| :--- | :--- | :--- |
| Which streets are avenues, 2 and 4 teams | Two patterns | Tested |
| Side streets left out | 0 to 40%, making larger blocks | Tested |
| Hill position | Up to three distances, depending on size | Tested |
| Downtown size, number of squares | 70–130%, 3 to 16 | Tested |
| Uneven street spacing | 26 to 40 tiles, equal on opposite sides | New |
| Parks: a whole block of trees | 0 to 3 per team | New |
| Dry riverbed or canal with bridges | Pick one | New |
| Three teams: ring spacing, which rings are avenues, streets left out, one radial street shifted per share | See above | New, highest priority |

### Farmland

| Choice | Range | State |
| :--- | :--- | :--- |
| Lane bends, ring road size | ±14°, 72–112% | Tested |
| Inner ring lane, lane to the map edge | Present or not | Tested |
| Lakes, farms, woods, fields (Medium, whole map) | 1–11, 6–16, 8–34, 20–50 | Tested |
| Road plan: star, ring, or grid of lanes | Pick one | New |
| A stream with two or three crossings per team | Yes or no | New |
| Low plateau with one ramp | 0 to 1 per team | New |

### Classic

Classic supports up to eight teams and its layout is written out by hand in `map_features.rs`. Leave it alone until the other three work. Then either turn it into a recipe the same way, or keep it as the fixed "classic" map, which is my recommendation. In both cases the seed box should say what it does.

## Checking a layout

### Rules that exist today

These currently live in tests. Move them into a production module, `map_check.rs`, that both the tests and the generator call.

| Rule | Limit |
| :--- | :--- |
| Buildings on legal ground | `can_place_building`, in order |
| Building count | At most 600, plus the per-kind drawing limits |
| Routes between all bases | Must exist for a Tank |
| Route fairness | Nearest and total enemy route within 3% between teams |
| Every building reachable | Tank route within 3 tiles of its walls |
| Room to build | At least 100 Factory sites within 40 tiles of each base |
| Symmetry | No differing tile with 2 or 4 teams |
| Tank column | 20 Tanks arrive, the last within 400 ticks of the first |

### New rules for quality

A map can be legal and still be poor. Alpine seed 2 in the picture has two roads running side by side almost touching, and every check passed it. The starting limits below are guesses. Set the real ones by measuring the 36 Standard layouts and widening slightly.

| Rule | Starting limit |
| :--- | :--- |
| Roads too close without joining | No two roads within 3 tiles of each other for more than 12 tiles |
| Road joins | No junction angle under 25° except at bases |
| Distance between enemies | Route between 85% and 125% of the Standard layout |
| Ways in | At least two separate Tank routes between neighbours: block the narrowest point of the first and a second must remain, at most 60% longer |
| Narrowest point | At least 7 tiles clear on the main route |
| Derrick fairness, 3 teams | Engineer distance to each team's nearest, second, and third derrick within 5% |
| Derrick safety | No derrick closer to an enemy base than to its own |
| Cover | Forest, water, and building shares within the range set from the Standard layouts |
| Bases | No forest, water, or building in the first 27 tiles |
| Nothing hanging off | Squares, bridges, and hills wholly on the map |

The last rule comes from a bug we shipped a fix for today: a third of a turn carried two squares off the edge of the three-team Huge city.

### When a check fails

Attempts go in a fixed order, so a seed always ends at the same map:

| Attempt | What changes |
| :--- | :--- |
| 1 | The seed's own structure and decoration |
| 2–3 | Same structure, new decoration |
| 4–6 | New structure |
| 7–8 | New structure, with every range narrowed halfway towards the Standard layout |
| Then | The Standard layout, shown to the player as such |

A building that is walled in is simply removed with its copies, and the checks run again. Nothing else is repaired: moving things around after the fact is where hidden bugs come from.

At the experiment's worst rate, 10 failures in 40 for three-team Farmland, eight *independent* attempts would all fail about once in 65,000 seeds. Real attempts share some structure, so expect somewhat more. The target is under one fallback in 1,000 seeds, and the sweep below measures it.

Run the cheap checks first and the tank column last. On the server run all of them. In the browser, measure first. If the column takes too long there, replace it with the "narrowest point" rule, **on both sides**, so that a seed means the same map everywhere.

## What players see

- **Layout:** `Standard` or `Random`. Standard hides the seed box, since it has no effect there.
- **Seed:** number, reroll button, and a small picture of the map for the host and everyone in the lobby. The picture is drawn from the layout, so it is always right.
- **Share code:** `farmland-4-320-v1-81732`. A code from an older version says so instead of quietly making a different map.
- **Fallback:** "This seed didn't produce a fair map, so the standard layout is used."
- **Default:** Standard until bots and people have played the seeded maps. Then decide.

Every player sees the same map picture, so nobody gains an advantage from it.

## Testing

| Test | Runs | Passes when |
| :--- | :--- | :--- |
| 20 fixed seeds per map, team count, and Medium size; hashes stored | Every change | Hashes match, or `generator_version` was raised |
| Same seeds through WASM | Every change | Layout bytes equal the native ones |
| Random seeds for one minute, failing seed printed | Every change | No panic, no illegal map |
| Sweep: 1,000 seeds for each of the 36 combinations | Before widening a range or raising the version | Fallbacks under 0.1%, no combination over 1% |
| Bad input: cut short, oversized, or altered layout bytes | Every change | Clean error, no panic |
| Picture sheet of 24 seeds per map | Before release | A person has looked at it |
| Bot matches, 200 per map and team count, seats rotated | Before release | No seat wins significantly more than its share |
| Bot matches over many seeds | Before release | No seed ends unusually fast or stalls |

At the measured times, the checks for a full sweep of 36,000 maps take three to four hours on this four-core machine, plus the time to generate them. It is a job to run overnight, not on every change.

Keep every seed that ever broke something as a permanent test.

## Build order

Each phase can ship on its own. Phases 1 to 3 change nothing for players.

| Phase | Work | Done when |
| :--- | :--- | :--- |
| 1. Layout as data | `MapLayout` type, binary form, `bases` field. `MatchConfig` carries an optional layout. | All 36 tile hashes unchanged |
| 2. Send it | `MapLayout` message, replay header, bug report, soak client. Remove the client's own rebuild for these maps. | Two browsers, a late joiner, and a replay all show the server's hash |
| 3. Checks | `map_check.rs` from today's tests, plus the new quality rules, tuned on the Standard layouts | All 36 Standard layouts pass; the known bad cases fail |
| 4. Generator core and Farmland | Streams, symmetry, retry order, fallback. Farmland first: it varied most and never failed with 2 or 4 teams | Sweep passes |
| 5. Menus | Standard/Random, seed, picture, share code | Menu check covers both choices |
| 6. Alpine Village | Port, then the new river patterns | Sweep passes, pictures reviewed |
| 7. Urban Desert | Port, uneven streets, new three-team variation | Sweep passes, and two seeds differ by at least 25% for every team count |
| 8. New features | Streams, plateaus, parks, one at a time | Sweep passes after each |

Port the scripts to Rust in `crates/rts-sim/src/mapgen/`: `mod.rs` (streams, attempts), `place.rs` (symmetry, reserved ground), and one file per map. Keep the JavaScript only for the Standard layouts.

## Risks

| Risk | Answer |
| :--- | :--- |
| Rules pass but the map is dull or odd | Quality rules, picture sheets, small tested ranges. Standard stays the default |
| Seeds change meaning after an update | `generator_version` in every share code. Replays hold the layout itself, so they keep working |
| Slow browsers wait too long | Generate in the worker while the menu is open; measure in phase 4 |
| Moving bases breaks something that assumes fixed ones | The experiment moved them and the map checks passed. Bots, the camera, and the minimap were not tested |
| Bots play badly on new shapes | Bot matches before release |
| Rendering glitches at odd road angles | The picture sheet, plus a few close-ups per seed. Two of the visual bugs fixed today only showed up in pictures |

## Questions to settle

1. Should Random become the default once it has been proven, or stay an option?
2. Do old replays have to stay readable after the protocol change?
3. Should Classic stay fixed? I recommend yes.
4. May the seed change the *number* of derricks? I recommend no for the first version.

## What the experiment did not cover

Nobody has played a seeded map, and no bot has. The new quality rules, the "New" choices, the Rust port, retries, and browser speed are all untested. Only ten seeds per combination were tried, which is enough to find common failures but not rare ones.
