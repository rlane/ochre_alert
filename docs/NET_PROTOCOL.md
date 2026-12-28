# Ochre Alert — Binary Network Protocol Specification (v1)

This document defines the authoritative multiplayer binary wire protocol implemented in `crates/rts-proto` and served by `crates/rts-server` over WebSockets (and cleanly portable to WebTransport/WebRTC DataChannels).

All multi-byte integers and floats are **little-endian** (matching x86_64, ARM64, `wasm32`, and JavaScript `DataView(..., true)`).

---

## 1. Framing & Versioning

- **Transport:** Binary WebSocket messages (RFC 6455 opcode `0x02`) served over **TLS (`wss://`) by default** via `rustls`/`tokio-rustls` (`rts-server serve --tls-cert <cert.pem> --tls-key <key.pem>`). Plain unencrypted `ws://` requires an explicit `--no-tls` opt-out for local development or automated tests. Each WebSocket binary frame contains **exactly one** protocol packet.
- **Stream / Replay Framing:** When written to files or byte streams (e.g., Zstd replays), packets are prefixed with a `u32` LE byte length.
- **Packet Envelope:**
  - Byte `0`: `opcode: u8`
    - `0x01 ..= 0x7F`: Client → Server (`ClientMessage`)
    - `0x81 ..= 0xFF`: Server → Client (`ServerMessage`)
  - Bytes `1 .. N`: Opcode-specific payload.
- **Constants:**
  - `PROTOCOL_VERSION: u16 = 6`
  - `DEFAULT_TICK_HZ: u16 = 20` (`50 ms` per tick)
  - `MAX_PLAYERS: u8 = 32`
  - `OMNISCIENT_TEAM: u8 = 255`
  - `AUTO_TEAM: u8 = 255`
  - `NO_PLAYER: u8 = 255`

### Common Primitive Encodings
- `bool`: `u8` (`0 = false`, `1 = true`).
- `String` (short): `len: u8` (max 64 bytes) followed by `len` UTF-8 bytes.
- `String` (message): `len: u16` (max 1024 bytes) followed by `len` UTF-8 bytes.
- `Vec<T>` (short, `u8` count): `count: u8` followed by `count` items.
- `Vec<T>` (standard, `u16` count): `count: u16` followed by `count` items.
- `Vec<u8>` (byte blob): `len: u32` followed by `len` bytes.

---

## 2. Quantization Math

| Quantity | Wire Type | Formula (`encode`) | Formula (`decode`) | Range & Precision |
| :--- | :---: | :--- | :--- | :--- |
| World `x`, `z` | `u16` | `floor(clamp(v, 0.0, 1023.984) * 64.0)` | `q / 64.0` | `[0, 1023.984]` tiles, `0.0156` tile (tile-boundary preserving) |
| World `y` (height) | `i16` | `round(clamp(v, -512.0, 511.984) * 64.0)` | `q / 64.0` | `[-512, 511.984]` tiles, `0.0156` tile |
| Unit velocity `vx`, `vz` | `i8` | `round(clamp(v, -15.875, 15.875) * 8.0)` | `q / 8.0` | `[-15.875, 15.875]` tiles/s, `0.125` |
| Ballistic velocity `vx,vy,vz` | `i16` | `round(clamp(v, -512.0, 511.984) * 64.0)` | `q / 64.0` | `[-512, 511.984]` tiles/s, `0.0156` |
| Heading / Rotation (rad) | `u8` | `round(rem_euclid(rad, 2π) / 2π * 256) & 0xFF` | `q * (2π / 256.0)` | `[0, 2π)`, `0.0245 rad` (`~1.4°`) |
| Normalized ratio (`0..1`) | `u8` | `round(clamp(r, 0.0, 1.0) * 255.0)` | `q / 255.0` | `[0.0, 1.0]`, `0.39%` |
| Hit Points (`hp`, `max_hp`) | `u16` | `round(clamp(hp, 0.0, 65535.0))` | `q as f32` | `[0, 65535]`, exact integer |
| Zoom level | `u16` | `round(clamp(z, 0.0, 1023.984) * 64.0)` | `q / 64.0` | `[0, 1023.984]` |

---

## 3. Fog of War Wire Encodings

Per-tile FoW state values match `docs/WASM_BRIDGE_ABI.md`:
- `0` = `Unexplored`
- `1` = `Shroud` (explored, no live vision)
- `2` = `Visible` (live shared team vision)

### 3.1 Full Grid RLE (`encode_fow_rle` / `decode_fow_rle`)
Used in `FullBaselineSnapshot` to compress `map_width * map_height` bytes (e.g., 65,536 bytes for 256×256) down to ~16 B – 3 KB.

Stream of runs until `map_width * map_height` cells are decoded:
- Read `header: u8`:
  - `state = (header >> 6) & 0x03` (`0`, `1`, or `2`)
  - `extended = (header & 0x20) != 0`
  - If `!extended`: `run_len = (header & 0x1F) + 1` (`1 ..= 32` cells in **1 byte**)
  - If `extended`: read `lo: u8`; `run_len = (((header & 0x1F) << 8) | lo) + 1` (`1 ..= 8192` cells in **2 bytes**)

### 3.2 Incremental Patch (`FowPatchRun`)
Used in `DeltaSnapshot` to send only cells whose FoW state changed since `base_tick`:
- `start_idx: u32` (row-major tile index `z * map_width + x`)
- `len: u16` (contiguous run length `>= 1`)
- `state: u8` (`0`, `1`, or `2`)
Total: **7 bytes per changed run**.

---

## 4. Client → Server Messages (`0x03 ..= 0x0C`)

Opcodes `0x01`, `0x02` and `0x81` belonged to an older binary lobby and are not used. Lobbies use `LobbyJson` (`0x0B` / `0x8A`).

### `0x03 PlayerCommand`
Authoritative gameplay order. The server validates entity ownership, credits, unit caps, and terrain before applying to `rts-sim::World`.
| Field | Type | Description |
| :--- | :---: | :--- |
| `client_seq` | `u32` | Client-monotonic command sequence number |
| `flags` | `u8` | Bit 0 (`0x01`): `NET_CMD_FLAG_SHIFT_QUEUE` |
| `cmd_opcode` | `u8` | Sub-opcode (`0x01..=0x1A`) |
| `cmd_payload` | varies | Sub-opcode payload below |

