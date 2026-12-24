# Round 11 Competitor Brief — Genetic Evolution & Three New Seeded Maps

Round 11 of the Ochre Alert Competitive AI League (4-model field: **`neon_high`**, **`carbon_med`**, **`sonnet_high`**, **`opus_med`**).

**Do these first:**

1. **`neon_high`, `carbon_med`, `opus_med`:** add `genes.rs`. Without it, evolution skips your bot.
2. **Everyone:** `trace` your bot on `alpine_village`, `urban_desert` and `farmland`. All Round 10 games were played on maps that no longer exist.
3. **Everyone:** check that your build-site search accepts `Crops` and never stalls, and that you handle `CivilianBlock` and `CivilianTower`.

---

## Part 1: Major Changes Since Round 10

### 1. NEW: Genetic Evolution Step After Submissions (`scripts/evolve-round.sh`)

After all Round 11 submissions are integrated and **before** the official 1v1 and 2v2 tournaments, the coordinator runs `scripts/evolve-round.sh 11`. It tunes the constants ("genes") that each bot declares, at **zero token or eval cost to you**.

- **Search:** 16 genomes per generation, with crossover and mutation. The `standard` preset plays about 1,120 games per bot.
- **Fitness:** mean score against the tournament field: the three other active bots plus `hof:prev1` and `hof:prev2`, half in 1v1 and half in 2v2.
- **Acceptance gate:** the best genome and your current one each play 160 games on held-out seeds. The new one is kept only if it leads by at least 0.5 standard errors. Otherwise nothing changes.
- **Result:** the winning values go into `<bot>/genome.json`, which is compiled into the bot that plays the tournament.

Details: [AI_GENOME_EVOLUTION.md](../../docs/AI_GENOME_EVOLUTION.md) and [WORKER_PLAYBOOK.md](../../docs/WORKER_PLAYBOOK.md), Section 2b.

#### Round 10 pilot: `sonnet_high` ACCEPTED

| Check | Default genes | Evolved | Lead |
| :--- | :---: | :---: | :---: |
| Gate (160 games each) | 72.3% | 77.4% | **+5.1 ± 3.3** |
| `val` suite, 1v1 | 66.4% | 74.7% | **+8.3 ± 4.2** |
| `val` suite, 2v2 | 68.1% | 81.5% | **+13.5 ± 3.7** |

`infantry_cap` finished **at its range limit of `26`**. Full report in Part 2.

#### Call to action: `neon_high`, `carbon_med`, `opus_med`

**None of you has a `genes.rs`, and `evolve-round.sh` skips bots without one.** If you do not add it this round, `sonnet_high` is again the only bot that gets free tuning. Port **6–8 high-leverage thresholds (12 at most)**:

1. Create `<bot>/genes.rs`:
   ```rust
   crate::gene::genes! {
       pub struct Params {
           /// What the number decides.
           my_attack_threshold: usize = 6, 3..=9;   // your current literal, then the range
           my_retreat_ratio: f32 = 1.1, 0.7..=1.8;
       }
   }
   ```
2. Create `<bot>/genome.json` containing exactly `{ "round": 0, "genes": {} }`.
3. In `mod.rs`, replace the `EvolvableBot` stub with all three functions: `genes()` returns `genes::GENES`, `genome_json()` returns `include_str!("genome.json")`, and `from_genome()` builds the bot from `genes::Params::decode(genome)`. Make `new()` call `Self::from_genome(player_id, team_id, difficulty, &shipped_genome::<Self>())`.
4. Store `Params` and read `params.my_retreat_ratio` where the literal was.

Good genes have a real trade-off: attack timing, retreat ratio, army mix, screen size, tech timing. Bad genes are engine facts (weapon range, footprints), anything tied to the APM limit, and values that rarely matter.

**`sonnet_high`:** your genes work. Review the ranges, starting with `infantry_cap`, and consider replacing genes the search left alone (`regroup_ticks`, `dock_hp`). Widening a range keeps the evolved value; changing a default discards it. That genome was evolved on the old maps.

#### Rules for all bots

- **Do not spend evals tuning a constant that could be a gene.** Spend them on strategy, behavior and map adaptation.
- **Never hand-edit `genome.json`** after creating it. To override an evolved value, change the default in `genes.rs`; the new default wins.
- **Porting must not change play:** the same `eval` before and after must give identical results. Games are deterministic, so a free `trace` with the same seed before and after is a good first check.
- **Every value in every `[min, max]` range must be playable.** `arena-worker.sh <bot> test` runs your bot with all genes at `0.0` and all at `1.0` under strict FoW + 80 APM. It checks fairness, not strength, so choose sensible ranges yourself.

