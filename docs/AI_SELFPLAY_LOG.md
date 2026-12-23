# Ochre Alert RTS AI — Self-Play Hill-Climbing Log

Continuous self-play hill-climbing log for `rts-ai`, enforcing:
- **Hard 80 APM Ceiling (Round 10+; 100 in Round 9, 120 before):** Rolling 60-second window `<= 80` commands AND 1-second burst `<= 6` commands (enforced both inside `SkirmishBot` via `ApmLimiter` AND independently audited/enforced in `rts-arena`).
- **Zero Cheating / Strict Fog of War:** Bots read strictly `BotObservation` (own/allied entities, FoW-visible enemies/scrap, masked enemy civilian garrisons, and static terrain cells only — never `terrain.building_occ` or `terrain.fow`), verified by `bot_zero_cheating_hidden_state_mutation_invariance`.
- **Fair Mirrored Evaluation:** Every seed/map/map-size is played twice (swapped sides) across the three maps (`Alpine Village`, `Urban Desert`, `Farmland`; the rounds below were all played on the generated maps that these replaced, in 4 "biomes") and 3 map scales (`192x192`, `256x256`, `320x320`), plus strictly disjoint held-out validation seeds (`Val` suite `9001..9023`) and `2v2` team checks.

---

## Iteration Progression

| Iter | Commit | Description | vs Prev Champ (1v1) | vs BaselineV0 (1v1) | Held-Out Val vs BaselineV0 | 2v2 vs BaselineV0 | Mean/Peak APM | Notes |
| :---: | :---: | :--- | :---: | :---: | :---: | :---: | :---: | :--- |
| **0** | `6086d4a` | Frozen `BaselineV0` + 120 APM limiter + `rts-arena` | 50.0% | 50.0% (1000 Elo) | 50.0% | 50.0% | 51.6 / 101.0 | Starved T2 units (0 Tanks/Helis), suicide Engs |
| **1** | `264e918` | Heavy-unit credit reservation, non-oscillating tech save, anti-suicide Engineers, cooperative build, teammate defense & anti-trickle wave staging (`v1`) | **82.8%** (11-1-4) | **82.8%** (+273 Elo) | **71.3%** (11-3-10, +158 Elo) | 47.5% (0-0-8) | 57.0 / 120.0 | Dominates 256/320 maps (96%+); 192x192 small-map rush & Tank dive-crush still weak |
| **2** | `733955c` | Tank anti-bazooka kiting & standoff discipline, safe crush, repairing-Engineer sniping, batched focus-fire, combat concaves, anti-AA Heli standoff & small-map early defense (`v2`) | **84.5%** vs v1 (11-0-5, +295 Elo) | **100.0%** (16-0-0, 628s avg) | **100.0%** vs v0 (24-0-0); **87.3%** vs v1 (18-0-6, +336 Elo) | **60.9%** (6-0 edge, 4x army) | 49.7 / 120.0 | 40-0-0 combined vs BaselineV0! |
| **3** | `86a29f5` | Fast-Factory defensive opening (hold 4 Infantry pre-T2, lock tech savings, 140cr pre-dispatch), rear-safe T2 placement, sharp 2-Tank timing wave & adaptive serious-attack check (`v3`) | **100.0%** vs v2 (16-0-0, 655s avg, 3.2x K/D) | **100.0%** (8-0-0, 674s avg) | — | — | 63.0 / 120.0 | Sweeps champ_v2 16-0! Seeded as Round 0 baseline for the 6-agent competitive league |

---

## Multi-Agent Competitive Model League (Round 1+)

Restructured into 6 isolated competitor modules under `crates/rts-ai/src/competitors/<id>/`, each exclusively owned and evolved by a distinct model-based agent competing head-to-head under strict 120 APM & FoW-only rules:

