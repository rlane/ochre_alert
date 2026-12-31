# Ochre Alert — WASM Bridge ABI Specification (v2)

This document defines the **zero-copy, flat typed-array memory layout** shared between the Rust/WASM simulation (`crates/rts-wasm`, backed by `crates/rts-sim`) and the TypeScript frontend (`web/src/bridge/`).

All multi-byte values are **little-endian**. Every record consists exclusively of 32-bit words (`f32` / `u32`), guaranteeing **4-byte alignment**, **zero implicit struct padding**, and **zero per-frame JS object allocations**.

> **ABI v2 Compatibility:** All v1 record layouts (`SnapshotHeader`, `UnitRenderRecord`, `BuildingRenderRecord`, `ScrapRenderRecord`, `ProjectileRenderRecord`, `CommandRingHeader`, `CommandRecord`, terrain/FoW arrays) are preserved **byte-for-byte**. ABI v2 adds `PlayerHudBuffer` (`hud_ptr()`), `FxEventRecord` (`fx_events_ptr()`), `SimBridge::new_skirmish` / `start_skirmish`, and command opcodes `14..=23`.

---

## 1. Constants & Coordinate System

### ABI Version & Tick Rate
| Constant | Value | Description |
| :--- | :---: | :--- |
| `ABI_VERSION` | `3` | Checked in `SnapshotHeader[0]` |
| `SIM_TICK_HZ` | `20` | Fixed simulation step rate |
| `SIM_TICK_DT` | `0.05` | Seconds per simulation tick (`1 / 20`) |
| `DEFAULT_MAP_WIDTH` | `256` | Map width in tiles (`+X` axis) |
| `DEFAULT_MAP_HEIGHT` | `256` | Map height in tiles (`+Z` axis) |

### World Coordinate System (Right-Handed, Y-Up — Matches Three.js)
- **`+X`**: East (`0.0 .. map_width`, 1.0 = 1 tile).
- **`+Y`**: Up (terrain elevation + air altitude for Helicopters; `0.0` = water surface).
- **`+Z`**: South (`0.0 .. map_height`, 1.0 = 1 tile).
- **Heading (`hull_heading`, `turret_heading`)**: Radians in `[-π, π]`, defined as `atan2(dz, dx)`.

### Buffer Capacities (Default)
| Constant | Value | Record Stride | Buffer Size |
| :--- | :---: | :---: | :---: |
| `MAX_UNITS` | `4096` | 12 words (48 B) | 196,608 B |
| `MAX_BUILDINGS` | `1024` | 8 words (32 B) | 32,768 B |
| `MAX_SCRAP` | `2048` | 6 words (24 B) | 49,152 B |
| `MAX_PROJECTILES` | `2048` | 8 words (32 B) | 65,536 B |
| `MAX_FX_EVENTS` | `512` | 8 words (32 B) | 16,384 B |
| `MAX_SMOKE_CLOUDS` | `64` | 4 words (16 B) | 1,024 B |
| `COMMAND_RING_CAPACITY` | `1024` | 8 words (32 B) | 32,768 B |

---

## 2. Enums & Bitflags

### Unit Kind (`u8`)
`0=Engineer`, `1=Infantry`, `2=Tank`, `3=Helicopter`.

### Unit Status Flags (`u32`)
`0x0001=ALIVE`, `0x0002=MOVING`, `0x0004=SHOOTING`, `0x0008=FORTIFYING`, `0x0010=FORTIFIED`, `0x0020=STEALTH`, `0x0040=REVEALED`, `0x0080=GARRISONED`, `0x0100=SELECTED`, `0x0200=LOW_AMMO`, `0x0400=WORKING`, `0x0800=AUTO_REPAIR`, `0x1000=AUTO_SCRAP`, `0x2000=HOLD_FIRE` (Infantry ambush mode: suppresses auto-acquire; cleared immediately upon taking damage), `0x4000=LOF_BLOCKED` (ready weapon holding fire strictly due to friendly-fire corridor/splash safety), `0x8000=DOCKED` (Tank inside Factory or Helicopter inside Helipad for full-HP repair/reload; hidden & untargetable while preserving control groups), `0x00010000=SUPPRESSED` (set when unit suppression `>= 0.45`; visible on all FoW-visible friendly and enemy units).

### Building Kind (`u8`)
`0=Barracks (4x4)`, `1=Factory (5x5)`, `2=Helipad (4x4)`, `3=CivilianSmall (3x3)`, `4=CivilianLarge (5x4)`, `5=OilDerrick (4x4, neutral indestructible capturable)`, `6=CivilianBlock (6x6)`, `7=CivilianTower (8x8)`.