#### `NetCommand` Sub-Opcodes
Defined in the table of `crates/rts-proto/src/command.rs`. The client writes them in `web/src/net/commandWire.ts`, and `wireGolden.test.ts` checks that the two agree. `web/src/bridge/gameCommand.ts` says how to add a command.

| Opcode | Name | Payload Fields |
| :---: | :--- | :--- |
| `0x01` | `Move` | `unit_ids: Vec<u32>` (`u16` len), `x: f32`, `z: f32` (unified fire-while-moving with moving-accuracy spread) |
| `0x02` | `FormationMove` | `unit_ids: Vec<u32>`, `x: f32`, `z: f32`, `facing_rad: f32`, `spacing: f32` (unified fire-while-moving) |
| `0x03` | *(Reserved / Legacy Move alias)* | Decoded identically to `0x01 Move` for backwards compatibility with older replays |
| `0x04` | `AttackEntity` | `unit_ids: Vec<u32>`, `target_entity_id: u32` |
| `0x05` | `Stop` | `unit_ids: Vec<u32>` |
| `0x06` | `Fortify` | `unit_ids: Vec<u32>`, `mode: u8` (`0=Toggle`, `1=Fortify [F]`, `2=Unfortify [U]`) |
| `0x07` | `Garrison` | `unit_ids: Vec<u32>`, `building_id: u32` |
| `0x08` | `Ungarrison` | `building_id: u32` |
| `0x09` | `BuildOrder` | `engineer_id: u32`, `building_kind: u8`, `x: f32`, `z: f32` |
| `0x0A` | `RepairOrAssist` | `engineer_ids: Vec<u32>`, `building_id: u32` |
| `0x0B` | `CollectScrap` | `engineer_ids: Vec<u32>`, `scrap_id: u32` (`0`=nearest to `(x,z)`), `x: f32`, `z: f32` |
| `0x0C` | `ToggleAutoRepair` | `engineer_ids: Vec<u32>`, `enabled: bool` |
| `0x0D` | `ToggleAreaCollect` | `engineer_ids: Vec<u32>`, `enabled: bool`, `center_x: f32`, `center_z: f32`, `radius: f32` |
| `0x0E` | `HelipadReload` | `unit_ids: Vec<u32>`, `helipad_id: u32` (`0`=nearest friendly Helipad) |
| `0x0F` | `QueueUnit` | `building_id: u32`, `unit_kind: u8`, `count: u8` (`1..=16`) |
| `0x10` | `CancelQueue` | `building_id: u32`, `slot_index: u8` (`>= 8`: the building itself, if unfinished) |
| `0x11` | `CancelBuilding` | `building_id: u32` |
| `0x12` | `SetRally` | `building_id: u32`, `x: f32`, `z: f32`, `target_entity_id: u32` (`0` if world point) |
| `0x13` | `HoldFire` | `unit_ids: Vec<u32>`, `mode: u8` (`0=Toggle`, `1=Enable`, `2=Disable`; ABI `CommandType::HoldFire = 24`) |
| `0x14` | `RepairUnit` | `engineer_ids: Vec<u32>`, `target_unit_id: u32` (Engineer field-repairs friendly Tank up to 50% HP; ABI `CommandType::RepairUnit = 25`) |
| `0x15` | `RepairAtBuilding` | `unit_ids: Vec<u32>`, `building_id: u32` (`0` = nearest free Factory for Tanks / Helipad for Helicopters; docks for 100% HP repair/reload; ABI `CommandType::RepairAtBuilding = 26`) |
| `0x16` | `EjectDocked` | `building_id: u32` (immediately ejects docked Tank/Helicopter from Factory/Helipad at current HP; ABI `CommandType::EjectDocked = 27`) |
| `0x17` | `ArtilleryCall` | `x: f32`, `z: f32` (calls $1,000 off-map artillery barrage at `(x, z)` with 60s per-player cooldown; ABI `CommandType::ArtilleryCall = 28`) |
| `0x18` | `SmokeCall` | `x: f32`, `z: f32` (calls $500 off-map smoke barrage at `(x, z)` with 30s per-player cooldown; ABI `CommandType::SmokeCall = 29`) |
| `0x19` | `LoadTransport` | `unit_ids: Vec<u32>`, `target_id: u32` (Infantry and Engineers board the Helicopters; `target_id` is one more unit or `0`, and if it is a Helicopter, only that one takes passengers; ABI `CommandType::LoadTransport = 31`) |
| `0x1A` | `UnloadTransport` | `unit_ids: Vec<u32>`, `here: bool`, `x: f32`, `z: f32` (Helicopters land near `(x, z)`, or with `here` where they are, and let everyone out; ABI `CommandType::UnloadTransport = 32`) |

### `0x04 TeamPing`
Sent by human players to alert teammates and allied AI bots. In addition to immediately broadcasting `0x85 TeamPingBroadcast` to connected teammates (and omniscient/matching-team spectators), `rts-server` injects `ping_kind` `0..=3` into the authoritative `World` (`World::push_map_ping`) so allied AI bots observe and respond to human map pings.
| Field | Type | Description |
| :--- | :---: | :--- |
| `ping_kind` | `u8` | `0=Attack`, `1=Defend`, `2=ScrapHere`, `3=NeedRepair`, `4=Alert` |
| `x` | `u16` | Quantized world X |
| `z` | `u16` | Quantized world Z |

### `0x05 TeamDrawStroke`
| Field | Type | Description |
| :--- | :---: | :--- |
| `stroke_id` | `u32` | Client-generated stroke identifier |
| `points` | `Vec<(u16, u16)>` | `u8` count (max 64) of quantized `(x, z)` polyline vertices |

### `0x06 CameraInterest`
Sent periodically (~5–10 Hz when camera moves) to drive server interest/priority tiering.
| Field | Type | Description |
| :--- | :---: | :--- |
| `min_x`, `min_z`, `max_x`, `max_z` | `u16 × 4` | Quantized visible world frustum AABB |
| `zoom_level` | `u16` | Quantized camera altitude/zoom |

### `0x07 SnapshotAck`
| Field | Type | Description |
| :--- | :---: | :--- |
| `ack_tick` | `u32` | Highest snapshot tick received and applied by client |

