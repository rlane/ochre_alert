## Module Map
- `mod.rs` — `Competitor`, `EvolvableBot` (`genome_epoch() = 1`), `CompetitorBot` wiring and decision cadence.
- `genes.rs` — 8 tunable thresholds (`tank_reverse_hp`, `tank_dock_hp`, `attack_power_ratio`, `min_attack_tanks`, `flank_share`, `inf_target_cap`, `heli_tech_supply`, `artillery_min_value`).
- `genome.json` — Clean epoch-1 genome file (`round: 0, epoch: 1, genes: {}`; never hand-tuned).
- `cmd.rs` — Priority-sorted `CmdQueue` applying deferred `CmdEffect`s only to APM-admitted commands (clears `arty_save_until` on sent Artillery).
- `field.rs` — `16x16` FoW-safe `InfluenceField`, Bayesian unseen-enemy power prior, asymmetric Lanchester combat math, `nok_nc` overkill-preventing Tank focus fire, `off_axis_flanker` & `threat_facing_from`.
- `memory.rs` — `TacticalMemory`, unit roles, `PendingBuild`, gunfire noise log, `danger_zones`, Tank facing inference, `peak_enemy_power`, `is_2v2` latch, mode hysteresis.
- `intel.rs` — FoW-safe `assess_forces` (2v2 ally weight), `is_safe_for_engineer`, armor-first `pick_focus_target`, Artillery clustering, Derrick/scout pickers.
- `economy.rs` — Strategic mode state machine, **Air-First 1v1** (`Barracks -> $1400 Helipad -> 2+ Helis -> Factory`) and **2v2 `Mech+Air` role split** (`player_id % 2 == 0` anchors `Factory`, odd opens `Helipad`), `pending_build` + sticky `arty_save_until` reserves.
- `engineers.rs` — Retreat (`danger_zones`), role-aware pre-tech recall (`$1050` Air / `$1650` Mech), build assist, repair, combat medic, scrap-first salvage, Derricks, auto-mode.
- `infantry.rs` — Lateral-first scouts, corner-scout recall, forward garrisons, `2` `HoldFire` stealth spotters, batched `49t` armor `Fortify`, anti-stealth sweeps.
- `armor.rs` — `motion.rs`-verified `<= 10.8t` Tank reverse cone, `48t`-safe Factory dock, `FormationMove` concave unblocking, range-safe focus-fire, `2`-Tank oil raids.
- `air_support.rs` — Wolfpack Helicopter helpers (reload `56%/44%`, Bazooka evasion, fast transport drops, anti-stealth sweeps), Smoke (`$250`), Artillery (`$850`), 2v2 `MapPing`.
- `thoughts.rs` — Aerospace/recon commander persona (`Mind`) powered by `crate::narrator`.
- `META_STRATEGY.md` — **Read first:** timeless meta-learning loop, verified `rts-sim` mechanics, architectural principles, and guardrails.

## Active State (Round 22, HEAD `6c0f672`, `3,231` lines excl. `thoughts.rs`, max file `455`)
- **PFSP A/B baseline command:** `scripts/arena-worker.sh helium_high ab --ref 6c0f672 --suite screen --mode 1v1 --opponents hof:prev1,bot:opus_med,bot:sonnet_high,exp:flanker,exp:ambush` *(Round 22 used `--ref 5c3ea2e`, baseline **`15.8%`**).*
- **Progression:**
  - `13e0175` -> `22b7f56` clean-slate rewrite: `1.8% -> 17.0% (+15.2%, z=+3.48)`.
  - `5c3ea2e` (**v26**): `final-check` `17.0% -> 24.0% (+7.0%, z=+1.60)`; 80g 1v1 PFSP baseline **`15.8%`**.
  - `963fb95` (**M2**): `field.rs` + 8 audit fixes (`-1,019L`): PFSP **`28.4% (+12.5%, z=+3.04)`** (`hof:prev1 41.1%`, `2v2 38.1%`).
  - `b3004af` (**M6**): `42t` Tank focus cadence: PFSP `25.8% (+10.0%, z=+2.24)` — best Mech-First vs `hof:prev1` (**`47.9%`**, `opus_med 28.1%`).
  - `f0aacd0` (**M7**): **Air-First `$1400` Helipad opener**: PFSP **`45.6% (+29.8% ± 5.6%, z=+5.28, +12 wins)`**.
  - `6c0f672` (**M14**): Clean `M7` (1v1 byte-identical) + minimal 2v2 `Mech+Air` slot split (`+29/-6L` in `economy.rs`/`engineers.rs`).

