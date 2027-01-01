# Ochre Alert (`rts-sim`) Mechanics Reference

The numbers behind the rules in [DESIGN.md](../DESIGN.md). Most are defaults of game variables in `crates/rts-sim/src/game_vars.toml`, which cheats can change during a match; the rest are constants in `crates/rts-sim/src/`. When a value changes there, update it here.

## 1. Core Simulation, Supply & Economy
- **Tick rate:** `20 Hz` (`dt = 0.05s`).
- **Weighted supply:** `Engineer = 1`, `Infantry = 1`, `Tank = 3`, `Helicopter = 4`. The per-player cap depends on team size: **`120`** (`<= 4` players per team), **`100`** (`5–8`), **`90`** (`> 8`). Bots use `obs.effective_supply_used()` and `obs.remaining_supply()`.
- **Starting state:** **`1500`** credits, **`+10.0` credits/s** base passive income per player, 1 starting Engineer. Engineers of a team start **`12`** tiles apart, or closer if the team would not fit in its spawn region.
- **Engineer respawn:** with 0 Engineers and 0 Barracks, a new Engineer appears after **`12.0s`** at a teammate's Barracks, or **`18.0s`** at a surviving Factory/Helipad.
- **AI difficulty (`MatchConfig::ai_income_multiplier`):** scales base income of AI slots only (`passive_income = base_passive_income + derrick_bonus`); humans always get `1.00×`.
  - `0 = Easy` -> **`0.70×`** (`7.0 cr/s`)
  - `1 = Normal` -> **`1.00×`** (`10.0 cr/s`, default)
  - `2 = Hard` -> **`1.30×`** (`13.0 cr/s`)
  - `3 = Brutal` -> **`1.60×`** (`16.0 cr/s`, uses Hard decision cadence)
- **Refunds:** canceled building **`75%`** of the unbuilt value (`economy.cancel_refund`), canceled queued unit `100%`. Units queued in a building that is cancelled or destroyed before it is finished: `100%`.
- **Scrap:** dead **Tanks (`200` cr)** and **Helicopters (`275` cr)** drop **50% of their cost**. Infantry and Engineers drop none. Salvage time: **`1.5s`**. Explosive splash destroys scrap.
- **Oil Derricks (`BuildingKind::OilDerrick`):**
  - **Indestructible** (never auto-targeted, grants **`10.0`** tile vision radius once owned).
  - **Capture bounty:** **`+$250` credits** once per capture, split across contributing owners.
  - **Passive income per player on the owning team:** **`+4.0` cr/s** in 1v1, **`+2.5`** with 2–4 players per team (`+5.0` team total in 2v2), **`+1.0`** with 5 or more.
  - **Capture time:** **`28.0s / net_engineers`** (1 Eng = 28s, 2 Eng = 14s, 3 Eng = 9.3s) via `PlayerCommand::RepairOrAssist { building_id: derrick.id, ... }`.
  - **Contested / decay:** Equal opposing Engineers hold progress; a net majority unwinds enemy partial progress first. After Engineers leave, progress holds **`5.0s`** (`100` ticks), then decays at **`1/30` per second**.
  - **Observation (`obs.oil_derricks`):** Reports `team` (`NEUTRAL_ID=255` when neutral), `is_capturing()`, `garrison_count` (= capturing team when visible & capturing, else `255`), and `build_progress` (`0..1` during capture, else `1.0`). **Neutral Oil Derricks are hidden under `FowState::Unexplored`** until scouted — opening scouts must sweep unexplored sectors to reveal them before Engineers can be dispatched.

| Map size | Tiles | Oil Derricks (2-team) | Lobby default for |
|---|---|---:|---|
| Small | 192 × 192 | 4 (`2`/team; `6` on `urban_desert`) | up to 2 players |
| Medium | 256 × 256 | 6 (`3`/team; `8` on `urban_desert`) | 3–8 players |
| Large | 320 × 320 | 8 (`4`/team; `10` on `urban_desert`) | 9–16 players |
| Huge | 384 × 384 | 10 (`5`/team; `12` on `urban_desert`) | 17–32 players |