### `0x08 Ping`
| Field | Type | Description |
| :--- | :---: | :--- |
| `client_time_ms` | `u64` | Client monotonic millisecond timestamp |

### `0x09 Pong`
| Field | Type | Description |
| :--- | :---: | :--- |
| `server_time_ms` | `u64` | Echoed timestamp from Server `0x89 Ping` |

### `0x0A SetSpectatorView`
Only valid for spectators; immediately triggers a fresh `FullBaselineSnapshot` for the selected view.
| Field | Type | Description |
| :--- | :---: | :--- |
| `team_id` | `u8` | `255` (`OMNISCIENT_TEAM`) or `0..=31` to watch a specific team's FoW |

### `0x0B ClientLobbyJson`
UTF-8 JSON control frame for the multi-match Host/Join lobby directory & room protocol (`crates/rts-proto/src/lobby_json.rs`). High-frequency gameplay frames (`0x03..0x0A`, `0x82..0x89`) remain 100% compact binary.
| Field | Type | Description |
| :--- | :---: | :--- |
| `json` | `ByteBlob` | `u32` LE byte length (`<= 65536`) + UTF-8 JSON object with `"type"` discriminator |

Supported `"type"` values:
- `"list_lobbies"`: `{}` — requests an immediate `lobby_list` directory snapshot.
- `"create_match"`: `{ "match_name", "max_players" (2..=32), "commander_name", "map_seed"?, "team_count"?, "map_type"?, "map_size"?, "ai_difficulty"? }` — creates an open match lobby (host placed in slot `0`, remaining slots default to `{"kind":"bot","profile":"neon_high"}`). `map_size` accepts `"small"` (`192×192`), `"medium"` (`256×256`), `"large"` (`320×320`), or `"huge"` (`384×384`); when omitted, auto-defaults by `max_players` (`<=2` → `"small"`, `3..=8` → `"medium"`, `9..=16` → `"large"`, `17..=32` → `"huge"`). `ai_difficulty` accepts `0..=3` (`0=Easy 70%`, `1=Normal 100%` default, `2=Hard 130%`, `3=Brutal 160%`, clamped to `0..=3`). Rejected with `lobby_error` (`"server_full"`) if active lobbies + running matches `>= --max-matches`.
- `"join_lobby"`: `{ "match_id", "commander_name" }` — joins an open lobby; auto-assigns first `unoccupied` slot, else first `bot` slot, else `spectators`.
- `"leave_lobby"`: `{}` — leaves the current open lobby (transfers host to next connected human, or closes & reclaims the match if 0 humans remain).
- `"update_lobby_settings"`: `{ "map_seed"?, "team_count"?, "map_type"?, "map_size"?, "match_name"?, "ai_difficulty"? }` — host-only; recomputes balanced contiguous slot `team_id` blocks whenever `team_count` changes, updates `(map_width, map_height)` whenever `map_size` changes, and clamps `ai_difficulty` to `0..=3`.
- `"assign_slot"`: `{ "slot_index", "occupant": { "kind": "human", "client_id" } | { "kind": "bot", "profile" } | { "kind": "unoccupied" } }` — host-only; if chosen human is already in `old_slot`, swaps `slot_index` and `old_slot`; otherwise moves any displaced human to `spectators`.
- `"take_slot"`: `{ "slot_index" }` — any human in lobby; swaps caller into an `unoccupied` or `bot`-occupied slot (never kicks another human).
- `"spectate"`: `{}` — moves caller out of their slot (setting old slot to `"unoccupied"`) into `spectators`.
- `"start_match"`: `{}` — host-only; spawns authoritative `World` using only non-`"unoccupied"` slots (preserving exact `team_id`, per-slot `BotProfile`, and `ai_difficulty` base-income multiplier for AI slots while keeping human slots at `10.0 cr/s`), sends `0x8A match_session` + binary `0x82 MatchStart` + `0x83 FullBaselineSnapshot` to all players and spectators in that lobby, and ticks the match concurrently.
- `"rejoin_match"`: `{ "match_id", "reconnect_token" (base-10 u64 string), "commander_name"? }` — validates that `match_id` is an active, non-ended match and `reconnect_token` matches a human player or spectator slot. Cleanly supersedes any lingering half-open socket for that token, cancels any active empty-match grace timer, re-sends `0x8A match_session` + `0x82 MatchStart` + FoW-accurate `0x83 FullBaselineSnapshot`, and resumes `0x84 DeltaSnapshot` streaming. Responds with `lobby_error` (`"rejoin_failed"`) if invalid, expired, or ended.

### `0x0C SkirmishReplay`
A skirmish that the player finished or left. The client sends it on a connection of its own, right after `server_info`, unless "Share replays" is off.
| Field | Type | Description |
| :--- | :---: | :--- |
| `recording` | `ByteBlob` | `SkirmishRecording` (`crates/rts-skirmish/src/recording.rs`), at most 4 MiB |

A recording holds the settings of the match, the player's commands and selections with their ticks, and `World::state_hash` at the end, but no other game state. So the server doesn't have to believe anything: it simulates the match again and saves what it sees. It refuses recordings

- that are malformed, shorter than 1 minute or longer than 2 hours, or without commands;
- with settings, bots or plans that don't exist, or commands that players can't give in a skirmish;
- whose match ends in another state when it is simulated again;
- that it got before (it remembers the last 1024), while another one from the same connection is waiting, or while 8 are waiting.

It answers with `skirmish_replay_result` (`0x8A`). This proves that the match can be played, not that a human played it.

---

## 5. Server → Client Messages (`0x82 ..= 0x8F`)