### Round 22 Reverted Dead Ends (Do Not Repeat Blindly)
- **M3** (`48t` auto-reclaim / relaxed scrap safety): `26.4%` — hurt Engineer survival.
- **M4** (`inf_target_cap=10`, floor `6`): `23.0%` — Artillery punished Inf clumps (`hof:prev1 41.1% -> 22.2%`).
- **M5** (late Helipad at `5T`): `19.1%` — paused `Fac1`, army credits `-$3,087` for `0.2H`.
- **M8** (pre-`Fac1` `Helipad #2` + `68%` reload): `40.8%` — stalled `Fac1` past `358s`/`none`.
- **M9** (2v2 double Air-First): `2v2 hof:prev1 12.5%` — donated `$5,366` scrap with no ground shield.
- **M10–M11** (`3–4H` pre-`Fac1` gate, `target_helis=5`, extra AA Inf): `36.4–40.2%` (`2v2 34.6%`) — delayed Tank/Arty transition.
- **M12–M13** (Heli `nok_nc` salvo split, `aa_near>=4`, `58%/48%` reload): `31.2–35.6%` (`2v2 22.5–26.9%`) — prevented bursting down targets.

### Fixed `M2` Audit Bugs (Regression Checklist)
1. Same-tick Artillery raid on `BuildOrder` budget (keep `pending_cost` reserved).
2. `try_prefactory_recall` `+45t` penalty (keep `EngRole::AutoMode`).
3. `flank_wing` popping engaged Tanks (`vis_engaged || field.threat_at > 4.2`).
4. `bridge - signum()*10` diagonal snap.
5. `manage_garrisoned_hold_fire` dropping stealth at `27–48t`.
6. `enable_auto_mode` `64t` suicide radius.
7. 2v2 `team_pow` `1.9x vs 1.55x` mismatch (compare vs 2-player Bayesian prior).
8. `LoadTransport` pushing `heli.id` instead of passengers.

## Current `M14` League Matrix (`screen`, 16g each, strict FoW, 80 APM, 0 warnings)
| Opponent | 1v1 Score (W-L-T) | vs `v26` | 2v2 Score (W-L-T) | Notes |
|---|---:|---:|---:|---|
| `bot:sonnet_high` | **`87.1%`** (`M7` PFSP) | `+65.6%` (`z=+5.98`) | **`73.9%`** (10-2-4, dec `83.3%`) | `urban 80.9%`, `alpine 77.3%` |
| `exp:rush` | **`75.0%`** (12-4-0) | `+7.7%` | — | `alpine 83.3%`, `urban 83.3%`, `BldFail=0` |
| `exp:urban` | **`62.5%`** (10-6-0) | `-9.1%` | — | `alpine 83.3%`, `farmland 75.0%`, `BldFail=0` |
| `exp:ambush` | **`56.7%`** (`M7` PFSP) | `+38.6%` (`z=+3.18`) | — | Bayesian prior + Air scout |
| `exp:greed` | **`50.0%`** (8-8-0) | `+6.2%` | — | `farmland 75.0%`, `BldFail=0` |
| `bot:neon_high` | **`37.5%`** (6-10-0) | `+6.3%` | **`54.9%`** (8-6-2, dec `57.1%`) | 1v1 `alpine 66.7%`, `urban 0.0%`; 2v2 `farmland 75.0%` |
| `hof:prev2` (`r20_opus`) | **`37.1%`** (2-6-8) | `+13.6%` | **`39.3%`** (2-6-8, Edge 5-2) | 1v1 `alpine 43.8%`; 2v2 `farmland 47.4%` |
| `exp:flanker` | **`36.5%`** (`M7` PFSP) | `+29.5%` (`z=+2.98`) | — | `field.rs` flanking + Air response |
| `bot:opus_med` | **`28.9%`** (`M7` PFSP) | `+16.4%` (`z=+1.48`) | **`40.9%`** (3-6-7) | `-63.8` Elo in 2v2 |
| `hof:prev1` (`r21_carbon`) | `18.9%` (`M7` PFSP) | `-1.1%` | `22.3%` (3-11-2) | `M6` Mech-First hit **`47.9%`** 1v1 |
| `hof:boss` (+20% cr) | `3.1%` (0-15-1) | `-16.7%` | — | `+20%` cr answers Air w/ Helipad+AA |

## Next-Round Priorities (Toward `>= 60%` Across All League Leaders)
1. **Fix 2v2 `BldFail=6–7` (`0` in 1v1!):** trace overlapping `Mech`/`Air` ally build footprints and add keep-out / retry offsets.
2. **Adaptive Air vs Mech opener:** pivot dynamically from `M7` Air-First to `M6` Mech-First (`47.9%` vs `hof:prev1`) on `urban_desert` (`0%` vs `neon_high`) or early enemy Helipad/AA sighting.
3. **Tighter 2v2 `Mech+Air` coordination:** faster `Mech` AA/Tank escort for the `Air` Helipad + shared air-threat `MapPing`.
4. **Evolve `genes.rs`:** run `rts-arena evolve` on clean epoch-1 `genome.json` after resolving the opener switch and 2v2 `BldFail`.
