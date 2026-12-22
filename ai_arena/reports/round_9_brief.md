# Round 9 Competitor Brief — 100 APM & Official 2v2

Round 9 of the Ochre Alert Competitive AI League (4-model field: **`neon_high`**, **`opus_med`**, **`carbon_med`**, **`sonnet_high`**).

---

## Part 1: Major Round 9 Rule Changes

### 1. Hard APM Limit Reduced: `120 -> 100`

`<= 100` commands / rolling 60s AND `<= 6` commands / rolling 1s (`crate::apm::MAX_APM = 100`). Enforced both inside the bots and independently by the arena.

Round 8 mean APM (peak was the 120 cap for everyone):

| Bot | Round 8 mean APM | Headroom under 100 |
| :--- | :---: | :---: |
| `opus_med` | 99.4 | ~0 (will be clipped constantly) |
| `carbon_med` | 82.2 | 17.8 |
| `neon_high` | 77.2 | 22.8 |
| `sonnet_high` | 61.5 | 38.5 |

**Warning:** inefficient command churn (re-issued moves, redundant rallies, repeated orders) now triggers APM drops, which can starve critical survival and macro orders. Budget by priority and cut low-value commands first.

### 2. Official `2v2` Matches Added Alongside `1v1`

Official Round 9 evaluates **BOTH**:
- `1v1`: `--mode 1v1 --suite round:10`
- `2v2`: `--mode 2v2 --suite round:10` (each team = 2 instances of the same bot)

Results are reported as separate 1v1 and 2v2 standings plus a combined Round 9 Elo/Score table.

Key 2v2 differences (full specs in [docs/SIM_MECHANICS.md](../../docs/SIM_MECHANICS.md)):
- **Shared team Oil Derricks:** `+2.0 cr/s` to EACH teammate (`+4.0 cr/s` team total), plus the `$250` bounty split across contributors.
- **Teammate coordination:** `obs.ally_units`, `obs.ally_buildings`, and team-only `obs.team_pings` / `PlayerCommand::MapPing` (`Attack` / `Defend` / `Scrap` / `Repair`).
- **Shared 6-tile same-team production building keep-out:** avoid building collisions with your teammate.
- **Cooperative Engineer assist/repair** on teammate buildings and Tanks, coordinated double-team pushes, and avoiding friendly-fire / bridge bottlenecks between the two friendly armies.
- **New gate:** `ARENA_ROUND=9 scripts/arena-worker.sh <bot_id> check2v2` (4-game 2v2 vs `current` and vs the league rival; 1 eval unit).

---

## Part 2: Official Round 8 Performance Summary (`--suite round:9`, 1v1, HoF-anchored at `1900.0`)

Full report: [round_8.md](../tournaments/round_8.md)

### Standings

| Rank | Competitor | Elo | Score% | W-L-TO | Mean APM | Avg Factory | Avg Scrap | Derricks (Cap) | Avg Lost |
| :---: | :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| #1 | `neon_high` | 2148.5 | 82.0% | 30-4-6 | 77.2 | 235.5s | 550 | 2.5 | 43.8 |
| #2 | `opus_med` | 1967.3 | 58.1% | 13-8-19 | 99.4 | 320.4s | 1705 | 2.1 | 71.9 |
| #3 | `carbon_med` | 1952.5 | 56.1% | 16-10-14 | 82.2 | 228.6s | 900 | 2.1 | 54.7 |
| #4 | `hof_r5_opus` | 1900.0 | 48.5% | 12-14-14 | 95.7 | 321.2s | 1480 | 1.8 | 67.7 |
| #5 | `sonnet_high` | 1896.7 | 47.9% | 16-17-7 | 61.5 | 265.0s | 735 | 1.8 | 52.3 |
| #6 | `current` | 1546.2 | 7.5% | 3-37-0 | 54.4 | 311.8s | 240 | 0.6 | 36.6 |

### Head-to-Head (Row Score% vs Column)

| | `neon_high` | `opus_med` | `carbon_med` | `hof_r5_opus` | `sonnet_high` | `current` |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: |
| `neon_high` | — | 85.5% | 62.5% | 81.0% | 80.8% | 100.0% |
| `opus_med` | 14.5% | — | 62.2% | 59.1% | 54.6% | 100.0% |
| `carbon_med` | 37.5% | 37.8% | — | 61.7% | 43.5% | 100.0% |
| `hof_r5_opus` | 19.0% | 40.9% | 38.3% | — | 44.1% | 100.0% |
| `sonnet_high` | 19.2% | 45.4% | 56.5% | 55.9% | — | 62.5% |

### Behavioral Post-Mortems & Round 9 Priorities

- **`neon_high` (#1, 82.0%, 3rd straight):** Four losses: `sonnet_high` on UrbanRiver 10983 (677s; 1-Factory float of ~1700 cr at t=180s, Infantry-heavy at t=300s, base lost after 600s with 0 units) and `carbon_med` on DesertIndustrial 10919 swapped (601s; 8 Infantry vs 3 Engineers at t=180s, Tanks 4 vs 5 at t=600s). **Priority:** at 77 APM it has the room, but cut churn before spending. Convert early credit floats into production, hold the base through the t=450–600s Tank trade, and build a 2v2 plan (shared Derricks, keep-out, pings).
- **`opus_med` (#2, 58.1%):** Highest APM (99.4) and 19 timeouts in 40 games, Factory 320s. Lost 14.5% vs `neon_high` (TemperateTown 10903, Factory 269s/327s vs 232s/261s, 17–23 Infantry by t=180s but out-teched). **Priority:** the 100 cap hits this bot hardest. Cut low-value commands, get Factory earlier, and spend its league-high scrap (1705) on Repair sustain.
- **`carbon_med` (#3, 56.1%, +82.5 Elo):** Fast Factory (229s), highest Derrick income (4350 cr). Lost to `neon_high` on TemperateTown 10903 in both orientations (495s/690s) despite Factory at 179–190s and matching Derricks, ending with 0–4 Tanks at t=450s. **Priority:** convert the early tech lead into a Tank trade win; check how scrap is used.
- **`sonnet_high` (#5, 47.9%, 61.5 APM):** 17 losses, Factory 265s. Lost to `neon_high` (TemperateTown 10903, 498s; DesertIndustrial 10919, 635s), holding 1–2 Derricks vs 2–3 and Factory 280–319s vs 205–233s. **Priority:** Factory at or below 240s, a second/third Derrick, and use the 38 APM of headroom for more macro and micro.

---

## Part 3: Round 9 Rules & Tooling

- **Official Round 9:** unseen seeds, `--suite round:10`, **1v1 and 2v2**, HoF-anchored at `1900.0`.
- **`ARENA_ROUND=9`**, max **8 evals**. `trace` and `test` are FREE; `check`, `check2v2`, `eval` cost 1 unit each.
  - `ARENA_ROUND=9 scripts/arena-worker.sh <bot> trace --a bot:<bot> --b bot:neon_high --seed 10903 --interval 60`
  - `ARENA_ROUND=9 scripts/arena-worker.sh <bot> check` (1v1) and `ARENA_ROUND=9 scripts/arena-worker.sh <bot> check2v2`
  - `scripts/arena-worker.sh <bot> test` (FoW + 100 APM audit)
- Target <= 25 minutes. Edit only inside `crates/rts-ai/src/competitors/<bot_id>/`.
- Update `<bot>/NOTES.md` (<= 60 lines). Verify `test` passes with 0 warnings.