### Building Status Flags (`u16`, low 16 bits of word `[7]`)
`0x0001=ALIVE`, `0x0002=UNDER_CONSTRUCTION`, `0x0004=PRODUCING`, `0x0008=RELOADING_HELI`, `0x0010=RUINED`, `0x0020=SELECTED`, `0x0040=CAPTURING` (OilDerrick active capture progress), `0x0080=REPAIRING_UNIT` (Factory or Helipad actively repairing a docked vehicle inside).

### Terrain Cell Type (`u8`)
`0=Open`, `1=Road`, `2=Forest`, `3=Cliff`, `4=Water`, `5=Bridge`, `6=Crops`, `7=FlattenedCrops`.

### Projectile / Tracer Kind (`u8`)
`0=RifleTracer`, `1=HeliGunTracer`, `2=TankShell`, `3=Bazooka`, `4=HeliRocket`, `5=ArtilleryShell`, `6=SmokeShell`.

### Fog of War Cell Value (`u8`)
`0=Unexplored`, `1=Shroud`, `2=Visible`.

---

## 3. Outbound Render Snapshot Buffers

### 3.1 `SnapshotHeader` — 16 words (64 B)
| Word | Type | Field | Notes |
| :---: | :---: | :--- | :--- |
| `0` | `u32` | `abi_version` | `2` |
| `1` | `u32` | `tick` | Monotonic 20 Hz tick |
| `2` | `f32` | `sim_time_sec` | `tick * 0.05` |
| `3` | `f32` | `tick_dt_sec` | `0.05` |
| `4` | `u32` | `map_width` | Map width in tiles (`192`, `256`, `320`, or `384`) |
| `5` | `u32` | `map_height` | Map height in tiles (`192`, `256`, `320`, or `384`) |
| `6` | `u32` | `unit_count` | Active FoW-visible unit records |
| `7` | `u32` | `building_count` | Active visible/explored building records |
| `8` | `u32` | `scrap_count` | Active FoW-visible scrap records |
| `9` | `u32` | `projectile_count` | Active physical projectiles |
| `10..13` | `u32` | `max_units`, `max_buildings`, `max_scrap`, `max_projectiles` | Capacities |
| `14` | `f32` | `last_tick_ms` | Last tick wall time (ms) |
| `15` | `u32` | `sim_flags` | `bit 0`: parallel, `bit 1`: paused, `bit 3`: match_over |

### 3.2 `UnitRenderRecord` — 12 words (48 B)
`[0..2]=pos_x/y/z(f32)`, `[3..4]=vel_x/z(f32)`, `[5]=hull_heading(f32)`, `[6]=turret_heading(f32)`, `[7]=hp_ratio(f32)`, `[8]=entity_id(u32)`, `[9]=meta_packed(kind|team<<8|owner<<16|aux<<24)` (for `Helicopter`, `aux` = `rocket_count | passengers << HELI_AUX_PASSENGERS_SHIFT (5)`; for `Infantry`, `aux` = `fortify_progress_u8` `0..255`, ramping `0→255` during Fortify and `255→0` during Unfortify), `[10]=flags(u32)`, `[11]=hp_packed(hp_u16|max_hp_u16<<16)`.