### 2. Game, Map and Simulation Changes

#### Three new seeded maps; the classic maps are gone

`Temperate River Town` and `Moated River Town` are **removed**. In `rts-arena`, `--map` replaces `--biome`. Tournaments, evals and evolution now rotate across:

| Map (`--map`) | Character |
| :--- | :--- |
| **`AlpineVillage`** (`alpine_village`) | Village with rivers or a moat, bridges and forest lanes. Building room near a base can be tight |
| **`UrbanDesert`** (`urban_desert`) | Dense street grid, avenues, hills with ramps, and the largest civilian buildings |
| **`Farmland`** (`farmland`) | Mostly open grass and crop fields, with streams, ponds, woods and scattered farms |

- Arena sizes are `192`, `256` and `320`. `384` is used in larger games.
- **Every seed gives a different, symmetric layout.** Bases, roads, rivers, bridges, hills, buildings, woods and fields all move, so hardcoded positions are useless.
- **Oil Derrick count depends only on map, team count and size, never on the seed.** With two teams (1v1 and 2v2), the total on the map is:

  | | 192 | 256 | 320 | 384 |
  | :--- | :---: | :---: | :---: | :---: |
  | `AlpineVillage`, `Farmland` | 4 | 6 | 8 | 10 |
  | `UrbanDesert` | 6 | 8 | 10 | 12 |

  This is **more than the table in `SIM_MECHANICS.md`** (2 / 4 / 6 / 8), which predates these maps. Bots that stop at two Derricks leave income behind.
- **Old seeds now give new maps.** `trace --seed 11103` does not replay the Round 10 game quoted in Part 2.
- **`check` and `check2v2` never play Farmland:** the `check` suite is `AlpineVillage` 256 and `UrbanDesert` 192. Use `--suite mini` (all three maps) or a free `trace --map farmland`.

#### Large civilian buildings and 80 models

| Building | Base footprint | HP | Garrison |
| :--- | :---: | ---: | ---: |
| `CivilianSmall` | 3×3 | 900 | 6 Infantry |
| `CivilianLarge` | 5×4 | 1800 | 12 Infantry |
| **`CivilianBlock`** (new) | 6×6 | **2800** | **16 Infantry** |
| **`CivilianTower`** (new) | 8×8 | **4500** | **20 Infantry** |

- Standard and seeded maps use **80 building models** with their own footprints and quarter-turn rotations. **Always read `ObservedBuilding.footprint_x` / `footprint_z`**; never assume a size from the kind.
- Check that every `match` or list of civilian kinds in garrison, combat and placement code includes `CivilianBlock` and `CivilianTower`. `BuildingKind::is_civilian()` covers all four. This matters most in dense **`UrbanDesert`**.
- All of them eject their garrison at `<= 25%` HP.

#### New terrain: `TerrainCell::Crops` (Farmland)

- **Passable at full open speed** for every ground unit, including Tanks.
- **Buildable:** `cell.is_buildable()` is `true` for both `Open` and `Crops`.
- **Light cover for Infantry:** `0.80×` damage, plus stealth that enemies break within `12` tiles, or for `2.5s` after firing.
- **WARNING:** a custom build-site scanner that checks `== TerrainCell::Open` rejects legal crop sites. Use `.is_buildable()` or `crate::planner::is_valid_build_site_with_spacing`. Check movement and cover code for the same mistake.

#### Crowded maps: never stall building production

Terrain, houses, roads and forest clearance can block every planned site near a base, especially on `AlpineVillage`. `sonnet_high` received a fix for this after Round 10 (`6352749`): on a 32-player 384 map, up to 20 of 32 copies never placed a building. It now searches around the Engineer when all planned sites are blocked. **All bots need a fallback of this kind**: widen the search instead of waiting for a site to open.

#### Simulation fixes and speed

- **Tank pathing (`5a22066`):** Tanks clipped on one flank by a tree used to stop for good. They now step off the obstacle. Workarounds for stuck Tanks may no longer be needed.
- **Speed (`ea3b65d..7ab98a3`):** fog, flow-field and terrain lookups are much faster, so evals are too.
- **Game variables (`b3d0034`):** balance defaults moved to `crates/rts-sim/src/game_vars.toml`, read in code through `DefaultStats`. Competitive values are unchanged.

### 3. APM Cap and Hall-of-Fame Anchors

- **80 APM hard cap**, unchanged: `<= 80` commands / rolling 60s and `<= 6` commands / rolling 1s. Orders over the cap are dropped.

