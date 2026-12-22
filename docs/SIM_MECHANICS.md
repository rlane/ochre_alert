# Ochre Alert (`rts-sim`) Mechanics Cheat Sheet (Post-`7418e79` `master` Merge)

Authoritative reference extracted from `crates/rts-sim/src/{types.rs, combat.rs, sim.rs}` and `crates/rts-ai/src/{observe.rs, planner.rs, apm.rs}`. Read this instead of grepping `rts-sim`.

## 1. Core Simulation, Weighted Supply & Economy
- **Tick rate:** `20 Hz` (`dt = 0.05s`).
- **Weighted supply cap (NEW):** Default per-player cap is **`120`** weighted supply (`Engineer = 1`, `Infantry = 1`, `Tank = 3`, `Helicopter = 4`). Use `obs.effective_supply_used()` and `obs.remaining_supply()`.
- **Starting state:** **`1500`** credits, **`+10.0` credits/s** human base passive income per player, 1 starting Engineer (auto-respawns after **`12.0s`** at teammate/own Barracks, or **`18.0s`** fallback at surviving Factory/Helipad).
- **AI Difficulty Base-Income Scaling (`MatchConfig::ai_income_multiplier`):** Applied strictly to AI slots (`slot.is_ai == true`) and preserved across Oil Derrick captures/losses (`passive_income = base_passive_income + derrick_bonus`):
  - `0 = Easy` -> **`0.70×`** (`7.0 cr/s`)
  - `1 = Normal` -> **`1.00×`** (`10.0 cr/s`, default)
  - `2 = Hard` -> **`1.30×`** (`13.0 cr/s`)
  - `3 = Brutal` -> **`1.60×`** (`16.0 cr/s`, uses Hard decision cadence)
  - Human players ALWAYS receive **`1.00×`** (`10.0 cr/s`) base income.
- **Build cancel refund:** **`75%`** (`BUILD_CANCEL_REFUND_RATIO = 0.75`).
- **Scrap salvage:** Dead **Tanks (`200` cr)** and **Helicopters (`325` cr)** drop **50% cost** wreckage. Infantry & Engineers drop **0 scrap**. Salvage time: **`1.5s`**. Explosive splash destroys active scrap piles!
- **Oil Derricks (`BuildingKind::OilDerrick`) — MAJOR BUFF:**
  - **Indestructible** (`10,000` HP, never auto-targeted, grants **`10.0`** tile vision radius once owned).
  - **One-time Capture Bounty:** **`+$250` credits** awarded on capture completion (split across contributing owners).
  - **Scaled Passive Income:** **`+3.0` cr/s per Derrick in 1v1** (+30% eco per Derrick!!), **`+2.0` cr/s per player in 2v2–4v4**, **`+1.0` cr/s per player in 5v5+**.
  - **Faster Capture:** **`40.0s / net_engineers`** (down from 60s! 1 Eng = 40s, 2 Eng = 20s, 3 Eng = 13.3s) via `PlayerCommand::RepairOrAssist { building_id: derrick.id, ... }`.
  - **Contested / Decay:** Equal opposing Engineers hold progress; net majority unwinds enemy partial progress first. After Engineers leave, progress holds **`5.0s`** (`100` ticks) then decays at **`1/30` per second**.
  - **Observation (`obs.oil_derricks`):** Reports `team` (`NEUTRAL_ID=255` when neutral), `is_capturing()`, `garrison_count` (= capturing team when visible & capturing, else `255`), and `build_progress` (`0..1` during capture, else `1.0`).

## 2. Units (`UnitKind`)
| Unit | Cost | Supply | Train | HP | Speed | Vision (+50%!) | Radius | Scrap | Passability |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---|
| **Engineer** | 100 | 1 | 6.0s | 60 | 3.6 | **21.6** | 0.55 | 0 | Open, Road (`1.2×`), Bridge (`1.2×`), Forest (`0.85×`) |
| **Infantry** | 80 | 1 | 4.0s | 80 | 4.0 | **27.0** | 0.55 | 0 | Open, Road (`1.2×`), Bridge (`1.2×`), Forest (`0.85×`) |
| **Tank** | 400 | 3 | 12.0s | 550 | 5.4 | **30.0** | 1.25 | 200 | Open, Road (**`1.28×`**), Bridge (**`1.28×`**) ONLY (blocked by Forest) |
| **Helicopter** | 650 | 4 | 16.0s | 260 | 10.5 | **39.0** | 1.20 | 325 | Air (ignores terrain; strafe/reverse speed `0.55×`/`0.45×` off-nose) |

> **CRITICAL vision asymmetry:** Tank cannon range (**`54.0`** tiles!) exceeds Tank vision (**`30.0`** tiles) by **`24.0` tiles**!! Forward Infantry (`27.0` vision) or Helicopter (`39.0` vision) spotters allow Tanks to bombard enemy armor and buildings from far beyond return-fire vision!