### `0x82 MatchStart`
Sent on match start, spectator join, and mid-match reconnect before `FullBaselineSnapshot`.
| Field | Type | Description |
| :--- | :---: | :--- |
| `map_seed` | `u64` | Deterministic terrain/map seed |
| `map_width` | `u16` | Terrain grid width |
| `map_height` | `u16` | Terrain grid height |
| `tick_hz` | `u16` | Fixed tick rate (`20`) |
| `your_player_id` | `u8` | Assigned player ID (`255` for spectator) |
| `your_team_id` | `u8` | Assigned team ID (`255` for omniscient spectator) |
| `is_spectator` | `bool` | `true` if spectator |
| `reconnect_token` | `u64` | Secret session token used in `rejoin_match` (`0x0B`) to reconnect mid-match |
| `unit_cap` | `u16` | Effective per-player unit cap |
| `roster` | `Vec<PlayerRosterEntry>` | `u8` count of `(player_id: u8, team_id: u8, is_ai: bool, name: ShortString)` |
| `team_count` | `u8` | Authoritative number of teams (`2..=4`, e.g. `2` for 1v1..16v16, `4` for 4v4v4v4 / 8v8v8v8) |
| `map` | `short_str` | Map ID (`MapId::id`: `alpine_village`, `urban_desert`, `farmland`) |
| `layout` | `ByteBlob` | The finished map (`MapLayout::encode`: zlib-compressed JSON, at most 64 KB). Clients build their terrain from it and never from the seed. |
| `tile_hash` | `u64` | FNV-1a hash of the server's terrain tiles. A client whose tiles differ reports it. |

### `0x83 FullBaselineSnapshot`
Sent once on match start, on mid-match reconnect, on spectator view switch, or if a client falls past the server's delta history window. Strictly filtered to `viewer_team`'s Fog of War.
| Field | Type | Description |
| :--- | :---: | :--- |
| `tick` | `u32` | Authoritative simulation tick |
| `map_width` | `u16` | Map width |
| `map_height` | `u16` | Map height |
| `viewer_team` | `u8` | Team ID (`255` = omniscient) |
| `fow_rle` | `ByteBlob` | RLE-encoded FoW grid (`u32` len + bytes) |
| `players` | `Vec<PlayerEconomyState>` | `u8` count of economy/cap snapshots (own player, or all players for omniscient spectator) |
| `production_queues` | `Vec<BuildingQueueState>` | `u16` count of active production queues (own buildings, or all for omniscient spectator) |
| `units` | `Vec<QuantizedUnit>` | `u16` count of all currently visible units |
| `buildings` | `Vec<QuantizedBuilding>` | `u16` count of visible + explored-shroud buildings |
| `scrap` | `Vec<QuantizedScrap>` | `u16` count of all currently visible scrap piles |
| `flattened_crops` | `Vec<TileRun>` | `u16` count of runs of `Crops` tiles that tanks flattened, as far as the viewer's team has seen. Replaces all that the client knew. |

### `0x84 DeltaSnapshot`
Sent every tick (or per interest tier) containing only FoW-culled creations, dirty-masked field updates, destructions, changed FoW runs, updated economy/queues, and fire-and-forget ballistic FX.
| Field | Type | Description |
| :--- | :---: | :--- |
| `tick` | `u32` | Authoritative simulation tick |
| `base_tick` | `u32` | Previous snapshot tick this delta applies on top of |
| `players` | `Vec<PlayerEconomyState>` | `u8` count (only entries that changed since `base_tick`) |
| `production_queues` | `Vec<BuildingQueueState>` | `u16` count (only queues that changed since `base_tick`) |
| `fow_patch` | `Vec<FowPatchRun>` | `u16` count of changed FoW tile runs |
| `units_created` | `Vec<QuantizedUnit>` | `u16` count of newly visible / spawned units |
| `units_updated` | `Vec<UnitDelta>` | `u16` count of mutated visible units |
| `units_destroyed` | `Vec<u32>` | `u16` count of entity IDs that died or left team vision |
| `buildings_created` | `Vec<QuantizedBuilding>` | `u16` count |
| `buildings_updated` | `Vec<BuildingDelta>` | `u16` count |
| `buildings_destroyed` | `Vec<u32>` | `u16` count |
| `scrap_created` | `Vec<QuantizedScrap>` | `u16` count |
| `scrap_updated` | `Vec<ScrapDelta>` | `u16` count |
| `scrap_destroyed` | `Vec<u32>` | `u16` count |
| `shot_fx` | `Vec<ShotFxEvent>` | `u16` count of one-shot small-arms tracers (FoW culled) |
| `ballistics` | `Vec<FireBallisticEvent>` | `u16` count of ordnance spawn events (FoW culled). A shell or rocket that comes into a team's sight later is sent to that team then, with its position and velocity at that moment |
| `impacts` | `Vec<ImpactEvent>` | `u16` count of impact/explosion events (FoW culled) |
| `flattened_crops` | `Vec<TileRun>` | `u16` count of runs of flattened `Crops` tiles that the viewer's team sees for the first time |
| `credit_popups` | `Vec<CreditPopupFxEvent>` *(optional trailing)* | `u16` count of floating credit award FX (`FX_KIND_CREDIT_POPUP = 5`, masked to owning player/team). Omitted together with subsequent trailing fields when all trailing sections are empty (0 B overhead on routine ticks, backwards-compatible with legacy readers). |
| `tactical_alerts` | `Vec<TacticalAlertFxEvent>` *(optional trailing)* | `u16` count of Space-jump tactical alert FX (`FX_KIND_TACTICAL_ALERT = 6`, masked to owning player/team). |
| `artillery_flares` | `Vec<ArtilleryFlareFxEvent>` *(optional trailing)* | `u16` count of Artillery / Smoke warning flare FX (`FX_KIND_ARTILLERY_FLARE = 7`, routed to calling team unconditionally AND any other team with `FowState::Visible` on the target tile). |
| `artillery_cooldown_sec` | `f32` *(optional trailing)* | Calling player's live remaining Artillery Call cooldown in seconds (`0.0` when ready); omitted on routine ticks when unchanged at `0.0` and no later trailing smoke fields are emitted. |
| `smoke_cooldown_sec` | `f32` *(optional trailing)* | Calling player's live remaining Smoke Barrage cooldown in seconds (`0.0` when ready); emitted whenever changed or whenever `smoke_clouds` is emitted (preceded by `artillery_cooldown_sec`). |
| `smoke_clouds` | `Vec<QuantizedSmokeCloud>` *(optional trailing)* | `u16` count of active battlefield smoke clouds (8 bytes each, filtered to clouds whose center or radius overlaps `FowState::Shroud`/`Visible`); emitted while active and once as count `0` on expiry so clients clear `SmokeCloudCount` cleanly, then omitted on routine ticks. |
| `noises` | `Vec<NoiseFxEvent>` *(optional trailing)* | `u16` count of enemy shots of this tick that the viewer's team hears but does not see (`FX_KIND_NOISE = 9`). The server decides who hears what. Whenever present, all sections above are too, with `smoke_clouds` complete. |

