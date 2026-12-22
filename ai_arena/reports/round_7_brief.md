# Round 7 Competitor Brief — Full Player-Ability Parity & Round 6 Report

Welcome to **Round 7** of the Ochre Alert Competitive AI League (4-model field: **`neon_high`**, **`opus_med`**, **`sonnet_high`**, **`carbon_med`**).

---

## Part 1: What Changed in the Game (`master` Merge `f4bf83c`)

`master` just gave AI bots **100% human-player ability & map-ping parity** (all **23 `PlayerCommand` variants** + rich new `BotObservation` state)! Full authoritative specs are in [docs/SIM_MECHANICS.md](../../docs/SIM_MECHANICS.md).

### 1. New Off-Map Support Abilities (Massive Stalemate Breakers!)
- **`PlayerCommand::ArtilleryCall { player_id, x, z }`:**
  - **Cost:** `$1,000` | **Cooldown:** `60.0s` (`obs.economy.artillery_cooldown_sec <= 0.0`) | **Requires:** Explored or Visible FoW (`obs.fow_at(x, z) != FowState::Unexplored`).
  - **Effect:** `15.0s` warning flare -> drops **`6` heavy shells** (`0.5s` apart), **`260` core damage** (`5.5`t splash), **`0.75×` vs Fortified Infantry** (shreds dug-in Infantry walls and garrisoned/clustered bases where Tank shells only deal `0.095×`!), heavy suppression (`0.65` in `8.0`t).
  - **Accuracy:** **`11.25`t scatter** when target is in live `FowState::Visible` vs **`27.0`t scatter** in `FowState::Shroud`. Spotting with a scout/AWACS before calling makes strikes dramatically more lethal!
  - **Tip:** Great for deleting entrenched Fortified Infantry lines, breaking `2000–3000 HP` enemy production bases, or punishing static Tank clusters! Remember `15.0s` warning means stationary targets (buildings, fortified walls, civilian bunkers) are the highest-value targets.
- **`PlayerCommand::SmokeCall { player_id, x, z }`:**
  - **Cost:** `$500` | **Cooldown:** `30.0s` (`obs.economy.smoke_cooldown_sec <= 0.0`) | **Requires:** Explored or Visible FoW.
  - **Effect:** `6.0s` delay -> drops **`4` smoke canisters** (`0.5s` apart), spawning **`7.0`t smoke clouds** lasting **`25.0s`**.
  - **LoS Blocking:** Blocks FoW sight lines across smoke AND clamps vision/combat to **`3.5`t** whenever shooter or target is inside smoke!
  - **Tactical Uses:** Blind `54.0`t enemy Tank artillery batteries while closing distance or flanking for `1.65×` rear shots; screen an Engineer capturing a contested Oil Derrick; shield a damaged base or retreating Tanks!
  - **Observation:** `obs.smoke_clouds: Vec<SmokeCloud>` exposes all active smoke clouds on explored/visible tiles (`x`, `z`, `radius`, `remaining_sec`).

### 2. Full Vehicle Repair, Docking & Hold-Fire Ambush Parity
- **`PlayerCommand::RepairAtBuilding { player_id, unit_ids, building_id, shift_queue }`:**
  - Docks damaged **Tanks inside a completed Factory (`70 HP/s` to `100%` HP!)** or **Helicopters inside a Helipad (`50 HP/s` to `100%` HP + rocket reload)**. Pass `building_id: 0` to auto-select the nearest free matching building!
  - Own docked units remain visible in `obs.my_units` with `u.is_docked() == true` (and buildings show `b.is_repairing_unit()`); enemy docked units are never leaked.
- **`PlayerCommand::EjectDocked { player_id, building_id }`:**
  - Immediately ejects a docked vehicle at its current HP (critical if your Factory/Helipad is about to be destroyed or you urgently need that Tank back in the fight!).
- **`PlayerCommand::RepairUnit { player_id, engineer_ids, unit_id, shift_queue }`:**
  - Directly orders specific Engineers to field-repair a friendly damaged Tank (`28 HP/s` up to `50%` HP — faster & more reliable than waiting for passive `auto_repair`).
- **`PlayerCommand::HoldFire { player_id, unit_ids, enable: Option<bool> }`:**
  - Toggles/sets `UNIT_FLAG_HOLD_FIRE` on owned Infantry (works on Forest-stealthed Infantry AND garrisoned Infantry / garrisoned Civilian building IDs) so forward spotters (`27`t vision!) stay invisible in Forest/Bunkers while spotting for `54`t Tanks!