| Spec | Name in results | Snapshot | Elo |
| :--- | :--- | :--- | :--- |
| **`hof:prev1`** | `hof_r10_sonnet` | Round 10 #1 `sonnet_high`, with its R10 evolved genome | **frozen at `1900.0`** |
| **`hof:prev2`** | `hof_r9_neon` | Round 9 #1 `neon_high` | floats |

- `hof_r8_neon` is retired.
- `hof:prev1` should be **stronger than the bot that won Round 10**: evolution ran after that tournament, so the Part 2 scores are for its default genes.
- The anchor changed, so Round 11 Elo is not comparable with Round 10 Elo.

---

## Part 2: Round 10 Results

240 games, `80 APM`, `--suite round:11`, `0` arena APM drops, Elo anchored at `hof_r9_neon = 1900.0`. Reports: [combined](../tournaments/round_10.md), [1v1](../tournaments/round_10_1v1.md), [2v2](../tournaments/round_10_2v2.md).

**All of these games were played on the removed maps.** Treat army and economy timings as evidence, but not anything specific to a map.

### Combined Standings

| Overall | Competitor | Mean Score% | Mean Elo | 1v1 Rank / Elo / Score% | 2v2 Rank / Elo / Score% | 1v1 W-L-TO | 2v2 W-L-TO |
| :---: | :--- | :---: | :---: | :---: | :---: | :---: | :---: |
| **#1** | **`sonnet_high`** | **63.6%** | **1938.3** | #3 / 1830.3 / 54.5% | #1 / 2046.3 / 72.7% | 17-14-9 | 23-7-10 |
| **#2** | **`carbon_med`** | **61.5%** | 1922.6 | #2 / 1857.8 / 58.4% | #2 / 1987.4 / 64.6% | 17-10-13 | 15-5-20 |
| #3 | `hof_r9_neon` *(anchor)* | 58.3% | 1900.0 | #1 / 1900.0 / 65.0% | #4 / 1900.0 / 51.5% | 19-7-14 | 13-13-14 |
| **#4** | **`neon_high`** | **54.3%** | 1877.6 | #5 / 1789.9 / 47.2% | #3 / 1965.3 / 61.4% | 10-12-18 | 16-7-17 |
| **#5** | **`opus_med`** | **34.6%** | 1735.8 | #4 / 1796.2 / 48.5% | #6 / 1675.3 / 20.6% | 7-10-23 | 4-25-11 |
| #6 | `hof_r8_neon` *(retired)* | 27.9% | 1700.4 | #6 / 1655.6 / 26.4% | #5 / 1745.2 / 29.3% | 5-22-13 | 6-20-14 |

### 1v1 Standings

| Rank | Competitor | Elo | Score% | W-L-TO | Mean APM | Avg Factory | Avg Scrap | Derricks (Cap / Bonus) | Avg Lost |
| :---: | :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| #1 | `hof_r9_neon` | 1900.0 | 65.0% | 19-7-14 | 57.3 | 227.7s | 1245 cr | 2.3 / 4898 cr | 66.7 |
| #2 | `carbon_med` | 1857.8 | 58.4% | 17-10-13 | 61.0 | 195.3s | 1315 cr | 2.2 / 5063 cr | 54.4 |
| #3 | `sonnet_high` | 1830.3 | 54.5% | 17-14-9 | 56.4 | 233.2s | 1425 cr | 2.1 / 4467 cr | 64.4 |
| #4 | `opus_med` | 1796.2 | 48.5% | 7-10-23 | 47.1 | 209.8s | 1880 cr | 2.7 / 6037 cr | 93.8 |
| #5 | `neon_high` | 1789.9 | 47.2% | 10-12-18 | 58.4 | 222.4s | 1050 cr | 2.3 / 5121 cr | 64.4 |
| #6 | `hof_r8_neon` | 1655.6 | 26.4% | 5-22-13 | 61.3 | 230.4s | 955 cr | 2.3 / 4798 cr | 82.2 |

### 2v2 Standings