| Roster Agent | Model | Owned Directory |
| :--- | :--- | :--- |
| `neon-high` | Gemini Neon (High) | `crates/rts-ai/src/competitors/neon_high/` |
| `carbon-med` | Gemini Carbon (Medium) | `crates/rts-ai/src/competitors/carbon_med/` |
| `helium-high` | Gemini Helium (High) | `crates/rts-ai/src/competitors/helium_high/` |
| `hydrogen-high` | Gemini Hydrogen (High) | `crates/rts-ai/src/competitors/hydrogen_high/` |
| `opus-med` | Claude Opus 5.5 (Medium) | `crates/rts-ai/src/competitors/opus_med/` |
| `sonnet-high` | Claude Sonnet 5.5 (High) | `crates/rts-ai/src/competitors/sonnet_high/` |

All 6 competitors start identically from **Champion v3** (`86a29f5`). Official round-robin tournaments (`rts-arena tournament`) include all 6 competitors + frozen anchors (`baseline_v0` at 1000 Elo & `champion_v3`), producing full cross-tables, Bradley-Terry Elo standings, and per-competitor loss post-mortems in `ai_arena/tournaments/round_<N>.md`.

### Round 1 Official Results (224 Games, 8-Way Round-Robin, `1v1 mini`, All 4 Biomes & 3 Map Scales)

- **Integrated Commit:** `b06cac3` (8/8 `rts-ai` tests passing including 6-way FoW invariance & 120 APM audit; `0` arena APM drops across all 224 games)
- **Full Report & Loss Post-Mortems:** [`ai_arena/tournaments/round_1.md`](../ai_arena/tournaments/round_1.md)

| Rank | Competitor | Model | Elo | Score% | W-L-TO | Mean/Peak APM | Avg Factory | Avg Scrap |
| :---: | :--- | :--- | :---: | :---: | :---: | :---: | :---: | :---: |
| **#1** | `carbon_med` | Gemini Carbon (Medium) | **2230.1** | **95.6%** | 53-2-1 | 50.1 / 120.0 | 286.6s | 357 cr |
| **#2** | `opus_med` | Claude Opus 5.5 (Medium) | **1888.7** | **69.7%** | 30-10-16 | 77.9 / 120.0 | 328.7s | 629 cr |
| **#3** | `hydrogen_high` | Gemini Hydrogen (High) | **1792.2** | **59.3%** | 26-18-12 | 68.7 / 120.0 | 273.2s | 621 cr |
| **#4** | `helium_high` | Gemini Helium (High) | **1783.7** | **58.5%** | 30-20-6 | 48.8 / 120.0 | 286.9s | 509 cr |
| **#5** | `neon_high` | Gemini Neon (High) | **1783.3** | **58.5%** | 31-21-4 | 51.5 / 120.0 | 272.8s | 296 cr |
| **#6** | `sonnet_high` | Claude Sonnet 5.5 (High) | **1543.4** | **33.1%** | 13-31-12 | 93.2 / 120.0 | 627.8s | 168 cr |
| **#7** | `champion_v3` | *(Round-0 Seed Anchor)* | **1437.0** | **24.2%** | 11-38-7 | 61.9 / 120.0 | 293.2s | 339 cr |
| **#8** | `baseline_v0` | *(Original Repo Anchor)* | **1000.0** | **1.1%** | 0-54-2 | 37.6 / 90.0 | 472.0s | 133 cr |

### Round 2 Infrastructure Upgrades & Meta Shift
- **Merged `master` (`90db0a8`):** Indestructible capturable **Oil Derricks** (`+1.0 cr/s` team-wide income, 60s linear cooperative Engineer capture via `RepairOrAssist`, `obs.oil_derricks`), Hungarian formation slot improvements, and cluster-weighted Tank crush.
- **4-Core Feature-Gated Eval Queue:** Added per-competitor Cargo features (`bot_<id>`) in `crates/rts-ai` and `crates/rts-arena` plus auto-feature-detecting, `flock`-serialized 4-core [`scripts/arena-worker.sh`](../scripts/arena-worker.sh) (~10s for 8-game `mini` eval vs 5–18m under Round 1 contention, eliminating >5m prompt KV-cache expirations).
- **Claude Code Headless CLI Driver:** Added [`scripts/run-claude-worker.sh`](../scripts/run-claude-worker.sh) driving `opus_med` (`--model opus --effort medium`) and `sonnet_high` (`--model sonnet --effort high`) via `claude -p --output-format json --resume <session_id>`.
- **Shared Intel for Round 2+:** Published [`docs/SIM_MECHANICS.md`](SIM_MECHANICS.md), [`docs/WORKER_PLAYBOOK.md`](WORKER_PLAYBOOK.md), and 6 independent neutral AI analyses in [`ai_arena/reports/round_1_analysis/SUMMARY.md`](../ai_arena/reports/round_1_analysis/SUMMARY.md).