### 3.3 `BuildingRenderRecord` — 8 words (32 B)
`[0..2]=pos_x/y/z(f32)`, `[3]=hp_ratio(f32)`, `[4]=build_progress(f32)`, `[5]=entity_id(u32)`, `[6]=meta_packed(kind|team<<8|owner<<16|aux<<24)`, `[7]=flags_size(flags_u16|fp_x_u4<<16|fp_z_u4<<20|look_u8<<24)`.
- `look` is the model of a civilian building, and `0` for all others: see `rts_sim::civilian::Look`.
- For production buildings (`Barracks=0`, `Factory=1`, `Helipad=2`): when completed (`BLDG_FLAG_UNDER_CONSTRUCTION == 0`), actively training (`BLDG_FLAG_PRODUCING = 0x0004` set), and visible to owner/ally/omniscient viewer (`viewer_team == NEUTRAL_ID || b.team == viewer_team`), `aux` (`meta_packed >>> 24`) encodes active front-of-queue production progress quantized to `0..=255` (`round(clamp(progress_sec / build_time_sec, 0, 1) * 255)`). When a completed friendly `Factory` or `Helipad` is servicing a docked vehicle inside (`BLDG_FLAG_REPAIRING_UNIT = 0x0080` and/or `BLDG_FLAG_RELOADING_HELI = 0x0008` set), word `[4]` (`build_progress`) encodes live service/repair progress (`0.0..=1.0`: Tank `hp/max_hp` on Factory; `min(hp/max_hp, reload_progress/4.0)` on Helipad), independent of simultaneous production progress in `aux`! For idle or enemy production buildings, `BLDG_FLAG_PRODUCING`, `BLDG_FLAG_RELOADING_HELI`, and `BLDG_FLAG_REPAIRING_UNIT` are cleared (`0`) and `aux = 0` so enemy production/repair state never leaks under FoW.
- For the civilian kinds (`3`, `4`, `6`, `7`), `aux` = visible `garrison_count` (`0..20`). In live `Visible` (non-FoW) tiles (or friendly), live occupant `team`, `owner`, and `garrison_count` are packed; in explored `Shroud` (FoW) tiles, the team's sticky last-seen `team`, `owner`, `garrison_count`, and `BLDG_FLAG_RUINED` state is packed without leaking live changes until re-scouted; in `Unexplored` tiles, `0` / `NEUTRAL_ID (255)`.
- For `OilDerrick` (`kind=5`), `hp_ratio = 1.0` (indestructible). When actively capturing and visible/owned (`BLDG_FLAG_CAPTURING = 0x0040` set), `build_progress = capture_progress (0.0..=1.0)` and `aux = capture_team (u8)`; when idle (or masked in Shroud), `BLDG_FLAG_CAPTURING = 0`, `build_progress = 1.0`, `aux = 255`.

### 3.4 `ScrapRenderRecord` — 6 words (24 B)
`[0..2]=pos_x/y/z(f32)`, `[3]=rotation(f32)`, `[4]=entity_id(u32)`, `[5]=value_packed(credits_u16|src_kind<<16|flags_u8<<24)`.

### 3.5 `ProjectileRenderRecord` — 8 words (32 B)
`[0..2]=pos_x/y/z(f32)`, `[3..5]=prev_x/y/z(f32)`, `[6]=meta_packed(kind|team<<8|flags_u16<<16)`, `[7]=age_sec(f32)`.

### 3.6 `PlayerHudBuffer` — 20 words (80 B, ABI v2; words `0..15` preserved byte-for-byte)
Pointer: `sim.hud_ptr()`.

| Word | Type | Field | Description |
| :---: | :---: | :--- | :--- |
| `0` | `u32` | `local_player_id` | Local player slot (`0..31`) |
| `1` | `u32` | `local_team_id` | Local team ID (`0..7`) |
| `2` | `f32` | `credits` | Live credit balance |
| `3` | `f32` | `income_per_sec` | Live passive income (`10.0` base + sub-linear `OilDerrick` bonus: `+3` 1v1, `+2` 2v2–4v4, `+1` 5v5+) |
| `4` | `u32` | `unit_count` | Player's weighted supply used (live + queued; Engineer=1, Infantry=1, Tank=3, Helicopter=4) |
| `5` | `u32` | `unit_cap` | Player's weighted supply cap (`120` for `<=4`/team, `100` for `5–8`/team, `90` for `>8`/team) |
| `6` | `u32` | `match_status` | `0=InProgress`, `1=Victory`, `2=Defeat`, `3=Draw` |
| `7` | `u32` | `winning_team` | Winning team ID (`255` if none) |
| `8` | `f32` | `engineer_respawn_sec` | Auto-respawn elapsed timer (`0.0` if inactive) |
| `9` | `u32` | `selected_building_id` | Currently selected production building ID (`0` if none) |
| `10` | `u32` | `selected_building_queue_len` | Queued unit count (`0..8`) |
| `11` | `f32` | `selected_building_progress` | Front queued unit build ratio (`0.0..1.0`) |
| `12` | `u32` | `selected_building_queue_packed0` | Queue slots `0..3` (`UnitKind` packed 1 byte each) |
| `13` | `u32` | `selected_building_queue_packed1` | Queue slots `4..7` (`UnitKind` packed 1 byte each) |
| `14` | `u32` | `fx_event_count` | Active FX events written for this tick (`0..max_fx_events`) |
| `15` | `u32` | `max_fx_events` | Capacity (`512`) |
| `16` | `f32` | `artillery_cooldown_sec` | Remaining Artillery Call cooldown in seconds (`0.0` when ready) |
| `17` | `u32` | `artillery_cost` | Artillery Call credit cost (`1000`) |
| `18` | `f32` | `smoke_cooldown_sec` | Remaining Smoke Barrage cooldown in seconds (`0.0` when ready) |
| `19` | `u32` | `smoke_cloud_count` | Active battlefield smoke cloud count (`0..=64`) |

