# Ochre Alert (`rts-sim`) Mechanics Cheat Sheet

Authoritative reference extracted from `crates/rts-sim/src/{types.rs, combat.rs, sim.rs}` and `crates/rts-ai/src/{observe.rs, apm.rs}` (post-Oil Derrick `master` merge). Read this instead of grepping `rts-sim`.

## 1. Core Simulation & Economy
- **Tick rate:** `20 Hz` (`dt = 0.05s`). Default unit cap: **`50`** per player.
- **Starting state:** **`1500`** credits, **`+10.0` credits/s** passive income per player, 1 starting Engineer (auto-respawns after **`12.0s`** if you have 0 Engineers and at least 1 production building or enough credits).
- **Build cancel refund:** **`75%`** (`BUILD_CANCEL_REFUND_RATIO = 0.75`).
- **Scrap salvage:** Dead **Tanks (`200` cr)** and **Helicopters (`325` cr)** drop **50% cost** wreckage. Infantry & Engineers drop **0 scrap**. Salvage time: **`1.5s`** via `CollectScrap` (or auto-scrap). Warning: explosive splash destroys active scrap piles!
- **Oil Derricks (`BuildingKind::OilDerrick`) — NEW:**
  - **Indestructible** (`is_indestructible = true`, never auto-targeted, grants **10.0** tile vision radius once owned).
  - **Income:** **`+1.0` credit/s per Derrick to EVERY player on the owning team** (+10% permanent eco boost each in 1v1, scales across teammates in 2v2+!).
  - **Capture:** Send Engineers via `PlayerCommand::RepairOrAssist { building_id: derrick.id, ... }`. Linear cooperative capture: **`60.0s / net_engineers`** (e.g., 1 Eng = 60s, 2 Eng = 30s, 3 Eng = 20s).
  - **Contested / Decay:** Equal opposing Engineers hold progress without decaying; net majority unwinds enemy partial progress first, then advances. After Engineers leave, progress holds for **`5.0s` (`100` ticks)** then decays at **`1/30` per second** (30s full decay).
  - **Observation (`obs.oil_derricks`):** Each `ObservedBuilding` reports `team` (owner team or `NEUTRAL_ID=255`), `is_capturing()` (`BLDG_FLAG_CAPTURING`), `garrison_count` (= capturing team when live-visible & capturing, else `255`), and `build_progress` (= capture progress `0..1` when actively capturing, else `1.0`).

## 2. Units (`UnitKind`)
| Unit | Cost | Train | HP | Speed | Vision | Radius | Scrap | Producer | Passability |
|---|---:|---:|---:|---:|---:|---:|---:|---|---|
| **Engineer** | 100 | 6.0s | 60 | 3.6 | 14.4 | 0.55 | 0 | Barracks | Open, Road, Bridge, Forest |
| **Infantry** | 80 | 4.0s | 80 | 4.0 | 18.0 | 0.55 | 0 | Barracks | Open, Road, Bridge, Forest |
| **Tank** | 400 | 12.0s | 550 | 5.4 | **20.0** | 1.25 | 200 | Factory | Open, Road, Bridge ONLY (blocked by Forest) |
| **Helicopter** | 650 | 16.0s | 260 | 10.5 | 26.0 | 1.20 | 325 | Helipad | Air (ignores terrain) |

> **Key vision asymmetry:** Tank cannon range (**24.0**) exceeds Tank vision (**20.0**) by **4.0 tiles**! Forward Infantry/Heli spotting lets Tanks shell targets out of enemy return-fire range.