> **Maps:** `MapId` includes 9 maps: `alpine_village`, `urban_desert`, `farmland`, plus 6 newer maps (`timberline`, `high_rim_basin`, `industrial_canals`, `red_rock_mesa`, `great_lake`, `pacific_atoll`) featuring destructible bridges, footbridges, shallow fords, multi-ramp/polygonal cliffs, and water islands. Official `rts-arena` suites currently rotate over the 3 core maps (`alpine_village`, `urban_desert`, `farmland`).

## 2. Units (`UnitKind`)
| Unit | Cost | Supply | Train | HP | Speed | Vision | Radius | Scrap | Passability |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---|
| **Engineer** | 100 | 1 | 6.0s | 60 | 3.6 | 21.6 | 0.37 | 0 | Open, Crops, Road (`1.2×`), Bridge (`1.2×`, incl. footbridges), Forest (`0.85×`), Ford (`0.45×`) |
| **Infantry** | 80 | 1 | 4.0s | 80 | 4.0 | 27.0 | 0.37 | 0 | Open, Crops, Road (`1.2×`), Bridge (`1.2×`, incl. footbridges), Forest (`0.85×`), Ford (`0.45×`) |
| **Tank** | 400 | 3 | 16.0s | 550 | 5.4 | 30.0 | 0.84 | 200 | Open, Crops, Road (`1.28×`), Bridge (`1.28×`, vehicle bridges only — blocked by footbridges & Fords) |
| **Helicopter** | 550 | 4 | 16.0s | 340 | 10.5 | 44.0 | 0.80 | 275 | Air (ignores terrain; strafe/reverse speed `0.55×`/`0.45×`) |

- **Helicopter long-move flight (`helicopter.reverse_max_dist = 12.0`):** On a `Move` longer than `12.0` tiles — or on any `HelipadReload` / `RepairAtBuilding` return regardless of distance — Helicopters turn nose-forward for full-speed flight and ignore auto-targets `> ±60°` (`HELI_FORWARD_ARC_RAD`) off their flight heading (hops `<= 12.0` tiles keep facing/strafing at `0.55×`/`0.45×`).
- **Queued waypoint pass-through:** Units pass intermediate queued waypoints within `1.6` tiles without braking or pivoting (a waypoint followed by `Fortify` still performs a full stop).

> **High ground:** Each tile that a ground unit stands above height `1.0` adds **`2.0`** tiles of vision (`fog.high_ground_vision`) and **`5%`** range to all its weapons (`fog.high_ground_range`). The highest hilltops (`4.8`) give `+7.6` vision and `+19%` range: rifle `19.0`, bazooka `36.9`, cannon `71.4`. Low ground costs nothing, and helicopters gain nothing. Hills exist on the desert maps and on some farmland maps; newer maps also add multi-ramp / polygonal cliff plateaus and flat-top spires.
>
> Tank cannon range (`60.0`) exceeds Tank vision (`30.0`) by `30.0` tiles, so Tanks still need Infantry or Helicopter spotters to use their full reach.

## 3. Weapons & Combat (`combat/`; the weapon numbers are under `weapons` in `game_vars.toml`)
| Unit / Weapon | Targets | Range | Damage | Cooldown | Splash | Siege Mult | Notes |
|---|---|---:|---:|---:|---:|---:|---|
| **Infantry Rifle** | Ground Inf/Eng/Bldg | 16.0 | 13.0 | 0.45s | 0 | 0.75× | Fires at buildings while unfortified Bazookas are readying |
| **Infantry Bazooka** | Tank, Bldg, Air | **31.0** | 68.0 | 1.10s + 1.10s aim | 1.35 | 1.00× | Requires stationary sight + `0.25–0.85s` react + `1.1s` laser lock (`2.2s` cycle); rocket speed `26` t/s vs ground, `34` t/s vs air with `1.8`t proximity fuze |
| **Tank Cannon** | Ground / Bldg | **60.0** | 98.0 | 2.40s* | 2.00 | 1.45× | Shell speed `88` t/s; turret turns at `1.2 rad/s`; `*`see Ready Rack below. A standing Tank hits another one half of the time at full range, and nearly always within `40` tiles |
| **Heli Chin Gun** | Ground only | **24.0** | 15.0 | 0.35s | 0 | 0.50× | Unlimited ammo; requires nose within `±22.5°` |
| **Heli Rockets (12 max)** | Air, Armor, Bldg | **30.0** | 90.0 | 1.05s | 2.05 | 1.15× | Auto-fires only at Air/Armor/Bldg (or explicit `AttackEntity`); nose within `±9°`; `1.8`t air prox-fuze; manual `HelipadReload` (`2.5s`) |