## 3. Weapons & Combat (`combat.rs`) — MAJOR OVERHAUL
| Unit / Weapon | Targets | Range | Damage | Cooldown | Splash | Siege Mult | Notes |
|---|---|---:|---:|---:|---:|---:|---|
| **Infantry Rifle** | Ground Inf/Eng ONLY | 16.0 | 13.0 | 0.45s | 0 | — | **NO LONGER shoots Helicopters!** |
| **Infantry Bazooka** | Tank, Bldg, **Air (Heli)** | **28.0** | 68.0 | 2.20s | 1.35 | 0.70× | **Requires Fortified/Garrisoned (`0.0s`) OR stationary `>= 3.0s`!** Exclusive Infantry AA & AT weapon! |
| **Tank Cannon** | Ground / Bldg | **54.0** | 98.0 | 2.40s* | 2.00 | 1.45× | Shell speed `88` t/s; turret turn **`1.2 rad/s`** (slow!); `*`see Ready Rack below |
| **Heli Chin Gun** | Ground only | 17.0 | 15.0 | 0.35s | 0 | — | Unlimited ammo; requires nose within `±22.5°` |
| **Heli Rockets (8 max)** | Air, Armor, Bldg | 21.0 | 90.0 | 1.05s | 2.05 | 1.15× | Auto-fires ONLY vs Air/Armor/Bldg (or explicit `AttackEntity`); nose within `±9°`; `1.8`t air prox-fuze; **manual `HelipadReload` (4.0s)** |

- **Directional Tank Armor (NEW):**
  - **Front (`|angle| <= 45°`):** **`0.65×`** damage taken (strong front glacis — face Tanks toward the enemy via `FormationMove` or facing!).
  - **Sides (`45° < |angle| <= 135°`):** **`1.15×`** damage taken.
  - **Rear (`|angle| > 135°`):** **`1.65×`** damage taken (**2.54×** more damage than frontal hits — flanking & rear shots shred Tanks!).
- **Tank Ready Rack (NEW):** Holds **`4` shells** at `2.4s` reload. Once empty, reload slows to `80%` speed (**`3.0s`**). Refills 1 shell per **`3.5s`** of idle non-firing time.
- **Tank Shells vs Fortified Infantry (NERFED):** Additional **`0.28×`** resistance stacked on `FORTIFY_DAMAGE_MULT` (`0.34 × 0.28 ≈ 0.095×` raw damage!!). Tanks cannot efficiently shell dug-in Infantry — use friendly Infantry/Helis or flank/deny fortify!
- **Suppression (NEW):** Nearby shots/impacts within `5.5` tiles build suppression (`0.10` bullet, `0.24` rocket, `0.32` tank shell; `UNIT_FLAG_SUPPRESSED` at `>= 0.45`; decays in `4.5s` after `0.5s` hold). Full suppression applies **`-20%` Inf/Eng speed**, **`+30%` spread**, and **`+25%` Tank reload cooldown**.
- **Fortify, Forest Cover & Passive Infantry Regen:**
  - **Fortify:** `0.34×` dmg, crush-immune, instant Bazookas (`0.0s`), `3.5s` dig-in / `2.0s` pack-up (**cannot shoot while fortifying or packing up!**).
  - **Forest Cover:** `0.60×` dmg (combined Fortify + Cover floored at **`0.28×`**), blocks Tanks, stealth (`3.2`t detect / `2.5s` fire reveal).
  - **Infantry Passive Healing (NEW):** After **`10.0s`** out of combat, Infantry slowly regenerate **`1.0 HP/s`** up to **`65%` max HP** (works on ground and while garrisoned).
- **Full Friendly Fire & Splash:** Non-direct AoE splash deals `0.75×` damage. Units auto-hold fire if an ally is in the firing corridor (`UNIT_FLAG_LOF_BLOCKED`). Spread armies into concaves!
- **Garrisoning:** Civilian buildings (`CivilianSmall` 900 HP / 6 cap, `CivilianLarge` 1800 HP / 12 cap) fire instant Bazookas (`28.0` range!) and protect Infantry; eject at `<= 25%` HP.

## 4. Buildings, Strict Placement Rules & Repair Overhaul
| Building | Cost | Solo Build | **HP (HALVED!)** | Footprint | Vision | Trains |
|---|---:|---:|---:|---:|---:|---|
| **Barracks** | 1200 | 25.0s | **2000** | 4×4 | 18.0 | Engineer, Infantry |
| **Factory** | 2200 | 40.0s | **3000** | 5×5 | 18.0 | Tank |
| **Helipad** | 2000 | 35.0s | **2500** | 4×4 | 20.0 | Helicopter (reloads rockets) |

- **Strict Building Placement Rules (NEW — enforced by sim!):**
  - **NO building on Roads** — footprint must be strictly **`TerrainCell::Open`** with `river_sdf >= 0.75`.
  - **`4`-tile Chebyshev clearance from `TerrainCell::Forest`** around the entire footprint.
  - **`6`-tile edge-to-edge Chebyshev keep-out** between same-team production buildings (`Barracks`, `Factory`, `Helipad`).
  - Use `crate::planner::is_valid_build_site_with_spacing` or `crate::common::fair_is_valid_build_site` to stay 100% compliant!