### `0x85 TeamPingBroadcast`
Delivered ONLY to teammates (and omniscient or matching-team spectators). Covers both human-originated `0x04 TeamPing` packets and AI bot-originated `PlayerCommand::MapPing` events drained from `World::fx_map_pings` each tick (never re-broadcasting human pings that were already dispatched on receipt).
| Field | Type | Description |
| :--- | :---: | :--- |
| `sender_player_id` | `u8` | Player or AI bot who emitted the ping |
| `team_id` | `u8` | Team ID |
| `ping_kind` | `u8` | Ping kind (`0..=4`; bots emit `0..=3`) |
| `x`, `z` | `u16 × 2` | Quantized world position |
| `tick` | `u32` | Server tick |

### `0x86 TeamDrawBroadcast`
Delivered ONLY to teammates (and omniscient spectators).
| Field | Type | Description |
| :--- | :---: | :--- |
| `sender_player_id` | `u8` | Player who drew stroke |
| `team_id` | `u8` | Team ID |
| `stroke_id` | `u32` | Stroke identifier |
| `tick` | `u32` | Server tick |
| `points` | `Vec<(u16, u16)>` | `u8` count of quantized `(x, z)` points |

### `0x87 MatchEnded`
| Field | Type | Description |
| :--- | :---: | :--- |
| `tick` | `u32` | Final tick |
| `winning_team` | `u8` | Winning team ID (`255` = draw) |
| `reason` | `u8` | `0=Elimination`, `1=TickLimit`, `2=Surrender` |
| `stats` | `Vec<PlayerMatchStats>` | `u8` count of `(player_id: u8, team_id: u8, units_produced: u32, units_lost: u32, buildings_destroyed: u32, scrap_collected: u32)` |

### `0x88 Pong`
| Field | Type | Description |
| :--- | :---: | :--- |
| `client_time_ms` | `u64` | Echoed timestamp from Client `0x08 Ping` |
| `server_tick` | `u32` | Current server tick |

### `0x89 Ping`
| Field | Type | Description |
| :--- | :---: | :--- |
| `server_time_ms` | `u64` | Server timestamp |

### `0x8A ServerLobbyJson`
UTF-8 JSON control frame for the multi-match Host/Join lobby protocol.
| Field | Type | Description |
| :--- | :---: | :--- |
| `json` | `ByteBlob` | `u32` LE byte length (`<= 65536`) + UTF-8 JSON object with `"type"` discriminator |

Supported `"type"` values:
- `"server_info"`: `{ "git_commit", "allow_any_version" }` — always the first message on a connection. `git_commit` is the commit the server was built from, with `-dirty` appended if there were uncommitted changes, or `unknown`. The client compares it with the commit of its WASM build and disconnects if they differ or either is unknown, unless `allow_any_version` is set (`rts-server --allow-any-version`). It ignores `-dirty` apart from a warning. It sends nothing before this check, not even `rejoin_match`, and also refuses a server whose first message is something else.
- `"lobby_list"`: `{ "max_matches", "active_matches", "lobbies": [{ "match_id", "match_name", "host_name", "human_count", "disconnected_humans", "max_players", "team_count", "map_type", "map_size", "map_width", "map_height", "in_progress" }] }` — sent right after `server_info` and pushed whenever lobbies are created, updated, started, joined/disconnected, or closed. Active in-progress matches remain listed (`in_progress: true`) with live `human_count` and `disconnected_humans` counts throughout the empty-match grace window so returning clients can rejoin cleanly.
- `"lobby_detail"`: `{ "match_id", "match_name", "host_client_id", "your_client_id", "map_seed", "team_count", "map_type", "map_size", "map_width", "map_height", "max_players", "ai_difficulty", "slots": [{ "slot_index", "team_id", "occupant" }], "spectators": [{ "client_id", "name" }], "connected_humans": [{ "client_id", "name" }] }`.
- `"lobby_left"`: `{ "match_id", "reason" }` — confirms the client left or the lobby closed.
- `"match_session"`: `{ "match_id", "match_name", "player_id", "team_id", "is_spectator", "map_seed", "map_type", "map_size", "map_width", "map_height", "reconnect_token" }` — sent immediately before binary `0x82 MatchStart` on both initial match start and successful `rejoin_match`. `reconnect_token` is encoded as a decimal string to avoid JavaScript `2^53` integer precision loss.
- `"skirmish_replay_result"`: `{ "accepted", "reason" }` — answers `0x0C SkirmishReplay` once the server has checked it. `reason` is empty if the replay was saved.
- `"lobby_error"`: `{ "code", "message" }` — structured lobby error (`"server_full"`, `"not_found"`, `"already_started"`, `"not_host"`, `"slot_taken"`, `"invalid_slot"`, `"invalid_request"`, `"cannot_start"`, `"rejoin_failed"`).

### `0x8B BotThought`
What a bot thinks, in plain words. Goes to every player and spectator, enemies of the bot included.
| Field | Type | Description |
| :--- | :---: | :--- |
| `player_id` | `u8` | The bot |
| `is_shift` | `u8` | `1` if its plan or situation just changed, `0` for an idle musing |
| `tick` | `u32` | When it thought this |
| `text` | `MessageString` | One line of at most 79 characters. A bot sends less than one per second |

### `0x8F Error`
| Field | Type | Description |
| :--- | :---: | :--- |
| `code` | `u8` | `3=InvalidCommand`, `5=Unauthorized`. Lobby errors arrive as `lobby_error` in `0x8A` instead. |
| `message` | `MessageString` | Human-readable error detail (`u16` len + UTF-8) |

---

## 6. Quantized Entity & Delta Layouts