- **Directional Tank Armor & Short-Range Reverse (`motion.rs`):** damage taken is **`0.65×`** from the front (`|angle| <= 45°`), **`1.15×`** from the sides (`45° < |angle| <= 135°`) and **`1.65×`** from the rear. Ordering a Tank to a move waypoint **`<= 12.0` tiles directly behind its hull** (`tank.reverse_max_dist`) makes it **reverse at `40%` forward speed** (`tank.reverse_speed_mult`) while keeping its `0.65×` front armor toward the enemy. Longer retreats (`> 12` tiles) still pivot 180° and expose `1.65×` rear armor — use short `<= 12t` pullbacks or smoke to disengage damaged Tanks safely.
- **Tank Ready Rack:** Holds **`4` shells** at `2.4s` reload. Once empty, reload slows to `80%` speed (**`3.0s`**). Refills 1 shell per **`3.5s`** of idle non-firing time.
- **Tank Shells vs Fortified Infantry:** an extra **`0.35×`** on top of `cover.fortified_mult` (`0.34 × 0.35 ≈ 0.119×` raw damage).
- **Suppression:** Nearby shots/impacts within `5.5` tiles build suppression (`0.10` bullet, `0.24` rocket, `0.32` tank shell; `UNIT_FLAG_SUPPRESSED` at `>= 0.45`; decays in `4.5s` after `0.5s` hold). Full suppression applies `-20%` Inf/Eng speed, `+30%` spread, and `+25%` Tank reload cooldown. A hit for more than **`10%`** of the health that the unit had left (after armor and cover) suppresses it fully at once, also when fortified or garrisoned.
- **Infantry Rifle / Bazooka State Machine:** Infantry are in either **Rifle** or **Bazooka** mode (`UNIT_FLAG_BAZOOKA_MODE`; mutually exclusive — Bazooka troopers cannot fire Rifles). Stationary soldiers (open ground, fortified, or garrisoned) that see an engageable bazooka target (Tank, Helicopter, or Building) switch independently with probability `p = W_baz / (W_baz + W_rif)` (`Tank = 3`, `Heli = 4`, `Building = 2`, `Inf/Eng = 1`; explicit `AttackEntity` on a Tank/Heli/Building forces `100%` bazooka, and `AttackEntity` on Infantry/Engineer switches back to rifle in `0.45s`) after a randomized **`0.25–0.85s`** reaction time. Every bazooka shot requires a **`1.1s` laser-pointer lock** (visible to enemies whenever shooter or target is visible, without breaking stealth until launch) followed by a **`1.1s` reload** (`2.2s` sustained cycle). Moving packs the bazooka back to Rifle in **`0.45s`** (in parallel with `unfortify_time` when fortified, no stacking). Stationary bazooka troopers whose target mix drops below their threshold auto-stow after a randomized **`6.0–14.0s`** delay. `HoldFire` suppresses auto-switching and lasers. `AttackEntity` on a civilian building auto-cancels once it is live-visible with no living enemy inside.
  - **Clear terrain line (`has_clear_bazooka_line`):** Bazooka rockets fly straight; elevated Infantry (e.g. on hills/cliffs) will not lock or fire a bazooka if intervening terrain blocks the straight-line path from muzzle to target (`AttackEntity` closes in until the line is clear).
  - **Garrisoned diagonal bazookas:** Garrisoned Infantry launch from just outside their building wall along the aim heading (`+0.45`t margin) so diagonal shots never self-hit their own building.