### 3.7 `FxEventRecord` — 8 words (32 B, NEW in ABI v2)
Pointer: `sim.fx_events_ptr()`. Dense array of `hud[14]` one-shot FX events emitted on the latest tick (FoW-culled to `local_team_id`; high-priority collapses/impacts/deaths/launches are packed ahead of rifle tracers).

| Word | Type | Field | Description |
| :---: | :---: | :--- | :--- |
| `0..2` | `f32` | `pos_x, pos_y, pos_z` | Tracer/launch origin, explosion/collapse center, or unit death position |
| `3..5` | `f32` | `end_x, end_y, end_z` | `ShotTracer`: ray endpoint; `ImpactExplosion`: `(radius, 0, 0)`; `BuildingCollapse`: `(radius, fp_x, fp_z)`; `OrdnanceLaunch`: initial velocity `(vx, vy, vz)`; `UnitDeath`: `(hull_heading, 0, 0)` |
| `6` | `u32` | `meta_packed` | `fx_kind \| (sub_kind << 8) \| (team_id << 16) \| (extra << 24)` — see table below |
| `7` | `f32` | `scale_or_age` | Splash/collapse radius (tiles), tracer lifetime (`0.14` s), launch scale (`1.0`), or dead unit radius |

#### `fx_kind` Codes (100% Backwards-Compatible)
| `fx_kind` | Name | `sub_kind` (bits `8..15`) | `extra` (bits `24..31`) | Typical Use |
| :---: | :--- | :--- | :--- | :--- |
| `0` | `ShotTracer` | `ProjectileKind` (`0=RifleTracer`, `1=HeliGunTracer`) | `0` | Swept-ray tracer + rifle/autocannon muzzle flash & SFX |
| `1` | `ImpactExplosion` | `ProjectileKind` (`2=TankShell`, `3=Bazooka`, `4=HeliRocket`, `5=ArtilleryShell`, `6=SmokeShell`) | `0` | Fireball, shockwave, smoke, persistent ground scorch crater, explosion SFX (`6=SmokeShell` plays muffled smoke canister pop/hiss & puff with 0 damage/craters, `radius=7.0`) |
| `2` | `BuildingCollapse` | `ProjectileKind::TankShell` (`2`) | `BuildingKind` (`0..4`; `3=CivSmall`, `4=CivLarge`) | Large collapse blast, rubble pile (`fp_x × fp_z`), collapse rumble SFX |
| `3` | `OrdnanceLaunch` | `ProjectileKind` (`2=TankShell`, `3=Bazooka`, `4=HeliRocket`) | `0` | Cannon/bazooka/rocket directional muzzle flash, recoil kick, launch SFX |
| `4` | `UnitDeath` | `UnitKind` (`0=Eng`, `1=Inf`, `2=Tank`, `3=Heli`) | `0` | Vehicle/mid-air Heli death fireball & unit death SFX |
| `5` | `CreditPopup` | `source` (`0=ScrapSalvage`, `1=DerrickBounty`) | `player_id` (`0..31`) | Floating `+$200`/`+$325`/`+$250` credit popup (`end_x` and `scale_or_age` = `amount`; filtered to `viewer_team`) |
| `6` | `TacticalAlert` | `alert_kind` (`0=DerrickCaptured`, `1=EngineerRespawned`, `2=BuildingUnderAttack`, `3=UnitUnderAttack`) | `player_id` (`0..31`, or `255` team-wide) | Space jump-to-last-alert world coordinates (`pos_x/y/z`; filtered to `viewer_team`; under-attack throttled to 5s per player) |
| `7` | `ArtilleryFlare` | `0=Artillery`, `1=Smoke` | `player_id` (`0..31`) | Artillery Call / Smoke Barrage warning flare (`pos_x/y/z = target_pos (ground_y)`, `end_x = nominal_scatter_radius (11.25 or 27.0)`, `end_y = 15.0` for Artillery / `6.0` for Smoke, `end_z = 1.0` if Visible else `0.0`, `scale_or_age = end_y`; emitted to calling team unconditionally AND to any other team with live `FOW_VISIBLE (2)` at target) |
| `8` | `MapPing` | `MapPingKind` (`0=Attack`, `1=Defend`, `2=Scrap`, `3=Repair`) | `player_id` (`0..31`) | Team-only tactical map ping (`pos_x/y/z = clamped ground pos`, `scale_or_age = 1.0`; emitted strictly for `ev.team == viewer_team` or a viewer without a team — NEVER leaks enemy pings!) |
| `9` | `Noise` | `ProjectileKind` | `255` | Enemy gunfire that `local_team_id` hears but does not see (`pos_x/z` = the shooter's position; `team_id = 255`) |

### 3.7b Live Smoke Cloud Buffer — `MAX_SMOKE_CLOUDS = 64` × 4 `f32` words (16 B each)
Pointer: `sim.smoke_clouds_ptr()`. Dense array of `hud[19]` (`smoke_cloud_count`) active smoke clouds (`remaining_sec > 0`):
`[0]=pos_x (f32)`, `[1]=pos_z (f32)`, `[2]=radius (f32, 7.0)`, `[3]=remaining_sec (f32, 25.0 -> 0.0)`.

### 3.8 Terrain, River SDF & Fog of War Arrays
Row-major (`z * map_width + x`):
- `terrain_heights` (`Float32Array`, `sim.terrain_heights_ptr()`)
- `terrain_types` (`Uint8Array`, `sim.terrain_types_ptr()`). Changes during a match where tanks flatten crops, once the viewer's team sees it. Double-buffered like the snapshots, so the pointer changes with each tick.
- `river_sdf` (`Float32Array`, `sim.river_sdf_ptr()`, length `sim.river_sdf_len()`; `< 0` inside river, `0` shoreline, `> 0` on land)
- `fow_grid` (`Uint8Array`, `sim.fow_grid_ptr()`)

### 3.9 Vector/SDF Map Features (`sim.map_features_json()`)
JSON (`snake_case`, `schema_version: 1`) describing smooth curved rivers (`points: [{x, z, half_width}]`), oriented vector roads (`Highway | UrbanStreet | DirtTrack | BrickStreet`, `width`, `points: [[x, z], ...]`, `crosswalks`), multi-road paved junction hubs (`junctions: [{x, z, radius, arms: [{angle_rad, half_width, kind}]}]`, `>= 3` CCW-sorted arms, excluding bridges), oriented 3D bridges (`x0, z0, x1, z1, width, deck_height, ramp_len, screen_angle_deg`), urban plazas (`x, z, half_x, half_z, angle_rad`), sculpted cliffs (`x, z, rx, rz, angle_rad, top_height, ramp_angle_rad`), `forest_species` (`"Pine" | "Broadleaf" | "Mixed"`), and three keys that are left out if empty: `fields` (`kind: "grain" | "corn"`, `x, z, half_x, half_z, angle_rad`, for drawing crop rows), `round_squares` (`x, z, radius`, brick village squares) and `fountains` (`[x, z]`). The last two are visual only.

---

## 4. Inbound Command Ring Buffer (Main Thread → Simulation)

### 4.1 `CommandRingHeader` — 4 words (16 B)
`[0]=write_idx`, `[1]=read_idx`, `[2]=capacity(1024)`, `[3]=stride_words(8)`.

### 4.2 `CommandRecord` — 8 words (32 B)
`[0]=cmd_type`, `[1]=player_id|(team_id<<8)|(cmd_flags_u16<<16)`, `[2]=target_entity_id`, `[3]=param0`, `[4..7]=arg0..arg3(f32)`.

### Command Type Enum (`cmd_type`)
| Value | Name | Payload Usage |
| :---: | :--- | :--- |
| `0` | `Noop` | Ignored |
| `1` | `Move` | `arg0=x, arg1=z, arg2=facing_rad, arg3=spacing` (`CMD_FLAG_FORMATION` reversed-axis player drag `(x0,z0)->(x1,z1)`: `x=x0, z=z0, facing_rad=atan2(z1-z0, x1-x0), spacing=-max(0.1, hypot(x1-x0, z1-z0))` -> short drag `<=4` tiles spreads 8 abreast at `2.70x` lateral/row spacing, long drag `>=22` tiles narrows continuously to single-file column at `1.0x` spacing; positive `spacing` preserves explicit span-based formation layouts). Unified move: fires while moving with moving-accuracy spread penalty. |
| `2` | *(Legacy alias → `Move`)* | Maps directly to `Move` (Attack-Move removed; all moves fire while moving). |
| `3` | `Stop` | Stops selected units |
| `4` | `ToggleFortify` | `param0=0`: toggle; `param0=1`: explicit Fortify (`[F]`); `param0=2`: explicit Unfortify (`[U]`) |
| `5` | `SelectBox` | `arg0=min_x, arg1=min_z, arg2=max_x, arg3=max_z` |
| `6` | `SelectEntity` | `target_entity_id` (selects unit or building) |
| `7` | `ClearSelection` | Clears unit & building selection |
| `8` | `BuildStructure` | `target_entity_id=engineer_id(0=first selected), param0=building_kind, arg0=x, arg1=z` |
| `9` | `QueueUnit` | `target_entity_id=building_id(0=selected), param0=unit_kind` |
| `10` | `ReturnToHelipad` | `target_entity_id=helipad_id(0=nearest friendly)` |
| `11` | `SetCameraBounds` | `arg0=min_x, arg1=min_z, arg2=max_x, arg3=max_z` |
| `12` | `SetSimPaused` | `param0=1` pause, `0` resume |
| `14` | `AttackEntity` | `target_entity_id` (selected units focus target) |
| `15` | `Garrison` | `target_entity_id=civilian_building_id` |
| `16` | `Ungarrison` | `target_entity_id=civilian_building_id` |
| `17` | `RepairOrAssist` | `target_entity_id=building_id` (selected Engineers repair/assist friendly structures OR capture neutral/enemy `OilDerrick`) |
| `18` | `CollectScrap` | `target_entity_id=scrap_id` (or `0` with `arg0=x, arg1=z, arg2=radius` for area-collect) |
| `19` | `SetEngineerAuto` | `param0=bit0:auto_repair \| bit1:auto_reclaim, arg0=cx, arg1=cz, arg2=radius` |
| `20` | `CancelQueue` | `target_entity_id=building_id(0=selected), param0=slot` |
| `21` | `SetRally` | `target_entity_id=building_id(0=selected), arg0=x, arg1=z` |
| `22` | `StartSkirmish` | `param0=seed, target_entity_id=player_count \| (team_count << 8)` |
| `23` | `SelectBuilding` | `target_entity_id=building_id` (`CMD_FLAG_SHIFT_QUEUE` / `CMD_FLAG_ADDITIVE` toggles multi-building selection) |
| `24` | `HoldFire` | `param0=0`: group-sync toggle; `param0=1`: explicit Hold-Fire ON; `param0=2`: explicit Hold-Fire OFF (applies to selected Infantry, or owned garrisoned Infantry if a Civilian Building is selected) |
| `25` | `RepairUnit` | `target_entity_id=tank_unit_id` (selected Engineers field-repair friendly Tank at `28 HP/s` solo, capped strictly at `50%` HP) |
| `26` | `RepairAtBuilding` | `target_entity_id=building_id` (`0` = nearest free Factory for Tanks / Helipad for Helicopters; units enter building one at a time and repair to `100%` HP) |
| `27` | `EjectDocked` | `target_entity_id=building_id` (`0` = selected building; immediately ejects docked Tank/Helicopter from Factory/Helipad at current HP) |
| `28` | `ArtilleryCall` | `arg0=target_x, arg1=target_z` (costs `$1,000`, `60s` per-player cooldown, requires Explored `>=1` FoW; `15.0s` total call-to-first-impact with `0.75s` shell flight then `6` shells every `0.5s` with `11.25`-tile Visible / `27.0`-tile Shroud scatter) |
| `29` | `SmokeCall` | `arg0=target_x, arg1=target_z` (costs `$500`, `30s` per-player cooldown, requires Explored `>=1` FoW; `6.0s` total call-to-first-impact with `0.75s` shell flight then `4` smoke shells every `0.5s` with `11.25`-tile Visible / `27.0`-tile Shroud scatter; spawns 0-damage `7.0`-tile smoke clouds lasting `25.0s` that block FoW sight lines and clamp smoke visibility/combat to `3.5` tiles) |
| `30` | `MapPing` | `param0=ping_kind` (`0=Attack`, `1=Defend`, `2=Scrap`, `3=Repair`), `arg0=x, arg1=z` (clamped to map bounds, rate-limited 1 per `40` ticks [`2.0s`] per player, retained `300` ticks [`15.0s`], max `32`/team; emits `FX_KIND_MAP_PING = 8` strictly to teammates) |
| `31` | `LoadTransport` | `target_entity_id=unit_id` (selected Infantry and Engineers board selected Helicopters; the target is one more unit or `0`, and if it is a Helicopter, only that one takes passengers) |
| `32` | `UnloadTransport` | `param0=here`, `arg0=x, arg1=z` (selected Helicopters land there, or with `param0=1` where they are, and let everyone out) |

### Command Flags (`cmd_flags_u16`, upper 16 bits of word `[1]`)
`0x0001=SHIFT_QUEUE`, `0x0002=ADDITIVE`, `0x0004=SUBTRACTIVE`, `0x0008=FORMATION`.

---

## 5. `rts-wasm` Exported API (`SimBridge`)

```ts
const benchmark = new SimBridge(seed: number, unitCount: number);
const skirmish = SimBridge.new_skirmish(seed: number, playerCount: number, teamCount: number);
const customSkirmish = SimBridge.new_skirmish_with_bots(seed: number, playerCount: number, teamCount: number, botProfilesJson: string);
const sizedSkirmish = SimBridge.new_skirmish_with_bots_sized(seed: number, playerCount: number, teamCount: number, mapWidth: number, mapHeight: number, botProfilesJson: string, mapId?: string); // Supports 192×192 (Small), 256×256 (Medium), 320×320 (Large), 384×384 (Huge)
const configuredSkirmish = SimBridge.new_skirmish_with_bots_configured(seed: number, playerCount: number, teamCount: number, mapWidth: number, mapHeight: number, botProfilesJson: string, aiDifficulty: number, mapId?: string, layout?: Uint8Array); // aiDifficulty: 0=Easy (0.70x), 1=Normal (1.00x), 2=Hard (1.30x), 3=Brutal (1.60x AI base income)
const mpMap = SimBridge.new_multiplayer_map(seed: number, mapWidth: number, mapHeight: number, teamCount: number, mapId?: string, layout?: Uint8Array);
sim.start_skirmish(seed: number, playerCount: number, teamCount: number): void;
sim.start_skirmish_with_bots(seed: number, playerCount: number, teamCount: number, botProfilesJson: string): void;
sim.start_skirmish_with_bots_sized(seed: number, playerCount: number, teamCount: number, mapWidth: number, mapHeight: number, botProfilesJson: string, mapId?: string): void;
sim.start_skirmish_with_bots_configured(seed: number, playerCount: number, teamCount: number, mapWidth: number, mapHeight: number, botProfilesJson: string, aiDifficulty: number, mapId?: string, layout?: Uint8Array): void;
sim.init_multiplayer_map(seed: number, mapWidth: number, mapHeight: number, teamCount: number, mapId?: string, layout?: Uint8Array): void; // Rebuilds terrain (`heights`, `cells`, `river_sdf`) & `MapFeatures` from a `MatchStart`, disables offline AI, and pauses local stepping
generate_map_layout(mapId: string, seed: number, teamCount: number, size: number): Uint8Array; // Encoded `MapLayout` of a seed (0 = standard). Pass it as `layout` above; without one the bridge makes its own
map_generator_version(): number;           // `GENERATOR_VERSION`, part of map codes
ai_catalog_json(): string;                 // Also static SimBridge.ai_catalog_json(): 8-bot JSON catalog [{id, display_name, tagline, elo, round5_elo, tournament_round}] ordered by Round 6 standings (default "neon_high")
build_git_commit(): string;                // Also static SimBridge.build_git_commit(): embedded `OA_GIT_COMMIT` build hash (empty string if unset)
sim.active_bot_profiles_json(): string;    // Active AI roster JSON [{player_id, team_id, profile_id, display_name}]
sim.take_bot_thoughts_json(): string;      // What the bots thought since the last call: JSON [{playerId, teamId, name, tick, isShift, text}], or "" if nothing

// Stepped playtest, scenario, checkpoint (.oastate), bug report (.oabug.json), selection, and pathing/motion telemetry exports
sim.load_scenario(name: string): void;     // opening_build | bridge_pathing | infantry_bridge | forest_garrison_ambush | heli_reload_micro | strategic_zoom_32p | combat_ui_stress | oil_derrick_capture
sim.load_checkpoint(bytes: Uint8Array): void;
sim.save_checkpoint(): Uint8Array;
sim.export_recording(): Uint8Array;                         // Skirmish so far for `0x0C SkirmishReplay` (setup, commands, selections, final state hash); empty after cheats, for other kinds of match, and below 1 minute
sim.export_bug_report_json(clientMetaJson: string): string; // Self-contained `.oabug.json` v1 bundle (initial setup, unbounded tick-0 command & selection log, base64 `.oastate` snapshot, `git_commit`, `client_meta`)
sim.export_bug_report_with_details_json(description: string, screenshotPngB64: string, clientMetaJson: string): string; // Full `.oabug.json` v1 bundle attaching user `description`, live canvas `screenshot_png_b64` (raw base64 or `data:image/png;base64,...`), `OA_GIT_COMMIT`, unbounded tick-0 replay log, `.oastate` snapshot, and `client_meta`
sim.load_bug_report_state(json: string): void;              // Restores reported `.oastate` snapshot immediately (backwards-compatible with legacy bundles)
sim.replay_bug_report_json(json: string): number;           // Replays recorded selections & commands deterministically from initial state to `bundle.tick`; returns reached tick
sim.set_paused(paused: boolean): void;
sim.is_paused(): boolean;
sim.step_ticks(count: number): void;       // Steps exact 20 Hz ticks even when paused
sim.reset_motion_metrics(): void;          // Resets continuous motion telemetry window
sim.select_entity_ids(ids: Uint32Array): number; // Atomic entity-ID unit selection (control groups)
sim.select_building_ids(ids: Uint32Array): number; // Atomic entity-ID multi-building selection (control groups)
sim.preview_formation_slots(x0: number, z0: number, x1: number, z1: number): Float32Array; // Exact reversed-axis multi-row, radius-aware, terrain-snapped `[x, z, ...]` preview slots for currently selected units (short drag -> 8 abreast at 2.70x, long drag -> single-file column, facing `start -> end`)
sim.placement_problem(gx: number, gz: number, kind: number, teamId: number, knownBuildings?: Float32Array): string | undefined; // Why a building cannot stand there, or undefined if it can. The rule is in crates/rts-sim/src/placement_rule.rs. knownBuildings ([kind, team, x, z] each) replaces the buildings of this simulation; multiplayer uses that
sim.selected_order_chains_json(): string;  // JSON Array<{ unit_id, x, z, waypoints: Array<{ kind, x, z }> }> of full queued Shift+RMB order chains for all selected local-player units (resolving entity-target orders to current `(x, z)`)
sim.selected_spotting_info_json(unitIds: Uint32Array, buildingIds: Uint32Array): string; // JSON { tick, shooters, spotters, radio_links, packets } of live team-scoped spotting telemetry for the selected entities (local-sim only)
sim.allow_cheats(): void;                  // Until another match replaces this one
sim.cheats_allowed(): boolean;
sim.run_console_command(input: string): string; // Runs a cheat (crates/rts-sim/src/console.rs) and returns what to print. Throws the reason if it is refused
sim.game_vars_json(): string;              // All game variables, nested as in crates/rts-sim/src/game_vars.toml
sim.pathing_telemetry_json(): string;      // JSON PathingTelemetry metrics (incl. footprint_* & motion metrics)

sim.tick(): void;
sim.step_elapsed_ms(elapsedMs: number, maxSteps: number): number;
sim.set_last_tick_ms(ms: number): void;

sim.front_buffer_index(): number;
sim.snapshot_header_ptr(): number;
sim.units_ptr(): number;
sim.buildings_ptr(): number;
sim.scrap_ptr(): number;
sim.projectiles_ptr(): number;
sim.hud_ptr(): number;                // NEW in ABI v2 (20 words / 80 B)
sim.fx_events_ptr(): number;          // NEW in ABI v2 (512 * 8 words)
sim.smoke_clouds_ptr(): number;       // NEW in ABI v2 (64 * 4 f32 words)
sim.terrain_heights_ptr(): number;
sim.terrain_types_ptr(): number;
sim.river_sdf_ptr(): number;          // Float32Array (map_width * map_height)
sim.river_sdf_len(): number;
sim.map_features_json(): string;      // JSON MapFeatures (rivers, 0°/±45°/90° roads & bridges, plazas, cliffs, forests, rocks)
sim.fow_grid_ptr(): number;
sim.command_ring_header_ptr(): number;
sim.command_ring_data_ptr(): number;
sim.player_supply_used(playerId: number): number; // Weighted supply used (live + queued)
sim.player_unit_cap(playerId: number): number;    // Weighted supply cap
sim.player_income_per_sec(playerId: number): number; // Live passive income/sec (difficulty-scaled base for AI + Oil Derrick bonus)

sim.abi_version(): number;            // 2
sim.parallel_enabled(): boolean;

// Unified OASV v1 Save/Load & Offline Skirmish Rewind
sim.is_skirmish(): boolean;
sim.can_rewind(): boolean;
sim.save_game(uiStateJson: string): Uint8Array;              // Returns compressed OASV v1 blob
sim.load_game(bytes: Uint8Array): string;                    // Returns JSON { uiStateJson, simUiSync }
sim.rewind_ticks(ticksBack: number, pauseAfter: boolean): string; // Returns simUiSync JSON
```