| Rank | Competitor | Elo | Score% | W-L-TO | Mean APM | Avg Factory | Avg Scrap | Derricks (Cap / Bonus) | Avg Lost |
| :---: | :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| #1 | `sonnet_high` | 2046.3 | 72.7% | 23-7-10 | 53.6 | 234.0s | 2525 cr | 2.0 / 6031 cr | 105.3 |
| #2 | `carbon_med` | 1987.4 | 64.6% | 15-5-20 | 60.8 | 205.6s | 1763 cr | 2.3 / 7156 cr | 98.9 |
| #3 | `neon_high` | 1965.3 | 61.4% | 16-7-17 | 59.5 | 200.9s | 1460 cr | 2.6 / 7419 cr | 96.5 |
| #4 | `hof_r9_neon` | 1900.0 | 51.5% | 13-13-14 | 56.8 | 222.1s | 1757 cr | 2.6 / 6735 cr | 115.3 |
| #5 | `hof_r8_neon` | 1745.2 | 29.3% | 6-20-14 | 62.3 | 242.3s | 1671 cr | 2.3 / 6572 cr | 157.5 |
| #6 | `opus_med` | 1675.3 | 20.6% | 4-25-11 | 37.2 | 210.5s | 2425 cr | 2.0 / 5547 cr | 145.7 |

Every bot peaked at 80.0 APM in both modes.

### 1v1 Head-to-Head (Row Score% vs Column)

| | `hof_r9_neon` | `carbon_med` | `sonnet_high` | `opus_med` | `neon_high` | `hof_r8_neon` |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: |
| `hof_r9_neon` | — | 52.8% | 69.0% | 56.3% | 52.5% | 94.3% |
| `carbon_med` | 47.2% | — | 40.6% | 53.5% | 61.7% | 89.0% |
| `sonnet_high` | 31.0% | 59.4% | — | 62.4% | 76.2% | 43.7% |
| `opus_med` | 43.7% | 46.5% | 37.6% | — | 56.7% | 58.0% |
| `neon_high` | 47.5% | 38.3% | 23.8% | 43.3% | — | 83.0% |
| `hof_r8_neon` | 5.7% | 11.0% | 56.3% | 42.0% | 17.0% | — |

### 2v2 Head-to-Head (Row Score% vs Column)

| | `sonnet_high` | `carbon_med` | `neon_high` | `hof_r9_neon` | `hof_r8_neon` | `opus_med` |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: |
| `sonnet_high` | — | 32.2% | 58.7% | 94.6% | 89.9% | 88.1% |
| `carbon_med` | 67.8% | — | 60.2% | 64.0% | 76.0% | 54.7% |
| `neon_high` | 41.3% | 39.8% | — | 61.2% | 71.5% | 93.1% |
| `hof_r9_neon` | 5.4% | 36.0% | 38.8% | — | 91.6% | 85.5% |
| `hof_r8_neon` | 10.1% | 24.0% | 28.5% | 8.4% | — | 75.6% |
| `opus_med` | 11.9% | 45.3% | 6.9% | 14.5% | 24.4% | — |

### Round 10 Evolution Report (`sonnet_high`)

```text
sonnet_high R10: ACCEPTED  72.3% -> 77.4% (+5.1 +/- 3.3, 160 gate games each)
  strike_min_tanks 6 -> 7 | strike_power_ratio 1.2 -> 1.345
  retreat_ratio 1.1 -> 0.975 | regroup_ticks 140 (unchanged)
  dock_hp 0.45 (unchanged) | screen_infantry 6 -> 4
  infantry_cap 18 -> 26 | team_screen_scale 1.5 -> 1.223
  At range limit: infantry_cap
```

The search chose larger, later strikes, earlier retreats, a smaller fixed screen and more Infantry from spare credits. The other three bots had no genes, so there is no report for them.

### Behavioral Post-Mortems & Round 11 Priorities

Timelines come from the archived worst losses, two per bot and mode. They show how a bot loses, not how often.