- **Fortify:** `0.34×` dmg, crush-immune, tighter aim (`0.72×` rifle spread, `0.75×` bazooka), `3.5s` dig-in / `2.0s` pack-up (cannot shoot while doing either). Uses the same Rifle/Bazooka state machine and laser aiming as open-ground and garrisoned Infantry. `Move`, `FormationMove`, `AttackMove` and `Garrison` orders pack up automatically, including mid dig-in or queued behind `Fortify`, so a separate unfortify order is wasted.
- **Forest and garrison cover:** `0.60×` dmg (combined with Fortify, floored at **`0.28×`**). Forests grant stealth (`2.5s` fire reveal); **role-specific anti-stealth detection:** Tanks & Engineers reveal Forest stealth at **`3.2`t**, **Infantry reveal it at `6.5`t**, and **Helicopters reveal it at `8.0`t**. Civilian buildings grant cover and reach, **not** stealth: if a team sees an enemy-garrisoned building, it knows it is occupied and units auto-attack it without waiting for fire reveal. **Building footprint live-visibility (`is_building_live_visible`):** seeing any corner/edge of a building's footprint counts as live-seeing it for both spotting and targeting (not just its center tile). Forest blocks Tanks. **Biome note:** seeded `urban_desert` maps include symmetric outer-flank oasis parks (`TerrainCell::Forest`) in addition to dense central Civilian Buildings.
- **Shots into garrisons:** An explosion that damages a civilian building also has a **`15%`** chance to hit each unit inside; a bullet has a `15%` chance to hit one of them. The garrison cover above applies, and the building takes its normal damage too.
- **Garrison reach:** Units inside see and shoot **`5%`** further from a CivilianSmall, `10%` from a CivilianLarge, `15%` from a CivilianBlock and `20%` from a CivilianTower.
- **Crop cover:** `0.80×` dmg for Infantry and stealth that ground units break within **`12.0`** tiles and **Helicopters break within `18.0` tiles** (or for `2.5s` after firing). No speed change for any unit, buildable. Garrisoning beside a field still gives full garrison cover.
- **Infantry Passive Healing:** After **`10.0s`** out of combat, Infantry regenerate **`1.0 HP/s`** up to **`65%` max HP**, on the ground and garrisoned.
- **Noise:** A team hears enemy gunfire near any of its ground units, through smoke, forests and buildings: rifle and chin gun within **`27`** tiles, bazooka and rockets **`40`**, tank cannon **`65`** (`weapons.*.noise`). It learns the weapon and the shooter's exact position, but not whose it is. A noise lasts `1.5 s`, and a unit that keeps firing makes only one. Shooters that the team can see make none.
- **Spotting Latency, Error, Capacities & Bracketing (`spotting.rs`; numbers under `[spotting]` in `game_vars.toml`):**
  - Applies **only** to **Tank Cannons** when they lack direct sight (beyond self-vision, blocked by a cliff or intervening smoke, shooting out of smoke, or engaging unrevealed-by-firing stealth exposed by a close ally). Rifles, Bazookas, Helicopter Chin Guns, and Helicopter Rockets require direct sight.
  - **Call-in latency & report cadence:** First report takes **`0.7–1.3s`**; subsequent reports sample every **`0.8s`** (`+35%` per extra primary target on the spotter, `0.85×` with multiple spotters, scaled by spotter latency multipliers) with **`0.6s`** relay delay. Only one pending report is in flight per track, so slow spotters can refresh less frequently than `0.8s`. Velocity extrapolation is damped (`0.65×` with angle/speed noise) and capped at **`1.2s`**, so moving/reversing targets evade stale shots.
  - **Accuracy note:** Tanks' calibrated `50%` hit rate at full range applies under **direct sight**; beyond direct sight, spotter error and bracketing govern accuracy.
  - **Client telemetry scope:** Dual range rings and HUD indirect-range hints appear in both skirmish and multiplayer. Live error circles, radio-link arcs, and spotter-bandwidth readouts are currently local-sim only (`hasLocalSim`).
  - **Finite per-spotter capacities (Infantry & Helicopters only):** Fortified/garrisoned Infantry (`3` targets / `2` bracket links, `0.80×` error), open Infantry (`2`/`1`, `0.95×`), Helicopter (`2`/`1`, `1.05×`). Tanks, Engineers, and Buildings cannot spot (garrisoned Infantry still can). Overflow enemies beyond spotters' target slots receive no reports until a slot frees up or more spotters arrive. Moving spotters suffer **`1.3×`** error and **`1.2×`** latency (`moving_error_mult`, `moving_latency_mult`); full suppression adds **`+75%`** error and **`+60%`** latency (`suppressed_error_inc`, `suppressed_latency_inc`).
  - **Two-component error & multi-spotter fusion:** Shared target bias (`base_target_error = 2.2`t, AR(1) `ρ = 0.6`) combines across up to `4` observing spotters via inverse-variance precision plus up to **`-25%`** cross-bearing triangulation (`|sin(Δθ)|`). Each blind shooter adds its own lay bias (`base_lay_error = 2.2`t; `1.25×` spread unbracketed → `1.05×` bracketed; **`1.25×`** extra error & spread when firing out of smoke).
  - **Fire correction (bracketing):** Only shooters holding an active fire-direction link (`bracket_spotter_id`) bracket down (`0.5×` lay bias per observed impact within `12.0`t, floored at `0.3`t, up to `4` steps, `0.5s` min interval). Moving the target `> 4.5`t or the shooter `> 3.0`t resets bracketing.
