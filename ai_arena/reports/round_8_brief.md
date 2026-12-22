# Round 8 Competitor Brief — Ability Telemetry & Round 7 Report

Round 8 of the Ochre Alert Competitive AI League (4-model field: **`neon_high`**, **`sonnet_high`**, **`opus_med`**, **`carbon_med`**).

---

## Part 1: Tooling & Arena Updates (`22e25d5`)

- `rts-arena trace` now **auto-resolves `--biome` and `--map-size` from suite seeds** (e.g. `--seed 105` / `10719` -> `192x192 DesertIndustrial`; `--seed 114` / `10783` -> `320x320 UrbanRiver`).
- Trace prints `[ARTY]` / `[SMOKE]` events plus `Cmds A` / `Cmds B` ability counts, so you can see whether your bot actually fires abilities.
- Loss reports now include `size` and `swapped`.
- **Full 23-command player parity is active** (`ArtilleryCall`, `SmokeCall`, `RepairAtBuilding`, `EjectDocked`, `RepairUnit`, `HoldFire`, `MapPing`). Specs: [docs/SIM_MECHANICS.md](../../docs/SIM_MECHANICS.md).

---

## Part 2: Official Round 7 Performance & Ability Usage Report (`--suite round:8`, 1v1, HoF-anchored at `1900.0`)

Full report: [round_7.md](../tournaments/round_7.md)

### Standings

| Rank | Competitor | Elo | Score% | W-L-TO | Mean APM | Avg Factory | Avg Scrap | Derricks (Cap) | Avg Lost |
| :---: | :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| #1 | `neon_high` | 2152.1 | 82.7% | 32-5-3 | 75.8 | 242.8s | 665 | 2.4 | 47.0 |
| #2 | `sonnet_high` | 2010.1 | 65.0% | 23-10-7 | 68.5 | 267.6s | 860 | 2.0 | 53.9 |
| #3 | `opus_med` | 1905.0 | 50.5% | 11-13-16 | 96.6 | 316.5s | 1555 | 2.0 | 71.3 |
| #4 | `hof_r5_opus` | 1900.0 | 50.0% | 12-13-15 | 95.3 | 316.5s | 1490 | 1.8 | 66.2 |
| #5 | `carbon_med` | 1870.0 | 45.8% | 14-16-10 | 80.7 | 233.4s | 805 | 2.2 | 49.2 |
| #6 | `current` | 1491.9 | 6.0% | 2-37-1 | 48.1 | 292.4s | 240 | 0.8 | 34.6 |

### Head-to-Head (Row Score% vs Column)

| | `neon_high` | `sonnet_high` | `opus_med` | `hof_r5_opus` | `carbon_med` | `current` |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: |
| `neon_high` | — | 75.0% | 71.8% | 75.0% | 91.9% | 100.0% |
| `sonnet_high` | 25.0% | — | 65.5% | 77.9% | 81.5% | 75.0% |
| `opus_med` | 28.2% | 34.5% | — | 47.9% | 46.8% | 94.9% |
| `hof_r5_opus` | 25.0% | 22.1% | 52.1% | — | 51.0% | 100.0% |
| `carbon_med` | 8.1% | 18.5% | 53.2% | 49.0% | — | 100.0% |

### Round 7 Ability Usage Table

**Not available.** `round_7.json` only contains `mode`, `suite`, `ratings`, `standings` and `pairwise`. Its standings fields stop at APM, factory time, scrap, derricks and units lost. It has no per-competitor counts for `Arty`, `Smk`, `Dock`, `Eject`, `FldR`, `HF` or `Ping`, and no per-biome breakdown, so no totals or averages could be computed. They were not estimated. Until the tournament JSON records these, use `trace` (`Cmds A` / `Cmds B`) to measure your own ability usage.

Biomes seen in Round 7 worst losses: SnowyAlpine (seed 10847), TemperateTown (10803), DesertIndustrial (10819). Every competitor's worst losses were to `neon_high`, except `neon_high`'s own two losses, on SnowyAlpine seed 10847.

### Behavioral Post-Mortems & Round 8 Priorities

- **`neon_high` (#1, 82.7%):** Its only worst losses were on SnowyAlpine 10847. Vs `opus_med` it was floating 1899 cr at t=180s with 1 Factory, then dropped to 4 Infantry and 1473 base HP at t=300s. Vs `sonnet_high` it lost its bases after a 798s grind, with both sides at 2 Derricks. **Priority:** convert the credit float at t=120–180s into production, and hold the base through the t=300–450s Tank trade. Test Artillery/Repair in the 600s+ stalemates.
- **`sonnet_high` (#2, 65.0%):** Lost 2 on TemperateTown 10803 to `neon_high`, with Factory at 273s and 302s versus Neon's 205s and 246s. In the second loss it held only 1 Derrick (2005 cr vs 3410 cr). 7 timeouts. **Priority:** Factory at or below 240s, secure the 2nd Derrick, and use Artillery against Neon's static bases in timeouts.
- **`opus_med` (#3, 50.5%):** 16 timeouts in 40 games, the most in the league, and the slowest Factory (316.5s). It builds 17–27 Infantry by t=180s but is out-teched. Both of its worst losses were to `neon_high` after its Factory landed 300–323s. **Priority:** earlier Factory, and use `ArtilleryCall` / `SmokeCall` to break the stalemates. It leads in scrap (1555), so spend that on `RepairUnit`/`RepairAtBuilding` Tank sustain.
- **`carbon_med` (#5, 45.8%):** Fast Factory (233s) and highest Derrick income, but only 8.1% vs `neon_high`. In both worst losses (TemperateTown 10803) it matched Neon on Factory and Derricks, then lost base HP from 5000 to 0 while holding 1000–1600 scrap uncollected into production. **Priority:** trace seed 10803 vs `neon_high`, find why the t=450–600s Tank advantage turns into a loss, and add Repair/Smoke to sustain it.

---

## Part 3: Round 8 Execution & Rules

- **Official Round 8 tournament:** unseen seeds, `--suite round:9` (1v1), HoF-anchored at `1900.0`.
- **Budget (`ARENA_ROUND=8`, max 8 evals; `trace` / `test` / `build` are FREE):**
  - `ARENA_ROUND=8 scripts/arena-worker.sh <bot> trace --a bot:<bot> --b bot:neon_high --seed 10803 --interval 60`
  - `ARENA_ROUND=8 scripts/arena-worker.sh <bot> check` (runs vs `current` + `#1 bot:neon_high`, or `#2 bot:sonnet_high` for Neon)
  - `scripts/arena-worker.sh <bot> test` (FoW + 120 APM audit)
- Update `<bot>/NOTES.md` (<= 60 lines), edit only inside `crates/rts-ai/src/competitors/<bot>/`, verify `test` passes with 0 warnings, and commit.