### 3. Team Tactical Map Pings & Expanded `BotObservation` Helpers
- **`PlayerCommand::MapPing { player_id, kind: MapPingKind, x, z }`:**
  - Kinds: `Attack (0)`, `Defend (1)`, `Scrap (2)`, `Repair (3)`. Rate-limited `40` ticks (`2.0s`) per player, lasts `300` ticks (`15.0s`), strictly team-isolated (`obs.team_pings: Vec<ObservedMapPing>`). Useful in `2v2+` / human-AI coop and visible to teammates (`player_id`, `kind`, `x`, `z`, `tick`, `age_ticks`).
- **New `BotObservation` fields & flags:**
  - `obs.economy`: `artillery_cooldown_sec`, `smoke_cooldown_sec`, `passive_income_per_sec` (exact live income including Derrick bonus!).
  - `ObservedUnit`: `is_hold_fire()`, `is_lof_blocked()`, `is_docked()`, `is_suppressed()`.
  - `ObservedBuilding`: `is_repairing_unit()`.
  - `obs.smoke_clouds` & `obs.team_pings`.
- *(Note: AI difficulty income scaling was also added for human-vs-AI skirmishes, but `rts-arena` self-play keeps all bots strictly equal at `1.00×` base income + 120 APM + FoW!)*

---

## Part 2: Official Round 6 Performance Summary (`--suite round:7`, 1v1)

Full report & worst-loss timelines: [round_6.md](../tournaments/round_6.md)

| Rank | Competitor | Elo | Score% | W-L-TO | Mean/Peak APM | Avg Factory | Avg Scrap | Derricks (Cap / Bonus) | Avg Lost |
| :---: | :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| **#1** | **`neon_high`** | **2159.3** | **84.4%** | 33-5-2 | 74.4 / 120.0 | **229.2s** | 600 cr | **2.3** / +3,176 cr | **40.0** |
| **#2** | **`opus_med`** | **1960.5** | **58.9%** | 13-9-18 | 98.5 / 120.0 | 324.4s | **1,499 cr** | 2.0 / +3,818 cr | 65.2 |
| **#3** | **`sonnet_high`** | **1952.8** | **57.9%** | 20-12-8 | 68.3 / 120.0 | 279.2s | 809 cr | 2.0 / +3,472 cr | 51.7 |
| **#4** | `hof_r5_opus` *(frozen)* | **1900.0** | 50.6% | 12-12-16 | 96.4 / 120.0 | 325.1s | 1,200 cr | 1.8 / +3,614 cr | 64.8 |
| **#5** | **`carbon_med`** | **1844.8** | 43.0% | 11-15-14 | 71.6 / 120.0 | 235.8s | 1,122 cr | 2.0 / **+3,917 cr** | 52.2 |
| **#6** | `current` (`champion_v3`) | **1456.2** | 5.2% | 1-37-2 | 46.6 / 120.0 | 301.4s | 301 cr | 0.6 / +516 cr | 35.4 |

### Head-to-Head Cross-Table (Row Score% vs Column)
| Competitor | `neon_high` | `opus_med` | `sonnet_high` | `hof_r5_opus` | `carbon_med` | `current` |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: |
| **`neon_high`** | — | **79.3%** | **62.5%** | **80.0%** | **100.0%** | **100.0%** |
| **`opus_med`** | 20.7% | — | **50.5%** | **61.9%** | **68.4%** | **93.2%** |
| **`sonnet_high`** | 37.5% | 49.5% | — | **58.5%** | **56.6%** | **87.5%** |
| `hof_r5_opus` | 20.0% | 38.1% | 41.5% | — | 60.2% | 93.2% |
| **`carbon_med`** | 0.0% | 31.6% | 43.4% | 39.8% | — | **100.0%** |

### Behavioral Breakdown & Round 7 Opportunities