- **Full Friendly Fire & Splash (`friendly_fire.rs`):** Non-direct AoE splash deals `0.75×` damage. Units hold fire if an ally is in the firing corridor (`UNIT_FLAG_LOF_BLOCKED`). **Crucial exception:** Tank cannon shells **fly cleanly over friendly Infantry and Engineers** — Tanks are only `LOF_BLOCKED` by other allied Tanks or friendly-garrisoned Civilian Buildings, so Infantry spotter/bazooka screens can stand safely in front of Tank concaves.

## 4. Buildings, Placement & Repair
| Building | Cost | Solo Build | HP | Footprint | Vision | Trains / holds |
|---|---:|---:|---:|---:|---:|---|
| **Barracks** | 1200 | 25.0s | 2000 | 4×4 | 18.0 | Engineer, Infantry |
| **Factory** | 2000 | 40.0s | 3000 | 5×5 | 18.0 | Tank |
| **Helipad** | 1400 | 24.0s | 2500 | 4×4 | 20.0 | Helicopter (reloads rockets) |
| **CivilianSmall** | — | — | 900 | 3×3 | 14.0 | 6 Infantry or Engineers; ejects them at `<= 25%` HP |
| **CivilianLarge** | — | — | 1800 | 5×4 | 14.0 | 12 Infantry or Engineers; ejects them at `<= 25%` HP |
| **CivilianBlock** | — | — | 2800 | 6×6 | 14.0 | 16 Infantry or Engineers; ejects them at `<= 25%` HP |
| **CivilianTower** | — | — | 4500 | 8×8 | 14.0 | 20 Infantry or Engineers; ejects them at `<= 25%` HP |
| **OilDerrick** | — | — | Indestructible | 4×4 | 10.0 | — |
| **Bridge** | — *(free repair)* | — | 2200 | 4×4 *(spanned across deck)* | 0.0 | Destructible bridge entity |

Civilian footprints are those of the plain models. On standard and seeded maps each building has one of 80 models with its own footprint near that size: see [`maps/BUILDING_STUDY.md`](maps/BUILDING_STUDY.md).