- **Cooperative Building Construction vs Repair:**
  - **Construction** still scales linearly (`1.0 + 0.7 * (n - 1)`).
  - **Building Repair NERFED:** Base rate dropped from `140 HP/s` to **`35.0 HP/s`** with geometric diminishing returns **`2 - 0.5^(n-1)`** (1 Eng = `35`, 2 Eng = `52.5`, 3 Eng = `61.25` HP/s).
  - **Repair Costs Credits:** Full HP bar repair costs **`18%`** of building/unit cost; if `< 50` credits, repair continues at **`50%` speed for free**.
  - **Garrisoned Civilian Repair:** Engineers can repair friendly-garrisoned Civilian buildings up to **`2/3` max HP** (and Engineer auto-repair prioritizes Production -> Garrisoned Civilian -> Damaged Tank!).
  - **Auto-Repair Tank Field Repair:** Engineers with `auto_repair = true` (`EngineerAutoMode`) automatically field-repair nearby damaged friendly Tanks at **`28 HP/s` up to `50%` max HP**!

## 5. `PlayerCommand`, `BotObservation` & Full Player-Ability Parity
- **Available `PlayerCommand` variants (100% human/AI parity — all 23 commands):**
  - **Movement & Combat:** `Move`, `FormationMove`, `AttackMove`, `AttackEntity`, `Stop`, `Fortify`, `HoldFire { player_id, unit_ids, enable: Option<bool> }` (toggles/sets `UNIT_FLAG_HOLD_FIRE` on owned Infantry, including garrisoned Infantry or owned garrisoned Civilian Building IDs).
  - **Garrison & Buildings:** `Garrison`, `Ungarrison`, `BuildOrder`, `QueueUnit`, `CancelQueue`, `SetRally`.
  - **Engineer & Vehicle Service:** `RepairOrAssist` (builds/repairs structures or captures Oil Derricks), `CollectScrap`, `EngineerAutoMode`, `HelipadReload`, `RepairUnit { player_id, engineer_ids, unit_id, shift_queue }` (Engineer field-repairs friendly Tank at `28 HP/s` up to `50%` HP), `RepairAtBuilding { player_id, unit_ids, building_id, shift_queue }` (docks Tank in Factory [`70 HP/s`] or Helicopter in Helipad [`50 HP/s` + reload] to `100%` HP; `building_id = 0` picks nearest free matching building), `EjectDocked { player_id, building_id }` (immediately ejects docked vehicle at current HP).
  - **Off-Map Support & Team Comms:**
    - `ArtilleryCall { player_id, x, z }`: **`$1,000`**, **`60 s`** cooldown, requires Explored/Visible FoW (`15.0 s` warning, `6` heavy shells at `260` core dmg, `11.25`t Visible / `27.0`t Shroud scatter, `0.75×` vs fortified Infantry).
    - `SmokeCall { player_id, x, z }`: **`$500`**, **`30 s`** cooldown, requires Explored/Visible FoW (`6.0 s` impact, `4` smoke shells spawning `7.0`t clouds lasting `25.0 s`, blocking FoW sight lines & clamping combat/vision in smoke to `3.5`t).
    - `MapPing { player_id, kind: MapPingKind, x, z }`: **`Attack (0)` / `Defend (1)` / `Scrap (2)` / `Repair (3)`**, clamped to map bounds, rate-limited **`40` ticks (`2.0 s`)** per player, retained **`300` ticks (`15.0 s`)**, max `32`/team, strictly isolated to own team.
- **Full `BotObservation` Fields & Helpers (`crates/rts-ai/src/observe.rs`):**
  - `economy`: `credits`, `unit_count`, `unit_cap`, `engineer_respawn_timer`, `artillery_cooldown_sec`, `smoke_cooldown_sec`, `passive_income_per_sec`.
  - `ObservedUnit`: `is_fortified()`, `is_fortifying()`, `is_garrisoned()`, `is_moving()`, `is_working()`, `is_shooting()`, `is_low_ammo()`, `is_hold_fire()`, `is_lof_blocked()`, `is_docked()`, `is_suppressed()` (own docked units remain observable in `my_units` with `is_docked() == true`; enemy docked units are never leaked).
  - `ObservedBuilding`: `is_complete()`, `is_reloading_heli()`, `is_damaged()`, `is_capturing()`, `is_repairing_unit()`.
  - `obs.smoke_clouds: Vec<SmokeCloud>`: active battlefield smoke clouds FoW-filtered to explored/visible cells (`!= FowState::Unexplored`).
  - `obs.team_pings: Vec<ObservedMapPing>`: active team map pings (`player_id`, `kind`, `x`, `z`, `tick`, `age_ticks`) strictly filtered to `p.team_id == obs.team_id` (NEVER leaks enemy pings!).
- **Strict Fog of War & Hard 120 APM:** `<= 120` commands / rolling 60s (`1200` ticks) AND `<= 6` commands / rolling 1s (`20` ticks). Verified by `scripts/arena-worker.sh <bot_id> test`.