### Round 2 Official Results (224 Games, 8-Way Round-Robin, `1v1 mini`, Post-Oil Derrick Merge, 187.2s on 4 Cores)

- **Integrated Commit:** `8c1e594` (9/9 `rts-ai` tests passing including 6-way FoW invariance, 120 APM audit & Oil Derrick capture; `0` arena APM drops across all 224 games)
- **Full Report & Loss Post-Mortems:** [`ai_arena/tournaments/round_2.md`](../ai_arena/tournaments/round_2.md)
- **Wave Time:** All 6 workers completed in **30.0 minutes total** (vs 117.2 min in Round 1 = **3.9x speedup**; `opus_med` & `sonnet_high` driven via headless Claude Code CLI).

| Rank | Competitor | Model | Elo | Score% | W-L-TO | Mean/Peak APM | Avg Factory | Avg Scrap | Avg Lost |
| :---: | :--- | :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| **#1** | `opus_med` | Claude Opus 5.5 (Medium, CLI) | **2097.2** | **94.3%** | 52-2-2 | 84.8 / 120.0 | 464.5s | 57 cr | **18.8** |
| **#2** | `neon_high` | Gemini Neon (High) | **1815.4** | **72.4%** | 38-13-5 | 65.3 / 120.0 | **256.7s** | 443 cr | 27.8 |
| **#3** | `sonnet_high` | Claude Sonnet 5.5 (High, CLI) | **1795.3** | **70.7%** | 38-15-3 | 45.6 / 120.0 | 263.9s | 570 cr | 24.5 |
| **#4** | `carbon_med` | Gemini Carbon (Medium) | **1650.5** | **56.2%** | 30-23-3 | **39.9** / 120.0 | 263.1s | 525 cr | 21.9 |
| **#5** | `helium_high` | Gemini Helium (High) | **1620.4** | **52.7%** | 27-24-5 | 54.5 / 120.0 | 272.4s | **706 cr** | 27.8 |
| **#6** | `hydrogen_high` | Gemini Hydrogen (High) | **1383.7** | **30.5%** | 16-38-2 | 63.6 / 120.0 | 258.4s | 350 cr | 32.1 |
| **#7** | `champion_v3` | *(Round-0 Seed Anchor)* | **1229.4** | **18.4%** | 8-44-4 | 63.3 / 120.0 | 291.2s | 338 cr | 39.5 |
| **#8** | `baseline_v0` | *(Original Repo Anchor)* | **1000.0** | **4.9%** | 1-51-4 | 38.1 / 120.0 | 433.4s | 155 cr | 52.8 |

### Round 3 Official Results (224 Games, 8-Way Round-Robin, `1v1 mini`, 227.3s on 4 Cores)

- **Integrated Commit:** `bdfc4ac` (9/9 `rts-ai` tests passing including 6-way FoW invariance & 120 APM audit; `0` arena APM drops across all 224 games)
- **Full Report & Loss Post-Mortems:** [`ai_arena/tournaments/round_3.md`](../ai_arena/tournaments/round_3.md)
- **Wave Time:** All 6 workers completed in **28.5 minutes total** (`opus_med` 5m34s & `sonnet_high` 6m21s via headless Claude Code CLI `--resume`).