- **Placement rules (enforced by the sim):**
  - Every footprint tile must be **`TerrainCell::Open`**, **`TerrainCell::Crops`**, **`TerrainCell::FlattenedCrops`**, or **`TerrainCell::Road`** (`cell.is_buildable()`; roads are buildable across all maps; bridges and fords are not) with `river_sdf >= 0.75`.
  - A `5×5` Factory covers exactly `5×5` tiles only when centered on a half tile (`x.5`); at a whole number it covers `6×6`. The `4×4` Barracks and Helipad are the reverse.
  - **`4`-tile Chebyshev clearance from `TerrainCell::Forest`** around the entire footprint.
  - **`6`-tile edge-to-edge Chebyshev keep-out** between same-team production buildings (`Barracks`, `Factory`, `Helipad`).
  - Bots can use `crate::planner::is_valid_build_site_with_spacing` and shared FoW-safe geometry helpers in `crate::geo` (`align_build_center`, `find_build_site`, `find_nearest_stealth_cover`, `best_tank_ground`, `nearest_unexplored_in_sector`, `nearest_bridge_between`, `flank_waypoint`).
- **Construction** speeds up linearly with Engineers: `1.0 + 0.7 * (n - 1)`.
- **Building repair:** **`35.0 HP/s`** with diminishing returns **`2 - 0.5^(n-1)`** (1 Eng = `35`, 2 Eng = `52.5`, 3 Eng = `61.25` HP/s). **Combat-repair throttle:** structures damaged within the last **`3.0s`** (`repair.under_fire_delay`) repair at **`40%` speed** (`repair.under_fire_mult`), preventing Engineers from indefinitely out-repairing a siege under active fire.
- **Repair cost:** a full HP bar costs **`18%`** of the building/unit cost (`25%` for Factory-docked Tank repair via `repair.factory_cost`); with `< 50` credits, repair continues at **`50%` speed for free**.
- **Garrisoned civilian repair:** Engineers can repair friendly-garrisoned Civilian buildings up to **`2/3` max HP** (subject to the combat-repair throttle). Auto-repair prioritizes Production -> Garrisoned Civilian -> Damaged Tank.
- **Repair from inside:** Engineers can `Garrison` like Infantry, one slot each. Together they repair their building for free at **`8 HP/s`** with the same diminishing returns (3 Eng = `14` HP/s) up to **`2/3` max HP**, once it has not been hit for **`5 s`**. They carry out no other orders until they leave.
- **Tank field repair:** **`28 HP/s`** up to **`50%` max HP**, also done automatically by Engineers with `auto_repair = true` (`EngineerAutoMode`).
- **Docked repair:** Factory **`50 HP/s`** (at `25%` unit cost per full bar), Helipad `50 HP/s`, both to `100%` HP, then the unit leaves for the rally point; rocket reload takes **`2.5s`**. With `building_id = 0`, Tanks only auto-select **Tank-reachable** Factories (`NavLayer::Tank` reachability check), so Tanks cut off by water/cliffs/collapsed bridges do not lock onto unreachable Factories.

### Destructible Bridges, Footbridges & Shallow Fords
- **Destructible Bridges (`BuildingKind::Bridge`, `2200 HP`, `0.0` vision):** Never auto-targeted (only explicit `AttackEntity` or explosive splash damages them). At `0 HP` the span collapses (`BLDG_FLAG_RUINED`), over-water deck tiles become impassable `Water`, ground units standing over water on the deck drown immediately, and scrap on it sinks.
- **Free Bridge Repair:** Engineers repair intact or ruined bridges via explicit `RepairOrAssist` (ignored by auto-repair) from either abutment (or deck while intact) at **`60.0 HP/s`** (`repair.bridge_per_sec`, **free**, `cost = 0`, ~`36.7s` solo from `0 HP`, with `2 - 0.5^(n-1)` diminishing returns and the `40%` under-fire throttle). A ruined bridge becomes passable again at full HP.
- **Bridge FoW Memory:** A bridge becomes visible once any sampled point along its span is explored, and teams retain its last-known intact/ruined state under shroud (live HP updates only while visible).
- **Footbridges & Fords (`TerrainCell::Ford`):** Infantry-only footbridges carry Infantry/Engineers (`1.2×`) and block Tanks (and may be destructible). Shallow `Ford` river crossings allow Infantry/Engineers to cross at **`0.45×`** speed and block Tanks.

