## Module Map
- `mod.rs` — `Competitor`, `EvolvableBot` (`genome_epoch() = 1`), `CompetitorBot` wiring and decision cadence.
- `genes.rs` — 8 tunable thresholds (`tank_reverse_hp`, `tank_dock_hp`, `attack_power_ratio`, `min_attack_tanks`, `flank_share`, `inf_target_cap`, `heli_tech_supply`, `artillery_min_value`).
- `genome.json` — Clean epoch-1 genome file (never hand-tuned).
- `cmd.rs` — Priority-sorted `CmdQueue` applying deferred `CmdEffect`s only to APM-admitted commands (clears `arty_save_until` on sent Artillery).
- `memory.rs` — `TacticalMemory`, unit roles, `PendingBuild`, gunfire noise log, `danger_zones`, Tank facing inference, `peak_enemy_power`, dynamic rally tracking, mode hysteresis.
- `intel.rs` — FoW-safe `assess_forces` (with 2v2 ally weight), `is_safe_for_engineer` (danger-zone aware), armor-first `pick_focus_target`, Artillery clustering (`0.82` moving hit prob), Derrick/scout pickers (`44t` min sector radius).
- `economy.rs` — Strategic mode state machine, `geo::find_build_site` base layout (fallback `72t/2.0`), `pending_build` + sticky `arty_save_until` reserves, balanced `live_tanks/2 + 4` Infantry screen, dynamic forward rallies.
- `engineers.rs` — Retreat (`danger_zones` on `<28t`/death), `$1650` pre-Factory recall, build assist, repair, combat medic (`<49%` HP), scrap-first safe salvage (`36t`), Derricks, auto-mode.
- `infantry.rs` — Lateral-first opening scouts, corner-scout recall (`>52t`), forward `CivilianBuilding` garrisons, `2` `HoldFire` stealth spotters, batched `49t` armor `Fortify`, anti-stealth sweeps, garrison eject.
- `armor.rs` — `motion.rs`-verified `<= 10.8t` Tank reverse cone (known facing, `dot >= 0.78`), `48t`-safe Factory dock, `FormationMove` concave unblocking, range-safe per-target focus-fire, unified reinforcements behind engaged vanguard, `2`-Tank undefended oil raids.
- `air_support.rs` — Wolfpack Helicopter helpers (reload, Bazooka evasion, fast transport drops, anti-stealth sweeps), Smoke (`$250`), Artillery (`$850`), 2v2 `MapPing`.
- `thoughts.rs` — Aerospace/recon commander persona (`Mind`) powered by `crate::narrator`.

## Round 22 Iteration Summary (`v26` vs `22b7f56` and `13e0175`)
- **Total code size:** `~4,229` lines excl. `thoughts.rs` & `NOTES.md` (`< 4,500`), max file `644` lines (`< 750`), strict FoW + 80 APM.
- **Paired A/B (`final-check`, 64g `v26` vs `22b7f56`):** `17.0% -> 24.0%` (**`+7.0% ± 4.4%`, `z=+1.60`, `+4` wins**); 1v1 `18.8% -> 20.1%`, 2v2 **`15.3% -> 28.0%`** (`+12.7% ± 6.6%`, `z=+1.93`, `+4` wins). Cumulative vs `13e0175` baseline (`1.8%`): **`+22.2%`**.
- **Peak combat drill vs `hof:prev1`:** `v20` `56.3%` mean (`urban_skirmish#105` `72.3%`, `tank_concave#109` `63.7%`); `v25` `45.2%` (`tank_concave#101 swp=true` `69.7%`, `alpine_village Fac1=142s Derr=3`).
- **`v26` `screen` (16g) benchmarks:**
  - `exp:urban`: **`71.6%`** (11-4-1) | `exp:rush`: **`67.3%`** (10-5-1, `alpine_village` `96.0%`) | `exp:greed`: **`43.8%`** (7-9)
  - `hof:prev1` 2v2: **`28.0%`** (4-11-1, `farmland` `50.0%`, `urban_desert` `41.3%`, `Arty=34 vs 13`, `Rear=6.3%`, `LOF=12.6% vs 22.9%`)
  - `hof:prev1` 1v1: **`20.1%`** (3-12-1, `Avg Len=828s`; `v24` peaked **`37.5%`**, `farmland` `75.0%`, `urban_desert` `50.0%`)
  - `sonnet_high` 1v1: **`21.5%`** (3-12-1, `Rear=7.0%`, `Arty=18 vs 0`; `v25` peaked **`28.2%`**)
  - `hof:boss` 1v1: **`19.8%`** (3-12-1, `Avg Len=842s`) | `exp:ambush`: **`18.1%`** (2-12-2) | `opus_med`: **`12.5%`** (2-14) | `exp:flanker`: **`7.0%`** (0-14-2)
  - Earlier `v25` 1v1: `neon_high` **`31.2%`** (5-11), `hof:prev2` **`23.5%`** (3-12-1).
- **Tests:** `scripts/arena-worker.sh helium_high test` passes 4/4 (0 warnings, strict FoW, 80 APM, gene extremes, thoughts).

## Hypotheses for Next Round (Toward `>= 60%`)
1. **Solve `alpine_village` vs top bots (`0-6` vs `hof:prev1`/`opus_med`/`hof:boss`):** keep bridge/high-ground concaves intact and eliminate `15–22` Engineer deaths (`target_eng` pacing & avoiding contested bridge scrap).
2. **Match `opus_med` / `hof:prev1` Oil Derrick steals & Artillery timing (`+$2–7k` oil gap):** coordinate 2-Tank oil raids **with** an Engineer trailing behind safely, and protect `arty_save_until` from starving early-game Tank momentum.
3. **Unlock `ai3` Helipad without starving `Barracks`/`Factory`:** only transition to Helipad once `Factory #2` or `>= 4` Derricks are online, then run synchronized 2-3 Heli wolfpacks targeting Tanks (`85.7 DPS`) and flanking `exp:flanker`/`exp:ambush`.
4. **Post-round evolution:** run `rts-arena evolve` on `helium_high` (`genes.rs` epoch 1, clean `genome.json`) to tune `tank_reverse_hp`, `tank_dock_hp`, `attack_power_ratio`, `min_attack_tanks`, `flank_share`, `inf_target_cap`, `heli_tech_supply`, and `artillery_min_value`.