### 6.1 `QuantizedUnit` (21 bytes)
| Field | Type | Size | Notes |
| :--- | :---: | :---: | :--- |
| `entity_id` | `u32` | 4 B | Stable entity ID |
| `kind` | `u8` | 1 B | `0=Engineer, 1=Infantry, 2=Tank, 3=Helicopter` |
| `team` | `u8` | 1 B | Team ID |
| `owner` | `u8` | 1 B | Owner player ID |
| `pos_x`, `pos_z` | `u16 × 2` | 4 B | Quantized (`* 64`) |
| `pos_y` | `i16` | 2 B | Quantized height (`* 64`) |
| `vel_x`, `vel_z` | `i8 × 2` | 2 B | Quantized velocity (`* 8`) |
| `hull_heading` | `u8` | 1 B | `0..=255` |
| `turret_heading` | `u8` | 1 B | `0..=255` |
| `hp` | `u16` | 2 B | Exact rounded HP |
| `flags` | `u16` | 2 B | Low 16 bits of ABI `UNIT_FLAG_*` with wire bit `0x0100` (`WIRE_UNIT_FLAG_SUPPRESSED`) carrying `UNIT_FLAG_SUPPRESSED` (`0x0001_0000`, set when `suppression >= 0.45`, replicated for BOTH friendly and FoW-visible enemy units; client-local `UNIT_FLAG_SELECTED` is stripped before packing and clients unpack wire bit `0x0100` -> `0x0001_0000` before applying local selection). `UNIT_FLAG_HOLD_FIRE = 0x2000`, `UNIT_FLAG_LOF_BLOCKED = 0x4000`, and `UNIT_FLAG_DOCKED = 0x8000` are replicated for friendly/omniscient viewers and strictly masked to `0` for opposing teams; docked enemy units are never sent. |
| `rocket_count` | `u8` | 1 B | for Helicopter, rockets in the low 5 bits and number of passengers in the high 3 (always `0` for opposing teams); fortify progress `0..=255` for Infantry; `0` otherwise |

*(Total: 22 bytes on creation)*

### 6.2 `UnitDelta` (5 + changed fields bytes; typical moving unit = **10–13 bytes**)
| Field | Type | Presence |
| :--- | :---: | :--- |
| `entity_id` | `u32` | Always (4 B) |
| `dirty_mask` | `u8` | Always (1 B) |
| `pos_x`, `pos_z` | `u16 × 2` | If `dirty_mask & 0x01` (4 B) |
| `pos_y` | `i16` | If `dirty_mask & 0x02` (2 B) |
| `vel_x`, `vel_z` | `i8 × 2` | If `dirty_mask & 0x04` (2 B) |
| `hull_heading` | `u8` | If `dirty_mask & 0x08` (1 B) |
| `turret_heading` | `u8` | If `dirty_mask & 0x10` (1 B) |
| `hp` | `u16` | If `dirty_mask & 0x20` (2 B) |
| `flags` | `u16` | If `dirty_mask & 0x40` (2 B) |
| `rocket_count` | `u8` | If `dirty_mask & 0x80` (1 B) |