### Helicopter transport
- A Helicopter carries up to **`6`** Infantry and Engineers in any mix (`helicopter.passengers`). `LoadTransport` sends it to the middle of its passengers, or to the nearest spot where a Tank could stand on open ground, crops or road (not a bridge). The closest units get the free seats.
- Touching down takes **`1.0 s`**, each passenger **`0.25 s`** in or out, and taking off **`0.5 s`**. It waits for everyone who is on the way to it, then takes off by itself. Any other order cancels the loading.
- From the start of its descent until it is up again it cannot shoot, and ground weapons hit it like a vehicle: rifles, bazookas, tank cannons and splash. In the air it fights as usual.
- Passengers count for supply, have `UNIT_FLAG_DOCKED`, take no orders, see and hear nothing. **Crash survival:** if the Helicopter is shot down over passable land, passengers are ejected nearby at **`35%` HP** (`helicopter.crash_survivor_hp`); over water/impassable terrain they are lost. Enemies never learn how many are aboard.

## 5. `PlayerCommand`, `BotObservation` & Full Player-Ability Parity
- **Available `PlayerCommand` variants (100% human/AI parity — all 25 commands):**
  - **Movement & Combat:** `Move`, `FormationMove`, `AttackMove`, `AttackEntity`, `Stop`, `Fortify`, `HoldFire { player_id, unit_ids, enable: Option<bool> }` (toggles/sets `UNIT_FLAG_HOLD_FIRE` on owned Infantry, including garrisoned Infantry or owned garrisoned Civilian Building IDs).
  - **Garrison & Buildings:** `Garrison` (Infantry and Engineers), `Ungarrison`, `BuildOrder`, `QueueUnit`, `CancelQueue`, `SetRally`. All but `Garrison` and `Ungarrison` also work on a building under construction: units are paid for when queued and trained once it is finished. `CancelQueue` with a slot of `20` or more (`MAX_QUEUE = 20`) cancels the unfinished building itself.
  - **Engineer & Vehicle Service:** `RepairOrAssist` (builds/repairs structures or bridges, or captures Oil Derricks), `CollectScrap` (`scrap_id = 0` performs automatic **area-reclaim** within `radius`, clamped `6..=64` tiles around `(x, z)`), `EngineerAutoMode`, `HelipadReload`, `RepairUnit { player_id, engineer_ids, unit_id, shift_queue }` (Engineer field-repairs friendly Tank at `28 HP/s` up to `50%` HP), `LoadTransport { player_id, unit_ids, target_id, shift_queue }` and `UnloadTransport { player_id, unit_ids, here, x, z, shift_queue }` (see Helicopter transport), `RepairAtBuilding { player_id, unit_ids, building_id, shift_queue }` (docks Tank in Factory [`50 HP/s` @ `25%` cost] or Helicopter in Helipad [`50 HP/s` + `2.5s` reload] to `100%` HP; `building_id = 0` picks nearest free matching building, **Tank-reachable** for Factories), `EjectDocked { player_id, building_id }` (immediately ejects docked vehicle at current HP).
  - **Off-Map Support & Team Comms:**
    - `ArtilleryCall { player_id, x, z }`: **`$850`**, **`50 s`** cooldown, requires Explored/Visible FoW (`8.0 s` warning, `6` heavy shells at `260` core dmg with `8.0`t splash, `8.5`t Visible / `27.0`t Shroud scatter, `0.75×` vs fortified Infantry).
    - `SmokeCall { player_id, x, z }`: **`$250`**, **`25 s`** cooldown, requires Explored/Visible FoW (`3.5 s` impact, `4` smoke shells at `0.5s` interval with `11.25`t Visible / `27.0`t Shroud scatter, spawning `7.0`t clouds lasting `25.0 s`). Ground units inside smoke have direct vision clamped to `3.5`t, and targets inside smoke cannot be shot from `> 3.5`t (never by airborne Helicopters). Tanks inside smoke (or blocked by intervening smoke) **can** fire out at spotted targets outside smoke via external spotters (`1.25×` error/spread). **Airborne Helicopters** are unaffected by smoke on their own tile or intervening tiles, but cannot see or shoot into smoke even directly overhead.
    - `MapPing { player_id, kind: MapPingKind, x, z }`: **`Attack (0)` / `Defend (1)` / `Scrap (2)` / `Repair (3)`**, clamped to map bounds, rate-limited **`40` ticks (`2.0 s`)** per player, retained **`300` ticks (`15.0 s`)**, max `32`/team, strictly isolated to own team.