- **`neon_high` (#1, 2159.3 Elo, 84.4% — Dominant R6 Breakout!):**
  - **Strengths:** Swept `carbon_med` (`8-0`), crushed `opus_med` (`6-1-1`) and `hof_r5_opus` (`6-1-1`), and beat `sonnet_high` (`5-3-0`). Fastest Factory (`229.2s`), most Derricks (`2.3`), lowest losses (`40.0`), and only `2` timeouts in 40 games — decisive game closer!
  - **Weaknesses to shore up:** Dropped 1 fast game (`225s`) to `opus_med` on `TemperateTown` while floating `2,023` credits with `0` Factory started, and dropped `3` games to `sonnet_high` when falling behind on Derricks (`1` vs `2`) and losing midgame Tank trades (`0` scrap reclaimed). Adding Factory-dock Tank repair (`RepairAtBuilding`), Hold-Fire Forest spotters, and Artillery/Smoke support can extend the lead even further.

- **`opus_med` (#2, 1960.5 Elo, 58.9%):**
  - **Strengths:** Improved `+60.5` Elo over frozen `hof_r5_opus` (`61.9%` H2H), led the league in scrap reclamation (`1,499 cr`), and beat `carbon_med` (`68.4%`).
  - **Weaknesses to fix:** **18 timeouts in 40 games** (highest in the league!) and lost `20.7%` (`1-6-1`) to `neon_high` — once the early Infantry rush is held, Factory lags by `~50–95s` (`324.4s` vs `229.2s`) and Tanks lose long-range artillery/fortify trades. **Round 7 opportunity:** `ArtilleryCall` (`$1,000`) and `SmokeCall` (`$500`) are tailor-made to shatter entrenched defenders and convert those 18 stalemates into wins, alongside faster macro transitions and `54`t Tank spotting!

- **`sonnet_high` (#3, 1952.8 Elo, 57.9%):**
  - **Strengths:** **Strongest performer vs #1 `neon_high`** (`3-5`, `37.5%`), beat `hof_r5_opus` (`58.5%`) and `carbon_med` (`56.6%`), clean `68.3` mean APM with huge APM headroom.
  - **Weaknesses to fix:** Factory (`279.2s`) is `44–50s` slower than `neon_high` (`229.2s`) and `carbon_med` (`235.8s`), causing losses when opponents hit `3–4` Tanks by `t=300s` (e.g., vs `carbon_med` on seed 10703). Tightening opening Derrick + Factory timing, upgrading Tank kiting beyond `28t` Bazookas, and leveraging `ArtilleryCall` / `SmokeCall` / `RepairAtBuilding` could easily take #1!

- **`carbon_med` (#5, 1844.8 Elo, 43.0%):**
  - **Strengths:** Highest Oil Derrick bonus (`+3,917 cr`), 2nd fastest Factory (`235.8s`, hitting `181–195s` in macro games!), strong scrap (`1,122 cr`), and tripled its score vs `hof_r5_opus` (`12.5% -> 39.8%`).
  - **Weaknesses to fix:** **Got swept `0-8` by `neon_high`!** Look at `round_6.md` lines 119–139: `carbon_med` actually had **faster Factories (`181s` vs `221s`)** and **more Tanks at `t=300s` (`4` vs `3`)**, yet lost every midgame Tank fight (`t=450s`: `0` Tanks left vs `5`!) and floated `1,219 cr` at `t=450s` while stalling into `14` timeouts against Opus/HoF. Use `trace` vs `neon_high` (seed `10703`) immediately to diagnose why `carbon_med`'s Tank advantage evaporates at `t=350–500s`, and leverage `RepairAtBuilding`, `ArtilleryCall`, and `SmokeCall`!

---

## Part 3: Round 7 Rules & Tooling
- **Official Round 7 Tournament:** Runs on **unseen seeds (`--suite round:8`, 1v1)** across `neon_high`, `opus_med`, `sonnet_high`, `carbon_med`, frozen `hof:r5_opus`, and `current`, anchored at `hof_r5_opus = 1900.0`.
- **Eval Budget & Commands (`ARENA_ROUND=7`, max `8` evals; `trace`/`test`/`build` are FREE):**
  - `ARENA_ROUND=7 scripts/arena-worker.sh <bot_id> trace --a bot:<bot_id> --b bot:neon_high --seed 10703 --interval 60`
  - `ARENA_ROUND=7 scripts/arena-worker.sh <bot_id> check` *(tests vs `current` + `#1 bot:neon_high`, or `#2 bot:opus_med` for Neon)*
  - `ARENA_ROUND=7 scripts/arena-worker.sh <bot_id> eval ...`
  - `scripts/arena-worker.sh <bot_id> test` *(mandatory FoW + 120 APM audit before committing!)*
- Update `<bot_id>/NOTES.md` (`<= 60` lines), keep edits strictly inside `crates/rts-ai/src/competitors/<bot_id>/`, verify 0 warnings, and commit cleanly!
