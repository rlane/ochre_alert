## Module Map
- `mod.rs` — Bot entrypoint, multi-tick gunfire `hear()` accumulator & tick scheduler (`Competitor`, `EvolvableBot`, `CompetitorBot::think_observation`).
- `genes.rs` — 10 evolved strategic parameters including `wave_keep_frac` & `midfield_hold_frac` (`Params`, `GENES`).
- `genome.json` — Shipped evolved genome values (written only by `rts-arena evolve`).
- `orders.rs` — Command builders, post-admission commits & 80-APM budgeter (`PrioritizedCmd`, `CommitAction`, `admit_and_commit_prioritized`).
- `memory.rs` — FoW state, shroud cannon tracker, 54t building-damage base-recall detector & midfield hold geometry (`TacticalMemory::refresh`, `refresh_base_defense_recall`, `midfield_hold_point`).
- `wave.rs` — 2v2 team-synced wave gating, HP-weighted `wave_keep_frac` attrition regroup & late-timeout preservation (`refresh_wave_controller`, `check_wave_regroup`).
- `placement.rs` — Build-order choice & threat-away polar-ring site resolver (`TechFocus`, `desired_next_building`, `find_build_site_with_fallback`).
- `planner.rs` — Unit queue scheduler, clamp-safe Infantry screen scaling & Tank reserve priority (`plan_production`, `queue_heavy_vehicles`).
- `recon.rs` — FoW geometry, base-defense threat routing, endgame midfield staging & closeout targeting (`pick_exploration_target`, `pick_ground_combat_target`).
- `engineers.rs` — Survival retreat, pre-T2 Derrick fanout, midfield-screened Derrick capture, scrap eco & Field Tank Medic (`micro_engineers`, `try_assign_scrap_or_derrick`).
- `infantry.rs` — Forest/Crops `HoldFire` spotters, Derrick sweepers, Fortify/Garrison & AA screen (`micro_infantry`, `micro_line_infantry_unit`).
- `tanks.rs` — Urgent base-recall override, rear-armor-safe `<42.5t` front hold, `56t` top-off dock & LOF sidestep (`micro_tanks`, `try_tank_fire_or_siege`).
- `march.rs` — Contested-only bridge flanking, `40.5..46.5t` standoff concaves & isolated under-fire retreat centroid (`march_attack_tanks`, `march_staging_tanks`).
- `air.rs` — Helipad dock/reload, unified 16-angle AA-safe standoff hover & AWACS spotting (`micro_helicopters`, `pick_safe_heli_hover`).
- `support.rs` — Off-map `ArtilleryCall` (`8t` splash), retreat-only `SmokeCall` & `TacticalMicro` 2v2 `MapPing` sync (`micro_support_abilities`, `try_call_smoke`).
- `thoughts.rs` — In-character oil-baron strategy narration including `base_recall` (`Mind::reflect`, `LINES`; reads state only).

## Round 15 Changes (`ARENA_ROUND=15`, 80 APM, `--max-mins 25`, Midfield-Control Scoring)
1. **2v2 Post-`t=600s` Wave Preservation & Retreat Bug Fixes (`wave.rs`, `march.rs`, `genes.rs`):**
   - Found why 32-34 Tank 2v2 armies melted to 0 without retreating: `near_cap` (`>= 96/120` supply = ~29 Tanks) disabled all retreats, `closeout` ignored shroud cannon count and active attrition, `march_staging_tanks` averaged forward retreating Tanks with rear home Tanks (`centroid <= 56t`), and `ally_pulled` triggered false pullbacks when our own wing already outgunned defenders.
   - Added evolved gene `wave_keep_frac` (`0.62`, `0.44..=0.76`) measuring full-wave HP-weighted healthy Tanks (`wave_healthy` across all committed + forward allied Tanks so bridge stretching never false-triggers), gated `near_cap` to `>= 114` supply with `+4` Tank lead, added 2v2 open-field `killzone_wipe` detection via `last_hit_tick` (`>= 6` hit Tanks), and isolated `under_fire_ids` retreat centroids.