- **Full `BotObservation` Fields & Helpers (`crates/rts-ai/src/observe.rs`):**
  - `economy`: `credits`, `unit_count`, `unit_cap`, `engineer_respawn_timer`, `artillery_cooldown_sec`, `smoke_cooldown_sec`, `passive_income_per_sec`.
  - `ObservedUnit`: `is_fortified()`, `is_fortifying()`, `is_garrisoned()`, `is_moving()`, `is_working()`, `is_shooting()`, `is_low_ammo()`, `is_hold_fire()`, `is_lof_blocked()`, `is_docked()`, `is_suppressed()`, `is_bazooka_mode()`, `passengers` (aboard a Helicopter; always `0` for enemies) (own docked units and passengers remain observable in `my_units` with `is_docked() == true`; enemy docked units are never leaked).
  - `ObservedBuilding`: `is_complete()`, `is_reloading_heli()`, `is_damaged()`, `is_capturing()`, `is_repairing_unit()` (production, reload and repair activity is masked on enemy buildings). **`obs.civilian_buildings` shows garrisons exactly as humans see them (Round 38+; all garrisons, even your own, used to read `NEUTRAL_ID`/`0`):** `team`, `owner` and `garrison_count` of whoever is inside, live while your team sees the building, and as last seen while it is in the shroud (`NEUTRAL_ID`/`0` if it was empty or never seen). So `team == NEUTRAL_ID` in the shroud does not prove that it is empty. The soldiers inside an enemy garrison never appear in `obs.enemy_units`. Destructible bridges carry `BLDG_FLAG_RUINED` (`0x0010`) when collapsed.
  - Noise comes separately, through `CompetitorBot::hear(&[ObservedNoise])` right before each `think_observation`: `kind: ProjectileKind`, `x`, `z`, `age_ticks`.
  - `obs.smoke_clouds: Vec<SmokeCloud>`: active battlefield smoke clouds FoW-filtered to explored/visible cells (`!= FowState::Unexplored`).
  - `obs.team_pings: Vec<ObservedMapPing>`: active team map pings (`player_id`, `kind`, `x`, `z`, `tick`, `age_ticks`) strictly filtered to `p.team_id == obs.team_id` (NEVER leaks enemy pings!).
- **Strict Fog of War & Hard 80 APM (Round 10+; was 100 in Round 9, 120 before):** `<= 80` commands / rolling 60s (`1200` ticks) AND `<= 6` commands / rolling 1s (`20` ticks) (`crate::apm::MAX_APM`). Verified by `scripts/arena-worker.sh <bot_id> test`.
- **Official 2v2 mode (Round 9+):** Tournaments evaluate both `1v1` and `2v2` (`--mode 2v2`, each team = 2 instances of the same bot). Each teammate has its own independent 80 APM budget. Shared Oil Derricks pay `+2.5` cr/s to EACH teammate (`+5.0` team total). Use `obs.ally_units`, `obs.ally_buildings`, `obs.team_pings` / `MapPing` to coordinate, and respect the 6-tile same-team production-building keep-out. Quick gate: `scripts/arena-worker.sh <bot_id> check2v2`.