## 3. Weapons & Combat (`combat.rs`)
| Unit / Weapon | Targets | Range | Damage | Cooldown | Raw DPS | Splash | Notes |
|---|---|---:|---:|---:|---:|---:|---|
| **Infantry Rifle** | Ground Inf/Eng | 16.0 | 13.0 | 0.45s | 28.9 | 0 | Instant swept ray; moving adds spread |
| **Infantry Rifle (AA)** | Air (Heli) | 16.0 | **20.0** | 0.45s | **44.4** | 0 | Infantry shred Helis on cost-for-cost basis! |
| **Infantry Bazooka** | Tank / Bldg | 13.0 | 68.0 | 2.20s | 30.9 | 1.8 | Ordnance projectile; short range (tanks can kite at 15–23 tiles!) |
| **Tank Cannon** | Ground / Bldg | **24.0** | 98.0 | 2.40s | 40.8 | 2.7 | Requires turret aligned (`<= 0.35 rad`, turn rate `3.4 rad/s`) |
| **Heli Machine Gun** | Ground only | 17.0 | 15.0 | 0.35s | 42.9 | 0 | Unlimited ammo; cannot shoot air |
| **Heli Rockets (8 max)** | Air, Armor, Bldg | 21.0 | 90.0 | 1.05s | **85.7** | 2.8 | **Manual reload required** (`HelipadReload`, **4.0s** at friendly Helipad) |

- **Damage Reduction & Stealth:**
  - **Fortified Infantry:** **`0.34×` damage taken** (-66%), tighter weapon spread (`0.72×` rifle / `0.75×` bazooka), **immune to Tank crush**! Dig-in takes **`3.5s`**, pack-up takes **`2.0s`**.
  - **Forest Cover:** **`0.60×` damage taken** (-40%, stacks multiplicatively with Fortify -> **`0.204×`**!), **blocks Tank movement**, grants **stealth** (`UNIT_FLAG_STEALTH`; revealed within `3.2` tiles or for `2.5s` after firing).
  - **Tank Crush:** Tanks crush unfortified, ungarrisoned Infantry & Engineers on contact.
  - **Full Friendly Fire:** Both swept rays and explosive splash (`splash_radius`) damage allies! Sim auto-holds fire if an ally is directly inside the firing corridor or splash zone, so tight clumping reduces effective army DPS — use concave/spread spacing!
  - **Garrisoning:** Civilian buildings (`CivilianSmall` 900 HP / 6 cap, `CivilianLarge` 1800 HP / 12 cap) protect Infantry; at `<= 25%` HP (`COLLAPSE_EJECT_HP_RATIO`), garrisoned Infantry eject.

## 4. Buildings & Cooperative Engineers
| Building | Cost | Solo Build | HP | Footprint | Vision | Trains |
|---|---:|---:|---:|---:|---:|---|
| **Barracks** | 1200 | 25.0s | 4000 | 4×4 | 18.0 | Engineer, Infantry |
| **Factory** | 2200 | 40.0s | 6000 | 5×5 | 18.0 | Tank |
| **Helipad** | 2000 | 35.0s | 5000 | 4×4 | 20.0 | Helicopter (also reloads rockets) |

- **Cooperative stacking:** `n` Engineers constructing/repairing a building work at **`1.0 + 0.7 * (n - 1)`** speed (2 Eng = `1.7×`, 3 Eng = `2.4×`). Repair rate: **`140.0 * work_mult` HP/s**.
- **Victory condition:** A team wins when all opposing teams have **0 alive production buildings (`Barracks`/`Factory`/`Helipad`) AND 0 alive combat/builder units** (indestructible Oil Derricks and neutral Civilian buildings do not keep a defeated player alive).

## 5. Strict Fair-Play Rules (Enforced Automatically)
- **Strict Fog of War:** Bots only see `BotObservation`. Never access hidden enemy state, `terrain.building_occ`, or `terrain.fow` directly (use `obs.find_nearest_fair_passable(...)` and `obs.fow_at(...)`).
- **Hard 120 APM Limit:** **`<= 120` commands per rolling 60s (`1200` ticks)** AND **`<= 6` commands per rolling 1s (`20` ticks)** — enforced both in `ApmLimiter` and independently in `rts-arena`. Batch unit orders (`Vec<u32>`) into single `Move` / `AttackMove` / `AttackEntity` / `FormationMove` / `Fortify` commands!