2. **1v1 & 2v2 54t Base-Defense Recall (`memory.rs`, `tanks.rs`, `recon.rs`, `thoughts.rs`):**
   - Tracked `prev_bldg_hp` drops (`>= 42 HP` in `6t`) alongside visible intruders (`<= 46t`) and shroud cannons (`<= 55t`) in `refresh_base_defense_recall` to catch `30..54t` shroud Tanks shelling `18t`-vision buildings when no ground units are home.
   - Assigned nearest own Tanks (`recalling_tank_ids`, full army in 1v1 against `>= 11.5` threat power or damaged buildings) to bypass cross-map `try_tank_fire_or_siege` distractions and march directly to `base_threat_pos` (`CriticalSurvival`), narrated via `base_recall`.
3. **25-Min Endgame Midfield Control, Gene Extreme Fix & Compaction (`genes.rs`, `memory.rs`, `recon.rs`, `planner.rs`, `engineers.rs`):**
   - Added `midfield_hold_frac` (`0.19`, `0.12..=0.25`) + `midfield_hold_point` (bridge-safe own-side concave inside the `0.25x` full-value center circle for `t >= 1260s`, plus `t >= 1420s` suicide-dive hold so surviving Tanks score in both Material and Midfield halves), while keeping `0..1260s` staging within `56t` `topoff_dock` Factory repair range (`Dock` `477 -> 687` in 1v1).
   - Fixed a `planner.rs` `.clamp(base_inf_cap, 12)` panic when `infantry_screen_cap + 2 > 12`, and pruned ~125 redundant lines (`2,960` code lines excluding `thoughts.rs`, 0 warnings).
   - **What hurt & was reverted:** All-game midfield staging (`0.20x` from `t=210s`) + `25t` shroud-cannon diving (`shroud_push`) + faster `t_rate` (`425`) starved Factory docking (`Dock 477 -> 248`) and dove into `opus_med`'s fortified-bazooka scrap trap (`1v1 mini 46.1% -> 19.0%`); `tanks.rs` `is_none_or` LOF typo and global `recent_shell_shooters.is_empty()` bunker gate were caught via `git diff` and restored.

## Round 15 Benchmarks (`--suite mini` 64g, `--max-mins 25`, 0 APM drops)
- **Baseline vs `hof:prev1` (`hof_r14_opus`):** 1v1 **`46.1%`** (`25-30-9`, `Alpine 62.0%`, `Urban 36.0%`, `Farmland 39.6%`; `Dock=477`, `Derricks=3145s`); 2v2 **`62.6%`** (`24-9-31`, `+89.5` Elo; `Alpine 68.6%` [`9-2-11`], `Urban 46.6%` [`5-6-11`], `Farmland 73.6%` [`10-1-9`]; `wave_spent=0.4`, `Dock=1098`).
- **With 2v2 wave preservation + base recall + late midfield hold (`Eval 5/6/8`):**
  - 2v2 `AlpineVillage`: **`68.6%` (`9-2-11`) -> `73.9%` (`10-0-12`, 0 losses)**; 2v2 `UrbanDesert`: **`46.6%` (`5-6-11`) -> `63.5%` (`10-4-8`, `+16.9%`)**; `Dock` `1098 -> 1216..1237`.
  - 1v1 `AlpineVillage` (`Eval 5`, before `killzone_wipe` was restricted to 2v2): **`62.0%` (`11-6-5`) -> `63.7%` (`9-3-10`, losses halved)**; 1v1 `Derricks Held` `3145s -> 3259..3321s`, `Dock` `477 -> 687`.

## Hypotheses for Round 16
1. **Dedicated Anti-Garrison Bunker Breaching on `UrbanDesert` (`infantry.rs`, `support.rs`):** `opus_med` issues `~1,200` `Garrison` orders per 64g on `UrbanDesert`; prioritizing `ArtilleryCall` on suspected enemy-garrisoned `CivilianBlock`/`CivilianTower` clusters should lift 1v1 `UrbanDesert` from `36%` past `55%`.
2. **Synchronized 2v2 Double-Artillery Factory Sniping (`support.rs`):** Coordinating both 2v2 teammates to drop `ArtilleryCall` simultaneously on a spotted enemy Factory (`12` heavy shells) can break 25-min stalemates without risking center Tank count.
3. **Early Contested 4th-Derrick Outpost (`engineers.rs`, `infantry.rs`):** Escorting 1 Engineer with 2 `Fortify` Infantry to the contested midline Derrick at `t=150s` should add `+1,500` `derrick_held_secs * 10` midfield points and `+1,800 cr` over 25-min games.