| Rank | Competitor | Model | Elo | Score% | W-L-TO | Mean/Peak APM | Avg Factory | Avg Scrap | Avg Lost |
| :---: | :--- | :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| **#1** | `opus_med` | Claude Opus 5.5 (Medium, CLI) | **1900.8** | **86.0%** | 45-5-6 | 86.5 / 120.0 | 434.1s | 293 cr | 28.9 |
| **#2** | `carbon_med` | Gemini Carbon (Medium) | **1754.3** | **71.0%** | 37-13-6 | 59.4 / 120.0 | 279.4s | 585 cr | **24.5** |
| **#3** | `sonnet_high` | Claude Sonnet 5.5 (High, CLI) | **1723.4** | **67.1%** | 34-15-7 | 52.9 / 120.0 | 304.9s | **600 cr** | 32.0 |
| **#4** | `neon_high` | Gemini Neon (High) | **1688.7** | **63.2%** | 34-19-3 | 62.4 / 120.0 | 260.1s | 321 cr | 27.9 |
| **#5** | `helium_high` | Gemini Helium (High) | **1570.2** | **49.2%** | 24-25-7 | **51.0** / 120.0 | 278.7s | 572 cr | 29.3 |
| **#6** | `hydrogen_high` | Gemini Hydrogen (High) | **1438.8** | **34.1%** | 16-35-5 | 63.7 / 120.0 | **259.0s** | 407 cr | 31.6 |
| **#7** | `champion_v3` | *(Round-0 Seed Anchor)* | **1355.7** | **26.1%** | 12-39-5 | 60.3 / 120.0 | 294.7s | 327 cr | 37.1 |
| **#8** | `baseline_v0` | *(Original Repo Anchor)* | **1000.0** | **3.3%** | 0-51-5 | 37.4 / 120.0 | 412.8s | 163 cr | 58.4 |

### Round 4 Official Results (224 Games, 8-Way Round-Robin, `1v1 mini`, 333.6s on 4 Cores)

- **Integrated Commit:** `351c3f1` (9/9 `rts-ai` tests passing including 6-way FoW invariance & 120 APM audit; `0` arena APM drops across all 224 games)
- **Full Report & Loss Post-Mortems:** [`ai_arena/tournaments/round_4.md`](../ai_arena/tournaments/round_4.md)
- **Wave Time:** All 6 workers completed in **25.0 minutes total** (`sonnet_high` 5m40s & `opus_med` 6m18s via headless Claude Code CLI `--resume`).

| Rank | Competitor | Model | Elo | Score% | W-L-TO | Mean/Peak APM | Avg Factory | Avg Scrap | Avg Lost |
| :---: | :--- | :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| **#1** | `opus_med` | Claude Opus 5.5 (Medium, CLI) | **1863.8** | **87.9%** | 44-3-9 | 90.6 / 120.0 | 430.1s | 360 cr | 29.6 |
| **#2** | `sonnet_high` | Claude Sonnet 5.5 (High, CLI) | **1716.2** | **74.4%** | 38-11-7 | **52.9** / 120.0 | 274.6s | 533 cr | 32.3 |
| **#3** | `carbon_med` | Gemini Carbon (Medium) | **1604.3** | **61.2%** | 30-17-9 | 59.9 / 120.0 | 284.5s | 600 cr | **26.6** |
| **#4** | `helium_high` | Gemini Helium (High) | **1552.7** | **54.9%** | 27-21-8 | 64.2 / 120.0 | 279.3s | **718 cr** | 37.7 |
| **#5** | `neon_high` | Gemini Neon (High) | **1486.6** | **46.9%** | 25-29-2 | 66.0 / 120.0 | **257.7s** | 364 cr | 33.8 |
| **#6** | `hydrogen_high` | Gemini Hydrogen (High) | **1405.5** | **36.9%** | 20-35-1 | 68.6 / 120.0 | 294.2s | 374 cr | 38.4 |
| **#7** | `champion_v3` | *(Round-0 Seed Anchor)* | **1381.5** | **33.8%** | 17-35-4 | 50.7 / 120.0 | 302.5s | 238 cr | 34.0 |
| **#8** | `baseline_v0` | *(Original Repo Anchor)* | **1000.0** | **4.2%** | 0-50-6 | 36.6 / 110.0 | 361.1s | 299 cr | 63.6 |