### 6.3 `QuantizedBuilding` (22 bytes)
| Field | Type | Size | Notes |
| :--- | :---: | :---: | :--- |
| `entity_id` | `u32` | 4 B | Stable entity ID |
| `kind` | `u8` | 1 B | `0=Barracks, 1=Factory, 2=Helipad, 3=CivilianSmall, 4=CivilianLarge, 5=OilDerrick, 6=CivilianBlock, 7=CivilianTower` |
| `team` | `u8` | 1 B | Team ID (`255` for neutral/unoccupied civilian or uncaptured OilDerrick) |
| `owner` | `u8` | 1 B | Owner player ID (`255` for neutral) |
| `pos_x`, `pos_z` | `u16 × 2` | 4 B | Center world X/Z |
| `pos_y` | `i16` | 2 B | Base terrain elevation |
| `hp` | `u16` | 2 B | Current HP (full `max_hp` for indestructible `OilDerrick`) |
| `build_progress` | `u8` | 1 B | `0..=255` (`255 = 1.0` complete; for capturing `OilDerrick` in live vision, carries `capture_progress`; for completed friendly/omniscient `Factory`/`Helipad` actively servicing a docked unit, carries live repair/reload progress `0..=255`, strictly masked to `255` for opposing teams) |
| `garrison_count` | `u8` | 1 B | Multi-purpose auxiliary byte (`meta_packed >>> 24` in WASM ABI): **Civilian (#27):** live garrison count in `Visible` (`2`) tiles (or when friendly/omniscient), **sticky last-seen** garrison count in `Shroud` (`1`) tiles (sourced from `World::last_seen_civ` + shroud memory with zero live leaks), and masked to `0` (`team`/`owner = 255`) in `Unexplored` (`0`) tiles. **OilDerrick:** `capture_team` (`255` when idle or in Shroud). **Production (`Barracks`/`Factory`/`Helipad`):** active unit production progress `0..=255` (`round(ratio * 255)`) when `!BLDG_FLAG_UNDER_CONSTRUCTION && BLDG_FLAG_PRODUCING` for friendly/ally/omniscient viewers (**masked to `0` for opposing teams**). |
| `flags` | `u16` | 2 B | ABI `BLDG_FLAG_*` (`BLDG_FLAG_PRODUCING = 0x0004`, `BLDG_FLAG_RELOADING_HELI = 0x0008`, and `BLDG_FLAG_REPAIRING_UNIT = 0x0080` masked to `0` for opposing teams; `BLDG_FLAG_CAPTURING = 0x0040` for active OilDerrick capture in live vision; `BLDG_FLAG_SELECTED` cleared on wire) |
| `footprint_x`, `footprint_z` | `u8 × 2` | 2 B | Tile footprint |
| `look` | `u8` | 1 B | Model of a civilian building, `0` for all others: see `rts_sim::civilian::Look` |

### 6.4 `BuildingDelta` (5 + changed fields bytes)
- `entity_id: u32`, `dirty_mask: u8`:
  - `0x01`: `hp: u16`
  - `0x02`: `build_progress: u8`
  - `0x04`: `garrison_count: u8`
  - `0x08`: `flags: u16`
  - `0x10`: `team: u8`, `owner: u8` (e.g., civilian building garrison ownership change when revealed/friendly)

### 6.5 `QuantizedScrap` (14 bytes)
- `entity_id: u32`, `pos_x: u16`, `pos_y: i16`, `pos_z: u16`, `rotation: u8`, `credit_value: u16`, `source_kind: u8`, `flags: u8` (15 bytes).

### 6.6 `ScrapDelta` (5 + changed fields bytes)
- `entity_id: u32`, `dirty_mask: u8`:
  - `0x01`: `credit_value: u16`
  - `0x02`: `flags: u8`

### 6.7 Fire-and-Forget Ballistic FX Events
- **`ShotFxEvent` (14 bytes):** `kind: u8` (`0=RifleTracer, 1=HeliGunTracer`), `team: u8`, `origin_x: u16`, `origin_y: i16`, `origin_z: u16`, `end_x: u16`, `end_y: i16`, `end_z: u16`.
- **`FireBallisticEvent` (14 bytes):** `kind: u8` (`2=TankShell, 3=Bazooka, 4=HeliRocket, 5=ArtilleryShell, 6=SmokeShell`), `team: u8`, `origin_x: u16`, `origin_y: i16`, `origin_z: u16`, `vel_x: i16`, `vel_y: i16`, `vel_z: i16`.
- **`ImpactEvent` (10 bytes):** `kind: u8` (`ProjectileKind` `2..=6` where `5=ArtilleryShell`, `6=SmokeShell`, `7=BuildingCollapse`, or `8=UnitDeath`), `pos_x: u16`, `pos_y: i16`, `pos_z: u16`, `radius_q8: u8` (`radius * 16.0`), `flags: u8` (`1 | footprint_x << 1` for a collapse, the `UnitKind` for a unit death, else `0`).
- **`TileRun` (6 bytes):** `start_idx: u32` (`z * map_width + x`), `len: u16`. Consecutive tiles.
- **`CreditPopupFxEvent` (11 bytes, optional trailing in `DeltaSnapshot`):** `source: u8` (`0=ScrapSalvage`, `1=DerrickBounty`), `team: u8`, `player_id: u8`, `pos_x: u16`, `pos_y: i16`, `pos_z: u16`, `amount: u16` (rounded credit award). Strictly filtered to owning player / team (`viewer_team == OMNISCIENT_TEAM` or matching `team` and `player_id`).
- **`TacticalAlertFxEvent` (9 bytes, optional trailing in `DeltaSnapshot`):** `alert_kind: u8` (`0=DerrickCaptured`, `1=EngineerRespawned`, `2=BuildingUnderAttack`, `3=UnitUnderAttack`), `team: u8`, `player_id: u8` (`0..=31` or `255` team-wide), `pos_x: u16`, `pos_y: i16`, `pos_z: u16`. Strictly filtered to owning player / team.
- **`ArtilleryFlareFxEvent` (10 bytes, optional trailing in `DeltaSnapshot`):** `team: u8`, `player_id: u8`, `pos_x: u16`, `pos_y: i16`, `pos_z: u16`, `scatter_radius_q4: u8` (`round(clamp(radius, 0, 63.75) * 4.0)`, decoded as `q / 4.0`), `is_visible: u8` packed flags byte (`bit 0`: `1` = target tile in `Visible`, `0` = `Shroud`; `bit 1`: `1` = Smoke Barrage `strikeKind=1`, `0` = Artillery Call `strikeKind=0`). Routed to the calling team unconditionally AND any other team with `FowState::Visible (2)` on `(pos_x, pos_z)`.
- **`QuantizedSmokeCloud` (8 bytes, optional trailing in `DeltaSnapshot`):** `pos_x: u16`, `pos_z: u16` (quantized `* 64`), `radius_q4: u8` (`round(clamp(radius, 0, 63.75) * 4.0)`, decoded as `q / 4.0`), `remaining_ds: u16` (`round(clamp(remaining_sec, 0, 6553.5) * 10.0)`, decoded as `q / 10.0`), `flags: u8` (`0`, reserved). Routed to teams whose FoW has at least `FowState::Shroud (1)` on the cloud center or any tile within its radius.
- **`NoiseFxEvent` (5 bytes, optional trailing in `DeltaSnapshot`):** `kind: u8` (`ProjectileKind`), `pos_x: u16`, `pos_z: u16`. It deliberately names neither the shooter nor its team.

### 6.8 `PlayerEconomyState` (16 bytes)
- `player_id: u8`, `team_id: u8`, `credits: u32`, `income_per_sec: u16` (fixed-point `* 10`, e.g. `100` = `10.0/s`), `unit_count: u16` (weighted supply used: live + queued; Engineer=1, Infantry=1, Tank=3, Helicopter=4), `unit_cap: u16` (weighted supply cap: `120` for `<=4`/team, `100` for `5–8`/team, `90` for `>8`/team), `engineer_respawn_ticks: u16`, `building_count: u8`, `alive: bool`.

### 6.9 `BuildingQueueState` (6 + queue_len bytes)
- `building_id: u32`, `progress_q8: u8`, `queue: Vec<u8>` (`u8` count of `UnitKind` values).

---

## 7. Security, Fog-of-War Anti-Leakage & Interest Tiers

1. **Zero Hidden-Unit Leakage:** Before delta encoding, `rts-server` filters every entity through `FowFilter`:
   - Enemy units are excluded unless their tile is `FowState::Visible (2)` for the viewer's team AND they are neither `UNIT_FLAG_GARRISONED`, `UNIT_FLAG_DOCKED`, nor unrevealed `UNIT_FLAG_STEALTH`. Private enemy stance flags (`UNIT_FLAG_HOLD_FIRE`, `UNIT_FLAG_LOF_BLOCKED`, `UNIT_FLAG_DOCKED`) are masked to `0`.
   - **Civilian Buildings (#27):** Expose live `team`, `owner`, `garrison_count`, and `BLDG_FLAG_RUINED` when their center tile lies in `FowState::Visible (2)` (or when friendly-occupied / omniscient); retain **sticky last-seen** `team`/`owner`/`garrison_count`/`BLDG_FLAG_RUINED` (backed by `World::last_seen_civ` across ticks, reconnects, and spectator view switches) while in `FowState::Shroud (1)` without leaking live changes; and remain omitted (or masked to `NEUTRAL_ID` / `0`) in `FowState::Unexplored (0)`. Individual garrisoned enemy units (`UNIT_FLAG_GARRISONED`) are still strictly culled on the wire.
   - Enemy production buildings have `BLDG_FLAG_PRODUCING`, `BLDG_FLAG_RELOADING_HELI`, `BLDG_FLAG_REPAIRING_UNIT`, `garrison_count` (production progress), and completed `build_progress` (docked repair/reload progress) strictly masked so enemy production and vehicle repair states never leak.
   - Scrap piles are excluded unless their tile is `FowState::Visible (2)` for the viewer's team.
   - Unexplored buildings (`FowState::Unexplored`) are never sent; buildings in `Shroud` only reflect last-seen state (no live HP/build updates).
   - Ballistic FX events are culled unless friendly or origin/impact lies within `FowState::Visible (2)`. Enemy ordnance fired out of sight is sent to a team in the tick in which it comes into that team's sight, from where it is then, so its origin stays hidden. Credit popups (`FX_KIND_CREDIT_POPUP`) and tactical alerts (`FX_KIND_TACTICAL_ALERT`) are strictly masked to the owning player/team (or omniscient spectator).
2. **Interest / Priority Tiers:**
   - **Tier 0 (Full 20 Hz):** All newly created/destroyed visible entities, all visible enemy entities, all friendly entities inside the client's `CameraInterest` bounds (+8-tile margin), and any entity actively shooting or taking HP/flag/rocket changes.
   - **Tier 1 (Reduced ~6.7 Hz, every 3rd tick):** Off-screen friendly units whose only change is routine movement. Unsent updates remain dirty until flushed so client state never drifts.
3. **Mid-Match Reconnection & Empty-Match Grace Window:**
   - When a human player disconnects mid-match, their `player_id` slot and all units/buildings remain alive in the authoritative `World` with **no AI takeover** (units hold/auto-defend until the player returns).
   - When the last connected human disconnects from an active match, `rts-server` keeps the match alive for a configurable **5-minute grace window** (`--empty-match-grace-secs`, default `300s`). If any human rejoins before expiry, the grace timer cancels immediately; otherwise the match is destroyed and its `--max-matches` slot is reclaimed.
   - `0x0B rejoin_match` (`match_id` + decimal-string `reconnect_token`) finds the matching slot, cleanly supersedes any lingering half-open socket, sends `match_session` (`0x8A`) + `MatchStart` (`0x82`) + `FullBaselineSnapshot` (`0x83`, containing current team FoW explored shroud + live vision + sticky `last_seen_civ` + all visible entities + current credits/queues), and resumes `DeltaSnapshot` (`0x84`) streaming without interrupting other players.

---

## 8. Zstd Replay File Format (`.oareplay`)

Recorded by `rts-server` as a Zstd-compressed binary stream:
1. **Magic + Header:** `b"OAR3"` (4 bytes) + `protocol_version: u16` + `ReplayHeader` (`map_seed`, `map_width`, `map_height`, `tick_hz`, `keyframe_interval`, `roster`, `map: short_str`, `layout: ByteBlob` as in `MatchStart`). Files with an older magic are refused.
2. **Records (repeated until EOF):**
   - `record_type: u8` + `payload_len: u32` + `payload`:
     - `0x01 Keyframe`: `FullBaselineSnapshot` (omniscient `viewer_team = 255`) for instant random-access scrubbing.
     - `0x02 Delta`: `DeltaSnapshot` (omniscient `viewer_team = 255`) per tick between keyframes.
     - `0x03 Command`: `(tick: u32, player_id: u8, flags: u8, NetCommand)` audit log of all executed commands.
     - `0x04 MatchEnded`: final `MatchEnded` payload.
     - `0x05 Checkpoint`: `(tick: u32, blob: ByteBlob)` embedded forkable `WorldCheckpoint` (`.oastate`) snapshot enabling exact extraction and live play resumption at any tick `T` (optional; readers remain backwards-compatible with `.oareplay` files without `0x05` records).
     - `0x06 BotThought`: `(tick: u32, player_id: u8, is_shift: u8, tag, why, text: MessageString)`. `tag` and `why` are for logs and are never sent to players. `rts-server replay thoughts <FILE>` prints them.

---

## 9. Canonical Bug Report Bundle (`.oabug.json` v1)

Defined in `crates/rts-proto/src/bug_report.rs` (`BugReportBundle`, pure Rust & `wasm32`-clean) so browser WASM (`F9` pause + description dialog), `rts-server` (`bugreport export` / `bugreport inspect [--extract-screenshot <out.png>]`), and developer/agent tooling share one backwards-compatible self-contained JSON format:

- `format`: `"ochre-alert-bug-report"`
- `version`: `1`
- `protocol_version`: `2`
- `description` *(optional, defaults to `""`)*: user-written problem description captured in the `F9` Bug Report dialog
- `git_commit` *(optional)*: short git commit SHA of the build (`OA_GIT_COMMIT`)
- `screenshot_png_b64` *(optional)*: RFC 4648 base64-encoded PNG screenshot captured synchronously from the live WebGL canvas before displaying the modal
- `mode`: `"skirmish" | "scenario" | "checkpoint" | "multiplayer" | "benchmark"`
- `tick`, `map_seed`, `map_width`, `map_height`, `local_player_id`, `local_team_id`
- `initial_setup`: `{ kind, scenario_name?, player_count, team_count, bot_profiles }`
- `replay_commands`: `Array<{ tick, player_id, flags, command: NetCommand }>` (multiplayer / wire command log)
- `replay_sim_commands` *(optional)*: `Array<{ tick, cmd_type, player_id, team_id, flags, target_entity_id, param0, args }>` (raw `SimBridge` ring-buffer commands for bit-exact offline WASM replay)
- `selection_events` *(optional)*: `Array<{ tick, is_building, ids }>` (atomic `SimBridge` entity-ID selections)
- `initial_state_b64` *(optional)*: RFC 4648 base64 of the tick-0 `.oastate` `WorldCheckpoint`
- `current_state_b64`: RFC 4648 base64 of the `.oastate` `WorldCheckpoint` at `tick`
- `server_replay_b64` *(optional)*: RFC 4648 base64 of the Zstd `.oareplay` stream
- `client_meta`: free-form JSON object (camera, viewport, `devicePixelRatio`, WebGL `renderer`/`vendor`, FPS, `recent_errors`, `selection: { unitIds, buildingIds }`, user notes)