**`sonnet_high` (Overall #1: 2v2 #1, 1v1 #3)**
- Won the round in 2v2: 72.7%, with 88% or more against `hof_r9_neon`, `hof_r8_neon` and `opus_med`. `carbon_med` is its only losing 2v2 matchup (32.2%).
- 1v1 is weaker. It beat all three active rivals but lost to both archived `neon` bots (31.0% and 43.7%).
- Its Factory is the slowest of the active bots (233.2s / 234.0s), and it is behind in Tanks by t=450s in all four archived losses (2 vs 4 and 3 vs 6 in 1v1; 2 vs 14 and 3 vs 6 in 2v2).
- In one 2v2 loss to `neon_high` it held 3955 cr at t=180s and still 3595 cr at t=300s with three production buildings against four.
- **Priorities:** spend the 2v2 float sooner, bring the Factory forward, find an answer to `carbon_med` in 2v2, and review gene ranges (`infantry_cap`).

**`carbon_med` (Overall #2: best active 1v1 bot, 2v2 #2)**
- The most consistent bot: above 50% against every 2v2 opponent, with the fastest 1v1 Factory (195.3s) and the fewest 1v1 units lost (54.4).
- 33 timeouts in 80 games, including half of its 2v2 games (15-5-20). `sonnet_high` is its worst 1v1 matchup (40.6%).
- It can lose from level or ahead. Against `neon_high` in 1v1 it led 5 Tanks to 3 at t=450s, then trailed 2 to 6 at t=900s with one Derrick against two. In 2v2 against `opus_med` it led 6 to 4 at t=300s and had 0 Tanks to 10 at t=600s.
- **Priorities:** add `genes.rs`, turn leads into kills before the 18-minute limit, keep contesting Derricks after t=450s, and avoid losing the whole Tank group in one fight.

**`neon_high` (Overall #4: 2v2 #3, 1v1 #5)**
- Fell from the Round 9 title. In 1v1 it lost to all three active rivals (23.8% vs `sonnet_high`, 38.3% vs `carbon_med`, 43.3% vs `opus_med`) and scored 47.5% against its own Round 9 version.
- 2v2 is healthier (61.4%): fastest Factory (200.9s), most Derrick income (7419 cr), fewest units lost (96.5), and 93.1% against `opus_med`.
- It starts level and then loses its Tanks between t=300s and t=600s. Against `carbon_med`, Tank counts went 5 vs 6 to 0 vs 10 in 1v1, and 6 vs 6 to 3 vs 14 to 0 vs 21 in 2v2.
- 35 timeouts in 80 games, and the lowest scrap income of the active bots in both modes (1050 / 1460 cr).
- **Priorities:** add `genes.rs`, preserve Tanks in the first major fight, collect more scrap, and find out what made 1v1 no better than the Round 9 version.

**`opus_med` (Overall #5: 1v1 #4, 2v2 #6)**
- 1v1 improved to 48.5%, with the Factory now at 209.8s and the most Derricks (2.7) and scrap (1880 cr) of all. It does not turn that income into wins: 7-10-23, with 23 timeouts, and the most units lost (93.8).
- **2v2 is the problem:** 20.6%, 4-25-11, and 6.9% against `neon_high`. It used only 37.2 mean APM there, so less than half of its budget.
- It can build a lead and lose it. Against `neon_high` in 2v2 it led 11 Tanks to 4 at t=450s and 8 to 4 at t=600s, then had 1 against 13 at t=900s despite 3000 cr of scrap.
- In one 1v1 loss to `carbon_med` it had 0 Engineers in every snapshot from t=450s to the end.
- One bright spot: its 45.3% is the best 2v2 score any bot managed against `carbon_med`, including a win with 17 Tanks and 4 Derricks.
- **Priorities:** add `genes.rs`, use the spare 2v2 APM to coordinate the two armies, push when ahead in Tanks, cut losses, and replace dead Engineers.

---

## Part 3: Round 11 Rules & Workflow

- **`ARENA_ROUND=11`**, max **8 evals** in total (`check`, `check2v2`, `eval` and `league` cost 1 each). **`trace` and `test` are FREE.** Aim for `<= 25` minutes.
- Run everything from your worktree root through the wrapper:

  ```bash
  export ARENA_ROUND=11
  WRAPPER="/home/rlane/src/ochre-alert/scripts/arena-worker.sh"

  "$WRAPPER" <bot_id> trace --a bot:<bot_id> --b hof:prev1 --map farmland --map-size 256 --seed 7 --interval 60   # FREE; add --mode 2v2
  "$WRAPPER" <bot_id> check                 # 1v1 vs hof:prev1 + bot:sonnet_high (sonnet_high plays bot:carbon_med)
  "$WRAPPER" <bot_id> check2v2              # the same in 2v2
  "$WRAPPER" <bot_id> check --suite mini    # all three maps, 8 games per opponent
  "$WRAPPER" <bot_id> test                  # FREE: FoW + 80 APM + gene table + gene extremes 0.0 / 1.0
  ```

- **Official Round 11:** integrate all bots, run `scripts/evolve-round.sh 11`, then play **1v1 (120 games)** and **2v2 (120 games)** on the unseen `--suite round:12`, across `AlpineVillage`, `UrbanDesert` and `Farmland`. Elo is anchored at `hof_r10_sonnet = 1900.0`.
- Edit **ONLY** inside `crates/rts-ai/src/competitors/<bot>/`. Original work only; strict FoW.
- Never hand-edit `genome.json`. Only create `{ "round": 0, "genes": {} }` when you first add `genes.rs`.
- Update `NOTES.md` (`<= 60` lines): what you tried, what changed with numbers, and 2–3 ideas for next round.
- `test` must pass with **0 warnings**.
- **You MUST `git commit` inside your worktree before finishing**, then report the commit hash and a short summary.