### Round 5 Official Results (224 Games, 8-Way Round-Robin, `1v1 mini`, 260.7s on 4 Cores)

- **Integrated Commit:** `ea24b04` (9/9 `rts-ai` tests passing, zero compiler warnings, 6-way FoW invariance & 120 APM audit; `0` arena APM drops across all 224 games)
- **Full Report & Loss Post-Mortems:** [`ai_arena/tournaments/round_5.md`](../ai_arena/tournaments/round_5.md)
- **Wave Time:** All 6 workers completed in **27.8 minutes total** (`opus_med` 6m20s & `sonnet_high` 7m53s via headless Claude Code CLI `--resume`).

| Rank | Competitor | Model | Elo | Score% | W-L-TO | Mean/Peak APM | Avg Factory | Avg Scrap | Avg Lost |
| :---: | :--- | :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| **#1** | `opus_med` | Claude Opus 5.5 (Medium, CLI) | **1904.6** | **77.8%** | 40-10-6 | 89.2 / 120.0 | 417.5s | 396 cr | 33.8 |
| **#2** | `sonnet_high` | Claude Sonnet 5.5 (High, CLI) | **1876.0** | **74.5%** | 37-10-9 | **56.2** / 120.0 | 281.1s | **763 cr** | 38.9 |
| **#3** | `carbon_med` | Gemini Carbon (Medium) | **1848.3** | **71.9%** | 38-14-4 | 61.2 / 120.0 | **260.0s** | 546 cr | **23.5** |
| **#4** | `helium_high` | Gemini Helium (High) | **1827.0** | **69.1%** | 36-14-6 | 67.5 / 120.0 | 276.5s | 678 cr | 28.7 |
| **#5** | `neon_high` | Gemini Neon (High) | **1670.5** | **51.9%** | 27-25-4 | 62.7 / 120.0 | 262.5s | 396 cr | 30.5 |
| **#6** | `hydrogen_high` | Gemini Hydrogen (High) | **1456.9** | **30.8%** | 15-36-5 | 69.0 / 120.0 | 276.5s | 420 cr | 42.9 |
| **#7** | `champion_v3` | *(Round-0 Seed Anchor)* | **1339.6** | **21.5%** | 10-42-4 | 52.8 / 120.0 | 305.0s | 392 cr | 42.0 |
| **#8** | `baseline_v0` | *(Original Repo Anchor)* | **1000.0** | **2.6%** | 0-52-4 | 35.7 / 112.0 | 397.3s | 175 cr | 61.4 |

---

## Iteration 0 — Baseline Diagnostic Findings (`BaselineV0`)

Running the very first `rts-arena` 1v1 mirror at real economy (`10 cr/s`, 18-minute horizon) immediately exposed critical structural flaws in the original AI:

1. **Starvation Bug — ZERO Tanks & ZERO Helicopters Trained!**
   - `Units Trained (E/I/T/H): 3.0 / 82.0 / 0.0 / 0.0` across 18 full minutes, even after constructing both a Factory (`470.5s`) and a Helipad (`456.0s`).
   - Root cause: Barracks consumes `80 cr / 4s = 20 cr/s`, double the `10 cr/s` passive income! Once `saving_for_tech == 0`, Priority 2 (`Barracks`) drains every `80 cr` immediately before credits can ever accumulate to `400 cr` (Tank) or `650 cr` (Helicopter).
   - Result: 8/8 games timed out at 18 minutes with `15,000` building HP intact on both sides, `0` crushes, `0` scrap spawned, `0` heli reloads!
2. **Wasted APM & Zero Formations:**
   - `80.8%` of all commands (`6004 / 7428`) were redundant `Move` orders; `FormationMove = 0`, `AttackEntity = 0`.
   - `48.5%` production idle ratio while floating `525 cr` average unspent credits.
3. **Slow & Uncoordinated Tech Timing:**
   - Built both Factory AND Helipad back-to-back (~4,200 cr sunk!) without exploiting the first T2 structure or cooperatively assisting construction with multiple Engineers.
